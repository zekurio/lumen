//! Server activity and local build information.
use rune::{El, Icon, SurfaceFit, Tx, col, el, icon, row, text};

use crate::app::{Route, SettingsPane, State};
use crate::backend::dashboard::{Activity, Sessions, Stats};
use crate::i18n::{decimal, tr, trc, trf};
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::{
    font, icons,
    kit::{Button, brand, controls::Avatar, overlay::Toast},
    screens::start,
};

fn heading(t: &Theme, name: &str) -> El {
    text(name.to_owned())
        .font(font::HEAD_M)
        .color(t.fg)
        .role("heading")
}

fn rule(t: &Theme) -> El {
    el().w_full().h(1.).fill(t.line).a11y_hidden()
}

fn platform() -> String {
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
    s.toasts.push(Toast::ok(tr("System info copied.")), tx);
}

pub(super) fn about(s: &State, t: &Theme, width: f32) -> El {
    let h = 232.;
    let art_width = h / start::HEIGHT_PER_WIDTH;
    let panorama = col()
        .w_full()
        .h(h)
        .clip_rounded(radius::R4)
        .fill(t.ink)
        .child(
            el().absolute(width - art_width, 0.)
                .size(art_width, h)
                .pixels_fit(start::seascape(), SurfaceFit::Fill)
                .mask_fade_x(0.42, 0.)
                .a11y_hidden(),
        )
        .child(
            col()
                .h_full()
                .pl(space::S6)
                .justify_center()
                .gap(space::S3)
                .child(brand::lockup_on_art(t, 48.))
                .child(
                    text(trf!(
                        "Version {version}",
                        version = env!("CARGO_PKG_VERSION")
                    ))
                    .key("settings-about-version")
                    .pl(space::S1)
                    .font(font::num(font::BODY))
                    .color(t.on_ink_2),
                ),
        );

    let info = |glyph: &'static Icon, label: &str, value: El| {
        row()
            .w_full()
            .items_center()
            .py(space::S3)
            .gap(space::S3)
            .child(icon(glyph, 17.).color(t.fg_3))
            .child(
                text(label.to_owned())
                    .w(122.)
                    .font(font::STRONG)
                    .color(t.fg),
            )
            .child(value.grow(1.).shrink().min_w(0.))
    };
    let value = |words: String| text(words).font(font::BODY).color(t.fg_2).wrap();
    let engine = match &s.engine {
        Ok(engine) => value(engine.clone()),
        Err(error) => value(trf!(
            "Playback unavailable. Install mpv and restart Lumen. {error}",
            error
        ))
        .color(t.danger),
    };
    let mut body = col()
        .key("settings-about")
        .w_full()
        .child(panorama)
        .child(
            row()
                .w_full()
                .mt(space::S5)
                .mb(space::S2)
                .items_center()
                .justify_between()
                .child(heading(t, tr("System info")))
                .child(
                    Button::new(tr("Copy info"))
                        .sm()
                        .icon(&icons::COPY)
                        .build(t)
                        .key("settings-copy-info")
                        .on_press(copy_info),
                ),
        )
        .child(info(&icons::GRID, tr("Platform"), value(platform())))
        .child(rule(t))
        .child(info(
            &icons::PLAY_LINE,
            tr("Player engine"),
            engine.key("settings-about-engine"),
        ))
        .child(rule(t));
    let server = match &s.server {
        Some(server) => trf!(
            "{server} on {host}",
            server = server.name,
            host = server.host(),
        ),
        None => tr("No server connected").into(),
    };
    body = body.child(
        row()
            .w_full()
            .items_center()
            .gap(space::S3)
            .child(
                info(
                    &icons::SERVER,
                    tr("Server"),
                    value(server).key("settings-about-server"),
                )
                .shrink(),
            )
            .child(
                Button::new(tr("Server settings"))
                    .sm()
                    .quiet()
                    .build(t)
                    .key("settings-open-server")
                    .on_press(|s: &mut State| super::open_pane(s, SettingsPane::Server)),
            ),
    );
    if s.is_demo() {
        body = body.child(
            text(tr("This window uses sample data."))
                .key("settings-about-demo")
                .font(font::SMALL)
                .color(t.fg_3),
        );
    }
    let link = |label, url: &'static str| {
        Button::new(label)
            .sm()
            .build(t)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                if tx.open_url(url).is_err() {
                    s.toasts
                        .push(Toast::error(tr("Could not open your browser.")), tx);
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
                text(tr("Built with Rune and libmpv"))
                    .font(font::SMALL)
                    .color(t.fg_3)
                    .grow(1.),
            )
            .child(link(
                tr("Release notes"),
                "https://github.com/zekurio/lumen/releases",
            ))
            .child(link(tr("Source code"), "https://github.com/zekurio/lumen")),
    )
}

