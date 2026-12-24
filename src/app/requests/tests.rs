use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumen_silo::test_server::Server;
use rune::{Env, Runtime};
use serde_json::{Value, json};

use super::sample::{film, film_detail, from, request, series, with};
use super::*;
use crate::app::{self, Session};
use crate::backend::FAVOURITES;
use crate::model::Date;

/// What the loopback server answers, by path, and what it was asked for.
#[derive(Default)]
struct World {
    answers: HashMap<String, (u16, Value)>,
    calls: Vec<String>,
    bodies: Vec<Value>,
}

#[derive(Clone, Default)]
struct Silo(Arc<Mutex<World>>);

impl Silo {
    /// `path` stands below `/api/v2/requests`, with its query. Any other one is whole.
    fn says(&self, path: &str, status: u16, body: Value) {
        let mut world = self.0.lock().unwrap();
        world.answers.insert(path.into(), (status, body));
    }

    fn calls(&self, path: &str) -> usize {
        let world = self.0.lock().unwrap();
        world.calls.iter().filter(|call| *call == path).count()
    }

    fn bodies(&self) -> Vec<Value> {
        self.0.lock().unwrap().bodies.clone()
    }

    fn mine(&self, requests: Vec<Value>) {
        self.says("/mine?limit=50", 200, json!({"items": requests}));
    }

    fn serve(&self) -> Server {
        let world = self.0.clone();
        Server::new(move |target, _, body| {
            let path = target.strip_prefix("/api/v2/requests").unwrap_or(target);
            let mut world = world.lock().unwrap();
            world.calls.push(path.to_owned());
            if path.is_empty() {
                world.bodies.push(serde_json::from_slice(body).unwrap());
            }
            let (status, answer) = world.answers.get(path).cloned().unwrap_or((404, json!({})));
            // Tests give a string for a body that is not JSON.
            let answer = match answer {
                Value::String(raw) => raw,
                json => json.to_string(),
            };
            (status, answer.into_bytes())
        })
    }
}

fn problem(kind: &str) -> Value {
    json!({"type": format!("https://siloserver.org/docs/api/v2/problems/{kind}")})
}

fn page(ids: impl IntoIterator<Item = i64>, number: u32, total: u32) -> Value {
    let titles: Vec<_> = ids.into_iter().map(film).collect();
    json!({"page": number, "total_pages": total, "total_results": total * 20, "results": titles})
}

fn available() -> Value {
    json!({"requests_enabled": true, "allowed": true, "state": "available",
        "season_requests_supported": true, "follow_supported": true})
}

struct Window {
    rt: Runtime<State>,
    _server: Server,
}

/// A signed-in window on `route`, against a server that has requests.
fn window(silo: &Silo, route: Route) -> Window {
    silo.0
        .lock()
        .unwrap()
        .answers
        .entry("/status".into())
        .or_insert((200, available()));
    let server = silo.serve();
    let s = State {
        session: Session::SignedIn,
        client: Some(
            crate::backend::client(&server.url(), "test".into())
                .unwrap()
                .as_profile("viewer", None),
        ),
        route,
        ..State::default()
    };
    let mut rt = Runtime::new(s, crate::ui::view, (1200., 800.), Env::default());
    rt.poll = Some(app::poll);
    rt.frame(0.);
    Window {
        rt,
        _server: server,
    }
}

impl Window {
    fn requests(&self) -> &Requests {
        &self.rt.state.requests
    }

    fn until(&mut self, what: &str, done: impl Fn(&State) -> bool) {
        let start = Instant::now();
        while !done(&self.rt.state) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "waited for {what}"
            );
            std::thread::sleep(Duration::from_millis(1));
            self.rt.frame(0.001);
        }
    }

    /// Lets everything that is under way arrive.
    fn rest(&mut self) {
        for _ in 0..3 {
            self.until("the workers", |s| s.jobs.idle());
            self.rt.frame(0.001);
        }
    }

    fn act(&mut self, act: impl FnOnce(&mut State)) {
        self.rt.update(|s, _| act(s));
        self.rt.frame(0.001);
    }

    fn toasts(&mut self) -> Vec<String> {
        let mut said = Vec::new();
        self.rt.update(|s, tx| {
            while let Some(toast) = s.toasts.current() {
                said.push(toast.message.clone());
                s.toasts.dismiss(tx);
            }
        });
        said
    }
}

fn exact(progress: Option<Progress>) -> Option<Exact> {
    progress.map(|progress| progress.exact)
}

#[test]
fn a_request_stands_at_one_of_four_steps() {
    for (state, status, standing, done, current, short, long) in [
        (
            "pending",
            "pending",
            Standing::Pending,
            1,
            Some(1),
            "Pending",
            "Waiting for approval",
        ),
        (
            "approved",
            "approved",
            Standing::OnTheWay,
            2,
            Some(2),
            "Queued",
            "Queued for download",
        ),
        (
            "processing",
            "approved",
            Standing::OnTheWay,
            2,
            Some(2),
            "Queued",
            "Queued for download",
        ),
        (
            "processing",
            "queued",
            Standing::OnTheWay,
            2,
            Some(2),
            "Queued",
            "Queued for download",
        ),
        (
            "processing",
            "downloading",
            Standing::OnTheWay,
            2,
            Some(2),
            "Downloading",
            "Downloading",
        ),
        (
            "processing",
            "completed",
            Standing::OnTheWay,
            3,
            Some(3),
            "Adding to library",
            "Adding to library",
        ),
        (
            "partially_available",
            "completed",
            Standing::OnTheWay,
            3,
            Some(3),
            "Partly in library",
            "Partly in library",
        ),
        (
            "available",
            "completed",
            Standing::InLibrary,
            4,
            None,
            "In library",
            "In library",
        ),
        (
            "declined",
            "pending",
            Standing::Declined,
            1,
            Some(1),
            "Declined",
            "Declined",
        ),
        (
            "failed",
            "queued",
            Standing::Failed,
            2,
            Some(2),
            "Failed",
            "Request failed",
        ),
        (
            "cancelled",
            "pending",
            Standing::Unavailable,
            0,
            None,
            "Cancelled",
            "Cancelled",
        ),
        (
            "something_new",
            "something_new",
            Standing::OnTheWay,
            2,
            Some(2),
            "Queued",
            "Queued for download",
        ),
    ] {
        let of: MediaRequest = from(request(1, state, json!({"status": status})));
        let progress = progress_of_request(&of);
        assert_eq!(
            (progress.standing, progress.done, progress.current),
            (standing, done, current),
            "{state} {status}"
        );
        assert_eq!((progress.short(), progress.long()), (short, long));
    }
}

