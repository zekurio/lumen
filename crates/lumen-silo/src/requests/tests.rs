use super::*;
use crate::{auth::Credentials, test_server::Server};
use std::io::Read;
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

type Log = Arc<Mutex<Vec<String>>>;

fn client(server: &Server) -> Client {
    Client::for_test(&server.url(), "device".into())
        .unwrap()
        .as_profile("viewer", None)
}

/// Answers every call with `body` and keeps the paths it was asked for.
fn serve(status: u16, body: Value) -> (Server, Client, Log) {
    let log = Log::default();
    let calls = log.clone();
    let server = Server::new(move |target, headers, _| {
        assert!(
            headers
                .to_ascii_lowercase()
                .contains("x-profile-id: viewer")
        );
        let target = target.strip_prefix("/api/v2/requests").unwrap();
        calls.lock().unwrap().push(target.to_owned());
        (status, body.to_string().into_bytes())
    });
    let client = client(&server);
    (server, client, log)
}

fn problem(kind: &str, detail: &str) -> Value {
    json!({"type": format!("https://siloserver.org/docs/api/v2/problems/{kind}"), "detail": detail})
}

fn film(id: i64) -> Value {
    json!({"media_type": "movie", "tmdb_id": id, "title": format!("Film {id}")})
}

fn page_of(titles: Vec<Value>, page: u32, total: u32) -> Value {
    json!({"page": page, "total_pages": total, "total_results": total * 20, "results": titles})
}

fn new_request() -> NewRequest {
    let title: Title = serde_json::from_value(film(949)).unwrap();
    NewRequest::from(&title)
}

#[test]
fn an_older_server_leaves_flags_out() {
    let (_server, client, log) = serve(
        200,
        json!({"requests_enabled": true, "allowed": true, "state": "available", "new": 1}),
    );
    let status = client.request_status().unwrap();
    assert!(status.available() && !status.follow_supported);
    assert_eq!(*log.lock().unwrap(), ["/status"]);
    for off in [
        json!({"requests_enabled": true, "allowed": false, "state": "available"}),
        json!({"requests_enabled": false, "allowed": true, "state": "available"}),
        json!({"requests_enabled": true, "allowed": true, "state": "disabled"}),
        json!({}),
    ] {
        let status: Status = serde_json::from_value(off).unwrap();
        assert!(!status.available());
    }
}

#[test]
fn discover_keeps_the_server_s_order_and_drops_what_it_cannot_draw() {
    let (_server, client, _) = serve(
        200,
        json!({
            "row_order": [
                {"key": "genres", "type": "genres", "title": "Genres",
                 "title_key": "home.section.discoverGenres"},
                {"key": "failed", "type": "tmdb_list", "title": "Not in items"},
                {"key": "future", "type": "podcasts", "title": "A type of its own"},
                {"key": "empty", "type": "tmdb_list", "title": "Empty"},
                {"key": "staff", "type": "mdblist", "title": "Staff picks"},
                {"key": "popular_movies", "type": "tmdb_chart", "title": "Popular Movies"},
            ],
            "items": [
                {"key": "popular_movies", "title": "Popular Movies", "page": 1, "total_pages": 9,
                 "total_results": 180, "results": [film(1), {"media_type": "album"}, film(2)]},
                {"key": "empty", "title": "Empty", "page": 1, "total_pages": 1,
                 "total_results": 0, "results": []},
                {"key": "staff", "title": "Staff picks", "page": 1, "total_pages": 1,
                 "total_results": 1, "results": [film(3)]},
                {"key": "future", "title": "?", "page": 1, "total_pages": 1,
                 "total_results": 1, "results": [film(4)]},
            ],
        }),
    );
    let rows = client.discover_rows().unwrap();
    let keys: Vec<_> = rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(keys, ["genres", "staff", "popular_movies"]);
    assert_eq!(rows[0].content, RowContent::Brands(Shelf::Genre));
    assert_eq!(
        rows[0].heading.key().unwrap().0,
        "home.section.discoverGenres"
    );
    assert_eq!(rows[1].heading.key(), None);
    let RowContent::Titles(page) = &rows[2].content else {
        panic!("titles");
    };
    let ids: Vec<_> = page.titles.iter().map(|title| title.tmdb_id).collect();
    assert_eq!((ids, page.next, page.total), (vec![1, 2], Some(2), 180));

    let mut row = page_of(vec![film(1)], 1, 1);
    row["key"] = "trending_movies".into();
    row["title"] = "Trending Movies".into();
    let (_server, client, _) = serve(200, json!({"items": [row]}));
    let rows = client.discover_rows().unwrap();
    assert_eq!(
        (rows.len(), rows[0].heading.title.as_str()),
        (1, "Trending Movies")
    );
}

