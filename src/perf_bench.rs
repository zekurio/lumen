//! Release-mode performance benchmark suite for hillclimbing Lumen's UX responsiveness.
//! Run with:
//!   LUMEN_BENCH_OUT=/path/to/out.json cargo test --release --locked -j 1 perf_bench::run_all -- --ignored --nocapture

mod frames;
mod live;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use crate::app::{self, Route, State};
use crate::backend::Artwork;
use crate::model::{
    CastCredit, Catalog, CrewCredit, Date, Item, Kind, Library, LibraryKind, MediaVersion, Profile,
    Rating, Section, SectionType, SortBy, SortOrder, VideoRange,
};
use crate::ui;

const SIZE: (f32, f32) = (1280.0, 720.0);

struct Stats {
    avg_ms: f64,
    p95_ms: f64,
    max_ms: f64,
    total_ms: f64,
    samples: usize,
}

fn summarize(mut samples_ns: Vec<u128>) -> Stats {
    samples_ns.sort_unstable();
    let n = samples_ns.len().max(1);
    let total_ns: u128 = samples_ns.iter().sum();
    let p95_idx = ((n as f64) * 0.95).ceil() as usize;
    let p95_ns = samples_ns[p95_idx.min(n - 1)];
    let max_ns = *samples_ns.last().unwrap_or(&0);
    Stats {
        avg_ms: (total_ns as f64 / n as f64) / 1_000_000.0,
        p95_ms: p95_ns as f64 / 1_000_000.0,
        max_ms: max_ns as f64 / 1_000_000.0,
        total_ms: total_ns as f64 / 1_000_000.0,
        samples: samples_ns.len(),
    }
}

fn read_rss_mib() -> f64 {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return 0.0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb: f64 = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0);
            return kb / 1024.0;
        }
    }
    0.0
}

