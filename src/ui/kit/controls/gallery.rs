//! The `kit-controls` scene: every control in every state, and settings rows composed the way
//! the Appearance screen composes them. The samples are live: they keep their state in
//! `s.scratch`.

use rune::{Cx, El, TextEdit, Tx, col, el, row, text};

use crate::app::State;
use crate::theme::{self, Theme, tok::radius, tok::space};
use crate::ui::{font, icons, kit, screens};

use super::*;

const CHIPS: &str = "controls.chips";
const VIEW: &str = "controls.view";
const SEASON: &str = "controls.season";
const MODE: &str = "controls.mode";
const SWITCH: &str = "controls.switch";
const SWITCH_OFF: &str = "controls.switch-off";
const LEVEL: &str = "controls.level";
const HUE: &str = "controls.hue";
const TINT: &str = "controls.tint";
const DEPTH: &str = "controls.depth";
const SWATCH: &str = "controls.swatch";
const PANE: &str = "controls.pane";
const TINT_ART: &str = "controls.tint-art";
const GRAIN: &str = "controls.grain";

const SEARCH: &str = "controls.search";
const URL: &str = "controls.url";
const PIN: &str = "controls.pin";
const NAME: &str = "controls.name";
const HEX: &str = "controls.hex";
const ART_SEARCH: &str = "controls.art-search";

fn edit<'a>(s: &'a mut State, key: &'static str) -> &'a mut TextEdit {
    if s.scratch.get::<TextEdit>(key).is_none() {
        s.scratch.set(key, TextEdit::default());
    }
    s.scratch.get_mut(key).expect("just set")
}

fn search(s: &mut State) -> &mut TextEdit {
    edit(s, SEARCH)
}
fn url(s: &mut State) -> &mut TextEdit {
    edit(s, URL)
}
fn pin(s: &mut State) -> &mut TextEdit {
    edit(s, PIN)
}
fn name(s: &mut State) -> &mut TextEdit {
    edit(s, NAME)
}
fn hex(s: &mut State) -> &mut TextEdit {
    edit(s, HEX)
}
fn art_search(s: &mut State) -> &mut TextEdit {
    edit(s, ART_SEARCH)
}

/// Fills `s.scratch` with what the gallery's samples need before the first frame.
pub fn gallery_setup(s: &mut State) {
    s.scratch.set(CHIPS, [true, false, false, false, false]);
    s.scratch.set(VIEW, 0usize);
    s.scratch.set(SEASON, 1usize);
    s.scratch.set(MODE, 0usize);
    s.scratch.set(SWITCH, true);
    s.scratch.set(SWITCH_OFF, false);
    s.scratch.set(LEVEL, 0.55f32);
    s.scratch.set(HUE, 25.0f32 / 360.0);
    s.scratch.set(TINT, 0.008f32 / theme::TINT_MAX);
    s.scratch.set(DEPTH, 0.15f32 / theme::DEPTH_MAX);
    s.scratch.set(SWATCH, 0usize);
    s.scratch.set(PANE, 0usize);
    s.scratch.set(TINT_ART, false);
    s.scratch.set(GRAIN, true);
    s.scratch.set(SEARCH, TextEdit::default());
    s.scratch.set(URL, TextEdit::new("media.example.org"));
    s.scratch.set(PIN, TextEdit::default());
    s.scratch.set(NAME, TextEdit::new("Living room"));
    s.scratch.set(HEX, TextEdit::new("#EF4444"));
    s.scratch.set(ART_SEARCH, TextEdit::default());
}

/// Every variant and state of what this module builds. The `kit-controls` scene shows it.
pub fn gallery(s: &State, t: &Theme, _cx: &mut Cx<State>) -> El {
    screens::gallery::page(
        t,
        kit::gallery_page(
            t,
            "Controls",
            [
                chips(s, t),
                fields(s, t),
                key_caps(t),
                segmented(s, t),
                switches(s, t),
                sliders(s, t),
                wells(s, t),
                avatars(t),
                setting_row(s, t),
                side_nav(s, t),
                settings_rows(s, t),
            ],
        ),
    )
}

