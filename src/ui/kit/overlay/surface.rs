//! The raised surfaces other overlays are made of: the popover shell, anchored to a trigger,
//! and the dialog shell, centred over a scrim.

use rune::{Align, El, Side, col, el, row, text};

use crate::theme::{
    Theme,
    tok::{motion, radius, space},
};
use crate::ui::{font, kit};

/// The floating look shared by menus, popovers, toasts and dialogs: the pop shadow and a
/// hairline that holds the edge. Fill and radius are the caller's.
pub fn pop(el: El, t: &Theme) -> El {
    kit::pop_shadow(el, t)
}

/// A raised panel with any content: `surface-2`, radius `R3`, a hairline and the pop shadow.
/// The colour picker and similar small tools sit in one.
pub fn panel(t: &Theme, content: El) -> El {
    pop(
        col()
            .padding(space::S3)
            .radius(radius::R3)
            .fill(t.surface_2)
            .border(1.0, t.line_2)
            .child(content),
        t,
    )
}

/// A popover: [`panel`] floating next to the element keyed `anchor`, under it and start
/// aligned, flipped when it would leave the window. Escape and a press outside call `dismiss`.
/// Focus moves into it on open and returns to the anchor on close. Put it in the overlay layer
/// while it is open.
pub fn popover<S: 'static>(
    t: &Theme,
    key: &str,
    anchor: &str,
    label: &str,
    content: El,
    dismiss: impl Fn(&mut S) + 'static,
) -> El {
    panel(t, content)
        .key(key.to_owned())
        .role("dialog")
        .label(label.to_owned())
        .directional_focus()
        .modal(true, dismiss)
        .focus_return(anchor.to_owned())
        .anchored(anchor.to_owned(), Side::Bottom, Align::Start, space::S2)
        .anchored_round()
        .transition_motion(motion::SNAP, motion::SNAP)
}

/// A confirmation drawn in place without scrim or behaviour: a title, a line or two of body
/// and a row of buttons, on `surface-2` with radius `R4`. For still renders; [`dialog`] is the
/// real thing.
pub fn dialog_card(t: &Theme, title: &str, body: &str, buttons: El) -> El {
    let (width, padding, head, words) = if t.tv {
        (560., space::S6, font::HEAD_L, font::BODY_L)
    } else {
        (420., space::S5, font::HEAD_M, font::BODY)
    };
    pop(
        col()
            .w(width)
            .max_w_full()
            .padding(padding)
            .gap(space::S3)
            .radius(radius::R4)
            .fill(t.surface_2)
            .border(1.0, t.line_2)
            .child(
                text(title.to_owned())
                    .font(head)
                    .color(t.fg)
                    .wrap()
                    .role("heading"),
            )
            .child(
                text(body.to_owned())
                    .font(words)
                    .color(t.fg_2)
                    .wrap()
                    .w_full(),
            )
            .child(
                row()
                    .w_full()
                    .mt(space::S3)
                    .gap(space::S2)
                    .justify_end()
                    .child(buttons),
            ),
        t,
    )
}

/// A modal confirmation centred over a scrim that covers the window. Escape and a press on the
/// scrim call `dismiss`. Give the safe button `.autofocus()` so it holds focus on open; focus
/// returns to the element keyed `return_to` on close. Put it last in the overlay layer.
pub fn dialog<S: 'static>(
    t: &Theme,
    key: &str,
    return_to: &str,
    card: El,
    dismiss: impl Fn(&mut S) + 'static,
) -> El {
    let label = key.to_owned();
    el().key(format!("{key}-scrim"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(t.scrim.alpha(if t.tv { 0.6 } else { 0.5 }))
        .transition_motion(motion::SETTLE, motion::SNAP)
        .child(
            card.key(key.to_owned())
                .role("dialog")
                .label(label)
                .directional_focus()
                .modal(true, dismiss)
                .focus_return(return_to.to_owned()),
        )
}
