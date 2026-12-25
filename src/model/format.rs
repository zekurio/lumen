//! The exact strings the boards show, built from model values. Views call these rather than
//! formatting numbers themselves, so every screen writes a runtime or an episode the same way.

use time::OffsetDateTime;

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

/// How long ago something happened: "Just now", "5 min ago", "3 h ago", "Yesterday" or
/// "4 days ago". From a week on it is the date. Days are counted in the time zone of `now`.
pub fn ago(at: OffsetDateTime, now: OffsetDateTime) -> String {
    let at = at.to_offset(now.offset());
    let minutes = (now - at).whole_minutes();
    if minutes < 1 {
        return tr("time.just_now").to_owned();
    }
    if minutes < 60 {
        return trf!("time.minutes_ago", minutes);
    }
    if minutes < 24 * 60 {
        return trf!("time.hours_ago", hours = minutes / 60);
    }
    match (now.date() - at.date()).whole_days() {
        ..=1 => tr("time.yesterday").to_owned(),
        days @ 2..7 => trf!("time.days_ago", days),
        _ => date(Date::new(
            u16::try_from(at.year()).unwrap_or_default(),
            at.month().into(),
            at.day(),
        )),
    }
}

/// A future air date: "Airs 14 March". The month is spelled out and the year left off.
pub fn airs(d: Date) -> String {
    let month = MONTHS_LONG[usize::from(d.month.clamp(1, 12)) - 1];
    trf!("time.airs", day = d.day, month = tr(month))
}

/// The languages [`language`] has a name for, for a list to pick one from.
pub const LANGUAGES: [&str; 18] = [
    "en", "de", "fr", "es", "it", "nl", "sv", "da", "no", "fi", "pl", "ja", "ko", "zh", "pt", "ru",
    "tr", "ar",
];

/// The native name of a track language, falling back to its code.
pub fn language(code: &str) -> &str {
    match lumen_media::language_code(code) {
        "en" => "English",
        "de" => "Deutsch",
        "fr" => "Français",
        "es" => "Español",
        "it" => "Italiano",
        "nl" => "Nederlands",
        "sv" => "Svenska",
        "da" => "Dansk",
        "no" => "Norsk",
        "fi" => "Suomi",
        "pl" => "Polski",
        "ja" => "日本語",
        "ko" => "한국어",
        "zh" => "中文",
        "pt" => "Português",
        "ru" => "Русский",
        "tr" => "Türkçe",
        "ar" => "العربية",
        "cn" => "廣東話",
        "cs" => "Čeština",
        "sk" => "Slovenčina",
        "hu" => "Magyar",
        "ro" => "Română",
        "bg" => "Български",
        "uk" => "Українська",
        "hr" => "Hrvatski",
        "sr" => "Srpski",
        "sl" => "Slovenščina",
        "el" => "Ελληνικά",
        "he" => "עברית",
        "fa" => "فارسی",
        "hi" => "हिन्दी",
        "ta" => "தமிழ்",
        "te" => "తెలుగు",
        "th" => "ไทย",
        "vi" => "Tiếng Việt",
        "id" => "Bahasa Indonesia",
        "ms" => "Bahasa Melayu",
        "is" => "Íslenska",
        "et" => "Eesti",
        "lv" => "Latviešu",
        "lt" => "Lietuvių",
        "ca" => "Català",
        "und" => tr("item.unknown"),
        other => other,
    }
}

/// The native name of what a tag such as "pt-br" stands for: "Português (BR)".
pub fn language_tag(tag: &str) -> String {
    match tag.split_once('-') {
        Some((code, region)) => format!("{} ({})", language(code), region.to_uppercase()),
        None => language(tag).to_owned(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use time::format_description::well_known::Rfc3339;

    #[test]
    fn a_recent_time_is_relative_and_an_older_one_a_date() {
        let read = |s: &str| OffsetDateTime::parse(s, &Rfc3339).unwrap();
        let now = read("2026-12-23T00:30:00+01:00");
        for (at, said) in [
            // A server whose clock runs ahead.
            ("2026-12-22T23:31:00.000Z", "Just now"),
            ("2026-12-22T23:29:30.000Z", "Just now"),
            ("2026-12-22T22:31:00.000Z", "59 min ago"),
            ("2026-12-22T22:30:00.000Z", "1 h ago"),
            ("2026-12-21T23:31:00.000Z", "23 h ago"),
            ("2026-12-21T23:30:00.000Z", "Yesterday"),
            // Already the 21st in the window's time zone.
            ("2026-12-20T23:10:00.000Z", "2 days ago"),
            ("2026-12-16T23:10:00.000Z", "6 days ago"),
            ("2026-12-15T23:10:00.000Z", "16 Dec 2026"),
        ] {
            assert_eq!(ago(read(at), now), said, "{at}");
        }
    }
}