/// A band of placeholder artwork for the over-artwork samples.
fn art(body: El) -> El {
    row()
        .gap(space::S3)
        .padding(space::S4)
        .items_center()
        .radius(radius::R2)
        .linear_gradient(
            2.1,
            [
                (0.0, rune::oklch(0.42, 0.09, 200.0)),
                (1.0, rune::oklch(0.72, 0.12, 190.0)),
            ],
        )
        .child(body)
}

fn caption(t: &Theme, s: &str) -> El {
    text(s.to_owned()).font(font::CAPTION).color(t.fg_3)
}

fn chips(s: &State, t: &Theme) -> El {
    let on = s.scratch.or(CHIPS, [false; 5]);
    let flip = |i: usize| {
        move |s: &mut State| {
            if let Some(chips) = s.scratch.get_mut::<[bool; 5]>(CHIPS) {
                chips[i] = !chips[i];
            }
        }
    };
    let row_ = kit::samples([
        Chip::new("Unwatched")
            .on(on[0])
            .build(t)
            .key("chip-unwatched")
            .on_press(flip(0)),
        Chip::new("4K")
            .on(on[1])
            .build(t)
            .key("chip-4k")
            .on_press(flip(1)),
        Chip::new("Genre")
            .trailing(&icons::CHEVRON_DOWN)
            .on(on[2])
            .build(t)
            .on_press(flip(2)),
        Chip::new("Year")
            .trailing(&icons::CHEVRON_DOWN)
            .on(on[3])
            .build(t)
            .on_press(flip(3)),
        Chip::new("More filters")
            .icon(&icons::FILTER)
            .on(on[4])
            .build(t)
            .on_press(flip(4)),
    ]);
    let counts = kit::samples([
        Chip::new("Unwatched").count(214).on(true).build(t),
        Chip::new("In progress").count(9).build(t),
        Chip::new("Favourites")
            .icon(&icons::HEART)
            .count(31)
            .build(t),
        Chip::new("Favourites")
            .icon(&icons::HEART)
            .count(31)
            .on(true)
            .build(t),
    ]);
    kit::specimen(t, "Chips", col().gap(space::S3).child(row_).child(counts))
}

fn fields(s: &State, t: &Theme) -> El {
    let empty = TextEdit::default();
    let get = |key: &'static str| s.scratch.get::<TextEdit>(key).unwrap_or(&empty);
    let plain = kit::samples([
        TextField::search("field-search", get(SEARCH), search).build(t),
        TextField::new("field-url", "Server address", get(URL), url)
            .width(200.0)
            .show_focus(true)
            .build(t),
        TextField::new("field-pin", "Profile PIN", get(PIN), pin)
            .placeholder("Profile PIN")
            .secret(true)
            .width(150.0)
            .build(t),
    ]);
    let more = kit::samples([
        TextField::new("field-name", "Device name", get(NAME), name)
            .width(200.0)
            .build(t),
        TextField::new("field-disabled", "Server address", get(URL), url)
            .width(200.0)
            .disabled(true)
            .build(t),
        TextField::new("field-hex", "Accent colour", get(HEX), hex)
            .numeric(true)
            .width(92.0)
            .build(t),
    ]);
    let over_art = art(
        TextField::search("field-art-search", get(ART_SEARCH), art_search)
            .on_art(true)
            .build(t),
    );
    kit::specimen(
        t,
        "Text fields",
        col()
            .gap(space::S3)
            .children([plain, more, over_art.w(420.0)]),
    )
}

