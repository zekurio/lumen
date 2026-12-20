//! A list row, `.k-row`: episodes on the detail page and the list view of a library. A still or
//! a number on the left, the title over a synopsis, the duration and date at the end, and
//! actions that show on hover.

use rune::{El, col, el, icon, row, text};

use super::mark::{Mark, seen};
use crate::theme::{
    Theme,
    tok::{motion, radius, space},
};
use crate::ui::picture::Picture;
use crate::ui::{font, icons, kit};

/// What sits at the start of a row after its number.
#[derive(Clone, Debug, PartialEq)]
pub enum Lead {
    /// A still, 16:9.
    Still(Picture),
    /// A poster, 2:3, for a film in a library's list view.
    Poster(Picture),
    /// An episode that has not aired: a sunken box with a calendar.
    Upcoming,
    /// Nothing but the number.
    None,
}

/// One row of a list. Attach `.on_press(..)` and a `.key(..)` to what `build` returns; it plays
/// or opens the item.
#[must_use]
pub struct ListRow {
    number: Option<String>,
    lead: Lead,
    title: String,
    meta: Option<String>,
    synopsis: Option<String>,
    end: Vec<String>,
    left: Option<String>,
    progress: Option<f32>,
    mark: Option<Mark>,
    current: bool,
    hovered: bool,
    compact: bool,
    actions: Vec<El>,
    poster_play: Option<El>,
}

/// The still's width on the detail page.
const STILL_W: f32 = 160.0;
/// The still's width in a compact list.
const STILL_W_COMPACT: f32 = 112.0;

impl ListRow {
    pub fn new(title: &str) -> Self {
        ListRow {
            number: None,
            lead: Lead::None,
            title: title.to_owned(),
            meta: None,
            synopsis: None,
            end: Vec::new(),
            left: None,
            progress: None,
            mark: None,
            current: false,
            hovered: false,
            compact: false,
            actions: Vec::new(),
            poster_play: None,
        }
    }

    /// The episode number, set in the heading face before the still.
    pub fn number(mut self, n: impl ToString) -> Self {
        self.number = Some(n.to_string());
        self
    }

    /// A separate play target for a library poster. Episode stills already
    /// start playback when pressed anywhere on the row.
    pub fn poster_play(mut self, play: El) -> Self {
        self.poster_play = Some(play);
        self
    }

    pub fn lead(mut self, lead: Lead) -> Self {
        self.lead = lead;
        self
    }

    pub fn still(self, picture: Picture) -> Self {
        self.lead(Lead::Still(picture))
    }

    /// A line of metadata between the title and the synopsis, such as "2021, 1 h 52 min".
    pub fn meta(mut self, meta: impl Into<Option<String>>) -> Self {
        self.meta = meta.into();
        self
    }

    /// One line of synopsis. It is cut with an ellipsis when it does not fit.
    pub fn synopsis(mut self, synopsis: impl Into<Option<String>>) -> Self {
        self.synopsis = synopsis.into();
        self
    }

    /// The lines at the end: the duration, then the date.
    pub fn end(mut self, lines: impl IntoIterator<Item = String>) -> Self {
        self.end.extend(lines);
        self
    }

    /// Time left, in place of the duration, in the accent. Use with progress.
    pub fn left(mut self, left: impl Into<Option<String>>) -> Self {
        self.left = left.into();
        self
    }

    /// How much has been played, 0 to 1. A bar along the bottom of the still.
    pub fn progress(mut self, fraction: impl Into<Option<f32>>) -> Self {
        self.progress = fraction.into();
        self
    }

    pub fn mark(mut self, mark: impl Into<Option<Mark>>) -> Self {
        self.mark = mark.into();
        self
    }

    /// The row being watched now: an accent tint and the play button on the still.
    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    /// Draw the hover look without a pointer, for the gallery and the boards.
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// The tighter row of the kit board: a 112 point still and a small number.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Buttons that show at the end while the row is hovered, such as mark watched and more.
    /// Each is its own press target with its own key.
    pub fn actions(mut self, actions: impl IntoIterator<Item = El>) -> Self {
        self.actions.extend(actions);
        self
    }

