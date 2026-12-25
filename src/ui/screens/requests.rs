//! Media requests: finding films and series the server does not have and asking for them. The
//! pages share their cards, what can be done with a request, and the questions before it.

use rune::{El, Key, KeyEvent, PointerPress, Tx, row};

use crate::app::requests::{
    self, Group, List, Media, MediaRequest, Progress, Stage, Standing, Title,
};
use crate::app::{Route, State};
use crate::i18n::{tr, trf};
use crate::model::{Id, ImageRef, PictureRef};
use crate::theme::{Theme, tok::space};
use crate::ui::kit::{
    Button,
    overlay::{Entry, Item, Menu, surface},
    request::Tone,
    tile::{Lane, Mark, Tile},
    tv,
};
use crate::ui::{icons, picture::Picture};

pub mod hub;
pub mod list;
pub mod mine;
pub mod seasons;
pub mod title;

#[cfg(test)]
mod tests;

const ACTIONS: &str = "request-actions";
const QUESTION: &str = "request-question";

/// What the request pages keep between frames.
#[derive(Default)]
pub struct Screen {
    /// The request whose actions are open, and the element they were opened from.
    actions: Option<(Id, String)>,
    question: Option<Question>,
    pub(super) picker: Option<seasons::Picker>,
    /// A series to ask for as soon as its seasons are known, and the element pressed.
    waiting: Option<(i64, String)>,
    /// How often a picture had failed or come after all when the page was drawn.
    turns: u64,
}

impl Screen {
    /// Puts away what lies over a page that is left.
    pub(crate) fn close(&mut self) {
        self.question = None;
        self.picker = None;
        self.waiting = None;
    }
}

/// Whether Discover has to be drawn again, because a logo failed or came after all.
pub fn poll_hub(s: &mut State) -> bool {
    let wake = s.jobs.wake.as_ref();
    let turns = s.artwork.as_ref().map_or(0, |artwork| artwork.turns(wake));
    std::mem::replace(&mut s.screens.requests.turns, turns) != turns
}

/// Goes on with a press that came before the seasons did.
pub fn poll(s: &mut State) -> bool {
    let title = &s.requests;
    let waiting = &mut s.screens.requests.waiting;
    let Some((id, from)) = waiting.take_if(|(id, _)| title.title(Media::Series, *id).is_some())
    else {
        return false;
    };
    // The answer may also say that somebody else was faster.
    let open = matches!(
        requests::primary(s, Media::Series, id),
        Some(
            requests::Primary::Request
                | requests::Primary::RequestAgain
                | requests::Primary::RequestMore
        )
    );
    if open {
        seasons::request(s, id, &from);
    }
    true
}

/// On the desktop Escape and Backspace lead back, as they do on a title of the library.
pub fn on_key(s: &mut State, key: &KeyEvent, _: &mut Tx) -> bool {
    let plain = !(key.mods.ctrl || key.mods.alt || key.mods.cmd || key.mods.logo);
    plain && !s.tv_mode() && matches!(key.key, Key::Escape | Key::Backspace) && s.back()
}

/// Where a remote starts on the open page. `None` when there is nothing to press.
pub fn first(s: &State) -> Option<String> {
    match &s.route {
        Route::Requests => Some(hub::FIND.to_owned()),
        Route::MyRequests => {
            let groups = requests::groups(s);
            let request = groups.iter().find_map(|(_, requests)| requests.first());
            Some(request.map_or_else(|| mine::DISCOVER.to_owned(), |r| mine::row_key(&r.id)))
        }
        Route::RequestList(list) => {
            let pages = s.requests.list(list)?;
            Some(match pages.titles.is_empty() {
                false => list::tile_key(0),
                true if matches!(list, List::Brand(..)) => list::SORT_BUTTON.to_owned(),
                true if pages.failed => list::RETRY.to_owned(),
                true => return None,
            })
        }
        Route::Request(media, id) => {
            requests::primary(s, *media, *id).map(|_| title::PRIMARY.to_owned())
        }
        _ => None,
    }
}

pub(in crate::ui) fn tone(standing: Standing) -> Tone {
    match standing {
        Standing::Pending => Tone::Waiting,
        Standing::OnTheWay => Tone::Moving,
        Standing::InLibrary => Tone::Done,
        Standing::Declined | Standing::Failed => Tone::Trouble,
        Standing::Unavailable => Tone::Quiet,
    }
}

pub(in crate::ui) fn poster(s: &State, title: &str, image: &Option<ImageRef>) -> Picture {
    s.poster(&picture(title, image))
}

pub(super) fn picture(title: &str, image: &Option<ImageRef>) -> PictureRef {
    PictureRef {
        remote: image.clone(),
        ..PictureRef::new(title)
    }
}

