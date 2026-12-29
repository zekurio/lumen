//! The page of a title that can be asked for: its picture, the one thing to do about it, how a
//! request for it stands, and what to know before asking. It opens from the card at once and
//! fills in when the server has answered.

use rune::{Cx, El, Tx, col, el, icon, memo, row, text};
use time::OffsetDateTime;

use super::{Undo, ask, kind, mine, seasons, tone};
use crate::app::requests::{
    self, Detail, Media, MediaRequest, Outcome, Presence, Primary, Standing, TargetStep, Title,
};
use crate::app::{Route, State};
use crate::i18n::{decimal, tr, trf};
use crate::model::format;
use crate::theme::{
    Theme,
    tok::{radius, size, space},
};
use crate::ui::kit::{
    self, Badge, Button, brand,
    request::{self, Step, Tone},
    tile::{Lane, Mark, Pose, Shape, Shelf, Tile, poster_width},
    tv,
};
use crate::ui::screens::detail::{PORTRAIT_W, Person, portrait, title_fit};
use crate::ui::shell::{self, Chrome, Page};
use crate::ui::{art, font, icons};

/// The one control of the page. Its words change as the request moves on, and the remote stays.
pub(super) const PRIMARY: &str = "request-primary";

const DETAILS: &str = "request-details";

const HERO: f32 = 420.;
const HERO_TV: f32 = 408.;
const BACKDROP: f32 = 660.;
const COPY_BOTTOM: f32 = 28.;
const TITLE_MAX: f32 = 1040.;
const TEXT_MAX: f32 = 760.;

/// What the page knows about its title.
struct Subject<'a> {
    card: &'a Title,
    detail: Option<&'a Detail>,
    own: Option<&'a MediaRequest>,
    primary: Option<Primary>,
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>, media: Media, id: i64) -> El {
    let Some(card) = s.requests.card(media, id) else {
        let body = col()
            .key("request-missing")
            .w_full()
            .pt(space::S8)
            .child(super::hub::nothing(
                t,
                tr("requests.gone"),
                tr("requests.gone_help"),
            ));
        return shell::page(s, t, cx, Page::new(body));
    };
    let subject = Subject {
        card,
        detail: s.requests.title(media, id),
        own: s.requests.own(media, id),
        primary: requests::primary(s, media, id),
    };
    let w = shell::content_width(s, cx);
    let height = cx.window_height();
    let m = t.margin(w);
    let rev = (
        t.fingerprint(),
        s.requests.seq(),
        media,
        id,
        w.to_bits(),
        s.appearance.grain,
    );
    let compact = w < size::COMPACT_BELOW;
    let posters = Lane::fill(
        w - 2. * m,
        poster_width(t, w),
        if compact { space::S3 } else { space::S4 },
    );
    let faces = Lane::fill(w - 2. * m, PORTRAIT_W, posters.gap);
    let paging = |key: &str, count: usize, lane: Lane| {
        Shelf::directions(s, cx, &format!("{key}-0"), count, lane.tile)
    };
    let (seasons_n, cast_n, similar_n) = subject.detail.map_or((0, 0, 0), |d| {
        (d.seasons.len(), d.cast.len(), d.recommendations.len())
    });
    let seasons_paging = paging(SEASONS, seasons_n, posters);
    let cast_paging = paging(CAST, cast_n, faces);
    let similar_paging = paging(SIMILAR, similar_n, posters);

    let (hero, hero_h) = hero(s, t, &subject, w, height, rev);
    let now = OffsetDateTime::now_utc();
    let mut body = col()
        .key("request-page")
        .w_full()
        .gap(space::S6)
        .pb(space::S7)
        .child(hero)
        .children(state(s, t, &subject, w, now))
        .children(about(t, &subject, w));
    if let Some(detail) = subject.detail {
        if seasons_n > 0 {
            body = body.child(memo(SEASONS, (rev, seasons_paging), || {
                season_shelf(s, t, detail, posters, compact, seasons_paging)
            }));
        }
        if cast_n > 0 {
            body = body.child(memo(CAST, (rev, cast_paging), || {
                cast(s, t, detail, faces, compact, cast_paging)
            }));
        }
        if similar_n > 0 {
            body = body.child(memo(SIMILAR, (rev, similar_paging), || {
                let tiles = detail.recommendations.iter().enumerate().map(|(i, title)| {
                    super::card(s, title, t, (posters, i), &format!("{SIMILAR}-{i}"))
                });
                Shelf::new(SIMILAR, tr("detail.similar"))
                    .compact(compact)
                    .paging(similar_paging)
                    .size(posters.tile, Shape::Poster.height(posters.tile))
                    .tiles(tiles)
                    .build(t)
            }));
        }
    }
    let mut overlays = super::overlays(s, t, height);
    if t.tv && s.menus.is(DETAILS) {
        overlays.push(details(t, &subject));
    }
    shell::page(
        s,
        t,
        cx,
        Page::new(body)
            .chrome(Chrome::OverArt)
            .hero(hero_h - size::CONTROL_LG - COPY_BOTTOM)
            .overlays(overlays),
    )
}

