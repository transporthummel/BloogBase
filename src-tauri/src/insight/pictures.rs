//! Pictures for the "What's inside" page (`.local/plans/mod-insight.md`,
//! phases 2 and 3): a level as the game draws it, all tiles, and the pictures
//! and sprites a mod has of its own. Made when asked
//! for and handed over as `data:` URLs; nothing is stored but what the player
//! exports.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use base64::Engine as _;
use keen_graphics::Image;
use keen_graphics::graphics::{arrange, is_blank};
use keen_graphics::tiles::{TRANSPARENT, Tiles, sheet};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::report::{Drawn, Opened};
use super::sprites::LevelSprites;
use crate::catalog::Engine;
use crate::covers::Colors;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::new_levels::LevelDifficulty;
use crate::paths::{free_folder_name, safe_name};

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

/// Level `n` of the profile's game or mod, with its items, and with Keen,
/// enemies and platforms as they are on a `difficulty`; `None` where there is
/// no such level or its tiles can't be read.
pub fn level(
    db: &Db,
    profile_id: &str,
    variant: Option<&str>,
    n: u8,
    difficulty: Option<LevelDifficulty>,
) -> Result<Option<String>> {
    let opened = Opened::new(db, profile_id, variant)?;
    let sprites = LevelSprites::new(&opened);
    Ok(opened
        .draw(n, |image, map, tiles| {
            if let Some(sprites) = &sprites {
                sprites.draw(image, n, map, tiles, difficulty);
            }
        })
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

/// Hands all levels of the profile's game or mod that can be drawn to `show`,
/// small, with their sprites as on normal, each as soon as it's drawn. Returns
/// how many.
pub fn thumbnails(
    db: &Db,
    profile_id: &str,
    variant: Option<&str>,
    mut show: impl FnMut(LevelThumbnail),
) -> Result<u32> {
    let mut count = 0;
    let opened = Opened::new(db, profile_id, variant)?;
    let sprites = LevelSprites::new(&opened);
    opened.draw_each(|drawn| {
        let Drawn {
            number,
            mut image,
            colors,
            map,
            tiles,
        } = drawn;
        if let Some(sprites) = &sprites {
            let normal = Some(LevelDifficulty::Normal);
            sprites.draw(&mut image, number, map, tiles, normal);
        }
        let rgb = match colors {
            Colors::Palette(palette) => image.to_rgb_with(palette),
            Colors::Composite => image.to_composite_rgb(),
        };
        let (width, height, rgb) =
            keen_graphics::shrink::shrink(image.width, image.height, &rgb, THUMBNAIL);
        if let Ok(png) = rgb_png(width, height, &rgb) {
            show(LevelThumbnail {
                number,
                image: png_url(&png),
            });
            count += 1;
        }
    });
    Ok(count)
}

/// A level to export, by its English name.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LevelName {
    pub number: u8,
    pub name: String,
}

/// What [`export`] wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportedLevels {
    pub folder: String,
    /// How many levels, however many pictures there are of each.
    pub levels: u32,
    /// Levels that can't be drawn.
    pub missing: u32,
}

/// Writes the pictures of `levels` in original size into a new folder
/// `folder` in `dest`, each as "01 - Name.png", with nothing but items in it.
/// One with Keen, enemies or platforms is there with them too: as "01 - Name
/// (easy).png", normal and hard, or as "01 - Name (sprites).png" where that
/// makes no difference, as in all but Keen 4-6. A folder of that name that is
/// there already stays as it is; the new one gets a number.
pub fn export(
    db: &Db,
    profile_id: &str,
    variant: Option<&str>,
    levels: &[LevelName],
    dest: &Path,
    folder: &str,
) -> Result<ExportedLevels> {
    let opened = Opened::new(db, profile_id, variant)?;
    let sprites = LevelSprites::new(&opened);
    write_levels(levels, dest, &safe_name(folder, profile_id), |show| {
        opened.draw_each(|level| {
            let n = level.number;
            let mut pictures = Vec::new();
            if let Some(sprites) = &sprites {
                let mut add = |difficulty, suffix| {
                    let mut image = level.image.clone();
                    sprites.draw(&mut image, n, level.map, level.tiles, difficulty);
                    pictures.push((suffix, image));
                };
                add(None, "");
                let difficulties = sprites.difficulties(n, level.map);
                for difficulty in difficulties {
                    let suffix = match difficulty {
                        _ if difficulties.len() == 1 => " (sprites)",
                        LevelDifficulty::Easy => " (easy)",
                        LevelDifficulty::Normal => " (normal)",
                        LevelDifficulty::Hard => " (hard)",
                    };
                    add(Some(*difficulty), suffix);
                }
            } else {
                pictures.push(("", level.image));
            }
            show(n, &pictures, level.colors);
        });
    })
}

/// Takes the pictures of a level: its number, each with what to add to the
/// level's name, and their colors.
type Show<'a> = dyn FnMut(u8, &[(&str, Image)], &Colors) + 'a;