fn large_catalog() -> Catalog {
    let libraries = vec![
        Library {
            id: "lib-movies".into(),
            name: "Movies".into(),
            kind: LibraryKind::Movies,
            sort_order: 0,
            total_count: 1500,
        },
        Library {
            id: "lib-series".into(),
            name: "Series".into(),
            kind: LibraryKind::Series,
            sort_order: 1,
            total_count: 150,
        },
        Library {
            id: "lib-docs".into(),
            name: "Documentaries".into(),
            kind: LibraryKind::Movies,
            sort_order: 2,
            total_count: 200,
        },
        Library {
            id: "lib-audio".into(),
            name: "Audiobooks".into(),
            kind: LibraryKind::Audiobooks,
            sort_order: 3,
            total_count: 100,
        },
    ];

    let genres_pool = [
        "Drama",
        "Sci-Fi",
        "Thriller",
        "Mystery",
        "Comedy",
        "Action",
        "Documentary",
        "Crime",
        "Fantasy",
        "Horror",
    ];
    let prefixes = [
        "The", "A", "North", "Silent", "Glass", "Winter", "Silver", "Dark", "Last", "Deep",
        "Crimson", "Broken", "Golden", "Hollow", "Bright", "Cold", "Midnight", "Amber", "Iron",
        "Velvet", "Quiet", "Shadow", "High", "Pale", "Open", "First",
    ];
    let nouns = [
        "Harbour",
        "Road",
        "Horizon",
        "Tower",
        "Garden",
        "Station",
        "Bridge",
        "Valley",
        "Shore",
        "Signal",
        "Archive",
        "Chronicle",
        "Passage",
        "Meridian",
        "Current",
        "Mirror",
        "Canyon",
        "Lantern",
        "Orchard",
        "Voyage",
        "Beacon",
        "Drift",
        "Threshold",
        "Echo",
        "Tide",
    ];

    let mut items = Vec::with_capacity(5600);

    // 1,500 movies
    for i in 0..1500u32 {
        let p = prefixes[(i as usize) % prefixes.len()];
        let n = nouns[((i as usize) / prefixes.len() + (i as usize) * 7) % nouns.len()];
        let title = format!("{p} {n} {}", i + 1);
        let mut item = Item::new(&format!("movie-{i:04}"), Kind::Movie, "lib-movies", &title);
        item.year = Some(1975 + (i % 50) as u16);
        item.added_at = Date::new(
            2020 + (i % 6) as u16,
            1 + (i % 12) as u8,
            1 + (i % 28) as u8,
        );
        item.runtime_seconds = Some(5400 + (i % 60) * 60);
        item.genres = vec![
            genres_pool[(i as usize) % genres_pool.len()].into(),
            genres_pool[((i as usize) + 3) % genres_pool.len()].into(),
        ];
        item.overview = Some(format!(
            "An atmospheric tale set along the coast as {title} unfolds over a single tense winter week."
        ));
        item.ratings = vec![Rating {
            name: "TMDB".into(),
            display: format!("{:.1}", 5.5 + (i % 40) as f32 * 0.1),
            score: 55.0 + (i % 40) as f32,
        }];
        item.versions = vec![MediaVersion {
            file_id: format!("file-movie-{i:04}"),
            resolution: if i % 3 == 0 {
                "2160p".into()
            } else {
                "1080p".into()
            },
            codec_video: "hevc".into(),
            video_range: if i % 4 == 0 {
                VideoRange::Hdr10
            } else {
                VideoRange::Sdr
            },
            duration_seconds: 5400 + (i % 60) * 60,
            edition: None,
            audio_tracks: Vec::new(),
            subtitle_tracks: Vec::new(),
            chapters: Vec::new(),
            trickplay_available: false,
            intro: None,
            credits: None,
        }];
        if i % 5 == 0 {
            item.user.played = true;
        } else if i < 12 {
            item.user.position_seconds = Some(1200 + i * 180);
            item.user.progress_updated_at = Some(1_700_000_000 + i64::from(12 - i));
        }
        if i % 7 == 0 {
            item.user.is_favorite = true;
        }
        items.push(item);
    }

    // 150 series × 3 seasons × 8 episodes = 3,750 items
    for s in 0..150u32 {
        let p = prefixes[((s as usize) * 3) % prefixes.len()];
        let n = nouns[((s as usize) * 5 + 2) % nouns.len()];
        let title = format!("{p} {n} Chronicles {}", s + 1);
        let series_id = format!("series-{s:03}");
        let mut series = Item::new(&series_id, Kind::Series, "lib-series", &title);
        series.year = Some(2015 + (s % 10) as u16);
        series.added_at = Date::new(
            2022 + (s % 4) as u16,
            1 + (s % 12) as u8,
            1 + (s % 28) as u8,
        );
        series.genres = vec![
            genres_pool[(s as usize) % genres_pool.len()].into(),
            genres_pool[((s as usize) + 2) % genres_pool.len()].into(),
        ];
        series.overview = Some(format!(
            "Across three seasons, {title} follows a small coastal community caught between old loyalties and new tides."
        ));
        series.ratings = vec![Rating {
            name: "IMDb".into(),
            display: "8.4".into(),
            score: 84.0,
        }];
        for c in 0..24u32 {
            series.cast.push(CastCredit {
                person_id: format!("person-{s}-{c}"),
                name: format!("Actor {c} Surname"),
                character: format!("Character {c}"),
                photo: None,
                order: c,
            });
        }
        for c in 0..6u32 {
            series.crew.push(CrewCredit {
                person_id: format!("crew-{s}-{c}"),
                name: format!("Crew {c} Name"),
                photo: None,
                job: if c == 0 {
                    "Creator".into()
                } else if c == 1 {
                    "Director".into()
                } else {
                    "Writer".into()
                },
            });
        }
        items.push(series);

        for sn in 1..=3u32 {
            let season_id = format!("{series_id}-s{sn:02}");
            let mut season = Item::new(
                &season_id,
                Kind::Season,
                "lib-series",
                &format!("Season {sn}"),
            );
            season.series_id = Some(series_id.clone());
            season.series_title = Some(title.clone());
            season.season_number = Some(sn);
            items.push(season);

            for ep in 1..=8u32 {
                let ep_id = format!("{season_id}-e{ep:02}");
                let mut episode = Item::new(
                    &ep_id,
                    Kind::Episode,
                    "lib-series",
                    &format!("Episode {ep} of Season {sn}"),
                );
                episode.series_id = Some(series_id.clone());
                episode.series_title = Some(title.clone());
                episode.season_id = Some(season_id.clone());
                episode.season_number = Some(sn);
                episode.episode_number = Some(ep);
                episode.runtime_seconds = Some(2880 + ep * 90);
                episode.overview = Some(format!(
                    "Episode {ep} brings unexpected revelations as events from the harbour escalate."
                ));
                episode.versions = vec![MediaVersion {
                    file_id: format!("file-{ep_id}"),
                    resolution: "2160p".into(),
                    codec_video: "hevc".into(),
                    video_range: VideoRange::DolbyVision,
                    duration_seconds: 2880 + ep * 90,
                    edition: None,
                    audio_tracks: Vec::new(),
                    subtitle_tracks: Vec::new(),
                    chapters: Vec::new(),
                    trickplay_available: false,
                    intro: None,
                    credits: None,
                }];
                if s < 10 && sn == 1 && ep <= 4 {
                    episode.user.played = true;
                    episode.user.progress_updated_at = Some(1_700_000_500 + i64::from(ep));
                } else if s == 0 && sn == 1 && ep == 5 {
                    episode.user.position_seconds = Some(1400);
                    episode.user.progress_updated_at = Some(1_700_001_000);
                }
                items.push(episode);
            }
        }
    }

    let mut sections = vec![Section {
        id: "sec-continue".into(),
        section_type: SectionType::ContinueWatching,
        title: "Continue watching".into(),
        title_key: None,
        library_id: None,
        has_more: false,
        item_ids: std::iter::once("series-000-s01-e05".to_string())
            .chain((0..12).map(|i| format!("movie-{i:04}")))
            .collect(),
    }];
    for row in 0..7usize {
        let start = row * 30;
        let ids: Vec<String> = if row % 2 == 0 {
            (start..start + 24)
                .map(|i| format!("movie-{i:04}"))
                .collect()
        } else {
            ((row * 10)..(row * 10 + 24))
                .map(|i| format!("series-{i:03}"))
                .collect()
        };
        sections.push(Section {
            id: format!("sec-row-{row}"),
            section_type: SectionType::RecentlyAdded,
            title: format!("Shelf {}", row + 1),
            title_key: None,
            library_id: Some(if row % 2 == 0 {
                "lib-movies".into()
            } else {
                "lib-series".into()
            }),
            has_more: true,
            item_ids: ids,
        });
    }

    let profiles = vec![
        Profile {
            id: "prof-1".into(),
            name: "Lena".into(),
            avatar: None,
            hue: 45.0,
            is_primary: true,
            is_child: false,
            has_pin: false,
        },
        Profile {
            id: "prof-2".into(),
            name: "Guest".into(),
            avatar: None,
            hue: 210.0,
            is_primary: false,
            is_child: false,
            has_pin: true,
        },
    ];

    Catalog::new(libraries, items, sections, profiles)
}