const SEASONS: &str = "request-page-seasons";
const CAST: &str = "request-page-cast";
const SIMILAR: &str = "request-page-similar";

fn hero(
    s: &State,
    t: &Theme,
    subject: &Subject,
    w: f32,
    height: f32,
    rev: impl std::hash::Hash,
) -> (El, f32) {
    let m = t.margin(w);
    let room = (w - 2. * m).min(TITLE_MAX);
    let fit = title_fit(&subject.card.title, w, room);
    let title_h = fit.style.line_height * fit.lines as f32;
    // On a television the words that decide are beside the button, not a scroll away.
    let synopsis = t.tv && !subject.card.overview.is_empty();
    let lines = if synopsis {
        3. * font::BODY_L.line_height + space::S3
    } else {
        0.
    };
    let needed = size::HEADER * f32::from(u8::from(!t.tv))
        + space::S6
        + title_h
        + space::S3
        + 24.
        + lines
        + space::S5
        + size::CONTROL_LG
        + COPY_BOTTOM;
    let hero_h = if t.tv { HERO_TV } else { HERO }
        .min(height * 0.8)
        .max(needed)
        .round();
    let built = memo("request-hero", (rev, height.to_bits()), || {
        let page = t;
        let t = &t.hero();
        let mut copy = col()
            .absolute(m, 0.)
            .w(w - 2. * m)
            .h(hero_h - COPY_BOTTOM)
            .justify_end()
            .child(
                text(subject.card.title.clone())
                    .key("request-title")
                    .font(fit.style)
                    .color(t.fg)
                    .role("heading")
                    .ml(-fit.style.size * 0.034)
                    .max_w(room)
                    .wrap(),
            )
            .child(facts(t, subject).mt(space::S3));
        if synopsis {
            copy = copy.child(
                text(subject.card.overview.clone())
                    .mt(space::S3)
                    .font(font::BODY_L)
                    .color(t.fg_2)
                    .max_w(TEXT_MAX)
                    .wrap()
                    .max_lines(3),
            );
        }
        copy = copy.child(actions(s, t, subject).mt(space::S5));
        let backdrop_h = BACKDROP.max(hero_h + 8.);
        let picture = s.still(&super::picture(&subject.card.title, &subject.card.backdrop));
        picture.prioritize(t, w, backdrop_h);
        let backdrop = el()
            .size(w, hero_h - art::scrim::DETAIL_INSET)
            .fill(t.bg)
            .clip_rounded(0.)
            .child(picture.el_on(t, w, backdrop_h, t.bg).absolute(0., -8.));
        let mut scrim = art::scrim::detail_hero(page, w, hero_h);
        if s.appearance.grain && t.dark {
            scrim = art::scrim::with_grain(scrim, w, hero_h);
        }
        el().key("request-hero")
            .w_full()
            .h(hero_h)
            .clip_rounded(0.)
            .child(
                el().absolute(0., 0.)
                    .size(w, hero_h)
                    .inert()
                    .a11y_hidden()
                    .child(backdrop)
                    .child(scrim.absolute(0., 0.)),
            )
            .child(copy)
    });
    (built, hero_h)
}

