//! The side navigation of the settings: one entry per pane, the current one raised.

use std::rc::Rc;

use rune::{Current, El, Icon, Tx, col, icon, row, text};

use crate::app::State;
use crate::i18n::tr;
use crate::theme::{
    Theme,
    tok::{motion, radius},
};
use crate::ui::{font, kit};

type OnSelect = Rc<dyn Fn(&mut State, usize, &mut Tx)>;

/// The list of settings panes. The arrow keys move to the next pane and open it.
///
/// `key` names the list. Each entry is keyed `{key}-{index}`.
#[must_use]
pub struct SideNav<'a> {
    key: &'a str,
    items: &'a [(&'static Icon, &'a str)],
    current: usize,
    on_select: Option<OnSelect>,
}

impl<'a> SideNav<'a> {
    pub fn new(key: &'a str, items: &'a [(&'static Icon, &'a str)], current: usize) -> Self {
        SideNav {
            key,
            items,
            current,
            on_select: None,
        }
    }

    /// Called with the index of the chosen entry.
    pub fn on_select(mut self, f: impl Fn(&mut State, usize, &mut Tx) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let mut list = col()
            .key(self.key)
            .gap(6.)
            .role("navigation")
            .label(tr("common.settings"))
            .focus_group()
            .focus_group_active(format!("{}-{}", self.key, self.current))
            .focus_group_axis(rune::FocusGroupAxis::Vertical)
            .focus_group_wrap(false)
            .focus_follows();
        for (i, (glyph, label)) in self.items.iter().enumerate() {
            let on = i == self.current;
            let mut entry = row()
                .key(format!("{}-{i}", self.key))
                .h(crate::theme::tok::size::CONTROL_XL)
                .px(12.0)
                .gap(12.)
                .items_center()
                .radius(radius::FULL)
                .role("link")
                .label(*label)
                .focusable(true)
                .child(
                    icon(glyph, 21.)
                        .color(if on { t.accent_text } else { t.fg_3 })
                        .a11y_hidden(),
                )
                .child(
                    text(*label)
                        .font(if on {
                            font::strong(font::LABEL_L)
                        } else {
                            font::LABEL_L
                        })
                        .color(if on { t.fg } else { t.fg_2 })
                        .group_color(t.fg)
                        .a11y_hidden(),
                );
            entry = if on {
                entry
                    .fill(t.accent_tint)
                    .focus_selected(true)
                    .current(Current::Page)
            } else {
                entry
                    .hover_group()
                    .hover_fill(t.line)
                    .hover_motion(motion::SNAP, motion::SNAP)
            };
            if let Some(f) = &self.on_select {
                let f = Rc::clone(f);
                entry = entry.on_press(move |s: &mut State, tx: &mut Tx| f(s, i, tx));
            }
            list = list.child(kit::focus_ring(entry, t));
        }
        list
    }
}
