//! What floats over the page: menus, tooltips, toasts, and the popover and dialog shells.
//!
//! Overlays draw in a layer at the end of the root view, so they paint above the page and
//! escape its clipping. A menu or popover is anchored to its trigger by key, flips when it
//! would leave the window, holds focus while open, closes on Escape or a press outside, and
//! hands focus back to its trigger as it closes. Which overlay is open lives in the app state:
//! [`Open`] for menus and [`Toasts`] for the toast queue.

pub mod menu;
pub mod surface;
pub mod toast;
pub mod tooltip;

pub use menu::{Entry, Item, Menu, Open};
pub use surface::{dialog, dialog_card, panel, popover};
pub use toast::{Toast, Toasts};
pub use tooltip::{help_look, keycap, tooltip};

use crate::app::State;

/// Finds a piece of overlay state in the app state, as `|s| &mut s.menus`.
pub type Lens<T> = fn(&mut State) -> &mut T;

#[cfg(any(debug_assertions, test))]
pub use gallery::{gallery, gallery_setup};

#[cfg(any(debug_assertions, test))]
mod gallery {
    use rune::{Align, Cx, El, PointerPress, Side, Tx, col, el, row, text};

    use super::*;
    use crate::theme::{
        Theme,
        tok::{radius, space},
    };
    use crate::ui::kit::{Button, IconButton};
    use crate::ui::{font, icons, kit, screens};

    const OPEN: &str = "overlay.open";
    const TOASTS: &str = "overlay.toasts";
    const DIALOG: &str = "overlay.dialog";
    const POPOVER: &str = "overlay.popover";
    const PICKED: &str = "overlay.picked";