/// The score, the year, how long it is, its genres and its rating.
fn facts(t: &Theme, subject: &Subject) -> El {
    let style = font::num(font::BODY_L);
    let mut line = row()
        .key("request-facts")
        .flex_wrap()
        .items_center()
        .gaps(6., 14.);
    if let Some(score) = subject.card.score {
        let score = decimal(format_args!("{:.1}", (score * 10.).round() / 10.));
        line = line.child(
            row()
                .items_center()
                .gap(space::S1)
                .role("text")
                .label(trf!("detail.rated", score))
                .child(icon(&icons::STAR_FILL, 16.).color(t.warn).a11y_hidden())
                .child(text(score).font(style).color(t.fg).a11y_hidden()),
        );
    }
    let mut spans = vec![kind(subject.card.media).to_owned()];
    spans.extend(subject.card.year.map(|y| y.to_string()));
    if let Some(detail) = subject.detail {
        if let Some(minutes) = detail.runtime.filter(|m| *m > 0) {
            spans.push(format::runtime(minutes * 60));
        }
        if let Some(count) = detail.season_count.filter(|n| *n > 0) {
            spans.push(format::count(
                count,
                tr("units.season"),
                tr("units.seasons"),
            ));
        }
        if !detail.genres.is_empty() {
            let genres: Vec<_> = detail.genres.iter().take(3).map(String::as_str).collect();
            spans.push(genres.join(", "));
        }
    }
    for span in spans {
        line = line.child(text(span).font(style).color(t.fg_2));
    }
    let rating = subject.detail.and_then(|d| d.content_rating.as_deref());
    line.children(rating.map(|r| Badge::new(r).on_art(t.dark).build(t)))
}

/// The primary control and what else can be done, in one row.
fn actions(s: &State, t: &Theme, subject: &Subject) -> El {
    let title = subject.card;
    let (media, id) = (title.media, title.tmdb_id);
    let mut buttons: Vec<El> = Vec::new();
    buttons.extend(subject.primary.as_ref().map(|p| primary(t, p, media, id)));
    if matches!(subject.primary, Some(Primary::RequestMore))
        && let Some(item) = title.library_id.clone()
    {
        buttons.push(
            Button::new(tr("requests.open_library"))
                .lg()
                .icon(&icons::PLAY_LINE)
                .on_art(t.dark)
                .build(t)
                .key("request-library")
                .on_press(move |s: &mut State| s.go(Route::Detail(item.clone()))),
        );
    }
    if requests::can_follow(s, media, id) {
        let on = title.request.following;
        buttons.push(
            Button::new(if on {
                tr("requests.stop_notifying")
            } else {
                tr("requests.notify_me")
            })
            .lg()
            .icon(if on { &icons::CHECK } else { &icons::BELL })
            .on_art(t.dark)
            .build(t)
            .key("request-follow")
            .on_press(move |s: &mut State| requests::follow(s, media, id, !on)),
        );
    }
    if t.tv && !title.overview.is_empty() {
        buttons.push(
            Button::new(tr("detail.details"))
                .lg()
                .on_art(t.dark)
                .icon(&icons::INFO)
                .build(t)
                .key(DETAILS)
                .on_press(|s: &mut State| s.menus.show(DETAILS, &[])),
        );
    }
    if let Some(own) = subject.own {
        let undo = if requests::can_cancel(own) {
            Some((Undo::Cancel, tr("requests.cancel")))
        } else if requests::can_remove(s, own) {
            Some((Undo::Remove, tr("requests.remove")))
        } else {
            None
        };
        if let Some((undo, label)) = undo {
            let request = own.id.clone();
            buttons.push(
                Button::new(label)
                    .lg()
                    .quiet()
                    .on_art(t.dark)
                    .build(t)
                    .key("request-undo")
                    // The button goes away with the request, so the answer returns to the first.
                    .on_press(move |s: &mut State| ask(s, undo, &request, PRIMARY)),
            );
        }
    }
    let first = buttons.first().and_then(|b| b.key_ref()).map(str::to_owned);
    let line = crate::ui::tv::top(
        row()
            .key("request-page-actions")
            .gap(if t.tv { tv::BUTTONS } else { space::S3 })
            .items_center()
            .flex_wrap()
            .children(buttons),
    );
    match first {
        Some(first) if t.tv => crate::ui::tv::edge(line, first),
        _ => line,
    }
}

