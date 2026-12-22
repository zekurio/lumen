//! Server discovery and sign-in share the night sky to the left of Lumen's sun.

use std::f32::consts::FRAC_PI_2;
use std::sync::LazyLock;

use rune::{
    Cx, El, InputMode, Pixels, PixelsWrap, ScrollSpec, SurfaceFit, TextStyle, Tx, col, el, icon,
    row, text, text_input,
};

use super::signin;
use crate::app::State;
use crate::i18n::{tr, trf};
use crate::theme::{
    self, Theme,
    tok::{radius, size, space},
};
use crate::ui::kit::{Button, brand, button::Size};
use crate::ui::shell::{self, Chrome, Page};
use crate::ui::{font, icons};

const INPUT: &str = "signin-address-input";
const SEASCAPE: &[u8] = include_bytes!("../../../assets/lumen-sea.webp");
pub(super) const HEIGHT_PER_WIDTH: f32 = 941. / 1672.;

// The mounted surface updates when the worker publishes the illustration.
// Headless captures have only one frame, so make the pixels ready for it.
static POSTER: LazyLock<Pixels> = LazyLock::new(|| {
    let poster = Pixels::new();
    let target = poster.clone();
    let decode = move || {
        let image = image::load_from_memory(SEASCAPE)
            .expect("bundled Lumen seascape")
            .into_rgba8();
        target.replace(image.width(), image.height(), image.into_raw());
    };
    if rune::is_headless() {
        decode();
    } else {
        std::thread::spawn(decode);
    }
    poster
});

/// Use the same decoded illustration for the About panel.
pub(super) fn seascape() -> &'static Pixels {
    &POSTER
}

/// Start decoding while Rune prepares the first window.
pub fn prepare() {
    LazyLock::force(&POSTER);
}

/// Leave the left of the scene clear for the form. Limit the crop on both
/// axes so even an ultrawide window keeps the entire sun and the sailboat.
fn framing(w: f32, h: f32) -> [f32; 4] {
    let width = (1.52 * h).clamp(w, 1.18 * w).min(2.22 * h);
    let height = width * HEIGHT_PER_WIDTH;
    let x = (w - width) * if width > w { 0.55 } else { 1. };
    let y = (h - height) * if height > h { 0.36 } else { 1. };
    [x, y, width, height]
}

fn picture(s: &State, t: &Theme, w: f32, h: f32) -> El {
    let [x, y, width, height] = framing(w, h);
    let mut scene = el()
        .absolute(x, y)
        .size(width, height)
        .pixels_fit(&POSTER, SurfaceFit::Fill);
    if x > 0. {
        scene = scene.mask_fade_x(0.35, 0.);
    }
    let mut art = el()
        .size(w, h)
        .fill(t.ink)
        .child(scene)
        .inert()
        .a11y_hidden();
    if y > 0. {
        // Extend only the clear sky on tall displays. Finish the blend
        // above the upper edge of the disc.
        let overlap = height * 0.09;
        let sky_h = y + overlap;
        let zoom = (sky_h / 0.32).max(w * HEIGHT_PER_WIDTH * 1.8);
        let sky_w = zoom / HEIGHT_PER_WIDTH;
        art = art.child(
            el().absolute(0., 0.)
                .size(w, sky_h)
                .pixels_wrap(
                    &POSTER,
                    [w - sky_w * 0.60, 0., sky_w, zoom],
                    PixelsWrap::Extend,
                )
                .mask_fade_y(0., overlap / sky_h),
        );
    }
    // A server can supply its own sign-in image. Pixels update in place
    // when the artwork worker finishes, keeping the seascape on failure.
    let branded = s
        .screens
        .signin
        .background
        .as_ref()
        .and_then(|(_, image)| image.pixels());
    let (wash, start, end) = if let Some(pixels) = branded {
        art = art.child(
            el().absolute(0., 0.)
                .size(w, h)
                .pixels_fit(&pixels, SurfaceFit::Fill),
        );
        if w < 900. {
            (0.94, 0.56, 0.72)
        } else {
            (0.94, 0.37, 0.64)
        }
    } else {
        (if s.server.is_some() { 0.66 } else { 0.32 }, 0.32, 0.61)
    };
    art.child(el().absolute(0., 0.).size(w, h).linear_gradient(
        FRAC_PI_2,
        [
            (0., t.ink.alpha(wash)),
            (start, t.ink.alpha(wash * 0.92)),
            (end, t.ink.alpha(0.0)),
        ],
    ))
}

