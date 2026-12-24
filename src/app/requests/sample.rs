//! Requests as a server would send them, for the tests of the pages.

use serde_json::{Value, json};

use super::*;

pub(super) fn from<T: serde::de::DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

/// A film the library lacks, open for a request.
pub(super) fn film(id: i64) -> Value {
    json!({
        "media_type": "movie", "tmdb_id": id, "title": format!("Film {id}"), "year": 2024,
        "overview": "Somebody loses something and sets out to find it.",
        "poster_path": format!("/film-{id}.jpg"), "backdrop_path": format!("/wide-{id}.jpg"),
        "release_date": "2024-03-14", "vote_average": 7.9, "availability": "missing",
        "request": {"requestable": true},
    })
}

/// Fields of the second value replace those of the first.
pub(super) fn with(mut value: Value, fields: Value) -> Value {
    let fields = fields.as_object().unwrap().clone();
    value.as_object_mut().unwrap().extend(fields);
    value
}

pub(super) fn request(id: i64, state: &str, fields: Value) -> Value {
    let outcome = match state {
        "declined" | "failed" | "cancelled" => state,
        _ => "active",
    };
    let status = match state {
        "pending" | "declined" | "cancelled" => "pending",
        "approved" => "approved",
        "available" | "partially_available" => "completed",
        _ => "downloading",
    };
    let request = json!({
        "id": format!("request-{id}"), "state": state, "outcome": outcome, "status": status,
        "seasons": [], "targets": [], "source": "direct",
        "created_at": "2026-01-02T10:00:00.000Z", "updated_at": "2026-01-02T10:00:00.000Z",
    });
    with(with(film(id), request), fields)
}

/// The series with the id 201. Its first season is in the library, the second is not, and the
/// third has not aired.
pub(super) fn series() -> Value {
    json!({
        "media_type": "series", "tmdb_id": 201, "title": "Slow Harbour", "year": 2021,
        "tagline": "Everyone leaves by sea.", "overview": "A port town keeps its secrets.",
        "poster_path": "/harbour.jpg", "backdrop_path": "/harbour-wide.jpg",
        "vote_average": 8.2, "vote_count": 5120, "genres": ["Drama", "Mystery"],
        "content_rating": "TV-MA", "networks": ["Coastline"], "creators": ["Ines Falk"],
        "number_of_seasons": 3, "number_of_episodes": 18, "status": "Returning Series",
        "availability": "missing", "request": {"requestable": true},
        "cast": [{"name": "Mara Lind", "character": "Tove", "order": 0},
                 {"name": "Jonas Reil", "character": "The pilot", "order": 1}],
        "recommendations": [film(101), film(102)],
        "seasons": [
            {"season_number": 1, "name": "Season 1", "episode_count": 8,
             "air_date": "2021-02-05", "availability": "available"},
            {"season_number": 2, "name": "Season 2", "episode_count": 10,
             "air_date": "2023-02-03", "availability": "missing"},
            {"season_number": 3, "name": "Season 3", "episode_count": 0,
             "availability": "missing"},
        ],
    })
}

/// A film with everything a page can show, by its id.
pub(super) fn film_detail(id: i64) -> Value {
    with(
        film(id),
        json!({
            "tagline": "Nothing stays lost.", "runtime": 145, "genres": ["Thriller", "Crime"],
            "vote_count": 902, "content_rating": "R", "director": "Ada Moreau",
            "cast": [{"name": "Mara Lind", "character": "Nell", "order": 0}],
            "recommendations": [film(103), film(104)],
        }),
    )
}

