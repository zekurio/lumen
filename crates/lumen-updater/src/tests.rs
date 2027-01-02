use super::*;
use serde_json::json;

fn manifest(feed: Feed, version: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "schema": 1,
        "channel": feed.name(),
        "version": version,
        "publishedAt": "2025-01-03T11:00:00Z",
        "platforms": {
            "windows-x86_64": {
                "url": format!("https://github.com/zekurio/lumen/releases/download/v{version}/lumen-v{version}-x86_64-windows-setup.exe"),
                "size": 3,
                "sha256": "0".repeat(64),
            }
        }
    })).unwrap()
}

fn feeds(prefs: &Preferences, stable: &str, rc: &str, nightly: &str) -> io::Result<Check> {
    prefs.resolve(|feed| {
        let v = match feed {
            Feed::Stable => stable,
            Feed::Rc => rc,
            Feed::Nightly => nightly,
        };
        if v.is_empty() {
            return Ok(None);
        }
        feed.parse(&manifest(feed, v), Platform::Windows).map(Some)
    })
}

#[test]
fn one_rc_cycle_returns_to_stable_even_when_the_next_candidate_is_published() {
    let mut prefs = Preferences::for_install("0.0.1", None);
    let check = feeds(&prefs, "0.0.1", "0.0.2-rc.1", "").unwrap();
    assert!(check.offer.is_none());
    assert!(prefs.join(check.candidate.as_deref().unwrap()));
    let rc = feeds(&prefs, "0.0.1", "0.0.2-rc.2", "")
        .unwrap()
        .offer
        .unwrap();
    assert_eq!(rc.version(), "0.0.2-rc.2");
    let mut prefs = Preferences::for_install(&rc.version(), Some(prefs));
    assert_eq!(prefs.rc_target.as_deref(), Some("0.0.2"));
    let check = feeds(&prefs, "0.0.2", "0.0.3-rc.1", "").unwrap();
    prefs.record(&check);
    assert!(prefs.rc_target.is_none());
    assert_eq!(check.offer.unwrap().version(), "0.0.2");
    assert!(check.candidate.is_none());
    let prefs = Preferences::for_install("0.0.2", Some(prefs));
    assert!(prefs.rc_target.is_none());
    assert!(
        feeds(&prefs, "0.0.2", "0.0.2-rc.2", "")
            .unwrap()
            .candidate
            .is_none()
    );
}

#[test]
fn bootstraps_before_first_stable_and_does_not_follow_unrelated_rc() {
    let prefs = Preferences::for_install("0.0.1-rc.4", None);
    let check = feeds(&prefs, "", "0.0.1-rc.5", "").unwrap();
    assert_eq!(check.offer.unwrap().version(), "0.0.1-rc.5");
    assert!(!feeds(&prefs, "", "0.0.2-rc.1", "").unwrap().published);
    let stable = feeds(&prefs, "0.0.1", "", "").unwrap().offer.unwrap();
    assert!(!stable.downgrade());
}

#[test]
fn installer_seeds_channel_and_explicit_switch_survives_restart() {
    let v = "0.0.2-nightly.20270101.10";
    let mut prefs = Preferences::for_install(v, None);
    assert_eq!(prefs.channel, Channel::Nightly);
    assert!(
        feeds(&prefs, "", "", "0.0.2-nightly.20270101.9")
            .unwrap()
            .offer
            .is_none()
    );
    let check = feeds(&prefs, "", "0.0.2-rc.3", "0.0.2-nightly.20270101.11").unwrap();
    assert_eq!(check.offer.unwrap().version(), "0.0.2-nightly.20270101.11");
    prefs.automatic = false;
    prefs.select(Channel::Stable);
    let prefs = Preferences::for_install(v, Some(prefs));
    assert_eq!(prefs.channel, Channel::Stable);
    let offer = feeds(&prefs, "0.0.1", "", "").unwrap().offer.unwrap();
    assert!(offer.downgrade());
    let prefs = Preferences::for_install("0.0.1", Some(prefs));
    assert!(!prefs.automatic);
    let next = Preferences::for_install("0.0.2-nightly.20270102.18", Some(prefs));
    assert_eq!(next.channel, Channel::Nightly);
    assert!(!next.automatic);
}

#[test]
fn remembered_feeds_cannot_go_backwards_or_disappear() {
    let mut prefs = Preferences::for_install("1.0.0", None);
    prefs.record(&feeds(&prefs, "1.1.0", "", "").unwrap());
    assert!(feeds(&prefs, "1.0.1", "", "").is_err());
    assert!(feeds(&prefs, "", "", "").is_err());
    assert!(feeds(&prefs, "1.1.0", "", "").is_ok());
    // An optional RC check cannot suppress a valid stable update.
    let check = feeds(&prefs, "1.1.1", "bad", "").unwrap();
    assert_eq!(check.offer.unwrap().version(), "1.1.1");
}

#[test]
fn feeds_are_bound_to_the_channel_version_platform_and_asset() {
    for (feed, version) in [
        (Feed::Stable, "1.0.0-rc.1"),
        (Feed::Rc, "1.0.0-nightly.20270101.4"),
        (Feed::Nightly, "1.0.0"),
        (Feed::Nightly, "1.0.0-nightly.123"),
        (Feed::Rc, "1.0.0-rc.0"),
    ] {
        assert!(
            feed.parse(&manifest(feed, version), Platform::External)
                .is_err()
        );
    }
    let bytes = manifest(Feed::Stable, "0.1.0");
    assert!(Feed::Stable.parse(&bytes, Platform::Mac).is_err());
    let external = Feed::Stable.parse(&bytes, Platform::External).unwrap();
    assert_eq!(
        external.notes(),
        "https://github.com/zekurio/lumen/releases/tag/v0.1.0"
    );
    let wrong = String::from_utf8(bytes)
        .unwrap()
        .replace("github.com/", "github.com/other/");
    assert!(
        Feed::Stable
            .parse(wrong.as_bytes(), Platform::Windows)
            .is_err()
    );
}
