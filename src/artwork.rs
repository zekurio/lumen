//! Artwork is requested only when Rune builds a visible tile. Keep a generous
//! per-profile RAM cache backed by a bounded on-disk cache and publish decoded
//! pixels straight into the mounted view.

use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock, Weak};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use image::{ImageReader, Limits};
use rune::Pixels;

use lumen_silo::{Client, Preview};

mod branding;
pub use branding::Branding;

/// Decoded RGBA kept in RAM: about 300 posters, or a few screens of a large window. A picture
/// a mounted page draws stays in memory whether or not it is still in here, and one that has
/// left comes back from the disk cache in a few milliseconds.
const BUDGET: u64 = 192 * 1024 * 1024;
const CACHE_ENTRIES: usize = 2048;
/// Trimmed budget while the window rests, and when the OS signals memory pressure.
const PRESSURE_BUDGET: u64 = 64 * 1024 * 1024;
const PRESSURE_ENTRIES: usize = 256;
/// 512 MiB bounded on-disk cache for encoded same-site artwork bytes.
const DISK_BUDGET: u64 = 512 * 1024 * 1024;
const DISK_PRUNE_EVERY: u64 = 64;
const WORKERS: usize = 8;
const NORMAL_QUEUE_CAP: usize = 512;
const RETRY_DELAY: Duration = Duration::from_secs(30);
/// The longest side a picture keeps when nothing smaller was asked for.
const MAX_SIDE: u32 = 1920;

struct Request {
    /// The address, with the size when the picture is cut down to one.
    key: String,
    url: String,
    max_side: u32,
    pixels: Pixels,
    hue: OnceLock<f32>,
    disk_cache: bool,
    compute_hue: bool,
    queued: AtomicBool,
}

struct Entry {
    request: Arc<Request>,
    priority: AtomicBool,
    last_used: AtomicU64,
    retry: Option<Instant>,
    /// The last try brought no picture.
    broken: bool,
    size: u64,
}

#[derive(Default)]
struct Cache {
    entries: HashMap<String, Entry>,
    bytes: u64,
}

impl Cache {
    fn trim(&mut self) {
        self.trim_to(BUDGET, CACHE_ENTRIES);
    }

    // Limit the cache as downloads finish. A burst of pending requests can
    // fill up with large images without another call from the view.
    fn trim_to(&mut self, max_bytes: u64, max_entries: usize) {
        if self.bytes <= max_bytes && self.entries.len() <= max_entries {
            return;
        }
        // Home requests the backdrop and first row before the long tail
        // of posters. Keep their most recent half-budget across playback,
        // even when a refresh rebuilds the whole page in the same order.
        let mut order: Vec<(String, u64, bool, u64)> = self
            .entries
            .iter()
            .map(|(url, e)| {
                (
                    url.clone(),
                    e.last_used.load(Ordering::Relaxed),
                    e.priority.load(Ordering::Relaxed),
                    e.size,
                )
            })
            .collect();
        // Newest first to assign the reserved priority half-budget.
        order.sort_unstable_by_key(|a| std::cmp::Reverse(a.1));
        let mut reserved_bytes = 0u64;
        let mut reserved_count = 0usize;
        let mut keep_priority: HashMap<&str, bool> = HashMap::with_capacity(order.len());
        for (url, _, prio, size) in &order {
            let keep = if *prio {
                reserved_bytes += *size;
                reserved_count += 1;
                let ok = reserved_bytes <= max_bytes / 2 && reserved_count <= max_entries / 2;
                if !ok && let Some(entry) = self.entries.get(url) {
                    entry.priority.store(false, Ordering::Relaxed);
                }
                ok
            } else {
                false
            };
            keep_priority.insert(url.as_str(), keep);
        }
        // Evict non-priority oldest first, then priority oldest if still over.
        let mut victims: Vec<(bool, u64, String)> = order
            .iter()
            .map(|(url, used, _, _)| {
                (
                    *keep_priority.get(url.as_str()).unwrap_or(&false),
                    *used,
                    url.clone(),
                )
            })
            .collect();
        victims.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for (_, _, url) in victims {
            if self.bytes <= max_bytes && self.entries.len() <= max_entries {
                break;
            }
            if let Some(removed) = self.entries.remove(&url) {
                self.bytes = self.bytes.saturating_sub(removed.size);
            }
        }
    }

