//! Administration of a title from its menu: which entries the profile gets, and metadata
//! refreshes, which the server works on in its own time.

use rune::Tx;

use super::{State, online};
use crate::backend::{Client, Error, Grants};
use crate::i18n::tr;
use crate::model::Id;
use crate::ui::kit::overlay::Toast;

/// Seconds between two looks at a running refresh.
const LOOK_EVERY: f64 = 2.;

#[derive(Default)]
pub struct Curation {
    pub grants: Grants,
    asked: bool,
    running: Vec<Refresh>,
}

struct Refresh {
    item: Id,
    job: String,
    due: f64,
    busy: bool,
}

/// Asks once for what the profile may do, and looks after the refreshes it started.
pub(super) fn poll(s: &mut State, client: &Client, now: f64, tx: &mut Tx) {
    let primary = s.catalog.profile().is_some_and(|p| p.is_primary);
    let c = &mut s.online.curation;
    if !c.asked {
        c.asked = true;
        let client = client.clone();
        s.jobs.run(
            move || client.grants(primary),
            // Without an answer the menus leave these entries out.
            |s, result, _| s.online.curation.grants = result.unwrap_or_default(),
        );
    }
    for refresh in s.online.curation.running.iter_mut().filter(|r| !r.busy) {
        if now < refresh.due {
            tx.wake_at(refresh.due);
            continue;
        }
        refresh.busy = true;
        let (client, job) = (client.clone(), refresh.job.clone());
        s.jobs.run(
            move || (client.job(&job), job),
            |s, (result, job), tx| {
                let running = &mut s.online.curation.running;
                let Some(at) = running.iter().position(|r| r.job == job) else {
                    return;
                };
                let outcome = match result {
                    Ok(job) => job.outcome(),
                    // A dropped connection says nothing about the work itself.
                    Err(Error::Connection | Error::Timeout) => None,
                    Err(reason) => {
                        running.remove(at);
                        return online::error(s, reason, tx);
                    }
                };
                let Some(done) = outcome else {
                    running[at].busy = false;
                    running[at].due = tx.clock() + LOOK_EVERY;
                    return;
                };
                let item = running.remove(at).item;
                if done {
                    online::reload(s, &item);
                    s.toasts
                        .push(Toast::ok(tr("actions.metadata_refreshed")), tx);
                } else {
                    s.toasts
                        .push(Toast::error(tr("actions.metadata_failed")), tx);
                }
            },
        );
    }
}

pub fn refresh_metadata(s: &mut State, id: Id) {
    let Some(client) = s.client.clone() else {
        return;
    };
    if !s.online.writing.insert(id.clone()) {
        return;
    }
    let item = id.clone();
    s.jobs.run(
        move || client.refresh_metadata(&item),
        move |s, result, tx| {
            s.online.writing.remove(&id);
            match result {
                Ok(job) => {
                    let running = &mut s.online.curation.running;
                    // The server hands out the job that already runs for the title.
                    if !running.iter().any(|r| r.job == job.id) {
                        running.push(Refresh {
                            item: id,
                            job: job.id,
                            due: tx.clock() + LOOK_EVERY,
                            busy: false,
                        });
                    }
                    s.toasts
                        .push(Toast::new(tr("actions.metadata_refreshing")), tx);
                }
                Err(reason) => online::error(s, reason, tx),
            }
        },
    );
}

/// Opens everyone's playback of a title in the browser. Lumen has no page of its own for it.
pub fn open_history(s: &mut State, id: &str, tx: &mut Tx) {
    let url = s.client.as_ref().and_then(|c| c.history_link(id).ok());
    if url.is_none_or(|url| tx.open_url(&url).is_err()) {
        s.toasts.push(Toast::error(tr("about.browser_failed")), tx);
    }
}
