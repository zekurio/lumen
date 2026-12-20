//! korn's icons. 24 grid, 1.75 stroke, round caps and joins. The filled ones are `PLAY`, `PAUSE`,
//! `KERNEL`, `STAR_FILL` and `HEART_FILL`.
//!
//! Draw one with `rune::icon(&icons::PLAY, 16.0).color(t.fg)`. `EAR_MONO` and `EAR_SMALL` are
//! the logo in one colour. The themed ear with its three tones is `kit::brand::ear`.

use rune::Icon;

pub static PLAY: Icon = Icon {
    name: "play",
    view: 24.0,
    body: r##"<g fill="currentColor"><path d="M7.5 4.6v14.8a1 1 0 0 0 1.5.86l12.3-7.4a1 1 0 0 0 0-1.72L9 3.74a1 1 0 0 0-1.5.86Z"/></g>"##,
};
pub static PAUSE: Icon = Icon {
    name: "pause",
    view: 24.0,
    body: r##"<g fill="currentColor"><rect x="5.5" y="4" width="4.6" height="16" rx="1.4"/><rect x="13.9" y="4" width="4.6" height="16" rx="1.4"/></g>"##,
};
pub static KERNEL: Icon = Icon {
    name: "kernel",
    view: 24.0,
    body: r##"<g fill="currentColor"><rect x="2.5" y="7.5" width="19" height="9" rx="4.5" transform="rotate(-38 12 12)"/></g>"##,
};
pub static EAR_MONO: Icon = Icon::svg(
    "ear-mono",
    r##"<svg viewBox="10 9 44 46"><rect x="30.68" y="14.25" width="20" height="7" rx="3.5" transform="rotate(-38 40.68 17.75)" fill="currentColor"/><rect x="13.32" y="19.95" width="20" height="7" rx="3.5" transform="rotate(-142 23.32 23.45)" fill="currentColor"/><rect x="30.68" y="25.65" width="20" height="7" rx="3.5" transform="rotate(-38 40.68 29.15)" fill="currentColor"/><rect x="13.32" y="31.35" width="20" height="7" rx="3.5" transform="rotate(-142 23.32 34.85)" fill="currentColor"/><rect x="30.68" y="37.05" width="20" height="7" rx="3.5" transform="rotate(-38 40.68 40.55)" fill="currentColor"/><rect x="13.32" y="42.75" width="20" height="7" rx="3.5" transform="rotate(-142 23.32 46.25)" fill="currentColor"/></svg>"##,
);
pub static EAR_SMALL: Icon = Icon::svg(
    "ear-small",
    r##"<svg viewBox="8 8 48 48"><rect x="30.87" y="15.38" width="22" height="10" rx="5" transform="rotate(-38 41.87 20.38)" fill="currentColor"/><rect x="11.13" y="23.12" width="22" height="10" rx="5" transform="rotate(-142 22.13 28.12)" fill="currentColor"/><rect x="30.87" y="30.88" width="22" height="10" rx="5" transform="rotate(-38 41.87 35.88)" fill="currentColor"/><rect x="11.13" y="38.62" width="22" height="10" rx="5" transform="rotate(-142 22.13 43.62)" fill="currentColor"/></svg>"##,
);
pub static STAR_FILL: Icon = Icon {
    name: "star-fill",
    view: 24.0,
    body: r##"<g fill="currentColor"><path d="m12 3 2.7 5.6 6.1.8-4.5 4.3 1.1 6.1L12 16.9 6.6 19.8l1.1-6.1L3.2 9.4l6.1-.8L12 3Z"/></g>"##,
};
pub static HEART_FILL: Icon = Icon {
    name: "heart-fill",
    view: 24.0,
    body: r##"<g fill="currentColor"><path d="M12 20.5s-7.5-4.4-7.5-10.2A4.3 4.3 0 0 1 12 7.6a4.3 4.3 0 0 1 7.5 2.7c0 5.8-7.5 10.2-7.5 10.2Z"/></g>"##,
};
pub static HOME: Icon = Icon {
    name: "home",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 11.2 12 4l8 7.2"/><path d="M6 9.8V19a1 1 0 0 0 1 1h3.2v-5.2h3.6V20H17a1 1 0 0 0 1-1V9.8"/></g>"##,
};
pub static SEARCH: Icon = Icon {
    name: "search",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="6.2"/><path d="m20 20-4.4-4.4"/></g>"##,
};
pub static FILM: Icon = Icon {
    name: "film",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="4.5" width="17" height="15" rx="2"/><path d="M8 4.5v15M16 4.5v15M3.5 9.5H8M3.5 14.5H8M16 9.5h4.5M16 14.5h4.5"/></g>"##,
};
pub static TV: Icon = Icon {
    name: "tv",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="12" rx="2"/><path d="M8.5 20.5h7"/></g>"##,
};
pub static BOOK: Icon = Icon {
    name: "book",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M5 5.5A1.5 1.5 0 0 1 6.5 4H19v13H6.5A1.5 1.5 0 0 0 5 18.5v-13Z"/><path d="M5 18.5A1.5 1.5 0 0 0 6.5 20H19"/></g>"##,
};
pub static HEADPHONES: Icon = Icon {
    name: "headphones",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 15v-2.5a7.5 7.5 0 0 1 15 0V15"/><rect x="3.5" y="14" width="4" height="6" rx="1.6"/><rect x="16.5" y="14" width="4" height="6" rx="1.6"/></g>"##,
};
pub static MIC: Icon = Icon {
    name: "mic",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="3.5" width="6" height="10.5" rx="3"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v2.5"/></g>"##,
};
pub static COMPASS: Icon = Icon {
    name: "compass",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><path d="m15.4 8.6-1.8 5-5 1.8 1.8-5 5-1.8Z"/></g>"##,
};
pub static CALENDAR: Icon = Icon {
    name: "calendar",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="5.5" width="16" height="14.5" rx="2"/><path d="M4 10h16M8.5 3.5v4M15.5 3.5v4"/></g>"##,
};
pub static BOOKMARK: Icon = Icon {
    name: "bookmark",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M7 4.5h10a1 1 0 0 1 1 1V20l-6-3.8L6 20V5.5a1 1 0 0 1 1-1Z"/></g>"##,
};
pub static HEART: Icon = Icon {
    name: "heart",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20.5s-7.5-4.4-7.5-10.2A4.3 4.3 0 0 1 12 7.6a4.3 4.3 0 0 1 7.5 2.7c0 5.8-7.5 10.2-7.5 10.2Z"/></g>"##,
};
pub static STAR: Icon = Icon {
    name: "star",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="m12 3 2.7 5.6 6.1.8-4.5 4.3 1.1 6.1L12 16.9 6.6 19.8l1.1-6.1L3.2 9.4l6.1-.8L12 3Z"/></g>"##,
};
pub static CHECK: Icon = Icon {
    name: "check",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></g>"##,
};
pub static PLUS: Icon = Icon {
    name: "plus",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v14M5 12h14"/></g>"##,
};
pub static X: Icon = Icon {
    name: "x",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="m6 6 12 12M18 6 6 18"/></g>"##,
};
pub static MORE: Icon = Icon {
    name: "more",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="5.5" cy="12" r="1.2"/><circle cx="12" cy="12" r="1.2"/><circle cx="18.5" cy="12" r="1.2"/></g>"##,
};
pub static CHEVRON_RIGHT: Icon = Icon {
    name: "chevron-right",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="m9 5.5 6.5 6.5L9 18.5"/></g>"##,
};
pub static CHEVRON_LEFT: Icon = Icon {
    name: "chevron-left",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M15 5.5 8.5 12l6.5 6.5"/></g>"##,
};
pub static CHEVRON_DOWN: Icon = Icon {
    name: "chevron-down",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="m5.5 9 6.5 6.5L18.5 9"/></g>"##,
};
pub static CHEVRON_UP: Icon = Icon {
    name: "chevron-up",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="m5.5 15 6.5-6.5 6.5 6.5"/></g>"##,
};
pub static ARROW_LEFT: Icon = Icon {
    name: "arrow-left",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M19.5 12h-15M10.5 6l-6 6 6 6"/></g>"##,
};
pub static SETTINGS: Icon = Icon {
    name: "settings",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="2.8"/><path d="M12 3.5v2.2M12 18.3v2.2M3.5 12h2.2M18.3 12h2.2M6 6l1.6 1.6M16.4 16.4 18 18M18 6l-1.6 1.6M7.6 16.4 6 18"/></g>"##,
};
pub static SLIDERS: Icon = Icon {
    name: "sliders",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/></g>"##,
};
pub static VOLUME: Icon = Icon {
    name: "volume",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4Z"/><path d="M15.5 9a4.2 4.2 0 0 1 0 6M18 6.5a7.8 7.8 0 0 1 0 11"/></g>"##,
};
pub static SUBTITLES: Icon = Icon {
    name: "subtitles",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="M7 11h4M7 15h7M14 11h3"/></g>"##,
};
pub static AUDIO: Icon = Icon {
    name: "audio",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M5 9v6M9 5.5v13M13 8v8M17 4.5v15M21 10v4"/></g>"##,
};
pub static FULLSCREEN: Icon = Icon {
    name: "fullscreen",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 9.5v-5h5M19.5 9.5v-5h-5M4.5 14.5v5h5M19.5 14.5v5h-5"/></g>"##,
};
pub static SKIP_FORWARD: Icon = Icon {
    name: "skip-forward",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M5 5.6v12.8a.8.8 0 0 0 1.3.63L14 13V18a1 1 0 0 0 2 0V6a1 1 0 0 0-2 0v5L6.3 4.97A.8.8 0 0 0 5 5.6Z"/></g>"##,
};
pub static SKIP_BACK: Icon = Icon {
    name: "skip-back",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M19 5.6v12.8a.8.8 0 0 1-1.3.63L10 13V18a1 1 0 0 1-2 0V6a1 1 0 0 1 2 0v5l7.7-6.03A.8.8 0 0 1 19 5.6Z"/></g>"##,
};
pub static REWIND: Icon = Icon {
    name: "rewind",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M11 6.5 4.5 12l6.5 5.5v-11ZM19.5 6.5 13 12l6.5 5.5v-11Z"/></g>"##,
};
pub static FORWARD: Icon = Icon {
    name: "forward",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M13 6.5 19.5 12 13 17.5v-11ZM4.5 6.5 11 12l-6.5 5.5v-11Z"/></g>"##,
};
pub static BACK10: Icon = Icon {
    name: "back10",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12a7.5 7.5 0 1 0 2.6-5.7"/><path d="M4.5 4v3.5H8"/><path d="M10 10v5M13.2 10.8v3.4a1.3 1.3 0 0 0 2.6 0v-3.4a1.3 1.3 0 0 0-2.6 0Z"/></g>"##,
};
pub static FWD10: Icon = Icon {
    name: "fwd10",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M19 12a7.5 7.5 0 1 1-2.6-5.7"/><path d="M19.5 4v3.5H16"/><path d="M9 10v5M12.2 10.8v3.4a1.3 1.3 0 0 0 2.6 0v-3.4a1.3 1.3 0 0 0-2.6 0Z"/></g>"##,
};
pub static DOWNLOAD: Icon = Icon {
    name: "download",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11M7 10.5l5 5 5-5M5 20h14"/></g>"##,
};
pub static USER: Icon = Icon {
    name: "user",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="8.5" r="3.7"/><path d="M5 20a7 7 0 0 1 14 0"/></g>"##,
};
pub static USERS: Icon = Icon {
    name: "users",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="9" cy="9" r="3.2"/><path d="M3 19.5a6 6 0 0 1 12 0"/><path d="M15.5 6a3.2 3.2 0 0 1 0 6M17.5 14.6a6 6 0 0 1 3.5 4.9"/></g>"##,
};
pub static INFO: Icon = Icon {
    name: "info",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><path d="M12 11v5.5M12 7.6v.1"/></g>"##,
};
pub static GRID: Icon = Icon {
    name: "grid",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="6.5" height="6.5" rx="1.3"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.3"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.3"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.3"/></g>"##,
};
pub static LIST: Icon = Icon {
    name: "list",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M8.5 6.5H20M8.5 12H20M8.5 17.5H20M4 6.5h.1M4 12h.1M4 17.5h.1"/></g>"##,
};
pub static SORT: Icon = Icon {
    name: "sort",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M7 5v14M3.5 15.5 7 19l3.5-3.5M13 7h8M13 12h6M13 17h4"/></g>"##,
};
pub static FILTER: Icon = Icon {
    name: "filter",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6h16M7 12h10M10 18h4"/></g>"##,
};
pub static BELL: Icon = Icon {
    name: "bell",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 2h-15l1.5-2ZM10 20.5h4"/></g>"##,
};
pub static LAYERS: Icon = Icon {
    name: "layers",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="m12 4 8.5 4.5L12 13 3.5 8.5 12 4Z"/><path d="m3.5 12.5 8.5 4.5 8.5-4.5M3.5 16.5 12 21l8.5-4.5"/></g>"##,
};
pub static CLOCK: Icon = Icon {
    name: "clock",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/></g>"##,
};
pub static MINIMIZE: Icon = Icon {
    name: "minimize",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M6 12h12"/></g>"##,
};
pub static RESTORE: Icon = Icon {
    name: "restore",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="5.5" y="8.5" width="10" height="10" rx="1.5"/><path d="M9 8.5V7a1.5 1.5 0 0 1 1.5-1.5h7A1.5 1.5 0 0 1 19 7v7a1.5 1.5 0 0 1-1.5 1.5h-2"/></g>"##,
};
pub static SIGN_OUT: Icon = Icon {
    name: "sign-out",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M10 5.5H7A1.5 1.5 0 0 0 5.5 7v10A1.5 1.5 0 0 0 7 18.5h3"/><path d="M10.5 12h9M15.5 8l4 4-4 4"/></g>"##,
};
pub static MAXIMIZE: Icon = Icon {
    name: "maximize",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="6" width="12" height="12" rx="1.5"/></g>"##,
};
pub static SERVER: Icon = Icon {
    name: "server",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4.5" width="16" height="6.5" rx="1.6"/><rect x="4" y="13" width="16" height="6.5" rx="1.6"/><path d="M7.5 7.8h.1M7.5 16.3h.1"/></g>"##,
};
pub static PALETTE: Icon = Icon {
    name: "palette",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3.5a8.5 8.5 0 1 0 0 17c1.4 0 2-1 2-2 0-1.6-1.2-1.8-1.2-3 0-1 .8-1.7 1.9-1.7H17a3.5 3.5 0 0 0 3.5-3.5c0-3.8-3.8-6.8-8.5-6.8Z"/><path d="M7.6 12h.1M9.3 8h.1M13.6 7h.1"/></g>"##,
};
pub static SHUFFLE: Icon = Icon {
    name: "shuffle",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h3.5c5 0 5 10 10 10H20M4 17h3.5c1.6 0 2.7-1 3.6-2.4M20 7h-2.5c-1.6 0-2.7 1-3.6 2.4M17.5 4.5 20 7l-2.5 2.5M17.5 14.5 20 17l-2.5 2.5"/></g>"##,
};
pub static PIP: Icon = Icon {
    name: "pip",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2"/><rect x="12" y="11.5" width="6.5" height="5" rx="1"/></g>"##,
};
pub static SPEED: Icon = Icon {
    name: "speed",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M5.2 16.5a8 8 0 1 1 13.6 0"/><path d="m12 13 3.6-4.2"/></g>"##,
};
pub static CHAPTERS: Icon = Icon {
    name: "chapters",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6.5h4M4 12h4M4 17.5h4M11 6.5h9M11 12h9M11 17.5h9"/></g>"##,
};
pub static GLOBE: Icon = Icon {
    name: "globe",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.6 2.4 3.9 5.2 3.9 8.5s-1.3 6.1-3.9 8.5c-2.6-2.4-3.9-5.2-3.9-8.5S9.400 5.900 12 3.500Z"/></g>"##,
};
pub static LOCK: Icon = Icon {
    name: "lock",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="10.5" width="14" height="10" rx="2"/><path d="M8.500 10.500V8a3.500 3.500 0 0 1 7 0v2.500"/></g>"##,
};
pub static COPY: Icon = Icon {
    name: "copy",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="8.500" y="8.500" width="11.500" height="11.500" rx="2"/><path d="M15.500 5.500V5A1.500 1.500 0 0 0 14 3.500H5A1.500 1.500 0 0 0 3.500 5v9A1.500 1.500 0 0 0 5 15.500h.500"/></g>"##,
};
pub static REFRESH: Icon = Icon {
    name: "refresh",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M19.500 12A7.500 7.500 0 1 1 17 6.400"/><path d="M19.500 4v4H15.500"/></g>"##,
};
pub static EYE: Icon = Icon {
    name: "eye",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12Z"/><circle cx="12" cy="12" r="2.800"/></g>"##,
};

