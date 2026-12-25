//! What a request looks like to the viewer, and what can be done about a title. Pages and cards
//! share these, so all of them say the same.

use time::OffsetDateTime;

use super::{
    Detail, Key, Media, MediaRequest, Outcome, Presence, Reason, Season, Stage, State, TargetStep,
    Title, Write,
};
use crate::backend::requests::Step;
use crate::i18n::{tr, trf};
use crate::model::{Date, Id};

/// The steps of a request: requested, approved, downloading, in the library.
pub const STEPS: u8 = 4;

/// How a request stands, which picks its colour and glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Standing {
    Pending,
    OnTheWay,
    InLibrary,
    Declined,
    Failed,
    /// Nothing is under way, and the title cannot be requested now. Cards leave this out.
    Unavailable,
}

/// The finer state, which picks the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Exact {
    Pending,
    Queued,
    Downloading,
    Adding,
    Partly,
    InLibrary,
    Declined,
    Failed,
    Cancelled,
    AlreadyRequested,
    LimitReached,
    TurnedOff,
    NotAllowed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Progress {
    pub standing: Standing,
    /// How many of the four steps are behind it.
    pub done: u8,
    /// The step it is at, counted from 0. `None` when nothing is left to do.
    pub current: Option<u8>,
    pub exact: Exact,
}

impl From<Exact> for Progress {
    fn from(exact: Exact) -> Self {
        use Exact as D;
        let (standing, done, current) = match exact {
            D::Pending => (Standing::Pending, 1, Some(1)),
            D::Queued | D::Downloading => (Standing::OnTheWay, 2, Some(2)),
            D::Adding | D::Partly => (Standing::OnTheWay, 3, Some(3)),
            D::InLibrary => (Standing::InLibrary, STEPS, None),
            D::Declined => (Standing::Declined, 1, Some(1)),
            D::Failed => (Standing::Failed, 2, Some(2)),
            D::Cancelled | D::AlreadyRequested | D::LimitReached | D::TurnedOff | D::NotAllowed => {
                (Standing::Unavailable, 0, None)
            }
        };
        Self {
            standing,
            done,
            current,
            exact,
        }
    }
}

impl Progress {
    /// A word or two, for a card.
    pub fn short(&self) -> &'static str {
        match self.exact {
            Exact::Pending => tr("requests.pending"),
            Exact::Queued => tr("requests.queued"),
            Exact::Downloading => tr("requests.downloading"),
            Exact::Adding => tr("requests.adding"),
            Exact::Partly => tr("requests.partly"),
            Exact::InLibrary => tr("requests.in_library"),
            Exact::Declined => tr("requests.declined"),
            Exact::Failed => tr("requests.failed"),
            Exact::Cancelled => tr("requests.cancelled"),
            Exact::AlreadyRequested => tr("requests.already_requested"),
            Exact::LimitReached => tr("requests.limit_reached"),
            Exact::TurnedOff => tr("requests.turned_off"),
            Exact::NotAllowed => tr("requests.not_allowed"),
        }
    }

    /// The same as a line of its own.
    pub fn long(&self) -> &'static str {
        match self.exact {
            Exact::Pending => tr("requests.pending_long"),
            Exact::Queued => tr("requests.queued_long"),
            Exact::Failed => tr("requests.failed_long"),
            _ => self.short(),
        }
    }
}

fn exact(stage: Stage, step: Step) -> Exact {
    match (stage, step) {
        (Stage::Pending, _) => Exact::Pending,
        (Stage::Processing, Step::Downloading) => Exact::Downloading,
        (Stage::Processing, Step::Completed) => Exact::Adding,
        (Stage::Approved | Stage::Processing, _) => Exact::Queued,
        (Stage::PartiallyAvailable, _) => Exact::Partly,
        (Stage::Available, _) => Exact::InLibrary,
        (Stage::Declined, _) => Exact::Declined,
        (Stage::Failed, _) => Exact::Failed,
        (Stage::Cancelled, _) => Exact::Cancelled,
    }
}

