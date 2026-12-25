//! Subtitle searches are tied to the playing file. Only a deliberate press
//! on a result may store a track on Silo and select it for this playback.

use rune::{El, ScrollSpec, TextEdit, col, row, text};

use super::remote::{Lines, subtitle_format};
use super::{NARROW_BELOW, routed};
use crate::app::{State, online};
use crate::backend::ErrorMessage;
use crate::backend::{Candidate, Error, SearchResults, playback::Replan};
use crate::i18n::{tr, trf};
use crate::model::{
    Id,
    format::{LANGUAGES, language},
};
use crate::player::Command;
use crate::theme::{Theme, tok::space};
use crate::ui::{
    font, icons,
    kit::{
        Button, IconButton,
        controls::TextField,
        overlay::{self, Toast},
        tv::{self, Line},
    },
};

#[derive(Default)]
pub(crate) struct Finder {
    available: Option<bool>,
    generation: u64,
    pub(super) open: bool,
    language: TextEdit,
    results: Option<SearchResults>,
    message: Option<String>,
    searching: bool,
    downloading: Option<usize>,
}

impl Finder {
    pub(super) fn available(&self) -> bool {
        self.available == Some(true)
    }

    pub(super) fn reset(&mut self) {
        *self = Self {
            generation: self.generation.wrapping_add(1),
            ..Self::default()
        };
    }
}

fn file(s: &State) -> Option<Id> {
    let player = s.player.as_ref()?;
    if routed(s)? != player.id || player.error.is_some() {
        return None;
    }
    Some(
        s.catalog
            .item(&player.id)?
            .versions
            .first()?
            .file_id
            .clone(),
    )
}

pub(super) fn check_providers(s: &mut State) {
    let finder = &mut s.screens.subtitles;
    if finder.available.is_some() {
        return;
    }
    let Some(client) = s.client.clone() else {
        return;
    };
    finder.available = Some(false);
    let generation = finder.generation;
    s.jobs.run(
        move || client.subtitle_providers(),
        move |s, result, tx| {
            if s.screens.subtitles.generation != generation {
                return;
            }
            match result {
                Ok(available) => s.screens.subtitles.available = Some(available),
                Err(reason @ (Error::Expired | Error::Locked)) => online::error(s, reason, tx),
                Err(_) => {}
            }
        },
    );
}

pub(super) fn open(s: &mut State) {
    let finder = &mut s.screens.subtitles;
    if !finder.available() {
        return;
    }
    s.screens.watch.chrome.open = None;
    finder.open = true;
    if finder.language.text.is_empty() {
        let pref = s.connection.playback.subtitle_language.as_str();
        finder.language = TextEdit::new(match pref {
            "" | "off" => "en",
            _ => pref,
        });
    }
}

pub(super) fn dismiss(s: &mut State) {
    s.screens.subtitles.open = false;
}

/// Searches in a language from the list of a television, in place of any search under way.
fn find(s: &mut State, code: &str) {
    let finder = &mut s.screens.subtitles;
    finder.open = true;
    if finder.downloading.is_some() {
        return;
    }
    if finder.searching {
        finder.generation = finder.generation.wrapping_add(1);
        finder.searching = false;
    }
    finder.language = TextEdit::new(code);
    search(s);
}

fn search(s: &mut State) {
    let (Some(client), Some(file)) = (s.client.clone(), file(s)) else {
        return;
    };
    let finder = &mut s.screens.subtitles;
    let language = finder.language.text.trim().to_owned();
    if language.is_empty() || finder.searching || finder.downloading.is_some() || !finder.open {
        return;
    }
    finder.results = None;
    finder.searching = true;
    finder.message = None;
    let generation = finder.generation;
    s.jobs.run(
        move || client.find_subtitles(&file, &language),
        move |s, result, tx| {
            let finder = &mut s.screens.subtitles;
            if finder.generation != generation {
                return;
            }
            finder.searching = false;
            match result {
                Ok(results) => finder.results = Some(results),
                Err(reason @ (Error::Expired | Error::Locked)) => online::error(s, reason, tx),
                Err(Error::Status(422, _)) => {
                    finder.message = Some(tr("subtitle_search.bad_code").into())
                }
                Err(reason) => finder.message = Some(reason.message()),
            }
        },
    );
}

