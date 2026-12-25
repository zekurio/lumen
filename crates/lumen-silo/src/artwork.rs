//! Only unsigned images of the server and of TMDB may enter the desktop disk cache.
use crate::{Client, Result};
use reqwest::Url;

pub struct ArtworkRequest<'a> {
    client: &'a Client,
    url: Url,
}

impl Client {
    pub fn artwork(&self, address: &str) -> Result<ArtworkRequest<'_>> {
        Ok(ArtworkRequest {
            client: self,
            url: self.resolve(address)?,
        })
    }
}

impl ArtworkRequest<'_> {
    pub fn fetch(self) -> Result<Vec<u8>> {
        self.client.bytes(self.url, 12 * 1024 * 1024)
    }
    /// Never persist external presigned URLs or query strings carrying auth/signature parameters.
    pub fn cacheable(&self) -> bool {
        let Self { client, url } = self;
        // The titles of the request pages. Anyone can read these.
        if url.scheme() == "https"
            && url.host_str() == Some("image.tmdb.org")
            && url.path().starts_with("/t/p/")
        {
            return url.query().is_none();
        }
        if !client.same_site(url) {
            return false;
        }
        if let Some(query) = url.query() {
            let lower = query.to_ascii_lowercase();
            for forbidden in [
                "token",
                "sig",
                "signature",
                "expires",
                "auth",
                "grant",
                "key=",
            ] {
                if lower.contains(forbidden) {
                    return false;
                }
            }
        }
        true
    }
}
#[test]
fn disk_cache_excludes_external_and_signed_artwork() {
    let client = Client::for_test("https://media.example.org", "device".into()).unwrap();
    for address in [
        "/posters/1",
        "https://image.tmdb.org/t/p/w500/abc.jpg",
        "https://image.tmdb.org/t/p/w780_filter(duotone,ffffff,bababa)/abc.png",
    ] {
        assert!(client.artwork(address).unwrap().cacheable());
    }
    for address in [
        "/sheet?Signature=value",
        "/image?token=value",
        "https://cdn.example.org/art",
        "https://image.tmdb.org/t/p/w500/abc.jpg?token=value",
        "https://image.tmdb.org/other/abc.jpg",
        "https://image.tmdb.org.example.org/t/p/w500/abc.jpg",
    ] {
        assert!(!client.artwork(address).unwrap().cacheable());
    }
}
