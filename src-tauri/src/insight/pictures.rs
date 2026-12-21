//! Pictures for the "What's inside" page (`.local/plans/mod-insight.md`,
//! phase 2): a level as the game draws it, and all tiles. Made when asked
//! for and handed over as `data:` URLs; nothing is stored.

use base64::Engine as _;
use keen_graphics::Image;
use keen_graphics::tiles::{TRANSPARENT, Tiles, sheet};
use serde::Serialize;
use specta::Type;

use super::report::Opened;
use crate::catalog::Engine;
use crate::covers::Colors;
use crate::db::Db;
use crate::error::Result;

/// Tiles side by side in a sheet, as level editors for Keen 4-6 have them.
const COLUMNS: usize = 18;
/// The same for Keen 1-3.
const VORTICONS_COLUMNS: usize = 13;

/// All 16x16 tiles, as `data:` URLs of PNGs.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TileSheets {
    /// Several where a Keen 1-3 mod has others for some of its levels.
    pub background: Vec<String>,
    /// Drawn over the background; Keen 1-3 have none.
    pub foreground: Option<String>,
}

/// Level `n` of the profile's game or mod; `None` where there is no such
/// level or its tiles can't be read.
pub fn level(db: &Db, profile_id: &str, variant: Option<&str>, n: u8) -> Result<Option<String>> {
    let opened = Opened::new(db, profile_id, variant)?;
    Ok(opened
        .draw(n)
        .and_then(|(image, colors)| data_url(&image, &colors)))
}

/// The tiles of the profile's game or mod; none where they can't be read.
pub fn tiles(db: &Db, profile_id: &str, variant: Option<&str>) -> Result<TileSheets> {
    let opened = Opened::new(db, profile_id, variant)?;
    let url = |tiles: &[_], columns, colors: &Colors| data_url(&sheet(tiles, columns)?, colors);
    if opened.game.engine != Engine::Vorticons {
        let Ok((tiles, colors)) = opened.tiles(None) else {
            return Ok(TileSheets::default());
        };
        return Ok(TileSheets {
            background: url(&tiles.background, COLUMNS, &colors)
                .into_iter()
                .collect(),
            foreground: url(&tiles.foreground, COLUMNS, &colors),
        });
    }
    let mut sets: Vec<(Tiles, Colors)> = Vec::new();
    for level in opened.level_numbers() {
        if let Ok(set) = opened.tiles(Some(level))
            && !sets.contains(&set)
        {
            sets.push(set);
        }
    }
    Ok(TileSheets {
        background: sets
            .iter()
            .filter_map(|(t, colors)| url(&t.background, VORTICONS_COLUMNS, colors))
            .collect(),
        foreground: None,
    })
}

fn data_url(image: &Image, colors: &Colors) -> Option<String> {
    let png = png(image, colors).ok()?;
    let data = base64::engine::general_purpose::STANDARD.encode(png);
    Some(format!("data:image/png;base64,{data}"))
}

fn png(image: &Image, colors: &Colors) -> std::result::Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width as u32, image.height as u32);
    encoder.set_depth(png::BitDepth::Eight);
    match colors {
        Colors::Palette(palette) => {
            encoder.set_color(png::ColorType::Indexed);
            let mut entries = palette.concat();
            entries.extend([0; 3]);
            encoder.set_palette(entries);
            let mut alpha = [255; TRANSPARENT as usize + 1];
            alpha[usize::from(TRANSPARENT)] = 0;
            encoder.set_trns(alpha.to_vec());
            encoder.write_header()?.write_image_data(&image.pixels)?;
        }
        Colors::Composite => {
            encoder.set_color(png::ColorType::Rgb);
            encoder
                .write_header()?
                .write_image_data(&image.to_composite_rgb())?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_palette_and_what_shows_through() {
        let image = Image {
            width: 3,
            height: 1,
            pixels: vec![4, TRANSPARENT, 15],
        };
        let written = png(&image, &Colors::Palette(keen_graphics::EGA_PALETTE)).unwrap();
        let mut decoder = png::Decoder::new(std::io::Cursor::new(written));
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().unwrap();
        let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut rgba).unwrap();
        assert_eq!(rgba[..4], [0xAA, 0, 0, 255]);
        assert_eq!(rgba[7], 0);
        assert_eq!(rgba[8..], [255; 4]);
    }
}
