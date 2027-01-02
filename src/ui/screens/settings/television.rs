//! Settings on a television. The list of panes stays on the left and the pane beside it is one
//! list of lines. A line is the whole control: it switches, or opens a sheet with its choices.

use rune::{Cx, El, Key, KeyEvent, ScrollSpec, Tx, col, el, row};

use super::{NAV, PANES, index_of, menus, open_pane, other, overview, pane_of, updates};
use crate::app::updates::{Action, act};
use crate::app::{Route, SettingsPane, State};
use crate::i18n::{later, tr, trf};
use crate::player::Preferences;
use crate::theme::{
    Mode, Theme,
    tok::{radius, size, space},
};
use crate::ui::icons;
use crate::ui::kit::controls::{Prompt, ThemeSwatch};
use crate::ui::kit::overlay::{Entry, Item, Menu, menu};
use crate::ui::kit::tv::{self, Line};
use crate::ui::shell::{self, Page};
use other::List;

const NAVIGATION: &str = "settings-navigation";
const NAV_WIDTH: f32 = 272.;
/// Lines hold their words further in, so they start before the page's name does.
const EDGE: f32 = size::MARGIN_TV - space::S4;
/// How much of a line its value may take.
const VALUE: f32 = 300.;
const THEME: &str = "settings-theme";
const LEAVE_SERVER: &str = "settings-leave-server";

fn scroll_key(pane: SettingsPane) -> String {
    format!("settings-scroll-{pane:?}")
}

fn nav_key(pane: SettingsPane) -> String {
    format!("settings-nav-{}", index_of(pane))
}

pub(super) fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let pane = pane_of(s);
    let mut build = Build {
        s,
        t,
        layers: Vec::new(),
        list: tv::list(&format!("settings-pane-{pane:?}").to_lowercase()).focus_group_memory(true),
    };
    match pane {
        SettingsPane::Appearance => build.appearance(),
        SettingsPane::Playback => build.playback(),
        SettingsPane::Subtitles => build.subtitles(),
        SettingsPane::Audio => build.audio(),
        SettingsPane::Profiles => build.profiles(),
        SettingsPane::Server => build.server(),
        SettingsPane::Shortcuts => build.buttons(),
        SettingsPane::About => build.about(),
    }
    let Build { layers, list, .. } = build;

    let page = scroller(&scroll_key(pane), list.pr(EDGE))
        .grow(1.)
        .shrink()
        .min_w(0.)
        .pl(space::S4)
        // The list beside it has the panes, so Left means back to it and not to whatever pane
        // happens to be level with the line.
        .on_key(move |_: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            let back = matches!(ev.key, Key::Left | Key::Escape | Key::BrowserBack);
            if back {
                tx.focus(nav_key(pane), true);
            }
            back
        });
    let body = col()
        .key("settings")
        .w_full()
        .min_h(0.)
        .child(
            row()
                .pl(size::MARGIN_TV)
                .pt(tv::TOP)
                .pb(space::S4)
                .min_h(tv::TOP + tv::HEAD + space::S4)
                .items_center()
                .child(tv::page_title(t, tr("common.settings"))),
        )
        .child(
            row()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .child(navigation(t, pane))
                .child(page),
        );
    shell::page(s, t, cx, Page::new(body).own_scroll().overlays(layers))
}

fn scroller(key: &str, list: El) -> El {
    col()
        .key(key.to_owned())
        .h_full()
        .scroll(ScrollSpec::default())
        .scroll_margin(space::S7)
        .scroll_edge_fade(space::S5)
        .child(list.pb(space::S7))
}