fn download(s: &mut State, index: usize) {
    let (Some(client), Some(target)) = (s.client.clone(), file(s)) else {
        return;
    };
    let finder = &mut s.screens.subtitles;
    if !finder.open || finder.downloading.is_some() {
        return;
    }
    let Some(chosen) = finder
        .results
        .as_ref()
        .and_then(|r| r.results.get(index))
        .cloned()
    else {
        return;
    };
    finder.downloading = Some(index);
    finder.message = None;
    let generation = finder.generation;
    let request = target.clone();
    s.jobs.run(
        move || client.download_subtitle(&request, &chosen),
        move |s, result, tx| {
            if generation != s.screens.subtitles.generation || file(s).as_ref() != Some(&target) {
                return;
            }
            let finder = &mut s.screens.subtitles;
            finder.downloading = None;
            match result {
                Ok(id) => {
                    finder.results = None;
                    finder.open = false;
                    super::remote::found_one(s);
                    s.toasts.push(Toast::ok(tr("subtitle_search.saved")), tx);
                    if let Some(player) = &s.player {
                        player.send(Command::Plan(Replan::StoredSubtitle { file: target, id }));
                    }
                }
                Err(reason @ (Error::Expired | Error::Locked)) => online::error(s, reason, tx),
                Err(reason) => {
                    let message = match reason {
                        Error::Timeout
                        | Error::Connection
                        | Error::Response
                        | Error::Status(500.., _) => tr("subtitle_search.unconfirmed").into(),
                        _ => reason.message(),
                    };
                    if !finder.open {
                        s.toasts.push(Toast::error(message.clone()), tx);
                    }
                    finder.message = Some(message);
                }
            }
        },
    );
}

fn result_row(t: &Theme, found: &Candidate, index: usize, active: Option<usize>) -> El {
    let title = if found.release_name.is_empty() {
        language(&found.language)
    } else {
        &found.release_name
    };
    let mut details = vec![language(&found.language).to_owned(), found.provider.clone()];
    if !found.format.is_empty() {
        details.push(found.format.to_ascii_uppercase());
    }
    if found.hearing_impaired {
        details.push("SDH".into());
    }
    row()
        .key(format!("subtitle-result-{index}"))
        .w_full()
        .items_center()
        .gap(space::S3)
        .py(space::S2)
        .child(
            col()
                .grow(1.)
                .shrink()
                .gap(space::S1)
                .child(
                    text(title.to_owned())
                        .font(font::STRONG)
                        .color(t.fg)
                        .truncate_middle(),
                )
                .child(
                    text(details.join(" · "))
                        .font(font::SMALL)
                        .color(t.fg_2)
                        .truncate(),
                ),
        )
        .child(
            Button::new(if active == Some(index) {
                tr("subtitle_search.saving")
            } else {
                tr("subtitle_search.save")
            })
            .sm()
            .disabled(active.is_some())
            .build(t)
            .label(trf!("subtitle_search.save_name", title))
            .key(format!("subtitle-save-{index}"))
            .on_press(move |s: &mut State| download(s, index)),
        )
}

/// The languages to search in: the viewer's own first, then the rest.
pub(super) fn languages(s: &State, t: &Theme, lines: Lines) -> Lines {
    let finder = &s.screens.subtitles;
    let prefs = &s.connection.playback;
    let mut codes: Vec<&str> = [prefs.subtitle_language.as_str(), crate::i18n::code(), "en"]
        .into_iter()
        .filter(|code| !matches!(*code, "" | "off"))
        .collect();
    codes.extend(LANGUAGES);
    let mut seen = Vec::new();
    codes.retain(|code| {
        let new = !seen.contains(code);
        seen.push(code);
        new
    });
    codes.into_iter().fold(lines, |lines, code| {
        let id = code.to_owned();
        lines
            .line(
                Line::new(language(code))
                    .more()
                    .build(t)
                    .key(format!("find-{code}")),
                move |s, _| {
                    find(s, &id);
                    super::remote::show_found(s);
                },
            )
            .back_here(finder.language.text == code)
    })
}