    /// Notes how a request ended. True when that is the first failure of a picture, or its
    /// arrival after one.
    fn complete(&mut self, request: &Arc<Request>, size: u64) -> bool {
        if let Some(entry) = self.entries.get_mut(&request.key)
            && Arc::ptr_eq(&entry.request, request)
        {
            self.bytes = self.bytes.saturating_sub(entry.size) + size;
            entry.size = size;
            entry.retry = (size == 0).then(|| Instant::now() + RETRY_DELAY);
            let turned = std::mem::replace(&mut entry.broken, size == 0) != entry.broken;
            self.trim();
            return turned;
        }
        false
    }
}

#[derive(Default)]
struct QueueState {
    high: VecDeque<Arc<Request>>,
    normal: VecDeque<Arc<Request>>,
    closed: bool,
}

struct WorkQueue {
    state: Mutex<QueueState>,
    ready: Condvar,
}

impl WorkQueue {
    fn new() -> Self {
        Self {
            state: Mutex::default(),
            ready: Condvar::new(),
        }
    }

    fn push(&self, request: Arc<Request>, priority: bool) -> Option<Arc<Request>> {
        if request.queued.swap(true, Ordering::AcqRel) {
            return None;
        }
        let mut q = self.state.lock().unwrap();
        if q.closed {
            request.queued.store(false, Ordering::Release);
            return None;
        }
        let mut evicted = None;
        if priority {
            q.high.push_back(request);
        } else {
            // Keep the newest visible tiles at the back (popped LIFO). Drop the oldest
            // unstarted offscreen request when a fast scroll outpaces the workers.
            if q.normal.len() >= NORMAL_QUEUE_CAP
                && let Some(stale) = q.normal.pop_front()
            {
                stale.queued.store(false, Ordering::Release);
                evicted = Some(stale);
            }
            q.normal.push_back(request);
        }
        self.ready.notify_one();
        evicted
    }

    fn pop(&self) -> Option<Arc<Request>> {
        let mut q = self.state.lock().unwrap();
        loop {
            if let Some(req) = q.high.pop_front() {
                req.queued.store(false, Ordering::Release);
                return Some(req);
            }
            if let Some(req) = q.normal.pop_back() {
                req.queued.store(false, Ordering::Release);
                return Some(req);
            }
            if q.closed {
                return None;
            }
            q = self.ready.wait(q).unwrap();
        }
    }

    fn close(&self) {
        let mut q = self.state.lock().unwrap();
        q.closed = true;
        q.high.clear();
        q.normal.clear();
        self.ready.notify_all();
    }
}

struct DiskCache {
    dir: PathBuf,
    writes: AtomicU64,
    pruning: AtomicBool,
}

impl DiskCache {
    fn open() -> Option<Self> {
        let root = cache_root()?;
        let dir = root.join("artwork");
        std::fs::create_dir_all(&dir).ok()?;
        Some(Self {
            dir,
            writes: AtomicU64::new(0),
            pruning: AtomicBool::new(false),
        })
    }

    fn path_for(&self, base: &str, url: &str) -> PathBuf {
        self.image_path(&cache_key(base, url))
    }

    fn image_path(&self, key: &str) -> PathBuf {
        self.dir.join(&key[..2]).join(format!("{key}.img"))
    }

    fn read(&self, base: &str, url: &str) -> Option<Vec<u8>> {
        let path = self.path_for(base, url);
        std::fs::read(path).ok()
    }

