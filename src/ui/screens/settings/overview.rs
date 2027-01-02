//! Server activity and local build information.
use rune::{Color, El, Icon, Tx, col, el, icon, row, text};

use crate::app::{Route, SettingsPane, State};
use crate::backend::dashboard::{Activity, Session, Sessions, Stats};
use crate::i18n::{decimal, tr, trf};
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::{
    art, font, icons,
    kit::{Button, brand, overlay::Toast},
};

fn heading(t: &Theme, name: &str) -> El {
    text(name.to_owned())
        .font(font::HEAD_L)
        .color(t.fg)
        .role("heading")
}

fn rule(t: &Theme) -> El {
    el().w_full().h(1.).fill(t.line).a11y_hidden()
}

pub(super) const RELEASES: &str = "https://github.com/zekurio/lumen/releases";
pub(super) const SOURCE: &str = "https://github.com/zekurio/lumen";

pub(super) fn platform() -> String {
    let os = match std::env::consts::OS {
        "linux" => "Linux",
        "windows" => "Windows",
        "macos" => "macOS",
        other => other,
    };
    format!("{os} ({})", std::env::consts::ARCH)
}

fn copy_info(s: &mut State, tx: &mut Tx) {
    // Support reports don't need the server address, profile or local paths.
    let engine = s.engine.as_deref().unwrap_or("libmpv unavailable");
    tx.copy(format!(
        "{} {}\n{}\n{engine}",
        crate::NAME,
        env!("CARGO_PKG_VERSION"),
        platform()
    ));
    s.toasts.push(Toast::ok(tr("about.copied")), tx);
}

pub(super) fn connected_to(s: &State) -> String {
    match &s.server {
        Some(server) => trf!(
            "about.server_on",
            server = server.name,
            host = server.host(),
        ),
        None => tr("about.no_server").into(),
    }
}

pub(super) fn about(s: &State, t: &Theme, width: f32) -> El {
    let h = 232.;
    let panorama = col()
        .w_full()
        .h(h)
        .clip_rounded(radius::R4)
        .fill(t.ink)
        .child(art::halftone::banner(t, width, h))
        .child(
            col()
                .h_full()
                .pl(space::S6)
                .justify_center()
                .gap(space::S3)
                .child(brand::lockup_on_art(t, 48.))
                .child(
                    text(trf!("about.version", version = env!("CARGO_PKG_VERSION")))
                        .key("settings-about-version")
                        .pl(space::S1)
                        .font(font::num(font::BODY_L))
                        .color(t.on_ink_2),
                ),
        );

    let info = |glyph: &'static Icon, label: &str, value: El| {
        row()
            .w_full()
            .items_center()
            .py(space::S4)
            .gap(space::S3)
            .child(icon(glyph, 21.).color(t.fg_3))
            .child(
                text(label.to_owned())
                    .w(144.)
                    .font(font::SETTING)
                    .color(t.fg),
            )
            .child(value.grow(1.).shrink().min_w(0.))
    };
    let value = |words: String| text(words).font(font::BODY_L).color(t.fg_2).wrap();
    let engine = match &s.engine {
        Ok(engine) => value(engine.clone()),
        Err(error) => value(trf!("about.no_player", error)).color(t.danger),
    };
    let mut body = col()
        .key("settings-about")
        .w_full()
        .child(panorama)
        .child(super::updates::desktop(s, t))
        .child(rule(t).mt(space::S3))
        .child(
            row()
                .w_full()
                .mt(space::S5)
                .mb(space::S2)
                .items_center()
                .justify_between()
                .child(heading(t, tr("about.system")))
                .child(
                    Button::new(tr("about.copy"))
                        .icon(&icons::COPY)
                        .build(t)
                        .key("settings-copy-info")
                        .on_press(copy_info),
                ),
        )
        .child(info(&icons::GRID, tr("about.platform"), value(platform())))
        .child(rule(t))
        .child(info(
            &icons::PLAY_LINE,
            tr("about.player"),
            engine.key("settings-about-engine"),
        ))
        .child(rule(t));
    let server = connected_to(s);
    body = body.child(
        row()
            .w_full()
            .items_center()
            .gap(space::S3)
            .child(
                info(
                    &icons::SERVER,
                    tr("common.server"),
                    value(server).key("settings-about-server"),
                )
                .shrink(),
            )
            .child(
                Button::new(tr("common.server_settings"))
                    .quiet()
                    .build(t)
                    .key("settings-open-server")
                    .on_press(|s: &mut State| super::open_pane(s, SettingsPane::Server)),
            ),
    );
    let link = |label, url: &'static str| {
        Button::new(label)
            .build(t)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                if tx.open_url(url).is_err() {
                    s.toasts.push(Toast::error(tr("about.browser_failed")), tx);
                }
            })
    };
    body.child(rule(t).mt(space::S3)).child(
        row()
            .mt(space::S4)
            .items_center()
            .w_full()
            .gap(space::S2)
            .child(
                text(tr("about.built_with"))
                    .font(font::BODY)
                    .color(t.fg_3)
                    .grow(1.),
            )
            .children(
                s.updates
                    .version()
                    .is_none()
                    .then(|| link(tr("about.release_notes"), RELEASES)),
            )
            .child(link(tr("about.source"), SOURCE)),
    )
}

