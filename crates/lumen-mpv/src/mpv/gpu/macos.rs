//! An OpenGL context from CGL, and IOSurfaces that Rune reads with Metal.
//!
//! VideoToolbox decodes into IOSurfaces too, which libmpv samples without a copy as long as the
//! CGL context is current.

use std::ffi::{c_char, c_int, c_uint, c_void};
use std::ptr;
use std::sync::Once;
use std::thread::Thread;

use rune::native_surface::macos::PixelBuffer;

use super::{
    BUFFERS, GL_COLOR_ATTACHMENT0, GL_FRAMEBUFFER, GL_FRAMEBUFFER_COMPLETE, Loan, Param, Target,
    broken, color, give_up, render_into,
};

/// A frame as Rune takes it.
pub type Shared = PixelBuffer;

const PFA_ACCELERATED: c_int = 73;
const PFA_ALLOW_OFFLINE_RENDERERS: c_int = 96;
const PFA_OPENGL_PROFILE: c_int = 99;
const PROFILE_GL4_CORE: c_int = 0x4100;

const GL_TEXTURE_RECTANGLE: c_uint = 0x84F5;
const GL_RGBA: c_uint = 0x1908;
const GL_BGRA: c_uint = 0x80E1;
const GL_HALF_FLOAT: c_uint = 0x140B;
const GL_UNSIGNED_INT_8_8_8_8_REV: c_uint = 0x8367;
const GL_RGBA8: c_int = 0x8058;
const GL_RGBA16F: c_int = 0x881A;

#[link(name = "OpenGL", kind = "framework")]
unsafe extern "C" {
    fn CGLChoosePixelFormat(
        attributes: *const c_int,
        format: *mut *mut c_void,
        count: *mut c_int,
    ) -> c_int;
    fn CGLDestroyPixelFormat(format: *mut c_void) -> c_int;
    fn CGLCreateContext(format: *mut c_void, share: *mut c_void, ctx: *mut *mut c_void) -> c_int;
    fn CGLDestroyContext(ctx: *mut c_void) -> c_int;
    fn CGLSetCurrentContext(ctx: *mut c_void) -> c_int;
    fn CGLTexImageIOSurface2D(
        ctx: *mut c_void,
        target: c_uint,
        internal_format: c_uint,
        width: c_int,
        height: c_int,
        format: c_uint,
        kind: c_uint,
        surface: *mut c_void,
        plane: c_uint,
    ) -> c_int;
    fn glGenTextures(count: c_int, names: *mut c_uint);
    fn glDeleteTextures(count: c_int, names: *const c_uint);
    fn glBindTexture(target: c_uint, name: c_uint);
    fn glGenFramebuffers(count: c_int, names: *mut c_uint);
    fn glDeleteFramebuffers(count: c_int, names: *const c_uint);
    fn glBindFramebuffer(target: c_uint, name: c_uint);
    fn glFramebufferTexture2D(
        target: c_uint,
        attachment: c_uint,
        texture_target: c_uint,
        texture: c_uint,
        level: c_int,
    );
    fn glCheckFramebufferStatus(target: c_uint) -> c_uint;
    fn glFinish();
}