    fn spoken(&self) -> String {
        let mut parts = Vec::new();
        if let Some(n) = &self.number {
            parts.push(format!("Episode {n}"));
        }
        parts.push(self.title.clone());
        parts.extend(self.meta.clone());
        parts.extend(self.mark.as_ref().map(Mark::spoken));
        parts.extend(self.left.clone());
        if self.left.is_none() {
            parts.extend(self.end.first().cloned());
        }
        if matches!(self.lead, Lead::Upcoming) {
            parts.push("not aired yet".to_owned());
        }
        parts.join(", ")
    }

    pub fn build(mut self, t: &Theme) -> El {
        let label = self.spoken();
        let upcoming = matches!(self.lead, Lead::Upcoming);
        let lit = self.hovered || self.current;
        let still_w = if self.compact {
            STILL_W_COMPACT
        } else {
            STILL_W
        };
        let still_h = still_w * 9.0 / 16.0;
        let (title_ink, quiet_ink) = if upcoming {
            (t.fg_4, t.fg_4)
        } else {
            (t.fg, t.fg_3)
        };

        let mut el_row = row()
            .w_full()
            .gap(space::S4)
            .items_center()
            .px(space::S3)
            .py(10.0)
            .radius(radius::R3)
            .role("button")
            .label(label)
            .focusable(true)
            .hover_group_pointer()
            .hover_motion(motion::SNAP, motion::SNAP);
        if !self.compact {
            el_row = el_row.min_h(90.0);
        }
        el_row = if self.current {
            el_row.fill(t.accent_tint)
        } else if self.hovered {
            el_row.fill(t.surface_1)
        } else {
            el_row.hover_fill(t.surface_1)
        };
        el_row = kit::focus_ring(el_row, t);

        if let Some(n) = &self.number {
            let style = if self.compact {
                font::num(font::SMALL)
            } else {
                font::num(
                    rune::TextStyle::new(20.0, 650.0)
                        .family(font::HEAD)
                        .lh(20.0),
                )
            };
            el_row = el_row.child(
                row()
                    .w(if self.compact { 22.0 } else { 24.0 })
                    .justify_end()
                    .a11y_hidden()
                    .child(text(n.clone()).font(style).color(if upcoming {
                        t.fg_4
                    } else {
                        t.fg_3
                    })),
            );
        }

        match &self.lead {
            Lead::Still(p) | Lead::Poster(p) => {
                let (w, h) = match self.lead {
                    Lead::Poster(_) => (still_h * 2.0 / 3.0, still_h),
                    _ => (still_w, still_h),
                };
                let play = match self.lead {
                    Lead::Poster(_) => self.poster_play.take(),
                    _ => Some(super::play_button(t, true)),
                };
                el_row = el_row.child(self.thumb(t, p, w, h, lit, play));
            }
            Lead::Upcoming => {
                el_row = el_row.child(
                    row()
                        .size(still_w, still_h)
                        .center()
                        .radius(radius::R2)
                        .fill(t.sunken)
                        .a11y_hidden()
                        .child(icon(&icons::CALENDAR, 20.0).color(t.fg_4)),
                );
            }
            Lead::None => {}
        }

        let library = matches!(self.lead, Lead::Poster(_));
        let title_style = if library {
            rune::TextStyle::new(17., 650.).family(font::TEXT).lh(22.)
        } else if self.compact {
            font::STRONG
        } else {
            rune::TextStyle::new(15.0, 650.0)
                .family(font::TEXT)
                .lh(15.0 * 1.3)
        };
        let sub_style = if library { font::BODY } else { font::SMALL };
        let mut txt = col().grow(1.0).shrink().min_w(0.0).a11y_hidden().child(
            text(self.title.clone())
                .font(title_style)
                .color(title_ink)
                .wrap(),
        );
        if let Some(meta) = &self.meta {
            txt = txt.child(
                text(meta.clone())
                    .font(font::num(sub_style))
                    .color(t.fg_2)
                    .mt(2.0)
                    .truncate(),
            );
        }
        if let Some(s) = &self.synopsis {
            txt = txt.child(
                text(s.clone())
                    .font(sub_style)
                    .color(quiet_ink)
                    .mt(if self.compact { 0.0 } else { 4.0 })
                    .truncate(),
            );
        }
        el_row = el_row.child(txt);

        if !self.actions.is_empty() {
            let actions = row().gap(2.0).items_center().children(self.actions);
            el_row = el_row.child(if self.hovered {
                actions
            } else {
                actions
                    .group_opacity(0.0, 1.0)
                    .group_motion(motion::SNAP, motion::SNAP)
            });
        }

        let end_style = font::num(
            rune::TextStyle::new(13.0, 400.0)
                .family(font::TEXT)
                .lh(13.0 * 1.45),
        );
        if self.left.is_some() || !self.end.is_empty() {
            let mut end = col()
                .w(if self.compact { 96.0 } else { 120.0 })
                .items_end()
                .a11y_hidden();
            let mut lines = self.end.clone().into_iter();
            if let Some(left) = &self.left {
                end = end.child(
                    text(left.clone())
                        .font(rune::TextStyle {
                            weight: 650.0,
                            ..end_style
                        })
                        .color(t.accent_text),
                );
                lines.next();
            }
            for line in lines {
                end = end.child(text(line).font(end_style).color(quiet_ink));
            }
            el_row = el_row.child(end);
        }
        el_row
    }