#[test]
fn pages_follow_the_server_and_stop_at_the_end() {
    for (page, total, named, next) in [
        (1, 3, None, Some(2)),
        (3, 3, None, None),
        (1, 0, None, None),
        // Several of TMDB's pages filled this one.
        (2, 40, Some(7), Some(7)),
        // Past the end, or back to where it came from.
        (2, 40, Some(41), None),
        (2, 40, Some(2), None),
        // TMDB serves nothing past 500.
        (500, 9000, None, None),
        (499, 9000, Some(501), None),
        (499, 9000, None, Some(500)),
    ] {
        let mut body = page_of(vec![film(1)], page, total);
        if let Some(named) = named {
            body["next_page"] = named.into();
        }
        body["key"] = "trending_movies".into();
        body["title"] = "Trending Movies".into();
        let (_server, client, log) = serve(200, body);
        let section = client.discover_row("trending_movies", page).unwrap();
        assert_eq!(section.page.next, next, "{page} of {total}, {named:?}");
        assert_eq!(section.heading.title, "Trending Movies");
        assert_eq!(
            *log.lock().unwrap(),
            [format!("/discover/rows/trending_movies?page={page}")]
        );
    }
}

#[test]
fn brands_are_listed_and_browsed_by_kind() {
    let list = json!({"items": [
        {"slug": "a24", "display_name": "A24", "tmdb_id": 41077,
         "logo_url": "https://image.tmdb.org/t/p/w780_filter(duotone,ffffff,bababa)/a24.png"},
        {"slug": "drama", "display_name": "Drama", "logo_url": null,
         "gradient_from": "#112233", "gradient_to": "#445566", "series_supported": true},
        {"slug": "odd", "display_name": "Odd", "logo_url": "/relative.png"},
    ]});
    let (_server, client, log) = serve(200, list);
    let brands = client.brands(Shelf::Studio).unwrap();
    client.brands(Shelf::Network).unwrap();
    client.brands(Shelf::Genre).unwrap();
    assert_eq!(
        *log.lock().unwrap(),
        [
            "/discover/studios",
            "/discover/networks",
            "/discover/genres"
        ]
    );
    assert_eq!(
        brands[0].logo.as_ref().unwrap().address(),
        "https://image.tmdb.org/t/p/w780_filter(duotone,ffffff,bababa)/a24.png"
    );
    assert_eq!(
        brands[1].gradient,
        Some(("#112233".into(), "#445566".into()))
    );
    assert!(brands[1].series && !brands[0].series);
    assert_eq!(brands[2].logo, None);

    let mut body = page_of(vec![film(1)], 2, 3);
    body["display_name"] = "Drama".into();
    let (_server, client, log) = serve(200, body);
    let page = client
        .brand(Shelf::Genre, "drama", Media::Series, Sort::Score, 2)
        .unwrap();
    assert_eq!((page.name.as_str(), page.page.next), ("Drama", Some(3)));
    client
        .brand(Shelf::Studio, "a24", Media::Movie, Sort::Newest, 1)
        .unwrap();
    assert_eq!(
        *log.lock().unwrap(),
        [
            "/discover/browse/genre/drama?sort=vote_average&page=2&media_type=series",
            "/discover/browse/studio/a24?sort=release_date&page=1"
        ]
    );
}

#[test]
fn search_asks_for_both_kinds_unless_told() {
    let (_server, client, log) = serve(200, page_of(vec![film(1)], 1, 1));
    assert_eq!(client.find_titles("a & b", None, 1).unwrap().next, None);
    client.find_titles("heat", Some(Media::Movie), 2).unwrap();
    assert_eq!(
        *log.lock().unwrap(),
        [
            "/search?q=a+%26+b&media_type=all&page=1",
            "/search?q=heat&media_type=movie&page=2"
        ]
    );
}