#[test]
fn a_card_shows_its_request_before_the_library() {
    let card = |fields: Value| progress_of(&from(with(film(1), fields)));
    assert_eq!(card(json!({})), None);
    let here = json!({"availability": "available", "library_content_id": "film"});
    assert_eq!(exact(card(here.clone())), Some(Exact::InLibrary));
    let asked = json!({"request": {"requestable": false, "status": "downloading",
        "state": "processing", "reason": "already_requested"}});
    assert_eq!(exact(card(asked.clone())), Some(Exact::Downloading));
    assert_eq!(exact(card(with(here, asked))), Some(Exact::Downloading));
    for (reason, expected, words) in [
        (
            "already_requested",
            Exact::AlreadyRequested,
            "Already requested",
        ),
        ("already_available", Exact::InLibrary, "In library"),
        (
            "quota_exceeded",
            Exact::LimitReached,
            "Request limit reached",
        ),
        (
            "requests_disabled",
            Exact::TurnedOff,
            "Requests are turned off",
        ),
        (
            "blocked",
            Exact::NotAllowed,
            "You can’t request media right now",
        ),
        (
            "something_new",
            Exact::NotAllowed,
            "You can’t request media right now",
        ),
    ] {
        let progress = card(json!({"request": {"requestable": false, "reason": reason}})).unwrap();
        assert_eq!((progress.exact, progress.short()), (expected, words));
    }
}

fn sample() -> State {
    State {
        requests: Requests::sample(),
        ..State::default()
    }
}

#[test]
fn a_title_offers_one_thing() {
    let status = |exact: Exact| Some(Primary::Status(exact.into()));
    let mut s = sample();
    let film = |s: &State, id| primary(s, Media::Movie, id);
    assert_eq!(film(&s, 101), Some(Primary::Request));
    assert_eq!(film(&s, 102), status(Exact::Pending));
    assert_eq!(film(&s, 103), status(Exact::Downloading));
    assert_eq!(film(&s, 104), Some(Primary::Open("film-104".into())));
    // Declined and failed requests are not in what the server says about the title.
    assert_eq!(film(&s, 106), Some(Primary::RequestAgain));
    assert_eq!(film(&s, 107), Some(Primary::RequestAgain));
    assert_eq!(film(&s, 108), Some(Primary::Request));
    assert_eq!(film(&s, 9999), None);
    assert_eq!(
        primary(&s, Media::Series, 102),
        None,
        "a film has another id"
    );

    // A finished download the library has not found yet.
    let finished = request(105, "processing", json!({"status": "completed"}));
    s.requests.set_mine(from(json!([finished])));
    assert_eq!(film(&s, 105), status(Exact::Adding));
    let limit = json!({"requestable": false, "reason": "quota_exceeded"});
    s.requests.patch((Media::Movie, 105), |card| {
        card.request = from(limit.clone())
    });
    assert_eq!(film(&s, 105), status(Exact::Adding));
    s.requests.set_mine(Vec::new());
    assert_eq!(film(&s, 105), status(Exact::LimitReached));

    let title = (Media::Movie, 101);
    s.requests.writes.insert(title, Write::Follow);
    assert_eq!(film(&s, 101), Some(Primary::Request));
    s.requests.writes.insert(title, Write::Create);
    assert_eq!(film(&s, 101), Some(Primary::Sending));
    assert!(s.requests.busy(Media::Movie, 101));
    s.requests.writes.clear();
    let mark = s.requests.mark(title);
    s.requests.held.insert(title, Hold { until: 1., mark });
    assert_eq!(film(&s, 101), Some(Primary::Unconfirmed));
    assert!(s.requests.busy(Media::Movie, 101));
}

#[test]
fn a_series_with_gaps_can_be_opened_and_asked_for() {
    let mut s = sample();
    assert_eq!(primary(&s, Media::Series, 201), Some(Primary::Request));
    let here = |requestable: bool| {
        move |card: &mut Title| {
            card.available = true;
            card.library_id = Some("harbour".into());
            card.request = from(json!({"requestable": requestable, "reason":
                if requestable { Value::Null } else { "already_available".into() }}));
        }
    };
    let title = (Media::Series, 201);
    s.requests.patch(title, here(true));
    assert_eq!(primary(&s, Media::Series, 201), Some(Primary::RequestMore));
    let card = s.requests.card(Media::Series, 201).unwrap();
    assert_eq!(open(card), Route::Request(Media::Series, 201));
    s.requests.patch(title, here(false));
    let opened = Primary::Open("harbour".into());
    assert_eq!(primary(&s, Media::Series, 201), Some(opened));
    let card = s.requests.card(Media::Series, 201).unwrap();
    assert_eq!(open(card), Route::Detail("harbour".into()));
}

#[test]
fn only_what_the_server_allows_is_offered() {
    let request = |state: &str, fields: Value| -> MediaRequest { from(request(1, state, fields)) };
    let targets = |steps: &[&str]| {
        let targets: Vec<_> = steps.iter().map(|step| json!({"status": step})).collect();
        json!({"targets": targets})
    };
    assert!(can_cancel(&request("pending", json!({}))));
    assert!(can_cancel(&request("approved", json!({}))));
    assert!(can_cancel(&request(
        "approved",
        targets(&["failed", "failed"])
    )));
    assert!(!can_cancel(&request(
        "approved",
        targets(&["failed", "queued"])
    )));
    for state in ["processing", "available", "declined", "failed", "cancelled"] {
        assert!(!can_cancel(&request(state, json!({}))), "{state}");
    }

    let mut s = sample();
    assert!(can_remove(&s, &request("failed", targets(&["failed"]))));
    assert!(!can_remove(
        &s,
        &request("failed", targets(&["failed", "completed"]))
    ));
    assert!(!can_remove(&s, &request("declined", json!({}))));
    assert!(can_follow(&s, Media::Movie, 103));
    assert!(!can_follow(&s, Media::Movie, 102), "its own request");
    assert!(!can_follow(&s, Media::Movie, 101), "nobody asked for it");
    assert!(!can_follow(&s, Media::Movie, 104), "it is there");
    s.requests.status = Status::default();
    assert!(!can_remove(&s, &request("failed", json!({}))));
    assert!(!can_follow(&s, Media::Movie, 103));
}

#[test]
fn requests_are_grouped_by_what_they_need() {
    let mut s = sample();
    let ids = |s: &State| -> Vec<(Group, Vec<i64>)> {
        groups(s)
            .into_iter()
            .map(|(group, requests)| (group, requests.iter().map(|r| r.tmdb_id).collect()))
            .collect()
    };
    assert_eq!(
        ids(&s),
        [
            (Group::NeedsYou, vec![106, 107]),
            (Group::Moving, vec![102, 103]),
            (Group::Landed, vec![104]),
        ]
    );
    // Asked again after it was declined, and that one is all that matters now.
    s.requests.set_mine(from(json!([
        request(106, "pending", json!({"id": "new"})),
        request(106, "declined", json!({})),
    ])));
    assert_eq!(ids(&s), [(Group::Moving, vec![106])]);
    assert_eq!(s.requests.own(Media::Movie, 106).unwrap().id, "new");
    s.requests.set_mine(from(json!([
        request(106, "cancelled", json!({"id": "new"})),
        request(106, "declined", json!({})),
    ])));
    assert!(s.requests.own(Media::Movie, 106).is_none());
}

