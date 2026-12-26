//! What the page of a title has on a television in place of the desktop's parts: a first screen
//! with one row of labelled buttons, the seasons as tabs, and sheets for everything that is
//! longer than the screen or needed less often.

use rune::{
    El, FocusGroupAxis, Key, KeyEvent, SurfaceFit, TextStyle, Tx, col, el, memo, row, spacer, text,
};

use super::{Target, actions, episodes, hero, info, target};
use crate::app::{Route, State, online};
use crate::i18n::{tr, trf};
use crate::model::{
    AudioTrackText, CatalogText, Id, Item, ItemText, Kind, MediaVersionText, format,
};
use crate::theme::{
    Theme,
    tok::{radius, size, space},
};
use crate::ui::kit::overlay::{Entry, Item as MenuItem, Menu, Open, menu};
use crate::ui::kit::tile::{Shape, Shelf, poster_width};
use crate::ui::kit::{Button, tv};
use crate::ui::screens::cards;
use crate::ui::tv::{GLIDE, edge, focus_sidebar, top};
use crate::ui::{art, font, icons, shell};

/// A film fills the first screen but for the heading of what comes next. A series leaves room
/// for its seasons and the first of an episode's picture.
const FILM_H: f32 = 480.;
const SERIES_H: f32 = 392.;
/// The words sit this far above the hero's bottom edge.
const COPY_BOTTOM: f32 = space::S5;
/// A synopsis wider than this is hard to read across a room.
const WORDS_W: f32 = 640.;

pub(super) const ACTIONS: &str = "detail-actions";
const DETAILS: &str = "detail-details";
const ABOUT: &str = "detail-about";
const FORGET: &str = "detail-forget";
const SEASONS: &str = "detail-season";
const SEASON_BUTTON: &str = "detail-season-trigger";

/// Where the remote starts: on Play, or back on the tile it left the page from.
pub fn enter(s: &mut State, back: Option<&str>, tx: &mut Tx) {
    let Some(target) = target(s) else {
        return tx.focus("detail-missing", true);
    };
    let Some(key) = back else {
        return tx.focus(ACTIONS, true);
    };
    // The rows below the first screen may not be built yet, so go there first.
    let section = if let Some(id) = key.strip_prefix("detail-ep-") {
        let shown = target
            .season
            .filter(|x| episodes::state(s, &x.id).is_none());
        let shown = shown.map_or_else(Vec::new, |x| s.catalog.episodes(&x.id));
        // Playing on into the next season leaves nothing to return to in this one.
        if !shown.iter().any(|ep| ep.id == id) {
            return tx.focus(ACTIONS, true);
        }
        "detail-sec-episodes"
    } else if key.starts_with("detail-person-") {
        "detail-sec-people"
    } else if key.starts_with("detail-similar-") {
        "detail-sec-similar"
    } else {
        return tx.focus(key, true);
    };
    tx.scroll_center(section);
    tx.focus_when_shown(key, true);
}

/// The picture, what the title is, and what to do with it.
pub(super) fn first_screen(
    s: &State,
    t: &Theme,
    target: &Target,
    width: f32,
    theme_fp: u64,
    catalog_seq: u64,
) -> El {
    let item = target.item;
    let h = if item.kind == Kind::Series {
        SERIES_H
    } else {
        FILM_H
    };
    let version = (
        theme_fp,
        catalog_seq,
        item.id.as_str(),
        width.to_bits(),
        s.appearance.grain,
    );
    memo("detail-hero", version, || {
        let page = t;
        let t = &t.hero();
        let m = t.margin(width);
        let room = width - 2. * m;
        let fit = hero::title_fit(&item.title, width, room);
        let mut copy = col()
            .absolute(m, 0.)
            .w(room)
            .h(h - COPY_BOTTOM)
            .justify_end()
            .child(
                text(item.title.clone())
                    .key("detail-title")
                    .font(fit.style)
                    .color(t.fg)
                    .role("heading")
                    .ml(-fit.style.size * 0.034)
                    .wrap(),
            )
            .child(hero::facts(s, t, target, false).mt(space::S3));
        if let Some(progress) = hero::film_progress(t, target) {
            copy = copy.child(progress.mt(space::S4));
        }
        if let Some(words) = item.overview.as_ref().or(item.tagline.as_ref()) {
            copy = copy.child(
                text(words.clone())
                    .key("detail-overview")
                    .font(font::BODY_L.lh(23.))
                    .color(t.fg_2)
                    .mt(space::S3)
                    .max_w(WORDS_W)
                    .wrap()
                    .max_lines(3),
            );
        }
        copy = copy.child(buttons(s, t, target).mt(space::S5));

        // A widescreen backdrop as wide as the page, a little higher than its middle.
        let picture_h = (width * 9. / 16.).round();
        let picture = s.still(&item.backdrop);
        picture.prioritize(t, width, picture_h);
        let backdrop = el()
            .size(width, h - art::scrim::DETAIL_INSET)
            .fill(t.bg)
            .clip_rounded(0.)
            .child(picture.el_on(t, width, picture_h, t.bg));
        let mut scrim = art::scrim::detail_hero(page, width, h);
        if s.appearance.grain && t.dark {
            scrim = art::scrim::with_grain(scrim, width, h);
        }
        el().key("detail-hero")
            .w_full()
            .h(h)
            .clip_rounded(0.)
            .child(
                el().size(width, h)
                    .inert()
                    .a11y_hidden()
                    .child(backdrop)
                    .child(scrim.absolute(0., 0.))
                    .absolute(0., 0.),
            )
            .child(copy)
    })
}