fn make_runtime(catalog: Catalog) -> Runtime<State> {
    let state = State {
        session: app::Session::SignedIn,
        catalog,
        route: Route::Home,
        ..State::default()
    };
    let mut rt = Runtime::new(state, ui::view, SIZE, Env::default());
    rt.poll = Some(app::poll);
    rt.on_key = Some(app::on_key);
    for f in ui::font::FILES {
        rt.add_font(*f);
    }
    rt.set_font_families(ui::font::FAMILIES.0, ui::font::FAMILIES.1);
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    rt
}

fn bench_home_scroll(catalog: &Catalog) -> Stats {
    let mut rt = make_runtime(catalog.clone());
    let mut samples = Vec::with_capacity(180);

    // 120 vertical scroll frames down and back up past the hero fold
    for i in 0..120 {
        let dy = if i < 60 { -90.0 } else { 90.0 };
        let t0 = Instant::now();
        rt.wheel(640.0, 500.0, dy);
        rt.frame(1.0 / 60.0);
        samples.push(t0.elapsed().as_nanos());
    }
    // 60 frames horizontal scroll + shelf paging
    for i in 0..60 {
        let t0 = Instant::now();
        if i == 0 {
            rt.click("home-sec-continue-next");
        } else if i == 30 {
            rt.click("home-sec-continue-prev");
        }
        rt.frame(1.0 / 60.0);
        samples.push(t0.elapsed().as_nanos());
    }
    summarize(samples)
}

