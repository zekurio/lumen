//! Safe, single-owner libmpv client and software renderer. Commands and events
//! belong to the decoder worker. Only the render thread calls render functions.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;

use crate::backend::playback::{Media, SubtitleSource};
use crate::i18n::tr;
use rune::NativeSurface;
use rune::native_surface::{ByteFrame, Format};

#[repr(C)]
struct Handle {
    _opaque: [u8; 0],
}
#[repr(C)]
struct Context {
    _opaque: [u8; 0],
}
#[repr(C)]
struct Param {
    kind: c_int,
    data: *mut c_void,
}
#[repr(C)]
struct RawEvent {
    id: c_int,
    error: c_int,
    userdata: u64,
    data: *mut c_void,
}
#[repr(C)]
struct EndFile {
    reason: c_int,
    error: c_int,
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
unsafe extern "C" {
    fn mallopt(param: c_int, value: c_int) -> c_int;
}

/// Settings glibc and Rune only take from the process. Call it first thing in `main`.
///
/// Rune scrolls by whole pixels on macOS and Windows and by fractions on Linux, which repaints
/// the page at both ends of every scroll. This picks whole pixels unless the user chose.
pub fn prepare_process() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        const M_MMAP_THRESHOLD: c_int = -3;
        // Decoded pictures and video frames get mappings of their own. glibc otherwise raises
        // the threshold past them after the first free and keeps the holes they leave.
        // SAFETY: `mallopt` takes two integers and may be called at any time.
        unsafe { mallopt(M_MMAP_THRESHOLD, 256 * 1024) };
    }
    #[cfg(target_os = "linux")]
    {
        const SNAP: &str = "RUNE_SCROLL_PIXEL_SNAP";
        let alone = std::fs::read_dir("/proc/self/task").is_ok_and(|tasks| tasks.count() == 1);
        if alone && std::env::var_os(SNAP).is_none() {
            // SAFETY: this is the only thread, so nothing can read the environment meanwhile.
            unsafe { std::env::set_var(SNAP, "1") };
        }
    }
}

