//! Desktop presentation of catalogue records.
use crate::i18n::{self, tr, trf};
pub use lumen_catalog::*;
#[cfg(any(debug_assertions, test))]
pub mod fixtures;
pub mod format;
#[cfg(test)]
mod tests;

/// One line of the billing block: a role and the names alongside it.
#[derive(Clone, Debug, PartialEq)]
pub struct BillingLine<'a> {
    /// Such as "Created by", "Starring" or "Music by".
    pub job: &'static str,
    pub names: Vec<&'a str>,
}

/// How many cast names the billing block shows after "Starring".
const STARRING: usize = 3;

pub trait PlayMethodText {
    /// The playback method shown in the video quality menu.
    fn label(self) -> &'static str;
    /// "Direct play on this device", as the version card reads.
    #[cfg(test)]
    fn on_this_device(self) -> String;
}
impl PlayMethodText for PlayMethod {
    fn label(self) -> &'static str {
        match self {
            PlayMethod::DirectPlay => tr("method.direct_play"),
            PlayMethod::DirectStream => tr("method.direct_stream"),
            PlayMethod::Transcode => tr("method.transcode"),
        }
    }
    #[cfg(test)]
    fn on_this_device(self) -> String {
        format!("{} on this device", self.label())
    }
}

pub trait ItemText {
    /// "S2 E7" for an episode.
    fn episode_code(&self) -> Option<String>;
    /// The line under a continue watching tile: "S1 E4, 31 min left", "1 h 12 min left" or
    /// "Next up: S3 E1".
    #[cfg(test)]
    fn continue_line(&self) -> String;
    /// The button that plays an episode: "Resume S2 E7" or "Play S2 E8".
    fn play_label(&self) -> String;
    /// The player's second line: "S2 E7, The Breakwater".
    fn player_subtitle(&self) -> Option<String>;
    /// The hero's episode line: "Season 2, episode 7".
    fn episode_long(&self) -> Option<String>;
    /// The trailing line of an episode row: "49 min", "18 min left" or "Airs 14 March".
    fn row_length(&self) -> String;
    /// The air or release date as an episode row writes it: "21 Feb 2023". `None` for an
    /// upcoming episode, whose date is already in `row_length`.
    fn row_date(&self) -> Option<String>;
}
impl ItemText for Item {
    fn episode_code(&self) -> Option<String> {
        Some(format::episode_code(
            self.season_number?,
            self.episode_number?,
        ))
    }
    #[cfg(test)]
    fn continue_line(&self) -> String {
        match (self.remaining_seconds(), self.episode_code()) {
            (Some(left), Some(code)) => format!("{code}, {}", format::remaining(left)),
            (Some(left), None) => format::remaining(left),
            (None, Some(code)) => format!("Next up: {code}"),
            (None, None) => String::new(),
        }
    }
    fn play_label(&self) -> String {
        match (self.is_in_progress(), self.episode_code()) {
            (true, Some(code)) => trf!("item.resume_code", code),
            (false, Some(code)) => trf!("item.play_code", code),
            (true, None) => tr("common.resume").to_owned(),
            (false, None) => tr("common.play").to_owned(),
        }
    }
    fn player_subtitle(&self) -> Option<String> {
        Some(format!("{}, {}", self.episode_code()?, self.title))
    }
    fn episode_long(&self) -> Option<String> {
        Some(format::episode_long(
            self.season_number?,
            self.episode_number?,
        ))
    }
    fn row_length(&self) -> String {
        match self.availability {
            Availability::Upcoming => self
                .release_date
                .map(format::airs)
                .unwrap_or_else(|| tr("item.coming_soon").to_owned()),
            Availability::Missing => tr("item.missing").to_owned(),
            Availability::Available => match (self.remaining_seconds(), self.duration_seconds()) {
                (Some(left), _) => format::remaining(left),
                (None, Some(len)) => format::runtime(len),
                (None, None) => String::new(),
            },
        }
    }
    fn row_date(&self) -> Option<String> {
        if self.availability == Availability::Upcoming {
            return None;
        }
        self.release_date.map(format::date)
    }
}