#[test]
fn seasons_say_why_they_cannot_be_chosen() {
    let today = Date::new(2026, 1, 1);
    let season = |fields: Value| {
        with(
            json!({"season_number": 2, "episode_count": 8, "air_date": "2024-01-01",
                "availability": "missing"}),
            fields,
        )
    };
    for (fields, choosable, preselected, note) in [
        (json!({}), true, true, None),
        (json!({"air_date": "2026-01-01"}), true, true, None),
        (
            json!({"availability": "available"}),
            false,
            false,
            Some("In library"),
        ),
        (json!({"requested": true}), false, false, Some("Requested")),
        (
            json!({"availability": "partial"}),
            true,
            true,
            Some("Partly in library"),
        ),
        (
            json!({"air_date": "2026-01-02"}),
            true,
            false,
            Some("Not aired yet"),
        ),
        (
            json!({"episode_count": 0}),
            true,
            false,
            Some("Not announced"),
        ),
        (
            json!({"air_date": null}),
            true,
            false,
            Some("Not announced"),
        ),
    ] {
        let detail = with(series(), json!({"seasons": [season(fields.clone())]}));
        let choice = &standing::choices(&from(detail.clone()), today)[0];
        assert_eq!(
            (choice.choosable, choice.preselected, choice.note),
            (choosable, preselected, note),
            "{fields}"
        );
        let closed = with(detail, json!({"request": {"requestable": false}}));
        let choice = &standing::choices(&from(closed), today)[0];
        assert!(!choice.choosable && !choice.preselected && choice.note == note);
    }
    let named = |name: &str| {
        let detail = with(
            series(),
            json!({"seasons": [season(json!({"name": name}))]}),
        );
        standing::choices(&from(detail), today)[0].name.clone()
    };
    assert_eq!(named("Staffel 2"), "Season 2");
    assert_eq!(named("The Long Winter"), "The Long Winter");

    let mut s = sample();
    let numbers: Vec<_> = seasons(&s, 201).iter().map(|c| c.preselected).collect();
    assert_eq!(numbers, [false, true, false]);
    assert!(seasons_optional(&s, 201));
    // Only the unaired one is left, so it has to be named.
    let series = (Media::Series, 201);
    s.requests.details.get_mut(&series).unwrap().seasons[1].requested = true;
    assert!(seasons_optional(&s, 201), "all of it can be asked for");
    s.requests.patch(series, |card| card.available = true);
    assert!(!seasons_optional(&s, 201));
    s.requests.status.season_requests_supported = false;
    assert!(seasons(&s, 201).is_empty());
}

#[test]
fn a_card_leads_to_the_library_only_when_the_title_is_simply_there() {
    let card = |fields: Value| open(&from(with(film(1), fields)));
    let request = Route::Request(Media::Movie, 1);
    assert_eq!(card(json!({})), request);
    let here = json!({"availability": "available", "library_content_id": "film",
        "request": {"requestable": false, "reason": "already_available"}});
    assert_eq!(card(here.clone()), Route::Detail("film".into()));
    let more = json!({"request": {"requestable": false, "status": "pending"}});
    assert_eq!(card(with(here, more)), request);
    assert_eq!(card(json!({"availability": "available"})), request);
}

#[test]
fn few_entries_stay() {
    let mut recent = Recent::<u8, u8, 2>::default();
    assert_eq!(recent.put(1, 1), None);
    assert_eq!(recent.put(2, 2), None);
    recent.touch(&1);
    assert_eq!(recent.put(3, 3), Some(2));
    assert_eq!(recent.put(1, 9), None);
    assert_eq!((recent.get(&1), recent.get(&2)), (Some(&9), None));
}

fn discover(silo: &Silo) {
    silo.says(
        "/discover",
        200,
        json!({
            "row_order": [
                {"key": "studios", "type": "studios", "title": "Studios"},
                {"key": "popular_movies", "type": "tmdb_chart", "title": "Popular Movies",
                 "title_key": "home.section.discoverPopularMovies"},
                {"key": "genres", "type": "genres", "title": "Genres"},
                {"key": "networks", "type": "networks", "title": "Networks"},
                {"key": "staff", "type": "mdblist", "title": "Staff picks"},
            ],
            "items": [
                with(page([1, 2], 1, 3), json!({"key": "popular_movies"})),
                with(page([3], 1, 1), json!({"key": "staff", "total_results": 1})),
            ],
        }),
    );
    let brands = |slug: &str| json!({"items": [{"slug": slug, "display_name": slug}]});
    silo.says("/discover/studios", 200, brands("lantern"));
    silo.says("/discover/genres", 200, brands("drama"));
    // The networks do not answer.
    silo.mine(vec![request(2, "pending", json!({}))]);
}

#[test]
fn discover_waits_for_the_account_and_brands_join_in_their_place() {
    let silo = Silo::default();
    discover(&silo);
    crate::i18n::set("de");
    let mut w = window(&silo, Route::Requests);
    assert_eq!(online::page_state(&w.rt.state), Some(Ok(())));
    w.rest();
    assert_eq!(online::page_state(&w.rt.state), None);
    let rows: Vec<_> = w
        .requests()
        .rows()
        .iter()
        .map(|row| (row.key.as_str(), row.title.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("studios", "Studios"),
            ("popular_movies", "Beliebte Filme"),
            ("genres", "Genres"),
            ("staff", "Staff picks")
        ]
    );
    let more = |row: &Row| matches!(row.content, Content::Titles { more: true, .. });
    assert!(more(&w.requests().rows()[1]) && !more(&w.requests().rows()[3]));
    assert_eq!(w.requests().mine().len(), 1);
    let studio = List::Brand(Shelf::Studio, "lantern".into());
    assert_eq!(w.requests().list_name(&studio), Some("lantern"));
    let row = List::Row("popular_movies".into());
    assert_eq!(w.requests().list_name(&row), Some("Beliebte Filme"));

    // A new visit shows what is there and asks again. Brands do not change.
    w.act(|s| s.go(Route::Home));
    silo.says("/discover", 503, problem("dependency_unavailable"));
    w.act(|s| s.go(Route::Requests));
    assert_eq!(online::page_state(&w.rt.state), None);
    w.rest();
    assert_eq!(online::page_state(&w.rt.state), None);
    assert_eq!(w.requests().rows().len(), 4);
    assert_eq!(
        (silo.calls("/discover"), silo.calls("/mine?limit=50")),
        (2, 2)
    );
    assert_eq!(silo.calls("/discover/studios"), 1);
    assert_eq!(silo.calls("/status"), 1);
}

#[test]
fn discover_does_not_need_the_account_s_requests() {
    let silo = Silo::default();
    discover(&silo);
    silo.says("/mine?limit=50", 500, problem("internal_error"));
    let mut w = window(&silo, Route::Requests);
    w.rest();
    assert_eq!(online::page_state(&w.rt.state), None);
    assert!(w.toasts().is_empty());
    // The page about them does say so, and can try again.
    w.act(|s| s.go(Route::MyRequests));
    w.rest();
    assert!(matches!(online::page_state(&w.rt.state), Some(Err(_))));
    silo.mine(vec![request(2, "pending", json!({}))]);
    w.act(online::retry);
    w.rest();
    assert_eq!(online::page_state(&w.rt.state), None);
    assert_eq!(w.requests().mine().len(), 1);
}