/// One element for every state, so that it keeps the focus while a request goes through.
fn primary(t: &Theme, primary: &Primary, media: Media, id: i64) -> El {
    let press = |label: &str, glyph: &'static rune::Icon| {
        Button::new(label)
            .primary()
            .lg()
            .icon(glyph)
            .on_art(t.dark)
            .build(t)
            .key(PRIMARY)
    };
    let ask_for = move |s: &mut State, _: &mut Tx| match media {
        Media::Movie => requests::create(s, media, id, None),
        Media::Series => seasons::request(s, id, PRIMARY),
    };
    match primary {
        Primary::Request => press(tr("requests.request"), &icons::REQUEST).on_press(ask_for),
        Primary::RequestAgain => {
            press(tr("requests.request_again"), &icons::REQUEST).on_press(ask_for)
        }
        Primary::RequestMore => {
            press(tr("requests.request_more"), &icons::REQUEST).on_press(ask_for)
        }
        Primary::Open(item) => {
            let item = item.clone();
            press(tr("requests.open_library"), &icons::PLAY)
                .on_press(move |s: &mut State| s.go(Route::Detail(item.clone())))
        }
        Primary::Sending => state_pill(t, Tone::Quiet, tr("requests.sending")),
        Primary::Unconfirmed => state_pill(t, Tone::Waiting, tr("requests.checking")),
        Primary::Status(progress) => state_pill(t, tone(progress.standing), progress.long()),
    }
}

/// Something to read in the place of the button. The remote can rest on it.
fn state_pill(t: &Theme, tone: Tone, words: &str) -> El {
    let style = if t.tv { font::SETTING } else { font::STRONG };
    kit::focus_ring(
        row()
            .key(PRIMARY)
            .h(if t.tv {
                size::CONTROL_XL
            } else {
                size::CONTROL_LG
            })
            .px(space::S5)
            .items_center()
            .radius(radius::FULL)
            .fill(t.surface_2)
            .border(1., t.line_2)
            .role("status")
            .label(words.to_owned())
            .focusable(true)
            .child(request::status(t, tone, words, style, t.fg).a11y_hidden()),
        t,
    )
}