fn form_width(w: f32, h: f32) -> f32 {
    let fraction = if h > w * 0.8 { 0.46 } else { 0.35 };
    (w * fraction).clamp(382., 560.).min(w * 0.525)
}

fn form_left(w: f32) -> f32 {
    (w * 0.072).clamp(size::MARGIN, 172.)
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // All the controls are on artwork, even with a light window preference.
    let t = &theme::resolve(
        s.appearance.variant(true),
        true,
        s.server.as_ref().and_then(|v| v.accent),
    );
    let (w, h) = cx.window_size();
    let small = w < 900. || h < 570.;
    let left = form_left(w);
    let width = form_width(w, h);
    let mark = if small { 28. } else { 42. };
    // The first painted pixel is four units into the mark's 64-unit box.
    let logo = brand::lockup_on_art(t, mark)
        .offset(-mark * 4. / 64., 0.)
        .key("wordmark");
    // In a short sign-in window the otherwise empty drag bar has room for
    // the mark. Keep that space available for password and PIN actions.
    let short = h < 540.;
    let mut group = col().w(width).items_start();
    let mut backdrop = picture(s, t, w, h).absolute(0., 0.);
    if short {
        backdrop = backdrop.child(logo.absolute(left, (size::HEADER - mark) / 2.));
    } else {
        group = group.child(logo.mb(if small { space::S4 } else { space::S6 }));
    }
    group = group.child(match &s.server {
        None => address(s, t, small, cx),
        Some(server) => signin::form(s, t, cx, server, short),
    });
    if let Err(why) = &s.engine {
        group = group.child(
            text(trf!("Player core unavailable. {why}", why))
                .key("engine")
                .font(font::BODY)
                .color(t.danger)
                .wrap()
                .mt(space::S3)
                .role("alert"),
        );
    }
    // Centre a common space for both steps, rather than recentering each
    // form when its contents change. In portrait, stay in the clear sky
    // above the horizon. A longer form can use the space above it first.
    let center = (h * 0.5).min(h * 0.25 + w * 0.2);
    let half_height = if small { 128. } else { 152. };
    let above = if short {
        0.
    } else {
        (center - half_height - size::HEADER).max(0.)
    };
    let inner = col()
        .w_full()
        .min_h(h - size::HEADER)
        .pl(left)
        .pb(space::S3)
        .child(el().grow(1.).max_h(above))
        .child(group);
    let body = col()
        .key(if s.server.is_none() {
            "start"
        } else {
            "signin"
        })
        .w(w)
        .h(h)
        .child(backdrop)
        .child(
            col()
                .key("signin-panel")
                .w_full()
                .mt(size::HEADER)
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .child(inner),
        );
    shell::page(s, t, cx, Page::new(body).chrome(Chrome::Bare).own_scroll())
}

pub(super) fn heading_style(cx: &Cx<State>) -> TextStyle {
    let (w, h) = cx.window_size();
    if h < 540. {
        font::DISPLAY_S
    } else if w < 900. || h < 570. {
        font::DISPLAY_M
    } else {
        // Leave room for "Connect to your library" in the form column.
        let mut style = font::DISPLAY_L;
        let scale = (form_width(w, h) / (7.3 * style.size)).min(1.);
        style.size *= scale;
        style.line_height *= scale;
        style.tracking *= scale;
        style
    }
}