#[test]
fn a_title_needs_only_its_name() {
    let (_server, client, log) = serve(
        200,
        json!({"media_type": "series", "tmdb_id": 1399, "title": "Thrones"}),
    );
    let bare = client.title_detail(Media::Series, 1399).unwrap();
    assert_eq!(*log.lock().unwrap(), ["/detail/series/1399"]);
    assert_eq!(bare.card.request, Asked::default());
    assert!(!bare.card.available && bare.seasons.is_empty() && bare.runtime.is_none());

    let (_server, client, _) = serve(
        200,
        json!({
            "media_type": "series", "tmdb_id": 1399, "title": "Thrones", "year": 2011,
            "tvdb_id": 121361, "imdb_id": "tt0944947", "runtime": 0, "vote_average": 0.0,
            "poster_path": "/poster.jpg", "backdrop_path": "/../secret.jpg",
            "status": "Ended", "availability": "available", "library_content_id": "got",
            "cast": [{"name": "Emilia", "character": "", "profile_path": "/face.jpg", "order": 0},
                     {"character": "nobody"}],
            "recommendations": [film(1)],
            "request": {"requestable": false, "following": true, "requested_by_viewer": false,
                "reason": "a_new_one", "status": "somewhere", "state": "elsewhere",
                "download": {"phase": "teleporting", "downloads": 1, "percent": 40,
                    "updated_at": "2026-01-01T10:00:00.000Z",
                    "estimated_completion_at": "2026-01-01T11:00:00.000Z"}},
            "seasons": [
                {"season_number": 1, "episode_count": 10, "air_date": "2011-04-17",
                 "availability": "partial", "requested": true},
                {"season_number": 2, "availability": "lost"},
            ],
        }),
    );
    let detail = client.title_detail(Media::Series, 1399).unwrap();
    let card = &detail.card;
    assert_eq!(
        card.poster.as_ref().unwrap().address(),
        "https://image.tmdb.org/t/p/w500/poster.jpg"
    );
    assert_eq!((&card.backdrop, card.score), (&None, None));
    assert_eq!((detail.runtime, detail.tvdb_id), (None, Some(121361)));
    assert_eq!(detail.release_status.as_deref(), Some("Ended"));
    assert_eq!(detail.cast.len(), 1);
    assert_eq!(detail.cast[0].character, None);
    assert_eq!(detail.recommendations[0].tmdb_id, 1);
    assert_eq!(card.request.reason, Some(Reason::Other));
    let active = card.request.active.as_ref().unwrap();
    assert_eq!(
        (active.step, active.stage),
        (Step::Queued, Stage::Processing)
    );
    let download = active.download.as_ref().unwrap();
    assert_eq!(
        (download.phase, download.percent),
        (Phase::Downloading, Some(40))
    );
    let at = |text| OffsetDateTime::parse(text, &Rfc3339).unwrap();
    assert!(download.expected(at("2026-01-01T10:09:00Z")).is_some());
    // The report is old, and later the time has passed.
    assert!(download.expected(at("2026-01-01T10:11:00Z")).is_none());
    assert_eq!(detail.seasons[0].presence, Presence::Partial);
    assert_eq!(detail.seasons[1].presence, Presence::Missing);
    assert!(detail.seasons[0].requested && detail.seasons[1].air_date.is_none());
}

#[test]
fn only_a_plain_file_name_becomes_an_address() {
    let address = |path| image("w185", Some(path)).map(|image| image.address().to_owned());
    assert_eq!(
        address("/a-B_9.JPG").as_deref(),
        Some("https://image.tmdb.org/t/p/w185/a-B_9.JPG")
    );
    for path in [
        "",
        "/",
        "a.jpg",
        "/a.svg",
        "/.jpg",
        "/a",
        "/a/b.jpg",
        "/../a.jpg",
        "/a.jpg?x=1",
        "//evil.example/a.jpg",
        "https://evil.example/a.jpg",
    ] {
        assert_eq!(address(path), None, "{path}");
    }
    assert_eq!(address(&format!("/{}.jpg", "a".repeat(129))), None);
}

