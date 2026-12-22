//! Playback values shared by the desktop, server adapter and decoder.
#![forbid(unsafe_code)]
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default)]
pub struct Capabilities {
    pub keeps_hdr: bool,
}

/// One audio track. Silo's `AudioTrack`.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioTrack {
    pub index: u32,
    /// ISO 639-2 code, such as `eng` or `deu`.
    pub language: String,
    /// Codec as FFmpeg names it, such as `truehd`, `eac3` or `aac`.
    pub codec: String,
    /// Channel layout as the menu shows it, such as "7.1", "5.1" or "Stereo".
    pub layout: String,
    pub channels: u8,
    /// Carries Dolby Atmos. Silo puts this in the track's `profile`.
    pub atmos: bool,
    /// A name the file gives the track, such as "Commentary".
    pub title: Option<String>,
    pub default: bool,
}

/// One subtitle track. Silo's `VersionSubtitleTrack`.
#[derive(Clone, Debug, PartialEq)]
pub struct SubtitleTrack {
    pub index: u32,
    /// Stable if the server renumbers the downloaded tracks during a replan.
    pub stored_id: Option<String>,
    pub unavailable: bool,
    /// ISO 639-2 code, such as `eng` or `deu`.
    pub language: String,
    /// Codec as FFmpeg names it, such as `subrip`, `hdmv_pgs_subtitle` or `ass`.
    pub codec: String,
    pub forced: bool,
    pub hearing_impaired: bool,
    /// A sidecar file rather than a track inside the container.
    pub external: bool,
    pub default: bool,
}

pub enum SubtitleSource {
    None,
    Embedded(i64),
    Text { content: String, delay: f64 },
}

/// The decoder receives only the granted stream and any selected subtitle,
/// never the access token, refresh token, or profile proof.
pub struct Media {
    pub url: url::Url,
    pub original: bool,
    pub hls: bool,
    pub audio: usize,
    pub subtitle: SubtitleSource,
    pub start: f64,
    /// The Dolby Vision profile of the file, when its own video arrives untouched.
    pub dolby_vision: Option<u8>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SubtitleStyle {
    pub font: String,
    pub color: String,
    pub edge: String,
}

impl Default for SubtitleStyle {
    fn default() -> Self {
        Self {
            font: "sans-serif".into(),
            color: "white".into(),
            edge: "outline".into(),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Timeline {
    pub source_start_seconds: f64,
    pub player_start_seconds: f64,
    pub timeline_offset_seconds: f64,
    pub can_seek_anywhere: bool,
    pub seek_window_start_seconds: Option<f64>,
    pub seek_window_end_seconds: Option<f64>,
}

impl Timeline {
    pub fn source_position(self, player: f64) -> f64 {
        (player + self.timeline_offset_seconds).max(0.)
    }

    pub fn local_seek(self, source: f64) -> Option<f64> {
        let local = source - self.timeline_offset_seconds;
        let inside = self
            .seek_window_start_seconds
            .zip(self.seek_window_end_seconds)
            .is_some_and(|(lo, hi)| (lo..=hi).contains(&source));
        (local >= 0. && (self.can_seek_anywhere || inside)).then_some(local)
    }
}

/// Normalize the ISO 639 aliases used by Silo without consulting the desktop locale.
pub fn language_code(code: &str) -> &str {
    match code {
        "eng" | "en" => "en",
        "deu" | "ger" | "de" => "de",
        "fra" | "fre" | "fr" => "fr",
        "spa" | "es" => "es",
        "ita" | "it" => "it",
        "nld" | "dut" | "nl" => "nl",
        "swe" | "sv" => "sv",
        "dan" | "da" => "da",
        "nor" | "nb" | "no" => "no",
        "fin" | "fi" => "fi",
        "pol" | "pl" => "pl",
        "jpn" | "ja" => "ja",
        "kor" | "ko" => "ko",
        "zho" | "chi" | "zh" => "zh",
        "por" | "pt" => "pt",
        "rus" | "ru" => "ru",
        "tur" | "tr" => "tr",
        "ara" | "ar" => "ar",
        "und" | "" => "und",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeking_respects_source_window_and_player_origin() {
        let mut t = Timeline {
            timeline_offset_seconds: 35.,
            seek_window_start_seconds: Some(36.),
            seek_window_end_seconds: Some(42.),
            ..Default::default()
        };
        assert_eq!(t.source_position(1.), 36.);
        assert_eq!(t.local_seek(36.), Some(1.));
        assert_eq!(t.local_seek(42.), Some(7.));
        assert_eq!(t.local_seek(35.), None);
        assert_eq!(t.local_seek(43.), None);
        t.can_seek_anywhere = true;
        assert_eq!(t.local_seek(34.), None);
        assert_eq!(t.local_seek(43.), Some(8.));
        t.timeline_offset_seconds = -1.;
        assert_eq!(t.source_position(0.), 0.);
    }

    #[test]
    fn aliases_match_independently_of_display_names() {
        for code in ["deu", "ger", "de"] {
            assert_eq!(language_code(code), "de");
        }
        assert_ne!(language_code(""), language_code("off"));
        assert_eq!(language_code("x-custom"), "x-custom");
    }
}