pub(super) fn storage(bytes: u64) -> String {
    let mut n = bytes as f64;
    for unit in ["B", "KB", "MB", "GB", "TB", "PB"] {
        if n < 1000. {
            return if unit == "B" || n >= 100. {
                format!("{n:.0} {unit}")
            } else {
                format!("{} {unit}", decimal(format_args!("{n:.1}")))
            };
        }
        n /= 1000.;
    }
    format!("{} EB", decimal(format_args!("{n:.1}")))
}

fn metrics(t: &Theme, stats: &Stats) -> El {
    let stat = |glyph: &'static Icon, name: &str, value: String| {
        col()
            .flex_basis(0.)
            .grow(1.)
            .min_w(0.)
            .gap(space::S1)
            .px(space::S4)
            .child(
                row()
                    .items_center()
                    .gap(space::S2)
                    .child(icon(glyph, 15.).color(t.fg_3))
                    .child(text(name.to_owned()).font(font::BODY).color(t.fg_2)),
            )
            .child(
                text(value.clone())
                    .font(font::num(font::HEAD_L))
                    .color(t.fg)
                    .truncate()
                    .help_when_truncated(value),
            )
    };
    let sep = || el().w(1.).h(38.).fill(t.line_2);
    row()
        .key("settings-server-totals")
        .w_full()
        .py(space::S4)
        .items_center()
        .radius(radius::R3)
        .fill(t.surface_1)
        .child(stat(
            &icons::FILM,
            tr("server.films"),
            stats.total_movies.to_string(),
        ))
        .child(sep())
        .child(stat(
            &icons::TV,
            tr("server.series"),
            stats.total_shows.to_string(),
        ))
        .child(sep())
        .child(stat(
            &icons::LAYERS,
            tr("server.files"),
            stats.total_files.to_string(),
        ))
        .child(sep())
        .child(stat(
            &icons::SERVER,
            tr("server.storage"),
            storage(stats.total_storage_bytes),
        ))
}

/// How the server delivered what it played, in the order of [`totals`].
pub(super) fn methods() -> [&'static str; 3] {
    [
        tr("method.direct_play"),
        tr("server.remux"),
        tr("method.transcode"),
    ]
}

/// How often each method was used, and its colour in the chart.
pub(super) fn totals(t: &Theme, activity: &Activity) -> ([u64; 3], [Color; 3]) {
    let mut totals = [0u64; 3];
    for b in &activity.buckets {
        for (total, count) in totals.iter_mut().zip([b.direct, b.remux, b.transcode]) {
            *total += count;
        }
    }
    (totals, [t.info, t.ok, t.warn])
}

