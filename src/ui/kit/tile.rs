//! Artwork tiles, the marks on them, shelves and list rows. Home, Library and the detail page
//! are built from these.
//!
//! Every builder takes plain data: a `Picture`, a title, a line of metadata, progress from 0 to
//! 1 and a `Mark`. The screens map the model onto them.

mod artwork;
mod caption;
mod grid;
mod mark;
mod row;
mod shelf;

pub use artwork::{Pose, Shape, Tile, card};
pub use caption::fit;
pub use grid::{COL_GAP, POSTER_W, ROW_GAP, columns, grid, virtual_grid};
pub use mark::Mark;
pub use row::{Lead, ListRow, folded, rows};
pub use shelf::Shelf;

#[cfg(any(debug_assertions, test))]
pub use gallery::{gallery, gallery_setup};

#[cfg(any(debug_assertions, test))]
mod gallery {
    use rune::{Cx, El, Tx, col, row, text};

    use super::*;
    use crate::app::State;
    use crate::theme::{
        Theme,
        tok::{size, space},
    };
    use crate::ui::picture::Picture;
    use crate::ui::{font, icons, kit, screens};

    /// The scratch key that records the last tile, row or action pressed.
    pub const PRESSED: &str = "tiles.pressed";

    fn pressed(what: &'static str) -> impl Fn(&mut State) + 'static {
        move |s: &mut State| s.scratch.set(PRESSED, what.to_owned())
    }

    /// A tile with a small grey note under it, as the kit board labels its samples.
    fn noted(t: &Theme, tile: El, note: &str) -> El {
        col()
            .gap(6.0)
            .child(tile)
            .child(text(note.to_owned()).font(font::MICRO).color(t.fg_3))
    }

    /// A padded block of the page.
    fn section(t: &Theme, title: &str, body: El, margin: f32) -> El {
        col()
            .w_full()
            .px(margin)
            .child(kit::specimen(t, title, body))
    }

    /// Every variant and state of what this module builds. The `kit-tiles` scene shows it.
    pub fn gallery(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
        let width = cx.window_width();
        let compact = width < size::COMPACT_BELOW;
        let margin = if compact {
            size::MARGIN_COMPACT
        } else {
            size::MARGIN
        };
        let inner = width - 2.0 * margin;
        let last = s.scratch.or(PRESSED, String::new());

        // 1. Posters in every state, six across as the kit board sets them.
        let six = columns(inner, 96.0);
        let pw = if six.count >= 6 {
            (inner - 5.0 * 12.0) / 6.0
        } else {
            six.tile
        };
        let poster = |title: &str| Tile::poster(Picture::poster(title), title).width(pw);
        let states = kit::samples([
            noted(
                t,
                poster("Salt Road")
                    .badge("4K")
                    .caption(false)
                    .build(t)
                    .key("tile-rest")
                    .on_press(pressed("Salt Road")),
                "Rest, with a badge",
            ),
            noted(
                t,
                poster("Glashaus")
                    .pose(Pose::Hovered)
                    .caption(false)
                    .build(t)
                    .key("tile-hover"),
                "Hover",
            ),
            noted(
                t,
                poster("Marrow")
                    .pose(Pose::Focused)
                    .caption(false)
                    .build(t)
                    .key("tile-focus"),
                "Keyboard focus",
            ),
            noted(
                t,
                poster("Nachtzug")
                    .progress(0.46)
                    .caption(false)
                    .build(t)
                    .key("tile-progress"),
                "In progress",
            ),
            noted(
                t,
                poster("Feldweg")
                    .mark(Mark::Watched)
                    .caption(false)
                    .build(t)
                    .key("tile-watched"),
                "Watched",
            ),
            noted(
                t,
                poster("Die Wache")
                    .mark(Mark::Unplayed(3))
                    .caption(false)
                    .build(t)
                    .key("tile-unplayed"),
                "3 unplayed",
            ),
        ])
        .gap(12.0)
        .items_start();

        // 2. Stills, for episodes and continue watching.
        let sw = if compact {
            (inner - 12.0) / 2.0
        } else {
            (inner - 2.0 * 12.0) / 3.0
        };
        let stills = row()
            .gap(12.0)
            .flex_wrap()
            .items_start()
            .child(
                Tile::still(Picture::still("Tidewater e7").scene(3), "Tidewater")
                    .width(sw)
                    .meta("S2 E7, 23 min left".to_owned())
                    .progress(0.62)
                    .build(t)
                    .key("still-tidewater"),
            )
            .child(
                Tile::still(Picture::still("Ember Station").scene(1), "Ember Station")
                    .width(sw)
                    .meta("S3 E1".to_owned())
                    .mark(Mark::label("Next up"))
                    .build(t)
                    .key("still-ember"),
            )
            .child(
                Tile::still(Picture::still("The Quiet Mile").scene(0), "The Quiet Mile")
                    .width(sw)
                    .meta("1 h 12 min left".to_owned())
                    .progress(0.34)
                    .build(t)
                    .key("still-quiet"),
            );

        // 3. Every shape, with and without a caption, and a card.
        let shapes = kit::samples([
            Tile::poster(Picture::poster("Kiln"), "Kiln")
                .meta("2018".to_owned())
                .build(t),
            Tile::poster(Picture::poster("Kiln"), "Kiln")
                .caption(false)
                .build(t),
            Tile::still(Picture::still("Brine"), "Brine")
                .meta("1 h 38 min".to_owned())
                .build(t),
            Tile::still(Picture::still("Brine"), "Brine")
                .caption(false)
                .build(t),
            Tile::square(Picture::still("Static Garden").scene(2), "Static Garden")
                .meta("Audiobook, 9 h".to_owned())
                .build(t),
            Tile::square(Picture::still("Static Garden").scene(2), "Static Garden")
                .caption(false)
                .build(t),
            card(
                t,
                row()
                    .gap(space::S4)
                    .padding(space::S4)
                    .w(360.0)
                    .items_center()
                    .child(
                        Tile::poster(Picture::poster("Copperhead Bay"), "Copperhead Bay")
                            .width(72.0)
                            .caption(false)
                            .build(t),
                    )
                    .child(
                        col()
                            .gap(space::S1)
                            .shrink()
                            .child(text("Harbour films").font(font::HEAD_S).color(t.fg))
                            .child(
                                text("Six films about the coast, from 1958 to 2021.")
                                    .font(font::SMALL)
                                    .color(t.fg_3)
                                    .wrap(),
                            ),
                    ),
            )
            .key("card"),
        ])
        .items_start();

        // 4. Titles step down a size. One too long for the smallest ends in an ellipsis.
        let titles = kit::samples(
            [
                ("Brine", "2024"),
                ("Hollow Season", "2015"),
                ("Seven Kilometres North", "2021"),
                ("The Long Harvest of Copperhead Bay", "2014"),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (title, year))| {
                let f = fit(title, POSTER_W);
                noted(
                    t,
                    Tile::poster(Picture::poster(title), title)
                        .meta(year.to_owned())
                        .build(t)
                        .key(format!("step-{i}")),
                    &format!("{} pt{}", f.size, if f.clips { ", ellipsis" } else { "" }),
                )
            }),
        )
        .items_start();

        // 5. The library's hover reveal.
        let reveal = kit::samples([
            noted(
                t,
                Tile::poster(Picture::poster("Orbit Nine"), "Orbit Nine")
                    .meta("2022".to_owned())
                    .badge("4K")
                    .badge("DV")
                    .badge("5.1")
                    .reveal(true)
                    .pose(Pose::Hovered)
                    .build(t)
                    .key("reveal-hover"),
                "Hovered",
            ),
            noted(
                t,
                Tile::poster(Picture::poster("Northbound"), "Northbound")
                    .meta("2023".to_owned())
                    .badge("4K")
                    .reveal(true)
                    .build(t)
                    .key("reveal-rest"),
                "At rest",
            ),
            noted(
                t,
                Tile::poster(Picture::poster("Low Tide Club"), "Low Tide Club")
                    .meta("2016".to_owned())
                    .pose(Pose::Focused)
                    .build(t),
                "Keyboard focus",
            ),
        ])
        .items_start();

        // 6. Shelves at the window's width, on the page margin.
        let still_w = if compact { 160.0 } else { 216.0 };
        let continue_watching = Shelf::new("shelf-cw", "Continue watching")
            .compact(compact)
            .tiles(
                [
                    ("Die Wache", "S1 E4, 31 min left", Some(0.44), 3),
                    ("The Quiet Mile", "1 h 12 min left", Some(0.36), 1),
                    ("Ember Station", "Next up: S3 E1", None, 4),
                    ("Low Tide Club", "48 min left", Some(0.54), 0),
                    ("Winterkorn", "S1 E2, 12 min left", Some(0.8), 2),
                    ("Kaltes Wasser", "1 h 2 min left", Some(0.2), 5),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (title, meta, p, scene))| {
                    Tile::still(Picture::still(title).scene(scene), title)
                        .width(still_w)
                        .meta(meta.to_owned())
                        .progress(p)
                        .mark(p.is_none().then(|| Mark::label("Next up")))
                        .build(t)
                        .key(format!("cw-{i}"))
                        .on_press(pressed("continue watching"))
                }),
            )
            .build(t);
        let films = [
            ("Salt Road", 2024),
            ("Nachtzug", 2023),
            ("Orbit Nine", 2024),
            ("Glashaus", 2022),
            ("Paper Tigers", 2024),
            ("Kaltes Wasser", 2021),
            ("Feldweg", 2023),
            ("Marrow", 2024),
            ("Seven Kilometres North", 2020),
            ("Hollow Season", 2015),
            ("Brine", 2024),
            ("Die Mühle", 2012),
        ];
        let recent = Shelf::new("shelf-recent", "Recently added in Movies")
            .compact(compact)
            .see_all(|s: &mut State, _: &mut Tx| s.scratch.set(PRESSED, "see all".to_owned()))
            .tiles(films.iter().enumerate().map(|(i, (title, year))| {
                Tile::poster(Picture::poster(title), title)
                    .width(132.0)
                    .meta(year.to_string())
                    .mark((i == 6).then_some(Mark::Watched))
                    .progress((i == 1).then_some(0.46))
                    .build(t)
                    .key(format!("film-{i}"))
                    .on_press(pressed("film"))
            }))
            .build(t);

