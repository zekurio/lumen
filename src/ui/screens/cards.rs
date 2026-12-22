//! The same gestures on a title everywhere it appears. Keep one stop
//! in the arrow-key grid, with shortcuts for the two hover actions.

use rune::{Align, Cx, El, Key, KeyEvent, PointerPress, Side, Tx};

use super::library;
use crate::app::{Route, State, online};
use crate::backend::Change;
use crate::i18n::{tr, trf};
use crate::model::{Catalog, Id, Item};
use crate::theme::Theme;
use crate::ui::{
    icons,
    kit::{
        overlay::{Entry, Item as MenuItem, Menu, menu},
        tile::{Tile, more_button, play_button},
    },
};

const ACTIONS: &str = "card-actions";

#[derive(Clone)]
pub(in crate::ui) struct Selection {
    id: Id,
    tile: String,
}

fn open(s: &mut State, id: &str, route: Route, tx: &mut Tx) {
    if matches!(s.route, Route::Library(_)) {
        library::open(id, route, tx);
    } else {
        s.go(route);
    }
}

pub(super) fn build(mut tile: Tile, catalog: &Catalog, item: &Item, key: &str, t: &Theme) -> El {
    let target = catalog.play_id(item);
    if let Some(play) = target.clone() {
        let id = item.id.clone();
        tile = tile.reveal(
            play_button(t, false)
                .key(format!("{key}-play"))
                .help(format!("{} (P)", item.play_label()))
                .focusable(false)
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    open(s, &id, Route::Player(play.clone()), tx)
                }),
        );
    }
    for label in item.quality_labels() {
        tile = tile.badge(&label);
    }
    let choice = Selection {
        id: item.id.clone(),
        tile: key.to_owned(),
    };
    let select = choice.clone();
    let more = more_button(t)
        .key(format!("{key}-more"))
        .help(tr("actions.more"))
        .focusable(false)
        .on_press(move |s: &mut State| select.show(s, None));
    let context = choice.clone();
    let id = item.id.clone();
    let menu_hint = crate::ui::kit::controls::kbd::CONTEXT_MENU_SHORTCUT;
    tile.more(choice.artwork_key(), menu::trigger(more, ACTIONS, false))
        .build(t)
        .key(key.to_owned())
        .shortcut_hint("Enter")
        .key_context_kv(
            "LibraryTitle",
            if target.is_some() { "play" } else { "details" },
        )
        .description(if target.is_some() {
            trf!("actions.play_hint", keys = menu_hint)
        } else {
            trf!("actions.more_hint", keys = menu_hint)
        })
        .on_secondary_press(move |s: &mut State, at: PointerPress, _: &mut Tx| {
            context.show(s, Some([at.x, at.y]))
        })
        .on_key(move |s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            if crate::ui::kit::controls::kbd::is_context_menu_shortcut(ev) {
                choice.show(s, None);
                return true;
            }
            if ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.logo {
                return false;
            }
            if !ev.mods.shift
                && matches!(&ev.key, Key::Text(k) if k == "p")
                && let Some(play) = &target
            {
                open(s, &choice.id, Route::Player(play.clone()), tx);
                return true;
            }
            false
        })
        .on_press(move |s: &mut State, tx: &mut Tx| open(s, &id, Route::Detail(id.clone()), tx))
}

impl Selection {
    fn artwork_key(&self) -> String {
        format!("{}-art", self.tile)
    }

    fn show(&self, s: &mut State, at: Option<[f32; 2]>) {
        let Some(item) = s.catalog.item(&self.id) else {
            return;
        };
        let items = entries(item);
        if let Some(point) = at {
            s.menus.show_at(ACTIONS, &items, point);
        } else {
            s.menus.show(ACTIONS, &items);
        }
        s.shell.card = Some(self.clone());
    }
}

fn entries(item: &Item) -> Vec<Entry> {
    vec![
        MenuItem::new("info", tr("actions.details"))
            .icon(&icons::INFO)
            .into(),
        Entry::Separator,
        MenuItem::new(
            "watchlist",
            if item.user.in_watchlist {
                tr("actions.watchlist_remove")
            } else {
                tr("actions.watchlist_add")
            },
        )
        .icon(&icons::BOOKMARK)
        .into(),
        MenuItem::new(
            "favourite",
            if item.user.is_favorite {
                tr("actions.favourite_remove")
            } else {
                tr("actions.favourite_add")
            },
        )
        .icon(&icons::HEART)
        .into(),
        MenuItem::new(
            "watched",
            if item.is_played() {
                tr("actions.mark_unwatched")
            } else {
                tr("actions.mark_watched")
            },
        )
        .icon(&icons::CHECK)
        .into(),
    ]
}

pub(in crate::ui) fn menu(s: &State, t: &Theme, cx: &Cx<State>) -> Option<El> {
    let selected = s.shell.card.as_ref().filter(|_| s.menus.is(ACTIONS))?;
    let item = s.catalog.item(&selected.id)?;
    let id = item.id.clone();
    let anchor = selected.artwork_key();
    let (width, height) = cx.window_size();
    // Match the artwork as the grid resizes. Wide 16:9 stills keep the
    // normal menu width. If four rows cannot fit vertically, open beside it.
    let [x, y, w, h] = cx.window_layout(&anchor)?;
    let menu_width = if w > h { w.min(200.) } else { w };
    let side = if y.max(height - y - h) < 152. && x.max(width - x - w) >= menu_width + 14. {
        Side::Right
    } else {
        Side::Bottom
    };
    Menu::new(ACTIONS, &anchor, &entries(item))
        .width(menu_width)
        .label(tr("actions.title"))
        .place(side, Align::End)
        .build(
            t,
            &s.menus,
            |s| &mut s.menus,
            move |s, action, tx| {
                let is_demo = s.is_demo();
                let Some(item) = s.catalog.item_mut(&id) else {
                    return;
                };
                let change = match action {
                    "info" => return open(s, &id, Route::Detail(id.clone()), tx),
                    "watchlist" => Change::Watchlist(!item.user.in_watchlist),
                    "favourite" => Change::Favourite(!item.user.is_favorite),
                    "watched" => Change::Watched(!item.is_played()),
                    _ => return,
                };
                if !is_demo {
                    return online::change(s, id.clone(), change);
                }
                match change {
                    Change::Watchlist(on) => item.user.in_watchlist = on,
                    Change::Favourite(on) => item.user.is_favorite = on,
                    Change::Watched(on) => s.catalog.mark_group(&id, on),
                    Change::ClearProgress => unreachable!(),
                }
            },
        )
        .map(|menu| menu.focus_return(&selected.tile))
}