/// How the request stands: four steps with their dates, and what is worth knowing beyond them.
fn state(s: &State, t: &Theme, subject: &Subject, w: f32, now: OffsetDateTime) -> Option<El> {
    // One that is over says nothing beside another account's that is open, or once the film is
    // there after all.
    let card = subject.card;
    let settled = card.request.active.is_some() || card.media == Media::Movie && card.available;
    let own = subject
        .own
        .filter(|own| own.outcome == Outcome::Active || !settled);
    let progress = match own {
        Some(own) => requests::progress_of_request(own),
        None => requests::progress_of(subject.card)?,
    };
    let requested = own.is_some() || subject.card.request.active.is_some();
    if !requested || progress.standing == Standing::Unavailable {
        return None;
    }
    let download = own.and_then(|r| r.download.as_ref()).or_else(|| {
        let active = subject.card.request.active.as_ref()?;
        active.download.as_ref()
    });
    let share = download
        .and_then(|d| d.percent)
        .map(|p| f32::from(p) / 100.);
    let under_way = download.map(|d| {
        let left = d.expected(now).and_then(|at| {
            let seconds = u32::try_from((at - now).whole_seconds()).ok()?;
            Some(trf!("requests.ready_in", time = format::runtime(seconds)))
        });
        let percent = d.percent.map(|p| trf!("requests.percent", percent = p));
        [percent, left]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    });
    let on = |at: Option<OffsetDateTime>| at.map(mine::date);
    let step = |name, note: Option<String>| Step {
        name,
        note: note.filter(|note| !note.is_empty()),
    };
    let steps = [
        step(
            tr("requests.step_requested"),
            on(own.and_then(|r| r.created_at)),
        ),
        match progress.standing {
            Standing::Declined => step(tr("requests.declined"), None),
            Standing::Pending => step(tr("requests.step_approval"), None),
            _ => step(
                tr("requests.step_approved"),
                on(own.and_then(|r| r.approved_at)),
            ),
        },
        match progress.standing {
            Standing::Failed => step(tr("requests.failed"), None),
            _ => step(tr("requests.step_download"), under_way),
        },
        step(
            tr("requests.in_library"),
            on(own.and_then(|r| r.completed_at)),
        ),
    ];
    let m = t.margin(w);
    let across = (w - 2. * m).min(TEXT_MAX);
    let track = request::steps(
        t,
        tone(progress.standing),
        progress.done,
        progress.current,
        share,
        steps,
        across,
    );
    let mut panel = col().key("request-state").px(m).gap(space::S3).child(track);
    let words = |words: String| {
        text(words)
            .font(font::BODY_L)
            .color(t.fg_2)
            .max_w(across)
            .wrap()
    };
    if let Some(own) = own {
        panel = panel
            .children(
                own.reason
                    .clone()
                    .map(|r| words(trf!("requests.reason", reason = r))),
            )
            .children(parts(own).map(words));
        if progress.standing == Standing::Failed && !requests::can_remove(s, own) {
            panel = panel.child(words(tr("requests.failed_help").to_owned()));
        }
    }
    Some(panel)
}

/// The parts of a request that move on their own: each quality, and each season.
fn parts(own: &MediaRequest) -> Option<String> {
    if own.targets.len() > 1 {
        let parts = own.targets.iter().map(|target| {
            let quality = match target.quality.as_str() {
                "2160p" => "4K",
                other => other,
            };
            let status = match target.status {
                TargetStep::Queued => tr("requests.queued"),
                TargetStep::Downloading => tr("requests.downloading"),
                TargetStep::Completed => tr("requests.in_library"),
                TargetStep::Failed => tr("requests.failed"),
            };
            trf!("requests.part", name = quality, status)
        });
        return Some(parts.collect::<Vec<_>>().join(" · "));
    }
    let seasons: Vec<_> = own
        .season_progress
        .iter()
        .filter(|p| p.available > 0 && p.available < p.aired)
        .map(|p| {
            trf!(
                "requests.season_part",
                number = p.number,
                here = p.available,
                aired = p.aired
            )
        })
        .collect();
    (!seasons.is_empty()).then(|| seasons.join(" · "))
}

/// The synopsis and the credits. A television has the synopsis in the hero.
fn about(t: &Theme, subject: &Subject, w: f32) -> Option<El> {
    let m = t.margin(w);
    let mut words = col().gap(space::S2).max_w(TEXT_MAX).w_full();
    let mut any = false;
    if !t.tv {
        if let Some(tagline) = subject.detail.and_then(|d| d.tagline.clone()) {
            any = true;
            words = words.child(text(tagline).font(font::HEAD_M).color(t.fg).wrap());
        }
        if !subject.card.overview.is_empty() {
            any = true;
            words = words.child(
                text(subject.card.overview.clone())
                    .key("request-overview")
                    .font(font::BODY_L)
                    .color(t.fg_2)
                    .wrap(),
            );
        }
    }
    let credits = subject
        .detail
        .map(credits)
        .filter(|lines| !lines.is_empty());
    if credits.is_none() && !any {
        return None;
    }
    let credits = credits.map(|lines| {
        let rows = lines.into_iter().map(|(job, names)| (job, text(names)));
        brand::billing(t, rows, false).max_w(TEXT_MAX)
    });
    Some(
        col()
            .key("request-about")
            .w_full()
            .px(m)
            .gap(space::S4)
            .children(any.then_some(words))
            .children(credits),
    )
}

