//! Pictures for the "What's inside" page (`.local/plans/mod-insight.md`,
//! phases 2 and 3): a level as the game draws it, all tiles, and the pictures
//! and sprites a mod has of its own. Made when asked
//! for and handed over as `data:` URLs; nothing is stored.

use std::collections::HashSet;

use base64::Engine as _;
use keen_graphics::Image;
use keen_graphics::graphics::{arrange, is_blank};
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

/// A level, small.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LevelThumbnail {
    pub number: u8,
    /// A `data:` URL of a PNG.
    pub image: String,
}

/// The most a level's thumbnail measures: twice what the list shows, for
/// screens with small pixels.
const THUMBNAIL: (usize, usize) = (192, 120);

/// All levels of the profile's game or mod that can be drawn, small.
pub fn thumbnails(db: &Db, profile_id: &str, variant: Option<&str>) -> Result<Vec<LevelThumbnail>> {
    let mut thumbnails = Vec::new();
    Opened::new(db, profile_id, variant)?.draw_each(|number, image, colors| {
        let rgb = match colors {
            Colors::Palette(palette) => image.to_rgb_with(palette),
            Colors::Composite => image.to_composite_rgb(),
        };
        let (width, height, rgb) =
            keen_graphics::shrink::shrink(image.width, image.height, &rgb, THUMBNAIL);
        if let Ok(png) = rgb_png(width, height, &rgb) {
            thumbnails.push(LevelThumbnail {
                number,
                image: png_url(&png),
            });
        }
    });
    Ok(thumbnails)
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

/// How wide a sheet of pictures or sprites is: two screens.
const SHEET_WIDTH: usize = 2 * 320 + 4;

/// The pictures and sprites of a game, or those of a mod that the game
/// doesn't have.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsSheets {
    /// Menus, title and story.
    pub pictures: Option<Sheet>,
    /// Keen, enemies and items.
    pub sprites: Option<Sheet>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    /// A `data:` URL of a PNG; `None` where a mod has none of its own.
    pub image: Option<String>,
    /// How many are on it, of how many there are.
    pub shown: u32,
    pub total: u32,
    /// Whether those the game has too were left out.
    pub compared: bool,
}

/// The pictures and sprites of the profile's game or mod; none where they
/// can't be read.
pub fn graphics(db: &Db, profile_id: &str, variant: Option<&str>) -> Result<GraphicsSheets> {
    let opened = Opened::new(db, profile_id, variant)?;
    let (own, colors, below) = match opened.graphics() {
        Ok(found) => found,
        Err(e) => {
            tracing::info!("no pictures: {e}");
            return Ok(GraphicsSheets::default());
        }
    };
    let below = below.as_ref();
    let sheet = |own: &[Option<Image>], below: Option<&[Option<Image>]>| {
        let (images, total) = own_images(own, below);
        (total > 0).then(|| Sheet {
            image: arrange(&images, SHEET_WIDTH).and_then(|i| data_url(&i, &colors)),
            shown: images.len() as u32,
            total: total as u32,
            compared: below.is_some(),
        })
    };
    Ok(GraphicsSheets {
        pictures: sheet(&own.pictures, below.map(|b| &*b.pictures)),
        sprites: sheet(&own.sprites, below.map(|b| &*b.sprites)),
    })
}

/// Those of `own` that aren't in `below` under any number, as releases
/// number them differently, and how many there are in all. Blank ones don't
/// count.
fn own_images<'a>(
    own: &'a [Option<Image>],
    below: Option<&[Option<Image>]>,
) -> (Vec<&'a Image>, usize) {
    let all: Vec<&Image> = own.iter().flatten().filter(|i| !is_blank(i)).collect();
    let known: HashSet<(usize, &[u8])> = below
        .unwrap_or_default()
        .iter()
        .flatten()
        .map(|i| (i.width, &*i.pixels))
        .collect();
    let total = all.len();
    let new = all
        .into_iter()
        .filter(|i| !known.contains(&(i.width, &*i.pixels)))
        .collect();
    (new, total)
}

pub(super) fn data_url(image: &Image, colors: &Colors) -> Option<String> {
    Some(png_url(&png(image, colors).ok()?))
}

fn png_url(png: &[u8]) -> String {
    let data = base64::engine::general_purpose::STANDARD.encode(png);
    format!("data:image/png;base64,{data}")
}

fn rgb_png(
    width: usize,
    height: usize,
    rgb: &[u8],
) -> std::result::Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgb)?;
    Ok(out)
}

fn png(image: &Image, colors: &Colors) -> std::result::Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width as u32, image.height as u32);
    encoder.set_depth(png::BitDepth::Eight);
    // Shown at once and never kept: five times as fast as the default, which
    // takes longer than all the rest of drawing a level.
    encoder.set_compression(png::Compression::Fastest);
    encoder.set_filter(png::Filter::Up);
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
    fn a_mods_own_images_are_those_the_game_has_nowhere() {
        let image = |color: u8| {
            Some(Image {
                width: 8,
                height: 1,
                pixels: vec![color; 8],
            })
        };
        let own = [image(1), image(2), None, image(0), image(TRANSPARENT)];
        let game = [image(5), image(1)];
        let (new, total) = own_images(&own, Some(&game));
        assert_eq!((new, total), (vec![own[1].as_ref().unwrap()], 2));
        // A game's are all shown.
        assert_eq!(own_images(&own, None).0.len(), 2);
    }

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
