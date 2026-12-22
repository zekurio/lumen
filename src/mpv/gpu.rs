//! Draws frames with OpenGL into 10-bit dmabufs that Rune samples without a copy.
//!
//! libmpv has no Vulkan renderer, so this makes an OpenGL context on the GPU Rune draws the
//! window with. EGL and GBM load at run time. Without them, or on a driver that cannot share
//! buffers, the video is drawn on the CPU instead.

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::Path;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Once, OnceLock};
use std::thread::Thread;

use rune::native_surface::linux::{
    DRM_FORMAT_ABGR2101010, Dmabuf, DmabufBuffer, DmabufPlane, import_formats, import_target,
};
use rune::native_surface::{ColorGamut, ColorInfo, Transfer};

use super::render::{Param, Target};

/// Rune keeps the frame on screen and may still read the one before it. libmpv draws a third
/// while a fourth waits its turn.
const BUFFERS: usize = 4;

const EGL_PLATFORM_GBM: c_uint = 0x31D7;
const EGL_OPENGL_API: c_uint = 0x30A2;
const EGL_CONTEXT_MAJOR_VERSION: c_int = 0x3098;
const EGL_CONTEXT_MINOR_VERSION: c_int = 0x30FB;
const EGL_WIDTH: c_int = 0x3057;
const EGL_HEIGHT: c_int = 0x3056;
const EGL_NONE: c_int = 0x3038;
const EGL_LINUX_DMA_BUF: c_uint = 0x3270;
const EGL_LINUX_DRM_FOURCC: c_int = 0x3271;
/// The fd, offset, pitch and the two halves of the modifier of each plane.
const EGL_PLANES: [[c_int; 5]; 4] = [
    [0x3272, 0x3273, 0x3274, 0x3443, 0x3444],
    [0x3275, 0x3276, 0x3277, 0x3445, 0x3446],
    [0x3278, 0x3279, 0x327A, 0x3447, 0x3448],
    [0x3440, 0x3441, 0x3442, 0x3449, 0x344A],
];
const GBM_BO_USE_RENDERING: u32 = 1 << 2;
const GL_TEXTURE_2D: c_uint = 0x0DE1;
const GL_FRAMEBUFFER: c_uint = 0x8D40;
const GL_COLOR_ATTACHMENT0: c_uint = 0x8CE0;
const GL_FRAMEBUFFER_COMPLETE: c_uint = 0x8CD5;
const GL_RGB10_A2: c_int = 0x8059;

#[link(name = "dl")]
unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// Declares C functions found by name at run time.
macro_rules! functions {
    ($table:ident { $($name:ident($($arg:ty),*) $(-> $ret:ty)?;)* }) => {
        #[allow(non_snake_case)]
        struct $table { $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)* }

        impl $table {
            /// # Safety
            /// `find` returns null or the C function of that name.
            #[allow(non_snake_case)]
            unsafe fn load(find: impl Fn(&CStr) -> *mut c_void) -> Result<Self, String> {
                $(
                    let name = concat!(stringify!($name), "\0");
                    let found = find(CStr::from_bytes_with_nul(name.as_bytes()).unwrap());
                    if found.is_null() {
                        return Err(concat!("missing ", stringify!($name)).into());
                    }
                    // SAFETY: the declarations match the C headers, and a function pointer is
                    // as large as a data pointer everywhere Linux runs.
                    let $name = unsafe {
                        std::mem::transmute::<
                            *mut c_void,
                            unsafe extern "C" fn($($arg),*) $(-> $ret)?,
                        >(found)
                    };
                )*
                Ok(Self { $($name,)* })
            }
        }
    };
}