fn row_page(number: u32) -> String {
    format!("/discover/rows/staff?page={number}")
}

#[test]
fn a_list_reads_one_page_at_a_time() {
    let silo = Silo::default();
    let list = List::Row("staff".into());
    // Enough that the end of the list, where its page asks for more, is out of sight.
    silo.says(&row_page(1), 200, page(1..=80, 1, 40));
    silo.says(&row_page(2), 200, page([80, 81], 2, 40));
    silo.says(&row_page(3), 502, json!("<html>"));
    let mut w = window(&silo, Route::RequestList(list.clone()));
    assert_eq!(online::page_state(&w.rt.state), Some(Ok(())));
    w.rest();
    assert_eq!(online::page_state(&w.rt.state), None);
    let pages = |w: &Window| {
        w.requests()
            .list(&List::Row("staff".into()))
            .unwrap()
            .clone()
    };
    let count = |w: &Window| pages(w).titles.len();
    assert_eq!((count(&w), pages(&w).more), (80, true));
    // Nobody has reached the end yet.
    assert_eq!(silo.calls(&row_page(2)), 0);
    w.act(|s| {
        want_more(s, &list);
        want_more(s, &list);
        // The answer can be there as soon as this returns.
        assert!(s.requests.list(&list).unwrap().busy);
    });
    w.rest();
    assert_eq!(count(&w), 81, "one title came twice");
    assert_eq!((silo.calls(&row_page(2)), silo.calls(&row_page(3))), (1, 0));

    w.act(|s| want_more(s, &list));
    w.rest();
    assert!(pages(&w).failed && pages(&w).more && count(&w) == 81);
    assert!(w.toasts().is_empty(), "the list says it");
    w.act(|s| want_more(s, &list));
    w.rest();
    assert_eq!(silo.calls(&row_page(3)), 1, "only a press tries again");
    silo.says(&row_page(3), 200, page([82], 3, 40));
    w.act(|s| retry_more(s, &list));
    w.rest();
    assert!(!pages(&w).failed && count(&w) == 82);

    // The row is gone from the server. What was read of it stays.
    w.act(|s| want_more(s, &list));
    w.rest();
    let end = pages(&w);
    assert!(!end.more && !end.failed && end.titles.len() == 82);
    // Playing something does not send the list back to its start.
    w.act(|s| s.online.refresh());
    w.rest();
    assert_eq!((count(&w), silo.calls(&row_page(1))), (82, 1));
}

#[test]
fn empty_pages_do_not_run_on_forever() {
    let silo = Silo::default();
    let list = List::Row("staff".into());
    for number in 1..=40 {
        silo.says(&row_page(number), 200, page([], number, 40));
    }
    silo.says(&row_page(7), 200, page(1..=80, 7, 40));
    let mut w = window(&silo, Route::RequestList(list.clone()));
    w.rest();
    let read = |silo: &Silo| (1..=40).filter(|n| silo.calls(&row_page(*n)) > 0).count();
    assert_eq!(read(&silo), usize::from(DRY_PAGES));
    let pages = w.requests().list(&list).unwrap();
    assert!(pages.failed && pages.more && pages.titles.is_empty());
    w.act(|s| retry_more(s, &list));
    w.rest();
    assert_eq!(read(&silo), 7);
    assert_eq!(w.requests().list(&list).unwrap().titles.len(), 80);
}

#[test]
fn another_order_starts_over_and_drops_the_old_one() {
    let silo = Silo::default();
    let list = List::Brand(Shelf::Genre, "drama".into());
    let at = |sort: &str, media: &str, number: u32| {
        format!("/discover/browse/genre/drama?sort={sort}&page={number}&media_type={media}")
    };
    silo.says(&at("popularity", "movie", 1), 200, page([1], 1, 9));
    silo.says(&at("popularity", "movie", 2), 200, page([2], 2, 9));
    silo.says(&at("vote_average", "movie", 1), 200, page([3], 1, 1));
    let mut w = window(&silo, Route::RequestList(list.clone()));
    w.rest();
    w.act(|s| {
        want_more(s, &list);
        set_sort(s, &list, Sort::Score);
        let pages = s.requests.list(&list).unwrap();
        assert!(pages.busy && pages.titles.is_empty());
    });
    assert_eq!(online::page_state(&w.rt.state), None, "the controls stay");
    w.rest();
    let ids = |w: &Window| -> Vec<_> {
        let pages = w.requests().list(&list).unwrap();
        pages.titles.iter().map(|title| title.tmdb_id).collect()
    };
    assert_eq!(ids(&w), [3]);
    w.act(|s| set_sort(s, &list, Sort::Score));
    w.rest();
    assert_eq!(silo.calls(&at("vote_average", "movie", 1)), 1);

    // Nothing answers for series, so the list says that it failed and tries again on a press.
    w.act(|s| set_media(s, &list, Media::Series));
    w.rest();
    let pages = w.requests().list(&list).unwrap();
    assert!(pages.failed && pages.media == Media::Series && pages.titles.is_empty());
    silo.says(&at("vote_average", "series", 1), 200, page([4], 1, 1));
    w.act(|s| retry_more(s, &list));
    w.rest();
    assert_eq!(ids(&w), [4]);

    let studio = List::Brand(Shelf::Studio, "lantern".into());
    w.act(|s| set_media(s, &studio, Media::Series));
    assert!(
        w.requests().list(&studio).is_none(),
        "a studio has only films"
    );
}

/// A window on Discover with the page of film 1 opened from it.
fn film_page(silo: &Silo) -> Window {
    discover(silo);
    silo.mine(vec![]);
    silo.says(&row_page(1), 200, page([1, 9], 1, 1));
    silo.says("/detail/movie/1", 200, film_detail(1));
    let mut w = window(silo, Route::Requests);
    w.rest();
    w.act(|s| s.go(Route::RequestList(List::Row("staff".into()))));
    w.rest();
    w.act(|s| s.go(Route::Request(Media::Movie, 1)));
    w
}

