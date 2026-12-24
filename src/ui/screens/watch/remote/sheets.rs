//! What the buttons open: one sheet along the right edge for each list, over the running video.

use rune::{El, Icon, Tx, col, el, text};

use super::{close_sheet, open};
use crate::app::State;
use crate::i18n::{later, tr, trf};
use crate::model::{
    Availability, Item, ItemText, MediaVersionText,
    format::{self, language},
};
use crate::player::{Command, Preferences};
use crate::theme::{Theme, tok::space};
use crate::ui::kit::player::{Action, Panel, Playback, SPEEDS, format_time, speed_label};
use crate::ui::kit::tv::{self, Line};
use crate::ui::screens::watch::{Screen, act, session, subtitles, switch};
use crate::ui::{font, icons};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sheet {
    Subtitles,
    SubtitleSize,
    SubtitleLook(Look),
    /// The languages a subtitle can be searched in, and what the search found.
    Find,
    Found,
    Audio,
    Quality,
    More,
    Speed,
    Chapters,
    Episodes,
    Info,
}

impl From<Panel> for Sheet {
    fn from(panel: Panel) -> Self {
        match panel {
            Panel::Subtitles => Sheet::Subtitles,
            Panel::Audio => Sheet::Audio,
            Panel::Speed => Sheet::Speed,
            Panel::Chapters => Sheet::Chapters,
            Panel::Quality => Sheet::Quality,
            Panel::SubtitleSize => Sheet::SubtitleSize,
            Panel::More => Sheet::More,
        }
    }
}

impl Sheet {
    /// The button that opens it, which takes focus back.
    pub(super) fn button(self) -> &'static str {
        match self {
            Sheet::Subtitles | Sheet::SubtitleSize | Sheet::SubtitleLook(_) => "subtitles",
            Sheet::Audio => "audio",
            Sheet::Quality => "quality",
            _ => "more",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Sheet::Subtitles => "player-sheet-subtitles",
            Sheet::SubtitleSize => "player-sheet-size",
            Sheet::SubtitleLook(Look::Font) => "player-sheet-font",
            Sheet::SubtitleLook(Look::Colour) => "player-sheet-colour",
            Sheet::SubtitleLook(Look::Contrast) => "player-sheet-contrast",
            Sheet::Find => "player-sheet-find",
            Sheet::Found => "player-sheet-found",
            Sheet::Audio => "player-sheet-audio",
            Sheet::Quality => "player-sheet-quality",
            Sheet::More => "player-sheet-more",
            Sheet::Speed => "player-sheet-speed",
            Sheet::Chapters => "player-sheet-chapters",
            Sheet::Episodes => "player-sheet-episodes",
            Sheet::Info => "player-sheet-info",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Sheet::Subtitles => tr("common.subtitles"),
            Sheet::SubtitleSize => tr("common.subtitle_size"),
            Sheet::SubtitleLook(look) => tr(look.title()),
            Sheet::Find | Sheet::Found => tr("subtitle_search.title"),
            Sheet::Audio => tr("common.audio"),
            Sheet::Quality => tr("common.video_quality"),
            Sheet::More => tr("common.more"),
            Sheet::Speed => tr("player.speed"),
            Sheet::Chapters => tr("player.chapters"),
            Sheet::Episodes => tr("common.episodes"),
            Sheet::Info => tr("player.info"),
        }
    }
}

/// What is saved for each choice, and what the viewer reads.
type Options = &'static [(&'static str, &'static str)];

const FONTS: Options = &[
    ("sans-serif", later("subtitle_style.sans")),
    ("serif", later("subtitle_style.serif")),
    ("monospace", later("subtitle_style.mono")),
];
const COLOURS: Options = &[
    ("white", later("subtitle_style.white")),
    ("yellow", later("subtitle_style.yellow")),
    ("cyan", later("subtitle_style.cyan")),
    ("green", later("subtitle_style.green")),
];
const CONTRASTS: Options = &[
    ("outline", later("subtitle_style.outline")),
    ("shadow", later("subtitle_style.shadow")),
    ("box", later("subtitle_style.background")),
    ("none", later("common.none")),
];

/// One of the choices about how subtitles are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Font,
    Colour,
    Contrast,
}

impl Look {
    const ALL: [Look; 3] = [Look::Font, Look::Colour, Look::Contrast];