/// Play, the watchlist, everything there is to read, and the rest.
fn buttons(s: &State, t: &Theme, target: &Target) -> El {
    let item = target.item;
    let watchlist = actions::watchlist(t, target, actions::Layout::Full);
    let mut out = row()
        .key(ACTIONS)
        .items_center()
        // The ring of one button must not reach the next.
        .gap(tv::BUTTONS)
        .child(actions::play(s, t, target, false))
        .child(watchlist);
    if has_details(s, item) {
        out = out.child(
            Button::new(tr("detail.details"))
                .lg()
                .on_art(t.dark)
                .icon(&icons::INFO)
                .build(t)
                .key("detail-details-trigger")
                .on_press(|s: &mut State| s.menus.show(DETAILS, &[])),
        );
    }
    let more = Button::new(tr("common.more"))
        .lg()
        .on_art(t.dark)
        .icon(&icons::MORE)
        .build(t);
    out = out.child(
        menu::trigger(more, actions::MORE_MENU, false)
            .key("detail-more-trigger")
            .on_press(|s: &mut State| {
                let Some(target) = super::target(s) else {
                    return;
                };
                let entries = more_entries(s, &target);
                s.menus.show(actions::MORE_MENU, &entries);
            }),
    );
    // Play takes no focus when there is nothing to play.
    let first = if s.catalog.play_id(item).is_some() {
        "detail-play"
    } else {
        "detail-watchlist"
    };
    edge(top(out), first.to_owned()).chain_on_key(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
        ev.key == Key::Down && down_from_actions(s, tx)
    })
}

fn down_from_actions(s: &mut State, tx: &mut Tx) -> bool {
    match seasons_stop(s) {
        Some(key) => {
            tx.focus(key, true);
            true
        }
        None => to_episodes(s, tx),
    }
}

/// How a series lets its season be chosen.
#[derive(PartialEq)]
enum Picker {
    /// There is one season, so nothing to choose.
    None,
    Tabs,
    /// More seasons than fit beside each other.
    Sheet,
}

fn season_name(season: &Item) -> String {
    season
        .season_number
        .map_or_else(|| season.title.clone(), format::season_name)
}

/// How wide a tab is. A little too wide does no harm.
fn tab_width(name: &str) -> f32 {
    name.chars().count() as f32 * 10. + 2. * space::S5
}

fn picker(s: &State, series: &Item) -> Picker {
    let seasons = s.catalog.seasons(&series.id);
    if seasons.len() < 2 {
        return Picker::None;
    }
    // The page is always this wide on a television.
    let room = 1024. - shell::sidebar::CLOSED - 2. * size::MARGIN_TV;
    let tabs: f32 = seasons
        .iter()
        .map(|x| tab_width(&season_name(x)) + space::S2)
        .sum();
    if tabs <= room {
        Picker::Tabs
    } else {
        Picker::Sheet
    }
}

fn season_key(id: &str) -> String {
    format!("detail-season-{id}")
}

/// The control over the episodes that the remote stops at, when there is one.
fn seasons_stop(s: &State) -> Option<String> {
    let target = target(s)?;
    let season = target.season?;
    match picker(s, target.item) {
        Picker::None => None,
        Picker::Tabs => Some(season_key(&season.id)),
        Picker::Sheet => Some(SEASON_BUTTON.into()),
    }
}

/// Up from the episodes: to the seasons, or to Play when there is nothing between.
pub(super) fn above_episodes(s: &mut State, tx: &mut Tx) {
    tx.focus(seasons_stop(s).unwrap_or_else(|| ACTIONS.into()), true);
}

/// The episode the remote was on in this season, else the one to watch next.
fn to_episodes(s: &mut State, tx: &mut Tx) -> bool {
    let Some(target) = target(s) else {
        return false;
    };
    let Some(season) = target.season else {
        return false;
    };
    match episodes::state(s, &season.id) {
        // They are here in a moment.
        Some(Ok(())) => return true,
        Some(Err(_)) => {
            tx.focus("episodes-retry", true);
            return true;
        }
        None => {}
    }
    let all = s.catalog.episodes(&season.id);
    let has = |id: &str| all.iter().any(|ep| ep.id == id);
    let left = s.screens.detail.episode.as_deref().filter(|id| has(id));
    let next = s.catalog.play_id(target.item);
    let id = left
        .or_else(|| Some(target.route_id).filter(|id| has(id)))
        .or_else(|| next.as_deref().filter(|id| has(id)))
        .or_else(|| all.first().map(|ep| ep.id.as_str()));
    let Some(id) = id else { return false };
    tx.focus(episodes::key(id), true);
    true
}