fn playback(t: &Theme, activity: &Activity) -> El {
    let (totals, colours) = totals(t, activity);
    let plays = totals.iter().sum::<u64>();
    let panel = col()
        .key("settings-activity")
        .w_full()
        .px(space::S4)
        .py(space::S4)
        .radius(radius::R3)
        .border(1., t.line_2)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(heading(t, tr("server.chart")))
                .child(
                    text(if activity.profiles_active_24h == 1 {
                        tr("server.active_one").to_owned()
                    } else {
                        trf!("server.active", count = activity.profiles_active_24h,)
                    })
                    .font(font::BODY)
                    .color(t.fg_2),
                ),
        );
    if plays == 0 {
        return panel.child(
            text(tr("server.no_playback"))
                .mt(space::S3)
                .font(font::BODY_L)
                .color(t.fg_3),
        );
    }
    let mut legend = row().w_full().mt(space::S2).items_center().gap(space::S4);
    for ((label, count), colour) in methods().into_iter().zip(totals).zip(colours) {
        legend = legend.child(
            row()
                .items_center()
                .gap(6.)
                .child(el().size(8., 8.).radius(radius::R1).fill(colour))
                .child(
                    text(format!("{label}  {count}"))
                        .font(font::num(font::BODY))
                        .color(t.fg_2),
                ),
        );
    }
    panel.child(legend).child(chart(t, activity).mt(space::S4))
}

/// A bar for every hour of the last day.
pub(super) fn chart(t: &Theme, activity: &Activity) -> El {
    let (_, colours) = totals(t, activity);
    let buckets = &activity.buckets;
    let peak = buckets
        .iter()
        .map(|b| b.direct + b.remux + b.transcode)
        .fold(1, u64::max);
    let mut chart = row().w_full().h(86.).gap(5.).items_end();
    for b in buckets {
        let time = &b.hour;
        let mut bar = col()
            .flex_basis(0.)
            .grow(1.)
            .h_full()
            .justify_end()
            .help(trf!(
                "server.chart_hour",
                time,
                direct = b.direct,
                remux = b.remux,
                transcode = b.transcode,
            ))
            .hover_fill(t.surface_2);
        for (count, colour) in [b.direct, b.remux, b.transcode]
            .into_iter()
            .zip(colours)
            .rev()
        {
            if count > 0 {
                bar = bar.child(
                    el().w_full()
                        .h(82. * count as f32 / peak as f32)
                        .fill(colour),
                );
            }
        }
        chart = chart.child(bar.child(el().h(2.).w_full().fill(t.line_2)));
    }
    let mut axis = row().w_full().justify_between().mt(space::S1);
    for label in [
        tr("server.hours_24"),
        tr("server.hours_18"),
        tr("server.hours_12"),
        tr("server.hours_6"),
        tr("server.now"),
    ] {
        let font = if t.tv { font::BODY } else { font::CAPTION };
        axis = axis.child(text(label).font(font).color(t.fg_3));
    }
    col().w_full().child(chart).child(axis)
}

/// The title of a session, with its series and episode number.
pub(super) fn session_name(item: &Session) -> String {
    let mut name = item
        .series_title
        .as_ref()
        .filter(|v| !v.is_empty())
        .unwrap_or(&item.media_title)
        .clone();
    if let (Some(season), Some(episode)) = (item.season_number, item.episode_number) {
        name.push_str(&format!("   S{season:02} E{episode:02}"));
    }
    if name.trim().is_empty() {
        name = tr("server.unknown_title").into();
    }
    name
}

/// How many sessions the server counts but does not list.
pub(super) fn hidden_sessions(live: &Sessions) -> Option<u64> {
    live.count
        .checked_sub(live.items.len() as u64)
        .filter(|n| *n > 0)
}

fn sessions(t: &Theme, live: &Sessions) -> El {
    let mut body = col().w_full().child(
        row()
            .w_full()
            .items_center()
            .gap(space::S2)
            .child(heading(t, tr("server.sessions")))
            .child(
                text(live.count.to_string())
                    .key("settings-live-sessions")
                    .font(font::num(font::HEAD_L))
                    .color(t.accent_text),
            )
            .child(el().grow(1.))
            .child(text(tr("server.updates")).font(font::BODY).color(t.fg_3)),
    );
    if live.count == 0 {
        return body.child(
            text(tr("server.idle"))
                .mt(space::S2)
                .font(font::BODY_L)
                .color(t.fg_3),
        );
    }
    for item in &live.items {
        let (glyph, status, colour) = if item.is_paused {
            (&icons::PAUSE, tr("server.paused"), t.fg_3)
        } else {
            (&icons::PLAY, tr("server.playing"), t.accent_text)
        };
        let name = session_name(item);
        body = body.child(
            row()
                .w_full()
                .gap(space::S3)
                .items_center()
                .mt(space::S3)
                .child(icon(glyph, 15.).color(colour))
                .child(
                    text(name.clone())
                        .font(font::SETTING)
                        .color(t.fg)
                        .grow(1.)
                        .min_w(0.)
                        .shrink()
                        .truncate()
                        .help_when_truncated(name),
                )
                .child(text(status).font(font::BODY).color(colour)),
        );
    }
    if let Some(extra) = hidden_sessions(live) {
        body = body.child(
            text(trf!("server.and_more", count = extra))
                .mt(space::S2)
                .font(font::BODY)
                .color(t.fg_3),
        );
    }
    body
}

