//! The thread that turns decoded pictures into frames for Rune.
//!
//! It draws on the GPU where Rune can read the result, and otherwise on the CPU. Only this
//! thread calls libmpv's render functions. It never calls the client API, which could deadlock.

use std::ffi::{CStr, c_int, c_void};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use crate::i18n::tr;
use rune::NativeSurface;
use rune::native_surface::{ByteFrame, Format, PlaneRecycler};

#[cfg(not(windows))]
use super::gpu;
use super::{Handle, check};

#[repr(C)]
pub(super) struct Context {
    _opaque: [u8; 0],
}

#[repr(C)]
pub(super) struct Param {
    pub kind: c_int,
    pub data: *mut c_void,
}

unsafe extern "C" {
    fn mpv_render_context_create(
        out: *mut *mut Context,
        mpv: *mut Handle,
        params: *mut Param,
    ) -> c_int;
    fn mpv_render_context_set_update_callback(
        ctx: *mut Context,
        callback: Option<extern "C" fn(*mut c_void)>,
        data: *mut c_void,
    );
    fn mpv_render_context_update(ctx: *mut Context) -> u64;
    fn mpv_render_context_render(ctx: *mut Context, params: *mut Param) -> c_int;
    fn mpv_render_context_free(ctx: *mut Context);
}

impl Param {
    pub const END: Self = Self {
        kind: 0,
        data: ptr::null_mut(),
    };
    pub fn string(kind: c_int, value: &'static CStr) -> Self {
        Self {
            kind,
            data: value.as_ptr().cast_mut().cast(),
        }
    }
    pub fn value<T>(kind: c_int, value: &mut T) -> Self {
        Self {
            kind,
            data: ptr::from_mut(value).cast(),
        }
    }
}

/// What the next frame looks like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Target {
    pub width: u32,
    pub height: u32,
    /// The brightest the video gets in cd/m² when libmpv writes BT.2020 PQ, `None` for SDR.
    pub hdr: Option<f32>,
}

/// The target, and a count of how often it changed. It is missing until libmpv knows the video,
/// and while its options are being changed, so a frame is never labelled with a colour space it
/// was not drawn in.
type Revision = (u64, Option<Target>);

struct Shared {
    target: Mutex<Revision>,
    frames: AtomicU64,
    /// When the first frame went to Rune.
    first: OnceLock<Instant>,
    stopped: AtomicBool,
}

impl Shared {
    fn target(&self) -> MutexGuard<'_, Revision> {
        self.target.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// How long to wait for Rune to show the first frame. It never shows one in a hidden window.
const PATIENCE: Duration = Duration::from_millis(250);

pub(super) struct Renderer {
    shared: Arc<Shared>,
    surface: NativeSurface,
    generation: u64,
    worker: thread::JoinHandle<()>,
    /// Whether frames are drawn on the GPU, which is where HDR output and hardware decoding work.
    pub gpu: bool,
}

/// Carries the client to the render thread.
struct Core(NonNull<Handle>);

// SAFETY: libmpv's client handle may be used from any thread. `Mpv::drop` joins the render
// thread before it destroys the client.
unsafe impl Send for Core {}

impl Renderer {
    /// Starts the thread and waits until libmpv has somewhere to draw. A file opened before
    /// that would play without a picture. `gpu` is false to draw on the CPU regardless.
    pub fn start(
        core: NonNull<Handle>,
        surface: NativeSurface,
        generation: u64,
        gpu: bool,
    ) -> Result<Self, String> {
        let shared = Arc::new(Shared {
            target: Mutex::new((0, None)),
            frames: AtomicU64::new(0),
            first: OnceLock::new(),
            stopped: AtomicBool::new(false),
        });
        let state = shared.clone();
        let output = surface.clone();
        let core = Core(core);
        let (ready, started) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("lumen-video".into())
            .spawn(move || {
                let core = core;
                match Video::new(core.0, gpu) {
                    Ok(video) => {
                        let _ = ready.send(Ok(video.gpu()));
                        video.run(&state, &output, generation);
                    }
                    Err(why) => {
                        let _ = ready.send(Err(why));
                    }
                }
            })
            .map_err(|_| tr("player_error.renderer"))?;
        let gpu = started
            .recv()
            .map_err(|_| tr("player_error.renderer"))
            .map_err(String::from)??;
        Ok(Self {
            shared,
            surface,
            generation,
            worker,
            gpu,
        })
    }

    /// The largest frame worth drawing. The CPU cannot keep up with more than 1080p.
    pub fn limit(&self) -> (f64, f64) {
        if self.gpu {
            (4096., 2304.)
        } else {
            (1920., 1080.)
        }
    }