fn navigation(t: &Theme, pane: SettingsPane) -> El {
    let mut list = tv::list("settings-nav")
        .role("navigation")
        .label(tr("common.settings"))
        // The current pane follows focus, so its tint must move with the highlight.
        .motion(rune::Spring::NONE)
        .focus_group_active(nav_key(pane))
        .focus_follows();
    for (to, &(glyph, label)) in PANES.into_iter().zip(NAV) {
        // Nobody presses a letter on a remote, so this pane shows its buttons instead.
        let label = match to {
            SettingsPane::Shortcuts => tr("settings.controls"),
            _ => tr(label),
        };
        list = list.child(
            Line::new(label)
                .icon(glyph)
                .current(to == pane)
                .build(t)
                .key(nav_key(to))
                .role("link")
                .on_press(move |s: &mut State| {
                    if pane_of(s) != to {
                        open_pane(s, to);
                    }
                }),
        );
    }
    scroller(NAVIGATION, list)
        .w(NAV_WIDTH)
        .pl(EDGE)
        .pr(space::S4)
        .on_key_preview(move |_: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            let enters = matches!(ev.key, Key::Right | Key::Enter);
            if enters {
                tx.focus_next_in(scroll_key(pane), true);
            }
            enters
        })
}

struct Build<'a> {
    s: &'a State,
    t: &'a Theme,
    layers: Vec<El>,
    list: El,
}