pub(super) fn kind(media: Media) -> &'static str {
    match media {
        Media::Movie => tr("search.film"),
        Media::Series => tr("search.series"),
    }
}

/// "2026 · Film": enough to tell apart two titles of the same name.
pub(in crate::ui) fn year_and_kind(year: Option<u16>, media: Media) -> String {
    match year {
        Some(year) => format!("{year} · {}", kind(media)),
        None => kind(media).to_owned(),
    }
}

/// A title as a poster. It leads to the library when it is there and to its request otherwise,
/// and says how a request for it stands.
pub(in crate::ui) fn card(
    s: &State,
    title: &Title,
    t: &Theme,
    (lane, i): (Lane, usize),
    key: &str,
) -> El {
    let progress = requests::progress_of(title);
    let route = requests::open(title);
    let meta = match &progress {
        Some(p) if p.standing != Standing::Unavailable => p.short().to_owned(),
        _ => year_and_kind(title.year, title.media),
    };
    Tile::poster(poster(s, &title.title, &title.poster), &title.title)
        .lane(lane, i)
        .meta(meta)
        .mark(progress.as_ref().and_then(mark))
        .build(t)
        .key(key.to_owned())
        .on_press(move |s: &mut State| s.go(route.clone()))
}

fn mark(progress: &Progress) -> Option<Mark> {
    (progress.standing != Standing::Unavailable)
        .then(|| Mark::Request(tone(progress.standing), progress.long().to_owned()))
}

/// One of the account's own requests as a poster. The menu key and the other mouse button open
/// what can be done with it.
fn own_card(
    s: &State,
    request: &MediaRequest,
    t: &Theme,
    (lane, i): (Lane, usize),
    key: &str,
) -> El {
    let progress = requests::progress_of_request(request);
    let route = route(request);
    let tile = Tile::poster(poster(s, &request.title, &request.poster), &request.title)
        .lane(lane, i)
        .meta(status_words(request, &progress))
        .mark(mark(&progress))
        .build(t)
        .key(key.to_owned())
        .on_press(move |s: &mut State| s.go(route.clone()));
    with_actions(tile, &request.id, key)
}

/// Where a request leads: to the library once all of it is there, else to its own page.
pub(super) fn route(request: &MediaRequest) -> Route {
    match &request.library_id {
        Some(id) if request.stage == Stage::Available => Route::Detail(id.clone()),
        _ => Route::Request(request.media, request.tmdb_id),
    }
}

/// "Downloading, 42 %", or the state alone.
pub(super) fn status_words(request: &MediaRequest, progress: &Progress) -> String {
    match request.download.as_ref().and_then(|d| d.percent) {
        Some(percent) if progress.standing == Standing::OnTheWay => {
            trf!("requests.with_percent", status = progress.short(), percent)
        }
        _ => progress.short().to_owned(),
    }
}

/// Opens the actions of request `id` from `el`, whose key is `key`.
pub(super) fn with_actions(el: El, id: &str, key: &str) -> El {
    let from = (id.to_owned(), key.to_owned());
    let by_key = from.clone();
    el.on_secondary_press(move |s: &mut State, at: PointerPress, _: &mut Tx| {
        show_actions(s, &from, Some([at.x, at.y]));
    })
    .on_key(move |s: &mut State, ev: &KeyEvent, _: &mut Tx| {
        let opens = crate::ui::kit::controls::kbd::is_context_menu_shortcut(ev);
        if opens {
            show_actions(s, &by_key, None);
        }
        opens
    })
}

pub(super) fn show_actions(s: &mut State, from: &(Id, String), at: Option<[f32; 2]>) {
    let Some(request) = s.requests.mine().iter().find(|r| r.id == from.0) else {
        return;
    };
    let entries = action_entries(s, request);
    match at {
        Some(at) => s.menus.show_at(ACTIONS, &entries, at),
        None => s.menus.show(ACTIONS, &entries),
    }
    s.screens.requests.actions = Some(from.clone());
}

fn action_entries(s: &State, request: &MediaRequest) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    if request.library_id.is_some() {
        entries.push(
            Item::new("library", tr("requests.open_library"))
                .icon(&icons::PLAY_LINE)
                .into(),
        );
    }
    entries.push(
        Item::new("details", tr("actions.details"))
            .icon(&icons::INFO)
            .into(),
    );
    if requests::can_cancel(request) {
        entries.push(Entry::Separator);
        entries.push(
            Item::new("cancel", tr("requests.cancel"))
                .icon(&icons::X)
                .danger()
                .into(),
        );
    }
    if requests::can_remove(s, request) {
        entries.push(Entry::Separator);
        entries.push(
            Item::new("remove", tr("requests.remove"))
                .icon(&icons::X)
                .danger()
                .into(),
        );
    }
    entries
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Undo {
    Cancel,
    Remove,
}