/// Which season it is and how far along: tabs, or a button that opens the list of them. A tab
/// changes the season with Enter, because each one has to be fetched.
pub(super) fn seasons(s: &State, t: &Theme, target: &Target, season: &Item, tally: &str) -> El {
    let series = target.item;
    let how = picker(s, series);
    let line = row()
        .key("detail-season-bar")
        .w_full()
        .items_center()
        .gap(space::S2);
    let count = text(tally.to_owned())
        .key("detail-tally")
        .font(font::num(font::BODY_L))
        .color(t.fg_3)
        .truncate()
        .shrink();
    let line = match how {
        Picker::None => {
            return line
                .gap(space::S4)
                .items_baseline()
                .child(
                    text(season_name(season))
                        .font(font::HEAD_L)
                        .color(t.fg)
                        .role("heading"),
                )
                .child(count);
        }
        Picker::Sheet => {
            let button = Button::new(&season_name(season))
                .lg()
                .trailing(&icons::CHEVRON_DOWN)
                .build(t);
            line.child(
                menu::trigger(button, SEASONS, false)
                    .key(SEASON_BUTTON)
                    .on_press(|s: &mut State| {
                        let Some(target) = self::target(s) else {
                            return;
                        };
                        let entries = season_entries(s, &target);
                        s.menus.show(SEASONS, &entries);
                    })
                    .on_key(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
                        // Nothing else is on this line.
                        if ev.key == Key::Left {
                            focus_sidebar(s, tx);
                        }
                        matches!(ev.key, Key::Left | Key::Right)
                    }),
            )
            .child(count.ml(space::S2))
        }
        Picker::Tabs => {
            let all = s.catalog.seasons(&series.id);
            let first = all.first().map(|x| season_key(&x.id)).unwrap_or_default();
            let tabs = all.iter().map(|x| tab(t, x, x.id == season.id));
            let tabs = row()
                .key("detail-seasons")
                .role("radiogroup")
                .label(tr("detail.season"))
                .gap(space::S2)
                .focus_group()
                .focus_group_axis(FocusGroupAxis::Horizontal)
                .focus_group_wrap(false)
                .focus_group_active(season_key(&season.id))
                .no_focus_follows()
                .children(tabs);
            let tabs = line.child(edge(tabs, first));
            // Two or three seasons leave room for it.
            if all.len() < 4 {
                tabs.child(spacer()).child(count)
            } else {
                tabs
            }
        }
    };
    line.chain_on_key(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| match ev.key {
        Key::Up => {
            tx.focus(ACTIONS, true);
            true
        }
        Key::Down => to_episodes(s, tx),
        _ => false,
    })
    .on_focus_within_change(|_: &mut State, on: bool, tx: &mut Tx| {
        if on && tx.focus_visible() {
            tx.scroll_center(episodes::SHELF);
        }
    })
}

fn tab(t: &Theme, season: &Item, on: bool) -> El {
    let name = season_name(season);
    let ink = if on { t.fg } else { t.fg_3 };
    let id = season.id.clone();
    let mut tab = row()
        .key(season_key(&season.id))
        .h(tv::LINE)
        .px(space::S4)
        .center()
        .role("radio")
        .checked(on)
        .label(name.clone())
        .child(
            tv::ink(text(name), t, ink)
                .font(font::SETTING)
                .a11y_hidden(),
        );
    if on {
        tab = tab.fill(t.surface_2);
    }
    tv::lit(tab, t)
        .no_focus_follows()
        .on_press(move |s: &mut State| pick_season(s, &id))
}

fn pick_season(s: &mut State, id: &str) {
    let Some(target) = target(s) else { return };
    let (series, route) = (target.item.id.clone(), target.route_id.to_owned());
    s.screens.detail.pick_season(&series, &route, id);
}

fn season_entries(s: &State, target: &Target) -> Vec<Entry> {
    let now = target.season.map(|x| x.id.as_str());
    let seasons = s.catalog.seasons(&target.item.id);
    let line = |x: &&Item| {
        let (total, watched) = s.catalog.season_tally(&x.id);
        let mut line = MenuItem::new(x.id.clone(), season_name(x)).checked(now == Some(&x.id));
        if watched > 0 {
            line = line.hint(format!("{watched}/{total}"));
        }
        line.into()
    };
    seasons.iter().map(line).collect()
}

/// The More sheet. Everything in it says what it does, so it also has what the desktop keeps
/// next to Play as an icon.
fn more_entries(s: &State, target: &Target) -> Vec<Entry> {
    let item = target.item;
    let mut out: Vec<Entry> = Vec::new();
    let playable = s.catalog.playable(item);
    // Otherwise Play starts there anyway.
    if playable.is_some_and(Item::is_in_progress) {
        out.push(
            MenuItem::new("restart", tr("detail.play_from_start"))
                .icon(&icons::SKIP_BACK)
                .into(),
        );
    }
    let (heart, favourite) = if item.user.is_favorite {
        (&icons::HEART_FILL, tr("actions.favourite_remove"))
    } else {
        (&icons::HEART, tr("actions.favourite_add"))
    };
    out.push(MenuItem::new("favourite", favourite).icon(heart).into());
    let watched = if actions::is_watched(s, target) {
        tr("actions.mark_unwatched")
    } else {
        tr("actions.mark_watched")
    };
    out.push(MenuItem::new("watched", watched).icon(&icons::CHECK).into());
    out.extend(actions::season_entry(s, target));
    out.extend(actions::seasons_entry(s, target));
    if playable.is_some() && s.screens.party.available() {
        out.push(actions::party_entry());
    }
    if playable.is_some_and(|p| p.versions.len() > 1) {
        out.push(
            MenuItem::new("version", tr("detail.change_version"))
                .icon(&icons::LAYERS)
                .more()
                .into(),
        );
    }
    out.push(Entry::Separator);
    out.push(actions::refresh_entry());
    if item.kind != Kind::Series && item.is_in_progress() {
        out.push(actions::forget_entry());
    }
    out
}

fn forget_entries() -> Vec<Entry> {
    vec![
        MenuItem::new("keep", tr("detail.keep_progress")).into(),
        MenuItem::new("forget", tr("detail.clear_progress"))
            .icon(&icons::X)
            .danger()
            .into(),
    ]
}