    fn thumb(&self, t: &Theme, p: &Picture, w: f32, h: f32, lit: bool, play: Option<El>) -> El {
        let mut frame = el()
            .size(w, h)
            .radius(radius::R2)
            .fill(t.surface_2)
            .clip_rounded(radius::R2)
            .a11y_hidden()
            .child(p.el(t, w, h));
        if let Some(mark) = &self.mark {
            let pill = seen(t, mark);
            frame = frame.child(if mark.leads() {
                row().absolute(6.0, 6.0).child(pill)
            } else {
                row()
                    .absolute(0.0, 6.0)
                    .w(w - 6.0)
                    .justify_end()
                    .child(pill)
            });
        }
        if let Some(fraction) = self.progress {
            frame = frame.child(
                el().absolute(6.0, h - 9.0)
                    .w(w - 12.0)
                    .child(kit::progress(t, fraction).a11y_hidden()),
            );
        }
        let Some(play) = play else {
            return frame;
        };
        let play = row().size(w, h).center().absolute(0., 0.).child(play);
        frame.child(if lit {
            play
        } else {
            play.group_opacity(0.0, 1.0)
                .group_motion(motion::SNAP, motion::SNAP)
        })
    }
}

/// The folded line that stands for watched episodes before the last one finished: "Episodes
/// 1 to 5, watched" and a button to show them. `show` is the button, built and keyed by the
/// caller.
pub fn folded(t: &Theme, summary: &str, show: El) -> El {
    row()
        .w_full()
        .gap(space::S4)
        .items_center()
        .px(space::S3)
        .py(space::S2)
        .child(el().w(24.0 + space::S4 + STILL_W).a11y_hidden())
        .child(
            text(summary.to_owned())
                .font(font::SMALL)
                .color(t.fg_3)
                .grow(1.0),
        )
        .child(show)
}

/// Rows stacked with a hairline between them. The line hides next to a lit row, as the CSS's
/// `.k-row.hover + .k-row` does for a drawn hover; under a live pointer it stays.
pub fn rows(t: &Theme, rows: impl IntoIterator<Item = (El, bool)>) -> El {
    let mut list = col().w_full().role("list");
    let mut prev_lit = true;
    for (i, (r, lit)) in rows.into_iter().enumerate() {
        if i > 0 {
            let hidden = prev_lit || lit;
            list = list.child(
                el().h(1.0)
                    .mx(space::S3)
                    .fill(if hidden {
                        rune::Color::TRANSPARENT
                    } else {
                        t.line
                    })
                    .a11y_hidden(),
            );
        }
        prev_lit = lit;
        list = list.child(r);
    }
    list
}
