//! A QR code for a phone to scan across the room.

use qrcodegen::{QrCode, QrCodeEcc};
use rune::{El, Pixels, el};

use crate::theme::{Theme, tok::radius};

/// The empty modules that scanners need around a code.
const QUIET: i32 = 4;
/// The pixels a module is drawn with. More than any window shows, so its edges stay sharp.
const MODULE: usize = 16;

/// The modules of a code for `text`, as a mask. `None` when it is too long for one.
pub fn pixels(text: &str) -> Option<Pixels> {
    let code = QrCode::encode_text(text, QrCodeEcc::Medium).ok()?;
    let modules = (code.size() + 2 * QUIET) as usize;
    let side = modules * MODULE;
    let mut rgba = vec![0; side * side * 4];
    for (i, pixel) in rgba.as_chunks_mut().0.iter_mut().enumerate() {
        let module = |at: usize| (at / MODULE) as i32 - QUIET;
        if code.get_module(module(i % side), module(i / side)) {
            *pixel = [255u8; 4];
        }
    }
    Some(Pixels::from_rgba(side as u32, side as u32, rgba))
}

/// The code, `side` points wide. It is dark on light in every theme, because some scanners
/// read nothing else.
pub fn view(t: &Theme, code: &Pixels, side: f32, label: &str) -> El {
    el().size(side, side)
        .radius(radius::R3)
        .clip_rounded(radius::R3)
        .fill(t.on_ink)
        .border(1.0, t.line_2)
        .role("img")
        .label(label.to_owned())
        .child(
            el().size(side, side)
                .pixels(code)
                .pixels_tint(t.ink)
                .a11y_hidden(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_fits_and_keeps_its_quiet_margin() {
        let link = "https://media.example.org/activate?code=12345678";
        let modules = pixels(link).unwrap().size().0 as usize / MODULE;
        // Every version is 17 modules and four more per step.
        assert_eq!((modules - 2 * QUIET as usize - 17) % 4, 0);
        assert!(pixels(&"x".repeat(4000)).is_none());
    }
}