/// How a title stands: its open request, else the library. `None` for one that can simply be
/// requested.
pub fn progress_of(title: &Title) -> Option<Progress> {
    let asked = &title.request;
    let exact = if let Some(active) = &asked.active {
        exact(active.stage, active.step)
    } else if title.available {
        Exact::InLibrary
    } else if asked.requestable {
        return None;
    } else {
        match asked.reason {
            Some(Reason::AlreadyRequested) => Exact::AlreadyRequested,
            Some(Reason::AlreadyAvailable) => Exact::InLibrary,
            Some(Reason::QuotaExceeded) => Exact::LimitReached,
            Some(Reason::RequestsDisabled) => Exact::TurnedOff,
            Some(Reason::Blocked | Reason::Other) | None => Exact::NotAllowed,
        }
    };
    Some(exact.into())
}

pub fn progress_of_request(r: &MediaRequest) -> Progress {
    exact(r.stage, r.step).into()
}

/// The one control of a title. Only its words change, so focus can stay on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Primary {
    Request,
    /// The last request was declined or failed.
    RequestAgain,
    /// The library has some of the series. Opening it is offered beside this.
    RequestMore,
    Sending,
    /// The answer to a write was lost.
    Unconfirmed,
    /// Nothing to press, only to read.
    Status(Progress),
    /// The library item.
    Open(Id),
}

/// `None` while nothing is known about the title.
pub fn primary(s: &State, media: Media, id: i64) -> Option<Primary> {
    let r = &s.requests;
    let title: Key = (media, id);
    if r.writes.get(&title) == Some(&Write::Create) {
        return Some(Primary::Sending);
    }
    if r.held.contains_key(&title) {
        return Some(Primary::Unconfirmed);
    }
    let own = r.own(media, id).map(progress_of_request);
    let Some(card) = r.card(media, id) else {
        return own.map(Primary::Status);
    };
    let asked = &card.request;
    if card.available
        && let Some(item) = &card.library_id
    {
        let gaps = media == Media::Series && asked.requestable;
        return Some(if gaps {
            Primary::RequestMore
        } else {
            Primary::Open(item.clone())
        });
    }
    let progress = progress_of(card);
    Some(match (progress, own) {
        (Some(progress), _) if progress.standing != Standing::Unavailable => {
            Primary::Status(progress)
        }
        // A finished download leaves the title's own state before the library has it.
        (_, Some(own)) if matches!(own.standing, Standing::Pending | Standing::OnTheWay) => {
            Primary::Status(own)
        }
        (Some(unavailable), _) => Primary::Status(unavailable),
        (None, Some(own)) if matches!(own.standing, Standing::Declined | Standing::Failed) => {
            Primary::RequestAgain
        }
        _ => Primary::Request,
    })
}

/// Nothing has been sent to a download server for it, so it can be withdrawn.
pub fn can_cancel(r: &MediaRequest) -> bool {
    r.outcome == Outcome::Active
        && match r.step {
            Step::Pending => true,
            Step::Approved => r.targets.iter().all(|t| t.status == TargetStep::Failed),
            _ => false,
        }
}

/// It failed and brought nothing.
pub fn can_remove(s: &State, r: &MediaRequest) -> bool {
    s.requests.status().remove_failed_supported
        && r.outcome == Outcome::Failed
        && r.targets.iter().all(|t| t.status != TargetStep::Completed)
}

/// Somebody else asked for the title, so this profile can choose to hear about it. Whether it
/// does is in the card's `request.following`.
pub fn can_follow(s: &State, media: Media, id: i64) -> bool {
    s.requests.status().follow_supported
        && s.requests.card(media, id).is_some_and(|card| {
            let asked = &card.request;
            asked.reason == Some(Reason::AlreadyRequested) && !asked.by_viewer && !card.available
        })
}

/// What a request needs next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    NeedsYou,
    Moving,
    Landed,
}