fn storage(bytes: u64) -> String {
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
                    .child(text(name.to_owned()).font(font::SMALL).color(t.fg_2)),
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
            tr("Films"),
            stats.total_movies.to_string(),
        ))
        .child(sep())
        .child(stat(
            &icons::TV,
            trc("many", "Series"),
            stats.total_shows.to_string(),
        ))
        .child(sep())
        .child(stat(
            &icons::LAYERS,
            tr("Files"),
            stats.total_files.to_string(),
        ))
        .child(sep())
        .child(stat(
            &icons::SERVER,
            tr("Storage"),
            storage(stats.total_storage_bytes),
        ))
}

fn playback(t: &Theme, activity: &Activity) -> El {
    let colours = [t.info, t.ok, t.warn];
    let methods = [tr("Direct play"), tr("Remux"), tr("Transcode")];
    let mut totals = [0u64; 3];
    let mut peak = 1;
    let buckets = &activity.buckets;
    for b in buckets {
        let counts = [b.direct, b.remux, b.transcode];
        peak = peak.max(counts.iter().sum::<u64>());
        for (total, count) in totals.iter_mut().zip(counts) {
            *total += count;
        }
    }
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
                .child(heading(t, tr("Playback over 24 hours")))
                .child(
                    text(if activity.profiles_active_24h == 1 {
                        tr("1 active profile").to_owned()
                    } else {
                        trf!(
                            "{count} active profiles",
                            count = activity.profiles_active_24h,
                        )
                    })
                    .font(font::SMALL)
                    .color(t.fg_2),
                ),
        );
    if plays == 0 {
        return panel.child(
            text(tr("No playback in the last 24 hours."))
                .mt(space::S3)
                .font(font::BODY)
                .color(t.fg_3),
        );
    }
    let mut legend = row().w_full().mt(space::S2).items_center().gap(space::S4);
    for ((label, count), colour) in methods.into_iter().zip(totals).zip(colours) {
        legend = legend.child(
            row()
                .items_center()
                .gap(6.)
                .child(el().size(8., 8.).radius(radius::R1).fill(colour))
                .child(
                    text(format!("{label}  {count}"))
                        .font(font::num(font::SMALL))
                        .color(t.fg_2),
                ),
        );
    }
    let mut chart = row().w_full().h(86.).mt(space::S4).gap(5.).items_end();
    for b in buckets {
        let time = &b.hour;
        let mut bar = col()
            .flex_basis(0.)
            .grow(1.)
            .h_full()
            .justify_end()
            .help(trf!(
                "{time} UTC  ·  {direct} direct, {remux} remux, {transcode} transcode",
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
    for label in [tr("24h ago"), tr("18h"), tr("12h"), tr("6h"), tr("Now")] {
        axis = axis.child(text(label).font(font::CAPTION).color(t.fg_3));
    }
    panel.child(legend).child(chart).child(axis)
}

fn sessions(t: &Theme, live: &Sessions) -> El {
    let mut body = col().w_full().child(
        row()
            .w_full()
            .items_center()
            .gap(space::S2)
            .child(heading(t, tr("Live sessions")))
            .child(
                text(live.count.to_string())
                    .key("settings-live-sessions")
                    .font(font::num(font::HEAD_M))
                    .color(t.accent_text),
            )
            .child(el().grow(1.))
            .child(
                text(tr("Updates every 30 seconds"))
                    .font(font::SMALL)
                    .color(t.fg_3),
            ),
    );
    if live.count == 0 {
        return body.child(
            text(tr("Nothing is playing right now."))
                .mt(space::S2)
                .font(font::BODY)
                .color(t.fg_3),
        );
    }
    for item in &live.items {
        let (glyph, status, colour) = if item.is_paused {
            (&icons::PAUSE, tr("Paused"), t.fg_3)
        } else {
            (&icons::PLAY, tr("Playing"), t.accent_text)
        };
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
            name = tr("Unknown title").into();
        }
        body = body.child(
            row()
                .w_full()
                .gap(space::S3)
                .items_center()
                .mt(space::S3)
                .child(icon(glyph, 15.).color(colour))
                .child(
                    text(name.clone())
                        .font(font::STRONG)
                        .color(t.fg)
                        .grow(1.)
                        .min_w(0.)
                        .shrink()
                        .truncate()
                        .help_when_truncated(name),
                )
                .child(text(status).font(font::SMALL).color(colour)),
        );
    }
    if let Some(extra) = live
        .count
        .checked_sub(live.items.len() as u64)
        .filter(|n| *n > 0)
    {
        body = body.child(
            text(trf!("And {count} more", count = extra))
                .mt(space::S2)
                .font(font::SMALL)
                .color(t.fg_3),
        );
    }
    body
}

pub(super) fn server(s: &State, t: &Theme) -> El {
    let mut body = col().key("settings-pane-server").w_full().gap(space::S5);
    let Some(server) = &s.server else {
        return body.child(heading(t, tr("Server"))).child(
            row().child(
                Button::new(tr("Connect to a server"))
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
    let address = if s.is_demo() {
        tr("Sample data")
    } else {
        &server.url
    };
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
                        .font(font::SMALL)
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
            tr("Refreshing…")
        } else {
            tr("Refresh")
        };
        header = header.child(
            Button::new(label)
                .icon(&icons::REFRESH)
                .quiet()
                .sm()
                .disabled(s.online.refreshing_dashboard)
                .build(t)
                .key("settings-server-refresh")
                .on_press(|s: &mut State| s.online.next_activity = 0.),
        );
    }
    body = body.child(
        header.child(
            Button::new(tr("Change server"))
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
                text(tr(
                    "Some server activity could not be loaded. Try refreshing.",
                ))
                .font(font::SMALL)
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
                .child(Avatar::profile(profile, s.artwork.as_ref()).build(t))
                .child(
                    col()
                        .grow(1.)
                        .shrink()
                        .min_w(0.)
                        .child(
                            text(profile.name.clone())
                                .font(font::STRONG)
                                .color(t.fg)
                                .truncate(),
                        )
                        .child(
                            text(tr("Sign out on this device."))
                                .font(font::SMALL)
                                .color(t.fg_3),
                        ),
                )
                .child(
                    Button::new(tr("Sign out"))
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

#[cfg(any(debug_assertions, test))]
pub(super) fn sample_dashboard() -> crate::backend::dashboard::Dashboard {
    use crate::backend::dashboard::{Bucket, Dashboard, Session};
    let direct = [
        0, 1, 2, 1, 0, 0, 0, 0, 0, 1, 0, 2, 3, 1, 0, 1, 1, 2, 3, 5, 4, 6, 3, 2,
    ];
    let buckets = std::array::from_fn(|i| Bucket {
        hour: format!("{i:02}:00"),
        direct: direct[i],
        remux: u64::from(matches!(i, 2 | 11 | 16 | 19 | 20 | 21)),
        transcode: u64::from(matches!(i, 3 | 12 | 18 | 19 | 21)),
    });
    Dashboard {
        stats: Some(Stats {
            total_movies: 67,
            total_shows: 32,
            total_files: 788,
            total_storage_bytes: 2_300_000_000_000,
        }),
        activity: Some(Activity {
            profiles_active_24h: 4,
            buckets,
        }),
        sessions: Some(Sessions {
            count: 3,
            items: vec![
                Session {
                    media_title: "Tidewater".into(),
                    series_title: None,
                    season_number: None,
                    episode_number: None,
                    is_paused: false,
                },
                Session {
                    media_title: "Pilot".into(),
                    series_title: Some("The Sound".into()),
                    season_number: Some(1),
                    episode_number: Some(1),
                    is_paused: false,
                },
                Session {
                    media_title: "Nine Winters".into(),
                    series_title: None,
                    season_number: None,
                    episode_number: None,
                    is_paused: true,
                },
            ],
        }),
        incomplete: false,
    }
}