pub trait MediaVersionText {
    /// The same edition and video description in the card and the picker.
    fn label(&self) -> String;
    /// "2160p Dolby Vision, HEVC".
    fn video_label(&self) -> String;
    /// "Subtitles: English, Deutsch", each language once, in track order.
    fn subtitles_line(&self) -> Option<String>;
}
impl MediaVersionText for MediaVersion {
    fn label(&self) -> String {
        match &self.edition {
            Some(edition) => format!("{edition}, {}", self.video_label()),
            None => self.video_label(),
        }
    }
    fn video_label(&self) -> String {
        let range = match self.video_range {
            VideoRange::Sdr => "",
            VideoRange::Hdr10 => " HDR10",
            VideoRange::Hdr10Plus => " HDR10+",
            VideoRange::Hlg => " HLG",
            VideoRange::DolbyVision => " Dolby Vision",
        };
        format!(
            "{}{range}, {}",
            self.resolution,
            format::video_codec(&self.codec_video)
        )
    }
    fn subtitles_line(&self) -> Option<String> {
        let mut langs: Vec<&str> = Vec::new();
        for track in &self.subtitle_tracks {
            let name = format::language(&track.language);
            if !langs.contains(&name) {
                langs.push(name);
            }
        }
        (!langs.is_empty()).then(|| trf!("item.subtitles", languages = langs.join(", ")))
    }
}

pub trait AudioTrackText {
    /// "TrueHD 7.1 Atmos, English", as the version card and the audio menu write it.
    fn label(&self) -> String;
}
impl AudioTrackText for AudioTrack {
    fn label(&self) -> String {
        let atmos = if self.atmos { " Atmos" } else { "" };
        let mut out = format!(
            "{} {}{atmos}, {}",
            audio_codec(&self.codec),
            self.layout,
            format::language(&self.language)
        );
        if let Some(title) = &self.title {
            out.push_str(", ");
            out.push_str(title);
        }
        out
    }
}

pub trait SubtitleTrackText {
    /// "English", "English SDH" or "Deutsch (forced)", as the subtitle menu writes it.
    fn label(&self) -> String;
    /// "SRT" or "PGS", the format at the end of a subtitle menu row.
    fn format_label(&self) -> String;
}
impl SubtitleTrackText for SubtitleTrack {
    fn label(&self) -> String {
        let mut out = format::language(&self.language).to_owned();
        if self.hearing_impaired {
            out.push_str(" SDH");
        }
        if self.forced {
            out = trf!("item.forced", language = out);
        }
        out
    }
    fn format_label(&self) -> String {
        format::subtitle_codec(&self.codec)
    }
}

pub trait SectionText {
    /// The heading in the window's language, or in the server's words without a translation.
    fn heading(&self) -> String;
}
impl SectionText for Section {
    fn heading(&self) -> String {
        self.title_key
            .as_ref()
            .and_then(|(key, values)| i18n::keyed(key, values))
            .unwrap_or_else(|| self.title.clone())
    }
}

pub trait SortByText {
    /// The menu item, such as "Date added".
    fn label(self) -> &'static str;
}
impl SortByText for SortBy {
    fn label(self) -> &'static str {
        match self {
            SortBy::DateAdded => tr("sort.added"),
            SortBy::Title => tr("sort.title"),
            SortBy::ReleaseDate => tr("sort.release"),
            SortBy::Rating => tr("sort.rating"),
            SortBy::Runtime => tr("sort.runtime"),
            SortBy::Random => tr("sort.random"),
        }
    }
}