/// How the search goes, and what it found.
pub(super) fn found(s: &State, t: &Theme, lines: Lines) -> Lines {
    let finder = &s.screens.subtitles;
    // Something to press at any time, so the remote always has a place.
    let mut lines = lines.line(
        Line::new(tr("common.language"))
            .icon(&icons::GLOBE)
            .value(language(&finder.language.text))
            .more()
            .build(t)
            .key("subtitle-language"),
        |s, _| super::remote::close_sheet(s),
    );
    let note = |key: &str, words: &str| {
        text(words.to_owned())
            .key(key.to_owned())
            .font(font::BODY_L)
            .color(t.fg_2)
            .px(space::S4)
            .py(space::S3)
            .wrap()
            .w_full()
    };
    if let Some(message) = &finder.message {
        lines = lines
            .note(
                note("subtitle-error", message)
                    .role("alert")
                    .color(t.danger),
            )
            .line(
                Line::new(tr("common.try_again"))
                    .icon(&icons::REFRESH)
                    .build(t)
                    .key("subtitle-retry"),
                |s, _| search(s),
            );
    }
    if finder.searching {
        lines =
            lines.note(note("subtitle-searching", tr("subtitle_search.searching")).role("status"));
    }
    let Some(results) = &finder.results else {
        return lines;
    };
    if !results.warnings.is_empty() {
        lines = lines.note(note("subtitle-warning", tr("subtitle_search.partial")).role("status"));
    }
    if results.results.is_empty() {
        return lines.note(note("subtitle-empty", tr("subtitle_search.none")).role("status"));
    }
    lines = lines.note(tv::heading(
        t,
        &trf!("subtitle_search.found", count = results.results.len()),
    ));
    results
        .results
        .iter()
        .enumerate()
        .fold(lines, |lines, (i, found)| {
            let mut details = vec![found.provider.clone(), subtitle_format(&found.format)];
            if found.hearing_impaired {
                details.push(tr("player.subtitle_sdh").into());
            }
            details.retain(|part| !part.is_empty());
            let title = if found.release_name.is_empty() {
                language(&found.language)
            } else {
                &found.release_name
            };
            let saving = finder.downloading == Some(i);
            lines.line(
                Line::new(title)
                    .detail(details.join(" · ").as_str())
                    .value(saving.then(|| tr("subtitle_search.saving")))
                    .build(t)
                    .key(format!("subtitle-save-{i}")),
                move |s, _| download(s, i),
            )
        })
}

pub(super) fn dialog(s: &State, t: &Theme, w: f32, h: f32) -> El {
    let finder = &s.screens.subtitles;
    let busy = finder.searching || finder.downloading.is_some();
    let header = row()
        .w_full()
        .items_center()
        .child(
            text(tr("subtitle_search.title"))
                .font(font::HEAD_M)
                .color(t.fg)
                .grow(1.)
                .role("heading"),
        )
        .child(
            IconButton::new(&icons::X, tr("common.close"))
                .sm()
                .build(t)
                // Its icon ends where the content below ends.
                .mr(-space::S2)
                .key("subtitle-close")
                .on_press(dismiss),
        );
    let form = row()
        .w_full()
        .gap(space::S2)
        .items_center()
        .child(text(tr("common.language")).font(font::BODY).color(t.fg_2))
        .child(
            TextField::new(
                "subtitle-language",
                tr("subtitle_search.code"),
                &finder.language,
                |s| &mut s.screens.subtitles.language,
            )
            .placeholder(tr("subtitle_search.code_hint"))
            .disabled(busy)
            .on_submit(|s, _| search(s))
            .on_change(|s, _| {
                s.screens.subtitles.message = None;
                s.screens.subtitles.results = None;
            })
            .build(t),
        )
        .child(
            Button::new(tr("common.search"))
                .primary()
                .icon(&icons::SEARCH)
                .disabled(busy || finder.language.text.trim().is_empty())
                .build(t)
                .key("subtitle-search")
                .on_press(|s: &mut State| search(s)),
        );
    let note = |words: &str| {
        text(words.to_owned())
            .font(font::SMALL)
            .color(t.fg_2)
            .w_full()
            .wrap()
    };
    let mut body = col()
        .w(480.)
        .padding(space::S2)
        .gap(space::S3)
        .child(header)
        .child(form)
        .child(note(tr("subtitle_search.save_help")));
    let mut list = col()
        .w_full()
        .max_h((h - 206.).clamp(100., 330.))
        .scroll(ScrollSpec::default())
        .key("subtitle-results");
    if let Some(message) = &finder.message {
        list = list.child(
            note(message)
                .key("subtitle-error")
                .role("alert")
                .color(t.danger),
        );
    }
    if finder.searching {
        list = list.child(
            note(tr("subtitle_search.searching"))
                .key("subtitle-searching")
                .role("status"),
        );
    }
    if let Some(results) = &finder.results {
        if !results.warnings.is_empty() {
            list = list.child(
                note(tr("subtitle_search.partial"))
                    .key("subtitle-warning")
                    .role("status"),
            );
        }
        if results.results.is_empty() {
            list = list.child(
                note(tr("subtitle_search.none"))
                    .key("subtitle-empty")
                    .role("status"),
            );
        }
        for (i, result) in results.results.iter().enumerate() {
            list = list.child(result_row(t, result, i, finder.downloading));
        }
    }
    if finder.searching || finder.results.is_some() || finder.message.is_some() {
        body = body.child(list);
    }
    let trigger = if w < NARROW_BELOW {
        "more"
    } else {
        "subtitles"
    };
    overlay::dialog(
        t,
        tr("subtitle_search.title"),
        trigger,
        overlay::panel(t, body),
        dismiss,
    )
}
