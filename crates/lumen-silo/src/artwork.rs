//! Only same-site, unsigned images may enter the desktop disk cache.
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
    assert!(client.artwork("/posters/1").unwrap().cacheable());
    for address in [
        "/sheet?Signature=value",
        "/image?token=value",
        "https://cdn.example.org/art",
    ] {
        assert!(!client.artwork(address).unwrap().cacheable());
    }
}