/// What the hero has no room for on a television.
fn details(t: &Theme, subject: &Subject) -> El {
    let tagline = subject.detail.and_then(|d| d.tagline.clone());
    let body = col()
        .w_full()
        .gap(space::S4)
        .children(tagline.map(|words| text(words).font(font::HEAD_M).color(t.fg).wrap()))
        .child(tv::prose(t, &subject.card.overview));
    tv::reader(
        t,
        tv::Sheet {
            key: "request-details-sheet",
            title: &subject.card.title,
            detail: None,
            return_to: DETAILS,
        },
        body,
        |s: &mut State| s.menus.close(),
    )
}

fn credits(detail: &Detail) -> Vec<(&'static str, String)> {
    let some = |job, names: Vec<String>| (!names.is_empty()).then(|| (job, names.join(", ")));
    let first = |names: &[String]| names.iter().take(3).cloned().collect::<Vec<_>>();
    [
        some(
            tr("credits.directed_by"),
            detail.director.iter().cloned().collect(),
        ),
        some(tr("credits.created_by"), first(&detail.creators)),
        some(tr("credits.network"), first(&detail.networks)),
        some(tr("credits.studio"), first(&detail.companies)),
        detail
            .original_title
            .clone()
            .filter(|name| *name != detail.card.title)
            .map(|name| (tr("requests.original_title"), name)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The seasons as posters. One the library lacks opens the choice with only it chosen.
fn season_shelf(
    s: &State,
    t: &Theme,
    detail: &Detail,
    lane: Lane,
    compact: bool,
    paging: (bool, bool),
) -> El {
    let id = detail.card.tmdb_id;
    let choices = requests::seasons(s, id);
    let tiles = detail.seasons.iter().enumerate().map(|(i, season)| {
        let key = format!("{SEASONS}-{i}");
        let choice = choices.iter().find(|c| c.number == season.number);
        let name = choice.map_or_else(|| format::season_name(season.number), |c| c.name.clone());
        let picture = super::poster(s, &name, &season.poster);
        let mut tile = Tile::poster(picture, &name).lane(lane, i);
        if let Some(choice) = choice {
            let note = choice.note.map(str::to_owned);
            tile = tile.meta(note.unwrap_or_else(|| seasons::facts(choice)));
        }
        let standing = match season.presence {
            _ if season.requested => Some(Tone::Moving),
            Presence::Available => Some(Tone::Done),
            _ => None,
        };
        if let Some(tone) = standing {
            let note = choice.and_then(|c| c.note).unwrap_or_default();
            tile = tile.mark(Mark::Request(tone, note.to_owned()));
        }
        let number = season.number;
        let request = choice.is_some_and(|c| c.choosable);
        let library = detail
            .card
            .library_id
            .clone()
            .filter(|_| season.presence != Presence::Missing);
        let tile = tile
            .pose(Pose::actionable(request || library.is_some()))
            .build(t)
            .key(key.clone());
        if request {
            tile.on_press(move |s: &mut State| seasons::request_one(s, id, number, &key))
        } else if let Some(item) = library {
            tile.on_press(move |s: &mut State| s.go(Route::Detail(item.clone())))
        } else {
            tile
        }
    });
    Shelf::new(SEASONS, tr("requests.season_list"))
        .compact(compact)
        .paging(paging)
        .size(lane.tile, Shape::Poster.height(lane.tile))
        .tiles(tiles)
        .build(t)
}

fn cast(
    s: &State,
    t: &Theme,
    detail: &Detail,
    lane: Lane,
    compact: bool,
    paging: (bool, bool),
) -> El {
    let h = (lane.tile * 1.4).round();
    let tiles = detail.cast.iter().enumerate().map(|(i, face)| {
        let person = Person {
            id: "",
            name: &face.name,
            roles: face.character.as_deref().into_iter().collect(),
            photo: face.picture.as_ref(),
        };
        portrait(s, t, &person, (lane.width(i), h), format!("{CAST}-{i}"))
    });
    Shelf::new(CAST, tr("detail.cast"))
        .compact(compact)
        .paging(paging)
        .size(lane.tile, h)
        .tiles(tiles)
        .build(t)
}