    fn write(&self, base: &str, url: &str, bytes: &[u8]) {
        if bytes.is_empty() || bytes.len() as u64 > 12 * 1024 * 1024 {
            return;
        }
        let path = self.path_for(base, url);
        if let Some(parent) = path.parent()
            && std::fs::create_dir_all(parent).is_err()
        {
            return;
        }
        let seq = self.writes.fetch_add(1, Ordering::Relaxed);
        let tmp = path.with_extension(format!("img.{}.{seq}.tmp", std::process::id()));
        if std::fs::write(&tmp, bytes).is_ok() {
            if std::fs::rename(&tmp, &path).is_err() {
                let _ = std::fs::remove_file(&tmp);
            } else if seq > 0 && seq.is_multiple_of(DISK_PRUNE_EVERY) {
                self.prune_if_needed();
            }
        } else {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    fn prune_if_needed(&self) {
        if self.pruning.swap(true, Ordering::AcqRel) {
            return;
        }
        let mut files: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        let mut total = 0u64;
        if let Ok(buckets) = std::fs::read_dir(&self.dir) {
            for bucket in buckets.flatten() {
                if let Ok(entries) = std::fs::read_dir(bucket.path()) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().and_then(|e| e.to_str()) != Some("img") {
                            continue;
                        }
                        if let Ok(meta) = entry.metadata() {
                            let len = meta.len();
                            let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                            total = total.saturating_add(len);
                            files.push((mtime, len, path));
                        }
                    }
                }
            }
        }
        if total > DISK_BUDGET {
            let target = DISK_BUDGET * 4 / 5;
            files.sort_unstable_by_key(|(mtime, _, _)| *mtime);
            for (_, len, path) in files {
                if total <= target {
                    break;
                }
                if std::fs::remove_file(path).is_ok() {
                    total = total.saturating_sub(len);
                }
            }
        }
        self.pruning.store(false, Ordering::Release);
    }
}

#[cfg(any(target_os = "windows", test))]
fn cache_root_windows(
    local_appdata: Option<PathBuf>,
    userprofile: Option<PathBuf>,
) -> Option<PathBuf> {
    local_appdata
        .or_else(|| userprofile.map(|home| home.join("AppData").join("Local")))
        .map(|dir| dir.join("lumen").join("cache"))
}

pub(crate) fn cache_root() -> Option<PathBuf> {
    if rune::is_headless() {
        return None;
    }
    #[cfg(target_os = "windows")]
    {
        // In unit tests, do not pollute the user's real %LOCALAPPDATA%.
        #[cfg(test)]
        {
            None
        }
        #[cfg(not(test))]
        {
            let absolute = |var: &str| {
                std::env::var_os(var)
                    .map(PathBuf::from)
                    .filter(|path| path.is_absolute())
            };
            cache_root_windows(absolute("LOCALAPPDATA"), absolute("USERPROFILE"))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let xdg = std::env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        // In unit tests, do not pollute the user's real cache directory unless XDG_CACHE_HOME is set.
        #[cfg(test)]
        let home = None;
        #[cfg(not(test))]
        let home = std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        resolve_cache_root(xdg, home, cfg!(target_os = "macos"))
    }
}

#[cfg(any(not(target_os = "windows"), test))]
fn resolve_cache_root(
    xdg_cache_home: Option<PathBuf>,
    home: Option<PathBuf>,
    macos: bool,
) -> Option<PathBuf> {
    if let Some(xdg) = xdg_cache_home {
        return Some(xdg.join("lumen"));
    }
    let home = home?;
    if macos {
        return Some(home.join("Library").join("Caches").join(crate::ID));
    }
    Some(home.join(".cache").join("lumen"))
}

/// 128-bit opaque hex cache key from `(base, url)` using two independent 64-bit FNV-1a passes.
fn cache_key(base: &str, url: &str) -> String {
    const P1: u64 = 0x0000_0100_0000_01b3;
    const P2: u64 = 0x0000_0100_0000_0163;
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 =
        0x8422_2325_cbf2_9ce4 ^ (base.len() as u64).rotate_left(17) ^ url.len() as u64;
    for b in base.bytes().chain([0xff]).chain(url.bytes()) {
        h1 ^= u64::from(b);
        h1 = h1.wrapping_mul(P1);
        h2 = h2.rotate_left(7) ^ u64::from(b);
        h2 = h2.wrapping_mul(P2);
    }
    format!("{h1:016x}{h2:016x}")
}

struct Pool {
    cache: RwLock<Cache>,
    clock: AtomicU64,
    changed: AtomicBool,
    turns: AtomicU64,
    wake: OnceLock<rune::Waker>,
    queue: Arc<WorkQueue>,
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.queue.close();
    }
}

