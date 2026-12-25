//! What Home shows when the server sends nothing to show.

use rune::{El, col, icon, row, text};

use crate::app::{Route, SettingsPane, State};
use crate::i18n::tr;
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::kit::Button;
use crate::ui::{font, icons};

/// A centred note that says why the page is empty and what to do about it, `height` tall.
pub fn empty(t: &Theme, margin: f32, height: f32) -> El {
    col()
        .key("home-empty")
        .w_full()
        .min_h(height)
        .px(margin)
        .py(space::S7)
        .center()
        .gap(space::S4)
        .child(
            row()
                .size(64.0, 64.0)
                .center()
                .radius(radius::FULL)
                .fill(t.surface_2)
                .a11y_hidden()
                .child(icon(&icons::FILM, 28.0).color(t.fg_3)),
        )
        .child(
            text(tr("home.empty"))
                .font(font::HEAD_L)
                .color(t.fg)
                .role("heading"),
        )
        .child(
            text(tr("home.empty_help"))
                .font(if t.tv { font::BODY_L } else { font::BODY })
                .color(t.fg_2)
                .wrap()
                .max_w(520.0)
                .align(rune::Align::Center),
        )
        .child(
            row()
                .gap(if t.tv { space::S4 } else { space::S2 })
                .mt(space::S2)
                .child(
                    Button::new(tr("common.switch_profile"))
                        .primary()
                        .build(t)
                        .key("home-empty-profiles")
                        .on_press(|s: &mut State| s.go(Route::Settings(SettingsPane::Profiles))),
                )
                .child(
                    Button::new(tr("common.server_settings"))
                        .ghost()
                        .build(t)
                        .key("home-empty-server")
                        .on_press(|s: &mut State| s.go(Route::Settings(SettingsPane::Server))),
                ),
        )
}