fn key_caps(t: &Theme) -> El {
    let tooltip = row()
        .h(26.0)
        .px(9.0)
        .gap(8.0)
        .items_center()
        .radius(radius::R2)
        .fill(t.fg)
        .child(text("Mark as watched").font(ui(12.0, 500.0)).color(t.bg))
        .child(Kbd::new("W").ink(t.bg).build(t));
    kit::specimen(
        t,
        "Key caps",
        kit::samples([
            Kbd::new(kbd::SEARCH_SHORTCUT).build(t).key("kbd"),
            Kbd::new("W").build(t),
            Kbd::new("Space").build(t),
            Kbd::new("Shift ←").build(t),
            tooltip,
            art(row()
                .gap(space::S2)
                .child(Kbd::new(kbd::SEARCH_SHORTCUT).on_art(true).build(t))
                .child(Kbd::new("F").on_art(true).build(t))),
        ]),
    )
}

fn choose(key: &'static str) -> impl Fn(&mut State, usize, &mut Tx) + 'static {
    move |s: &mut State, i: usize, _tx: &mut Tx| s.scratch.set(key, i)
}

fn segmented(s: &State, t: &Theme) -> El {
    let view = Segmented::new("seg-view", "View", &["Grid", "List"], s.scratch.or(VIEW, 0))
        .icons(&[&icons::GRID, &icons::LIST])
        .on_select(choose(VIEW))
        .build(t);
    let view_tight = Segmented::new(
        "seg-view-tight",
        "View",
        &["Grid", "List"],
        s.scratch.or(VIEW, 0),
    )
    .icons(&[&icons::GRID, &icons::LIST])
    .tight(true)
    .on_select(choose(VIEW))
    .build(t);
    let mode = Segmented::new(
        "seg-mode",
        "Theme mode",
        &["System", "Dark", "Light"],
        s.scratch.or(MODE, 0),
    )
    .on_select(choose(MODE))
    .build(t);
    let season = Segmented::new(
        "seg-season",
        "Season",
        &["Season 1", "Season 2", "Season 3", "Specials"],
        s.scratch.or(SEASON, 1),
    )
    .on_select(choose(SEASON))
    .build(t);
    kit::specimen(
        t,
        "Segmented control",
        kit::samples([view, view_tight, mode, season]),
    )
}

fn toggle(key: &'static str) -> impl Fn(&mut State) + 'static {
    move |s: &mut State| {
        let on = s.scratch.or(key, false);
        s.scratch.set(key, !on);
    }
}

fn switches(s: &State, t: &Theme) -> El {
    let labelled = |label: &str, el: El| {
        row()
            .gap(space::S2)
            .items_center()
            .child(el)
            .child(caption(t, label))
    };
    kit::specimen(
        t,
        "Switch",
        kit::samples([
            labelled(
                "Live",
                Switch::new(s.scratch.or(SWITCH, true), "Sample switch")
                    .build(t)
                    .key("switch")
                    .on_press(toggle(SWITCH)),
            ),
            labelled(
                "Live",
                Switch::new(s.scratch.or(SWITCH_OFF, false), "Second switch")
                    .build(t)
                    .key("switch-2")
                    .on_press(toggle(SWITCH_OFF)),
            ),
            labelled("On", Switch::new(true, "On").build(t)),
            labelled("Off", Switch::new(false, "Off").build(t)),
            labelled(
                "Disabled on",
                Switch::new(true, "Disabled on")
                    .disabled(true)
                    .build(t)
                    .key("switch-disabled")
                    .on_press(toggle(SWITCH)),
            ),
            labelled(
                "Disabled off",
                Switch::new(false, "Disabled off").disabled(true).build(t),
            ),
        ]),
    )
}

fn set(key: &'static str) -> impl Fn(&mut State, f32, &mut Tx) + 'static {
    move |s: &mut State, v: f32, _tx: &mut Tx| s.scratch.set(key, v)
}

fn hue_text(v: f32) -> String {
    format!("{:.0}°", v * 360.0)
}

fn tint_text(v: f32) -> &'static str {
    match v {
        v if v <= 0.0 => "None",
        v if v < 0.4 => "Subtle",
        v if v < 0.75 => "Tinted",
        _ => "Strong",
    }
}

fn depth_text(v: f32) -> String {
    format!("{:.2}", v * theme::DEPTH_MAX)
}

fn sliders(s: &State, t: &Theme) -> El {
    let level = s.scratch.or(LEVEL, 0.55);
    let (hue, tint, depth) = (
        s.scratch.or(HUE, 0.07),
        s.scratch.or(TINT, 0.27),
        s.scratch.or(DEPTH, 0.6),
    );
    let line = |label: &str, slider: El, val: El| {
        row()
            .w(520.0)
            .gap(space::S3)
            .items_center()
            .child(caption(t, label).w(64.0))
            .child(row().grow(1.0).shrink().child(slider))
            .child(val)
    };
    let body = col().gap(space::S3).children([
        line(
            "Plain",
            Slider::new("slider", "Subtitle size", level)
                .value_text(format!("{:.0}%", 50.0 + level * 100.0))
                .on_change(set(LEVEL))
                .build(t),
            value(t, format!("{:.0}%", 50.0 + level * 100.0)),
        ),
        line(
            "Hue",
            Slider::new("slider-hue", "Neutral hue", hue)
                .track(Track::Hue)
                .value_text(hue_text(hue))
                .on_change(set(HUE))
                .build(t),
            value(t, hue_text(hue)),
        ),
        line(
            "Tint",
            Slider::new("slider-tint", "Tint", tint)
                .track(Track::Tint)
                .value_text(tint_text(tint))
                .on_change(set(TINT))
                .build(t),
            value(t, tint_text(tint)),
        ),
        line(
            "Depth",
            Slider::new("slider-depth", "Depth", depth)
                .track(Track::Depth)
                .value_text(depth_text(depth))
                .on_change(set(DEPTH))
                .build(t),
            value(t, depth_text(depth)),
        ),
        line(
            "Disabled",
            Slider::new("slider-disabled", "Disabled", 0.3)
                .disabled(true)
                .on_change(set(LEVEL))
                .build(t),
            value(t, "30%"),
        ),
        line(
            "Ends",
            Slider::new("slider-zero", "Empty", 0.0).build(t),
            Slider::new("slider-full", "Full", 1.0).build(t).w(120.0),
        ),
    ]);
    kit::specimen(t, "Slider", body)
}

/// Each preset resolved for the scheme its swatch shows: its own, or the window's.
fn previews(s: &State, t: &Theme) -> Vec<(String, Theme)> {
    let server = s.server.as_ref().and_then(|server| server.accent);
    s.themes
        .iter()
        .map(|def| {
            let dark = match def.scheme {
                Some(theme::Scheme::Dark) => true,
                Some(theme::Scheme::Light) => false,
                None => t.dark,
            };
            (def.name.clone(), theme::resolve(def, dark, server))
        })
        .collect()
}

fn swatches(s: &State, t: &Theme) -> El {
    let current = s.scratch.or(SWATCH, 0);
    let previews = previews(s, t);
    row()
        .key("swatches")
        .role("radiogroup")
        .label("Theme")
        .gap(space::S3)
        .children(previews.iter().enumerate().map(|(i, (name, preview))| {
            ThemeSwatch::new(name, preview)
                .on(i == current)
                .build(t)
                .key(format!("swatch-{i}"))
                .on_press(move |s: &mut State| s.scratch.set(SWATCH, i))
        }))
}

fn wells(s: &State, t: &Theme) -> El {
    let well_row = kit::samples([
        Well::new(t.accent, "Accent").build(t).key("well"),
        Well::new(t.ok, "Ok").build(t),
        Well::new(t.fg, "Text").build(t),
        Well::new(t.bg, "Window").build(t),
    ]);
    kit::specimen(
        t,
        "Colour well and theme swatches",
        col().gap(space::S5).child(well_row).child(swatches(s, t)),
    )
}

fn avatars(t: &Theme) -> El {
    kit::specimen(
        t,
        "Avatar",
        kit::samples([
            Avatar::new("LH", "Lena H.").build(t),
            Avatar::new("MK", "Mika").look(AvatarLook::Header).build(t),
            art(Avatar::new("LH", "Lena H.")
                .look(AvatarLook::OnArt)
                .build(t)),
        ]),
    )
}

fn setting_row(s: &State, t: &Theme) -> El {
    let body = col()
        .w(720.0)
        .child(
            SettingRow::new("Film grain on backdrops")
                .help("It hides banding in gradients.")
                .end(true)
                .first()
                .build(
                    t,
                    Switch::new(s.scratch.or(GRAIN, true), "Film grain on backdrops")
                        .build(t)
                        .on_press(toggle(GRAIN)),
                ),
        )
        .child(
            SettingRow::new("Subtitle size")
                .help("Relative to the height of the picture.")
                .build(
                    t,
                    row()
                        .grow(1.0)
                        .gap(12.0)
                        .items_center()
                        .child(
                            row().grow(1.0).shrink().child(
                                Slider::new(
                                    "row-level",
                                    "Subtitle size",
                                    s.scratch.or(LEVEL, 0.55),
                                )
                                .on_change(set(LEVEL))
                                .build(t),
                            ),
                        )
                        .child(value(
                            t,
                            format!("{:.0}%", 50.0 + s.scratch.or(LEVEL, 0.55) * 100.0),
                        )),
                ),
        );
    kit::specimen(t, "Settings row", body)
}

const PANES: &[(&rune::Icon, &str)] = &[
    (&icons::PALETTE, "Appearance"),
    (&icons::PLAY_LINE, "Playback"),
    (&icons::SUBTITLES, "Subtitles"),
    (&icons::AUDIO, "Audio"),
    (&icons::USERS, "Profiles"),
    (&icons::SERVER, "Server"),
    (&icons::GRID, "Shortcuts"),
    (&icons::INFO, "About"),
];

fn nav(s: &State, t: &Theme, key: &str) -> El {
    SideNav::new(key, PANES, s.scratch.or(PANE, 0))
        .on_select(choose(PANE))
        .build(t)
}

fn side_nav(s: &State, t: &Theme) -> El {
    kit::specimen(t, "Side navigation", nav(s, t, "nav").w(176.0))
}

/// The Appearance screen's rows, as `layouts-05` shows them.
fn settings_rows(s: &State, t: &Theme) -> El {
    let empty = TextEdit::default();
    let (hue, tint, depth) = (
        s.scratch.or(HUE, 0.07),
        s.scratch.or(TINT, 0.27),
        s.scratch.or(DEPTH, 0.6),
    );
    let slider_ctl = |slider: El, val: El| {
        row()
            .grow(1.0)
            .shrink()
            .gap(12.0)
            .items_center()
            .child(row().grow(1.0).shrink().child(slider))
            .child(val)
    };
    let heading = |title: &str| {
        text(title.to_owned())
            .font(font::HEAD_S)
            .color(t.fg)
            .mb(space::S3)
    };
    let section = |first: bool, body: El| {
        let mut sec = col()
            .w_full()
            .pt(if first { 0.0 } else { 14.0 })
            .child(body);
        if !first {
            sec = sec.mt(14.0).child(
                el().absolute(0.0, 0.0)
                    .w_full()
                    .h(1.0)
                    .fill(t.line)
                    .a11y_hidden(),
            );
        }
        sec
    };
    let theme_head = row()
        .w_full()
        .items_center()
        .justify_between()
        .mb(space::S3)
        .child(text("Theme").font(font::HEAD_S).color(t.fg))
        .child(
            Segmented::new(
                "rows-mode",
                "Theme mode",
                &["System", "Dark", "Light"],
                s.scratch.or(MODE, 0),
            )
            .on_select(choose(MODE))
            .build(t),
        );
    // The end labels hang under the track without making the row taller.
    let depth_slider = col()
        .grow(1.0)
        .shrink()
        .child(
            Slider::new("rows-depth", "Depth", depth)
                .track(Track::Depth)
                .value_text(depth_text(depth))
                .on_change(set(DEPTH))
                .build(t),
        )
        .child(
            row()
                .absolute(0.0, 22.0)
                .w_full()
                .justify_between()
                .child(text("Black").font(ui(12.0, 400.0)).color(t.fg_3))
                .child(text("Dim").font(ui(12.0, 400.0)).color(t.fg_3))
                .a11y_hidden(),
        );
    let colours = col()
        .w_full()
        .child(heading("Your colours"))
        .child(
            SettingRow::new("Accent")
                .help("Taken from your server. Pick a colour to override it.")
                .first()
                .build(
                    t,
                    row()
                        .grow(1.0)
                        .shrink()
                        .gap(12.0)
                        .items_center()
                        .child(Well::new(t.accent, "Accent").build(t))
                        .child(text("From server").font(ui(14.0, 500.0)).color(t.fg_2))
                        .child(el().grow(1.0))
                        .child(
                            TextField::new(
                                "rows-hex",
                                "Accent colour",
                                s.scratch.get::<TextEdit>(HEX).unwrap_or(&empty),
                                hex,
                            )
                            .numeric(true)
                            .width(92.0)
                            .build(t),
                        ),
                ),
        )
        .child(
            SettingRow::new("Neutral hue")
                .help("The colour the greys lean towards. Follows the accent.")
                .build(
                    t,
                    slider_ctl(
                        Slider::new("rows-hue", "Neutral hue", hue)
                            .track(Track::Hue)
                            .value_text(hue_text(hue))
                            .on_change(set(HUE))
                            .build(t),
                        value(t, hue_text(hue)),
                    ),
                ),
        )
        .child(
            SettingRow::new("Tint")
                .help("How much of that hue the greys carry.")
                .build(
                    t,
                    slider_ctl(
                        Slider::new("rows-tint", "Tint", tint)
                            .track(Track::Tint)
                            .value_text(tint_text(tint))
                            .on_change(set(TINT))
                            .build(t),
                        value(t, tint_text(tint)),
                    ),
                ),
        )
        .child(
            SettingRow::new("Depth")
                .help("How dark the window background is.")
                .build(t, slider_ctl(depth_slider, value(t, depth_text(depth)))),
        );
    let switches = col()
        .w_full()
        .child(
            SettingRow::new("Tint pages with their artwork")
                .help("Detail pages borrow a colour from the poster.")
                .label_width(None)
                .first()
                .build(
                    t,
                    Switch::new(
                        s.scratch.or(TINT_ART, false),
                        "Tint pages with their artwork",
                    )
                    .build(t)
                    .key("rows-switch-tint")
                    .on_press(toggle(TINT_ART)),
                ),
        )
        .child(
            SettingRow::new("Film grain on backdrops")
                .help("Fine noise over dark scrims. It hides banding in gradients.")
                .label_width(None)
                .build(
                    t,
                    Switch::new(s.scratch.or(GRAIN, true), "Film grain on backdrops")
                        .build(t)
                        .on_press(toggle(GRAIN)),
                ),
        );
    let main = col()
        .w(776.0)
        .pt(20.0)
        .pl(32.0)
        .child(section(
            true,
            col().w_full().child(theme_head).child(swatches(s, t)),
        ))
        .child(section(false, colours))
        .child(section(false, switches));
    let nav = col()
        .w(200.0)
        .pt(20.0)
        .pl(20.0)
        .pr(12.0)
        .pb(20.0)
        .child(nav(s, t, "rows-nav"))
        .child(
            el().absolute(199.0, 0.0)
                .w(1.0)
                .h_full()
                .fill(t.line)
                .a11y_hidden(),
        );
    let window = row()
        .w(1008.0)
        .pb(space::S5)
        .radius(radius::R3)
        .fill(t.bg)
        .border(1.0, t.line_2)
        .clip_rounded(radius::R3)
        .child(nav)
        .child(main);
    kit::specimen(t, "Settings rows", window)
}