pub(super) fn server(s: &State, t: &Theme) -> El {
    let mut body = col().key("settings-pane-server").w_full().gap(space::S5);
    let Some(server) = &s.server else {
        return body.child(
            row().child(
                Button::new(tr("server.connect"))
                    .primary()
                    .build(t)
                    .key("settings-connect")
                    .on_press(|s: &mut State| s.go(Route::SignIn)),
            ),
        );
    };
    let data = &s.online.dashboard;
    let profile = s.catalog.profile();
    let primary = profile.is_some_and(|p| p.is_primary && !p.is_child);
    let address = &server.url;
    let mut header = row()
        .w_full()
        .items_center()
        .gap(space::S3)
        .child(
            el().size(46., 46.)
                .radius(radius::R3)
                .fill(t.accent_tint)
                .center()
                .child(icon(&icons::SERVER, 24.).color(t.accent_text)),
        )
        .child(
            col()
                .grow(1.)
                .shrink()
                .min_w(0.)
                .child(
                    text(server.name.clone())
                        .role("heading")
                        .font(font::HEAD_L)
                        .color(t.fg)
                        .truncate()
                        .help_when_truncated(server.name.clone()),
                )
                .child(
                    text(address.to_owned())
                        .font(font::BODY)
                        .color(t.fg_3)
                        .truncate()
                        .help_when_truncated(address.to_owned()),
                ),
        );
    if primary
        && s.client.is_some()
        && (data.stats.is_some()
            || data.sessions.is_some()
            || data.activity.is_some()
            || data.incomplete
            || s.online.refreshing_dashboard)
    {
        let label = if s.online.refreshing_dashboard {
            tr("server.refreshing")
        } else {
            tr("server.refresh")
        };
        header = header.child(
            Button::new(label)
                .icon(&icons::REFRESH)
                .quiet()
                .disabled(s.online.refreshing_dashboard)
                .build(t)
                .key("settings-server-refresh")
                .on_press(|s: &mut State| s.online.next_activity = 0.),
        );
    }
    body = body.child(
        header.child(
            Button::new(tr("common.change_server"))
                .build(t)
                .key("settings-change-server")
                .on_press(|s: &mut State| {
                    s.leave_server();
                    s.go(Route::SignIn);
                }),
        ),
    );
    if primary {
        if let Some(stats) = &data.stats {
            body = body.child(metrics(t, stats));
        }
        if let Some(activity) = &data.activity {
            body = body.child(playback(t, activity));
        }
        if let Some(live) = &data.sessions {
            body = body.child(sessions(t, live));
        }
        if data.incomplete {
            body = body.child(
                text(tr("server.partial"))
                    .font(font::BODY)
                    .color(t.warn)
                    .wrap(),
            );
        }
    }
    if let Some(profile) = profile {
        body = body.child(rule(t)).child(
            row()
                .w_full()
                .items_center()
                .gap(space::S3)
                .child(s.avatar(profile).build(t))
                .child(
                    col()
                        .grow(1.)
                        .shrink()
                        .min_w(0.)
                        .child(
                            text(profile.name.clone())
                                .font(font::SETTING)
                                .color(t.fg)
                                .truncate(),
                        )
                        .child(
                            text(tr("server.sign_out_help"))
                                .font(font::BODY)
                                .color(t.fg_3),
                        ),
                )
                .child(
                    Button::new(tr("common.sign_out"))
                        .danger()
                        .icon(&icons::SIGN_OUT)
                        .build(t)
                        .key("settings-sign-out")
                        .on_press(State::sign_out),
                ),
        );
    }
    body
}