/// The page's sheets.
pub(super) fn sheets(s: &State, t: &Theme, target: &Target) -> Vec<El> {
    let (versions, forget) = (s.menus.is(actions::VERSION_MENU), s.menus.is(FORGET));
    let title = &target.item.title;
    let mut out = Vec::new();
    if versions || forget || s.menus.is(actions::MORE_MENU) {
        // It stays where it is while one of its lines has a sheet of its own open.
        let open = Open {
            menu: Some(actions::MORE_MENU.to_owned()),
            ..s.menus.clone()
        };
        out.extend(
            Menu::new(
                actions::MORE_MENU,
                "detail-more-trigger",
                &more_entries(s, target),
            )
            .label(tr("common.more"))
            .subject(title)
            .build(t, &open, |s| &mut s.menus, pick_more),
        );
    }
    let line = |id: &str| menu::item_key(actions::MORE_MENU, id);
    if versions {
        out.extend(
            Menu::new(
                actions::VERSION_MENU,
                &line("version"),
                &actions::version_entries(s, target)[1..],
            )
            .label(tr("detail.version"))
            .subject(title)
            .under(actions::MORE_MENU)
            .build(t, &s.menus, |s| &mut s.menus, actions::pick_version),
        );
    }
    if forget {
        out.extend(
            Menu::new(FORGET, &line("forget"), &forget_entries())
                .label(tr("detail.clear_progress_question"))
                .under(actions::MORE_MENU)
                .build(
                    t,
                    &s.menus,
                    |s: &mut State| &mut s.menus,
                    |s, id, tx| {
                        if id == "forget" {
                            actions::pick_more(s, id, tx);
                        }
                    },
                ),
        );
    }
    if s.menus.is(SEASONS) {
        out.extend(
            Menu::new(SEASONS, SEASON_BUTTON, &season_entries(s, target))
                .label(tr("detail.season"))
                .build(
                    t,
                    &s.menus,
                    |s: &mut State| &mut s.menus,
                    |s, id, _| pick_season(s, id),
                ),
        );
    }
    if s.menus.is(DETAILS) {
        out.push(details(s, t, target));
    }
    if s.menus.is(ABOUT) {
        out.extend(about_episode(s, t));
    }
    out
}

fn pick_more(s: &mut State, id: &str, tx: &mut Tx) {
    match id {
        "favourite" => actions::toggle_favourite(s, tx),
        "watched" => actions::toggle_watched(s, tx),
        "version" => {
            let Some(target) = target(s) else { return };
            let entries = actions::version_entries(s, &target);
            s.menus.show(actions::VERSION_MENU, &entries[1..]);
        }
        "forget" => s.menus.show(FORGET, &forget_entries()),
        _ => actions::pick_more(s, id, tx),
    }
}

fn has_details(s: &State, item: &Item) -> bool {
    item.overview.is_some()
        || item.tagline.is_some()
        || !s.catalog.billing(item).is_empty()
        || s.catalog
            .playable(item)
            .is_some_and(|p| !p.versions.is_empty())
}

/// A quiet word over what it is about.
fn labelled(t: &Theme, label: &str, words: &str) -> El {
    col()
        .w_full()
        .gap(space::S1)
        .child(text(label.to_owned()).font(font::STRONG).color(t.fg_3))
        .child(tv::prose(t, words))
}

fn part(t: &Theme, words: &str) -> El {
    text(words.to_owned())
        .font(font::HEAD_M)
        .color(t.fg)
        .role("heading")
        .pt(space::S3)
}

/// Everything there is to read about the title: the whole synopsis, who made it, and the file
/// that would play.
fn details(s: &State, t: &Theme, target: &Target) -> El {
    let item = target.item;
    let mut body = col().w_full().gap(space::S4);
    if let Some(tagline) = &item.tagline {
        body = body.child(part(t, tagline).wrap().pt(0.));
    }
    if let Some(overview) = &item.overview {
        body = body.child(tv::prose(t, overview));
    }
    if let Some(original) = &item.original_title {
        body = body.child(
            text(trf!("detail.original_title", title = original))
                .font(font::BODY_L)
                .color(t.fg_3)
                .wrap(),
        );
    }
    let credits = s.catalog.billing(item);
    for line in credits {
        body = body.child(labelled(t, line.job, &line.names.join(", ")));
    }
    if let Some(playable) = s.catalog.playable(item)
        && let Some(version) = playable.versions.first()
    {
        body = body.child(part(t, tr("detail.media")));
        // The file is one of its episodes, so say which.
        if let Some(code) = playable.episode_code().filter(|_| playable.id != item.id) {
            body = body.child(
                text(format!("{code}  ·  {}", playable.title))
                    .font(font::BODY_L)
                    .color(t.fg_3)
                    .wrap(),
            );
        }
        let mut facts =
            col()
                .w_full()
                .gap(space::S2)
                .child(info::fact(t, &icons::FILM, version.label()));
        if let Some(audio) = version.default_audio() {
            facts = facts.child(info::fact(t, &icons::AUDIO, audio.label()));
        }
        if let Some(subtitles) = version.subtitles_line() {
            facts = facts.child(info::fact(t, &icons::SUBTITLES, subtitles));
        }
        body = body.child(facts);
    }
    tv::reader(
        t,
        tv::Sheet {
            key: "detail-details-sheet",
            title: &item.title,
            detail: None,
            return_to: "detail-details-trigger",
        },
        body,
        |s: &mut State| s.menus.close(),
    )
}

/// Opens the whole synopsis of an episode, of which its card shows the first lines.
pub fn open_about(s: &mut State, id: Id) {
    s.screens.detail.about = Some(id);
    s.menus.show(ABOUT, &[]);
}