functions!(Gbm {
    gbm_create_device(c_int) -> *mut c_void;
    gbm_device_destroy(*mut c_void);
    gbm_bo_create_with_modifiers2(*mut c_void, u32, u32, u32, *const u64, c_uint, u32) -> *mut c_void;
    gbm_bo_destroy(*mut c_void);
    gbm_bo_get_modifier(*mut c_void) -> u64;
    gbm_bo_get_plane_count(*mut c_void) -> c_int;
    gbm_bo_get_fd_for_plane(*mut c_void, c_int) -> c_int;
    gbm_bo_get_offset(*mut c_void, c_int) -> u32;
    gbm_bo_get_stride_for_plane(*mut c_void, c_int) -> u32;
});

functions!(Egl {
    eglGetProcAddress(*const c_char) -> *mut c_void;
    eglGetPlatformDisplay(c_uint, *mut c_void, *const isize) -> *mut c_void;
    eglInitialize(*mut c_void, *mut c_int, *mut c_int) -> c_uint;
    eglTerminate(*mut c_void) -> c_uint;
    eglBindAPI(c_uint) -> c_uint;
    eglCreateContext(*mut c_void, *mut c_void, *mut c_void, *const c_int) -> *mut c_void;
    eglDestroyContext(*mut c_void, *mut c_void) -> c_uint;
    eglMakeCurrent(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> c_uint;
    eglReleaseThread() -> c_uint;
});

functions!(Gl {
    eglCreateImageKHR(*mut c_void, *mut c_void, c_uint, *mut c_void, *const c_int) -> *mut c_void;
    eglDestroyImageKHR(*mut c_void, *mut c_void) -> c_uint;
    eglQueryDmaBufModifiersEXT(*mut c_void, c_int, c_int, *mut u64, *mut c_uint, *mut c_int) -> c_uint;
    glEGLImageTargetTexture2DOES(c_uint, *mut c_void);
    glGenTextures(c_int, *mut c_uint);
    glDeleteTextures(c_int, *const c_uint);
    glBindTexture(c_uint, c_uint);
    glGenFramebuffers(c_int, *mut c_uint);
    glDeleteFramebuffers(c_int, *const c_uint);
    glBindFramebuffer(c_uint, c_uint);
    glFramebufferTexture2D(c_uint, c_uint, c_uint, c_uint, c_int);
    glCheckFramebufferStatus(c_uint) -> c_uint;
    glFinish();
});

struct Api {
    gbm: Gbm,
    egl: Egl,
    gl: Gl,
}

/// The libraries stay loaded for the life of the process.
fn api() -> Result<&'static Api, String> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    let library = |name: &CStr| {
        // SAFETY: the name is NUL-terminated. 2 is RTLD_NOW.
        let library = unsafe { dlopen(name.as_ptr(), 2) };
        if library.is_null() {
            return Err(format!("{} is not installed", name.to_string_lossy()));
        }
        Ok(library)
    };
    API.get_or_init(|| {
        let (gbm, egl) = (library(c"libgbm.so.1")?, library(c"libEGL.so.1")?);
        // SAFETY: both libraries are open and dlsym returns null or the named function. EGL
        // resolves its own extensions and all of OpenGL the same way.
        unsafe {
            let gbm = Gbm::load(|name| dlsym(gbm, name.as_ptr()))?;
            let egl = Egl::load(|name| dlsym(egl, name.as_ptr()))?;
            let gl = Gl::load(|name| (egl.eglGetProcAddress)(name.as_ptr()))?;
            Ok(Api { gbm, egl, gl })
        }
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Set once drawing on the GPU has failed. Videos opened later are drawn on the CPU.
static BROKEN: AtomicBool = AtomicBool::new(false);

pub(super) fn give_up(why: &str) {
    if !BROKEN.swap(true, Ordering::AcqRel) {
        eprintln!("lumen: drawing video on the CPU, {why}");
    }
}

/// Whether videos are drawn on the GPU. The first call tries it out.
pub(super) fn usable() -> bool {
    static TRIAL: Once = Once::new();
    TRIAL.call_once(|| {
        if let Some(mut gpu) = open()
            && let Err(why) = gpu.add_buffer([64, 64])
        {
            give_up(&why);
        }
    });
    !BROKEN.load(Ordering::Acquire) && import_target().is_some_and(|t| t.render_node.is_some())
}

/// An OpenGL context on the GPU that draws Rune's window. `None` without a window, as in a
/// headless run, and once the GPU has failed.
pub(super) fn open() -> Option<Gpu> {
    if BROKEN.load(Ordering::Acquire) {
        return None;
    }
    let node = import_target()?.render_node?;
    let formats = import_formats();
    match Gpu::new(Path::new(&node), |modifier| {
        formats.contains(&(DRM_FORMAT_ABGR2101010, modifier))
    }) {
        Ok(gpu) => Some(gpu),
        Err(why) => {
            give_up(&why);
            None
        }
    }
}

/// An OpenGL context, current on the thread that made it, and the buffers it draws into.
pub(super) struct Gpu {
    api: &'static Api,
    buffers: Vec<Buffer>,
    modifiers: Vec<u64>,
    context: *mut c_void,
    display: *mut c_void,
    device: *mut c_void,
    // Closed last. GBM, EGL and libmpv's hardware decoding all borrow it.
    node: File,
}

impl Gpu {
    /// `importable` says which buffer layouts the reader takes.
    pub fn new(node: &Path, importable: impl Fn(u64) -> bool) -> Result<Self, String> {
        let api = api()?;
        let node = File::options()
            .read(true)
            .write(true)
            .open(node)
            .map_err(|why| format!("{} did not open ({why})", node.display()))?;
        let mut gpu = Self {
            api,
            buffers: Vec::new(),
            modifiers: Vec::new(),
            context: ptr::null_mut(),
            display: ptr::null_mut(),
            device: ptr::null_mut(),
            node,
        };
        let version = [
            EGL_CONTEXT_MAJOR_VERSION,
            3,
            EGL_CONTEXT_MINOR_VERSION,
            3,
            EGL_NONE,
        ];
        // SAFETY: each call gets the live objects made by the ones before it and a terminated
        // attribute list. `drop` releases whatever was made when one fails.
        unsafe {
            gpu.device = (api.gbm.gbm_create_device)(gpu.node.as_raw_fd());
            if gpu.device.is_null() {
                return Err("GBM has no driver for this GPU".into());
            }
            let display =
                (api.egl.eglGetPlatformDisplay)(EGL_PLATFORM_GBM, gpu.device, ptr::null());
            if display.is_null()
                || (api.egl.eglInitialize)(display, ptr::null_mut(), ptr::null_mut()) == 0
            {
                return Err("EGL has no driver for this GPU".into());
            }
            gpu.display = display;
            (api.egl.eglBindAPI)(EGL_OPENGL_API);
            gpu.context = (api.egl.eglCreateContext)(
                display,
                ptr::null_mut(),
                ptr::null_mut(),
                version.as_ptr(),
            );
            if gpu.context.is_null()
                || (api.egl.eglMakeCurrent)(display, ptr::null_mut(), ptr::null_mut(), gpu.context)
                    == 0
            {
                return Err("OpenGL 3.3 is not available".into());
            }
        }
        gpu.modifiers = gpu.renderable();
        gpu.modifiers.retain(|modifier| importable(*modifier));
        if gpu.modifiers.is_empty() {
            return Err("OpenGL and Vulkan share no 10-bit buffer layout".into());
        }
        Ok(gpu)
    }

    /// The buffer layouts OpenGL can draw into.
    fn renderable(&self) -> Vec<u64> {
        let query = self.api.gl.eglQueryDmaBufModifiersEXT;
        let format = DRM_FORMAT_ABGR2101010 as c_int;
        let mut count = 0;
        // SAFETY: a zero capacity makes EGL write only the count.
        let known = unsafe {
            query(
                self.display,
                format,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                &mut count,
            )
        };
        if known == 0 || count <= 0 {
            return Vec::new();
        }
        let mut modifiers = vec![0_u64; count as usize];
        let mut sample_only = vec![0_u32; count as usize];
        // SAFETY: both arrays hold the `count` entries EGL is told they do.
        let known = unsafe {
            query(
                self.display,
                format,
                count,
                modifiers.as_mut_ptr(),
                sample_only.as_mut_ptr(),
                &mut count,
            )
        };
        if known == 0 {
            return Vec::new();
        }
        modifiers
            .into_iter()
            .zip(sample_only)
            .take(count.max(0) as usize)
            .filter_map(|(modifier, sample_only)| (sample_only == 0).then_some(modifier))
            .collect()
    }

    /// Hands `create` what libmpv needs to draw with this context. libmpv copies all of it.
    pub fn with_params<T>(&mut self, create: impl FnOnce(&mut [Param]) -> T) -> T {
        #[repr(C)]
        struct Init {
            get_proc_address: extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
            ctx: *mut c_void,
        }
        #[repr(C)]
        struct Drm {
            fd: c_int,
            crtc_id: c_int,
            connector_id: c_int,
            atomic_request: *mut c_void,
            render_fd: c_int,
        }
        extern "C" fn resolve(_: *mut c_void, name: *const c_char) -> *mut c_void {
            // SAFETY: libmpv passes a NUL-terminated name.
            api().map_or(ptr::null_mut(), |api| unsafe {
                (api.egl.eglGetProcAddress)(name)
            })
        }
        let mut init = Init {
            get_proc_address: resolve,
            ctx: ptr::null_mut(),
        };
        // VA-API opens the GPU through this descriptor.
        let mut drm = Drm {
            fd: -1,
            crtc_id: -1,
            connector_id: -1,
            atomic_request: ptr::null_mut(),
            render_fd: self.node.as_raw_fd(),
        };
        create(&mut [
            Param::string(1, c"opengl"),
            Param::value(16, &mut drm),
            Param::value(2, &mut init),
            Param::END,
        ])
    }

    fn add_buffer(&mut self, size: [u32; 2]) -> Result<(), String> {
        self.buffers.push(Buffer::new(self, size)?);
        Ok(())
    }

    /// Draws a frame, or returns `None` when Rune still holds every buffer. Rune returning one
    /// unparks `waiting`.
    pub fn draw(
        &mut self,
        target: Target,
        waiting: &Thread,
        render: impl FnOnce(&mut [Param]) -> Result<(), String>,
    ) -> Result<Option<Dmabuf>, String> {
        #[repr(C)]
        struct Framebuffer {
            name: c_int,
            width: c_int,
            height: c_int,
            format: c_int,
        }
        if BROKEN.load(Ordering::Acquire) {
            return Err("Rune could not read the last frame.".into());
        }
        let size = [target.width, target.height];
        self.buffers.retain(|b| b.size == size || b.held());
        let index = match self.buffers.iter().position(|b| !b.held()) {
            Some(index) => index,
            None if self.buffers.len() < BUFFERS => {
                self.add_buffer(size)?;
                self.buffers.len() - 1
            }
            None => return Ok(None),
        };
        let buffer = &self.buffers[index];
        let mut framebuffer = Framebuffer {
            name: buffer.framebuffer as c_int,
            width: size[0] as c_int,
            height: size[1] as c_int,
            format: GL_RGB10_A2,
        };
        let mut depth: c_int = 10;
        render(&mut [
            Param::value(3, &mut framebuffer),
            Param::value(5, &mut depth),
            Param::END,
        ])?;
        // Rune samples the buffer as soon as it has it. Waiting here keeps the window from
        // waiting for the video.
        // SAFETY: the context is current on this thread.
        unsafe { (self.api.gl.glFinish)() };

        let lease = buffer.lend(waiting);
        let frame = Dmabuf::new(buffer.shared.clone().ok_or("Missing video buffer.")?).on_read(
            move |read| {
                if let Err(why) = read {
                    give_up(&why);
                }
                drop(lease);
            },
        );
        Ok(Some(match target.hdr {
            Some(peak) => frame
                .with_color(ColorInfo {
                    transfer: Transfer::Pq,
                    gamut: ColorGamut::Bt2020,
                    ..ColorInfo::default()
                })
                .with_hdr_peak_nits(peak),
            None => frame.with_color(ColorInfo::default()),
        }))
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.buffers.clear();
        // SAFETY: this thread made these objects and nothing else uses them. The buffers that
        // drew with them are gone. EGL ignores a null context.
        unsafe {
            if !self.display.is_null() {
                let none = ptr::null_mut();
                (self.api.egl.eglMakeCurrent)(self.display, none, none, none);
                if !self.context.is_null() {
                    (self.api.egl.eglDestroyContext)(self.display, self.context);
                }
                (self.api.egl.eglTerminate)(self.display);
                (self.api.egl.eglReleaseThread)();
            }
            if !self.device.is_null() {
                (self.api.gbm.gbm_device_destroy)(self.device);
            }
        }
    }
}

/// One dmabuf as OpenGL draws into it and as Rune reads it.
struct Buffer {
    api: &'static Api,
    display: *mut c_void,
    size: [u32; 2],
    memory: *mut c_void,
    image: *mut c_void,
    texture: c_uint,
    framebuffer: c_uint,
    shared: Option<Arc<DmabufBuffer>>,
    lent: Arc<AtomicBool>,
}

impl Buffer {
    fn new(gpu: &Gpu, size: [u32; 2]) -> Result<Self, String> {
        let Api { gbm, gl, .. } = gpu.api;
        let mut buffer = Self {
            api: gpu.api,
            display: gpu.display,
            size,
            memory: ptr::null_mut(),
            image: ptr::null_mut(),
            texture: 0,
            framebuffer: 0,
            shared: None,
            lent: Arc::default(),
        };
        // SAFETY: the device is live and the array holds as many modifiers as it is told.
        buffer.memory = unsafe {
            (gbm.gbm_bo_create_with_modifiers2)(
                gpu.device,
                size[0],
                size[1],
                DRM_FORMAT_ABGR2101010,
                gpu.modifiers.as_ptr(),
                gpu.modifiers.len() as c_uint,
                GBM_BO_USE_RENDERING,
            )
        };
        if buffer.memory.is_null() {
            return Err("the GPU has no room for video frames".into());
        }
        // SAFETY: the buffer object is live.
        let (count, modifier) = unsafe {
            (
                (gbm.gbm_bo_get_plane_count)(buffer.memory),
                (gbm.gbm_bo_get_modifier)(buffer.memory),
            )
        };
        let mut planes = Vec::new();
        let mut attributes = vec![
            EGL_WIDTH,
            size[0] as c_int,
            EGL_HEIGHT,
            size[1] as c_int,
            EGL_LINUX_DRM_FOURCC,
            DRM_FORMAT_ABGR2101010 as c_int,
        ];
        for (plane, names) in (0..count).zip(EGL_PLANES) {
            // SAFETY: the plane exists. GBM returns a descriptor the caller owns, or -1.
            let (fd, offset, stride) = unsafe {
                let fd = (gbm.gbm_bo_get_fd_for_plane)(buffer.memory, plane);
                if fd < 0 {
                    return Err("the GPU driver cannot share video frames".into());
                }
                (
                    OwnedFd::from_raw_fd(fd),
                    (gbm.gbm_bo_get_offset)(buffer.memory, plane),
                    (gbm.gbm_bo_get_stride_for_plane)(buffer.memory, plane),
                )
            };
            let values = [
                fd.as_raw_fd(),
                offset as c_int,
                stride as c_int,
                modifier as c_int,
                (modifier >> 32) as c_int,
            ];
            attributes.extend(names.into_iter().zip(values).flat_map(<[c_int; 2]>::from));
            planes.push(DmabufPlane {
                fd,
                offset,
                stride,
                modifier,
            });
        }
        attributes.push(EGL_NONE);
        // SAFETY: the display is live, the list is terminated and its descriptors are open.
        // EGL takes its own references to them. The context is current on this thread, and
        // libmpv expects the bindings to be reset to zero.
        let status = unsafe {
            buffer.image = (gl.eglCreateImageKHR)(
                gpu.display,
                ptr::null_mut(),
                EGL_LINUX_DMA_BUF,
                ptr::null_mut(),
                attributes.as_ptr(),
            );
            if buffer.image.is_null() {
                return Err("OpenGL cannot draw into shared video frames".into());
            }
            (gl.glGenTextures)(1, &mut buffer.texture);
            (gl.glBindTexture)(GL_TEXTURE_2D, buffer.texture);
            (gl.glEGLImageTargetTexture2DOES)(GL_TEXTURE_2D, buffer.image);
            (gl.glBindTexture)(GL_TEXTURE_2D, 0);
            (gl.glGenFramebuffers)(1, &mut buffer.framebuffer);
            (gl.glBindFramebuffer)(GL_FRAMEBUFFER, buffer.framebuffer);
            (gl.glFramebufferTexture2D)(
                GL_FRAMEBUFFER,
                GL_COLOR_ATTACHMENT0,
                GL_TEXTURE_2D,
                buffer.texture,
                0,
            );
            let status = (gl.glCheckFramebufferStatus)(GL_FRAMEBUFFER);
            (gl.glBindFramebuffer)(GL_FRAMEBUFFER, 0);
            status
        };
        if status != GL_FRAMEBUFFER_COMPLETE {
            return Err("OpenGL cannot draw into shared video frames".into());
        }
        buffer.shared = Some(Arc::new(DmabufBuffer::from_planes(
            planes,
            size,
            DRM_FORMAT_ABGR2101010,
        )?));
        Ok(buffer)
    }

    fn held(&self) -> bool {
        self.lent.load(Ordering::Acquire)
    }

    fn lend(&self, waiting: &Thread) -> Lease {
        self.lent.store(true, Ordering::Release);
        Lease {
            lent: self.lent.clone(),
            waiting: waiting.clone(),
        }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: the context that made these is current on this thread. OpenGL ignores the
        // name zero. A frame Rune still shows keeps its own references to the memory.
        unsafe {
            (self.api.gl.glDeleteFramebuffers)(1, &self.framebuffer);
            (self.api.gl.glDeleteTextures)(1, &self.texture);
            if !self.image.is_null() {
                (self.api.gl.eglDestroyImageKHR)(self.display, self.image);
            }
            if !self.memory.is_null() {
                (self.api.gbm.gbm_bo_destroy)(self.memory);
            }
        }
    }
}

/// Rune's hold on a buffer. It ends when Rune has read the frame or drops it unread.
struct Lease {
    lent: Arc<AtomicBool>,
    waiting: Thread,
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.lent.store(false, Ordering::Release);
        self.waiting.unpark();
    }
}

#[cfg(test)]
impl Gpu {
    /// The red, green, blue and alpha codes the last frame holds at a point, counted from the
    /// start of the buffer.
    pub fn pixel(&self, x: i32, y: i32) -> [f32; 4] {
        type ReadPixels =
            unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_uint, c_uint, *mut c_void);
        let mut packed = 0_u32;
        // SAFETY: the context is current and `packed` holds the one pixel that is read.
        unsafe {
            let read = (self.api.egl.eglGetProcAddress)(c"glReadPixels".as_ptr());
            let read = std::mem::transmute::<*mut c_void, ReadPixels>(read);
            (self.api.gl.glBindFramebuffer)(GL_FRAMEBUFFER, self.buffers[0].framebuffer);
            // GL_RGBA, GL_UNSIGNED_INT_2_10_10_10_REV
            read(
                x,
                y,
                1,
                1,
                0x1908,
                0x8368,
                ptr::from_mut(&mut packed).cast(),
            );
            (self.api.gl.glBindFramebuffer)(GL_FRAMEBUFFER, 0);
        }
        let code = |shift: u32| (packed >> shift & 1023) as f32 / 1023.;
        [code(0), code(10), code(20), (packed >> 30) as f32 / 3.]
    }
}