impl Requests {
    /// Rows, brands, lists, titles and requests in every state. A page draws them without a
    /// client. Films have ids from 101, and the series has 201.
    pub fn sample() -> Self {
        let mut r = Self {
            asked: true,
            mine_settled: true,
            status: from(json!({
                "requests_enabled": true, "allowed": true, "state": "available",
                "follow_supported": true, "remove_failed_supported": true,
                "season_requests_supported": true, "missing_seasons_requestable": true,
                "download_progress_supported": true, "discover_rows_supported": true,
            })),
            ..Self::default()
        };
        let mut films: Vec<Title> = (101..121).map(|id| from(film(id))).collect();
        films[1].request = from(json!({"requestable": false, "reason": "already_requested",
            "status": "pending", "state": "pending", "requested_by_viewer": true,
            "following": true, "request_id": "request-102"}));
        films[2].request = from(json!({"requestable": false, "reason": "already_requested",
            "status": "downloading", "state": "processing"}));
        films[3].available = true;
        films[3].library_id = Some("film-104".into());
        films[3].request = from(json!({"requestable": false, "reason": "already_available"}));
        let serial: Detail = from(series());
        let brand = |slug: &str, name: &str, more: Value| -> Brand {
            from(with(json!({"slug": slug, "display_name": name}), more))
        };
        let rows = [
            (
                "trending_movies",
                "Trending Movies",
                Content::Titles {
                    titles: films.clone(),
                    more: true,
                },
            ),
            (
                "staff",
                "Staff picks",
                Content::Titles {
                    titles: vec![serial.card.clone(), films[4].clone()],
                    more: false,
                },
            ),
            (
                "studios",
                "Studios",
                Content::Brands {
                    shelf: Shelf::Studio,
                    brands: vec![
                        brand("lantern", "Lantern", json!({})),
                        brand("north", "North Pictures", json!({})),
                    ],
                },
            ),
            (
                "genres",
                "Genres",
                Content::Brands {
                    shelf: Shelf::Genre,
                    brands: vec![
                        brand(
                            "drama",
                            "Drama",
                            json!({"gradient_from": "#1e3a5f", "gradient_to": "#0b1220",
                                "series_supported": true}),
                        ),
                        brand(
                            "horror",
                            "Horror",
                            json!({"gradient_from": "#5f1e1e", "gradient_to": "#200b0b"}),
                        ),
                    ],
                },
            ),
        ];
        r.rows = rows
            .into_iter()
            .enumerate()
            .map(|(place, (key, title, content))| Row {
                key: key.into(),
                title: title.into(),
                content,
                place,
            })
            .collect();
        for (list, name) in [
            (List::Row("trending_movies".into()), "Trending Movies"),
            (List::Brand(Shelf::Genre, "drama".into()), "Drama"),
        ] {
            let mut pages = Pages::new(&list);
            pages.name = name.into();
            pages.titles = films.clone();
            pages.more = true;
            pages.next = Some(2);
            r.lists.put(list, pages);
        }
        for detail in [from(film_detail(101)), serial] {
            let detail: Detail = detail;
            r.details.put(key(&detail.card), detail);
        }
        r.set_mine(from(json!([
            request(102, "pending", json!({})),
            request(
                103,
                "processing",
                json!({
                    "download": {"phase": "downloading", "downloads": 1, "percent": 40,
                        "bytes_total": 8_000_000_000_u64, "bytes_left": 4_800_000_000_u64,
                        "updated_at": "2026-01-02T10:00:00.000Z"},
                    "targets": [{"quality": "1080p", "status": "completed"},
                                {"quality": "2160p", "status": "downloading"}],
                })
            ),
            request(
                106,
                "declined",
                json!({"outcome_reason": "Already on order."})
            ),
            request(
                107,
                "failed",
                json!({"targets": [{"quality": "1080p", "status": "failed"}]})
            ),
            request(104, "available", json!({"library_content_id": "film-104"})),
            request(108, "cancelled", json!({})),
        ])));
        r
    }

    /// Six rows of titles before the others, more than Discover builds at once.
    pub fn lengthen(&mut self) {
        for i in 0..6 {
            let row = self.rows[i].clone();
            let key = format!("trending_movies_{i}");
            self.rows.insert(i, Row { key, ..row });
        }
        self.bump();
    }

    pub fn give_logos(&mut self) {
        for row in &mut self.rows {
            if let Content::Brands { brands, .. } = &mut row.content {
                for brand in brands {
                    let address = format!("/logo/{}.png", brand.slug);
                    brand.logo = Some(ImageRef::new(address));
                }
            }
        }
        self.bump();
    }

    /// As if another account had asked for the film.
    pub fn others(mut self, id: i64) -> Self {
        self.patch((Media::Movie, id), |card| {
            card.request = from(json!({"requestable": false, "reason": "already_requested",
                "status": "downloading", "state": "processing"}));
        });
        self
    }

    /// As if the film had arrived.
    pub fn here(mut self, id: i64) -> Self {
        self.patch((Media::Movie, id), |card| {
            card.available = true;
            card.library_id = Some(format!("film-{id}"));
            card.request = from(json!({"requestable": false, "reason": "already_available"}));
        });
        self
    }

    pub fn wordy(mut self, id: i64, words: &str) -> Self {
        self.patch((Media::Movie, id), |card| card.overview = words.into());
        self
    }

    pub fn forget_mine(&mut self) {
        self.set_mine(Vec::new());
    }

    /// As if the request had been taken back.
    pub fn take_back(&mut self, id: &str) {
        let mut mine = self.mine.clone();
        mine.retain(|request| request.id != id);
        self.set_mine(mine);
    }
}