        // 7. Episode rows, one of them the current one.
        let ep = |n: u32, title: &str| {
            ListRow::new(title)
                .number(n)
                .still(Picture::still(&format!("Tidewater 2x0{n}")).scene((n % 6) as u8))
        };
        let actions = |n: u32| {
            [
                kit::IconButton::new(&icons::CHECK, "Mark as watched")
                    .sm()
                    .build(t)
                    .key(format!("ep-{n}-watched"))
                    .on_press(pressed("mark watched")),
                kit::IconButton::new(&icons::MORE, "More")
                    .sm()
                    .build(t)
                    .key(format!("ep-{n}-more")),
            ]
        };
        let episodes = rows(
            t,
            [
                (
                    folded(
                        t,
                        "Episodes 1 to 4, watched",
                        kit::Button::new("Show")
                            .quiet()
                            .sm()
                            .trailing(&icons::CHEVRON_DOWN)
                            .build(t)
                            .key("ep-show"),
                    ),
                    false,
                ),
                (
                    ep(5, "Low Water")
                        .synopsis("Henrik takes the boat out alone, and Ruth reads the tide tables he left on the table.".to_owned())
                        .end(["47 min".to_owned(), "14 Feb 2023".to_owned()])
                        .mark(Mark::Watched)
                        .actions(actions(5))
                        .build(t)
                        .key("ep-5")
                        .on_press(pressed("episode 5")),
                    false,
                ),
                (
                    ep(6, "Slack Water")
                        .synopsis("Ruth finds the logbook Henrik swore he burned, and the dates in it do not match the harbour records.".to_owned())
                        .end(["49 min".to_owned(), "21 Feb 2023".to_owned()])
                        .mark(Mark::Watched)
                        .hovered(true)
                        .actions(actions(6))
                        .build(t)
                        .key("ep-6"),
                    true,
                ),
                (
                    ep(7, "The Breakwater")
                        .synopsis("The storm closes the causeway, and Ruth has one night to get the ledger off the island before the inspector arrives.".to_owned())
                        .end(["52 min".to_owned(), "28 Feb 2023".to_owned()])
                        .left("18 min left".to_owned())
                        .progress(0.62)
                        .current(true)
                        .actions(actions(7))
                        .build(t)
                        .key("ep-7"),
                    true,
                ),
                (
                    ep(8, "Spring Tide")
                        .synopsis("Tomasz takes the last ferry to the mainland. Leila stays behind to wait for the inspector, and for her brother.".to_owned())
                        .end(["51 min".to_owned(), "7 Mar 2023".to_owned()])
                        .actions(actions(8))
                        .build(t)
                        .key("ep-8"),
                    false,
                ),
                (
                    ListRow::new("Undertow")
                        .number(9)
                        .lead(Lead::Upcoming)
                        .synopsis("No synopsis yet".to_owned())
                        .end(["Airs 14 March".to_owned()])
                        .build(t)
                        .key("ep-9"),
                    false,
                ),
                (
                    ListRow::new("Seven Kilometres North")
                        .lead(Lead::Poster(Picture::poster("Seven Kilometres North")))
                        .meta("2021, 1 h 52 min".to_owned())
                        .synopsis("A surveyor walks the line of a border that moved while she slept.".to_owned())
                        .end(["1 h 52 min".to_owned()])
                        .actions(actions(10))
                        .build(t)
                        .key("list-film"),
                    false,
                ),
            ],
        );
        let compact_rows = rows(
            t,
            [
                (
                    ListRow::new("Slack water")
                        .compact(true)
                        .number(6)
                        .still(Picture::still("ep six").scene(4))
                        .synopsis(
                            "Ines finds the logbook her mother kept in the lamp room.".to_owned(),
                        )
                        .mark(Mark::Watched)
                        .end(["52 min".to_owned()])
                        .build(t),
                    false,
                ),
                (
                    ListRow::new("The Breakwater")
                        .compact(true)
                        .number(7)
                        .still(Picture::still("ep seven").scene(3))
                        .synopsis(
                            "The harbour board votes while the storm is still offshore.".to_owned(),
                        )
                        .progress(0.62)
                        .hovered(true)
                        .end(["23 min left".to_owned()])
                        .build(t),
                    true,
                ),
            ],
        );

