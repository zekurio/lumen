//! The first frame can use the last server's public colours and picture before discovery.
//! Keep only opaque cache keys here, never a server or image URL.

use rune::{Color, Pixels};
use serde::{Deserialize, Serialize};

use super::{Artwork, Client, DiskCache, Image, MAX_SIDE, cache_key, decode_bytes, publish};

#[derive(Serialize, Deserialize)]
struct Saved {
    server: String,
    accent: Option<String>,
    picture: Option<String>,
}

impl Saved {
    fn new(client: &Client, accent: Option<Color>, url: Option<&str>) -> Self {
        Self {
            server: cache_key(client.base(), ""),
            accent: accent.map(|c| c.hex()),
            picture: url
                .filter(|u| client.artwork(u).is_ok_and(|r| r.cacheable()))
                .map(|u| cache_key(client.base(), u)),
        }
    }

    fn write(&self, disk: &DiskCache) {
        if let Ok(bytes) = serde_json::to_vec(self) {
            let _ = std::fs::write(disk.dir.join("signin.json"), bytes);
        }
    }
}

#[derive(Clone, Default)]
pub struct Branding {
    pub accent: Option<Color>,
    picture: Option<Picture>,
}

#[derive(Clone)]
enum Picture {
    Cached { key: String, pixels: Pixels },
    Remote { _artwork: Artwork, image: Image },
}

impl Branding {
    /// Runs on the boot worker. Never fetch a picture on the strength of a cache entry.
    pub fn cached(base: &str) -> Option<Self> {
        Self::read(&DiskCache::open()?, base)
    }

    fn read(disk: &DiskCache, base: &str) -> Option<Self> {
        let bytes = std::fs::read(disk.dir.join("signin.json")).ok()?;
        let saved: Saved = serde_json::from_slice(&bytes).ok()?;
        if saved.server != cache_key(base, "") {
            return None;
        }
        let picture = saved.picture.and_then(|key| {
            if key.len() != 32 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let bytes = std::fs::read(disk.image_path(&key)).ok()?;
            let pixels = Pixels::new();
            publish(&pixels, decode_bytes(bytes, MAX_SIDE)?);
            Some(Picture::Cached { key, pixels })
        });
        Some(Self {
            accent: saved.accent.as_deref().and_then(rune::hex),
            picture,
        })
    }

    /// Start a new picture alongside the keyring lookup, not after it. If discovery confirms
    /// the picture already on screen, keep the same surface through the handoff.
    pub fn refresh(self, client: &Client, accent: Option<Color>, url: Option<&str>) -> Self {
        let url = url.filter(|u| !u.is_empty());
        let saved = Saved::new(client, accent, url);
        if let Some(disk) = DiskCache::open() {
            saved.write(&disk);
        }
        let picture = match self.picture {
            Some(Picture::Cached { key, pixels }) if saved.picture.as_ref() == Some(&key) => {
                Some(Picture::Cached { key, pixels })
            }
            _ => url.map(|url| {
                let artwork = Artwork::new(client);
                let image = artwork.image(url);
                image.prioritize();
                Picture::Remote {
                    _artwork: artwork,
                    image,
                }
            }),
        };
        Self { accent, picture }
    }

    pub fn pixels(&self) -> Option<Pixels> {
        match self.picture.as_ref()? {
            Picture::Cached { pixels, .. } => Some(pixels.clone()),
            Picture::Remote { image, .. } => image.pixels(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saved_accent_and_picture_belong_to_one_server() {
        let dir = crate::config::tests::TempDir::new("branding");
        let disk = DiskCache {
            dir: dir.0.clone(),
            writes: Default::default(),
            pruning: Default::default(),
        };
        let client = crate::backend::client("https://media.example.org", String::new()).unwrap();
        let base = client.base();
        let accent = rune::hex("#452de0");
        let url = "/login.png";
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(8, 6)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        disk.write(base, url, png.get_ref());
        Saved::new(&client, accent, Some(url)).write(&disk);
        assert!(Branding::read(&disk, "https://media.example.org/other").is_none());
        let warm = Branding::read(&disk, base).unwrap();
        assert_eq!(warm.accent, accent);
        assert_eq!(warm.pixels().unwrap().size(), (8, 6));
        std::fs::remove_file(disk.path_for(base, url)).unwrap();
        let evicted = Branding::read(&disk, base).unwrap();
        assert_eq!(evicted.accent, accent);
        assert!(evicted.pixels().is_none());
        let same = warm.refresh(&client, accent, Some(url));
        assert_eq!(same.pixels().unwrap().size(), (8, 6));
        let removed = same.refresh(&client, None, None);
        assert!(removed.accent.is_none() && removed.pixels().is_none());
    }

    #[test]
    fn a_signed_background_is_not_remembered() {
        let client = crate::backend::client("https://media.example.org", String::new()).unwrap();
        let saved = Saved::new(&client, None, Some("/login.png?signature=temporary"));
        assert!(saved.picture.is_none());
        let json = serde_json::to_string(&saved).unwrap();
        assert!(!json.contains("temporary") && !json.contains(client.base()));
    }
}