#[test]
fn a_page_opens_on_its_card_and_a_request_goes_out_once() {
    let silo = Silo::default();
    let mut w = film_page(&silo);
    // Nothing has arrived yet, and the page is there.
    assert!(w.requests().title(Media::Movie, 1).is_none());
    assert_eq!(online::page_state(&w.rt.state), None);
    assert_eq!(w.requests().seed(Media::Movie, 1).unwrap().title, "Film 1");
    w.rest();
    assert_eq!(
        primary(&w.rt.state, Media::Movie, 1),
        Some(Primary::Request)
    );

    let asked = json!({"requestable": false, "following": true, "requested_by_viewer": true,
        "reason": "already_requested", "status": "pending", "state": "pending",
        "request_id": "request-1"});
    silo.says("", 201, request(1, "pending", json!({})));
    silo.says(
        "/detail/movie/1",
        200,
        with(film_detail(1), json!({"request": asked})),
    );
    let made = request(1, "pending", json!({}));
    silo.mine(vec![made.clone()]);
    let (details, mine) = (silo.calls("/detail/movie/1"), silo.calls("/mine?limit=50"));
    let seq = w.requests().seq();
    w.rt.update(|s, _| {
        create(s, Media::Movie, 1, Some(vec![1]));
        create(s, Media::Movie, 1, None);
        assert_eq!(primary(s, Media::Movie, 1), Some(Primary::Sending));
    });
    assert!(w.requests().seq() > seq);
    w.until("the answer", |s| !s.requests.mine.is_empty());
    let pending = Some(Primary::Status(Exact::Pending.into()));
    assert_eq!(primary(&w.rt.state, Media::Movie, 1), pending);
    // Every card of it knows, not only the one on this page.
    let cards = |w: &Window| {
        let r = w.requests();
        let in_row = r.rows().iter().find_map(|row| match &row.content {
            Content::Titles { titles, .. } => titles.iter().find(|t| t.tmdb_id == 1),
            Content::Brands { .. } => None,
        });
        let in_list = &r.list(&List::Row("staff".into())).unwrap().titles[0];
        [
            exact(progress_of(in_row.unwrap())),
            exact(progress_of(in_list)),
        ]
    };
    assert_eq!(cards(&w), [Some(Exact::Pending); 2]);
    w.rest();
    assert_eq!(w.toasts(), ["Request sent. It’s waiting for approval."]);
    // A film has no seasons, whatever the page passed on.
    let sent = silo.bodies();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        (&sent[0]["tmdb_id"], &sent[0]["seasons"]),
        (&json!(1), &Value::Null)
    );
    assert_eq!(sent[0]["poster_path"], "/film-1.jpg");
    assert_eq!(silo.calls("/detail/movie/1"), details + 1);
    assert_eq!(silo.calls("/mine?limit=50"), mine + 1);

    // Taking it back puts everything as it was.
    silo.says("/request-1/cancel", 200, request(1, "cancelled", json!({})));
    silo.says("/detail/movie/1", 200, film_detail(1));
    silo.mine(vec![request(1, "cancelled", json!({}))]);
    w.act(|s| cancel(s, "request-1"));
    w.rest();
    assert_eq!(
        primary(&w.rt.state, Media::Movie, 1),
        Some(Primary::Request)
    );
    assert_eq!(cards(&w), [None; 2]);
    assert_eq!(w.toasts(), ["Request cancelled"]);
}

#[test]
fn a_failed_request_is_removed_and_a_title_followed() {
    let silo = Silo::default();
    let mut w = film_page(&silo);
    silo.mine(vec![request(1, "failed", json!({}))]);
    w.act(|s| s.go(Route::MyRequests));
    w.rest();
    let own = |w: &Window| w.requests().own(Media::Movie, 1).is_some();
    assert!(own(&w));
    silo.says("/request-1", 204, json!(""));
    silo.mine(vec![]);
    w.act(|s| remove(s, "request-1"));
    w.until("the answer", |s| s.requests.mine().is_empty());
    w.rest();
    assert!(!own(&w));
    assert_eq!(w.toasts(), ["Request removed"]);

    let state = |following: bool| {
        json!({"requestable": false, "following": following, "status": "pending",
            "state": "pending", "reason": "already_requested"})
    };
    let path = "/follows/movie/1";
    silo.says(path, 200, state(true));
    let followed = with(film_detail(1), json!({"request": state(true)}));
    silo.says("/detail/movie/1", 200, followed);
    w.act(|s| follow(s, Media::Movie, 1, true));
    w.rest();
    let card = |w: &Window| w.requests().card(Media::Movie, 1).unwrap().request.clone();
    assert!(card(&w).following && can_follow(&w.rt.state, Media::Movie, 1));
    let left = with(film_detail(1), json!({"request": state(false)}));
    silo.says("/detail/movie/1", 200, left);
    w.act(|s| follow(s, Media::Movie, 1, false));
    w.rest();
    assert!(!card(&w).following);
    assert_eq!(silo.calls(path), 2);
    assert_eq!(w.toasts().len(), 2);
}

#[test]
fn a_lost_answer_is_looked_up_and_never_sent_again() {
    let silo = Silo::default();
    let mut w = film_page(&silo);
    w.rest();
    silo.says("", 502, json!("<html>"));
    let (details, mine) = (silo.calls("/detail/movie/1"), silo.calls("/mine?limit=50"));
    w.act(|s| create(s, Media::Movie, 1, None));
    w.until("the answer", |s| !s.requests.held.is_empty());
    w.rest();
    // The server knows of nothing, so this could still be under way.
    let state = |w: &Window| primary(&w.rt.state, Media::Movie, 1);
    assert_eq!(state(&w), Some(Primary::Unconfirmed));
    w.act(|s| create(s, Media::Movie, 1, None));
    w.rest();
    assert_eq!(silo.bodies().len(), 1);
    assert_eq!(silo.calls("/detail/movie/1"), details + 1);
    assert_eq!(silo.calls("/mine?limit=50"), mine + 1);
    assert_eq!(w.toasts().len(), 1);
    w.rt.frame(HOLD - 1.);
    w.rt.frame(0.001);
    assert_eq!(state(&w), Some(Primary::Unconfirmed));
    w.rt.frame(1.);
    w.rt.frame(0.001);
    assert_eq!(state(&w), Some(Primary::Request));

    // This time it had worked, and the list of requests shows it at once.
    silo.mine(vec![request(1, "processing", json!({}))]);
    w.act(|s| create(s, Media::Movie, 1, None));
    w.until("the request", |s| !s.requests.mine.is_empty());
    w.rest();
    assert!(w.requests().held.is_empty());
    assert_eq!(state(&w), Some(Primary::Status(Exact::Downloading.into())));
    assert_eq!(silo.bodies().len(), 2);
}

#[test]
fn a_conflict_lets_the_new_state_speak() {
    let silo = Silo::default();
    let mut w = film_page(&silo);
    w.rest();
    silo.says("", 409, problem("conflict"));
    let asked = json!({"requestable": false, "status": "downloading", "state": "processing",
        "reason": "already_requested"});
    let taken = with(film_detail(1), json!({"request": asked}));
    silo.says("/detail/movie/1", 200, taken);
    w.act(|s| create(s, Media::Movie, 1, None));
    w.rest();
    let state = primary(&w.rt.state, Media::Movie, 1);
    assert_eq!(state, Some(Primary::Status(Exact::Downloading.into())));
    assert!(w.toasts().is_empty());
    // Nothing explains this one, so it gets a word.
    w.act(|s| follow(s, Media::Movie, 1, true));
    silo.says("/follows/movie/1", 409, problem("conflict"));
    w.rest();
    w.act(|s| follow(s, Media::Movie, 1, true));
    w.rest();
    let said = w.toasts();
    assert!(
        said.last()
            .unwrap()
            .starts_with("Something about this request")
    );
}

