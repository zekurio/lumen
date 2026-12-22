//! Draws frames with OpenGL into buffers that Rune samples without a copy. libmpv's renderer
//! has no Vulkan or Metal version.
//!
//! [linux] shares dmabufs, [macos] shares IOSurfaces. Where neither works, the video is drawn on
//! the CPU instead.

#[cfg(target_os = "linux")]
#[path = "gpu/linux.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "gpu/macos.rs"]
mod platform;

use std::ffi::{c_int, c_uint};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::Thread;

use rune::native_surface::{ColorGamut, ColorInfo, Transfer};

use super::render::{Param, Target};
pub(super) use platform::{Gpu, Shared, open, usable};

/// Rune keeps the frame on screen and may still read the one before it. libmpv draws a third
/// while a fourth waits its turn.
const BUFFERS: usize = 4;

const GL_FRAMEBUFFER: c_uint = 0x8D40;
const GL_COLOR_ATTACHMENT0: c_uint = 0x8CE0;
const GL_FRAMEBUFFER_COMPLETE: c_uint = 0x8CD5;

/// Set once drawing on the GPU has failed. Videos opened later are drawn on the CPU.
static BROKEN: AtomicBool = AtomicBool::new(false);

pub(super) fn give_up(why: &str) {
    if !BROKEN.swap(true, Ordering::AcqRel) {
        eprintln!("lumen: drawing video on the CPU, {why}");
    }
}

fn broken() -> bool {
    BROKEN.load(Ordering::Acquire)
}

/// The colours libmpv writes for a target.
fn color(target: Target) -> ColorInfo {
    match target.hdr {
        Some(_) => ColorInfo {
            transfer: Transfer::Pq,
            gamut: ColorGamut::Bt2020,
            ..ColorInfo::default()
        },
        None => ColorInfo::default(),
    }
}

/// Has libmpv draw into an OpenGL framebuffer. `depth` is how many bits a colour keeps.
fn render_into(
    framebuffer: c_uint,
    size: [u32; 2],
    format: c_int,
    mut depth: c_int,
    render: impl FnOnce(&mut [Param]) -> Result<(), String>,
) -> Result<(), String> {
    #[repr(C)]
    struct Framebuffer {
        name: c_int,
        width: c_int,
        height: c_int,
        format: c_int,
    }
    let mut framebuffer = Framebuffer {
        name: framebuffer as c_int,
        width: size[0] as c_int,
        height: size[1] as c_int,
        format,
    };
    render(&mut [
        Param::value(3, &mut framebuffer),
        Param::value(5, &mut depth),
        Param::END,
    ])
}

/// Whether Rune has a buffer.
#[derive(Default)]
struct Loan(Arc<AtomicBool>);

impl Loan {
    fn held(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    fn lend(&self, waiting: &Thread) -> Lease {
        self.0.store(true, Ordering::Release);
        Lease {
            lent: self.0.clone(),
            waiting: waiting.clone(),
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
