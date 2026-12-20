//! Artwork is requested only when Rune builds a visible tile. Keep a small
//! per-profile cache and publish decoded pixels straight into the mounted view.

use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use image::{ImageReader, Limits};
use rune::Pixels;

use super::Client;

const BUDGET: u64 = 128 * 1024 * 1024;
const CACHE_ENTRIES: usize = 384;
const RETRY_DELAY: Duration = Duration::from_secs(30);

struct Request {
    url: String,
    pixels: Pixels,
    hue: OnceLock<f32>,
}

struct Entry {
    request: Arc<Request>,
    retry: Option<Instant>,
    size: u64,
}

#[derive(Default)]
struct Cache {
    entries: VecDeque<Entry>,
    bytes: u64,
}

impl Cache {
    // Limit the cache as downloads finish. A burst of pending requests can
    // fill up with large images without another call from the view.
    fn trim(&mut self) {
        while self.bytes > BUDGET || self.entries.len() > CACHE_ENTRIES {
            let Some(entry) = self.entries.pop_front() else {
                break;
            };
            self.bytes -= entry.size;
        }
    }

    fn complete(&mut self, request: &Arc<Request>, size: u64) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|e| Arc::ptr_eq(&e.request, request))
        {
            self.bytes = self.bytes - entry.size + size;
            entry.size = size;
            entry.retry = (size == 0).then(|| Instant::now() + RETRY_DELAY);
            self.trim();
        }
    }
}

struct Pool {
    cache: Mutex<Cache>,
    changed: AtomicBool,
    queue: mpsc::SyncSender<Arc<Request>>,
}

#[derive(Clone)]
pub struct Artwork(Arc<Pool>);

#[derive(Clone)]
pub struct Image {
    pool: Weak<Pool>,
    url: String,
    pub(super) tile: Option<super::trickplay::Tile>,
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        self.tile == other.tile && self.url == other.url && self.pool.ptr_eq(&other.pool)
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
        let (queue, rx) = mpsc::sync_channel::<Arc<Request>>(320);
        let rx = Arc::new(Mutex::new(rx));
        let pool = Arc::new(Pool {
            cache: Mutex::default(),
            changed: AtomicBool::new(false),
            queue,
        });
        for _ in 0..4 {
            let client = client.clone();
            let rx = rx.clone();
            let active = Arc::downgrade(&pool);
            thread::spawn(move || {
                loop {
                    let Ok(request) = rx.lock().unwrap().recv() else {
                        break;
                    };
                    if active.strong_count() == 0 {
                        break;
                    }
                    let image = load(&client, &request.url);
                    let Some(pool) = active.upgrade() else { break };
                    let size = image.as_ref().map_or(0, |im| im.as_raw().len() as u64);
                    pool.cache.lock().unwrap().complete(&request, size);
                    if let Some(image) = image {
                        if let Some(hue) = poster_hue(&image) {
                            let _ = request.hue.set(hue);
                            pool.changed.store(true, Ordering::Release);
                        }
                        request
                            .pixels
                            .replace(image.width(), image.height(), image.into_raw());
                    }
                }
            });
        }
        Self(pool)
    }

    pub fn tint_changed(&self) -> bool {
        self.0.changed.swap(false, Ordering::Acquire)
    }

    pub fn image(&self, url: &str) -> Image {
        Image {
            pool: Arc::downgrade(&self.0),
            url: url.into(),
            tile: None,
        }
    }
}

fn load(client: &Client, path: &str) -> Option<image::RgbaImage> {
    let url = client.resolve(path).ok()?;
    let bytes = client.bytes(url, 12 * 1024 * 1024).ok()?;
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    Some(if image.width() > 1920 || image.height() > 1920 {
        image.thumbnail(1920, 1920).into_rgba8()
    } else {
        image.into_rgba8()
    })
}

impl Image {
    fn request(&self) -> Option<Arc<Request>> {
        let pool = self.pool.upgrade()?;
        let mut cache = pool.cache.lock().unwrap();
        if let Some(i) = cache.entries.iter().position(|e| e.request.url == self.url) {
            let mut entry = cache.entries.remove(i)?;
            let request = entry.request.clone();
            if entry.retry.is_some_and(|at| Instant::now() >= at)
                && pool.queue.try_send(request.clone()).is_ok()
            {
                entry.retry = None;
            }
            cache.entries.push_back(entry);
            return Some(request);
        }
        let request = Arc::new(Request {
            url: self.url.clone(),
            pixels: Pixels::new(),
            hue: OnceLock::new(),
        });
        pool.queue.try_send(request.clone()).ok()?;
        cache.entries.push_back(Entry {
            request: request.clone(),
            retry: None,
            size: 0,
        });
        cache.trim();
        Some(request)
    }

    pub fn pixels(&self) -> Option<Pixels> {
        Some(self.request()?.pixels.clone())
    }

    pub fn hue(&self) -> Option<f32> {
        self.request()?.hue.get().copied()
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
    fn cache_is_bounded_even_if_the_view_never_asks_again() {
        let mut cache = Cache::default();
        for n in 0..8 {
            let request = Arc::new(Request {
                url: n.to_string(),
                pixels: Pixels::new(),
                hue: OnceLock::new(),
            });
            cache.entries.push_back(Entry {
                request: request.clone(),
                size: 0,
                retry: None,
            });
            cache.complete(&request, BUDGET / 4);
        }
        assert_eq!(cache.entries.len(), 4);
        assert_eq!(cache.bytes, BUDGET);
        assert_eq!(cache.entries[0].request.url, "4");
        let failed = cache.entries[0].request.clone();
        cache.complete(&failed, 0);
        assert!(cache.entries[0].retry.is_some());
        assert_eq!(cache.bytes, 3 * BUDGET / 4);
    }
}