impl Build<'_> {
    fn add(&mut self, line: El) {
        self.list = std::mem::replace(&mut self.list, el()).child(line);
    }

    fn heading(&mut self, words: &str) {
        self.add(tv::heading(self.t, words));
    }

    /// A line that only says something. The remote stops on it, which is how it scrolls into
    /// view.
    fn says(&mut self, key: &str, line: Line) {
        self.add(line.value_width(VALUE).build(self.t).key(key.to_owned()));
    }

    /// A setting with a sheet of choices. `pick` gets the index of the chosen one.
    fn choice(
        &mut self,
        key: &str,
        label: &str,
        help: Option<&str>,
        choices: Vec<(String, bool)>,
        pick: impl Fn(&mut State, usize, &mut Tx) + 'static,
    ) {
        let (line, sheet) = tv::choice(
            self.t,
            &self.s.menus,
            menus,
            tv::Choice {
                key,
                label,
                help,
                options: &choices,
                value_width: VALUE,
            },
            pick,
        );
        self.layers.extend(sheet);
        self.add(line);
    }

    fn preference(&mut self, list: List) {
        let (key, label, help) = list.words();
        let options = list.options(self.s);
        let mut prefs = self.s.connection.playback.clone();
        let value = list.value(&mut prefs);
        let choices = options
            .iter()
            .map(|(id, name)| (name.clone(), id == value))
            .collect();
        self.choice(key, label, help, choices, move |s, i, _| {
            if let Some((id, _)) = options.get(i) {
                list.value(&mut s.connection.playback).clone_from(id);
                s.connection.save();
            }
        });
    }

    fn switch(
        &mut self,
        key: &str,
        label: &str,
        help: Option<&str>,
        on: bool,
        flip: impl Fn(&mut State, &mut Tx) + 'static,
    ) {
        self.add(
            Line::new(label)
                .detail(help)
                .switch(on)
                .build(self.t)
                .key(key.to_owned())
                .role("switch")
                .checked(on)
                .on_press(move |s: &mut State, tx: &mut Tx| flip(s, tx)),
        );
    }

    fn preference_switch(
        &mut self,
        key: &str,
        label: &str,
        help: Option<&str>,
        field: fn(&mut Preferences) -> &mut bool,
    ) {
        let on = *field(&mut self.s.connection.playback.clone());
        self.switch(key, label, help, on, move |s, _| {
            let field = field(&mut s.connection.playback);
            *field = !*field;
            s.connection.save();
        });
    }

    /// The seeds, the wells and the theme files are left to the desk. What is here can be judged
    /// from the sofa.
    fn appearance(&mut self) {
        let s = self.s;
        self.theme();
        let modes = [
            (Mode::System, tr("common.system")),
            (Mode::Dark, tr("common.dark")),
            (Mode::Light, tr("common.light")),
        ];
        self.choice(
            "settings-mode",
            tr("settings.brightness"),
            None,
            modes
                .map(|(mode, name)| (name.to_owned(), mode == s.appearance.mode))
                .into(),
            move |s, i, _| s.appearance.mode = modes[i].0,
        );
        let languages: Vec<_> = std::iter::once(("", tr("common.system")))
            .chain(crate::i18n::languages())
            .collect();
        let known = languages.iter().any(|(c, _)| *c == s.connection.language);
        self.choice(
            "settings-language",
            tr("common.language"),
            None,
            languages
                .iter()
                .map(|&(code, name)| {
                    let on = code == s.connection.language || (!known && code.is_empty());
                    (name.to_owned(), on)
                })
                .collect(),
            move |s, i, _| {
                s.connection.set_language(languages[i].0);
                // Pages keep some names they loaded, such as Watchlist.
                s.online.refresh();
            },
        );
        self.switch(
            "settings-switch-artwork",
            tr("appearance.artwork"),
            None,
            s.appearance.tint_with_artwork,
            |s, _| s.appearance.tint_with_artwork = !s.appearance.tint_with_artwork,
        );
        self.switch(
            "settings-switch-grain",
            tr("appearance.grain"),
            Some(tr("appearance.grain_help")),
            s.appearance.grain,
            |s, _| s.appearance.grain = !s.appearance.grain,
        );
        let full = s.fullscreen.get();
        self.switch(
            "settings-fullscreen",
            tr("common.fullscreen"),
            None,
            full,
            move |_, tx| tx.set_full_screen(!full),
        );
        // Last, so that pressing OK twice on the way in does not leave the room without a
        // remote.
        self.switch(
            "settings-tv",
            tr("settings.tv"),
            Some(tr("settings.tv_leave_help")),
            true,
            State::toggle_tv,
        );
    }

    /// The themes show their colours, because their names say little about them.
    fn theme(&mut self) {
        let (s, t) = (self.s, self.t);
        let anchor = "settings-theme-trigger";
        let palettes = super::appearance::palettes(s);
        let current = palettes.iter().find(|p| p.on);
        let name = current.map_or("", |p| p.name.as_str());
        let line = Line::new(tr("settings.theme"))
            .value(name)
            .value_width(VALUE)
            .more();
        self.add(
            menu::trigger(line.build(t), THEME, s.menus.is(THEME))
                .key(anchor)
                .on_press(|s: &mut State| s.menus.show(THEME, &[])),
        );
        if !s.menus.is(THEME) {
            return;
        }
        let mut list = tv::list("settings-theme-list").role("menu");
        for (i, palette) in palettes.into_iter().enumerate() {
            let swatch = ThemeSwatch::new(&palette.name, &palette.preview).size(28.);
            let mut line = Line::new(&palette.name)
                .detail(palette.detail.as_deref())
                .picture(swatch.disc(t))
                .checked(palette.on)
                .build(t)
                .key(menu::item_key(THEME, &i.to_string()))
                .role("menuitemradio")
                .checked(palette.on);
            if palette.on {
                line = line.autofocus();
            }
            list = list.child(line.on_press(move |s: &mut State| {
                s.menus.close();
                palette.pick(s);
            }));
        }
        self.layers.push(tv::sheet(
            t,
            tv::Sheet {
                key: &menu::surface_key(THEME),
                title: tr("settings.theme"),
                detail: None,
                return_to: anchor,
            },
            list,
            |s: &mut State| s.menus.close(),
        ));
    }

    fn playback(&mut self) {
        self.preference(List::Quality);
        self.skip(false);
        self.skip(true);
        self.preference_switch("settings-autoplay", tr("settings.autoplay"), None, |p| {
            &mut p.next_episode
        });
        self.preference_switch(
            "settings-skip",
            tr("settings.skip_intros"),
            Some(tr("settings.skip_intros_help")),
            |p| &mut p.skip_intro,
        );
    }

    fn skip(&mut self, forward: bool) {
        fn field(p: &mut Preferences, forward: bool) -> &mut u8 {
            if forward {
                &mut p.skip_forward
            } else {
                &mut p.skip_back
            }
        }
        let (key, label) = if forward {
            ("settings-forward", tr("shortcuts.skip_forward"))
        } else {
            ("settings-back", tr("shortcuts.skip_back"))
        };
        let seconds = *field(&mut self.s.connection.playback.clone(), forward);
        let choices = other::STEPS
            .map(|step| (trf!("settings.seconds", count = step), step == seconds))
            .into();
        self.choice(key, label, None, choices, move |s, i, _| {
            *field(&mut s.connection.playback, forward) = other::STEPS[i];
            s.connection.save();
        });
    }

    fn subtitles(&mut self) {
        self.preference(List::Subtitles);
        let scale = self.s.connection.playback.subtitle_scale;
        let choices = other::SCALES
            .map(|v| (format!("{:.0}%", v * 100.), v == scale))
            .into();
        self.choice(
            "settings-size",
            tr("settings.text_size"),
            Some(tr("settings.text_size_help")),
            choices,
            |s, i, _| {
                s.connection.playback.subtitle_scale = other::SCALES[i];
                s.connection.save();
            },
        );
        self.preference(List::Font);
        self.preference(List::Color);
        self.preference(List::Edge);
    }

    fn audio(&mut self) {
        self.preference(List::Audio);
        self.preference(List::Output);
    }

    fn profiles(&mut self) {
        let s = self.s;
        if s.catalog.profiles().is_empty() {
            let line = Line::new(tr("common.sign_in"))
                .detail(tr("settings.profiles_signed_out"))
                .icon(&icons::USER)
                .more();
            self.add(
                line.build(self.t)
                    .key("settings-sign-in")
                    .on_press(|s: &mut State| s.go(Route::SignIn)),
            );
            return;
        }
        for profile in s.catalog.profiles() {
            let id = profile.id.clone();
            let current = s.catalog.profile().is_some_and(|p| p.id == id);
            let line = Line::new(&profile.name)
                .picture(s.avatar(profile).build(self.t))
                .detail(if current {
                    Some(tr("settings.current_profile"))
                } else {
                    profile.has_pin.then(|| tr("settings.locked"))
                })
                .checked(current);
            self.add(
                line.build(self.t)
                    .key(format!("settings-profile-{id}"))
                    .role("button")
                    .on_press(move |s: &mut State| {
                        if s.catalog.profile().is_none_or(|p| p.id != id) {
                            crate::ui::screens::signin::select(s, &id);
                        }
                    }),
            );
        }
    }

    fn server(&mut self) {
        let (s, t) = (self.s, self.t);
        let Some(server) = &s.server else {
            self.add(
                Line::new(tr("server.connect"))
                    .icon(&icons::SERVER)
                    .more()
                    .build(t)
                    .key("settings-connect")
                    .on_press(|s: &mut State| s.go(Route::SignIn)),
            );
            return;
        };
        self.says(
            "settings-server-address",
            Line::new(&server.name)
                .detail(server.url.as_str())
                .icon(&icons::SERVER),
        );
        if let Some(profile) = s.catalog.profile() {
            self.add(
                Line::new(tr("common.sign_out"))
                    .value(profile.name.as_str())
                    .icon(&icons::SIGN_OUT)
                    .more()
                    .build(t)
                    .key("settings-sign-out")
                    .on_press(|s: &mut State| shell::sign_out(s, "settings-sign-out")),
            );
        }
        self.add(
            Line::new(tr("common.change_server"))
                .icon(&icons::GLOBE)
                .more()
                .build(t)
                .key("settings-change-server")
                .on_press(|s: &mut State| s.menus.show(LEAVE_SERVER, &leave_entries())),
        );
        self.layers.extend(
            Menu::new(LEAVE_SERVER, "settings-change-server", &leave_entries())
                .subject(tr("settings.leave_question"))
                .label(tr("settings.leave_help"))
                .build(t, &s.menus, menus, |s: &mut State, id: &str, _: &mut Tx| {
                    if id == "leave" {
                        s.leave_server();
                        s.go(Route::SignIn);
                    }
                }),
        );
        if s.catalog
            .profile()
            .is_some_and(|p| p.is_primary && !p.is_child)
        {
            self.dashboard();
        }
    }

    fn dashboard(&mut self) {
        let t = self.t;
        let data = &self.s.online.dashboard;
        if let Some(stats) = &data.stats {
            self.heading(tr("common.library"));
            for (key, glyph, label, value) in [
                (
                    "films",
                    &icons::FILM,
                    tr("server.films"),
                    stats.total_movies.to_string(),
                ),
                (
                    "series",
                    &icons::TV,
                    tr("server.series"),
                    stats.total_shows.to_string(),
                ),
                (
                    "files",
                    &icons::LAYERS,
                    tr("server.files"),
                    stats.total_files.to_string(),
                ),
                (
                    "storage",
                    &icons::SERVER,
                    tr("server.storage"),
                    overview::storage(stats.total_storage_bytes),
                ),
            ] {
                self.says(
                    &format!("settings-server-{key}"),
                    Line::new(label).value(value.as_str()).icon(glyph),
                );
            }
        }
        if let Some(activity) = &data.activity {
            self.heading(tr("server.chart"));
            let (totals, colours) = overview::totals(t, activity);
            if totals.iter().sum::<u64>() == 0 {
                self.says(
                    "settings-server-quiet",
                    Line::new(tr("server.no_playback")).icon(&icons::CLOCK),
                );
            } else {
                self.add(
                    overview::chart(t, activity)
                        .px(space::S4)
                        .pt(space::S2)
                        .pb(space::S4),
                );
                for (i, ((label, count), colour)) in overview::methods()
                    .into_iter()
                    .zip(totals)
                    .zip(colours)
                    .enumerate()
                {
                    let patch = el().size(14., 14.).radius(radius::R1).fill(colour);
                    self.says(
                        &format!("settings-server-method-{i}"),
                        Line::new(label)
                            .value(count.to_string().as_str())
                            .picture(col().size(22., 22.).center().child(patch)),
                    );
                }
            }
            self.says(
                "settings-server-active",
                Line::new(tr("settings.active_profiles"))
                    .value(activity.profiles_active_24h.to_string().as_str())
                    .icon(&icons::USERS),
            );
        }
        if let Some(live) = &data.sessions {
            self.heading(tr("server.sessions"));
            if live.count == 0 {
                self.says(
                    "settings-server-idle",
                    Line::new(tr("server.idle")).icon(&icons::PAUSE),
                );
            }
            for (i, item) in live.items.iter().enumerate() {
                let (glyph, status) = if item.is_paused {
                    (&icons::PAUSE, tr("server.paused"))
                } else {
                    (&icons::PLAY, tr("server.playing"))
                };
                self.says(
                    &format!("settings-server-session-{i}"),
                    Line::new(&overview::session_name(item))
                        .value(status)
                        .icon(glyph),
                );
            }
            if let Some(extra) = overview::hidden_sessions(live) {
                self.says(
                    "settings-server-more",
                    Line::new(&trf!("server.and_more", count = extra)).slot(true),
                );
            }
        }
        if data.incomplete {
            self.add(
                Line::new(tr("server.refresh"))
                    .detail(tr("server.partial"))
                    .icon(&icons::REFRESH)
                    .build(t)
                    .key("settings-server-refresh")
                    .on_press(|s: &mut State| s.online.next_activity = 0.),
            );
        }
    }

    /// What every button of a remote and of a controller does. `controller::key` decides it.
    fn buttons(&mut self) {
        for (heading, id, buttons) in [
            (tr("remote.remote"), "remote", REMOTE),
            (tr("remote.controller"), "pad", PAD),
            (tr("shortcuts.watching"), "watching", WATCHING),
        ] {
            self.heading(heading);
            for (i, button) in buttons.iter().enumerate() {
                let cap = row().w(size::CONTROL_XL * 2. + space::S2).center().child(
                    button
                        .prompt
                        .build(self.t)
                        .key(format!("settings-{id}-{i}-prompt")),
                );
                let watching = button
                    .watching
                    .map(|does| trf!("remote.watching", action = tr(does)));
                let typing = button
                    .typing
                    .map(|does| trf!("remote.typing", action = tr(does)));
                let detail = [watching, typing]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("  ·  ");
                let action = tr(button.does);
                let spoken = [button.prompt.name(), action, &detail]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                self.add(
                    Line::new(action)
                        .detail(Some(detail.as_str()).filter(|d| !d.is_empty()))
                        .picture(cap)
                        .build(self.t)
                        .label(spoken)
                        .key(format!("settings-{id}-{i}")),
                );
            }
        }
    }

    fn updates(&mut self) {
        let s = self.s;
        self.heading(tr("updates.title"));
        if !s.updates.enabled() {
            self.says("settings-updates-status", Line::new(tr("updates.disabled")));
            return;
        }

        // Keep the focus stop while a check or download is in progress.
        let summary = updates::summary(s);
        let mut line = Line::new(&summary.message)
            .detail(summary.checked.as_deref())
            .danger(summary.failed);
        if summary.can_check {
            line = line.value(tr("updates.check")).value_width(VALUE);
        }
        let mut status = line.build(self.t).key("settings-updates-status");
        if summary.can_check {
            status = status.on_press(|s: &mut State, tx: &mut Tx| act(s, tx, Action::Check));
        }
        self.add(status);
        if s.updates.managed() {
            self.says("settings-updates-managed", Line::new(tr("updates.managed")));
        }
        for (key, label, action) in updates::actions(s) {
            self.add(
                Line::new(&label)
                    .danger(s.updates.downgrade() && !matches!(action, Action::Notes))
                    .build(self.t)
                    .key(key)
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        if !matches!(action, Action::Notes) {
                            tx.focus("settings-updates-status", true);
                        }
                        act(s, tx, action);
                    }),
            );
        }
        let choices = updates::CHANNELS
            .into_iter()
            .zip(updates::names())
            .map(|(channel, name)| (name.to_owned(), s.updates.channel() == channel))
            .collect();
        self.choice(
            "settings-updates-channel",
            tr("updates.channel"),
            Some(tr("updates.channel_help")),
            choices,
            updates::select,
        );
        for toggle in updates::toggles(s) {
            self.switch(
                toggle.key,
                &toggle.label,
                Some(toggle.help),
                toggle.on,
                move |s, tx| {
                    // Leaving an RC removes its switch until the next check finishes.
                    if matches!(toggle.action, Action::LeaveRc) {
                        tx.focus("settings-updates-channel-trigger", true);
                    }
                    act(s, tx, toggle.action);
                },
            );
        }
    }

    fn about(&mut self) {
        let s = self.s;
        self.says(
            "settings-about-version",
            Line::new(crate::NAME)
                .value(trf!("about.version", version = env!("CARGO_PKG_VERSION")).as_str())
                .icon(&icons::INFO),
        );
        self.updates();
        self.heading(tr("about.system"));
        let platform = overview::platform();
        self.says(
            "settings-about-platform",
            Line::new(tr("about.platform"))
                .value(platform.as_str())
                .icon(&icons::GRID),
        );
        let engine = match &s.engine {
            Ok(engine) => engine.clone(),
            Err(error) => trf!("about.no_player", error),
        };
        self.says(
            "settings-about-engine",
            Line::new(tr("about.player"))
                .detail(engine.as_str())
                .icon(&icons::PLAY_LINE),
        );
        self.says(
            "settings-about-server",
            Line::new(tr("common.server"))
                .detail(overview::connected_to(s).as_str())
                .icon(&icons::SERVER),
        );
        if s.updates.version().is_none() {
            self.says(
                "settings-about-releases",
                Line::new(tr("about.release_notes"))
                    .detail(overview::RELEASES.trim_start_matches("https://"))
                    .icon(&icons::LIST),
            );
        }
        self.says(
            "settings-about-source",
            Line::new(tr("about.source"))
                .detail(overview::SOURCE.trim_start_matches("https://"))
                .icon(&icons::GLOBE),
        );
    }
}