fn about_episode(s: &State, t: &Theme) -> Option<El> {
    let episode = s.catalog.item(s.screens.detail.about.as_ref()?)?;
    Some(tv::reader(
        t,
        tv::Sheet {
            key: "detail-about-sheet",
            title: &episodes::title(episode),
            detail: Some(&episodes::facts(episode))
                .filter(|x| !x.is_empty())
                .map(|x| x.as_str()),
            return_to: &episodes::key(&episode.id),
        },
        tv::prose(t, episode.overview.as_deref()?),
        |s: &mut State| s.menus.close(),
    ))
}

/// An episode under the remote: its picture grows, and its words are large enough to choose by.
pub(super) fn episode_words(
    t: &Theme,
    title: &str,
    facts: &str,
    synopsis: Option<&str>,
) -> Vec<El> {
    let line = |words: &str, font: TextStyle| text(words.to_owned()).w_full().font(font);
    let mut out = vec![
        // Below the picture's ring.
        line(title, font::SETTING.lh(22.))
            .mt(space::S4)
            .color(t.fg)
            .truncate(),
        line(facts, font::num(font::BODY.lh(20.)))
            .color(t.fg_3)
            .truncate(),
    ];
    out.extend(synopsis.map(|words| {
        line(words, font::BODY_L.lh(21.))
            .mt(space::S1)
            .color(t.fg_2)
            .wrap()
            .max_lines(2)
    }));
    out
}

/// How tall [`episode_words`] is.
pub(super) const EPISODE_WORDS: f32 = space::S4 + 22. + 20. + space::S1 + 2. * 21.;

/// The button that asks for the episodes again goes away with the message it stands under.
pub(super) fn retry(s: &mut State, tx: &mut Tx) {
    online::retry_season(s);
    above_episodes(s, tx);
}

const PORTRAIT_H: f32 = 184.;
const BIOGRAPHY: &str = "person-biography";
const READ_MORE: &str = "person-read-more";
const TITLES: &str = "person-title";
/// About what fits in the lines of a biography that the page shows.
const BIO_SHOWN: usize = 260;

/// Who it is and what they are in, all on one screen. A long biography opens in a sheet.
pub(super) fn person(s: &State, t: &Theme, width: f32, id: &str) -> El {
    let m = t.margin(width);
    let mut page = col().key("person").w_full().pb(space::S3);
    let Some(p) = s.online.people.get(id) else {
        return page;
    };
    let mut words = col()
        .grow(1.)
        .shrink()
        .min_w(0.)
        .max_w(WORDS_W)
        .items_start()
        .gap(space::S2)
        .child(
            text(p.name.clone())
                .key("person-name")
                .font(font::DISPLAY_S)
                .color(t.fg)
                .wrap()
                .role("heading"),
        );
    let life = super::related::life(p);
    if !life.is_empty() {
        words = words.child(text(life).font(font::BODY_L).color(t.fg_3).wrap());
    }
    let bio = p.bio.as_deref().map(str::trim).filter(|v| !v.is_empty());
    if let Some(bio) = bio {
        words = words.child(
            text(bio.to_owned())
                .font(font::BODY_L.lh(23.))
                .color(t.fg_2)
                .wrap()
                .max_lines(3),
        );
        if is_long(bio) {
            let more = Button::new(tr("detail.read_more"))
                .build(t)
                .key(READ_MORE)
                .mt(space::S1)
                .on_press(|s: &mut State| s.menus.show(BIOGRAPHY, &[]));
            words = words.child(edge(top(row().child(more)), READ_MORE.to_owned()));
        }
    }
    let mut head = row()
        .w_full()
        .px(m)
        .pt(tv::TOP)
        .pb(space::S6)
        .items_center()
        .gap(space::S6);
    if let Some(photo) = p.photo.as_ref().and_then(|photo| s.image(photo)?.pixels()) {
        let w = (PORTRAIT_H / 1.4).round();
        head = head.child(
            el().size(w, PORTRAIT_H)
                .clip_rounded(radius::R3)
                .pixels_fit(&photo, SurfaceFit::Fill)
                .a11y_hidden(),
        );
    }
    page = page.child(head.child(words));
    let titles: Vec<_> = p
        .titles
        .iter()
        .filter_map(|id| s.catalog.item(id))
        .collect();
    if titles.is_empty() {
        return page;
    }
    let lane = super::related::lane(t, width, poster_width(t, width));
    page.child(
        Shelf::new(TITLES, tr("detail.in_library"))
            .size(lane.tile, Shape::Poster.height(lane.tile))
            .above(|_, tx| {
                tx.focus(READ_MORE, true);
                tx.scroll_to_with(shell::SCROLL_KEY, 0., 0., GLIDE);
            })
            .tiles(
                titles.into_iter().enumerate().map(|(i, item)| {
                    cards::poster(s, item, t, (lane, i), &format!("{TITLES}-{i}"))
                }),
            )
            .build(t),
    )
}

/// On the first title, or on the biography of someone with none here.
pub fn enter_person(s: &mut State, tx: &mut Tx) {
    let Route::Person(id) = &s.route else { return };
    let person = s.online.people.get(id);
    let titled = person.is_some_and(|p| p.titles.iter().any(|id| s.catalog.item(id).is_some()));
    let long = person.is_some_and(|p| p.bio.as_deref().is_some_and(is_long));
    if titled {
        tx.focus(format!("{TITLES}-0"), true);
    } else if long {
        tx.focus(READ_MORE, true);
    } else {
        focus_sidebar(s, tx);
    }
}

