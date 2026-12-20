//! The window before korn knows a server: the mark, the name and the player core it loaded.

use rune::{Cx, El, col, row, spacer, text};

use crate::app::{Route, SettingsPane, State};
use crate::theme::{Theme, tok::size, tok::space};
use crate::ui::kit::{Button, brand};
use crate::ui::{font, shell};

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let engine = match &s.engine {
        Ok(versions) => text(versions.clone()).font(font::CAPTION).color(t.fg_4),
        Err(why) => text(format!("Player core unavailable. {why}"))
            .font(font::CAPTION)
            .color(t.danger),
    };
    let compact = cx.window_height() < 470.0;
    let actions = row()
        .gap(space::S2)
        .child(
            Button::new("Look around with sample data")
                .icon(&crate::ui::icons::COMPASS)
                .build(t)
                .key("start-demo")
                .on_press(|s: &mut State| s.enter_demo()),
        )
        .child(
            Button::new("Appearance")
                .quiet()
                .icon(&crate::ui::icons::PALETTE)
                .build(t)
                .key("start-appearance")
                .on_press(|s: &mut State| s.go(Route::Settings(SettingsPane::Appearance))),
        );
    let top = row()
        .h(size::HEADER)
        .w_full()
        .window_drag()
        .child(spacer())
        .child(shell::window_buttons(t, cx, false));
    col()
        .key("start")
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(top)
        .child(
            col()
                .grow(1.0)
                .center()
                .gap(if compact { space::S2 } else { space::S3 })
                .child(brand::ear(t, if compact { 42.0 } else { 72.0 }))
                .child(brand::wordmark(t, if compact { 40.0 } else { 64.0 }).key("wordmark"))
                .child(text("A client for Silo").font(font::BODY).color(t.fg_3))
                .child(
                    Button::new("Connect to a server")
                        .primary()
                        .lg()
                        .build(t)
                        .key("start-connect")
                        .mt(if compact { 0.0 } else { space::S4 })
                        .on_press(|s: &mut State| s.go(Route::SignIn)),
                )
                .child(actions),
        )
        .child(engine.key("engine").self_center())
        .child(el_gap(if compact { space::S2 } else { space::S5 }))
}

fn el_gap(h: f32) -> El {
    rune::el().h(h).a11y_hidden()
}