#[test]
fn a_quota_shows_its_numbers() {
    let silo = Silo::default();
    let mut w = film_page(&silo);
    w.rest();
    let detail = "Request quota exceeded: 5 of 5 requests used in the last 7 days.";
    let quota = with(problem("rate_limited"), json!({"detail": detail}));
    silo.says("", 429, quota);
    w.act(|s| create(s, Media::Movie, 1, None));
    w.rest();
    assert_eq!(
        w.toasts(),
        ["You’ve used 5 of 5 requests in the last 7 days."]
    );
    assert_eq!(
        primary(&w.rt.state, Media::Movie, 1),
        Some(Primary::Request)
    );
}

#[test]
fn an_empty_choice_of_seasons_is_not_a_request_for_all() {
    let silo = Silo::default();
    silo.mine(vec![]);
    silo.says("/detail/series/201", 200, series());
    let made = with(
        series(),
        json!({"id": "7", "status": "approved", "state": "approved", "outcome": "active",
            "seasons": [2]}),
    );
    silo.says("", 201, made);
    let mut w = window(&silo, Route::Request(Media::Series, 201));
    w.rest();
    w.act(|s| create(s, Media::Series, 201, Some(vec![])));
    assert!(!w.requests().busy(Media::Series, 201));
    w.act(|s| create(s, Media::Series, 201, Some(vec![2])));
    w.until("the answer", |s| !s.requests.mine.is_empty());
    let requested: Vec<_> = seasons(&w.rt.state, 201).iter().map(|c| c.note).collect();
    assert_eq!(
        requested,
        [Some("In library"), Some("Requested"), Some("Not announced")]
    );
    assert_eq!(w.toasts(), ["Request sent"]);
    assert_eq!(silo.bodies()[0]["seasons"], json!([2]));
}

#[test]
fn a_server_without_requests_closes_their_pages() {
    let silo = Silo::default();
    let mut w = film_page(&silo);
    w.rest();
    assert!(w.requests().available());
    assert_eq!(silo.calls("/status"), 1);
    // A refusal alone hides nothing. The status decides.
    silo.says("", 403, problem("permission_denied"));
    w.act(|s| create(s, Media::Movie, 1, None));
    w.rest();
    assert!(w.requests().available());
    assert_eq!(silo.calls("/status"), 2);
    // Neither does a status that does not arrive.
    silo.says("", 409, problem("capability_disabled"));
    silo.says("/status", 503, json!({}));
    w.act(|s| create(s, Media::Movie, 1, None));
    w.rest();
    assert!(w.requests().available());
    assert_eq!(w.rt.state.route, Route::Request(Media::Movie, 1));
    silo.says(
        "/status",
        200,
        with(available(), json!({"state": "disabled"})),
    );
    w.act(|s| create(s, Media::Movie, 1, None));
    w.rest();
    assert!(!w.requests().available());
    assert_eq!(w.rt.state.route, Route::Home);
    assert!(w.rt.state.history.is_empty());
    assert_eq!(w.toasts().len(), 3);
}

#[test]
fn an_old_server_has_no_requests() {
    let silo = Silo::default();
    silo.says("/status", 404, json!({}));
    let mut w = window(&silo, Route::Home);
    w.rest();
    w.rest();
    assert!(!w.requests().available());
    assert_eq!(silo.calls("/status"), 1);
}

#[test]
fn a_download_is_looked_at_every_half_minute() {
    let silo = Silo::default();
    let download = json!({"download": {"phase": "downloading", "percent": 40}});
    silo.mine(vec![request(1, "processing", download)]);
    let mut w = window(&silo, Route::MyRequests);
    w.rest();
    let looks = || silo.calls("/mine?limit=50");
    assert_eq!(looks(), 1);
    w.rt.frame(LOOK_EVERY - 1.);
    w.rest();
    assert_eq!(looks(), 1);
    // The server is away for a moment. Nobody asked, so nobody hears about it.
    silo.says("/mine?limit=50", 503, json!({}));
    w.rt.frame(1.);
    w.rest();
    assert_eq!((looks(), w.requests().mine().len()), (2, 1));
    assert!(w.toasts().is_empty());
    silo.mine(vec![request(1, "available", json!({}))]);
    w.rt.frame(LOOK_EVERY);
    w.rest();
    assert_eq!(looks(), 3);
    assert_eq!(groups(&w.rt.state)[0].0, Group::Landed);
    w.rt.frame(LOOK_EVERY * 2.);
    w.rest();
    assert_eq!(looks(), 3, "nothing downloads any more");
}

#[test]
fn another_profile_starts_with_nothing() {
    let silo = Silo::default();
    let mut w = film_page(&silo);
    w.rest();
    silo.says("", 201, request(1, "pending", json!({})));
    w.rt.update(|s, _| {
        create(s, Media::Movie, 1, None);
        s.clear_profile();
        s.session = Session::SignedIn;
        s.route = Route::Home;
    });
    let empty = |r: &Requests| {
        r.rows().is_empty()
            && r.mine().is_empty()
            && r.lists.0.is_empty()
            && r.details.0.is_empty()
            && r.card(Media::Movie, 1).is_none()
            && !r.busy(Media::Movie, 1)
    };
    assert!(empty(w.requests()) && !w.requests().available());
    let start = Instant::now();
    while silo.bodies().is_empty() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(1));
    }
    w.rest();
    // The answer to the last profile's request goes nowhere.
    assert!(empty(w.requests()) && w.toasts().is_empty());
    assert_eq!(silo.calls("/status"), 2);
}

#[test]
fn search_finds_titles_to_request() {
    let silo = Silo::default();
    silo.says("/detail/movie/1", 200, film_detail(1));
    let query = |name: &str| format!("/search?q={name}&media_type=all&page=1");
    let here = with(film(2), json!({"availability": "available"}));
    let mut both = page([1], 1, 1);
    both["results"].as_array_mut().unwrap().push(here);
    silo.says(&query("he"), 200, page([7], 1, 1));
    silo.says(&query("heat"), 200, both);
    let mut w = window(&silo, Route::Home);
    w.rest();
    let ids = |w: &Window| -> Vec<_> { w.requests().found().iter().map(|t| t.tmdb_id).collect() };
    let write = |w: &mut Window, text: &str, header: bool| {
        w.act(|s| {
            s.search = rune::TextEdit::new(text);
            s.shell.jump = header;
        });
    };
    write(&mut w, "h", true);
    w.rt.frame(1.);
    w.rest();
    assert!(!w.requests().searching() && silo.calls(&query("h")) == 0);

    write(&mut w, "he", true);
    assert!(w.requests().searching());
    w.rt.frame(PAUSE);
    // The first answer is still on its way when the next letters come.
    w.rt.update(|s, _| s.search = rune::TextEdit::new("heat"));
    w.rest();
    assert!(ids(&w).is_empty() && w.requests().searching());
    w.rt.frame(PAUSE);
    w.rest();
    assert_eq!(
        (silo.calls(&query("he")), silo.calls(&query("heat"))),
        (1, 1)
    );
    assert_eq!(ids(&w), [1], "the other one is in the library");

    // The list under the header closes when a title opens. Its card is still the first frame.
    w.rt.click("header-jump-0");
    w.rest();
    assert_eq!(w.rt.state.route, Route::Request(Media::Movie, 1));
    assert!(w.requests().found().is_empty());
    assert!(w.requests().seed(Media::Movie, 1).is_some());
}