/// The speaker with a cross: muted.
pub static VOLUME_OFF: Icon = Icon {
    name: "volume-off",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4Z"/><path d="m16 9.5 5 5M21 9.5l-5 5"/></g>"##,
};
/// The speaker alone: volume at nothing.
pub static VOLUME_SILENT: Icon = Icon {
    name: "volume-silent",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4Z"/></g>"##,
};
/// The speaker with one wave: a low level.
pub static VOLUME_LOW: Icon = Icon {
    name: "volume-low",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4Z"/><path d="M15.5 9a4.2 4.2 0 0 1 0 6"/></g>"##,
};
/// The play glyph as an outline, for lists of icons that are all outlines. `PLAY` is the filled one.
pub static PLAY_LINE: Icon = Icon {
    name: "play-line",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M7.5 4.6v14.8a1 1 0 0 0 1.5.86l12.3-7.4a1 1 0 0 0 0-1.72L9 3.74a1 1 0 0 0-1.5.86Z"/></g>"##,
};

/// Every icon, for the gallery and the tests.
pub static ALL: &[&Icon] = &[
    &PLAY,
    &PAUSE,
    &KERNEL,
    &EAR_MONO,
    &EAR_SMALL,
    &STAR_FILL,
    &HEART_FILL,
    &HOME,
    &SEARCH,
    &FILM,
    &TV,
    &BOOK,
    &HEADPHONES,
    &MIC,
    &COMPASS,
    &CALENDAR,
    &BOOKMARK,
    &HEART,
    &STAR,
    &CHECK,
    &PLUS,
    &X,
    &MORE,
    &CHEVRON_RIGHT,
    &CHEVRON_LEFT,
    &CHEVRON_DOWN,
    &CHEVRON_UP,
    &ARROW_LEFT,
    &SETTINGS,
    &SLIDERS,
    &VOLUME,
    &SUBTITLES,
    &AUDIO,
    &FULLSCREEN,
    &SKIP_FORWARD,
    &SKIP_BACK,
    &REWIND,
    &FORWARD,
    &BACK10,
    &FWD10,
    &DOWNLOAD,
    &USER,
    &USERS,
    &INFO,
    &GRID,
    &LIST,
    &SORT,
    &FILTER,
    &BELL,
    &LAYERS,
    &CLOCK,
    &MINIMIZE,
    &MAXIMIZE,
    &RESTORE,
    &SIGN_OUT,
    &SERVER,
    &PALETTE,
    &SHUFFLE,
    &PIP,
    &SPEED,
    &CHAPTERS,
    &GLOBE,
    &LOCK,
    &COPY,
    &REFRESH,
    &EYE,
    &VOLUME_OFF,
    &VOLUME_SILENT,
    &VOLUME_LOW,
    &PLAY_LINE,
];
