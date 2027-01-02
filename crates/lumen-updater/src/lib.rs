//! Release policy shared by interactive and background update checks. No Silo
//! credentials or account state belong here. All I/O is blocking, for workers only.
#![forbid(unsafe_code)]

mod feed;
pub mod install;

use std::collections::BTreeMap;
use std::io;

use semver::Version;
use serde::{Deserialize, Serialize};

pub use feed::Release;
use feed::{Feed, Stamp};
use install::Platform;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Stable,
    Nightly,
}

/// One selection per installation, independent of server and active profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferences {
    installed: Version,
    pub channel: Channel,
    pub rc_target: Option<String>,
    pub automatic: bool,
    #[serde(default)]
    seen: BTreeMap<String, Stamp>,
}

#[derive(Debug)]
pub struct Check {
    pub offer: Option<Release>,
    pub candidate: Option<String>,
    /// A feed may not have been published yet, notably before the first stable.
    pub published: bool,
    seen: BTreeMap<String, Stamp>,
}

fn target(v: &Version) -> Version {
    Version::new(v.major, v.minor, v.patch)
}

fn defaults(v: &Version) -> (Channel, Option<String>) {
    if v.pre.starts_with("nightly.") {
        (Channel::Nightly, None)
    } else {
        (
            Channel::Stable,
            v.pre.starts_with("rc.").then(|| target(v).to_string()),
        )
    }
}

impl Preferences {
    /// A newly installed build carries its own channel. A pending switch on
    /// the *same* build survives app restarts, including leaving an RC early.
    pub fn for_install(version: &str, previous: Option<Self>) -> Self {
        let installed = Version::parse(version).expect("Cargo package version");
        let (channel, rc_target) = defaults(&installed);
        if let Some(mut prefs) = previous {
            if prefs.installed != installed {
                prefs.installed = installed;
                prefs.channel = channel;
                prefs.rc_target = rc_target;
            }
            return prefs;
        }
        Self {
            installed,
            channel,
            rc_target,
            automatic: true,
            seen: BTreeMap::new(),
        }
    }

    pub fn select(&mut self, channel: Channel) {
        self.channel = channel;
        self.rc_target = None;
    }

    pub fn join(&mut self, candidate: &str) -> bool {
        let Ok(version) = Version::parse(candidate) else {
            return false;
        };
        if self.channel != Channel::Stable
            || !version.pre.starts_with("rc.")
            || version <= self.installed
        {
            return false;
        }
        self.rc_target = Some(target(&version).to_string());
        true
    }

    pub fn record(&mut self, check: &Check) {
        self.seen.clone_from(&check.seen);
        // Graduation happens at publication, even if the user defers installation.
        if check
            .offer
            .as_ref()
            .is_some_and(|r| r.version.pre.is_empty())
        {
            self.rc_target = None;
        }
    }

    pub fn check(&self, platform: Platform) -> io::Result<Check> {
        let client = feed::client()?;
        self.resolve(|feed| feed.get(&client, platform))
    }

    fn resolve(
        &self,
        mut fetch: impl FnMut(Feed) -> io::Result<Option<Release>>,
    ) -> io::Result<Check> {
        let mut seen = self.seen.clone();
        let mut get = |feed: Feed| -> io::Result<Option<Release>> {
            let release = fetch(feed)?;
            if let Some(r) = &release {
                r.remember(feed, &mut seen)?;
            } else if seen.contains_key(feed.name()) {
                return Err(io::Error::other("published feed disappeared"));
            }
            Ok(release)
        };
        let mut candidate = None;
        let selected = match self.channel {
            Channel::Nightly => get(Feed::Nightly)?,
            Channel::Stable => {
                let stable = get(Feed::Stable)?;
                // A missing or temporarily unavailable optional RC feed must
                // never block stable updates. A subscribed RC is not optional.
                let graduated = self.rc_target.as_ref().is_some_and(|t| {
                    stable
                        .as_ref()
                        .is_some_and(|s| Version::parse(t).is_ok_and(|v| s.version >= v))
                });
                if graduated {
                    stable
                } else if let Some(t) = &self.rc_target {
                    get(Feed::Rc)?.filter(|r| target(&r.version).to_string() == *t)
                } else {
                    if let Ok(Some(rc)) = get(Feed::Rc)
                        && rc.version > self.installed
                        && stable.as_ref().is_none_or(|s| rc.version > s.version)
                    {
                        candidate = Some(rc.version.to_string());
                    }
                    stable
                }
            }
        };
        let published = selected.is_some();
        let switching = defaults(&self.installed) != (self.channel, self.rc_target.clone());
        let offer = selected
            .filter(|r| r.version > self.installed || (switching && r.version < self.installed))
            .map(|mut r| {
                r.downgrade = r.version < self.installed;
                r
            });
        Ok(Check {
            offer,
            candidate,
            published,
            seen,
        })
    }
}

#[cfg(test)]
mod tests;
