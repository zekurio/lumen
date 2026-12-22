//! The exact strings the boards show, built from model values. Views call these rather than
//! formatting numbers themselves, so every screen writes a runtime or an episode the same way.

use super::{Date, TimeOfDay};
use crate::i18n::{code, later, tr, trf};

const MONTHS_SHORT: [&str; 12] = [
    later("months.jan"),
    later("months.feb"),
    later("months.mar"),
    later("months.apr"),
    later("months.may"),
    later("months.jun"),
    later("months.jul"),
    later("months.aug"),
    later("months.sep"),
    later("months.oct"),
    later("months.nov"),
    later("months.dec"),
];
const MONTHS_LONG: [&str; 12] = [
    later("months.january"),
    later("months.february"),
    later("months.march"),
    later("months.april"),
    later("months.may"),
    later("months.june"),
    later("months.july"),
    later("months.august"),
    later("months.september"),
    later("months.october"),
    later("months.november"),
    later("months.december"),
];

/// Whole minutes, rounded to the nearest, and never zero for a length above zero.
fn minutes(seconds: u32) -> u32 {
    let m = (seconds + 30) / 60;
    if seconds > 0 { m.max(1) } else { 0 }
}

fn hours_minutes(total: u32) -> String {
    match (total / 60, total % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// A length: "49 min", "1 h 52 min" or "2 h".
pub fn runtime(seconds: u32) -> String {
    hours_minutes(minutes(seconds))
}

/// Time still to play: "18 min left" or "1 h 12 min left".
pub fn remaining(seconds: u32) -> String {
    trf!("time.left", time = hours_minutes(minutes(seconds)))
}

/// A playhead or a total, as the player writes it: "29:44", "47:56" or "1:02:03".
// No view uses this yet. The player's controls format their own times.
#[allow(dead_code)]
pub fn timecode(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// When playback ends if it runs on from now: "Ends at 22:14". Wraps past midnight.
pub fn ends_at(now: TimeOfDay, remaining_seconds: u32) -> String {
    let start = u32::from(now.hour) * 3600 + u32::from(now.minute) * 60;
    let end = (start + remaining_seconds) % 86_400;
    let time = format!("{}:{:02}", end / 3600, end / 60 % 60);
    trf!("time.ends_at", time)
}

/// An episode, short: "S2 E7".
pub fn episode_code(season: u32, episode: u32) -> String {
    format!("S{season} E{episode}")
}

/// An episode, spelled out as the home hero writes it: "Season 2, episode 7".
pub fn episode_long(season: u32, episode: u32) -> String {
    trf!("item.season_episode", season, episode)
}

/// The name of a season tab: "Season 2", or "Specials" for season 0.
pub fn season_name(number: u32) -> String {
    if number == 0 {
        tr("item.specials").to_owned()
    } else {
        trf!("item.season", number)
    }
}

/// The years a series ran: "2021 to 2024", "2021" when it fits in one year, "Since 2021" while
/// it runs with no last year known.
pub fn year_range(start: u16, end: Option<u16>) -> String {
    match end {
        Some(end) if end != start => trf!("item.years", start, end),
        Some(_) => start.to_string(),
        None => trf!("item.since", year = start),
    }
}

/// A number with its thousands apart: "1,204", or "1.204" in German.
pub fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(if code() == "en" { ',' } else { '.' });
        }
        out.push(c);
    }
    out
}

/// A count with its noun, already in the window's language: "3 seasons", "1,204 films".
pub fn count(n: u32, one: &str, many: &str) -> String {
    format!("{} {}", thousands(n), if n == 1 { one } else { many })
}

/// The line beside the season tabs: "8 episodes, 6 watched". Leaves out the second part when
/// nothing is watched.
pub fn season_progress(episodes: u32, watched: u32) -> String {
    let base = count(episodes, tr("units.episode"), tr("units.episodes"));
    if watched == 0 {
        base
    } else if watched >= episodes {
        trf!("item.all_watched", episodes = base)
    } else {
        trf!("item.some_watched", episodes = base, watched)
    }
}

/// A past date as an episode row writes it: "21 Feb 2023".
pub fn date(d: Date) -> String {
    let month = MONTHS_SHORT[usize::from(d.month.clamp(1, 12)) - 1];
    trf!("time.date", day = d.day, month = tr(month), year = d.year,)
}

/// A future air date: "Airs 14 March". The month is spelled out and the year left off.
pub fn airs(d: Date) -> String {
    let month = MONTHS_LONG[usize::from(d.month.clamp(1, 12)) - 1];
    trf!("time.airs", day = d.day, month = tr(month))
}

/// The language name a menu shows for an ISO 639 code, in that language. Unknown codes come
/// back in capitals.
pub fn language(code: &str) -> &str {
    match code {
        "eng" | "en" => "English",
        "deu" | "ger" | "de" => "Deutsch",
        "fra" | "fre" | "fr" => "Français",
        "spa" | "es" => "Español",
        "ita" | "it" => "Italiano",
        "nld" | "dut" | "nl" => "Nederlands",
        "swe" | "sv" => "Svenska",
        "dan" | "da" => "Dansk",
        "nor" | "nb" | "no" => "Norsk",
        "fin" | "fi" => "Suomi",
        "pol" | "pl" => "Polski",
        "jpn" | "ja" => "日本語",
        "kor" | "ko" => "한국어",
        "zho" | "chi" | "zh" => "中文",
        "por" | "pt" => "Português",
        "rus" | "ru" => "Русский",
        "tur" | "tr" => "Türkçe",
        "ara" | "ar" => "العربية",
        "und" | "" => tr("item.unknown"),
        other => other,
    }
}

/// A video codec as the version card writes it: "HEVC", "H.264", "AV1".
pub fn video_codec(codec: &str) -> String {
    match codec {
        "hevc" | "h265" => "HEVC".to_owned(),
        "h264" | "avc" => "H.264".to_owned(),
        "av1" => "AV1".to_owned(),
        "vp9" => "VP9".to_owned(),
        "mpeg2video" => "MPEG-2".to_owned(),
        other => other.to_uppercase(),
    }
}

/// An audio codec as the version card writes it: "TrueHD", "DD+", "DTS-HD MA".
pub fn audio_codec(codec: &str) -> String {
    match codec.trim().to_ascii_lowercase().as_str() {
        name if name.starts_with("pcm_") => "PCM".to_owned(),
        "truehd" => "TrueHD".to_owned(),
        "eac3" => "DD+".to_owned(),
        "ac3" => "DD".to_owned(),
        "dts" => "DTS".to_owned(),
        "dtshd" | "dts-hd ma" => "DTS-HD MA".to_owned(),
        "aac" => "AAC".to_owned(),
        "flac" => "FLAC".to_owned(),
        "opus" => "Opus".to_owned(),
        "mp3" => "MP3".to_owned(),
        other => other.to_uppercase(),
    }
}

/// A subtitle format as the end of a menu row writes it: "SRT", "PGS", "ASS".
pub fn subtitle_codec(codec: &str) -> String {
    match codec {
        "subrip" | "srt" => "SRT".to_owned(),
        "hdmv_pgs_subtitle" | "pgs" | "pgssub" => "PGS".to_owned(),
        "ass" | "ssa" => "ASS".to_owned(),
        "webvtt" | "vtt" => "VTT".to_owned(),
        "dvd_subtitle" | "vobsub" => "VobSub".to_owned(),
        other => other.to_uppercase(),
    }
}