#[test]
fn the_search_page_keeps_its_results_for_the_way_back() {
    let silo = Silo::default();
    silo.mine(vec![]);
    silo.says("/detail/movie/1", 200, film_detail(1));
    let query = "/search?q=heat&media_type=all&page=1";
    silo.says(query, 503, json!({}));
    let mut w = window(&silo, Route::Search);
    w.rest();
    w.act(|s| s.search = rune::TextEdit::new("heat"));
    assert!(w.rt.state.online.searching, "the library is searched too");
    w.rt.frame(PAUSE);
    w.rest();
    assert!(w.requests().search_failed() && !w.requests().searching());
    silo.says(query, 200, page([1], 1, 1));
    w.act(retry_search);
    w.rt.frame(PAUSE);
    w.rest();
    assert_eq!(w.requests().found().len(), 1);

    w.act(|s| s.go(open(&s.requests.found()[0].clone())));
    w.rest();
    silo.says("", 201, request(1, "pending", json!({})));
    let asked = json!({"requestable": false, "status": "pending", "state": "pending"});
    let taken = with(film_detail(1), json!({"request": asked}));
    silo.says("/detail/movie/1", 200, taken);
    w.act(|s| create(s, Media::Movie, 1, None));
    w.rest();
    w.act(|s| {
        s.back();
    });
    let found = &w.requests().found()[0];
    assert_eq!(exact(progress_of(found)), Some(Exact::Pending));
    assert_eq!(silo.calls(query), 2);
    // Leaving for good ends the search.
    w.act(|s| {
        s.route = Route::Library(FAVOURITES.into());
        s.history.clear();
    });
    assert!(w.requests().found().is_empty());
}

#[test]
fn playing_something_refreshes_the_search_in_place() {
    let silo = Silo::default();
    let query = "/api/v2/catalog?limit=10&poster_width=320&backdrop_width=480&q=heat";
    let found = |id: &str| json!({"items": [{"content_id": id, "title": id, "type": "movie"}]});
    silo.says(query, 200, found("heat"));
    let mut w = window(&silo, Route::Search);
    w.act(|s| s.search = rune::TextEdit::new("heat"));
    w.rt.frame(PAUSE);
    w.rest();
    assert_eq!(w.rt.state.online.results, ["heat"]);
    // The search page waits behind the title that played.
    w.act(|s| {
        s.go(Route::Person("nobody".into()));
        s.online.refresh();
    });
    w.rest();
    assert_eq!(silo.calls(query), 1);
    silo.says(query, 200, found("heat-2"));
    w.act(|s| {
        s.back();
    });
    assert_eq!(w.rt.state.online.results, ["heat"]);
    w.rest();
    assert_eq!(w.rt.state.online.results, ["heat-2"]);
    w.rest();
    assert_eq!(silo.calls(query), 2);
}

#[test]
fn many_titles_make_room_for_new_ones() {
    let silo = Silo::default();
    silo.mine(vec![]);
    for id in 1..=81 {
        silo.says(&format!("/detail/movie/{id}"), 200, film_detail(id));
    }
    let mut w = window(&silo, Route::Requests);
    for id in 1..=81 {
        w.act(|s| s.route = Route::Request(Media::Movie, id));
        w.until("the title", |s| {
            s.requests.title(Media::Movie, id).is_some()
        });
        // The page before it finishes fading out, or all of them would be drawn at once.
        w.rt.frame(1.);
    }
    assert_eq!(w.requests().details.0.len(), 80);
    assert!(w.requests().title(Media::Movie, 1).is_none());
    // One that had to go is read again like a new one.
    w.act(|s| s.route = Route::Request(Media::Movie, 1));
    w.until("the title", |s| s.requests.title(Media::Movie, 1).is_some());
}

/// Only the words of the button change, so a remote stays where it is.
#[test]
fn the_remote_stays_on_the_button_while_a_request_goes_out() {
    let silo = Silo::default();
    silo.mine(vec![]);
    silo.says("/detail/movie/1", 200, film_detail(1));
    let mut w = window(&silo, Route::Request(Media::Movie, 1));
    w.act(|s| s.connection.tv_mode = true);
    w.rest();
    let focus = |w: &Window| {
        let elements = w.rt.elements();
        let focused = elements.into_iter().find(|e| e.focused && !e.exiting);
        focused.and_then(|e| e.key).unwrap_or_default()
    };
    w.rt.update(crate::ui::tv::enter);
    w.rt.frame(0.1);
    assert_eq!(focus(&w), "request-primary");

    silo.says("", 201, request(1, "pending", json!({})));
    let asked = json!({"requestable": false, "status": "pending", "state": "pending"});
    let taken = with(film_detail(1), json!({"request": asked}));
    silo.says("/detail/movie/1", 200, taken);
    // The server cannot answer while this is held.
    let held = silo.0.lock().unwrap();
    w.rt.key(rune::Key::Enter.into());
    w.rt.frame(0.001);
    let primary = |w: &Window| standing::primary(&w.rt.state, Media::Movie, 1);
    assert_eq!(primary(&w), Some(Primary::Sending));
    assert_eq!(focus(&w), "request-primary");
    drop(held);
    w.rest();
    assert!(matches!(primary(&w), Some(Primary::Status(_))));
    assert_eq!(focus(&w), "request-primary");
    // Pressing what is only there to read sends nothing.
    w.rt.key(rune::Key::Enter.into());
    w.rest();
    assert_eq!(silo.bodies().len(), 1);
}

fn signed_in(server: &Server, route: Route) -> State {
    State {
        session: Session::SignedIn,
        client: Some(
            crate::backend::client(&server.url(), "test".into())
                .unwrap()
                .as_profile("viewer", None),
        ),
        route,
        ..State::default()
    }
}

/// Discover with one series.
fn staff_pick() -> Silo {
    let silo = Silo::default();
    silo.says("/status", 200, available());
    let row = json!({"key": "staff", "page": 1, "total_pages": 1, "total_results": 1,
        "results": [series()]});
    let order = json!([{"key": "staff", "type": "mdblist", "title": "Staff picks"}]);
    silo.says(
        "/discover",
        200,
        json!({"row_order": order, "items": [row]}),
    );
    silo.mine(Vec::new());
    silo.says("/detail/series/201", 200, series());
    silo
}

