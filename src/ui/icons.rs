//! Lumen's controls use a 24 point grid with round caps and joins.
//! Draw one with rune::icon(&icons::PLAY, 16.0).color(t.fg).

use rune::Icon;

pub static PLAY: Icon = Icon {
    name: "play",
    view: 24.0,
    body: r##"<g fill="currentColor"><path d="M6 4.6v14.8a1 1 0 0 0 1.5.86l12.3-7.4a1 1 0 0 0 0-1.72L7.5 3.74a1 1 0 0 0-1.5.86Z"/></g>"##,
};
pub static PAUSE: Icon = Icon {
    name: "pause",
    view: 24.0,
    body: r##"<g fill="currentColor"><rect x="5.5" y="4" width="4.6" height="16" rx="1.4"/><rect x="13.9" y="4" width="4.6" height="16" rx="1.4"/></g>"##,
};
// Centre the five points in the box so the tips sit evenly around the score.
pub static STAR_FILL: Icon = Icon {
    name: "star-fill",
    view: 24.0,
    body: r##"<g fill="currentColor"><path d="M12 3 14.9 9 21.5 9.9 16.65 14.5 17.8 21 12 17.9 6.2 21 7.35 14.5 2.5 9.9 9.1 9Z"/></g>"##,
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
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3 14.9 9 21.5 9.9 16.65 14.5 17.8 21 12 17.9 6.2 21 7.35 14.5 2.5 9.9 9.1 9Z"/></g>"##,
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
    body: r##"<g fill="currentColor"><circle cx="5" cy="12" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="19" cy="12" r="2"/></g>"##,
};
pub static MORE_VERTICAL: Icon = Icon {
    name: "more-vertical",
    view: 24.0,
    body: r##"<g fill="currentColor"><circle cx="12" cy="5" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="12" cy="19" r="2"/></g>"##,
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
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M10 2.7h4l.6 2.4 2 1.1 2.35-.65 2 3.5-1.75 1.8v2.3l1.75 1.8-2 3.5-2.35-.65-2 1.1-.6 2.4h-4l-.6-2.4-2-1.1-2.35.65-2-3.5 1.75-1.8v-2.3L3.05 9.05l2-3.5 2.35.65 2-1.1Z"/><circle cx="12" cy="12" r="3"/></g>"##,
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
pub static EXIT_FULLSCREEN: Icon = Icon {
    name: "exit-fullscreen",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 9.5h5v-5M19.5 9.5h-5v-5M4.5 14.5h5v5M19.5 14.5h-5v5"/></g>"##,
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
pub static ALERT: Icon = Icon {
    name: "alert",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5.5v8M12 18.2v.1"/></g>"##,
};
pub static REQUEST: Icon = Icon {
    name: "request",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3.5v8M8 7.5h8"/><path d="M4 14.5h4l1.5 2.5h5l1.5-2.5h4V19a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1Z"/></g>"##,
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
pub static SUN: Icon = Icon {
    name: "sun",
    view: 24.,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/></g>"##,
};
pub static MOON: Icon = Icon {
    name: "moon",
    view: 24.,
    body: r##"<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" d="M21 13A9 9 0 0 1 11 3a9 9 0 1 0 10 10Z"/>"##,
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
pub static EYE_OFF: Icon = Icon {
    name: "eye-off",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M9.700 5.800A8.600 8.600 0 0 1 12 5.500C18 5.500 21.500 12 21.500 12A15.500 15.500 0 0 1 18.900 15.300M6.300 7.300C3.900 9.100 2.500 12 2.500 12S6 18.500 12 18.500A8.800 8.800 0 0 0 16.700 17.100"/><path d="M10 10.050A2.800 2.800 0 0 0 13.950 14"/><path d="m4 4 16 16"/></g>"##,
};
pub static RESTART: Icon = Icon {
    name: "restart",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4.500 12A7.500 7.500 0 1 0 7 6.400L4.500 8"/><path d="M4.500 4v4H8.500"/></g>"##,
};
pub static HISTORY: Icon = Icon {
    name: "history",
    view: 24.0,
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4.500 12A7.500 7.500 0 1 0 7 6.400L4.500 8"/><path d="M4.500 4v4H8.500"/><path d="M12 8v4.300l2.800 1.700"/></g>"##,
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
    body: r##"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M6 4.6v14.8a1 1 0 0 0 1.5.86l12.3-7.4a1 1 0 0 0 0-1.72L7.5 3.74a1 1 0 0 0-1.5.86Z"/></g>"##,
};

// An icon that is a button's only content carries the button's margin in its own drawing. The
// button is then one element, which can fade without a layer.
/// `PLAY` at 22 points in a button of 44.
pub static PLAY_44: Icon = Icon {
    name: "play-44",
    view: 48.0,
    body: r##"<g fill="currentColor" transform="translate(12 12)"><path d="M6 4.6v14.8a1 1 0 0 0 1.5.86l12.3-7.4a1 1 0 0 0 0-1.72L7.5 3.74a1 1 0 0 0-1.5.86Z"/></g>"##,
};
/// `PLAY` at 20 points in a button of 36.
pub static PLAY_36: Icon = Icon {
    name: "play-36",
    view: 43.2,
    body: r##"<g fill="currentColor" transform="translate(9.6 9.6)"><path d="M6 4.6v14.8a1 1 0 0 0 1.5.86l12.3-7.4a1 1 0 0 0 0-1.72L7.5 3.74a1 1 0 0 0-1.5.86Z"/></g>"##,
};
/// `MORE_VERTICAL` at 19 points in a button of 34, on whole points.
pub static MORE_34: Icon = Icon {
    name: "more-34",
    view: 42.947,
    body: r##"<g fill="currentColor" transform="translate(8.842 10.105)"><circle cx="12" cy="5" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="12" cy="19" r="2"/></g>"##,
};

/// Every icon, for the gallery and the tests.
#[cfg(any(debug_assertions, test))]
pub static ALL: &[&Icon] = &[
    &PLAY,
    &PAUSE,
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
    &MORE_VERTICAL,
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
    &EXIT_FULLSCREEN,
    &SKIP_FORWARD,
    &SKIP_BACK,
    &REWIND,
    &FORWARD,
    &BACK10,
    &FWD10,
    &DOWNLOAD,
    &REQUEST,
    &ALERT,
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
    &SUN,
    &MOON,
    &COPY,
    &REFRESH,
    &EYE,
    &EYE_OFF,
    &RESTART,
    &HISTORY,
    &VOLUME_OFF,
    &VOLUME_SILENT,
    &VOLUME_LOW,
    &PLAY_LINE,
];