fn leave_entries() -> Vec<Entry> {
    vec![
        Item::new("stay", tr("header.stay")).into(),
        Item::new("leave", tr("common.change_server"))
            .icon(&icons::GLOBE)
            .danger()
            .into(),
    ]
}

struct Button {
    prompt: Prompt,
    does: &'static str,
    watching: Option<&'static str>,
    typing: Option<&'static str>,
}

const fn button(prompt: Prompt, does: &'static str) -> Button {
    Button {
        prompt,
        does,
        watching: None,
        typing: None,
    }
}

impl Button {
    const fn watching(mut self, does: &'static str) -> Self {
        self.watching = Some(does);
        self
    }

    const fn typing(mut self, does: &'static str) -> Self {
        self.typing = Some(does);
        self
    }
}

const PLAY_PAUSE: &str = later("shortcuts.play_pause");
const SKIP: &str = later("shortcuts.skip");

const REMOTE: &[Button] = &[
    button(Prompt::Ring, later("remote.move")),
    button(Prompt::Ok, later("remote.select")).watching(PLAY_PAUSE),
    button(Prompt::Back, later("remote.close")),
    button(Prompt::Menu, later("remote.actions")),
    button(Prompt::Media, later("remote.media_help")),
];

const PAD: &[Button] = &[
    button(Prompt::PadAndStick, later("remote.move")),
    button(Prompt::Face("A"), later("remote.select"))
        .watching(PLAY_PAUSE)
        .typing(later("remote.keyboard")),
    button(Prompt::Face("B"), later("remote.close")),
    button(Prompt::Face("X"), later("remote.actions"))
        .watching(PLAY_PAUSE)
        .typing(later("remote.delete")),
    button(Prompt::Face("Y"), later("common.search")).watching(later("common.subtitles")),
    button(Prompt::Bumpers, later("remote.groups")).watching(SKIP),
    button(Prompt::Start, later("remote.sidebar"))
        .watching(PLAY_PAUSE)
        .typing(later("remote.done")),
    button(Prompt::View, later("common.fullscreen")),
];