#[test]
fn a_new_request_repeats_the_page_it_was_made_from() {
    let sent = Arc::new(Mutex::new(Value::Null));
    let body = sent.clone();
    let server = Server::new(move |target, headers, data| {
        assert_eq!(target, "/api/v2/requests");
        assert!(headers.to_ascii_lowercase().contains("content-type"));
        *body.lock().unwrap() = serde_json::from_slice(data).unwrap();
        let made = json!({"id": "7", "media_type": "series", "tmdb_id": 1399, "title": "Thrones",
            "status": "pending", "outcome": "active", "state": "pending", "seasons": [1, 2],
            "source": "somewhere", "created_at": "2026-01-01T10:00:00.000Z"});
        (201, made.to_string().into_bytes())
    });
    let detail: Detail = serde_json::from_value(json!({
        "media_type": "series", "tmdb_id": 1399, "title": "Thrones", "year": 2011,
        "tvdb_id": 121361, "imdb_id": "tt0944947", "poster_path": "/p.jpg",
        "backdrop_path": "/b.jpg", "overview": "Snow.",
    }))
    .unwrap();
    let made = client(&server)
        .create_request(&NewRequest::from(&detail).seasons(Some(vec![1, 2])))
        .unwrap();
    assert_eq!((made.stage, made.seasons), (Stage::Pending, vec![1, 2]));
    assert!(made.created_at.is_some() && !made.from_watchlist);
    assert_eq!(
        *sent.lock().unwrap(),
        json!({"media_type": "series", "tmdb_id": 1399, "title": "Thrones", "year": 2011,
            "tvdb_id": 121361, "imdb_id": "tt0944947", "overview": "Snow.",
            "poster_path": "/p.jpg", "backdrop_path": "/b.jpg", "seasons": [1, 2]})
    );
    // Silo refuses fields it does not know, so an unknown value is left out.
    assert_eq!(
        json!(new_request()),
        json!({"media_type": "movie", "tmdb_id": 949, "title": "Film 949"})
    );
}

#[test]
fn an_older_request_gets_its_state_from_the_step_and_the_outcome() {
    for (status, outcome, library, stage) in [
        ("pending", "active", None, Stage::Pending),
        ("approved", "active", None, Stage::Approved),
        ("downloading", "active", None, Stage::Processing),
        ("completed", "active", None, Stage::Processing),
        ("completed", "active", Some("film"), Stage::Available),
        ("queued", "failed", None, Stage::Failed),
        ("pending", "declined", None, Stage::Declined),
        ("pending", "cancelled", None, Stage::Cancelled),
        ("a_new_one", "a_new_one", None, Stage::Processing),
    ] {
        let mut body = film(1);
        body["id"] = "1".into();
        body["status"] = status.into();
        body["outcome"] = outcome.into();
        if let Some(library) = library {
            body["library_content_id"] = library.into();
        }
        let request: MediaRequest = serde_json::from_value(body).unwrap();
        assert_eq!(request.stage, stage, "{status} {outcome}");
        let open = matches!(
            stage,
            Stage::Pending | Stage::Approved | Stage::Processing | Stage::PartiallyAvailable
        );
        assert_eq!(request.asked().active.is_some(), open, "{status} {outcome}");
    }
}

fn mine(ids: &[u32], next: Option<&str>) -> Vec<u8> {
    let items: Vec<_> = ids
        .iter()
        .map(|id| json!({"id": id.to_string(), "media_type": "movie", "tmdb_id": id, "title": "x"}))
        .collect();
    json!({"items": items, "page": {"has_more": next.is_some(), "next_cursor": next}})
        .to_string()
        .into_bytes()
}

