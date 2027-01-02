//! Authenticate the exact bytes before parsing the manifest. The same key signs
//! SHA256SUMS.txt for people installing by hand. Feed URLs are not configurable.
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use minisign_verify::{PublicKey, Signature};
use reqwest::{StatusCode, blocking::Client};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::install::Platform;

const PUBLIC_KEY: &str = "RWShFubYbHVOiCBrFBIUoKY9RS4xvZ2hDRXpTDL3k3yiyEm5AMRJSYIV";
const FEEDS: &str = "https://raw.githubusercontent.com/zekurio/lumen/update-feeds";
const RELEASES: &str = "https://github.com/zekurio/lumen/releases";
const MAX_METADATA: u64 = 64 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Feed {
    Stable,
    Nightly,
    Rc,
}

impl Feed {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Nightly => "nightly",
            Self::Rc => "rc",
        }
    }

    fn accepts(self, v: &Version) -> bool {
        let numeric = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
        v.build.is_empty()
            && match self {
                Self::Stable => v.pre.is_empty(),
                Self::Rc => v
                    .pre
                    .strip_prefix("rc.")
                    .is_some_and(|s| numeric(s) && s != "0"),
                Self::Nightly => v
                    .pre
                    .strip_prefix("nightly.")
                    .and_then(|s| s.split_once('.'))
                    .is_some_and(|(date, run)| {
                        date.len() == 8 && numeric(date) && numeric(run) && run != "0"
                    }),
            }
    }

    pub(super) fn get(self, client: &Client, platform: Platform) -> io::Result<Option<Release>> {
        let url = format!("{FEEDS}/{}.json", self.name());
        let Some(bytes) = metadata(client, &url)? else {
            return Ok(None);
        };
        let signature = metadata(client, &format!("{url}.minisig"))?
            .ok_or_else(|| io::Error::other("missing signature"))?;
        verify(PUBLIC_KEY, &bytes, &signature)?;
        self.parse(&bytes, platform).map(Some)
    }

    pub(super) fn parse(self, bytes: &[u8], platform: Platform) -> io::Result<Release> {
        let mut m: Manifest = serde_json::from_slice(bytes)?;
        let published =
            OffsetDateTime::parse(&m.published_at, &Rfc3339).map_err(io::Error::other)?;
        if m.schema != 1
            || m.channel != self.name()
            || !self.accepts(&m.version)
            || published > OffsetDateTime::now_utc() + Duration::from_secs(3600)
        {
            return Err(io::Error::other("invalid release metadata"));
        }
        let version = m.version;
        let artifact = match platform {
            Platform::Windows => Some(("windows-x86_64", "x86_64-windows-setup.exe")),
            Platform::AppImage => Some(("linux-x86_64-appimage", "x86_64.AppImage")),
            Platform::Mac => Some(("macos-aarch64", "aarch64-macos.zip")),
            Platform::External => None,
        };
        let file = if let Some((id, suffix)) = artifact {
            let a = m
                .platforms
                .remove(id)
                .ok_or_else(|| io::Error::other("missing artifact"))?;
            if a.url != format!("{RELEASES}/download/v{version}/lumen-v{version}-{suffix}")
                || !(1..=2_147_483_648).contains(&a.size)
                || a.sha256.len() != 64
                || !a.sha256.bytes().all(|c| c.is_ascii_hexdigit())
            {
                return Err(io::Error::other("invalid release artifact"));
            }
            Some(a)
        } else {
            None
        };
        Ok(Release {
            version,
            published: published.unix_timestamp(),
            file,
            downgrade: false,
        })
    }
}

fn verify(key: &str, data: &[u8], signature: &[u8]) -> io::Result<()> {
    let key = PublicKey::from_base64(key).map_err(io::Error::other)?;
    let signature = Signature::decode(std::str::from_utf8(signature).map_err(io::Error::other)?)
        .map_err(io::Error::other)?;
    key.verify(data, &signature, false)
        .map_err(io::Error::other)
}

pub(super) fn client() -> io::Result<Client> {
    Client::builder()
        .https_only(true)
        .user_agent("Lumen updater")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(io::Error::other)
}