    fn title(self) -> &'static str {
        match self {
            Look::Font => later("settings.font"),
            Look::Colour => later("settings.text_colour"),
            Look::Contrast => later("settings.text_contrast"),
        }
    }

    fn options(self) -> Options {
        match self {
            Look::Font => FONTS,
            Look::Colour => COLOURS,
            Look::Contrast => CONTRASTS,
        }
    }

    fn value(self, prefs: &mut Preferences) -> &mut String {
        let style = &mut prefs.subtitle_style;
        match self {
            Look::Font => &mut style.font,
            Look::Colour => &mut style.color,
            Look::Contrast => &mut style.edge,
        }
    }

    /// The saved choice, as its id and its name.
    fn current(self, s: &State) -> (&'static str, &'static str) {
        let mut prefs = s.connection.playback.clone();
        let value = self.value(&mut prefs);
        let options = self.options();
        *options
            .iter()
            .find(|(id, _)| id == value)
            .unwrap_or(&options[0])
    }
}

const SIZES: [f32; 5] = [0.75, 1., 1.25, 1.5, 2.];

fn percent(scale: f32) -> String {
    format!("{}%", (scale * 100.).round() as u32)
}

/// The lines of a sheet, and which of them has focus when it opens.
pub(in crate::ui::screens::watch) struct Lines {
    el: El,
    /// The element that takes focus: a line, by how much it wants it.
    lines: Vec<(El, u8)>,
}

impl Lines {
    pub(in crate::ui::screens::watch) fn new(key: &str) -> Self {
        Lines {
            el: tv::list(key).role("menu"),
            lines: Vec::new(),
        }
    }

    /// Something that is only there to be read.
    pub(in crate::ui::screens::watch) fn note(mut self, el: El) -> Self {
        self.lines.push((el, 0));
        self
    }

    pub(in crate::ui::screens::watch) fn line(
        mut self,
        line: El,
        on_press: impl Fn(&mut State, &mut Tx) + 'static,
    ) -> Self {
        self.lines
            .push((line.role("menuitem").on_press(on_press), 1));
        self
    }

    /// One of several choices. The current one has focus when the sheet opens.
    fn choice(mut self, line: El, on: bool, pick: impl Fn(&mut State, &mut Tx) + 'static) -> Self {
        let line = line.role("menuitemradio").checked(on).on_press(pick);
        self.lines.push((line, if on { 2 } else { 1 }));
        self
    }

    /// A line that leads to another sheet. It has focus again after Back.
    fn leads(self, t: &Theme, screen: &Screen, key: &str, line: Line, to: Sheet) -> Self {
        let line = line.more().build(t).key(key.to_owned());
        self.line(line, move |s, _| open(s, to))
            .back_here(screen.remote.closed == Some(to))
    }

    /// Whether the viewer went on from the last line added, which then has focus after Back.
    pub(in crate::ui::screens::watch) fn back_here(mut self, went: bool) -> Self {
        if let Some((_, want)) = self.lines.last_mut().filter(|_| went) {
            *want = 3;
        }
        self
    }

    pub(in crate::ui::screens::watch) fn build(self) -> El {
        let first = self
            .lines
            .iter()
            .map(|(_, want)| *want)
            .enumerate()
            // The first of those that want it most.
            .rev()
            .max_by_key(|(_, want)| *want)
            .filter(|(_, want)| *want > 0)
            .map(|(at, _)| at);
        let mut list = self.el;
        for (at, (el, _)) in self.lines.into_iter().enumerate() {
            list = list.child(if Some(at) == first {
                el.autofocus()
            } else {
                el
            });
        }
        list
    }
}

fn separator(t: &Theme) -> El {
    el().h(1.)
        .mx(space::S4)
        .my(space::S2)
        .fill(t.line)
        .a11y_hidden()
}