#[derive(Clone)]
pub struct Artwork(Arc<Pool>);

#[derive(Clone)]
pub struct Image {
    pool: Weak<Pool>,
    key: String,
    url: String,
    max_side: u32,
    disk_cache: bool,
    compute_hue: bool,
    tile: Option<Preview>,
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        self.tile == other.tile && self.key == other.key && self.pool.ptr_eq(&other.pool)
    }
}
impl Eq for Image {}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Silo artwork")
    }
}

impl Artwork {
    pub fn new(client: &Client) -> Self {
        let queue = Arc::new(WorkQueue::new());
        let pool = Arc::new(Pool {
            cache: RwLock::default(),
            clock: AtomicU64::new(1),
            changed: AtomicBool::new(false),
            turns: AtomicU64::new(0),
            wake: OnceLock::new(),
            queue: queue.clone(),
        });
        let disk = DiskCache::open().map(Arc::new);
        for _ in 0..WORKERS {
            let client = client.clone();
            let active = Arc::downgrade(&pool);
            let queue = queue.clone();
            let disk = disk.clone();
            thread::spawn(move || {
                while let Some(request) = queue.pop() {
                    if active.strong_count() == 0 {
                        break;
                    }
                    let image = load(&client, disk.as_deref(), &request);
                    let Some(pool) = active.upgrade() else { break };
                    let size = image.as_ref().map_or(0, |im| im.as_raw().len() as u64);
                    let turned = pool.cache.write().unwrap().complete(&request, size);
                    if let Some(image) = image {
                        if request.compute_hue
                            && let Some(hue) = poster_hue(&image)
                        {
                            let _ = request.hue.set(hue);
                            pool.changed.store(true, Ordering::Release);
                        }
                        publish(&request.pixels, image);
                    }
                    if turned {
                        pool.turns.fetch_add(1, Ordering::Release);
                        if let Some(wake) = pool.wake.get() {
                            wake();
                        }
                    }
                }
            });
        }
        Self(pool)
    }

    pub fn tint_changed(&self) -> bool {
        self.0.changed.swap(false, Ordering::Acquire)
    }

    /// How often a picture failed, or arrived after all. For a page that shows something else in
    /// place of a failed one. `wake` is called from then on when the number changes.
    pub fn turns(&self, wake: Option<&rune::Waker>) -> u64 {
        if let Some(wake) = wake {
            self.0.wake.get_or_init(|| wake.clone());
        }
        self.0.turns.load(Ordering::Acquire)
    }

    pub fn trim_unseen(&self) {
        self.0
            .cache
            .write()
            .unwrap()
            .trim_to(PRESSURE_BUDGET, PRESSURE_ENTRIES);
    }

    pub fn image(&self, url: &str) -> Image {
        Image {
            pool: Arc::downgrade(&self.0),
            key: url.into(),
            url: url.into(),
            max_side: MAX_SIDE,
            disk_cache: true,
            compute_hue: true,
            tile: None,
        }
    }

    /// Signed or expiring images (such as trickplay sheets): RAM-only, no hue scan.
    pub fn preview(&self, preview: Preview) -> Image {
        let url = preview.sheet.address();
        Image {
            pool: Arc::downgrade(&self.0),
            key: url.into(),
            url: url.into(),
            max_side: MAX_SIDE,
            disk_cache: false,
            compute_hue: false,
            tile: Some(preview),
        }
    }
}