    /// Changes what frames look like. `apply` sets the matching libmpv options and returns what
    /// they amount to. No frame is published while it runs.
    pub fn retarget(&self, target: Target, apply: impl FnOnce() -> Target) {
        let revision = {
            let mut current = self.shared.target();
            if current.1 == Some(target) {
                return;
            }
            *current = (current.0 + 1, None);
            current.0
        };
        // The render thread must not wait for a lock here. libmpv may be waiting for it.
        let target = apply();
        *self.shared.target() = (revision, Some(target));
        self.worker.thread().unpark();
    }

    #[cfg(any(test, all(debug_assertions, not(windows))))]
    pub fn frames(&self) -> u64 {
        self.shared.frames.load(Ordering::Acquire)
    }

    /// Whether the first frame is on screen. Rune spends a few frames getting ready for it.
    pub fn shown(&self) -> bool {
        self.shared.first.get().is_some_and(|first| {
            let drawn = self.surface.timing().map(|t| t.frame_id >> 32);
            drawn == Some(self.generation) || first.elapsed() > PATIENCE
        })
    }

    pub fn failed(&self) -> bool {
        self.worker.is_finished()
    }

    pub fn stop(self) {
        self.shared.stopped.store(true, Ordering::Release);
        self.worker.thread().unpark();
        let _ = self.worker.join();
    }
}

enum Backend {
    Software(Arc<Pool>),
    #[cfg(not(windows))]
    Gpu(Box<gpu::Gpu>),
}

/// libmpv's render context with the memory it draws into. It stays on the thread that made it.
struct Video {
    // Freed in `drop`, before the backend it draws with.
    ctx: NonNull<Context>,
    #[cfg_attr(windows, allow(dead_code))]
    callback: Box<thread::Thread>,
    backend: Backend,
}

extern "C" fn wake_render(data: *mut c_void) {
    // SAFETY: the pointer names a stable boxed Thread in Video, kept live
    // through unregistering the callback and freeing the context.
    unsafe {
        (&*data.cast::<thread::Thread>()).unpark();
    }
}

/// # Safety
/// `params` ends with `Param::END`, and everything it points to is live and of the type libmpv
/// documents for its kind.
unsafe fn create(core: NonNull<Handle>, params: &mut [Param]) -> Result<NonNull<Context>, String> {
    let mut raw = ptr::null_mut();
    // SAFETY: the client is live and the caller vouches for params. mpv writes one pointer.
    check(unsafe { mpv_render_context_create(&mut raw, core.as_ptr(), params.as_mut_ptr()) })?;
    NonNull::new(raw).ok_or_else(|| "Missing video context.".into())
}

impl Video {
    #[cfg_attr(windows, allow(unused_variables))]
    fn new(core: NonNull<Handle>, gpu: bool) -> Result<Self, String> {
        #[cfg(not(windows))]
        if gpu && let Some(mut gpu) = gpu::open() {
            // SAFETY: `gpu` owns what the parameters point to and outlives the context.
            let made = gpu.with_params(|params| unsafe { create(core, params) });
            match made {
                Ok(ctx) => return Ok(Self::with(ctx, Backend::Gpu(Box::new(gpu)))),
                Err(why) => gpu::give_up(&why),
            }
        }
        let mut params = [Param::string(1, c"sw"), Param::END];
        // SAFETY: the only parameter is a static string.
        let ctx = unsafe { create(core, &mut params) }?;
        Ok(Self::with(ctx, Backend::Software(Arc::default())))
    }

    fn with(ctx: NonNull<Context>, backend: Backend) -> Self {
        let mut callback = Box::new(thread::current());
        // SAFETY: the callback only unparks this thread, and the boxed
        // pointer remains valid until after Video::drop unregisters it.
        unsafe {
            mpv_render_context_set_update_callback(
                ctx.as_ptr(),
                Some(wake_render),
                ptr::from_mut(&mut *callback).cast(),
            )
        };
        Self {
            ctx,
            callback,
            backend,
        }
    }

    fn gpu(&self) -> bool {
        !matches!(self.backend, Backend::Software(_))
    }

    /// Has the next video drawn on the CPU if this one was drawn on the GPU.
    #[cfg_attr(windows, allow(unused_variables))]
    fn give_up(&self, why: &str) {
        #[cfg(not(windows))]
        if self.gpu() {
            gpu::give_up(why);
        }
    }