/// The sheet in view.
pub(super) fn view(s: &State, t: &Theme, item: &Item, p: &Playback, screen: &Screen) -> Option<El> {
    let sheet = screen.remote.sheet()?;
    let mut detail = None;
    let lines = Lines::new("player-list");
    let content = match sheet {
        Sheet::Subtitles => subtitle_lines(s, t, item, p, screen, lines).build(),
        Sheet::SubtitleSize => {
            let now = s.connection.playback.subtitle_scale;
            SIZES
                .into_iter()
                .fold(lines, |lines, scale| {
                    let on = scale == now;
                    lines.choice(
                        Line::new(&percent(scale))
                            .checked(on)
                            .build(t)
                            .key(format!("subtitle-size-{}", percent(scale))),
                        on,
                        move |s, tx| {
                            // Without a server plan there is no decoder to tell.
                            s.connection.playback.subtitle_scale = scale;
                            act(s, Action::SetSubtitleScale(scale), tx);
                        },
                    )
                })
                .build()
        }
        Sheet::SubtitleLook(look) => {
            let (now, _) = look.current(s);
            look.options()
                .iter()
                .fold(lines, |lines, &(id, name)| {
                    let on = id == now;
                    lines.choice(
                        Line::new(tr(name))
                            .checked(on)
                            .build(t)
                            .key(format!("subtitle-look-{id}")),
                        on,
                        move |s, _| restyle(s, look, id),
                    )
                })
                .build()
        }
        Sheet::Find => {
            detail = Some(tr("subtitle_search.pick").to_owned());
            subtitles::languages(s, t, lines).build()
        }
        Sheet::Found => {
            detail = Some(tr("subtitle_search.save_help").to_owned());
            subtitles::found(s, t, lines).build()
        }
        Sheet::Audio => audio_lines(t, item, p, lines).build(),
        Sheet::Quality => {
            let plan = p.plan.as_ref()?;
            detail = Some(plan.summary.clone());
            plan.qualities
                .iter()
                .enumerate()
                .fold(lines, |lines, (i, label)| {
                    let on = i == plan.selected;
                    lines.choice(
                        Line::new(label)
                            .checked(on)
                            .build(t)
                            .key(format!("quality-{i}")),
                        on,
                        move |s, tx| act(s, Action::PickQuality(i), tx),
                    )
                })
                .build()
        }
        Sheet::More => more_lines(s, t, item, p, screen, lines).build(),
        Sheet::Speed => SPEEDS
            .into_iter()
            .fold(lines, |lines, speed| {
                let on = (p.speed - speed).abs() < 0.01;
                let normal = (speed == 1.).then(|| tr("player.speed_normal"));
                lines.choice(
                    Line::new(&speed_label(speed))
                        .value(normal)
                        .checked(on)
                        .build(t)
                        .key(format!("speed-{speed}")),
                    on,
                    move |s, tx| act(s, Action::SetSpeed(speed), tx),
                )
            })
            .build(),
        Sheet::Chapters => {
            let now = p.chapter_at(p.position);
            p.chapters
                .iter()
                .enumerate()
                .fold(lines, |lines, (i, chapter)| {
                    let on = now == Some(i);
                    lines.choice(
                        Line::new(&chapter.title)
                            .value(format_time(chapter.start).as_str())
                            .checked(on)
                            .build(t)
                            .key(format!("chapter-{i}")),
                        on,
                        move |s, tx| act(s, Action::PickChapter(i), tx),
                    )
                })
                .build()
        }
        Sheet::Episodes => {
            detail = item.season_number.map(format::season_name);
            episode_lines(s, t, item, lines).build()
        }
        Sheet::Info => info(s, t, item, p),
    };
    Some(
        tv::sheet(
            t,
            tv::Sheet {
                key: sheet.key(),
                title: sheet.title(),
                detail: detail.as_deref(),
                return_to: screen.remote.sheets[0].button(),
            },
            content,
            close_sheet,
        )
        // The video goes on beside the sheet, and a look is judged by the subtitle in it.
        .fill(t.scrim.alpha(0.25)),
    )
}

fn restyle(s: &mut State, look: Look, id: &str) {
    id.clone_into(look.value(&mut s.connection.playback));
    s.connection.save();
    if let Some(player) = &s.player {
        player.send(Command::SubtitleStyle(
            s.connection.playback.subtitle_style.clone(),
        ));
    }
}

/// Joins what is known about a track, and numbers tracks that would read the same.
fn tell_apart(mut tracks: Vec<(String, String)>) -> Vec<(String, String)> {
    let same: Vec<bool> = tracks
        .iter()
        .map(|track| tracks.iter().filter(|other| *other == track).count() > 1)
        .collect();
    for (i, (_, detail)) in tracks.iter_mut().enumerate().filter(|(i, _)| same[*i]) {
        let number = trf!("watch.track", number = i + 1);
        if detail.is_empty() {
            *detail = number;
        } else {
            *detail = format!("{number} · {detail}");
        }
    }
    tracks
}