/// [`export`], with `draw` handing over every level there is.
fn write_levels(
    levels: &[LevelName],
    dest: &Path,
    folder: &str,
    draw: impl FnOnce(&mut Show),
) -> Result<ExportedLevels> {
    let names: BTreeMap<u8, &str> = levels.iter().map(|l| (l.number, &*l.name)).collect();
    let dir = dest.join(free_folder_name(folder, |n| dest.join(n).exists()));
    fs::create_dir(&dir)?;
    let mut written_levels = 0;
    let mut failed: Option<Error> = None;
    draw(&mut |number, pictures, colors| {
        let (Some(name), None) = (names.get(&number), &failed) else {
            return;
        };
        let write = |suffix: &str, image: &Image| {
            let file = safe_name(&format!("{number:02} - {name}{suffix}"), "");
            // To keep, so rather small than fast.
            let png = png(image, colors, png::Compression::Balanced)?;
            fs::write(dir.join(format!("{file}.png")), png)
        };
        // Packing takes most of the time: those of a level all at once.
        let written: std::io::Result<()> = std::thread::scope(|scope| {
            let threads: Vec<_> = pictures
                .iter()
                .map(|(suffix, image)| scope.spawn(|| write(suffix, image)))
                .collect();
            let mut results = threads.into_iter().map(|t| t.join());
            results.try_for_each(|r| r.unwrap_or_else(|e| std::panic::resume_unwind(e)))
        });
        match written {
            Ok(()) => written_levels += 1,
            Err(e) => failed = Some(e.into()),
        }
    });
    if let Some(e) = failed {
        // Half an export is of no use, e.g. on a full disk.
        let _ = fs::remove_dir_all(&dir);
        return Err(e);
    }
    if written_levels == 0 {
        fs::remove_dir(&dir)?;
        return Err(Error::NotFound("levels that can be drawn".into()));
    }
    tracing::info!("exported {written_levels} levels to {}", dir.display());
    Ok(ExportedLevels {
        folder: dir.display().to_string(),
        levels: written_levels,
        missing: names.len() as u32 - written_levels,
    })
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
    // Shown at once and never kept: five times as fast as the default, which
    // takes longer than all the rest of drawing a level.
    Some(png_url(
        &png(image, colors, png::Compression::Fastest).ok()?,
    ))
}

const PNG_URL: &str = "data:image/png;base64,";

fn png_url(png: &[u8]) -> String {
    let data = base64::engine::general_purpose::STANDARD.encode(png);
    format!("{PNG_URL}{data}")
}

/// The PNG in a URL that [`data_url`] made.
pub(super) fn png_in(url: &str) -> Option<Vec<u8>> {
    let data = url.strip_prefix(PNG_URL)?;
    base64::engine::general_purpose::STANDARD.decode(data).ok()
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

fn png(
    image: &Image,
    colors: &Colors,
    compression: png::Compression,
) -> std::result::Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width as u32, image.height as u32);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(compression);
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
    fn exports_the_levels_asked_for_into_a_folder_of_their_own() {
        let tmp = tempfile::tempdir().unwrap();
        let image = Image {
            width: 16,
            height: 32,
            pixels: vec![4; 16 * 32],
        };
        let level = |number, name: &str| LevelName {
            number,
            name: name.into(),
        };
        let levels = [
            level(1, "Border Village?"),
            level(2, "Level 2"),
            level(80, "World map"),
        ];
        let export = |drawn: &[u8]| {
            write_levels(&levels, tmp.path(), "Keen 4 (v1.4 EGA)", |show| {
                for n in drawn {
                    let colors = Colors::Palette(keen_graphics::EGA_PALETTE);
                    let pictures = [("", image.clone()), (" (easy)", image.clone())];
                    let count = if *n == 1 { 2 } else { 1 };
                    show(*n, &pictures[..count], &colors);
                }
            })
        };
        // 3 is empty, so it isn't listed; 2 can't be drawn.
        let done = export(&[1, 3, 80]).unwrap();
        let dir = tmp.path().join("Keen 4 (v1.4 EGA)");
        assert_eq!(done.folder, dir.display().to_string());
        assert_eq!((done.levels, done.missing), (2, 1));
        let mut files: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        // A level counts once, with and without sprites.
        assert_eq!(
            files,
            [
                "01 - Border Village_ (easy).png",
                "01 - Border Village_.png",
                "80 - World map.png"
            ]
        );
        let file = std::io::BufReader::new(fs::File::open(dir.join(&files[1])).unwrap());
        let reader = png::Decoder::new(file).read_info().unwrap();
        assert_eq!((reader.info().width, reader.info().height), (16, 32));

        // The next goes beside it, and nothing drawn leaves no folder.
        let again = export(&[1]).unwrap();
        assert!(again.folder.ends_with("Keen 4 (v1.4 EGA) (2)"));
        assert!(matches!(export(&[]), Err(Error::NotFound(_))));
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
    }

    /// Exports the levels of the games and mods in `BLOOGBASE_EXPORT`
    /// (profile ids, separated by commas) from the data folder of debug
    /// builds to `BLOOGBASE_EXPORT_TO`, to look at them.
    ///
    /// `cargo test --lib insight::pictures -- --ignored --nocapture`
    #[test]
    #[ignore = "needs installed mods"]
    fn exports_installed() {
        let (_tmp, db) = crate::insight::stored::tests::dev_data();
        let dest = std::env::var("BLOOGBASE_EXPORT_TO").unwrap();
        for id in std::env::var("BLOOGBASE_EXPORT").unwrap().split(',') {
            let started = std::time::Instant::now();
            let insight = crate::insight::insight(&db, id, None).unwrap();
            let levels: Vec<LevelName> = insight
                .levels
                .into_iter()
                .map(|l| LevelName {
                    number: l.number,
                    name: l.name.unwrap_or_else(|| format!("Level {}", l.number)),
                })
                .collect();
            let done = export(&db, id, None, &levels, Path::new(&dest), id).unwrap();
            eprintln!("{done:?} {:?}", started.elapsed());
        }
    }

    #[test]
    fn writes_the_palette_and_what_shows_through() {
        let image = Image {
            width: 3,
            height: 1,
            pixels: vec![4, TRANSPARENT, 15],
        };
        let colors = Colors::Palette(keen_graphics::EGA_PALETTE);
        let written = png(&image, &colors, png::Compression::Fastest).unwrap();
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