    fn run(mut self, shared: &Shared, surface: &NativeSurface, generation: u64) {
        let mut count = 0;
        // The revision on screen, and whether a frame is still owed.
        let mut shown = 0;
        let mut due = false;
        while !shared.stopped.load(Ordering::Acquire) {
            // SAFETY: only this thread accesses the live render context.
            let flags = unsafe { mpv_render_context_update(self.ctx.as_ptr()) };
            due |= flags & 1 != 0;
            // Only the Linux frames report this themselves.
            #[cfg(target_os = "macos")]
            if self.gpu()
                && let Some(why) = surface.last_error()
            {
                gpu::give_up(&why);
                break;
            }
            let current = *shared.target();
            if flags & 1 != 0 && current.1.is_none() {
                self.take();
            }
            if let (revision, Some(target)) = current
                && (due || count > 0 && revision != shown)
            {
                let frame = match self.draw(target) {
                    Ok(Some(frame)) => frame,
                    // Rune still holds every buffer. Returning one unparks this thread.
                    Ok(None) => {
                        due = true;
                        thread::park();
                        continue;
                    }
                    Err(why) => {
                        self.give_up(&why);
                        break;
                    }
                };
                if *shared.target() != current {
                    // The options changed under this frame. Draw it again.
                    due = true;
                    continue;
                }
                if let Err(why) = frame.push(surface, (generation << 32) | (count + 1)) {
                    self.give_up(&why);
                    break;
                }
                count += 1;
                shown = revision;
                due = false;
                shared.frames.store(count, Ordering::Release);
                shared.first.get_or_init(Instant::now);
            }
            // An unpark between the update call and park is retained.
            thread::park();
        }
    }

    /// Accepts a frame without drawing it. libmpv changes no option while one waits. The next
    /// `draw` shows it.
    fn take(&self) {
        let (mut skip, mut block): (c_int, c_int) = (1, 0);
        let mut params = [
            Param::value(13, &mut skip),
            Param::value(12, &mut block),
            Param::END,
        ];
        // SAFETY: only this thread uses the live context. SKIP_RENDERING and
        // BLOCK_FOR_TARGET_TIME point at ints that outlive the call.
        let _ = unsafe { mpv_render_context_render(self.ctx.as_ptr(), params.as_mut_ptr()) };
    }