#[link(name = "mpv")]
unsafe extern "C" {
    fn mpv_create() -> *mut Handle;
    fn mpv_initialize(ctx: *mut Handle) -> c_int;
    fn mpv_terminate_destroy(ctx: *mut Handle);
    fn mpv_set_option_string(ctx: *mut Handle, name: *const c_char, value: *const c_char) -> c_int;
    fn mpv_set_property_string(
        ctx: *mut Handle,
        name: *const c_char,
        value: *const c_char,
    ) -> c_int;
    fn mpv_get_property_string(ctx: *mut Handle, name: *const c_char) -> *mut c_char;
    fn mpv_get_property(
        ctx: *mut Handle,
        name: *const c_char,
        format: c_int,
        data: *mut c_void,
    ) -> c_int;
    fn mpv_command(ctx: *mut Handle, args: *const *const c_char) -> c_int;
    fn mpv_wait_event(ctx: *mut Handle, timeout: f64) -> *const RawEvent;
    fn mpv_free(data: *mut c_void);
    fn mpv_error_string(error: c_int) -> *const c_char;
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

fn check(code: c_int) -> Result<(), String> {
    if code >= 0 {
        return Ok(());
    }
    // SAFETY: libmpv returns a static NUL-terminated error string for any code.
    Err(unsafe { CStr::from_ptr(mpv_error_string(code)) }
        .to_string_lossy()
        .into_owned())
}

fn cstring(text: &str) -> Result<CString, String> {
    CString::new(text).map_err(|_| "Invalid NUL in a media parameter.".into())
}

/// Resolves a PEM CA bundle shipped inside a macOS app bundle (`Contents/Resources/cacert.pem`)
/// relative to the running executable (`Contents/MacOS/lumen`).
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn bundled_ca_file(exe: &Path) -> Option<PathBuf> {
    let candidate = exe.parent()?.parent()?.join("Resources").join("cacert.pem");
    candidate.is_file().then_some(candidate)
}

pub struct Mpv {
    core: NonNull<Handle>,
    renderer: Option<Renderer>,
}

#[derive(Debug)]
pub enum Event {
    Loaded,
    Restart,
    End,
    Failed(String),
}

impl Mpv {
    pub fn new() -> Result<Self, String> {
        // Rust and Rune leave the CRT locale at "C" (including on non-English
        // Windows locales), which satisfies libmpv's LC_NUMERIC == "C" requirement.
        // SAFETY: no preconditions. Null indicates allocation or locale failure.
        let core = NonNull::new(unsafe { mpv_create() })
            .ok_or("mpv_create failed. LC_NUMERIC must be C.")?;
        let mpv = Self {
            core,
            renderer: None,
        };
        for (name, value) in [
            (c"vo", c"libmpv"),
            (c"config", c"no"),
            (c"load-scripts", c"no"),
            (c"terminal", c"no"),
            (c"ytdl", c"no"),
            (c"osc", c"no"),
            (c"input-default-bindings", c"no"),
            (c"input-vo-keyboard", c"no"),
            (c"autoload-files", c"no"),
            (c"sub-auto", c"no"),
            (c"audio-file-auto", c"no"),
            (c"access-references", c"no"),
            (c"load-unsafe-playlists", c"no"),
            // Enforce certificate verification for HTTPS media streams. On Windows,
            // shinchiro/mpv-winbuild-cmake's libmpv uses libcurl + OpenSSL backed by
            // the Windows system certificate store (no CA bundle needed).
            (c"tls-verify", c"yes"),
            (c"network-timeout", c"15"),
            (c"hwdec", c"no"),
            (c"pause", c"yes"),
            (c"sid", c"no"),
            (c"save-position-on-quit", c"no"),
            (c"resume-playback", c"no"),
            (c"osd-level", c"0"),
            (c"keep-open", c"no"),
        ] {
            mpv.option(name, value)?;
        }
        #[cfg(target_os = "macos")]
        if let Some(ca) = std::env::current_exe()
            .ok()
            .as_deref()
            .and_then(bundled_ca_file)
            && let Some(path) = ca.to_str()
        {
            mpv.option(c"tls-ca-file", &cstring(path)?)?;
        }
        #[cfg(test)]
        mpv.option(c"ao", c"null")?;
        // SAFETY: exclusively owned live handle, initialized once.
        check(unsafe { mpv_initialize(mpv.core.as_ptr()) })?;
        Ok(mpv)
    }

    fn option(&self, name: &CStr, value: &CStr) -> Result<(), String> {
        // SAFETY: both strings and the uninitialized handle are live for the call.
        check(unsafe { mpv_set_option_string(self.core.as_ptr(), name.as_ptr(), value.as_ptr()) })
            .map_err(|why| format!("mpv option {} failed ({why})", name.to_string_lossy()))
    }

    pub fn property(&self, name: &CStr) -> Option<String> {
        // SAFETY: the live client copies a NUL-terminated property name.
        let value = unsafe { mpv_get_property_string(self.core.as_ptr(), name.as_ptr()) };
        if value.is_null() {
            return None;
        }
        // SAFETY: mpv returned an owned NUL-terminated string, copied before free.
        let text = unsafe { CStr::from_ptr(value) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: the buffer was allocated by mpv_get_property_string, freed once.
        unsafe { mpv_free(value.cast()) };
        Some(text)
    }

    pub fn number(&self, name: &CStr) -> Option<f64> {
        let mut value = 0_f64;
        // SAFETY: MPV_FORMAT_DOUBLE (5) writes one f64 to this aligned local.
        let code = unsafe {
            mpv_get_property(
                self.core.as_ptr(),
                name.as_ptr(),
                5,
                ptr::from_mut(&mut value).cast(),
            )
        };
        (code >= 0 && value.is_finite()).then_some(value)
    }

    pub fn flag(&self, name: &CStr) -> bool {
        let mut value = 0_i32;
        // SAFETY: MPV_FORMAT_FLAG (3) writes one c_int to this aligned local.
        let code = unsafe {
            mpv_get_property(
                self.core.as_ptr(),
                name.as_ptr(),
                3,
                ptr::from_mut(&mut value).cast(),
            )
        };
        code >= 0 && value != 0
    }

    fn set(&self, name: &CStr, value: &str) -> Result<(), String> {
        let value = cstring(value)?;
        // SAFETY: live handle and NUL-terminated strings. No pointers retained.
        check(unsafe { mpv_set_property_string(self.core.as_ptr(), name.as_ptr(), value.as_ptr()) })
    }

    fn command(&self, arguments: &[&str]) -> Result<(), String> {
        let values = arguments
            .iter()
            .map(|s| cstring(s))
            .collect::<Result<Vec<_>, _>>()?;
        let args: Vec<_> = values
            .iter()
            .map(|s| s.as_ptr())
            .chain([ptr::null()])
            .collect();
        // SAFETY: the array ends with NULL and owns live NUL-terminated arguments
        // until mpv_command has returned. Each argument is one literal value.
        check(unsafe { mpv_command(self.core.as_ptr(), args.as_ptr()) })
    }

    pub fn open(media: &Media, surface: NativeSurface, generation: u64) -> Result<Self, String> {
        if !matches!(media.url.scheme(), "http" | "https") {
            return Err("Expected a web stream.".into());
        }
        let mut mpv = Self::new()?;
        mpv.attach(surface, generation)?;
        // The lavf demuxer exposes FFmpeg stream indices for embedded subtitles.
        mpv.set(c"demuxer", "lavf")?;
        if media.hls {
            // HLS must resolve segment references. Keep nested FFmpeg
            // transports on the web, and never enable local file references.
            mpv.set(c"access-references", "yes")?;
            mpv.set(
                c"demuxer-lavf-o",
                "protocol_whitelist=[http,https,tcp,tls,crypto,httpproxy]",
            )?;
            // Some HLS segments begin at the keyframe after the seek target.
            // Let the demuxer start earlier and decode up to that target.
            mpv.set(c"hr-seek-demuxer-offset", "2")?;
        }
        if !media.original && !media.hls && media.start > 0. {
            // Progressive remuxes have no byte ranges. Discard pre-roll from
            // the preceding keyframe while preserving the player's timestamps.
            mpv.set(c"vf", &format!("trim=start={:.6}", media.start))?;
            mpv.set(c"af", &format!("atrim=start={:.6}", media.start))?;
        } else if media.start > 0. {
            mpv.set(c"start", &media.start.to_string())?;
        }
        mpv.command(&["loadfile", media.url.as_str(), "replace"])?;
        Ok(mpv)
    }

    fn attach(&mut self, surface: NativeSurface, generation: u64) -> Result<(), String> {
        self.renderer = Some(Renderer::start(self.core, surface, generation)?);
        Ok(())
    }

    /// After file-loaded, bind exact tracks before unpausing. A packaged
    /// delivery already contains the server-selected audio as its only track.
    pub fn tracks(&self, media: &Media) -> Result<(), String> {
        let count = self
            .number(c"track-list/count")
            .unwrap_or(0.)
            .clamp(0., 4096.) as usize;
        let mut audio = Vec::new();
        let mut embedded = None;
        let mut external = Vec::new();
        for i in 0..count {
            let field = |key: &str| self.property(&cstring(&format!("track-list/{i}/{key}")).ok()?);
            match field("type").as_deref() {
                Some("audio") => audio.push(field("id").ok_or("Missing audio track id.")?),
                Some("sub") => {
                    if field("external").as_deref() == Some("yes") {
                        if let Some(id) = field("id") {
                            external.push(id);
                        }
                        continue;
                    }
                    if let SubtitleSource::Embedded(index) = media.subtitle
                        && field("ff-index").and_then(|v| v.parse::<i64>().ok()) == Some(index)
                    {
                        embedded = field("id");
                    }
                }
                _ => {}
            }
        }
        if !audio.is_empty() || media.audio != 0 {
            let i = if media.original { media.audio } else { 0 };
            self.set(
                c"aid",
                audio.get(i).ok_or("The planned audio track is missing.")?,
            )?;
        }
        // sub-auto is disabled. Release earlier in-memory sidecars before
        // applying the replacement, including their timeline correction.
        for id in external {
            self.command(&["sub-remove", &id])?;
        }
        self.set(c"sub-delay", "0")?;
        match &media.subtitle {
            SubtitleSource::None => self.set(c"sid", "no"),
            SubtitleSource::Embedded(_) => self.set(
                c"sid",
                &embedded.ok_or("The planned embedded subtitle is missing.")?,
            ),
            SubtitleSource::Text { content, delay } => {
                self.command(&["sub-add", &format!("memory://{content}"), "select", "Silo"])?;
                self.set(c"sub-delay", &delay.to_string())
            }
        }
    }

    /// Query the audio backends mpv can actually use on this machine.
    pub fn outputs(&self) -> Vec<(String, String)> {
        let count = self
            .number(c"audio-device-list/count")
            .unwrap_or(0.)
            .clamp(0., 512.) as usize;
        (0..count)
            .filter_map(|i| {
                let field = |key: &str| {
                    self.property(&cstring(&format!("audio-device-list/{i}/{key}")).ok()?)
                };
                let name = field("name")?;
                if name == "auto" || name.is_empty() {
                    return None;
                }
                let label = field("description")
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| name.clone());
                Some((name, label))
            })
            .collect()
    }

    pub fn select_output(&self, device: &str) -> Result<(), String> {
        if !self.outputs().iter().any(|(id, _)| id == device) {
            return Err(tr("Audio output disconnected.").into());
        }
        self.set(c"audio-device", device)
    }

    pub fn pause(&self, paused: bool) -> Result<(), String> {
        self.set(c"pause", if paused { "yes" } else { "no" })
    }
    pub fn mute(&self, muted: bool) -> Result<(), String> {
        self.set(c"mute", if muted { "yes" } else { "no" })
    }
    pub fn volume(&self, level: f32) -> Result<(), String> {
        self.set(c"volume", &(level.clamp(0., 1.) * 100.).to_string())
    }
    pub fn speed(&self, speed: f32) -> Result<(), String> {
        self.set(c"speed", &speed.clamp(0.25, 4.).to_string())
    }
    pub fn subtitle_style(&self, style: &crate::player::SubtitleStyle) -> Result<(), String> {
        let color = match style.color.as_str() {
            "yellow" => "#FFFF00",
            "cyan" => "#00FFFF",
            "green" => "#00FF00",
            _ => "#FFFFFF",
        };
        let font = match style.font.as_str() {
            "serif" => "serif",
            "monospace" => "monospace",
            _ => "sans-serif",
        };
        let (border, outline, shadow) = match style.edge.as_str() {
            "box" => ("background-box", "0", "0"),
            "shadow" => ("outline-and-shadow", "0", "2"),
            "none" => ("outline-and-shadow", "0", "0"),
            _ => ("outline-and-shadow", "1.65", "0"),
        };
        self.set(c"sub-font", font)?;
        self.set(c"sub-color", color)?;
        self.set(c"sub-border-style", border)?;
        self.set(c"sub-outline-size", outline)?;
        self.set(c"sub-shadow-offset", shadow)
    }

    pub fn subtitle_scale(&self, scale: f32) -> Result<(), String> {
        self.set(c"sub-scale", &scale.clamp(0.5, 2.).to_string())
    }
    pub fn subtitle_position(&self, percent: u8) -> Result<(), String> {
        self.set(c"sub-pos", &percent.min(100).to_string())
    }
    pub fn seek(&self, at: f64) -> Result<(), String> {
        self.command(&["seek", &at.max(0.).to_string(), "absolute+exact"])
    }

    pub fn event(&self) -> Option<Event> {
        loop {
            // SAFETY: the sole client worker copies all needed fields before
            // the next call, when libmpv invalidates the borrowed event.
            let event = unsafe { &*mpv_wait_event(self.core.as_ptr(), 0.) };
            match event.id {
                0 => return None,
                1 => return Some(Event::Failed(tr("The playback engine stopped.").into())),
                7 if !event.data.is_null() => {
                    // SAFETY: MPV_EVENT_END_FILE data begins with the repr(C)
                    // reason and error fields. Its lifetime is that of event.
                    let end = unsafe { &*event.data.cast::<EndFile>() };
                    match end.reason {
                        0 => return Some(Event::End),
                        4 => {
                            return Some(Event::Failed(
                                check(end.error)
                                    .err()
                                    .unwrap_or_else(|| tr("File could not be played.").into()),
                            ));
                        }
                        _ => {}
                    }
                }
                8 | 17 => {
                    self.resize();
                    if event.id == 8 {
                        return Some(Event::Loaded);
                    }
                }
                21 => return Some(Event::Restart),
                _ => {}
            }
        }
    }

    fn resize(&self) {
        let Some(render) = &self.renderer else { return };
        if let (Some(w), Some(h)) = (self.number(c"dwidth"), self.number(c"dheight"))
            && w >= 1.
            && h >= 1.
        {
            let scale = (1920. / w).min(1080. / h).min(1.);
            let width = ((w * scale).round() as u32).max(1);
            let height = ((h * scale).round() as u32).max(1);
            render.state.size.store(
                (u64::from(width) << 32) | u64::from(height),
                Ordering::Release,
            );
        }
    }

    pub fn frames(&self) -> u64 {
        self.renderer
            .as_ref()
            .map_or(0, |r| r.state.frames.load(Ordering::Acquire))
    }

    pub fn failed(&self) -> bool {
        self.renderer
            .as_ref()
            .is_some_and(|r| r.worker.is_finished())
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        if let Some(renderer) = self.renderer.take() {
            renderer.stop();
        }
        // SAFETY: exclusive live client, after the renderer was joined and
        // its context freed. No further callbacks can access the client.
        unsafe { mpv_terminate_destroy(self.core.as_ptr()) }
    }
}

struct Renderer {
    state: Arc<RenderState>,
    worker: thread::JoinHandle<()>,
}

struct RenderState {
    size: AtomicU64,
    frames: AtomicU64,
    stopped: AtomicBool,
}

struct Software {
    ctx: NonNull<Context>,
    callback: Option<Box<thread::Thread>>,
}

// SAFETY: libmpv's software render context is not thread-affine. Ownership
// moves once to a dedicated thread, which uses and frees it exclusively.
// Mpv::drop joins that thread before destroying the associated client.
unsafe impl Send for Software {}

extern "C" fn wake_render(data: *mut c_void) {
    // SAFETY: the pointer names a stable boxed Thread in Software, kept live
    // through unregistering the callback and freeing the context.
    unsafe {
        (&*data.cast::<thread::Thread>()).unpark();
    }
}

impl Param {
    const END: Self = Self {
        kind: 0,
        data: ptr::null_mut(),
    };
    fn string(kind: c_int, value: &'static CStr) -> Self {
        Self {
            kind,
            data: value.as_ptr().cast_mut().cast(),
        }
    }
    fn value<T>(kind: c_int, value: &mut T) -> Self {
        Self {
            kind,
            data: ptr::from_mut(value).cast(),
        }
    }
}

impl Renderer {
    fn start(
        core: NonNull<Handle>,
        surface: NativeSurface,
        generation: u64,
    ) -> Result<Self, String> {
        let mut params = [Param::string(1, c"sw"), Param::END];
        let mut raw = ptr::null_mut();
        // SAFETY: the client is live, params are terminated, and the SW API
        // parameter is a static string. mpv writes one pointer to raw.
        check(unsafe { mpv_render_context_create(&mut raw, core.as_ptr(), params.as_mut_ptr()) })?;
        let render = Software {
            ctx: NonNull::new(raw).ok_or("Missing video context.")?,
            callback: None,
        };
        let state = Arc::new(RenderState {
            size: AtomicU64::new((1280 << 32) | 720),
            frames: AtomicU64::new(0),
            stopped: AtomicBool::new(false),
        });
        let shared = state.clone();
        let worker = thread::Builder::new()
            .name("lumen-video".into())
            .spawn(move || {
                render.run(&shared, &surface, generation);
            })
            .map_err(|_| "Could not start the video renderer.")?;
        Ok(Self { state, worker })
    }

    fn stop(self) {
        self.state.stopped.store(true, Ordering::Release);
        self.worker.thread().unpark();
        let _ = self.worker.join();
    }
}

impl Software {
    fn run(mut self, state: &RenderState, surface: &NativeSurface, generation: u64) {
        let thread = self.callback.insert(Box::new(thread::current()));
        // SAFETY: the callback only unparks this thread, and the boxed
        // pointer remains valid until after Software::drop unregisters it.
        unsafe {
            mpv_render_context_set_update_callback(
                self.ctx.as_ptr(),
                Some(wake_render),
                ptr::from_mut(&mut **thread).cast(),
            )
        };
        let mut count = 0;
        loop {
            if state.stopped.load(Ordering::Acquire) {
                break;
            }
            // SAFETY: only this thread accesses the live software context.
            let flags = unsafe { mpv_render_context_update(self.ctx.as_ptr()) };
            if flags & 1 != 0 {
                let dimensions = state.size.load(Ordering::Acquire);
                let width = (dimensions >> 32) as u32;
                let height = dimensions as u32;
                let Ok(frame) = self.render(width, height) else {
                    break;
                };
                count += 1;
                if surface
                    .push_bytes(frame, (generation << 32) | count)
                    .is_err()
                {
                    break;
                }
                state.frames.store(count, Ordering::Release);
            }
            // An unpark between the update call and park is retained.
            thread::park();
        }
    }

    fn render(&mut self, width: u32, height: u32) -> Result<ByteFrame, String> {
        let mut size = [width as c_int, height as c_int];
        let mut stride = width as usize * 4;
        let mut bytes = vec![0_u8; stride * height as usize];
        if !(bytes.as_ptr() as usize).is_multiple_of(4) {
            return Err("Unaligned video buffer.".into());
        }
        let mut params = [
            Param::value(17, &mut size),
            Param::string(18, c"bgr0"),
            Param::value(19, &mut stride),
            Param {
                kind: 20,
                data: bytes.as_mut_ptr().cast(),
            },
            Param::END,
        ];
        // SAFETY: MPV_RENDER_PARAM_SW_* point at live int[2], static format,
        // size_t stride, and an aligned, uniquely owned stride*height buffer.
        // Width and height are bounded to 1920x1080 by resize. The call
        // finishes writing before any of the backing allocations are used.
        check(unsafe { mpv_render_context_render(self.ctx.as_ptr(), params.as_mut_ptr()) })?;
        // bgr0's fourth byte is unspecified. Rune expects opaque BGRA.
        for pixel in bytes.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        Ok(ByteFrame::new(
            width,
            height,
            Format::Bgra,
            Default::default(),
            [bytes, Vec::new()],
        ))
    }
}

impl Drop for Software {
    fn drop(&mut self) {
        // SAFETY: this is the only owner. Disconnect while callback storage
        // is alive, then destroy the context before the client can be freed.
        unsafe {
            mpv_render_context_set_update_callback(self.ctx.as_ptr(), None, ptr::null_mut());
            mpv_render_context_free(self.ctx.as_ptr());
        }
    }
}

/// The mpv and FFmpeg versions of the libmpv this process loaded.
pub fn versions() -> Result<String, String> {
    let mpv = Mpv::new()?;
    let version = mpv
        .property(c"mpv-version")
        .ok_or("libmpv did not report a version")?;
    Ok(match mpv.property(c"ffmpeg-version") {
        Some(ffmpeg) => format!("{version} · FFmpeg {ffmpeg}"),
        None => version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitle_style_reaches_the_decoder() {
        let mpv = Mpv::new().unwrap();
        mpv.subtitle_style(&crate::player::SubtitleStyle {
            font: "serif".into(),
            color: "yellow".into(),
            edge: "box".into(),
        })
        .unwrap();
        assert_eq!(mpv.property(c"sub-font").as_deref(), Some("serif"));
        assert_eq!(mpv.property(c"sub-color").as_deref(), Some("#FFFFFF00"));
        assert_eq!(
            mpv.property(c"sub-border-style").as_deref(),
            Some("background-box")
        );
    }

    #[test]
    fn a_core_starts_and_reports_its_version() {
        let mpv = Mpv::new().expect("libmpv starts");
        assert!(mpv.property(c"mpv-version").unwrap().starts_with("mpv "));
        assert_eq!(mpv.property(c"tls-verify").as_deref(), Some("yes"));
        assert_eq!(mpv.property(c"no-such-property"), None);
    }

    #[test]
    fn bundled_ca_file_resolves_app_bundle_resources() {
        let root = std::env::temp_dir().join(format!("lumen-ca-{}", uuid::Uuid::new_v4()));
        let exe = root.join("Lumen.app/Contents/MacOS/lumen");
        let ca = root.join("Lumen.app/Contents/Resources/cacert.pem");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        assert_eq!(bundled_ca_file(&exe), None);

        std::fs::create_dir_all(ca.parent().unwrap()).unwrap();
        std::fs::write(&ca, "-----BEGIN CERTIFICATE-----\n").unwrap();
        assert_eq!(bundled_ca_file(&exe), Some(ca));
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn software_renderer_publishes_decoded_frames_without_a_display() {
    use std::io::Write;
    use std::time::{Duration, Instant};
    let path = std::env::temp_dir().join(format!("lumen-{}.y4m", uuid::Uuid::new_v4()));
    let mut file = std::fs::File::create_new(&path).unwrap();
    file.write_all(b"YUV4MPEG2 W160 H90 F24:1 Ip A1:1 C420jpeg\n")
        .unwrap();
    for i in 0..36 {
        file.write_all(b"FRAME\n").unwrap();
        file.write_all(&vec![i * 5 + 32; 160 * 90]).unwrap();
        file.write_all(&vec![128; 160 * 45]).unwrap();
    }
    drop(file);
    let mut mpv = Mpv::new().unwrap();
    let surface = NativeSurface::new();
    mpv.attach(surface.clone(), 1).unwrap();
    mpv.command(&["loadfile", path.to_str().unwrap(), "replace"])
        .unwrap();
    let start = Instant::now();
    let mut loaded = false;
    while start.elapsed() < Duration::from_secs(8) {
        while let Some(event) = mpv.event() {
            match event {
                Event::Loaded => {
                    loaded = true;
                    mpv.pause(false).unwrap();
                }
                Event::Failed(why) => panic!("decoder failed: {why}"),
                _ => {}
            }
        }
        if loaded && mpv.frames() >= 3 && mpv.number(c"time-pos").is_some_and(|p| p > 0.1) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let frames = mpv.frames();
    let pos = mpv.number(c"time-pos");
    // Drop libmpv before removing the file so Windows releases the file handle.
    drop(mpv);
    std::fs::remove_file(path).unwrap();
    assert!(loaded && frames >= 3);
    assert!(pos.is_some_and(|p| p > 0.));
    assert!(surface.last_error().is_none());
}