/// Shows a decoded picture. Rune uploads an ordinary one again each time it scrolls back into
/// view. One that lives on the GPU stays there until the space is needed, and Rune then takes
/// it back from the copy kept here, so nothing is decoded twice.
fn publish(pixels: &Pixels, image: image::RgbaImage) {
    let (w, h) = image.dimensions();
    let rgba: Arc<[u8]> = image.into_raw().into();
    let kept = rgba.clone();
    pixels.on_reload(move |pixels| pixels.set_shared_gpu_only(w, h, kept.clone()));
    pixels.set_shared_gpu_only(w, h, rgba);
}

fn decode_bytes(bytes: Vec<u8>, max_side: u32) -> Option<image::RgbaImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    Some(if image.width() > max_side || image.height() > max_side {
        image.thumbnail(max_side, max_side).into_rgba8()
    } else {
        image.into_rgba8()
    })
}

fn load(client: &Client, disk: Option<&DiskCache>, request: &Request) -> Option<image::RgbaImage> {
    let remote = client.artwork(&request.url).ok()?;
    let can_cache = request.disk_cache && remote.cacheable();
    if can_cache
        && let Some(disk) = disk
        && let Some(cached) = disk.read(client.base(), &request.url)
        && let Some(decoded) = decode_bytes(cached, request.max_side)
    {
        return Some(decoded);
    }
    let bytes = remote.fetch().ok()?;
    if can_cache && let Some(disk) = disk {
        disk.write(client.base(), &request.url, &bytes);
    }
    decode_bytes(bytes, request.max_side)
}

impl Image {
    pub fn sheet_rect(&self, width: f32, height: f32) -> Option<[f32; 4]> {
        Some(self.tile.as_ref()?.sheet_rect(width, height))
    }
    /// The same picture, kept no larger than `side` pixels. A card a few hundred points wide
    /// otherwise holds, and uploads, the whole frame a hero needs.
    pub fn at_most(&self, side: u32) -> Self {
        if side >= self.max_side || self.tile.is_some() {
            return self.clone();
        }
        Self {
            key: format!("{}#{side}", self.url),
            max_side: side,
            ..self.clone()
        }
    }

    pub fn prioritize(&self) {
        self.request(true);
    }

    fn request(&self, priority: bool) -> Option<Arc<Request>> {
        let pool = self.pool.upgrade()?;
        let tick = pool.clock.fetch_add(1, Ordering::Relaxed);
        // Fast path: shared read lock with O(1) HashMap lookup and atomic LRU touch.
        {
            let cache = pool.cache.read().unwrap();
            if let Some(entry) = cache.entries.get(&self.key) {
                if priority {
                    entry.priority.store(true, Ordering::Relaxed);
                }
                entry.last_used.store(tick, Ordering::Relaxed);
                let due = entry.retry.is_some_and(|at| Instant::now() >= at);
                if !due {
                    return Some(entry.request.clone());
                }
            }
        }
        // Slow path: cache miss or retry due.
        let mut cache = pool.cache.write().unwrap();
        if let Some(entry) = cache.entries.get_mut(&self.key) {
            if priority {
                entry.priority.store(true, Ordering::Relaxed);
            }
            entry.last_used.store(tick, Ordering::Relaxed);
            let request = entry.request.clone();
            if entry.retry.is_some_and(|at| Instant::now() >= at) {
                entry.retry = None;
                let dropped = pool.queue.push(request.clone(), priority);
                if let Some(stale) = dropped
                    && let Some(e) = cache.entries.get_mut(&stale.key)
                    && Arc::ptr_eq(&e.request, &stale)
                {
                    e.retry = Some(Instant::now());
                }
            }
            return Some(request);
        }
        let request = Arc::new(Request {
            key: self.key.clone(),
            url: self.url.clone(),
            max_side: self.max_side,
            pixels: Pixels::new(),
            hue: OnceLock::new(),
            disk_cache: self.disk_cache,
            compute_hue: self.compute_hue,
            queued: AtomicBool::new(false),
        });
        let dropped = pool.queue.push(request.clone(), priority);
        if let Some(stale) = dropped
            && let Some(e) = cache.entries.get_mut(&stale.key)
            && Arc::ptr_eq(&e.request, &stale)
        {
            e.retry = Some(Instant::now());
        }
        cache.entries.insert(
            self.key.clone(),
            Entry {
                priority: AtomicBool::new(priority),
                last_used: AtomicU64::new(tick),
                request: request.clone(),
                retry: None,
                broken: false,
                size: 0,
            },
        );
        cache.trim();
        Some(request)
    }