    fn draw(&mut self, target: Target) -> Result<Option<Frame>, String> {
        let ctx = self.ctx;
        let render = |params: &mut [Param]| {
            // SAFETY: only this thread uses the live context. Both backends end the list and
            // keep what it points to alive until this returns.
            check(unsafe { mpv_render_context_render(ctx.as_ptr(), params.as_mut_ptr()) })
        };
        match &mut self.backend {
            Backend::Software(pool) => software(pool, target, render).map(Some),
            #[cfg(not(windows))]
            Backend::Gpu(gpu) => Ok(gpu.draw(target, &self.callback, render)?.map(Frame::Shared)),
        }
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        // SAFETY: this is the only owner. Disconnect while callback storage
        // is alive, then destroy the context before the client can be freed.
        // The GPU backend's OpenGL context is still current on this thread.
        unsafe {
            mpv_render_context_set_update_callback(self.ctx.as_ptr(), None, ptr::null_mut());
            mpv_render_context_free(self.ctx.as_ptr());
        }
    }
}

enum Frame {
    Bytes(ByteFrame, Arc<Pool>),
    #[cfg(not(windows))]
    Shared(gpu::Shared),
}

impl Frame {
    fn push(self, surface: &NativeSurface, id: u64) -> Result<(), String> {
        match self {
            Self::Bytes(frame, pool) => surface.push_bytes_with_recycler(frame, id, pool),
            #[cfg(target_os = "linux")]
            Self::Shared(frame) => surface.push_dmabuf(frame, id),
            #[cfg(target_os = "macos")]
            Self::Shared(frame) => surface.push(frame, id),
        }
    }
}

/// Frame buffers Rune has finished with. A new one costs a page fault every 4 KiB.
#[derive(Default)]
struct Pool(Mutex<Vec<Vec<u8>>>);

impl Pool {
    fn take(&self, len: usize) -> Vec<u8> {
        let mut free = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        free.retain(|bytes| bytes.len() == len);
        free.pop().unwrap_or_else(|| vec![0; len])
    }
}

impl PlaneRecycler for Pool {
    fn recycle(&self, [bytes, _]: [Vec<u8>; 2]) {
        let mut free = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if free.len() < 3 {
            free.push(bytes);
        }
    }
}

fn software(
    pool: &Arc<Pool>,
    Target { width, height, .. }: Target,
    render: impl FnOnce(&mut [Param]) -> Result<(), String>,
) -> Result<Frame, String> {
    let mut size = [width as c_int, height as c_int];
    let mut stride = width as usize * 4;
    let mut bytes = pool.take(stride * height as usize);
    if !(bytes.as_ptr() as usize).is_multiple_of(4) {
        return Err("Unaligned video buffer.".into());
    }
    // MPV_RENDER_PARAM_SW_* take int[2], a static format, a size_t stride, and an aligned,
    // uniquely owned stride*height buffer, bounded to 1920x1080 by `limit`.
    render(&mut [
        Param::value(17, &mut size),
        Param::string(18, c"bgr0"),
        Param::value(19, &mut stride),
        Param {
            kind: 20,
            data: bytes.as_mut_ptr().cast(),
        },
        Param::END,
    ])?;
    // bgr0's fourth byte is unspecified. Rune expects opaque BGRA.
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    Ok(Frame::Bytes(
        ByteFrame::new(
            width,
            height,
            Format::Bgra,
            Default::default(),
            [bytes, Vec::new()],
        ),
        pool.clone(),
    ))
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    use crate::mpv::Mpv;

    /// Decodes two flat 10-bit halves, 0.75 above 0.2, and checks that the GPU drew the same.
    fn draw_halves(mut gpu: gpu::Gpu, options: [(&CStr, &str); 3], target: Target) -> Video {
        let path = std::env::temp_dir().join(format!("lumen-{}.y4m", uuid::Uuid::new_v4()));
        let luma = |code: f32| ((64. + 876. * code).round() as u16).to_le_bytes();
        let mut file = b"YUV4MPEG2 W160 H90 F24:1 Ip A1:1 C420p10 XYSCSS=420P10\n".to_vec();
        for _ in 0..4 {
            file.extend(b"FRAME\n");
            file.extend(luma(0.75).repeat(160 * 45));
            file.extend(luma(0.2).repeat(160 * 45));
            file.extend(512_u16.to_le_bytes().repeat(2 * 80 * 45));
        }
        std::fs::write(&path, file).unwrap();

        // Leaked, because the Video that is returned must not outlive it.
        let mpv = std::mem::ManuallyDrop::new(Mpv::new().unwrap());
        // SAFETY: `gpu` owns what the parameters point to and moves into the same Video.
        let ctx = gpu.with_params(|params| unsafe { create(mpv.core, params) });
        let mut video = Video::with(ctx.unwrap(), Backend::Gpu(Box::new(gpu)));
        for (name, value) in options {
            mpv.set(name, value).unwrap();
        }
        mpv.command(&["loadfile", path.to_str().unwrap()]).unwrap();

        let start = Instant::now();
        // SAFETY: this thread owns the live render context.
        while unsafe { mpv_render_context_update(video.ctx.as_ptr()) } & 1 == 0 {
            assert!(start.elapsed() < Duration::from_secs(10), "no frame");
            thread::sleep(Duration::from_millis(5));
        }
        video.draw(target).unwrap().unwrap();
        let Backend::Gpu(gpu) = &video.backend else {
            unreachable!()
        };
        for (y, expected) in [(5, 0.75), (84, 0.2)] {
            let [r, g, b, a] = gpu.pixel(80, y);
            for code in [r, g, b] {
                assert!((code - expected).abs() < 0.01, "row {y} holds {code}");
            }
            assert_eq!(a, 1.);
        }
        std::fs::remove_file(path).unwrap();
        video
    }

    /// Needs a GPU, which CI does not have.
    #[test]
    fn the_gpu_keeps_every_code_and_draws_upright() {
        let gpu = || {
            #[cfg(target_os = "macos")]
            return gpu::Gpu::new();
            #[cfg(target_os = "linux")]
            let node = std::fs::read_dir("/dev/dri")
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .find(|path| path.to_string_lossy().contains("renderD"))
                .ok_or("no GPU")?;
            #[cfg(target_os = "linux")]
            gpu::Gpu::new(&node, |_| true)
        };
        let sdr = Target {
            width: 160,
            height: 90,
            hdr: None,
        };
        // About 1000 and 2.5 cd/m².
        let hdr = Target {
            hdr: Some(1000.),
            ..sdr
        };
        match gpu() {
            Ok(gpu) => drop(draw_halves(
                gpu,
                [
                    (
                        c"vf",
                        "format=gamma=bt.1886:primaries=bt.709:colormatrix=bt.709",
                    ),
                    (c"target-trc", "auto"),
                    (c"target-prim", "auto"),
                ],
                sdr,
            )),
            Err(why) => {
                eprintln!("skipped, {why}");
                return;
            }
        }
        let mut video = draw_halves(
            gpu().unwrap(),
            [
                (
                    c"vf",
                    "format=gamma=pq:primaries=bt.2020:colormatrix=bt.2020-ncl",
                ),
                (c"target-trc", "pq"),
                (c"target-prim", "bt.2020"),
            ],
            hdr,
        );

        // Replacing a frame gives its buffer back, whatever its size.
        let surface = NativeSurface::new();
        for id in 0..12 {
            let target = Target {
                width: 160 + 16 * (id as u32 / 4),
                ..hdr
            };
            let frame = video.draw(target).unwrap().expect("a free buffer");
            frame.push(&surface, id).unwrap();
        }
    }
}