fn address(s: &State, t: &Theme, small: bool, cx: &mut Cx<State>) -> El {
    let page = &s.screens.signin;
    let busy = page.busy;
    let error = if page.missing.address {
        Some(tr("Enter your server address."))
    } else {
        page.problem.as_deref()
    };
    let style = TextStyle::new(if small { 16. } else { 18. }, 450.)
        .family(font::TEXT)
        .lh(24.);
    let field_h = if small { 52. } else { 64. };
    let action_size = if small { Size::Lg } else { Size::Xl };
    let mut editor = text_input(&page.address, style)
        .key(INPUT)
        .label(tr("Server address"))
        .single_line()
        .h(field_h)
        .align_y(rune::Align::Center)
        .input_mode(InputMode::Url)
        .pt(2.)
        // Keep the address example visible without painting over the caret.
        .placeholder("\u{2009}media.example.org", t.on_ink_2)
        .color(t.on_ink)
        .caret(t.accent, t.accent.alpha(0.32))
        .grow(1.)
        .shrink()
        .min_w(0.)
        .disabled(busy)
        .on_focus_change(|s: &mut State, focused, _: &mut Tx| {
            s.screens.signin.address.focused = focused;
        })
        .on_mount(|s: &mut State, tx: &mut Tx| {
            if !s.screens.signin.busy {
                tx.focus(INPUT, false);
            }
        });
    if !busy {
        editor = editor
            .on_edit(|s: &mut State| &mut s.screens.signin.address)
            .on_input_change(|s: &mut State, _: &mut Tx| {
                s.screens.signin.missing.address = false;
                s.screens.signin.problem = None;
            })
            .on_submit(signin::submit);
    }
    let edge = if error.is_some() {
        t.danger
    } else if page.address.focused && !busy {
        t.accent
    } else {
        t.on_ink.alpha(0.35)
    };
    let action = if busy {
        Button::new(tr("Cancel"))
            .size(action_size)
            .on_art(true)
            .build(t)
            .key("signin-back")
            .on_press(signin::cancel_connect)
    } else {
        Button::new(tr("Connect"))
            .size(action_size)
            .primary()
            .build(t)
            .min_w(if small { 92. } else { 124. })
            .key("signin-submit")
            .on_press(signin::submit)
    };
    let field = row()
        .key("signin-address")
        .w_full()
        .h(field_h)
        .pl(space::S4)
        .pr(6.)
        .items_center()
        .gap(if small { space::S2 } else { space::S3 })
        .fill(t.ink.alpha(0.58))
        .border(1.5, edge)
        .radius(radius::R4)
        .child(
            icon(&icons::GLOBE, if small { 22. } else { 24. })
                .color(t.on_ink_2)
                .a11y_hidden(),
        )
        .child(editor)
        .child(action.h(field_h - space::S3).radius(radius::R3));

    let mut form = col()
        .w_full()
        .key("signin-address-form")
        .child(
            text(tr("Connect to your library"))
                .key("signin-address-heading")
                .font(heading_style(cx))
                .wrap()
                .color(t.on_ink)
                .role("heading"),
        )
        .child({
            let style = if small {
                font::BODY
            } else {
                TextStyle::new(18., 450.).family(font::TEXT).lh(25.)
            };
            let hint = if busy {
                row()
                    .gap(space::S2)
                    .items_center()
                    .role("status")
                    .child(brand::loader(t, cx, 18.).a11y_hidden())
                    .child(
                        text(tr("Connecting to your server…"))
                            .font(style)
                            .color(t.on_ink),
                    )
            } else {
                text(trf!(
                    "Enter the address of your {backend} server.",
                    backend = s.connection.backend.name(),
                ))
                .font(style)
                .color(t.on_ink.alpha(0.86))
                .wrap()
            };
            hint.mt(space::S2)
                .mb(if small { space::S4 } else { space::S5 })
        })
        .child(field);
    if let Some(note) = error.filter(|_| !busy) {
        form = form.child(signin::problem_note(t, note).mt(space::S3).mb(0.));
    }
    form
}

#[test]
fn the_sun_clears_the_form_and_the_sailboat_stays_in_frame() {
    use image::GenericImageView;

    let (width, height) = image::load_from_memory(SEASCAPE).unwrap().dimensions();
    assert_eq!((width, height), (1672, 941));
    for (w, h) in [
        (640., 360.),
        (640., 900.),
        (900., 600.),
        (1280., 720.),
        (1440., 900.),
        (2560., 1080.),
        (1920., 440.),
    ] {
        let [x, y, width, height] = framing(w, h);
        // Artwork coordinates of the disc's bounds and the boat's keel.
        let scale = height / 941.;
        assert!((width - scale * 1672.).abs() < 0.01);
        assert!(x + 1018. * scale > form_left(w) + form_width(w, h));
        assert!(x + 1489. * scale < w);
        assert!(y + 112. * scale > 0.);
        assert!(y + 740. * scale < h);
    }
}