    fn slot<'s, T: Default + 'static>(s: &'s mut State, key: &'static str) -> &'s mut T {
        if s.scratch.get::<T>(key).is_none() {
            s.scratch.set(key, T::default());
        }
        s.scratch.get_mut(key).expect("just set")
    }

    pub(super) fn open(s: &mut State) -> &mut Open {
        slot(s, OPEN)
    }

    pub(super) fn toasts(s: &mut State) -> &mut Toasts {
        slot(s, TOASTS)
    }

    /// The last thing a menu or a toast reported, so a test or a render can see it.
    pub(super) fn picked(s: &State) -> String {
        s.scratch.or(PICKED, String::new())
    }

    fn pick(s: &mut State, id: &str, _tx: &mut Tx) {
        s.scratch.set(PICKED, id.to_owned());
    }

    /// The library's sort menu, as the board draws it.
    pub(super) fn sort_entries() -> Vec<Entry> {
        vec![
            Entry::heading("Sort by"),
            Item::new("added", "Date added").checked(true).into(),
            Item::new("title", "Title").checked(false).into(),
            Item::new("released", "Release date").checked(false).into(),
            Entry::Separator,
            Item::new("random", "Random")
                .icon(&icons::SHUFFLE)
                .hint("R")
                .into(),
        ]
    }

    /// A tile's actions: every kind of item.
    pub(super) fn more_entries() -> Vec<Entry> {
        vec![
            Item::new("play", "Play from start")
                .icon(&icons::PLAY)
                .keys(["P"])
                .into(),
            Item::new("watched", "Mark as watched")
                .icon(&icons::EYE)
                .keys(["W"])
                .into(),
            Item::new("watchlist", "Add to watchlist")
                .icon(&icons::BOOKMARK)
                .into(),
            Entry::Separator,
            Entry::heading("Go to"),
            Item::new("series", "Series").icon(&icons::TV).more().into(),
            Item::new("download", "Download")
                .icon(&icons::DOWNLOAD)
                .disabled(true)
                .into(),
            Entry::Separator,
            Item::new("forget", "Remove from history")
                .icon(&icons::X)
                .danger()
                .into(),
        ]
    }

    /// The player's subtitle menu, as the player board draws it.
    pub(super) fn track_entries() -> Vec<Entry> {
        vec![
            Entry::heading("Subtitles"),
            Item::new("off", "Off").checked(false).into(),
            Item::new("en", "English").checked(true).hint("SRT").into(),
            Item::new("en-sdh", "English SDH")
                .checked(false)
                .hint("PGS")
                .into(),
            Item::new("de", "Deutsch").checked(false).hint("SRT").into(),
            Entry::Separator,
            Item::new("search", "Search for subtitles")
                .icon(&icons::SEARCH)
                .into(),
            Item::new("style", "Subtitle settings")
                .icon(&icons::SLIDERS)
                .into(),
        ]
    }

    fn art(body: El) -> El {
        body.radius(radius::R2).linear_gradient(
            2.1,
            [
                (0.0, rune::oklch(0.32, 0.09, 230.0)),
                (1.0, rune::oklch(0.62, 0.12, 200.0)),
            ],
        )
    }

    /// Every variant and state of what this module builds. The `kit-overlay` scene shows it.
    pub fn gallery(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
        // The root view's job once this lands: every `.help(..)` takes the kit's tooltip.
        cx.help_look(help_look(t));
        let open_state = s.scratch.or(OPEN, Open::default());
        let toast_state = s.scratch.or(TOASTS, Toasts::default());
        let (sort, more, tracks) = (sort_entries(), more_entries(), track_entries());

        let triggers = kit::samples([
            menu::trigger(
                Button::new("Date added")
                    .quiet()
                    .sm()
                    .icon(&icons::SORT)
                    .trailing(&icons::CHEVRON_DOWN)
                    .build(t),
                "sort",
                open_state.is("sort"),
            )
            .key("sort-trigger")
            .on_press(|s: &mut State| open(s).toggle("sort", &sort_entries())),
            menu::trigger(
                IconButton::new(&icons::MORE, "More").tonal(true).build(t),
                "more",
                open_state.is("more"),
            )
            .key("more-trigger")
            .on_press(|s: &mut State| open(s).toggle("more", &more_entries())),
            row()
                .key("context-area")
                .h(size_ctx().1)
                .w(size_ctx().0)
                .center()
                .radius(radius::R2)
                .border(1.0, t.line_2)
                .child(
                    text("Right-click for a context menu")
                        .font(font::SMALL)
                        .color(t.fg_3),
                )
                .on_secondary_press(|s: &mut State, at: PointerPress, _: &mut Tx| {
                    open(s).show_at("context", &more_entries(), [at.x, at.y])
                }),
            text(format!("Picked: {}", picked(s)))
                .key("picked")
                .font(font::SMALL)
                .color(t.fg_3),
        ]);

        let player = art(row()
            .key("player-art")
            .w(520.0)
            .h(200.0)
            .padding(space::S4)
            .items_end()
            .justify_end()
            .child(
                menu::trigger(
                    IconButton::new(&icons::SUBTITLES, "Subtitles")
                        .on_art(true)
                        .build(t),
                    "tracks",
                    open_state.is("tracks"),
                )
                .key("tracks-trigger")
                .on_press(|s: &mut State| open(s).toggle("tracks", &track_entries())),
            ));

        let in_place = kit::samples([
            Menu::new("still-sort", "", &sort)
                .width(220.0)
                .surface(t, Some(2)),
            Menu::new("still-more", "", &more).surface(t, Some(1)),
            art(row().padding(space::S4).child(
                Menu::new("still-tracks", "", &tracks)
                    .on_art(true)
                    .width(228.0)
                    .surface(t, Some(3)),
            )),
        ])
        .items_start();

        let tooltips = kit::samples([
            tooltip(t, "Mark as watched", &["W"]),
            tooltip(
                t,
                "Search",
                &crate::ui::kit::controls::kbd::SEARCH_SHORTCUT_KEYS,
            ),
            tooltip(t, "Favourite", &[]),
            IconButton::new(&icons::EYE, "Mark as watched")
                .build(t)
                .key("help-sample")
                .help_keys(["W"]),
            text("Rest the pointer on the eye, or Tab to it")
                .font(font::SMALL)
                .color(t.fg_3),
        ]);

        let toast_samples = col()
            .gap(space::S3)
            .items_start()
            .child(kit::samples([
                Button::new("Add to watchlist")
                    .icon(&icons::BOOKMARK)
                    .build(t)
                    .key("toast-trigger")
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        toasts(s).push(
                            Toast::ok("Added to watchlist").action("Undo", "undo-watchlist"),
                            tx,
                        )
                    }),
                Button::new("Fail to connect")
                    .build(t)
                    .key("toast-error-trigger")
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        toasts(s).push(
                            Toast::error(
                                "The server did not answer. Check the address in Settings.",
                            ),
                            tx,
                        )
                    }),
                text(format!("{} waiting", toast_state.waiting()))
                    .font(font::SMALL)
                    .color(t.fg_3),
            ]))
            .child(toast::card(
                t,
                &Toast::ok("Added to watchlist").action("Undo", "undo"),
            ))
            .child(toast::card(
                t,
                &Toast::error("The server did not answer. Check the address in Settings."),
            ));

        let shells = kit::samples([
            Button::new("Pick a colour")
                .icon(&icons::PALETTE)
                .build(t)
                .key("popover-trigger")
                .on_press(|s: &mut State| s.scratch.set(POPOVER, true)),
            Button::new("Remove from history")
                .danger()
                .icon(&icons::X)
                .build(t)
                .key("dialog-trigger")
                .on_press(|s: &mut State| s.scratch.set(DIALOG, true)),
        ]);
        let shells_in_place = kit::samples([
            panel(t, swatches(t)),
            dialog_card(
                t,
                "Remove Tidewater from history?",
                "Its progress and watched marks go too. This cannot be undone.",
                dialog_buttons(t, false),
            ),
        ])
        .items_start();

        let page = screens::gallery::page(
            t,
            kit::gallery_page(
                t,
                "Menus, tooltips, toasts",
                [
                    kit::specimen(t, "Menus", triggers),
                    kit::specimen(t, "Menu over artwork", player),
                    kit::specimen(t, "Menus drawn open", in_place),
                    kit::specimen(t, "Tooltips", tooltips),
                    kit::specimen(t, "Toasts", toast_samples),
                    kit::specimen(t, "Popover and dialog", shells),
                    kit::specimen(t, "Popover and dialog drawn open", shells_in_place),
                ],
            ),
        );

        // The overlay layer, last so it paints above the page.
        let mut layer: Vec<El> = Vec::new();
        layer.extend(
            Menu::new("sort", "sort-trigger", &sort)
                .label("Sort by")
                .width(208.0)
                .build(t, &open_state, open, pick),
        );
        layer.extend(
            Menu::new("more", "more-trigger", &more)
                .label("More")
                .place(Side::Bottom, Align::End)
                .build(t, &open_state, open, pick),
        );
        layer.extend(
            Menu::new("context", "context-area", &more)
                .label("Actions")
                .build(t, &open_state, open, pick),
        );
        layer.extend(
            Menu::new("tracks", "tracks-trigger", &tracks)
                .label("Subtitles")
                .on_art(true)
                .width(228.0)
                .place(Side::Top, Align::End)
                .build(t, &open_state, open, pick),
        );
        if s.scratch.or(POPOVER, false) {
            layer.push(popover(
                t,
                "colour-popover",
                "popover-trigger",
                "Accent colour",
                swatches(t),
                |s: &mut State| s.scratch.set(POPOVER, false),
            ));
        }
        layer.extend(toast::layer(t, &toast_state, toasts, pick));
        if s.scratch.or(DIALOG, false) {
            layer.push(dialog(
                t,
                "confirm",
                "dialog-trigger",
                dialog_card(
                    t,
                    "Remove Tidewater from history?",
                    "Its progress and watched marks go too. This cannot be undone.",
                    dialog_buttons(t, true),
                ),
                |s: &mut State| s.scratch.set(DIALOG, false),
            ));
        }
        col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(page)
            .children(layer)
    }

    fn size_ctx() -> (f32, f32) {
        (240.0, 64.0)
    }

    fn swatches(t: &Theme) -> El {
        let hues = [25.0, 60.0, 95.0, 150.0, 200.0, 250.0, 300.0];
        col()
            .gap(space::S2)
            .items_start()
            .child(text("Accent").font(font::CAPTION).color(t.fg_3))
            .child(row().gap(space::S2).children(hues.iter().map(|h| {
                el().size(24.0, 24.0)
                    .radius(radius::FULL)
                    .fill(rune::oklch(0.7, 0.15, *h))
                    .a11y_hidden()
            })))
            .child(
                Button::new("Done")
                    .ghost()
                    .sm()
                    .build(t)
                    .key("popover-done")
                    .on_press(|s: &mut State| s.scratch.set(POPOVER, false)),
            )
    }

    fn dialog_buttons(t: &Theme, live: bool) -> El {
        let cancel = Button::new("Cancel").ghost().build(t);
        let remove = Button::new("Remove").danger().icon(&icons::X).build(t);
        let (cancel, remove) = if live {
            (
                cancel
                    .key("dialog-cancel")
                    .autofocus()
                    .on_press(|s: &mut State| s.scratch.set(DIALOG, false)),
                remove
                    .key("dialog-confirm")
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        s.scratch.set(DIALOG, false);
                        pick(s, "removed", tx);
                    }),
            )
        } else {
            (cancel, remove)
        };
        row().gap(space::S2).child(cancel).child(remove)
    }

    /// Fills `s.scratch` with what the gallery's samples need before the first frame.
    pub fn gallery_setup(s: &mut State) {
        s.scratch.set(OPEN, Open::default());
        s.scratch.set(TOASTS, Toasts::default());
        s.scratch.set(DIALOG, false);
        s.scratch.set(POPOVER, false);
        s.scratch.set(PICKED, String::from("nothing yet"));
    }
}