        // 8. The library grid.
        let library = grid(inner, POSTER_W, 12, |i, w| {
            let (title, year) = films[i];
            let mut tile = Tile::poster(Picture::poster(title), title);
            if i % 3 == 0 {
                tile = tile.badge("4K");
            }
            tile.width(w)
                .meta(year.to_string())
                .reveal(true)
                .progress((i == 3).then_some(0.46))
                .mark((i == 1).then_some(Mark::Watched))
                .build(t)
                .key(format!("grid-{i}"))
                .on_press(pressed("grid"))
        });

        let pad = |title: &str, body: El| section(t, title, body, margin);
        let body = col()
            .key("gallery")
            .w_full()
            .fill(t.bg)
            .py(space::S6)
            .gap(space::S6)
            .child(
                text("Tiles, shelves, rows")
                    .font(font::HEAD_L)
                    .color(t.fg)
                    .px(margin),
            )
            .child(
                text(if last.is_empty() {
                    "Nothing pressed yet".to_owned()
                } else {
                    format!("Pressed: {last}")
                })
                .key("last-pressed")
                .font(font::SMALL)
                .color(t.fg_3)
                .px(margin),
            )
            .child(pad("Artwork tiles", states))
            .child(pad("Stills, for episodes and continue watching", stills))
            .child(pad(
                "Shapes, with and without a caption, and a card",
                shapes,
            ))
            .child(pad(
                "Long titles step down a size, then end in an ellipsis",
                titles,
            ))
            .child(pad("Library hover", reveal))
            .child(continue_watching)
            .child(recent)
            .child(pad("Episode rows", col().mx(-space::S3).child(episodes)))
            .child(pad(
                "Compact rows",
                col().mx(-space::S3).child(compact_rows),
            ))
            .child(pad("Library grid", library));
        screens::gallery::page(t, body)
    }

    /// Fills `s.scratch` with what the gallery's samples need before the first frame.
    pub fn gallery_setup(s: &mut State) {
        s.scratch.set(PRESSED, String::new());
    }
}