#[test]
fn my_requests_read_every_page_and_start_over_once() {
    let mut expired = false;
    let server = Server::new(move |target, _, _| {
        let target = target.strip_prefix("/api/v2/requests/mine?limit=50");
        match target.unwrap() {
            "" => (200, mine(&[3, 2], Some("a/b"))),
            "&cursor=a%2Fb" if !expired => {
                expired = true;
                (400, problem("invalid_cursor", "").to_string().into_bytes())
            }
            "&cursor=a%2Fb" => (200, mine(&[1], None)),
            other => panic!("unexpected {other}"),
        }
    });
    let all = client(&server).my_requests().unwrap();
    let ids: Vec<_> = all.iter().map(|request| request.id.as_str()).collect();
    assert_eq!(ids, ["3", "2", "1"]);

    // Half a list would hide requests.
    for cursor in [Some("round"), None] {
        let server = Server::new(move |_, _, _| {
            let mut body: Value = serde_json::from_slice(&mine(&[1], cursor)).unwrap();
            body["page"]["has_more"] = true.into();
            (200, body.to_string().into_bytes())
        });
        assert_eq!(client(&server).my_requests(), Err(Error::Response));
    }
}

#[test]
fn a_request_is_read_cancelled_and_removed_by_its_id() {
    let log = Log::default();
    let calls = log.clone();
    let server = Server::new(move |target, _, body| {
        let sent = String::from_utf8(body.to_vec()).unwrap();
        calls.lock().unwrap().push(format!("{target} {sent}"));
        if target.ends_with("/gone") {
            return (404, problem("not_found", "").to_string().into_bytes());
        }
        let request = json!({"id": "a/b", "media_type": "movie", "tmdb_id": 1, "title": "x",
            "outcome": if sent.is_empty() { "active" } else { "cancelled" }});
        (200, request.to_string().into_bytes())
    });
    let client = client(&server);
    assert_eq!(
        client.media_request("a/b").unwrap().outcome,
        Outcome::Active
    );
    assert_eq!(
        client.cancel_request("a/b").unwrap().stage,
        Stage::Cancelled
    );
    client.remove_request("a/b").unwrap();
    // Somebody removed it first, which is as good.
    client.remove_request("gone").unwrap();
    assert_eq!(
        *log.lock().unwrap(),
        [
            "/api/v2/requests/a%2Fb ",
            "/api/v2/requests/a%2Fb/cancel {}",
            "/api/v2/requests/a%2Fb ",
            "/api/v2/requests/gone ",
        ]
    );
}

#[test]
fn refusals_say_what_went_wrong() {
    let quota = Quota {
        used: 5,
        limit: 5,
        days: 7,
    };
    for (status, body, expected) in [
        (
            409,
            problem("capability_disabled", ""),
            Rejection::RequestsOff,
        ),
        (
            409,
            problem("capability_not_configured", ""),
            Rejection::RequestsOff,
        ),
        (
            403,
            problem("permission_denied", ""),
            Rejection::RequestsBlocked,
        ),
        (409, problem("conflict", ""), Rejection::RequestConflict),
        (
            422,
            problem("validation_failed", ""),
            Rejection::RequestInvalid,
        ),
        (
            429,
            problem(
                "rate_limited",
                "Request quota exceeded: 5 of 5 requests used in the last 7 days.",
            ),
            Rejection::RequestQuota(Some(quota)),
        ),
        (
            429,
            problem("rate_limited", "No more for now."),
            Rejection::RequestQuota(None),
        ),
    ] {
        let (_server, client, log) = serve(status, body);
        assert_eq!(
            client.create_request(&new_request()),
            Err(Error::Rejected(expected))
        );
        assert_eq!(log.lock().unwrap().len(), 1);
    }
    for (status, body, expected) in [
        (
            403,
            problem("profile_verification_required", ""),
            Error::Locked,
        ),
        (404, problem("not_found", ""), Error::Status(404, None)),
        // The server itself says that it did not do it.
        (
            503,
            problem("dependency_unavailable", ""),
            Error::Status(503, None),
        ),
        (500, problem("internal_error", ""), Error::Status(500, None)),
        (403, json!({}), Error::Status(403, None)),
    ] {
        let (_server, client, _) = serve(status, body);
        assert_eq!(client.create_request(&new_request()), Err(expected));
    }
    // The same answers to any other call mean what they did before.
    let server = Server::new(|_, _, _| (409, problem("conflict", "").to_string().into_bytes()));
    assert_eq!(client(&server).unread(), Err(Error::Status(409, None)));
}