#[cfg(test)]
mod tests {
    use rune::{Env, Key, KeyEvent, Mods, Runtime, Tx};

    use super::gallery::{open, picked, toasts};
    use super::*;
    use crate::ui;

    const SIZE: (f32, f32) = (1280.0, 1600.0);

    fn runtime() -> Runtime<State> {
        let mut s = State::default().with_demo_server();
        gallery_setup(&mut s);
        s.debug_view = Some(gallery);
        let mut rt = Runtime::new(s, ui::view, SIZE, Env::default());
        rt.frame(0.0);
        rt
    }

    fn key(rt: &mut Runtime<State>, key: Key) {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(0.05);
    }

    fn click(rt: &mut Runtime<State>, k: &str) {
        rt.click(k);
        rt.frame(0.05);
    }

    fn focused(rt: &Runtime<State>) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|e| e.focused)
            .and_then(|e| e.key)
    }

    fn shown(rt: &Runtime<State>, k: &str) -> bool {
        rt.find(k).is_some()
    }

    #[test]
    fn a_press_opens_the_menu_and_escape_returns_focus_to_its_button() {
        let mut rt = runtime();
        click(&mut rt, "sort-trigger");
        assert!(open(&mut rt.state).is("sort"));
        assert!(shown(&rt, "sort-menu"));
        // Focus moved in, onto the current choice.
        assert_eq!(focused(&rt).as_deref(), Some("sort-item-added"));
        key(&mut rt, Key::Escape);
        rt.frame(0.5);
        assert_eq!(open(&mut rt.state).menu, None);
        assert!(!shown(&rt, "sort-menu"));
        assert_eq!(focused(&rt).as_deref(), Some("sort-trigger"));
    }

    #[test]
    fn arrows_skip_separators_headings_and_disabled_items() {
        let mut rt = runtime();
        click(&mut rt, "more-trigger");
        // play, watched, watchlist, sep, heading, series, download (disabled), sep, forget
        assert_eq!(open(&mut rt.state).highlight, Some(0));
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Down);
        assert_eq!(open(&mut rt.state).highlight, Some(2));
        key(&mut rt, Key::Down);
        assert_eq!(
            open(&mut rt.state).highlight,
            Some(5),
            "past the separator and heading"
        );
        key(&mut rt, Key::Down);
        assert_eq!(
            open(&mut rt.state).highlight,
            Some(8),
            "past the disabled item"
        );
        assert_eq!(focused(&rt).as_deref(), Some("more-item-forget"));
        key(&mut rt, Key::Down);
        assert_eq!(open(&mut rt.state).highlight, Some(0), "wraps");
        key(&mut rt, Key::End);
        assert_eq!(open(&mut rt.state).highlight, Some(8));
        key(&mut rt, Key::Home);
        assert_eq!(open(&mut rt.state).highlight, Some(0));
        key(&mut rt, Key::Text("s".into()));
        assert_eq!(
            open(&mut rt.state).highlight,
            Some(5),
            "typing jumps to Series"
        );
    }

    #[test]
    fn enter_picks_the_highlighted_item() {
        let mut rt = runtime();
        click(&mut rt, "sort-trigger");
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Enter);
        assert_eq!(picked(&rt.state), "title");
        assert_eq!(open(&mut rt.state).menu, None);
        rt.frame(0.5);
        assert_eq!(focused(&rt).as_deref(), Some("sort-trigger"));
    }

    #[test]
    fn a_press_on_an_item_picks_it() {
        let mut rt = runtime();
        click(&mut rt, "more-trigger");
        click(&mut rt, "more-item-watchlist");
        assert_eq!(picked(&rt.state), "watchlist");
        assert_eq!(open(&mut rt.state).menu, None);
    }

    #[test]
    fn a_press_outside_closes_the_menu() {
        let mut rt = runtime();
        click(&mut rt, "sort-trigger");
        assert!(open(&mut rt.state).is("sort"));
        rt.pointer_down(1200.0, 1500.0);
        rt.pointer_up(1200.0, 1500.0);
        rt.frame(0.05);
        assert_eq!(open(&mut rt.state).menu, None);
        assert_eq!(picked(&rt.state), "nothing yet");
    }

    fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
        toasts(s).poll(clock, tx)
    }

    #[test]
    fn a_toast_leaves_after_its_time_and_the_next_one_follows() {
        let mut rt = runtime();
        rt.poll = Some(poll);
        click(&mut rt, "toast-trigger");
        click(&mut rt, "toast-error-trigger");
        assert!(shown(&rt, "toast"));
        assert_eq!(toasts(&mut rt.state).waiting(), 1);
        // Four seconds on the clock, one frame at a time.
        for _ in 0..40 {
            rt.frame(0.1);
        }
        assert_eq!(
            toasts(&mut rt.state).current().map(|t| t.message.as_str()),
            Some("The server did not answer. Check the address in Settings.")
        );
        for _ in 0..41 {
            rt.frame(0.1);
        }
        assert!(toasts(&mut rt.state).current().is_none());
        rt.frame(0.5);
        assert!(!shown(&rt, "toast"));
    }

    #[test]
    fn a_toast_action_reports_its_id_and_closes_the_toast() {
        let mut rt = runtime();
        rt.poll = Some(poll);
        click(&mut rt, "toast-trigger");
        rt.frame(0.5);
        click(&mut rt, "toast-action");
        assert_eq!(picked(&rt.state), "undo-watchlist");
        assert!(toasts(&mut rt.state).current().is_none());
    }

    #[test]
    fn the_dialog_holds_focus_and_escape_returns_it() {
        let mut rt = runtime();
        click(&mut rt, "dialog-trigger");
        assert!(shown(&rt, "confirm"));
        assert_eq!(focused(&rt).as_deref(), Some("dialog-cancel"));
        key(&mut rt, Key::Escape);
        rt.frame(0.5);
        assert!(!shown(&rt, "confirm"));
        assert_eq!(focused(&rt).as_deref(), Some("dialog-trigger"));
    }
}