const WATCHING: &[Button] = &[
    button(Prompt::Left, later("shortcuts.skip_back")),
    button(Prompt::Right, later("shortcuts.skip_forward")),
    button(Prompt::UpDown, later("remote.show_controls")),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{controller::key, keys};
    use gilrs::Button as Pad;
    use rune::MediaKey;

    /// The pane says what `controller::key` does. When this fails, the pane needs new words.
    #[test]
    fn the_pad_does_what_the_pane_says() {
        let name = |does: &str| PAD.iter().find(|b| b.does == does).map(|b| b.prompt.name());
        let browsing = |button| key(button, false, false, false).map(|k| k.key.clone());
        let watching = |button| key(button, false, true, false).map(|k| k.key.clone());
        let typing = |button| key(button, false, false, true).map(|k| k.key.clone());
        let play = Some(Key::Media(MediaKey::PlayPause));

        assert_eq!(name("remote.select"), Some("A"));
        assert_eq!(browsing(Pad::South), Some(Key::Enter));
        assert_eq!(watching(Pad::South), Some(Key::Enter));
        assert_eq!(typing(Pad::South), Some(keys::PAD_KEYBOARD));
        assert_eq!(name("remote.close"), Some("B"));
        assert_eq!(browsing(Pad::East), Some(Key::Escape));
        assert_eq!(name("remote.actions"), Some("X"));
        assert_eq!(browsing(Pad::West), Some(Key::ContextMenu));
        assert_eq!(watching(Pad::West), play);
        assert_eq!(typing(Pad::West), Some(Key::Backspace));
        assert_eq!(name("common.search"), Some("Y"));
        assert_eq!(browsing(Pad::North), Some(keys::PAD_SEARCH));
        assert_eq!(watching(Pad::North), Some(keys::PAD_SUBTITLES));
        assert_eq!(name("remote.groups"), Some("LB, RB"));
        assert_eq!(browsing(Pad::RightTrigger), Some(Key::Tab));
        assert_eq!(
            watching(Pad::RightTrigger),
            Some(Key::Media(MediaKey::FastForward))
        );
        assert_eq!(name("remote.sidebar"), Some("Start"));
        assert_eq!(browsing(Pad::Start), Some(keys::PAD_SIDEBAR));
        assert_eq!(watching(Pad::Start), play);
        assert_eq!(typing(Pad::Start), Some(Key::Enter));
        assert_eq!(name("common.fullscreen"), Some("View"));
        assert_eq!(browsing(Pad::Select), Some(Key::Function(11)));
    }
}