#[test]
fn a_write_without_a_clear_answer_is_left_open() {
    let open = Err(Error::Rejected(Rejection::RequestUnconfirmed));
    for (status, body) in [(502, ""), (503, "<html>"), (504, ""), (201, "{")] {
        let server = Server::new(move |_, _, _| (status, body.into()));
        let client = client(&server);
        assert_eq!(client.create_request(&new_request()), open, "{status}");
        assert_eq!(client.cancel_request("1"), open, "{status}");
        if status != 201 {
            assert_eq!(
                client.remove_request("1").map(|()| 0),
                open.clone().map(|_| 0)
            );
            // Nothing is lost by asking a second time.
            assert_eq!(
                client.follow_title(Media::Movie, 1),
                Err(Error::Status(status, None))
            );
            assert_eq!(client.request_status(), Err(Error::Status(status, None)));
        }
    }

    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let client = Client::for_test(&address, "device".into()).unwrap();
    let hangs_up = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = stream.read(&mut [0; 4096]).unwrap();
    });
    assert_eq!(client.create_request(&new_request()), open);
    hangs_up.join().unwrap();
    // Nobody listens any more, so this one never left.
    assert_eq!(
        client.create_request(&new_request()),
        Err(Error::Connection)
    );
}

#[test]
fn a_renewed_login_repeats_a_follow_and_never_a_request() {
    let log = Log::default();
    let calls = log.clone();
    let server = Server::new(move |target, headers, _| {
        if target.ends_with("/refresh") {
            let pair = json!({"access_token": "new", "refresh_token": "new2", "expires_in": 3600});
            return (200, pair.to_string().into_bytes());
        }
        calls.lock().unwrap().push(target.to_owned());
        if headers
            .to_ascii_lowercase()
            .contains("authorization: bearer old")
        {
            return (401, vec![]);
        }
        let state = json!({"requestable": false, "following": true, "reason": "already_requested",
            "status": "pending", "state": "pending"});
        (200, state.to_string().into_bytes())
    });
    let signed_in = || {
        Client::for_test(&server.url(), "device".into())
            .unwrap()
            .with_login(Credentials {
                access_token: "old".into(),
                refresh_token: "second".into(),
                expires_in: 3600,
            })
            .unwrap()
            .as_profile("viewer", None)
    };
    let refused = Error::Rejected(Rejection::RefreshedRequest);
    assert_eq!(
        signed_in().create_request(&new_request()),
        Err(refused.clone())
    );
    assert_eq!(signed_in().cancel_request("1"), Err(refused.clone()));
    assert_eq!(signed_in().remove_request("1"), Err(refused));
    assert_eq!(
        std::mem::take(&mut *log.lock().unwrap()),
        [
            "/api/v2/requests",
            "/api/v2/requests/1/cancel",
            "/api/v2/requests/1"
        ]
    );
    let asked = signed_in().follow_title(Media::Movie, 949).unwrap();
    assert!(asked.following && asked.active.is_some());
    signed_in().unfollow_title(Media::Movie, 949).unwrap();
    assert_eq!(
        *log.lock().unwrap(),
        ["/api/v2/requests/follows/movie/949"; 4]
    );
}

#[test]
fn only_a_new_request_and_discover_get_more_time() {
    let client = Client::for_test("https://media.example.org/silo", String::new()).unwrap();
    let url = |path: &[&str]| client.endpoint(path).unwrap();
    let create = url(&["requests"]);
    assert_eq!(patience(&Method::POST, &create), Some(75));
    assert_eq!(patience(&Method::GET, &create), None);
    assert_eq!(
        patience(&Method::GET, &url(&["requests", "discover"])),
        Some(45)
    );
    assert_eq!(patience(&Method::GET, &url(&["requests", "mine"])), None);
    assert_eq!(patience(&Method::GET, &url(&["requests-of-old"])), None);
    assert!(once(&Method::POST, &create) && !once(&Method::GET, &create));
    assert!(!once(
        &Method::POST,
        &url(&["catalog", "a/api/v2/requests"])
    ));
}