    pub fn pixels(&self) -> Option<Pixels> {
        Some(self.request(false)?.pixels.clone())
    }

    /// The last try brought no picture, and the next one is not due yet.
    pub fn failed(&self) -> bool {
        self.pool.upgrade().is_some_and(|pool| {
            let cache = pool.cache.read().unwrap();
            cache
                .entries
                .get(&self.key)
                .and_then(|entry| entry.retry)
                .is_some_and(|at| Instant::now() < at)
        })
    }

    /// The last try brought no picture, whether or not another is on its way.
    pub fn broken(&self) -> bool {
        self.pool.upgrade().is_some_and(|pool| {
            let cache = pool.cache.read().unwrap();
            cache.entries.get(&self.key).is_some_and(|e| e.broken)
        })
    }

    pub fn hue(&self) -> Option<f32> {
        self.request(false)?.hue.get().copied()
    }
}

// Sample a small grid in OKLab on the decode worker. Weight by chroma so a
// black border or a white title cannot dominate the poster's colour.
fn poster_hue(image: &image::RgbaImage) -> Option<f32> {
    let mut bins = [(0f32, 0f32, 0f32); 24];
    let step = (image.width().max(image.height()) / 48).max(1) as usize;
    for y in (0..image.height()).step_by(step) {
        for x in (0..image.width()).step_by(step) {
            let [r, g, b, alpha] = image.get_pixel(x, y).0;
            if alpha < 128 {
                continue;
            }
            let [_, a, b, _] = rune::Color::srgb_u8(r, g, b).to_oklab();
            let chroma = a.hypot(b);
            if chroma < 0.025 {
                continue;
            }
            let hue = b.atan2(a).to_degrees().rem_euclid(360.);
            let bin = &mut bins[((hue / 15.).round() as usize) % 24];
            bin.0 += chroma;
            bin.1 += a;
            bin.2 += b;
        }
    }
    let (weight, a, b) = bins.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    (weight > 0.).then(|| b.atan2(a).to_degrees().rem_euclid(360.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn poster_tint_ignores_neutral_and_transparent_pixels() {
        let mut image = RgbaImage::from_pixel(100, 100, Rgba([200, 200, 200, 255]));
        assert_eq!(poster_hue(&image), None);
        for x in 0..50 {
            for y in 0..100 {
                image.put_pixel(x, y, Rgba([0, 0, 255, 0]));
            }
        }
        image.put_pixel(50, 50, Rgba([255, 0, 0, 255]));
        assert!((25.0..35.0).contains(&poster_hue(&image).unwrap()));
    }

    #[test]
    fn later_posters_do_not_displace_home_artwork_on_refresh() {
        let art = Artwork(Arc::new(Pool {
            cache: RwLock::default(),
            clock: AtomicU64::new(1),
            changed: AtomicBool::new(false),
            turns: AtomicU64::new(0),
            wake: OnceLock::new(),
            queue: Arc::new(WorkQueue::new()),
        }));
        for n in 0..10 {
            let image = art.image(&n.to_string());
            if n < 2 {
                image.prioritize();
            } else {
                image.pixels();
            }
            let request = art.0.queue.pop().unwrap();
            request.pixels.replace(1, 1, vec![255; 4]);
            art.0.cache.write().unwrap().complete(&request, BUDGET / 4);
        }
        for n in 0..2 {
            assert_eq!(art.image(&n.to_string()).pixels().unwrap().size(), (1, 1));
        }
        assert!(art.0.queue.state.lock().unwrap().high.is_empty());
        assert!(art.0.queue.state.lock().unwrap().normal.is_empty());
        assert_eq!(art.0.cache.read().unwrap().bytes, BUDGET);
    }

    #[test]
    fn a_card_keeps_only_the_pixels_it_shows() {
        let mut png = Cursor::new(Vec::new());
        RgbaImage::new(640, 360)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let png = png.into_inner();
        let server = lumen_silo::test_server::Server::new(move |path, _, _| {
            if path.contains("missing") {
                (404, Vec::new())
            } else {
                (200, png.clone())
            }
        });
        let client =
            crate::backend::client(&server.url(), uuid::Uuid::new_v4().to_string()).unwrap();
        let art = Artwork::new(&client);
        let hero = art.image("/still");
        let card = hero.at_most(160);
        let missing = art.image("/missing");
        assert_ne!(hero, card);
        let size = |image: &Image| image.pixels().unwrap().size();
        let until = Instant::now() + Duration::from_secs(10);
        while size(&hero).0 == 0 || size(&card).0 == 0 || !missing.failed() {
            missing.pixels();
            assert!(Instant::now() < until, "the pictures load");
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(size(&hero), (640, 360));
        assert_eq!(size(&card), (160, 90));
        assert!(!hero.failed() && !card.failed());
    }

    #[test]
    fn cache_is_bounded_even_if_the_view_never_asks_again() {
        let mut cache = Cache::default();
        for n in 0..8u64 {
            let url = n.to_string();
            let request = Arc::new(Request {
                key: url.clone(),
                url: url.clone(),
                max_side: MAX_SIDE,
                pixels: Pixels::new(),
                hue: OnceLock::new(),
                disk_cache: false,
                compute_hue: false,
                queued: AtomicBool::new(false),
            });
            cache.entries.insert(
                url,
                Entry {
                    priority: AtomicBool::new(false),
                    last_used: AtomicU64::new(n + 1),
                    request: request.clone(),
                    retry: None,
                    broken: false,
                    size: 0,
                },
            );
            cache.complete(&request, BUDGET / 4);
        }
        assert_eq!(cache.entries.len(), 4);
        assert_eq!(cache.bytes, BUDGET);
        assert!(cache.entries.contains_key("4"));
        assert!(!cache.entries.contains_key("3"));
        let failed = cache.entries["4"].request.clone();
        cache.complete(&failed, 0);
        assert!(cache.entries["4"].retry.is_some());
        assert_eq!(cache.bytes, 3 * BUDGET / 4);
    }

    #[test]
    fn cache_root_uses_macos_caches_and_respects_xdg_override() {
        let home = PathBuf::from("/Users/lena");
        let xdg = PathBuf::from("/tmp/lumen-xdg-cache");
        assert_eq!(
            resolve_cache_root(None, Some(home.clone()), true),
            Some(home.join("Library").join("Caches").join(crate::ID))
        );
        assert_eq!(
            resolve_cache_root(Some(xdg.clone()), Some(home.clone()), true),
            Some(xdg.join("lumen"))
        );
        assert_eq!(
            resolve_cache_root(None, Some(home.clone()), false),
            Some(home.join(".cache").join("lumen"))
        );
        assert_eq!(resolve_cache_root(None, None, true), None);

        // The folder keeps its name in every language of the window.
        crate::i18n::set("de");
        assert_eq!(
            resolve_cache_root(None, Some(home.clone()), true),
            Some(home.join("Library").join("Caches").join(crate::ID))
        );
    }

    #[test]
    fn windows_cache_root_uses_local_appdata_with_userprofile_fallback() {
        let local = PathBuf::from(r"C:\Users\Alice\AppData\Local");
        let profile = PathBuf::from(r"C:\Users\Alice");
        assert_eq!(
            cache_root_windows(Some(local.clone()), Some(profile.clone())),
            Some(local.join("lumen").join("cache"))
        );
        assert_eq!(
            cache_root_windows(None, Some(profile.clone())),
            Some(
                profile
                    .join("AppData")
                    .join("Local")
                    .join("lumen")
                    .join("cache")
            )
        );
        assert_eq!(cache_root_windows(None, None), None);
    }
}
