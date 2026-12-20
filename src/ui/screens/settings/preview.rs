//! The live preview of the theme in use: a small window with the header, a hero and a shelf of
//! posters, drawn from the same roles as the real one. `.sc-mini` in the design.

use rune::{El, TextStyle, col, el, icon, row, text};

use crate::app::State;
use crate::theme::{Mode, Theme, tok::radius};
use crate::ui::art::scrim;
use crate::ui::font;
use crate::ui::icons;
use crate::ui::kit::controls::ui;
use crate::ui::kit::progress;
use crate::ui::picture::Picture;

/// The preview in its own column beside the controls, as wide windows show it.
pub(super) fn column(s: &State, t: &Theme) -> El {
    let help = help(s, t);
    col()
        .w(296.0)
        .mt(20.0)
        .mr(24.0)
        .ml(24.0)
        .child(
            text("Preview")
                .font(font::HEAD_S)
                .color(t.fg)
                .role("heading")
                .mb(4.0),
        )
        .child(
            text(help)
                .font(font::SMALL)
                .color(t.fg_3)
                .wrap()
                .w_full()
                .mb(12.0),
        )
        .child(card(s, t, 296.0))
}

/// What the preview shows: whose colours, in which mode.
fn help(s: &State, t: &Theme) -> String {
    let whose = if s.appearance.theme.name == "Server"
        && s.server
            .as_ref()
            .is_some_and(|server| server.accent.is_some())
    {
        "Your server's colour".to_owned()
    } else {
        s.appearance.theme.name.clone()
    };
    let scheme = if t.dark { "dark" } else { "light" };
    let mode = match s.appearance.mode {
        Mode::System => format!("following the system in {scheme} mode"),
        _ => format!("in {scheme} mode"),
    };
    format!("{whose}, {mode}. Updates as you change a value.")
}

/// The preview card, `w` points wide.
pub(super) fn card(s: &State, t: &Theme, w: f32) -> El {
    const HERO: f32 = 132.0;
    let header = row()
        .w_full()
        .h(26.0)
        .px(10.0)
        .gap(12.0)
        .items_center()
        .fill(t.bg)
        .child(icon(&icons::EAR_SMALL, 14.0).color(t.accent))
        .child(
            col()
                .pt(6.0)
                .gap(2.0)
                .items_center()
                .child(text("Home").font(ui(10.0, 650.0)).color(t.fg))
                .child(el().size(10.0, 4.0).radius(radius::FULL).fill(t.accent)),
        )
        .child(text("Movies").font(ui(10.0, 500.0)).color(t.fg_3))
        .child(el().grow(1.0))
        .child(
            el().size(12.0, 12.0)
                .radius(radius::FULL)
                .fill(t.accent.mix(t.surface_3, 0.7)),
        )
        .child(el().absolute(0.0, 25.0).w_full().h(1.0).fill(t.line));

    let backdrop = Picture::still("The Long Harvest")
        .scene(0)
        .el(t, w, 200.0)
        .absolute(0.0, 0.0);
    let shade = scrim::theme_preview(t, w, HERO);
    let shade = if s.appearance.grain {
        scrim::with_grain(shade, w, HERO)
    } else {
        shade
    };
    let resume = row()
        .h(22.0)
        .pl(8.0)
        .pr(10.0)
        .gap(5.0)
        .items_center()
        .radius(radius::FULL)
        .fill(t.accent)
        .child(icon(&icons::PLAY, 12.0).color(t.on_accent))
        .child(text("Resume").font(ui(11.0, 650.0)).color(t.on_accent));
    let caption = col()
        .absolute(12.0, HERO - 10.0 - 27.0 - 8.0 - 22.0)
        .w(w - 24.0)
        .child(
            text("The Long Harvest")
                .font(TextStyle {
                    size: 30.0,
                    line_height: 27.0,
                    ..font::DISPLAY_L
                })
                .color(t.on_ink),
        )
        .child(
            row()
                .w_full()
                .mt(8.0)
                .gap(8.0)
                .items_center()
                .child(resume)
                .child(row().grow(1.0).shrink().child(progress(t, 0.46))),
        );
    let hero = el()
        .w_full()
        .h(HERO)
        .clip_rounded(0.0)
        .child(backdrop)
        .child(shade.absolute(0.0, 0.0))
        .child(caption);

    let inner = w - 24.0;
    let pw = ((inner - 16.0) / 3.0).floor();
    let posters = [("Salt Road", 0.7), ("Nachtzug", 0.55), ("Glashaus", 0.62)];
    let shelf = row()
        .w_full()
        .gap(8.0)
        .children(posters.map(|(title, cap)| {
            col()
                .w(pw)
                .child(
                    el().size(pw, pw * 1.5)
                        .radius(4.0)
                        .clip_rounded(4.0)
                        .child(Picture::poster(title).el(t, pw, pw * 1.5)),
                )
                .child(
                    el().mt(5.0)
                        .h(4.0)
                        .w(pw * cap)
                        .radius(2.0)
                        .fill(t.fg_3)
                        .opacity(0.6),
                )
        }));
    let body = col()
        .w_full()
        .pt(10.0)
        .px(12.0)
        .pb(12.0)
        .fill(t.bg)
        .child(
            text("Recently added")
                .font(TextStyle {
                    size: 11.0,
                    weight: 650.0,
                    line_height: 11.0,
                    ..font::HEAD_S
                })
                .color(t.fg)
                .mb(8.0),
        )
        .child(shelf);

    col()
        .key("settings-preview")
        .w(w)
        .radius(radius::R3)
        .clip_rounded(radius::R3)
        .fill(t.bg)
        .role("img")
        .label("Preview of the theme in use")
        .child(
            col()
                .w_full()
                .child(header)
                .child(hero)
                .child(body)
                .a11y_hidden(),
        )
        .child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .radius(radius::R3)
                .border(1.0, t.line_2)
                .a11y_hidden(),
        )
}