pub trait SortOrderText {
    /// The menu item for this direction under a sort, such as "Newest first" or "A to Z".
    fn label(self, by: SortBy) -> &'static str;
}
impl SortOrderText for SortOrder {
    fn label(self, by: SortBy) -> &'static str {
        use SortOrder::*;
        match (by, self) {
            (SortBy::Title, Ascending) => tr("sort.title_up"),
            (SortBy::Title, Descending) => tr("sort.title_down"),
            (SortBy::Rating, Descending) => tr("sort.rating_down"),
            (SortBy::Rating, Ascending) => tr("sort.rating_up"),
            (SortBy::Runtime, Descending) => tr("sort.runtime_down"),
            (SortBy::Runtime, Ascending) => tr("sort.runtime_up"),
            (_, Descending) => tr("sort.newest"),
            (_, Ascending) => tr("sort.oldest"),
        }
    }
}

pub trait CatalogText {
    /// The facts line under a title, one entry per span: "2021 to 2024", "3 seasons",
    /// "FSK 12", "Drama, Mystery" for a series; year, runtime, rating and genres for a film.
    fn facts(&self, item: &Item) -> Vec<String>;
    /// The billing block, in the order the board sets it: created by, directed by, starring,
    /// read by, written by, music by, studios and networks. Omit empty rows.
    fn billing<'a>(&self, item: &'a Item) -> Vec<BillingLine<'a>>;
}
impl CatalogText for Catalog {
    fn facts(&self, item: &Item) -> Vec<String> {
        let mut out = Vec::new();
        match item.kind {
            Kind::Series => {
                if let Some(start) = item.year {
                    out.push(format::year_range(start, item.end_year));
                }
                let n = self.season_count(&item.id);
                if n > 0 {
                    out.push(format::count(n, tr("units.season"), tr("units.seasons")));
                }
            }
            Kind::Episode => {
                if let Some(d) = item.release_date {
                    out.push(format::date(d));
                }
                if let Some(len) = item.duration_seconds() {
                    out.push(format::runtime(len));
                }
            }
            _ => {
                if let Some(y) = item.year {
                    out.push(y.to_string());
                }
                if let Some(len) = item.duration_seconds() {
                    out.push(format::runtime(len));
                }
            }
        }
        if let Some(r) = &item.content_rating {
            out.push(r.clone());
        }
        if !item.genres.is_empty() {
            out.push(item.genres.join(", "));
        }
        out
    }
    fn billing<'a>(&self, item: &'a Item) -> Vec<BillingLine<'a>> {
        let crew = |jobs: &[&str]| -> Vec<&'a str> {
            let mut names: Vec<&'a str> = Vec::new();
            for c in &item.crew {
                if jobs.contains(&c.job.as_str()) && !names.contains(&c.name.as_str()) {
                    names.push(&c.name);
                }
            }
            names
        };
        let mut cast: Vec<_> = item.cast.iter().collect();
        cast.sort_by_key(|c| c.order);
        let starring: Vec<&'a str> = cast
            .iter()
            .take(STARRING)
            .map(|c| c.name.as_str())
            .collect();
        // Lead production credits keep this short even on a co-production
        // with a long list of distributors and regional networks.
        let primary = |names: &'a [String]| {
            names
                .iter()
                .map(|name| name.trim())
                .find(|name| !name.is_empty())
                .into_iter()
                .collect()
        };
        let lines = [
            (tr("credits.created_by"), crew(&["Creator"])),
            (tr("credits.directed_by"), crew(&["Director"])),
            (tr("credits.starring"), starring),
            (tr("credits.read_by"), crew(&["Narrator"])),
            (
                tr("credits.written_by"),
                crew(&["Author", "Writer", "Screenplay"]),
            ),
            (
                tr("credits.music_by"),
                crew(&["Original Music Composer", "Composer"]),
            ),
            (tr("credits.studio"), primary(&item.studios)),
            (tr("credits.network"), primary(&item.networks)),
        ];
        lines
            .into_iter()
            .filter(|(_, names)| !names.is_empty())
            .map(|(job, names)| BillingLine { job, names })
            .collect()
    }
}