/// The account's requests by group, each newest first. Cancelled ones are left out, and so are
/// declined and failed ones the account has asked for again.
pub fn groups(s: &State) -> Vec<(Group, Vec<&MediaRequest>)> {
    let mine = s.requests.mine();
    let of = |group| {
        let requests: Vec<_> = mine
            .iter()
            .enumerate()
            .filter(|(at, r)| {
                let belongs = match progress_of_request(r).standing {
                    Standing::Declined | Standing::Failed => Group::NeedsYou,
                    Standing::Pending | Standing::OnTheWay => Group::Moving,
                    Standing::InLibrary => Group::Landed,
                    Standing::Unavailable => return false,
                };
                belongs == group
                    && (group != Group::NeedsYou
                        || !mine[..*at]
                            .iter()
                            .any(|newer| (newer.media, newer.tmdb_id) == (r.media, r.tmdb_id)))
            })
            .map(|(_, r)| r)
            .collect();
        (group, requests)
    };
    [Group::NeedsYou, Group::Moving, Group::Landed]
        .map(of)
        .into_iter()
        .filter(|(_, requests)| !requests.is_empty())
        .collect()
}

/// A season to choose for a request.
#[derive(Clone, Debug, PartialEq)]
pub struct SeasonChoice {
    pub number: u32,
    pub name: String,
    pub episodes: u32,
    pub air_date: Option<Date>,
    pub aired: bool,
    pub choosable: bool,
    /// Chosen as long as the viewer changes nothing.
    pub preselected: bool,
    /// Where it stands, which is also why it cannot be chosen.
    pub note: Option<&'static str>,
}

/// The seasons of a series, once its page has loaded. Empty when the server takes a request
/// only for all of it, or knows none. One press is enough then.
pub fn seasons(s: &State, id: i64) -> Vec<SeasonChoice> {
    if !s.requests.status().season_requests_supported {
        return Vec::new();
    }
    let now = OffsetDateTime::now_utc();
    let today = Date::new(
        u16::try_from(now.year()).unwrap_or_default(),
        now.month().into(),
        now.day(),
    );
    s.requests
        .title(Media::Series, id)
        .map(|detail| choices(detail, today))
        .unwrap_or_default()
}

pub(super) fn choices(detail: &Detail, today: Date) -> Vec<SeasonChoice> {
    let requestable = detail.card.request.requestable;
    detail
        .seasons
        .iter()
        .map(|season| {
            let aired = season.episodes > 0 && season.air_date.is_some_and(|day| day <= today);
            let choosable =
                requestable && season.presence != Presence::Available && !season.requested;
            SeasonChoice {
                number: season.number,
                name: season_name(season),
                episodes: season.episodes,
                air_date: season.air_date,
                aired,
                choosable,
                preselected: choosable && aired,
                note: note(season, aired),
            }
        })
        .collect()
}

fn note(season: &Season, aired: bool) -> Option<&'static str> {
    Some(match season.presence {
        Presence::Available => tr("requests.in_library"),
        _ if season.requested => tr("requests.season_requested"),
        Presence::Partial => tr("requests.partly"),
        Presence::Missing if aired => return None,
        Presence::Missing if season.episodes > 0 && season.air_date.is_some() => {
            tr("requests.season_not_aired")
        }
        Presence::Missing => tr("requests.season_not_announced"),
    })
}

/// TMDB counts most seasons in the server's language and gives a few a name.
fn season_name(season: &Season) -> String {
    let counted = season.number.to_string();
    match &season.name {
        Some(name) if !name.ends_with(&counted) => name.clone(),
        _ => trf!("item.season", number = season.number),
    }
}

/// Whether a request may leave the seasons to the server when the viewer chose none. A series
/// in the library with only unaired seasons left has to name them.
pub fn seasons_optional(s: &State, id: i64) -> bool {
    let seasons = seasons(s, id);
    let here = s
        .requests
        .card(Media::Series, id)
        .is_some_and(|card| card.available);
    seasons.is_empty() || !here || seasons.iter().any(|season| season.preselected)
}