fn bench_library_scroll(catalog: &Catalog) -> (Stats, Stats) {
    let mut rt = make_runtime(catalog.clone());
    rt.update(|s, _| {
        let kept = s.screens.library.kept_mut("lib-movies");
        kept.query.sort = SortBy::Title;
        kept.query.order = SortOrder::Ascending;
        s.go(Route::Library("lib-movies".into()));
    });
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }

    let mut scroll_samples = Vec::with_capacity(180);
    for i in 0..180 {
        let dy = if i < 120 { -140.0 } else { 140.0 };
        let t0 = Instant::now();
        rt.wheel(640.0, 420.0, dy);
        rt.frame(1.0 / 60.0);
        scroll_samples.push(t0.elapsed().as_nanos());
    }

    // Sort/filter/jump/menu-hover interactive commits
    let mut interactive_samples = Vec::with_capacity(40);
    for step in 0..20 {
        let t0 = Instant::now();
        rt.update(|s, _| {
            let kept = s.screens.library.kept_mut("lib-movies");
            match step % 5 {
                0 => kept.query.filter.unwatched ^= true,
                1 => kept.query.filter.uhd ^= true,
                2 => {
                    kept.query.sort = SortBy::DateAdded;
                    kept.query.order = SortOrder::Descending;
                }
                3 => {
                    kept.query.sort = SortBy::Title;
                    kept.query.order = SortOrder::Ascending;
                }
                _ => {
                    kept.query.filter = Default::default();
                }
            }
        });
        rt.frame(1.0 / 60.0);
        interactive_samples.push(t0.elapsed().as_nanos());
    }

    // Arrow key navigation inside grid
    for key in [
        "library-filters-trigger",
        "library-unwatched",
        "library-unwatched",
        "library-filters-trigger",
    ] {
        rt.click(key);
        rt.frame(1.0 / 60.0);
    }
    for _ in 0..20 {
        let t0 = Instant::now();
        rt.key(KeyEvent {
            key: Key::Right,
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        interactive_samples.push(t0.elapsed().as_nanos());
    }

    (summarize(scroll_samples), summarize(interactive_samples))
}

fn bench_detail_nav(catalog: &Catalog) -> Stats {
    let mut rt = make_runtime(catalog.clone());
    let mut samples = Vec::with_capacity(200);

    for cycle in 0..6u32 {
        let series_id = format!("series-{:03}", cycle % 4);
        // Open detail
        let t0 = Instant::now();
        rt.update(|s, _| s.go(Route::Detail(series_id.clone())));
        rt.frame(1.0 / 60.0);
        samples.push(t0.elapsed().as_nanos());

        // Scroll past hero fold (triggers solid header + pinned detail bar!)
        for _ in 0..14 {
            let t0 = Instant::now();
            rt.wheel(640.0, 420.0, -90.0);
            rt.frame(1.0 / 60.0);
            samples.push(t0.elapsed().as_nanos());
        }

        // Switch seasons while scrolled
        for sn in [2u32, 3, 1] {
            let season_id = format!("{series_id}-s{sn:02}");
            let t0 = Instant::now();
            rt.update(|s, _| {
                s.screens
                    .detail
                    .pick_season(&series_id, &series_id, &season_id);
            });
            rt.frame(1.0 / 60.0);
            samples.push(t0.elapsed().as_nanos());
        }

        // Scroll back to top
        for _ in 0..10 {
            let t0 = Instant::now();
            rt.wheel(640.0, 420.0, 120.0);
            rt.frame(1.0 / 60.0);
            samples.push(t0.elapsed().as_nanos());
        }

        // Back to Home
        let t0 = Instant::now();
        rt.update(|s, _| {
            s.back();
        });
        rt.frame(1.0 / 60.0);
        samples.push(t0.elapsed().as_nanos());
    }

    summarize(samples)
}

fn bench_search_typing(catalog: &Catalog) -> Stats {
    let mut rt = make_runtime(catalog.clone());
    let mut samples = Vec::with_capacity(48);
    let query = "winter harbo";

    // Open search
    rt.key(KeyEvent {
        key: Key::Text("k".into()),
        mods: Mods {
            ctrl: true,
            ..Mods::default()
        },
    });
    rt.frame(1.0 / 60.0);

    for ch in query.chars() {
        let t0 = Instant::now();
        rt.key(KeyEvent {
            key: Key::Text(ch.to_string()),
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        samples.push(t0.elapsed().as_nanos());
    }
    for _ in 0..6 {
        let t0 = Instant::now();
        rt.key(KeyEvent {
            key: Key::Down,
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        samples.push(t0.elapsed().as_nanos());
    }
    for _ in 0..6 {
        let t0 = Instant::now();
        rt.key(KeyEvent {
            key: Key::Backspace,
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        samples.push(t0.elapsed().as_nanos());
    }
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);

    summarize(samples)
}

/// Multi-threaded loopback HTTP server with configurable simulated RTT so parallel requests overlap.
struct ConcurrentServer {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    requests: Arc<AtomicUsize>,
}

impl ConcurrentServer {
    fn new(
        latency: Duration,
        respond: impl Fn(&str) -> (u16, Vec<u8>) + Send + Sync + 'static,
    ) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = stop.clone();
        let requests = Arc::new(AtomicUsize::new(0));
        let req_count = requests.clone();
        let respond = Arc::new(respond);
        let worker = thread::spawn(move || {
            for incoming in listener.incoming() {
                if stop_flag.load(Ordering::Acquire) {
                    break;
                }
                let Ok(mut stream) = incoming else { break };
                let respond = respond.clone();
                let req_count = req_count.clone();
                thread::spawn(move || {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let mut reader = BufReader::new(&stream);
                    let mut request = String::new();
                    if reader.read_line(&mut request).unwrap_or(0) == 0 {
                        return;
                    }
                    let mut headers = String::new();
                    while reader.read_line(&mut headers).unwrap_or(0) > 0
                        && !headers.ends_with("\r\n\r\n")
                    {}
                    let len = headers
                        .lines()
                        .find_map(|line| {
                            let (k, v) = line.split_once(':')?;
                            k.eq_ignore_ascii_case("content-length")
                                .then(|| v.trim().parse::<usize>().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    if len > 0 {
                        let mut body = vec![0u8; len];
                        let _ = reader.read_exact(&mut body);
                    }
                    let target = request.split_whitespace().nth(1).unwrap_or("/");
                    req_count.fetch_add(1, Ordering::Relaxed);
                    if !latency.is_zero() {
                        thread::sleep(latency);
                    }
                    let (status, data) = respond(target);
                    let reply = format!(
                        "HTTP/1.1 {status} OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        data.len()
                    );
                    let _ = stream
                        .write_all(reply.as_bytes())
                        .and_then(|_| stream.write_all(&data));
                });
            }
        });
        Self {
            address,
            stop,
            worker: Some(worker),
            requests,
        }
    }

    fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    fn count(&self) -> usize {
        self.requests.load(Ordering::Relaxed)
    }
}

impl Drop for ConcurrentServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = TcpStream::connect(self.address);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

fn sample_poster_png() -> Vec<u8> {
    let mut img = image::RgbaImage::new(240, 360);
    for (x, y, px) in img.enumerate_pixels_mut() {
        *px = image::Rgba([
            ((x * 3 + y) % 256) as u8,
            ((y * 2 + 40) % 256) as u8,
            ((x + y * 5) % 256) as u8,
            255,
        ]);
    }
    let mut bytes = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut bytes);
    img.write_to(&mut cursor, image::ImageFormat::Png).unwrap();
    bytes
}

struct ArtworkBench {
    cold_64_ms: f64,
    warm_restart_64_ms: f64,
    warm_restart_http_hits: usize,
    lookup_200_us: f64,
    working_set_450_hit_pct: f64,
}

fn bench_artwork() -> ArtworkBench {
    let png = Arc::new(sample_poster_png());
    let png_clone = png.clone();
    let server = ConcurrentServer::new(Duration::from_millis(12), move |_path| {
        (200, (*png_clone).clone())
    });
    let client = crate::backend::client(&server.url(), "bench-device".into())
        .unwrap()
        .as_profile("bench-profile", None);

    // 1. Cold fetch & decode of 64 posters
    let art = Artwork::new(&client);
    let urls: Vec<String> = (0..64)
        .map(|i| format!("/api/v2/artwork/bench-poster-{i}"))
        .collect();
    let t0 = Instant::now();
    let imgs: Vec<_> = urls.iter().map(|u| art.image(u)).collect();
    for img in &imgs {
        let _ = img.pixels();
    }
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if imgs
            .iter()
            .all(|img| img.pixels().is_some_and(|p| p.size().0 > 0))
        {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    let cold_64_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 2. Restarted Artwork pool (simulating restart or eviction -> tests disk cache!)
    let before_http = server.count();
    let art2 = Artwork::new(&client);
    let t0 = Instant::now();
    let imgs2: Vec<_> = urls.iter().map(|u| art2.image(u)).collect();
    for img in &imgs2 {
        let _ = img.pixels();
    }
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if imgs2
            .iter()
            .all(|img| img.pixels().is_some_and(|p| p.size().0 > 0))
        {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    let warm_restart_64_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let warm_restart_http_hits = server.count() - before_http;

    // 3. Hot lookup latency & working-set retention with 450 distinct posters
    // (exceeds baseline 384 entry cap!)
    let fast_png = png.clone();
    let fast_server = ConcurrentServer::new(Duration::ZERO, move |_| (200, (*fast_png).clone()));
    let fast_client = crate::backend::client(&fast_server.url(), "bench-device".into())
        .unwrap()
        .as_profile("bench-profile", None);
    let big_art = Artwork::new(&fast_client);
    let big_imgs: Vec<_> = (0..450)
        .map(|i| big_art.image(&format!("/api/v2/artwork/ws-{i}")))
        .collect();
    for chunk in big_imgs.chunks(64) {
        for img in chunk {
            let _ = img.pixels();
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if chunk
                .iter()
                .all(|img| img.pixels().is_some_and(|p| p.size().0 > 0))
            {
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
    // How many of the 450 items are STILL immediately ready (decoded in RAM) without re-fetch?
    let http_before_check = fast_server.count();
    let mut immediate_hits = 0usize;
    for img in &big_imgs {
        if img.pixels().is_some_and(|p| p.size().0 > 0) {
            immediate_hits += 1;
        }
    }
    let _ = http_before_check;
    let working_set_450_hit_pct = (immediate_hits as f64 / big_imgs.len() as f64) * 100.0;

    // Measure 200 hot UI-thread lookups per frame (averaged over 100 frames)
    let hot_slice = &big_imgs[250..450];
    // Ensure hot_slice is loaded
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if hot_slice
            .iter()
            .all(|img| img.pixels().is_some_and(|p| p.size().0 > 0))
        {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    let t0 = Instant::now();
    let mut guard = 0u32;
    for _ in 0..100 {
        for img in hot_slice {
            if let Some(px) = img.pixels() {
                guard = guard.wrapping_add(px.size().0);
            }
        }
    }
    std::hint::black_box(guard);
    let lookup_200_us = (t0.elapsed().as_secs_f64() * 1_000_000.0) / 100.0;

    ArtworkBench {
        cold_64_ms,
        warm_restart_64_ms,
        warm_restart_http_hits,
        lookup_200_us,
        working_set_450_hit_pct,
    }
}

struct NetworkBench {
    home_first_ms: f64,
    home_full_ms: f64,
    home_refresh_ms: f64,
    detail_series_ms: f64,
}

fn bench_network() -> NetworkBench {
    fn shelf_json(id: &str, kind: &str, offset: usize) -> serde_json::Value {
        let items: Vec<_> = (offset..offset + 20)
            .map(|n| {
                json!({
                    "content_id": format!("film-{n}"),
                    "type": "movie",
                    "title": format!("Film {n}")
                })
            })
            .collect();
        json!({
            "id": id,
            "section_type": kind,
            "featured": false,
            "title": id,
            "items": items,
            "total_count": 20
        })
    }

    let server = ConcurrentServer::new(Duration::from_millis(20), move |target| {
        let path = target.split('?').next().unwrap_or(target);
        let body = match path {
            "/api/v2/user/libraries" => json!({"items": [
                {"id": "movies", "name": "Movies", "type": "movies", "sort_order": 0},
                {"id": "series", "name": "Series", "type": "series", "sort_order": 1}
            ]}),
            "/api/v2/home/capabilities" => json!({"include_items_max": 2}),
            "/api/v2/home/layout" => json!({
                "sections": [
                    {"id": "s0"}, {"id": "s1"}, {"id": "s2"}, {"id": "s3"},
                    {"id": "s4"}, {"id": "s5"}, {"id": "s6"}, {"id": "s7"}
                ],
                "included_sections": [
                    shelf_json("s0", "continue_watching", 0),
                    shelf_json("s1", "recently_added", 20)
                ]
            }),
            "/api/v2/sections/recipes" => json!({"categories": [{"recipes": [
                {"type": "recommended", "avoid_duplicates": true}
            ]}]}),
            p if p.starts_with("/api/v2/home/sections/") => {
                let id = p
                    .strip_prefix("/api/v2/home/sections/")
                    .and_then(|s| s.strip_suffix("/items"))
                    .unwrap_or("s2");
                let idx: usize = id
                    .strip_prefix('s')
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(2);
                shelf_json(id, "recommended", idx * 20)
            }
            "/api/v2/catalog/items/show-1" => json!({
                "content_id": "show-1",
                "type": "series",
                "title": "Show One",
                "year": 2023
            }),
            "/api/v2/catalog/series/show-1/seasons" => json!({"items": [
                {"content_id": "show-1-s1", "type": "season", "title": "Season 1", "season_number": 1},
                {"content_id": "show-1-s2", "type": "season", "title": "Season 2", "season_number": 2},
                {"content_id": "show-1-s3", "type": "season", "title": "Season 3", "season_number": 3}
            ]}),
            _ => json!({}),
        };
        (200, serde_json::to_vec(&body).unwrap())
    });

    let client = crate::backend::client(&server.url(), "bench-device".into())
        .unwrap()
        .as_profile("bench-profile", None);

    // 1. First Home load (first paint + remaining shelves)
    let t0 = Instant::now();
    let home = client.home().unwrap();
    let home_first_ms = t0.elapsed().as_secs_f64() * 1000.0;
    if let Some(rem) = home.remaining {
        let _ = rem.load().unwrap();
    }
    let home_full_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 2. Home refresh (complete load on warm client)
    let t0 = Instant::now();
    let home2 = client.home().unwrap();
    if let Some(rem) = home2.remaining {
        let _ = rem.load().unwrap();
    }
    let home_refresh_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 3. Detail series load
    let t0 = Instant::now();
    let items = client.detail("show-1", "series").unwrap();
    assert_eq!(items.len(), 4);
    let detail_series_ms = t0.elapsed().as_secs_f64() * 1000.0;

    NetworkBench {
        home_first_ms,
        home_full_ms,
        home_refresh_ms,
        detail_series_ms,
    }
}

#[test]
#[ignore]
fn run_all() {
    let catalog = large_catalog();

    // Measure startup init (mpv::versions() etc.)
    let t0 = Instant::now();
    let _st = State::default();
    let startup_init_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let home = bench_home_scroll(&catalog);
    let (lib_scroll, lib_interact) = bench_library_scroll(&catalog);
    let detail = bench_detail_nav(&catalog);
    let search = bench_search_typing(&catalog);
    let art = bench_artwork();
    let net = bench_network();
    let rss_mib = read_rss_mib();

    let report = json!({
        "startup_init_ms": startup_init_ms,
        "rss_mib": rss_mib,
        "home_scroll": {
            "avg_ms": home.avg_ms,
            "p95_ms": home.p95_ms,
            "max_ms": home.max_ms,
            "total_ms": home.total_ms,
            "samples": home.samples
        },
        "library_scroll": {
            "avg_ms": lib_scroll.avg_ms,
            "p95_ms": lib_scroll.p95_ms,
            "max_ms": lib_scroll.max_ms,
            "total_ms": lib_scroll.total_ms,
            "samples": lib_scroll.samples
        },
        "library_interact": {
            "avg_ms": lib_interact.avg_ms,
            "p95_ms": lib_interact.p95_ms,
            "max_ms": lib_interact.max_ms,
            "total_ms": lib_interact.total_ms,
            "samples": lib_interact.samples
        },
        "detail_nav": {
            "avg_ms": detail.avg_ms,
            "p95_ms": detail.p95_ms,
            "max_ms": detail.max_ms,
            "total_ms": detail.total_ms,
            "samples": detail.samples
        },
        "search_typing": {
            "avg_ms": search.avg_ms,
            "p95_ms": search.p95_ms,
            "max_ms": search.max_ms,
            "total_ms": search.total_ms,
            "samples": search.samples
        },
        "artwork": {
            "cold_64_ms": art.cold_64_ms,
            "warm_restart_64_ms": art.warm_restart_64_ms,
            "warm_restart_http_hits": art.warm_restart_http_hits,
            "lookup_200_us": art.lookup_200_us,
            "working_set_450_hit_pct": art.working_set_450_hit_pct
        },
        "network": {
            "home_first_ms": net.home_first_ms,
            "home_full_ms": net.home_full_ms,
            "home_refresh_ms": net.home_refresh_ms,
            "detail_series_ms": net.detail_series_ms
        }
    });

    println!(
        "\n=== LUMEN PERF BENCH ===\n\
         startup_init:      {:7.2} ms\n\
         home_scroll:       avg {:6.3} ms | p95 {:6.3} ms | max {:6.3} ms\n\
         library_scroll:    avg {:6.3} ms | p95 {:6.3} ms | max {:6.3} ms\n\
         library_interact:  avg {:6.3} ms | p95 {:6.3} ms | max {:6.3} ms\n\
         detail_nav:        avg {:6.3} ms | p95 {:6.3} ms | max {:6.3} ms\n\
         search_typing:     avg {:6.3} ms | p95 {:6.3} ms | max {:6.3} ms\n\
         artwork cold 64:   {:7.2} ms | warm restart 64: {:7.2} ms (http: {})\n\
         artwork lookup200: {:7.2} us | 450-ws RAM hit:  {:5.1}%\n\
         net home first:    {:7.2} ms | full: {:7.2} ms | refresh: {:7.2} ms | detail: {:7.2} ms\n\
         process VmRSS:     {:7.1} MiB\n",
        startup_init_ms,
        home.avg_ms,
        home.p95_ms,
        home.max_ms,
        lib_scroll.avg_ms,
        lib_scroll.p95_ms,
        lib_scroll.max_ms,
        lib_interact.avg_ms,
        lib_interact.p95_ms,
        lib_interact.max_ms,
        detail.avg_ms,
        detail.p95_ms,
        detail.max_ms,
        search.avg_ms,
        search.p95_ms,
        search.max_ms,
        art.cold_64_ms,
        art.warm_restart_64_ms,
        art.warm_restart_http_hits,
        art.lookup_200_us,
        art.working_set_450_hit_pct,
        net.home_first_ms,
        net.home_full_ms,
        net.home_refresh_ms,
        net.detail_series_ms,
        rss_mib,
    );

    if let Ok(path) = std::env::var("LUMEN_BENCH_OUT") {
        std::fs::write(&path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    }
}