#[cfg(test)]
mod tests {
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    use super::caption::advance_ems;
    use super::gallery::PRESSED;
    use super::*;
    use crate::app::State;
    use crate::ui;

    fn runtime(size: (f32, f32)) -> Runtime<State> {
        let mut s = State::default().with_demo_server();
        s.debug_view = Some(gallery);
        gallery_setup(&mut s);
        let mut rt = Runtime::new(s, ui::view, size, Env::default());
        for f in ui::font::FILES {
            rt.add_font(*f);
        }
        rt.set_font_families(ui::font::FAMILIES.0, ui::font::FAMILIES.1);
        rt.frame(0.0);
        rt
    }

    fn settle(rt: &mut Runtime<State>) {
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
    }

    fn pressed(rt: &Runtime<State>) -> String {
        rt.state.scratch.or(PRESSED, String::new())
    }

    #[test]
    fn pressing_a_tile_calls_its_handler() {
        let mut rt = runtime((1280.0, 4000.0));
        rt.click("tile-rest");
        rt.frame(0.0);
        assert_eq!(pressed(&rt), "Salt Road");
        rt.click("grid-2");
        rt.frame(0.0);
        assert_eq!(pressed(&rt), "grid");
    }

    #[test]
    fn a_tile_says_what_it_is() {
        let rt = runtime((1280.0, 4000.0));
        let info = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("tile-progress"))
            .expect("tile");
        assert_eq!(info.role, "button");
        assert_eq!(info.label.as_deref(), Some("Nachtzug, 46% played"));
    }

    fn scroll_x(rt: &Runtime<State>, key: &str) -> f32 {
        // The first tile's left edge moves left as the row scrolls.
        rt.presented(key).expect("tile").0[0]
    }

    #[test]
    fn a_shelf_arrow_pages_by_the_visible_width() {
        // At 640 wide the margin is 24 and the row runs far past two pages.
        let mut rt = runtime((640.0, 4000.0));
        let before = scroll_x(&rt, "film-0");
        rt.click("shelf-recent-next");
        settle(&mut rt);
        let after = scroll_x(&rt, "film-0");
        let moved = before - after;
        assert!(
            (moved - (640.0 - 24.0)).abs() < 2.0,
            "moved {moved}, before {before}, after {after}"
        );
        rt.click("shelf-recent-prev");
        settle(&mut rt);
        assert!((scroll_x(&rt, "film-0") - before).abs() < 1.0);
    }

    #[test]
    fn arrow_keys_move_focus_along_a_shelf() {
        let mut rt = runtime((1280.0, 4000.0));
        rt.focus_by_role_in("shelf-recent-tiles", "button", "Salt Road, 2024");
        rt.frame(0.0);
        assert_eq!(rt.presented_focus_key(), Some("film-0"));
        rt.key(KeyEvent {
            key: Key::Right,
            mods: Mods::default(),
        });
        rt.frame(0.0);
        assert_eq!(rt.presented_focus_key(), Some("film-1"));
        rt.key(KeyEvent {
            key: Key::Right,
            mods: Mods::default(),
        });
        rt.key(KeyEvent {
            key: Key::Left,
            mods: Mods::default(),
        });
        rt.frame(0.0);
        assert_eq!(rt.presented_focus_key(), Some("film-1"));
    }

    #[test]
    fn a_long_title_takes_a_smaller_size() {
        assert_eq!(fit("Brine", POSTER_W).size, 14.0);
        let long = fit("Seven Kilometres North", POSTER_W);
        assert!(long.size < 14.0, "{long:?}");
        assert!(!long.clips);
        assert!(fit("The Long Harvest of Copperhead Bay", POSTER_W).clips);

        // The gallery draws the long title at that size.
        let rt = runtime((1280.0, 4000.0));
        let sizes: Vec<f32> = rt
            .elements()
            .into_iter()
            .filter(|e| e.key.as_deref() == Some("caption-title"))
            .filter(|e| e.text.as_deref() == Some("Seven Kilometres North"))
            .filter_map(|e| e.text_style.map(|s| s.size))
            .collect();
        // It shows at 136 in the step-down sample and at 132 on the shelf, where it steps once
        // more.
        assert!(sizes.contains(&long.size), "{sizes:?}");
        assert!(sizes.iter().all(|s| *s < 14.0), "{sizes:?}");
    }

    #[test]
    fn the_estimate_matches_the_measured_width() {
        let rt = runtime((1280.0, 4000.0));
        let mut checked = 0;
        let mut bad = Vec::new();
        for e in rt.elements() {
            if e.key.as_deref() != Some("caption-title") {
                continue;
            }
            let (Some(text), Some(style), Some([w, _])) = (&e.text, &e.text_style, e.text_size)
            else {
                continue;
            };
            // A title that ends in an ellipsis is as wide as its tile, not as its text.
            if fit(text, e.rect[2]).clips {
                continue;
            }
            let estimate = advance_ems(text) * style.size;
            eprintln!(
                "{text:40} {:5.1} measured {w:6.1} estimate {estimate:6.1}",
                style.size
            );
            if !(estimate >= w * 0.98 && estimate <= w * 1.06) {
                bad.push(format!("{text}: measured {w}, estimated {estimate}"));
            }
            checked += 1;
        }
        assert!(checked > 10);
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