fn joined(parts: impl IntoIterator<Item = Option<String>>) -> String {
    parts
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// A subtitle format in words, with its name behind them.
pub(in crate::ui::screens::watch) fn subtitle_format(codec: &str) -> String {
    let name = format::subtitle_codec(codec);
    match name.as_str() {
        "" => name,
        "PGS" | "VobSub" | "DVB_SUBTITLE" => trf!("player.subtitle_pictures", format = name),
        _ => trf!("player.subtitle_text", format = name),
    }
}

/// Every subtitle track of the plan, as a name and what else tells it apart.
fn subtitle_words(s: &State, item: &Item) -> Vec<(String, String)> {
    let info = s.player.as_ref().and_then(|p| p.info.as_ref());
    let tracks = session::subtitles(
        session::version(item),
        info.map(|i| i.subtitle_tracks.as_slice()),
    );
    tell_apart(
        tracks
            .iter()
            .map(|track| {
                let detail = joined([
                    track.forced.then(|| tr("player.subtitle_forced").into()),
                    track
                        .hearing_impaired
                        .then(|| tr("player.subtitle_sdh").into()),
                    track
                        .stored_id
                        .is_some()
                        .then(|| tr("player.subtitle_added").into()),
                    Some(subtitle_format(&track.codec)),
                ]);
                (language(&track.language).to_owned(), detail)
            })
            .collect(),
    )
}

/// Every audio track, as a name and how it sounds.
fn audio_words(item: &Item) -> Vec<(String, String)> {
    let Some(version) = session::version(item) else {
        return Vec::new();
    };
    tell_apart(
        version
            .audio_tracks
            .iter()
            .map(|track| {
                let spoken = language(&track.language);
                let label = match track.title.as_deref().filter(|title| *title != spoken) {
                    Some(title) if !title.is_empty() => format!("{spoken}, {title}"),
                    _ => spoken.to_owned(),
                };
                let detail = joined([
                    track.atmos.then(|| "Dolby Atmos".to_owned()),
                    Some(track.layout.clone()),
                    Some(crate::model::audio_codec(&track.codec)),
                ]);
                (label, detail)
            })
            .collect(),
    )
}

fn subtitle_lines(
    s: &State,
    t: &Theme,
    item: &Item,
    p: &Playback,
    screen: &Screen,
    lines: Lines,
) -> Lines {
    let off = p.subtitle.is_none();
    let mut lines = lines.choice(
        Line::new(tr("common.off"))
            .checked(off)
            .build(t)
            .key("track-off"),
        off,
        |s, tx| act(s, Action::PickSubtitle(None), tx),
    );
    for (i, (label, detail)) in subtitle_words(s, item).iter().enumerate() {
        let on = p.subtitle == Some(i);
        let gone = p.subtitles.get(i).is_none_or(|track| track.unavailable);
        let line = Line::new(label)
            .detail(if gone {
                tr("common.unavailable")
            } else {
                detail.as_str()
            })
            .checked(on)
            .disabled(gone)
            .build(t)
            .key(format!("track-{i}"));
        lines = if gone {
            lines.note(line)
        } else {
            lines.choice(line, on, move |s, tx| {
                act(s, Action::PickSubtitle(Some(i)), tx)
            })
        };
    }
    lines = lines.note(separator(t)).leads(
        t,
        screen,
        "subtitle-size",
        Line::new(tr("common.subtitle_size"))
            .value(percent(s.connection.playback.subtitle_scale).as_str()),
        Sheet::SubtitleSize,
    );
    for look in Look::ALL {
        lines = lines.leads(
            t,
            screen,
            &format!("subtitle-{look:?}").to_lowercase(),
            Line::new(tr(look.title())).value(tr(look.current(s).1)),
            Sheet::SubtitleLook(look),
        );
    }
    find_line(s, t, screen, lines, false)
}

/// The way to the subtitle search, when the server has one.
fn find_line(s: &State, t: &Theme, screen: &Screen, lines: Lines, icons: bool) -> Lines {
    if !s.screens.subtitles.available() {
        return lines;
    }
    lines.leads(
        t,
        screen,
        "find-subtitles",
        Line::new(tr("player.search_subtitles")).icon(icons.then_some(&icons::SEARCH)),
        Sheet::Find,
    )
}

fn audio_lines(t: &Theme, item: &Item, p: &Playback, lines: Lines) -> Lines {
    audio_words(item)
        .iter()
        .enumerate()
        .fold(lines, |lines, (i, (label, detail))| {
            let on = p.audio_track == i;
            lines.choice(
                Line::new(label)
                    .detail(Some(detail.as_str()).filter(|d| !d.is_empty()))
                    .checked(on)
                    .build(t)
                    .key(format!("track-{i}")),
                on,
                move |s, tx| act(s, Action::PickAudio(i), tx),
            )
        })
}

fn more_lines(
    s: &State,
    t: &Theme,
    item: &Item,
    p: &Playback,
    screen: &Screen,
    mut lines: Lines,
) -> Lines {
    let party = &s.screens.party;
    let line = |icon: &'static Icon, label| Line::new(label).icon(icon);
    // The room decides on both.
    if !party.active {
        if item.series_id.is_some() {
            lines = lines.leads(
                t,
                screen,
                "more-episodes",
                line(&icons::LIST, tr("common.episodes")),
                Sheet::Episodes,
            );
        }
        lines = lines.leads(
            t,
            screen,
            "more-speed",
            line(&icons::SPEED, tr("player.speed")).value(speed_label(p.speed).as_str()),
            Sheet::Speed,
        );
    }
    if !p.chapters.is_empty() {
        let now = p.chapter_at(p.position).map(|i| &p.chapters[i].title);
        lines = lines.leads(
            t,
            screen,
            "more-chapters",
            line(&icons::CHAPTERS, tr("player.chapters")).value(now.map(String::as_str)),
            Sheet::Chapters,
        );
    }
    lines = find_line(s, t, screen, lines, true);
    if party.available() || party.room.is_some() {
        lines = lines.line(
            line(&icons::USERS, tr("party.title"))
                .more()
                .build(t)
                .key("more-party"),
            |s, _| {
                s.screens.watch.remote.close();
                crate::ui::screens::party::open(s);
            },
        );
    }
    lines.leads(
        t,
        screen,
        "more-info",
        line(&icons::INFO, tr("player.info")),
        Sheet::Info,
    )
}

/// The season this episode is in.
fn episode_lines(s: &State, t: &Theme, item: &Item, lines: Lines) -> Lines {
    let series = item.series_id.as_deref().unwrap_or_default();
    s.catalog
        .series_episodes(series)
        .into_iter()
        .filter(|episode| episode.season_number == item.season_number)
        .fold(lines, |lines, episode| {
            let on = episode.id == item.id;
            let label = match episode.episode_number {
                Some(number) => format!("{number}. {}", episode.title),
                None => episode.title.clone(),
            };
            let detail = joined([
                Some(episode.row_length()),
                episode.is_played().then(|| tr("player.watched").into()),
            ]);
            let gone = episode.availability != Availability::Available;
            let line = Line::new(&label)
                .detail(detail.as_str())
                .checked(on)
                .disabled(gone)
                .build(t)
                .key(format!("episode-{}", episode.id));
            if gone {
                return lines.note(line);
            }
            let id = episode.id.clone();
            lines.choice(line, on, move |s, tx| {
                s.screens.watch.remote.close();
                if s.screens.watch.id.as_ref() != Some(&id) {
                    switch(s, id.clone(), tx);
                }
            })
        })
}

/// How the video reaches the screen: what the server does to it, and the tracks in use.
fn info(s: &State, t: &Theme, item: &Item, p: &Playback) -> El {
    let fact = |label: &str, value: String| {
        col()
            .w_full()
            .px(space::S4)
            .py(space::S2)
            .gap(space::S1)
            .child(text(label.to_owned()).font(font::STRONG).color(t.fg_3))
            .child(text(value).font(font::SETTING).color(t.fg).wrap())
    };
    let words =
        |(label, detail): &(String, String)| joined([Some(label.clone()), Some(detail.clone())]);
    let mut lines = Lines::new("player-list");
    if let Some(plan) = &p.plan {
        lines = lines.note(fact(tr("common.playback"), plan.summary.clone()));
    }
    if let Some(version) = session::version(item) {
        lines = lines.note(fact(tr("player.video"), version.label()));
    }
    if let Some(audio) = audio_words(item).get(p.audio_track) {
        lines = lines.note(fact(tr("common.audio"), words(audio)));
    }
    let subtitle = p
        .subtitle
        .and_then(|i| subtitle_words(s, item).get(i).map(words));
    lines = lines.note(fact(
        tr("common.subtitles"),
        subtitle.unwrap_or_else(|| tr("common.off").into()),
    ));
    if s.player.is_some() {
        let ahead = (p.buffered - p.position).max(0.).round();
        lines = lines.note(fact(
            tr("player.loaded_ahead"),
            trf!("player.seconds", seconds = ahead),
        ));
    }
    lines
        .note(separator(t))
        .line(
            Line::new(tr("common.close"))
                .icon(&icons::X)
                .build(t)
                .key("info-close"),
            |s, _| close_sheet(s),
        )
        .build()
}
