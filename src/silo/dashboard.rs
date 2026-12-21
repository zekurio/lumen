//! Read-only dashboard for a primary profile. Statistics and live playback
//! have separate grants. Neither one implies permission to read the other.

use super::{Client, Error, Result};
use serde::Deserialize;

#[derive(Default)]
pub struct Dashboard {
    pub sessions: Option<Sessions>,
    pub stats: Option<Stats>,
    pub activity: Option<Activity>,
    pub incomplete: bool,
}

#[derive(Deserialize)]
pub struct Sessions {
    pub count: u64,
    pub items: Vec<Session>,
}

#[derive(Deserialize)]
pub struct Session {
    pub media_title: String,
    pub series_title: Option<String>,
    pub season_number: Option<u32>,
    pub episode_number: Option<u32>,
    pub is_paused: bool,
}

#[derive(Deserialize)]
pub struct Stats {
    pub total_movies: u64,
    pub total_shows: u64,
    pub total_files: u64,
    pub total_storage_bytes: u64,
}

pub struct Activity {
    pub profiles_active_24h: u64,
    pub buckets: [Bucket; 24],
}

#[derive(Default)]
pub struct Bucket {
    pub hour: String,
    pub direct: u64,
    pub remux: u64,
    pub transcode: u64,
}

// Use the reported window to keep empty hours in place and include every
// sample even when the server returns more than one per hour.
#[derive(Deserialize)]
struct Window {
    from: String,
    profiles_active_24h: u64,
    buckets: Vec<Sample>,
}

#[derive(Deserialize)]
struct Sample {
    hour: String,
    direct: u32,
    remux: u32,
    transcode: u32,
}

impl Window {
    fn hourly(self) -> Result<Activity> {
        use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};
        let parse = |s: &str| OffsetDateTime::parse(s, &Rfc3339).map_err(|_| Error::Response);
        let start = parse(&self.from)?;
        let mut buckets: [Bucket; 24] = std::array::from_fn(|i| {
            let at = start + Duration::hours(i as i64);
            Bucket {
                hour: format!("{:02}:{:02}", at.hour(), at.minute()),
                ..Default::default()
            }
        });
        for sample in self.buckets {
            let elapsed = parse(&sample.hour)? - start;
            let b = &mut buckets[elapsed.whole_hours().clamp(0, 23) as usize];
            b.direct += u64::from(sample.direct);
            b.remux += u64::from(sample.remux);
            b.transcode += u64::from(sample.transcode);
        }
        Ok(Activity {
            profiles_active_24h: self.profiles_active_24h,
            buckets,
        })
    }
}

impl Dashboard {
    // Drop old results on a revoked grant. Keep working sections available
    // if a server lacks one endpoint or a refresh partially fails.
    fn optional<T>(&mut self, result: Result<T>) -> Result<Option<T>> {
        match result {
            Ok(data) => Ok(Some(data)),
            Err(Error::Status(403 | 404, _)) => Ok(None),
            Err(error @ (Error::Locked | Error::Expired)) => Err(error),
            Err(_) => {
                self.incomplete = true;
                Ok(None)
            }
        }
    }
}

impl Client {
    pub fn dashboard(&self) -> Result<Dashboard> {
        #[derive(Deserialize)]
        struct Access {
            available: bool,
            allowed: bool,
            summary: bool,
        }
        #[derive(Deserialize)]
        struct Features {
            state: String,
            allowed: bool,
            playback_activity: bool,
        }
        let mut data = Dashboard::default();
        if let Some(access) =
            data.optional(self.get::<Access>(&["admin", "sessions", "capabilities"], &[]))?
            && access.available
            && access.allowed
            && access.summary
        {
            data.sessions =
                data.optional(self.get(&["admin", "sessions", "summary"], &[("limit", "5")]))?;
        }
        if let Some(features) =
            data.optional(self.get::<Features>(&["admin", "dashboard", "capabilities"], &[]))?
            && features.allowed
            && features.state == "available"
        {
            data.stats = data.optional(self.get(&["admin", "stats"], &[]))?;
            if features.playback_activity {
                data.activity = data.optional(
                    self.get::<Window>(
                        &["admin", "stats", "playback-activity"],
                        &[("hours", "24")],
                    )
                    .and_then(Window::hourly),
                )?;
            }
        }
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::silo::test_server::Server;
    use serde_json::json;

    #[test]
    fn dashboard_and_live_session_access_are_independent() {
        for (summary, stats, history) in [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (true, true, true),
        ] {
            let server = Server::new(move |path, _, _| {
                let body = match path {
                    "/api/v2/admin/sessions/capabilities" => {
                        json!({"available":true,"allowed":summary,"summary":true})
                    }
                    "/api/v2/admin/sessions/summary?limit=5" if summary => {
                        json!({"count":7,"items":[{"media_title":"North","is_paused":true}]})
                    }
                    "/api/v2/admin/dashboard/capabilities" => {
                        json!({"state":"available","allowed":stats,"playback_activity":history})
                    }
                    "/api/v2/admin/stats" if stats => {
                        json!({"total_movies":67,"total_shows":32,"total_files":788,"total_storage_bytes":2300000000000_u64})
                    }
                    "/api/v2/admin/stats/playback-activity?hours=24" if history => {
                        json!({"from":"2026-03-01T00:00:00Z","profiles_active_24h":1,"buckets":[
                            {"hour":"2026-03-01T10:30:00Z","direct":2,"remux":0,"transcode":1},
                            {"hour":"2026-03-01T10:00:00Z","direct":1,"remux":0,"transcode":0}
                        ]})
                    }
                    _ => panic!("unexpected request {path}"),
                };
                (200, serde_json::to_vec(&body).unwrap())
            });
            let client = Client::new(&server.url(), "device".into())
                .unwrap()
                .as_profile("primary", None);
            let data = client.dashboard().unwrap();
            assert!(!data.incomplete);
            assert_eq!(
                data.sessions.map(|v| (v.count, v.items[0].is_paused)),
                summary.then_some((7, true))
            );
            assert_eq!(data.stats.map(|v| v.total_movies), stats.then_some(67));
            assert_eq!(
                data.activity
                    .map(|v| (v.buckets[0].direct, v.buckets[10].direct)),
                history.then_some((0, 3))
            );
        }
    }
}