fn metadata(client: &Client, url: &str) -> io::Result<Option<Vec<u8>>> {
    let response = client.get(url).send().map_err(io::Error::other)?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let mut bytes = vec![];
    response
        .error_for_status()
        .map_err(io::Error::other)?
        .take(MAX_METADATA + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_METADATA {
        return Err(io::Error::other("metadata too large"));
    }
    Ok(Some(bytes))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    schema: u32,
    channel: String,
    version: Version,
    published_at: String,
    platforms: BTreeMap<String, Artifact>,
}

#[derive(Clone, Debug, Deserialize)]
struct Artifact {
    url: String,
    size: u64,
    sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Stamp {
    version: Version,
    published: i64,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub(super) version: Version,
    published: i64,
    file: Option<Artifact>,
    pub(super) downgrade: bool,
}

impl Release {
    pub(super) fn remember(
        &self,
        feed: Feed,
        seen: &mut BTreeMap<String, Stamp>,
    ) -> io::Result<()> {
        if let Some(old) = seen.get(feed.name())
            && (self.published < old.published || self.version < old.version)
        {
            return Err(io::Error::other("older release manifest"));
        }
        seen.insert(
            feed.name().into(),
            Stamp {
                version: self.version.clone(),
                published: self.published,
            },
        );
        Ok(())
    }

    pub fn version(&self) -> String {
        self.version.to_string()
    }
    pub fn downgrade(&self) -> bool {
        self.downgrade
    }
    pub fn notes(&self) -> String {
        format!("{RELEASES}/tag/v{}", self.version)
    }

    fn artifact(&self) -> io::Result<&Artifact> {
        self.file
            .as_ref()
            .ok_or_else(|| io::Error::other("external package"))
    }

    /// Progress returns false when the window has discarded this request.
    pub fn download(&self, dir: &Path, progress: impl FnMut(u8) -> bool) -> io::Result<PathBuf> {
        let file = self.artifact()?;
        let name = file.url.rsplit('/').next().unwrap(); // checked in Feed::parse
        let path = dir.join(name);
        fs::create_dir_all(dir)?;
        if let Ok(mut cached) = File::open(&path)
            && cached.metadata()?.len() == file.size
        {
            let mut hash = Sha256::new();
            io::copy(&mut cached, &mut hash)?;
            if format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&file.sha256) {
                return Ok(path);
            }
        }
        let response = client()?
            .get(&file.url)
            .timeout(Duration::from_secs(1800))
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(io::Error::other)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        file.copy_verified(response, &mut temp, progress)?;
        temp.as_file().sync_all()?;
        temp.persist(&path).map_err(|e| e.error)?;
        // Only prune our other completed payloads after a successful download.
        for entry in fs::read_dir(dir)?.flatten() {
            if entry.path() != path && entry.file_name().to_string_lossy().starts_with("lumen-v") {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(path)
    }

    pub fn launch(&self, path: &Path) -> io::Result<()> {
        crate::install::launch(path, &self.artifact()?.sha256)
    }
}

impl Artifact {
    fn copy_verified(
        &self,
        mut source: impl Read,
        mut dest: impl Write,
        mut progress: impl FnMut(u8) -> bool,
    ) -> io::Result<()> {
        let mut hash = Sha256::new();
        let mut total = 0;
        let mut buf = [0; 65536];
        let mut last = None;
        loop {
            let n = source.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > self.size {
                return Err(io::Error::other("download larger than manifest"));
            }
            hash.update(&buf[..n]);
            dest.write_all(&buf[..n])?;
            let percent = (100 * total / self.size) as u8;
            if last.replace(percent) != Some(percent) && !progress(percent) {
                return Err(io::Error::other("download cancelled"));
            }
        }
        if total != self.size
            || !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&self.sha256)
        {
            return Err(io::Error::other("release download did not match manifest"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detached_signature_covers_the_exact_feed_bytes() {
        // Generated with a disposable Minisign Ed25519 key, not the release key.
        let key = "RWSnqnO5EEXQtDZ6Vx3laNG+cG3/awPGDUvfjTH9RUijgM9d7o2nQwC/";
        let signature = b"untrusted comment: signature from minisign secret key
RUSnqnO5EEXQtPYN6nD+3RVRpHkavgDRWmFSJVWBNmiQtwgbAX6oe/NCDxyUSwQULotDubTnJ3IXSxbdEWriGn7j9WXP8z+/GQE=
trusted comment: Lumen manifest test
3WhCwCpmT5bXY+khPIkBjL1YHP/ZG5m+WLS+9mpjnRtAiW2cq8Oso/Zi5g4JwT0RBTZi+9+y/r9b3qziP2gGCA==\n";
        verify(key, b"test manifest", signature).unwrap();
        assert!(verify(key, b"test manifest\n", signature).is_err());
        assert!(verify(PUBLIC_KEY, b"test manifest", signature).is_err());
        assert!(PublicKey::from_base64(PUBLIC_KEY).is_ok());
    }

    #[test]
    fn artifact_requires_exact_size_and_digest_and_can_be_cancelled() {
        let a = Artifact {
            size: 3,
            url: String::new(),
            sha256: format!("{:x}", Sha256::digest(b"abc")),
        };
        let mut bytes = vec![];
        a.copy_verified(&b"abc"[..], &mut bytes, |p| p == 100)
            .unwrap();
        assert_eq!(bytes, b"abc");
        for bad in ["ab", "abc!", "xyz"] {
            assert!(
                a.copy_verified(bad.as_bytes(), io::sink(), |_| true)
                    .is_err()
            );
        }
        assert!(a.copy_verified(&b"abc"[..], io::sink(), |_| false).is_err());
    }
}
