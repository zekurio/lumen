//! Silo's seek-preview sheets are signed for one file and expire as a unit.
//! Keep the sheet in the ordinary artwork cache. Moving to a neighbouring
//! thumbnail only changes the rectangle Rune displays.

use serde::Deserialize;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use super::{Artwork, Client, Error, Image, Result};

#[derive(Deserialize)]
struct Sheet {
    index: usize,
    url: String,
}

#[derive(Deserialize)]
struct Manifest {
    file_id: String,
    interval_ms: u64,
    thumbnail_count: u32,
    thumbnail_width: u16,
    thumbnail_height: u16,
    tile_columns: u16,
    tile_rows: u16,
    sheets: Vec<Sheet>,
    expires_at: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Tile {
    cols: u16,
    rows: u16,
    width: u16,
    height: u16,
    x: u16,
    y: u16,
}

pub struct Previews {
    file: String,
    expires: OffsetDateTime,
    interval: u64,
    count: u32,
    tile: Tile,
    sheets: Vec<Image>,
}

impl Client {
    pub fn previews(&self, art: &Artwork, id: &str, file: &str) -> Result<Previews> {
        let m: Manifest = self.get(&["watch", id, "trickplay"], &[("file_id", file)])?;
        let expires =
            OffsetDateTime::parse(&m.expires_at, &Rfc3339).map_err(|_| Error::Response)?;
        let per_sheet = u32::from(m.tile_columns) * u32::from(m.tile_rows);
        if m.file_id != file
            || expires <= OffsetDateTime::now_utc()
            || m.interval_ms == 0
            || m.thumbnail_count == 0
            || per_sheet == 0
            || m.thumbnail_width == 0
            || m.thumbnail_height == 0
            || m.thumbnail_count.div_ceil(per_sheet) as usize != m.sheets.len()
            || m.sheets
                .iter()
                .enumerate()
                .any(|(i, s)| i != s.index || s.url.is_empty())
        {
            return Err(Error::Response);
        }
        Ok(Previews {
            file: m.file_id,
            expires,
            interval: m.interval_ms,
            count: m.thumbnail_count,
            tile: Tile {
                cols: m.tile_columns,
                rows: m.tile_rows,
                width: m.thumbnail_width,
                height: m.thumbnail_height,
                x: 0,
                y: 0,
            },
            sheets: m
                .sheets
                .into_iter()
                .map(|s| art.ephemeral_image(&s.url))
                .collect(),
        })
    }
}

impl Previews {
    pub fn current(&self, file: &str) -> bool {
        self.file == file && OffsetDateTime::now_utc() < self.expires
    }

    pub fn at(&self, seconds: f64) -> Image {
        let mut tile = self.tile;
        let i = ((seconds * 1000.) as u64 / self.interval).min(u64::from(self.count - 1)) as u32;
        let row = i / u32::from(tile.cols);
        tile.x = (i % u32::from(tile.cols)) as u16;
        tile.y = (row % u32::from(tile.rows)) as u16;
        let mut image = self.sheets[(row / u32::from(tile.rows)) as usize].clone();
        image.tile = Some(tile);
        image
    }
}

impl Image {
    /// Scale to cover the bubble, centred on one thumbnail. The rectangle
    /// describes the entire sheet in the bubble's local coordinates.
    pub fn sheet_rect(&self, width: f32, height: f32) -> Option<[f32; 4]> {
        let tile = self.tile?;
        let scale = (width / f32::from(tile.width)).max(height / f32::from(tile.height));
        let w = f32::from(tile.width) * scale;
        let h = f32::from(tile.height) * scale;
        Some([
            (width - w) * 0.5 - w * f32::from(tile.x),
            (height - h) * 0.5 - h * f32::from(tile.y),
            w * f32::from(tile.cols),
            h * f32::from(tile.rows),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::silo::test_server::Server;
    use serde_json::json;

    #[test]
    fn preview_coordinates_cross_rows_and_sheets_and_stop_before_padding() {
        let server = Server::new(|path, _, _| {
            assert!(path.starts_with("/api/v2/watch/film/trickplay?file_id="));
            let manifest = json!({
                "file_id":"cut","interval_ms":2500,"thumbnail_count":5,
                "thumbnail_width":320,"thumbnail_height":180,"tile_columns":2,"tile_rows":2,
                "sheets":[{"index":0,"url":"/sheet1"},{"index":1,"url":"/sheet2"}],
                "expires_at":"2099-01-01T00:00:00Z"
            });
            (200, serde_json::to_vec(&manifest).unwrap())
        });
        let client = Client::new(&server.url(), super::super::id()).unwrap();
        let art = Artwork::new(&client);
        let p = client.previews(&art, "film", "cut").unwrap();
        assert!(p.current("cut"));
        assert!(!p.current("other"));
        assert!(matches!(
            client.previews(&art, "film", "other"),
            Err(Error::Response)
        ));
        assert_eq!(p.at(0.), p.at(2.499));
        assert_eq!(
            p.at(2.5).sheet_rect(160., 90.),
            Some([-160., 0., 320., 180.])
        );
        assert_eq!(p.at(5.).sheet_rect(160., 90.), Some([0., -90., 320., 180.]));
        assert_eq!(
            p.at(7.5).sheet_rect(160., 90.),
            Some([-160., -90., 320., 180.])
        );
        assert_ne!(p.at(0.), p.at(10.));
        assert_eq!(p.at(10.), p.at(100.));
        assert_eq!(
            p.at(10.).sheet_rect(120., 90.),
            Some([-20., 0., 320., 180.])
        );
    }
}