/// On a television the button has the focus in the first frame of the page, before the seasons
/// are known.
#[test]
fn an_early_press_on_a_series_still_asks_for_the_seasons() {
    use crate::ui::tv::testing::Remote;
    use rune::Key;
    let silo = staff_pick();
    let server = silo.serve();
    let mut remote = Remote::new(signed_in(&server, Route::Requests));
    remote.wait(|s| !s.requests.rows().is_empty() && s.jobs.idle());
    remote.press(Key::Down);
    // The server cannot answer while this is held.
    let held = silo.0.lock().unwrap();
    remote.rt.key(Key::Enter.into());
    remote.rt.frame(0.016);
    remote.rt.frame(0.016);
    assert_eq!(remote.rt.state.route, Route::Request(Media::Series, 201));
    assert_eq!(remote.focus(), "request-primary");
    remote.press(Key::Enter);
    assert!(!remote.shows("request-seasons-send"));
    drop(held);
    remote.wait(|s| s.requests.title(Media::Series, 201).is_some() && s.jobs.idle());
    assert!(silo.bodies().is_empty(), "sent without a question");
    assert!(remote.shows("request-seasons-send"));
}

#[test]
fn a_failed_status_check_is_repeated() {
    let silo = Silo::default();
    silo.says("/status", 503, problem("dependency_unavailable"));
    silo.mine(vec![]);
    let mut w = window(&silo, Route::Home);
    w.rest();
    assert!(!w.requests().available());
    silo.says("/status", 200, available());
    w.rt.frame(ASK_AGAIN / 2.);
    w.rest();
    assert_eq!(silo.calls("/status"), 1);
    w.rt.frame(ASK_AGAIN);
    w.rest();
    assert_eq!((silo.calls("/status"), w.requests().available()), (2, true));

    // An administrator turns them off. It shows when somebody comes back to the window.
    silo.says(
        "/status",
        200,
        with(available(), json!({"allowed": false, "state": "blocked"})),
    );
    let back = |w: &mut Window| {
        w.rt.update(|s, tx| app::controller::on_focus(s, true, tx));
        w.rt.frame(0.001);
        w.rest();
    };
    back(&mut w);
    assert_eq!(silo.calls("/status"), 2, "not every time");
    w.rt.frame(STATUS_AGE);
    back(&mut w);
    assert_eq!(
        (silo.calls("/status"), w.requests().available()),
        (3, false)
    );
}

/// Back leaves a list as it was. Opened from its row again, it is read again.
#[test]
fn a_list_opened_afresh_is_read_again() {
    let silo = Silo::default();
    discover(&silo);
    silo.mine(vec![]);
    let list = List::Row("staff".into());
    silo.says(&row_page(1), 200, page([1], 1, 1));
    silo.says("/detail/movie/1", 200, film_detail(1));
    let mut w = window(&silo, Route::Requests);
    w.rest();
    w.act(|s| s.go(Route::RequestList(list.clone())));
    w.rest();
    w.act(|s| s.go(Route::Request(Media::Movie, 1)));
    w.rest();
    w.act(|s| assert!(s.back()));
    w.rest();
    assert_eq!(silo.calls(&row_page(1)), 1);

    let here = json!({"availability": "available", "library_content_id": "film",
        "request": {"requestable": false, "reason": "already_available"}});
    let mut now = page([], 1, 1);
    now["results"] = json!([with(film(1), here), film(9)]);
    silo.says(&row_page(1), 200, now);
    w.act(|s| assert!(s.back()));
    w.rest();
    w.act(|s| s.go(Route::RequestList(list.clone())));
    w.rest();
    assert_eq!(silo.calls(&row_page(1)), 2);
    let titles = &w.requests().list(&list).unwrap().titles;
    assert_eq!((titles.len(), titles[0].available), (2, true));
}

/// The search field has room for a few titles. The rest are a page away.
#[test]
fn everything_a_search_finds_is_a_list() {
    let silo = Silo::default();
    let query = |page: u32| format!("/search?q=film&media_type=all&page={page}");
    silo.says(&query(1), 200, page(1..=20, 1, 2));
    silo.says(&query(2), 200, page(21..=25, 2, 2));
    silo.says(
        "/search?q=films&media_type=all&page=1",
        200,
        page([1], 1, 1),
    );
    let mut w = window(&silo, Route::Home);
    w.rest();
    let write = |w: &mut Window, text: &str| {
        w.act(|s| {
            s.search = rune::TextEdit::new(text);
            s.shell.jump = true;
        });
        w.rt.frame(PAUSE);
        w.rest();
    };
    write(&mut w, "film");
    assert!(w.rt.find("header-jump-5").is_some() && w.rt.find("header-jump-7").is_none());
    w.rt.click("header-jump-6");
    w.rest();
    let list = List::Search("film".into());
    assert_eq!(w.rt.state.route, Route::RequestList(list.clone()));
    w.until("the second page", |s| {
        s.requests
            .list(&list)
            .is_some_and(|l| l.titles.len() == 25 && !l.more)
    });
    w.act(|s| assert!(s.back()));

    // One title is all there is.
    write(&mut w, "films");
    assert!(w.rt.find("header-jump-0").is_some() && w.rt.find("header-jump-1").is_none());
}

/// A search also finds what the library has. Back from there leads into the list as it was.
#[test]
fn back_from_the_library_keeps_a_list() {
    let silo = Silo::default();
    let query = |page: u32| format!("/search?q=film&media_type=all&page={page}");
    silo.says(&query(1), 200, page(1..=20, 1, 2));
    silo.says(&query(2), 200, page(21..=25, 2, 2));
    let list = List::Search("film".into());
    for from in [Route::Home, Route::Requests] {
        let mut w = window(&silo, from);
        w.rest();
        w.act(|s| s.go(Route::RequestList(list.clone())));
        let whole = |s: &State| s.requests.list(&list).is_some_and(|l| l.titles.len() == 25);
        w.until("the second page", whole);
        let read = silo.calls(&query(1));
        for away in [Route::Detail("film-3".into()), Route::Requests] {
            w.act(|s| s.go(away));
            w.rest();
            w.act(|s| assert!(s.back()));
            w.rest();
            assert!(whole(&w.rt.state));
            assert_eq!(silo.calls(&query(1)), read);
        }
    }
}

#[test]
fn a_list_goes_on_after_it_stopped_and_was_opened_again() {
    let silo = Silo::default();
    discover(&silo);
    silo.mine(vec![]);
    let list = List::Row("staff".into());
    silo.says(&row_page(1), 200, page(1..=20, 1, 2));
    silo.says(&row_page(2), 500, json!({}));
    let mut w = window(&silo, Route::Requests);
    w.rest();
    w.act(|s| s.go(Route::RequestList(list.clone())));
    w.until("the failure", |s| {
        s.requests.list(&list).is_some_and(|l| l.failed)
    });
    w.rest();
    silo.says(&row_page(2), 200, page(21..=30, 2, 2));
    w.act(|s| assert!(s.back()));
    w.rest();
    w.act(|s| s.go(Route::RequestList(list.clone())));
    // Nothing of the old pages is left to walk through while the first one is read.
    assert!(w.requests().list(&list).unwrap().titles.is_empty());
    w.until("the second page", |s| {
        s.requests.list(&list).is_some_and(|l| l.titles.len() == 30)
    });
}
