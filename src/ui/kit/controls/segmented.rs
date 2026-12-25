//! The segmented control: two to four choices side by side, one of them raised.

use std::rc::Rc;

use rune::{El, Icon, Tx, el, icon, row, text};

use crate::app::State;
use crate::theme::{
    Theme,
    tok::{motion, radius, size},
};
use crate::ui::{font, kit};

type OnSelect = Rc<dyn Fn(&mut State, usize, &mut Tx)>;

/// A segmented control. The raised segment slides to the pressed one on the settle curve, and
/// the arrow keys move the selection.
///
/// `key` names the control. Each segment is keyed `{key}-{index}`.
#[must_use]
pub struct Segmented<'a> {
    key: &'a str,
    label: &'a str,
    items: Vec<(Option<&'static Icon>, &'a str)>,
    selected: usize,
    tight: bool,
    large: bool,
    on_select: Option<OnSelect>,
}

impl<'a> Segmented<'a> {
    /// `label` names the whole control for a screen reader, `items` are the segment labels.
    pub fn new(key: &'a str, label: &'a str, items: &[&'a str], selected: usize) -> Self {
        Segmented {
            key,
            label,
            items: items.iter().map(|l| (None, *l)).collect(),
            selected,
            tight: false,
            large: false,
            on_select: None,
        }
    }

    /// An icon before each label, in the order of the labels.
    pub fn icons(mut self, icons: &[&'static Icon]) -> Self {
        for (item, i) in self.items.iter_mut().zip(icons) {
            item.0 = Some(*i);
        }
        self
    }

    /// 10 points of padding instead of 12, as in the library's filter row.
    pub fn tight(mut self, tight: bool) -> Self {
        self.tight = tight;
        self
    }

    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    /// Called with the index of the pressed segment.
    pub fn on_select(mut self, f: impl Fn(&mut State, usize, &mut Tx) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let pill = format!("{}-pill", self.key);
        let mut group = row()
            .key(self.key)
            .padding(2.0)
            .gap(2.0)
            .radius(radius::FULL)
            .fill(t.sunken)
            .border(1.0, t.line)
            .role("radiogroup")
            .label(self.label)
            .focus_group()
            .focus_group_axis(rune::FocusGroupAxis::Horizontal)
            .focus_group_wrap(false)
            .focus_follows();
        for (i, (glyph, label)) in self.items.into_iter().enumerate() {
            let on = i == self.selected;
            let ink = if on { t.fg } else { t.fg_3 };
            let mut seg = row()
                .key(format!("{}-{i}", self.key))
                .h(if self.large {
                    size::CONTROL_LG - 4.
                } else {
                    size::CONTROL - 4.
                })
                .px(if self.tight { 10.0 } else { 12.0 })
                .gap(6.0)
                .items_center()
                .radius(radius::FULL)
                .role("radio")
                .label(label)
                .checked(on)
                .focusable(true);
            if on {
                // One pill, matched across segments, so it flies to the new one.
                seg = seg.child(
                    el().key("pill")
                        .absolute(0.0, 0.0)
                        .w_full()
                        .h_full()
                        .radius(radius::FULL)
                        .fill(t.surface_3)
                        .animated_changes()
                        .matched(pill.clone())
                        .matched_in_place()
                        .matched_motion(motion::SETTLE)
                        .a11y_hidden(),
                );
            } else {
                seg = seg.hover_group().hover_motion(motion::SNAP, motion::SNAP);
            }
            if let Some(g) = glyph {
                seg = seg.child(icon(g, 16.).color(ink).group_color(t.fg_2).a11y_hidden());
            }
            let style = if self.large {
                font::LABEL_L
            } else {
                font::LABEL_M
            };
            seg = seg.child(
                text(label)
                    .font(if on { font::strong(style) } else { style })
                    .color(ink)
                    .group_color(t.fg_2)
                    .a11y_hidden(),
            );
            if let Some(f) = &self.on_select {
                let f = Rc::clone(f);
                seg = seg.on_press(move |s: &mut State, tx: &mut Tx| f(s, i, tx));
            }
            group = group.child(kit::focus_ring(seg, t));
        }
        group
    }
}