/// A request about to be withdrawn or removed, and the element the answer returns to.
struct Question {
    undo: Undo,
    id: Id,
    title: String,
    from: String,
}

pub(super) fn ask(s: &mut State, undo: Undo, request: &str, from: &str) {
    let Some(request) = s.requests.mine().iter().find(|r| r.id == request) else {
        return;
    };
    s.screens.requests.question = Some(Question {
        undo,
        id: request.id.clone(),
        title: request.title.clone(),
        from: from.to_owned(),
    });
}

fn answer(s: &mut State) {
    let Some(question) = s.screens.requests.question.take() else {
        return;
    };
    match question.undo {
        Undo::Cancel => requests::cancel(s, &question.id),
        Undo::Remove => requests::remove(s, &question.id),
    }
}

/// The menu, the question and the season picker, whichever is open.
pub(super) fn overlays(s: &State, t: &Theme, height: f32) -> Vec<El> {
    let mut layer = Vec::new();
    layer.extend(actions_menu(s, t));
    layer.extend(question(s, t));
    layer.extend(seasons::picker(s, t, height));
    layer
}

fn actions_menu(s: &State, t: &Theme) -> Option<El> {
    let (id, from) = s
        .screens
        .requests
        .actions
        .as_ref()
        .filter(|_| s.menus.is(ACTIONS))?;
    let request = s.requests.mine().iter().find(|r| r.id == *id)?;
    let entries = action_entries(s, request);
    let (route, id, tile) = (route(request), id.clone(), from.clone());
    let (media, tmdb, library) = (request.media, request.tmdb_id, request.library_id.clone());
    Menu::new(ACTIONS, from, &entries)
        .label(tr("requests.request_actions"))
        .subject(&request.title)
        .width(248.)
        .build(
            t,
            &s.menus,
            |s: &mut State| &mut s.menus,
            move |s, action, _| match action {
                "library" => s.go(library.clone().map_or(route.clone(), Route::Detail)),
                "details" => s.go(Route::Request(media, tmdb)),
                "cancel" => ask(s, Undo::Cancel, &id, &tile),
                "remove" => ask(s, Undo::Remove, &id, &tile),
                _ => {}
            },
        )
        .map(|menu| menu.focus_return(from.clone()))
}

fn question(s: &State, t: &Theme) -> Option<El> {
    let question = s.screens.requests.question.as_ref()?;
    let (heading, body, keep, act) = match question.undo {
        Undo::Cancel => (
            trf!("requests.cancel_question", title = question.title),
            tr("requests.cancel_help"),
            tr("requests.keep"),
            tr("requests.cancel"),
        ),
        Undo::Remove => (
            trf!("requests.remove_question", title = question.title),
            tr("requests.remove_help"),
            tr("requests.keep"),
            tr("requests.remove"),
        ),
    };
    let close = |s: &mut State| s.screens.requests.question = None;
    if t.tv {
        let lines = tv::list("request-question-list")
            .child(
                tv::Line::new(keep)
                    .build(t)
                    .key("request-question-keep")
                    .autofocus()
                    .on_press(close),
            )
            .child(
                tv::Line::new(act)
                    .danger(true)
                    .build(t)
                    .key("request-question-act")
                    .on_press(answer),
            );
        let sheet = tv::Sheet {
            key: QUESTION,
            title: &heading,
            detail: Some(body),
            return_to: &question.from,
        };
        return Some(tv::sheet(t, sheet, lines, close));
    }
    let buttons = row()
        .gap(space::S2)
        .child(
            Button::new(keep)
                .build(t)
                .key("request-question-keep")
                .autofocus()
                .on_press(close),
        )
        .child(
            Button::new(act)
                .danger()
                .build(t)
                .key("request-question-act")
                .on_press(answer),
        );
    let card = surface::dialog_card(t, &heading, body, buttons);
    Some(surface::dialog(t, QUESTION, &question.from, card, close))
}

/// What the groups of the account's requests are called.
pub(super) fn group_name(group: Group) -> &'static str {
    match group {
        Group::NeedsYou => tr("requests.needs_you"),
        Group::Moving => tr("requests.moving"),
        Group::Landed => tr("requests.landed"),
    }
}

/// Opens all the titles of a row.
pub(super) fn all_of(list: List) -> impl Fn(&mut State, &mut Tx) + 'static {
    move |s: &mut State, _: &mut Tx| s.go(Route::RequestList(list.clone()))
}