/// The page shows only the start of it.
fn is_long(bio: &str) -> bool {
    let bio = bio.trim();
    bio.chars().count() > BIO_SHOWN || bio.contains('\n')
}

pub(super) fn biography(s: &State, t: &Theme, id: &str) -> Option<El> {
    let p = s.online.people.get(id).filter(|_| s.menus.is(BIOGRAPHY))?;
    Some(tv::reader(
        t,
        tv::Sheet {
            key: "person-biography-sheet",
            title: &p.name,
            detail: Some(&super::related::life(p))
                .filter(|x| !x.is_empty())
                .map(|x| x.as_str()),
            return_to: READ_MORE,
        },
        tv::prose(t, p.bio.as_deref()?.trim()),
        |s: &mut State| s.menus.close(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Session;
    use crate::model::{Availability, CastCredit, Catalog, MediaVersion, Person, VideoRange};
    use crate::ui::tv::tests::{focus, place, press, television};
    use rune::Runtime;

    const LONG: &str = "The harbour master finds a passenger who should not be aboard and a \
        logbook that ends three days early. As the town closes its doors and the only road \
        floods, old debts come due, and the people who once swore to leave have to decide \
        whom they will let in and what they are ready to forget about that night.";

    fn version(file: &str, edition: Option<&str>) -> MediaVersion {
        MediaVersion {
            file_id: file.into(),
            resolution: "1080p".into(),
            codec_video: "hevc".into(),
            video_range: VideoRange::Sdr,
            duration_seconds: 6000,
            edition: edition.map(str::to_owned),
            audio_tracks: vec![],
            subtitle_tracks: vec![],
            chapters: vec![],
            trickplay_available: false,
            intro: None,
            credits: None,
        }
    }

    /// A started film with two versions, a cast of ten and ten films like it, and a series of
    /// `seasons` seasons with six episodes each, the third of them next.
    fn catalogue(seasons: u32) -> State {
        let mut film = Item::new("film", Kind::Movie, "lib", "Film");
        film.runtime_seconds = Some(6000);
        film.user.position_seconds = Some(1200);
        film.overview = Some([LONG; 4].join(" "));
        film.versions = vec![version("a", None), version("b", Some("Director's cut"))];
        film.cast = (0..10)
            .map(|i| CastCredit {
                person_id: if i == 1 {
                    String::new()
                } else {
                    format!("p-{i}")
                },
                name: format!("Person {i}"),
                character: "Someone".into(),
                photo: None,
                order: i,
            })
            .collect();
        let mut show = Item::new("show", Kind::Series, "lib", "Show");
        show.overview = Some(LONG.into());
        show.cast = film.cast.clone();
        let mut items = vec![film, show];
        for i in 0..10 {
            let mut like = Item::new(&format!("like-{i}"), Kind::Movie, "lib", "Like");
            like.runtime_seconds = Some(6000);
            items.push(like);
        }
        for n in 1..=seasons {
            let mut season = Item::new(&format!("s{n}"), Kind::Season, "lib", "Season");
            season.series_id = Some("show".into());
            season.season_number = Some(n);
            items.push(season);
            for e in 1..=6 {
                let mut ep = Item::new(&format!("s{n}e{e}"), Kind::Episode, "lib", "Episode");
                ep.series_id = Some("show".into());
                ep.season_id = Some(format!("s{n}"));
                ep.season_number = Some(n);
                ep.episode_number = Some(e);
                ep.runtime_seconds = Some(1800);
                ep.overview = Some(LONG.into());
                ep.user.played = n == 1 && e < 3;
                items.push(ep);
            }
        }
        let mut s = State {
            session: Session::SignedIn,
            catalog: Catalog::new(vec![], items, vec![], vec![]),
            ..State::default()
        };
        let like = (0..10).map(|i| format!("like-{i}")).collect::<Vec<_>>();
        s.online.similar.insert("film".into(), like.clone());
        let person = |bio: Option<&str>, titles: Vec<Id>| Person {
            name: "Person".into(),
            bio: bio.map(str::to_owned),
            birthplace: None,
            birth_date: Some("1974".into()),
            death_date: None,
            photo: None,
            titles,
        };
        s.online
            .people
            .insert("p-0".into(), person(Some(LONG), like));
        s.online
            .people
            .insert("p-2".into(), person(Some(LONG), vec![]));
        s.online.people.insert("p-3".into(), person(None, vec![]));
        s
    }

    fn open(seasons: u32, route: Route) -> Runtime<State> {
        let mut s = catalogue(seasons);
        s.route = route;
        television(s)
    }

    fn walk(rt: &mut Runtime<State>, keys: &[Key]) {
        for key in keys {
            press(rt, key.clone());
        }
    }

    fn settle(rt: &mut Runtime<State>) {
        for _ in 0..12 {
            rt.frame(0.1);
        }
    }

    /// The page has moved so that the whole shelf keyed `key` is on it.
    fn in_view(rt: &mut Runtime<State>, key: &str) {
        settle(rt);
        let [_, y, _, h] = place(rt, key);
        assert!(y >= 0. && y + h <= 576., "{key}: {y} {h}");
    }

    #[test]
    fn a_film_from_top_to_bottom_and_back() {
        let mut rt = open(0, Route::Detail("film".into()));
        assert_eq!(focus(&rt), "detail-play");
        // Everything on the first screen is in view, and so is the start of what follows.
        assert!(place(&rt, "detail-title")[1] > 0.);
        let people = place(&rt, "detail-people");
        assert!(people[1] < 540., "{people:?}");
        assert!(rt.find("detail-favourite").is_none());
        for key in ["watchlist", "details-trigger", "more-trigger"] {
            press(&mut rt, Key::Right);
            assert_eq!(focus(&rt), format!("detail-{key}"));
        }
        press(&mut rt, Key::Down);
        assert!(focus(&rt).starts_with("detail-person-"), "{}", focus(&rt));
        in_view(&mut rt, "detail-people");
        // The row holds its first tile, and Left opens the sidebar from there.
        while focus(&rt) != "detail-person-0" {
            press(&mut rt, Key::Left);
        }
        // Someone without a page is no gap in the row.
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "detail-person-1");
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.route, Route::Detail("film".into()));
        press(&mut rt, Key::Down);
        assert!(focus(&rt).starts_with("detail-similar-"));
        in_view(&mut rt, "detail-similar");
        press(&mut rt, Key::Up);
        assert!(focus(&rt).starts_with("detail-person-"));
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "detail-play");
        settle(&mut rt);
        assert_eq!(place(&rt, "detail-hero")[1], 0.);
    }

    /// The cast moves on under the buttons, and Left must not go down to it.
    #[test]
    fn left_from_the_first_button_opens_the_sidebar() {
        let mut rt = open(0, Route::Detail("film".into()));
        press(&mut rt, Key::Down);
        while focus(&rt) != "detail-person-4" {
            press(&mut rt, Key::Right);
        }
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "detail-play");
        walk(&mut rt, &[Key::Right, Key::Left]);
        assert_eq!(focus(&rt), "detail-play");
        press(&mut rt, Key::Left);
        assert!(rt.state.tv.rail, "{}", focus(&rt));
        // Nothing to play leaves the watchlist as the first.
        let mut rt = open(0, Route::Detail("show".into()));
        assert_eq!(focus(&rt), "detail-watchlist");
        press(&mut rt, Key::Left);
        assert!(rt.state.tv.rail, "{}", focus(&rt));
        // The biography is beside a portrait or at the margin, above the titles.
        let mut rt = open(0, Route::Person("p-0".into()));
        walk(&mut rt, &[Key::Right, Key::Right, Key::Right, Key::Right]);
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), READ_MORE);
        press(&mut rt, Key::Left);
        assert!(rt.state.tv.rail, "{}", focus(&rt));
    }

    #[test]
    fn a_title_remembers_where_it_was_left() {
        let mut rt = open(0, Route::Detail("film".into()));
        walk(&mut rt, &[Key::Down, Key::Down, Key::Right, Key::Right]);
        let tile = focus(&rt);
        assert!(tile.starts_with("detail-similar-"), "{tile}");
        press(&mut rt, Key::Enter);
        assert_ne!(rt.state.route, Route::Detail("film".into()));
        assert_eq!(focus(&rt), "detail-play");
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.route, Route::Detail("film".into()));
        settle(&mut rt);
        assert_eq!(focus(&rt), tile);
        in_view(&mut rt, "detail-similar");
        // The sheet of a tile leads to the same page.
        walk(&mut rt, &[Key::Left, Key::ContextMenu, Key::Enter]);
        assert_ne!(rt.state.route, Route::Detail("film".into()));
        press(&mut rt, Key::Escape);
        settle(&mut rt);
        assert!(focus(&rt).starts_with("detail-similar-"));
        assert_ne!(focus(&rt), tile);
    }

    #[test]
    fn everything_there_is_to_read_opens_in_a_sheet() {
        let mut rt = open(0, Route::Detail("film".into()));
        walk(&mut rt, &[Key::Right, Key::Right, Key::Enter]);
        assert_eq!(focus(&rt), "detail-details-sheet-scroll");
        let words = |rt: &Runtime<State>| place(rt, "detail-details-sheet-text")[1];
        let top = words(&rt);
        for _ in 0..20 {
            press(&mut rt, Key::Down);
        }
        assert!(words(&rt) < top, "the text did not move");
        assert_eq!(focus(&rt), "detail-details-sheet-scroll");
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "detail-details-trigger");
        assert_eq!(rt.state.route, Route::Detail("film".into()));
    }

    #[test]
    fn a_sheet_over_a_sheet_leads_back_to_it() {
        let more = |id: &str| menu::item_key(actions::MORE_MENU, id);
        let mut rt = open(0, Route::Detail("film".into()));
        walk(&mut rt, &[Key::Right, Key::Right, Key::Right, Key::Enter]);
        assert_eq!(focus(&rt), more("restart"));
        walk(&mut rt, &[Key::Down, Key::Down, Key::Down, Key::Enter]);
        assert_eq!(focus(&rt), "detail-version-item-0");
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), more("version"));
        walk(&mut rt, &[Key::Enter, Key::Down, Key::Enter]);
        assert!(rt.state.menus.menu.is_none());
        assert_eq!(
            rt.state.online.versions.get("film").map(String::as_str),
            Some("b")
        );
        assert_eq!(focus(&rt), "detail-more-trigger");
    }

    #[test]
    fn clearing_the_progress_asks_first() {
        let more = |id: &str| menu::item_key(actions::MORE_MENU, id);
        let ask = [
            Key::Enter,
            Key::Down,
            Key::Down,
            Key::Down,
            Key::Down,
            Key::Down,
            Key::Enter,
        ];
        let mut rt = open(0, Route::Detail("film".into()));
        walk(&mut rt, &[Key::Right, Key::Right, Key::Right]);
        walk(&mut rt, &ask);
        assert_eq!(focus(&rt), "detail-forget-item-keep");
        press(&mut rt, Key::Left);
        assert_eq!(focus(&rt), more("forget"));
        walk(&mut rt, &[Key::Enter, Key::Enter]);
        assert!(rt.state.menus.menu.is_none());
        assert!(rt.state.catalog.item("film").unwrap().is_in_progress());
        assert_eq!(focus(&rt), "detail-more-trigger");
    }

    #[test]
    fn a_season_changes_with_enter_and_not_on_the_way() {
        let mut rt = open(3, Route::Detail("show".into()));
        assert_eq!(focus(&rt), "detail-play");
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "detail-season-s1");
        press(&mut rt, Key::Down);
        // The first two are watched.
        assert_eq!(focus(&rt), "detail-ep-s1e3");
        in_view(&mut rt, "detail-episode-list");
        walk(&mut rt, &[Key::Right, Key::Up]);
        assert_eq!(focus(&rt), "detail-season-s1");
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "detail-ep-s1e4");
        walk(&mut rt, &[Key::Up, Key::Right]);
        assert_eq!(focus(&rt), "detail-season-s2");
        assert!(rt.find("detail-ep-s1e4").is_some());
        press(&mut rt, Key::Enter);
        assert_eq!(focus(&rt), "detail-season-s2");
        assert!(rt.find("detail-ep-s1e4").is_none());
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "detail-ep-s2e1");
        // The row ends at its last episode.
        for _ in 0..8 {
            press(&mut rt, Key::Right);
        }
        assert_eq!(focus(&rt), "detail-ep-s2e6");
        walk(&mut rt, &[Key::Enter]);
        assert_eq!(rt.state.route, Route::Player("s2e6".into()));
        rt.update(|s, _| {
            s.back();
        });
        settle(&mut rt);
        assert_eq!(focus(&rt), "detail-ep-s2e6");
        walk(&mut rt, &[Key::Up, Key::Up]);
        assert_eq!(focus(&rt), "detail-play");
        settle(&mut rt);
        assert_eq!(place(&rt, "detail-hero")[1], 0.);
    }

    #[test]
    fn many_seasons_are_chosen_from_a_sheet_and_one_is_not_a_choice() {
        let mut rt = open(14, Route::Detail("show".into()));
        walk(&mut rt, &[Key::Down, Key::Enter]);
        assert_eq!(focus(&rt), "detail-season-item-s1");
        walk(&mut rt, &[Key::Down, Key::Down, Key::Enter]);
        assert_eq!(focus(&rt), SEASON_BUTTON);
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "detail-ep-s3e1");
        let mut rt = open(1, Route::Detail("show".into()));
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "detail-ep-s1e3");
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "detail-play");
    }

    #[test]
    fn an_episode_has_its_synopsis_in_its_sheet() {
        let mut rt = open(2, Route::Detail("show".into()));
        rt.update(|s, _| {
            s.online.curation.grants.history = true;
            s.catalog.item_mut("s1e4").unwrap().availability = Availability::Missing;
        });
        rt.frame(0.1);
        walk(&mut rt, &[Key::Down, Key::Down, Key::ContextMenu]);
        assert_eq!(focus(&rt), "card-actions-item-mark-watched");
        // The history opens in a browser, which a television does not have.
        assert!(rt.find("card-actions-item-history").is_none());
        walk(&mut rt, &[Key::Down, Key::Enter]);
        assert_eq!(focus(&rt), "detail-about-sheet-scroll");
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "detail-ep-s1e3");
        // One without a file still has something to say.
        walk(&mut rt, &[Key::Right, Key::ContextMenu]);
        assert_eq!(focus(&rt), "card-actions-item-about");
    }

    #[test]
    fn a_person_is_read_and_browsed() {
        let mut rt = open(0, Route::Person("p-0".into()));
        assert_eq!(focus(&rt), "person-title-0");
        settle(&mut rt);
        assert!(place(&rt, "person-name")[1] > 0.);
        press(&mut rt, Key::Right);
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), READ_MORE);
        press(&mut rt, Key::Enter);
        assert_eq!(focus(&rt), "person-biography-sheet-scroll");
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), READ_MORE);
        press(&mut rt, Key::Down);
        assert!(focus(&rt).starts_with("person-title-"));
        // With nothing here to watch, the biography is what there is.
        let rt = open(0, Route::Person("p-2".into()));
        assert_eq!(focus(&rt), READ_MORE);
        let rt = open(0, Route::Person("p-3".into()));
        assert!(rt.state.tv.rail);
    }

    #[test]
    fn a_title_that_is_gone_has_a_way_back() {
        let rt = open(0, Route::Detail("nothing".into()));
        assert_eq!(focus(&rt), "detail-missing-back");
    }

    /// The server says which seasons are missing only on the page for requests.
    #[test]
    fn a_series_leads_to_its_missing_seasons() {
        use crate::app::requests::{Media, Requests};
        let mut s = catalogue(2);
        s.route = Route::Detail("show".into());
        s.catalog.item_mut("show").unwrap().tmdb_id = Some(201);
        let mut rt = television(s);
        walk(&mut rt, &[Key::Right, Key::Right, Key::Right, Key::Enter]);
        assert!(rt.find("detail-more-item-request-seasons").is_none());
        press(&mut rt, Key::Escape);
        rt.update(|s, _| s.requests = Requests::sample());
        press(&mut rt, Key::Enter);
        while focus(&rt) != "detail-more-item-request-seasons" {
            let before = focus(&rt);
            press(&mut rt, Key::Down);
            assert_ne!(focus(&rt), before);
        }
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.route, Route::Request(Media::Series, 201));
    }
}