#[link(name = "IOSurface", kind = "framework")]
unsafe extern "C" {
    static kIOSurfaceWidth: *const c_void;
    static kIOSurfaceHeight: *const c_void;
    static kIOSurfaceBytesPerElement: *const c_void;
    static kIOSurfacePixelFormat: *const c_void;
    fn IOSurfaceCreate(properties: *const c_void) -> *mut c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    fn CFNumberCreate(allocator: *const c_void, kind: isize, value: *const c_void)
    -> *const c_void;
    fn CFDictionaryCreate(
        allocator: *const c_void,
        keys: *const *const c_void,
        values: *const *const c_void,
        count: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> *const c_void;
    fn CFRelease(object: *const c_void);
}

unsafe extern "C" {
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// Whether videos are drawn on the GPU. The first call tries it out.
pub fn usable() -> bool {
    static TRIAL: Once = Once::new();
    TRIAL.call_once(|| {
        if let Some(gpu) = open()
            && let Err(why) = [&SDR, &HDR]
                .into_iter()
                .try_for_each(|layout| Buffer::new(gpu.context, [64, 64], layout).map(drop))
        {
            give_up(&why);
        }
    });
    !broken()
}

/// `None` once the GPU has failed.
pub fn open() -> Option<Gpu> {
    if broken() {
        return None;
    }
    Gpu::new().map_err(|why| give_up(&why)).ok()
}

/// An OpenGL context, current on the thread that made it, and the buffers it draws into.
pub struct Gpu {
    buffers: Vec<Buffer>,
    context: *mut c_void,
}

impl Gpu {
    pub fn new() -> Result<Self, String> {
        let attributes = [
            PFA_OPENGL_PROFILE,
            PROFILE_GL4_CORE,
            PFA_ACCELERATED,
            PFA_ALLOW_OFFLINE_RENDERERS,
            0,
        ];
        let mut gpu = Self {
            buffers: Vec::new(),
            context: ptr::null_mut(),
        };
        let (mut format, mut count) = (ptr::null_mut(), 0);
        // SAFETY: the attributes end with zero, and each call gets the live object made by the
        // one before it. The context keeps its own reference to the format.
        unsafe {
            CGLChoosePixelFormat(attributes.as_ptr(), &mut format, &mut count);
            if format.is_null() {
                return Err("OpenGL has no driver for this GPU".into());
            }
            CGLCreateContext(format, ptr::null_mut(), &mut gpu.context);
            CGLDestroyPixelFormat(format);
            if gpu.context.is_null() || CGLSetCurrentContext(gpu.context) != 0 {
                return Err("OpenGL 4.1 is not available".into());
            }
        }
        Ok(gpu)
    }

    /// Hands `create` what libmpv needs to draw with this context. libmpv copies all of it.
    pub fn with_params<T>(&mut self, create: impl FnOnce(&mut [Param]) -> T) -> T {
        #[repr(C)]
        struct Init {
            get_proc_address: extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
            ctx: *mut c_void,
        }
        extern "C" fn resolve(_: *mut c_void, name: *const c_char) -> *mut c_void {
            const RTLD_DEFAULT: *mut c_void = -2_isize as *mut c_void;
            // SAFETY: libmpv passes a NUL-terminated name. The binary links OpenGL, so its
            // functions are among the default symbols.
            unsafe { dlsym(RTLD_DEFAULT, name) }
        }
        let mut init = Init {
            get_proc_address: resolve,
            ctx: ptr::null_mut(),
        };
        create(&mut [
            Param::string(1, c"opengl"),
            Param::value(2, &mut init),
            Param::END,
        ])
    }

    /// Draws a frame, or returns `None` when Rune still holds every buffer. Rune returning one
    /// unparks `waiting`.
    pub fn draw(
        &mut self,
        target: Target,
        waiting: &Thread,
        render: impl FnOnce(&mut [Param]) -> Result<(), String>,
    ) -> Result<Option<Shared>, String> {
        let size = [target.width, target.height];
        let layout = if target.hdr.is_some() { &HDR } else { &SDR };
        let fits = |b: &Buffer| b.size == size && ptr::eq(b.layout, layout);
        self.buffers.retain(|b| fits(b) || b.loan.held());
        // Rune may have returned a buffer of the wrong kind since the line above.
        let index = match self.buffers.iter().position(|b| fits(b) && !b.loan.held()) {
            Some(index) => index,
            None if self.buffers.len() < BUFFERS => {
                self.buffers.push(Buffer::new(self.context, size, layout)?);
                self.buffers.len() - 1
            }
            None => return Ok(None),
        };
        let buffer = &self.buffers[index];
        render_into(
            buffer.framebuffer,
            size,
            layout.internal,
            layout.depth,
            render,
        )?;
        // Rune samples the surface as soon as it has it.
        // SAFETY: the context is current on this thread.
        unsafe { glFinish() };

        // SAFETY: the surface is live, its pixels are complete, and nothing draws into it again
        // until the lease ends.
        let frame = unsafe { PixelBuffer::from_iosurface(buffer.surface, color(target)) }?;
        let lease = buffer.loan.lend(waiting);
        let frame = frame.on_release(move || drop(lease));
        Ok(Some(match target.hdr {
            Some(peak) => frame.with_hdr_peak_nits(peak),
            None => frame,
        }))
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.buffers.clear();
        // SAFETY: this thread made the context and nothing else uses it. The buffers that drew
        // with it are gone.
        unsafe {
            CGLSetCurrentContext(ptr::null_mut());
            if !self.context.is_null() {
                CGLDestroyContext(self.context);
            }
        }
    }
}

/// How a buffer stores its pixels, for OpenGL and for IOSurface.
struct Layout {
    internal: c_int,
    format: c_uint,
    kind: c_uint,
    code: [u8; 4],
    bytes: i32,
    depth: c_int,
}

static SDR: Layout = Layout {
    internal: GL_RGBA8,
    format: GL_BGRA,
    kind: GL_UNSIGNED_INT_8_8_8_8_REV,
    code: *b"BGRA",
    bytes: 4,
    depth: 8,
};

/// Rune takes no 10-bit RGB surfaces. Half floats hold every 10-bit code.
static HDR: Layout = Layout {
    internal: GL_RGBA16F,
    format: GL_RGBA,
    kind: GL_HALF_FLOAT,
    code: *b"RGhA",
    bytes: 8,
    depth: 10,
};

/// One IOSurface as OpenGL draws into it and as Rune reads it.
struct Buffer {
    size: [u32; 2],
    layout: &'static Layout,
    surface: *mut c_void,
    texture: c_uint,
    framebuffer: c_uint,
    loan: Loan,
}

impl Buffer {
    /// `context` is current on this thread.
    fn new(context: *mut c_void, size: [u32; 2], layout: &'static Layout) -> Result<Self, String> {
        let mut buffer = Self {
            size,
            layout,
            surface: surface(size, layout),
            texture: 0,
            framebuffer: 0,
            loan: Loan::default(),
        };
        if buffer.surface.is_null() {
            return Err("the GPU has no room for video frames".into());
        }
        // SAFETY: the context is current and the surface is live, with the size and format it
        // was made with. libmpv expects the bindings to be reset to zero.
        let (made, status) = unsafe {
            glGenTextures(1, &mut buffer.texture);
            glBindTexture(GL_TEXTURE_RECTANGLE, buffer.texture);
            let made = CGLTexImageIOSurface2D(
                context,
                GL_TEXTURE_RECTANGLE,
                layout.internal as c_uint,
                size[0] as c_int,
                size[1] as c_int,
                layout.format,
                layout.kind,
                buffer.surface,
                0,
            );
            glBindTexture(GL_TEXTURE_RECTANGLE, 0);
            glGenFramebuffers(1, &mut buffer.framebuffer);
            glBindFramebuffer(GL_FRAMEBUFFER, buffer.framebuffer);
            glFramebufferTexture2D(
                GL_FRAMEBUFFER,
                GL_COLOR_ATTACHMENT0,
                GL_TEXTURE_RECTANGLE,
                buffer.texture,
                0,
            );
            let status = glCheckFramebufferStatus(GL_FRAMEBUFFER);
            glBindFramebuffer(GL_FRAMEBUFFER, 0);
            (made, status)
        };
        if made != 0 || status != GL_FRAMEBUFFER_COMPLETE {
            return Err("OpenGL cannot draw into shared video frames".into());
        }
        Ok(buffer)
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: the context that made these is current on this thread. OpenGL ignores the
        // name zero. A frame Rune still shows keeps its own reference to the surface.
        unsafe {
            glDeleteFramebuffers(1, &self.framebuffer);
            glDeleteTextures(1, &self.texture);
            if !self.surface.is_null() {
                CFRelease(self.surface);
            }
        }
    }
}

/// A new IOSurface the caller owns, or null.
fn surface(size: [u32; 2], layout: &Layout) -> *mut c_void {
    const NUMBER_SINT32: isize = 3;
    let values = [
        size[0] as i32,
        size[1] as i32,
        layout.bytes,
        i32::from_be_bytes(layout.code),
    ];
    // SAFETY: the keys are constants that take numbers. The dictionary holds as many entries as
    // it is told and retains them, and everything made here is released once.
    unsafe {
        let keys = [
            kIOSurfaceWidth,
            kIOSurfaceHeight,
            kIOSurfaceBytesPerElement,
            kIOSurfacePixelFormat,
        ];
        let numbers = values
            .map(|value| CFNumberCreate(ptr::null(), NUMBER_SINT32, ptr::from_ref(&value).cast()));
        let properties = CFDictionaryCreate(
            ptr::null(),
            keys.as_ptr(),
            numbers.as_ptr(),
            keys.len() as isize,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        );
        for number in numbers {
            CFRelease(number);
        }
        let surface = IOSurfaceCreate(properties);
        CFRelease(properties);
        surface
    }
}

#[cfg(test)]
impl Gpu {
    /// The red, green, blue and alpha codes the last frame holds at a point, counted from the
    /// start of the buffer. This reads the surface's memory, as Rune does.
    pub fn pixel(&self, x: usize, y: usize) -> [f32; 4] {
        #[link(name = "IOSurface", kind = "framework")]
        unsafe extern "C" {
            fn IOSurfaceLock(surface: *mut c_void, options: u32, seed: *mut u32) -> c_int;
            fn IOSurfaceUnlock(surface: *mut c_void, options: u32, seed: *mut u32) -> c_int;
            fn IOSurfaceGetBaseAddress(surface: *mut c_void) -> *const u8;
            fn IOSurfaceGetBytesPerRow(surface: *mut c_void) -> usize;
        }
        const READ_ONLY: u32 = 1;
        let Buffer {
            surface,
            layout,
            size,
            ..
        } = self.buffers[0];
        assert!(x < size[0] as usize && y < size[1] as usize);
        let mut bytes = [0_u8; 8];
        let len = layout.bytes as usize;
        // SAFETY: the surface is live and locked while its memory is read, and the pixel lies
        // inside it.
        unsafe {
            assert_eq!(IOSurfaceLock(surface, READ_ONLY, ptr::null_mut()), 0);
            let at = y * IOSurfaceGetBytesPerRow(surface) + x * len;
            IOSurfaceGetBaseAddress(surface)
                .add(at)
                .copy_to_nonoverlapping(bytes.as_mut_ptr(), len);
            IOSurfaceUnlock(surface, READ_ONLY, ptr::null_mut());
        }
        if ptr::eq(layout, &SDR) {
            let [b, g, r, a, ..] = bytes.map(|code| f32::from(code) / 255.);
            return [r, g, b, a];
        }
        // Half floats from 0 to 1. The codes tested here are never subnormal.
        std::array::from_fn(|i| {
            let half = u16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]);
            let exponent = i32::from(half >> 10 & 31) - 15;
            (1. + f32::from(half & 1023) / 1024.) * 2_f32.powi(exponent)
        })
    }
}
