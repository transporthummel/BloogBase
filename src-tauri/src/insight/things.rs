//! The enemies and items in the levels of a game or mod
//! (`.local/plans/mod-insight.md`, phase 3): how many there are where, and
//! what they look like there. Read when asked; nothing is stored.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use keen_graphics::Image;
use keen_graphics::graphics::Graphics;
use serde::{Deserialize, Serialize};
use specta::Type;

use super::cutout::{Around, cut_out, tiles_around, usual};
use super::export::{ExportedFiles, into_new_folder};
use super::looks::{item_tiles, lead, looks};
use super::maps::{has_things, tile_columns, tile_set};
use super::opened::{Opened, TileSets};
use super::pictures::{data_url, png_in};
use super::program::Program;
use super::tables::{Cutout, Kind, POINTS, Tables, by_value};
use super::tile_info::TileInfo;
use crate::catalog::Game;
use crate::covers::Colors;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::paths::{free_folder_name, safe_name};

/// Empty where they can't be told: most source mods have their own.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Things {
    /// Keen first, where there's a picture of him.
    pub enemies: Vec<Thing>,
    pub items: Vec<Thing>,
    /// Whether the levels can be drawn with their sprites.
    pub sprites: bool,
    /// Whether the names are the mod's own, not the original game's.
    pub own_names: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Thing {
    /// The name in the original game; one starting with a small letter is
    /// a key to translate.
    pub id: String,
    /// Mods may have several that give the same but look different: 0 for
    /// the one there is most of.
    pub look: u8,
    /// A `data:` URL of a PNG, as the mod has it.
    pub image: Option<String>,
    /// What it gives, where the game's list of points is found.
    pub points: Option<u32>,
    /// Where it is, by level number; empty for Keen, who is in all.
    pub levels: Vec<Places>,
}

/// How many there are in a level when playing on easy, normal and hard.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Places {
    pub level: u8,
    pub easy: u32,
    pub normal: u32,
    pub hard: u32,
}

/// Items that are tiles, besides the points, in the order to show them.
const TILE_ITEMS: [&str; 14] = [
    "drop",
    "extraLife",
    "raygun",
    "ammo",
    "ankh",
    "pogo",
    "joystick",
    "battery",
    "vacuum",
    "whiskey",
    "yellowCard",
    "redCard",
    "greenCard",
    "blueCard",
];

/// The enemies and items of the profile's game or mod.
pub fn things(db: &Db, profile_id: &str, variant: Option<&str>) -> Result<Things> {
    let opened = Opened::new(db, profile_id, variant)?;
    let Some(program) = opened.program() else {
        return Ok(Things::default());
    };
    let (game, tables) = (opened.game, program.tables);
    let sprites = Sprites {
        tables,
        graphics: opened.own_graphics().ok(),
    };
    let info = program.tile_info();
    let tile_items = info.as_ref().map(TileInfo::items).unwrap_or_default();
    let next_tiles = info.as_ref().map(TileInfo::next_tiles).unwrap_or_default();
    let mut tiles = TileSets::new(&opened);
    let in_levels = item_tiles(game, &program.levels, &tile_items, &mut tiles);
    let mut looks = looks(&in_levels, &next_tiles, tile_columns(game.engine));
    for item in tables.items.iter().filter(|k| k.look == 0) {
        let sprite = item.sprite.and_then(|n| sprites.get(n));
        if let Some(tile) = sprite.and_then(|(image, _)| image.pixels.as_slice().try_into().ok()) {
            lead(&mut looks, &in_levels, item.id, tile);
        }
    }
    let mut gallery = Gallery {
        game,
        points: program.points(),
        found: Found::count(game, &program, &tile_items, &looks),
        sprites,
        tiles,
    };
    Ok(Things {
        enemies: gallery
            .keen()
            .into_iter()
            .chain(gallery.kinds(tables.enemies()))
            .collect(),
        items: [gallery.kinds(tables.items), gallery.other_tile_items()].concat(),
        sprites: gallery.sprites.known(),
        own_names: tables.own_names,
    })
}

/// The `id` of an item or enemy, and which of several with it, as
/// [`Thing::look`].
type Look = (&'static str, u8);

/// What is in the levels.
struct Found {
    places: BTreeMap<Look, Vec<Places>>,
    /// The first level with an item that is a tile, and its tile there.
    tile_of: BTreeMap<Look, (u8, u16)>,
    /// For those shown with their tiles: what is usually around them, and
    /// the first level where it is.
    around: BTreeMap<&'static str, (u8, Around)>,
}

impl Found {
    /// `tile_items`: the tiles that are items; `looks`: of each of them,
    /// which of several.
    fn count(
        game: &Game,
        program: &Program,
        tile_items: &BTreeMap<u16, &'static str>,
        looks: &BTreeMap<u16, u8>,
    ) -> Found {
        let tables = program.tables;
        let by_value = by_value(tables.kinds());
        let originals = program.spawns().originals(tables.placed_values());
        let mut places: BTreeMap<Look, Vec<Places>> = BTreeMap::new();
        let mut tile_of: BTreeMap<Look, (u8, u16)> = BTreeMap::new();
        // Everywhere one is, by level.
        let mut around: BTreeMap<&'static str, Vec<(u8, Around)>> = BTreeMap::new();
        for (&level, map) in program.levels.iter().filter(|(n, _)| has_things(game, **n)) {
            let tiles = map.tiles(game.engine).unwrap_or_default();
            let info = map.info(game.engine).unwrap_or_default();
            let mut here: BTreeMap<Look, Places> = BTreeMap::new();
            let mut add = |look, from: usize| {
                let p = here.entry(look).or_insert(Places {
                    level,
                    ..Places::default()
                });
                p.easy += u32::from(from == 0);
                p.normal += u32::from(from <= 1);
                p.hard += 1;
            };
            for (at, &value) in info.iter().enumerate() {
                let original = (tables.meaning)(level, value).and_then(|v| originals.get(&v));
                let Some(&(kind, from)) = original.and_then(|v| by_value.get(v)) else {
                    continue;
                };
                if let Some(cutout) = kind.tiles {
                    let tiles = tiles_around(cutout, tiles, map.width.into(), at);
                    around.entry(kind.id).or_default().push((level, tiles));
                }
                add((kind.id, kind.look), from);
            }
            for tile in tiles {
                if let Some(&id) = tile_items.get(tile) {
                    let look = (id, looks.get(tile).copied().unwrap_or_default());
                    tile_of.entry(look).or_insert((level, *tile));
                    add(look, 0);
                }
            }
            for (look, here) in here {
                places.entry(look).or_default().push(here);
            }
        }
        let around = around.into_iter();
        Found {
            places,
            tile_of,
            around: around
                .filter_map(|(id, places)| Some((id, usual(places)?)))
                .collect(),
        }
    }

    /// Those of `id` besides the first.
    fn other_looks(&self, id: &'static str) -> Vec<Look> {
        let others = self.places.range((id, 1)..=(id, u8::MAX));
        others.map(|(&look, _)| look).collect()
    }
}

/// The sprites of a game or mod, where it has any.
struct Sprites {
    tables: &'static Tables,
    graphics: Option<(Graphics, Colors)>,
}

impl Sprites {
    /// Whether they are numbered as in the tables; the demos have fewer.
    fn known(&self) -> bool {
        let graphics = self.graphics.as_ref();
        graphics.is_some_and(|(g, _)| g.sprites.len() >= self.tables.sprites)
    }

    /// Sprite `n` of the tables.
    fn get(&self, n: usize) -> Option<(&Image, &Colors)> {
        let (own, colors) = self.graphics.as_ref().filter(|_| self.known())?;
        let n = self.tables.shown_sprite(&own.sprites, n)?;
        Some((own.sprites[n].as_ref()?, colors))
    }

    fn url(&self, n: usize) -> Option<String> {
        let (image, colors) = self.get(n)?;
        data_url(image, colors)
    }
}

/// What was found, with what it takes to show it.
struct Gallery<'a> {
    game: &'static Game,
    points: BTreeMap<&'static str, u32>,
    found: Found,
    sprites: Sprites,
    tiles: TileSets<'a>,
}

impl Gallery<'_> {
    /// Keen, where there's a picture of him.
    fn keen(&self) -> Option<Thing> {
        Some(Thing {
            id: "Commander Keen".into(),
            look: 0,
            image: Some(self.sprites.url(self.sprites.tables.keen())?),
            points: None,
            levels: Vec::new(),
        })
    }

    /// Those of `kinds` there are, each followed by its looks that aren't in
    /// the tables.
    fn kinds(&mut self, kinds: impl IntoIterator<Item = &'static Kind>) -> Vec<Thing> {
        let tables = self.sprites.tables;
        let mut things = Vec::new();
        for kind in kinds {
            things.extend(self.thing((kind.id, kind.look), kind.sprite, kind.tiles));
            if kind.look > 0 {
                continue;
            }
            for look in self.found.other_looks(kind.id) {
                if !tables.kinds().any(|k| (k.id, k.look) == look) {
                    things.extend(self.thing(look, None, None));
                }
            }
        }
        things
    }

    /// The items that are tiles only.
    fn other_tile_items(&mut self) -> Vec<Thing> {
        let listed = self.sprites.tables.items;
        let mut things = Vec::new();
        for id in POINTS.into_iter().chain(TILE_ITEMS) {
            if listed.iter().any(|k| k.id == id) {
                continue;
            }
            for look in [vec![(id, 0)], self.found.other_looks(id)].concat() {
                things.extend(self.thing(look, None, None));
            }
        }
        things
    }

    /// `None` where there is none in any level.
    fn thing(
        &mut self,
        look: Look,
        sprite: Option<usize>,
        cutout: Option<Cutout>,
    ) -> Option<Thing> {
        let levels = self.found.places.get(&look)?.clone();
        let image = cutout
            .and_then(|cutout| self.in_level(look.0, cutout, sprite))
            .or_else(|| self.sprites.url(sprite?))
            .or_else(|| self.tile(look));
        let (id, look) = look;
        Some(Thing {
            id: id.into(),
            look,
            image,
            points: self.points.get(id).copied().filter(|&p| p > 0),
            levels,
        })
    }

    /// One that is built of tiles, as it's in the level.
    fn in_level(&mut self, id: &str, cutout: Cutout, sprite: Option<usize>) -> Option<String> {
        let (level, around) = self.found.around.get(id)?;
        let (tiles, colors) = self.tiles.of(*level)?;
        let sprite = sprite.filter(|_| cutout.with_sprite);
        let sprite = sprite.and_then(|n| self.sprites.get(n));
        let image = cut_out(
            cutout,
            &tiles.background,
            around,
            sprite.map(|(image, _)| image),
        );
        data_url(&image, colors)
    }

    /// An item that is a tile.
    fn tile(&mut self, look: Look) -> Option<String> {
        let &(level, tile) = self.found.tile_of.get(&look)?;
        let (tiles, colors) = self.tiles.of(level)?;
        let pixels = tile_set(self.game.engine, tiles)
            .get(usize::from(tile))?
            .as_ref()?;
        let image = Image {
            width: 16,
            height: 16,
            pixels: pixels.to_vec(),
        };
        data_url(&image, colors)
    }
}

/// An enemy or item to export, by its English name.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ThingName {
    pub id: String,
    pub look: u8,
    pub name: String,
    /// The folder within the exported one it goes into, with others of its
    /// kind.
    pub folder: String,
}

/// Writes the pictures of `names` in original size into a new folder `folder`
/// in `dest`, each as "Items/Name.png"; of several with the same name the
/// others get a number.
pub fn export(
    db: &Db,
    profile_id: &str,
    variant: Option<&str>,
    names: &[ThingName],
    dest: &Path,
    folder: &str,
) -> Result<ExportedFiles> {
    let found = things(db, profile_id, variant)?;
    write_things(&found, names, dest, &safe_name(folder, profile_id))
}

fn write_things(
    found: &Things,
    names: &[ThingName],
    dest: &Path,
    folder: &str,
) -> Result<ExportedFiles> {
    let picture = |name: &ThingName| {
        let mut all = found.enemies.iter().chain(&found.items);
        let thing = all.find(|t| t.id == name.id && t.look == name.look)?;
        png_in(thing.image.as_ref()?)
    };
    let pictures: Vec<(&ThingName, Vec<u8>)> = names
        .iter()
        .filter_map(|n| Some((n, picture(n)?)))
        .collect();
    if pictures.is_empty() {
        return Err(Error::NotFound("pictures to export".into()));
    }
    let (folder, ()) = into_new_folder(dest, folder, |dir| {
        for (name, png) in &pictures {
            let dir = dir.join(safe_name(&name.folder, "Items"));
            fs::create_dir_all(&dir)?;
            let path = |file: &str| dir.join(format!("{file}.png"));
            let file = free_folder_name(&safe_name(&name.name, "Item"), |n| path(n).exists());
            fs::write(path(&file), png)?;
        }
        Ok(())
    })?;
    tracing::info!("exported {} things to {folder}", pictures.len());
    Ok(ExportedFiles {
        folder,
        files: pictures.len() as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_into_a_folder_for_each_kind() {
        let tmp = tempfile::tempdir().unwrap();
        let thing = |id: &str, look, color: Option<u8>| Thing {
            id: id.into(),
            look,
            image: color.and_then(|color| {
                let image = Image {
                    width: 8,
                    height: 16,
                    pixels: vec![color; 8 * 16],
                };
                data_url(&image, &Colors::Palette(keen_graphics::EGA_PALETTE))
            }),
            points: None,
            levels: Vec::new(),
        };
        let found = Things {
            enemies: vec![thing("Yorp", 0, Some(2)), thing("heart", 0, None)],
            items: vec![
                thing("points500", 0, Some(4)),
                thing("points500", 1, Some(5)),
            ],
            sprites: true,
            own_names: false,
        };
        let name = |id: &str, look, name: &str, folder: &str| ThingName {
            id: id.into(),
            look,
            name: name.into(),
            folder: folder.into(),
        };
        let names = [
            name("Yorp", 0, "Yorp?", "Enemies"),
            name("points500", 0, "500 points", "Items"),
            name("points500", 1, "500 points", "Items"),
            // Without a picture.
            name("heart", 0, "Heart", "Enemies"),
        ];
        let export = |names| write_things(&found, names, tmp.path(), "Keen 1");
        let done = export(&names).unwrap();
        let dir = tmp.path().join("Keen 1");
        assert_eq!(done.folder, dir.display().to_string());
        assert_eq!(done.files, 3);
        assert_eq!(fs::read_dir(dir.join("Enemies")).unwrap().count(), 1);
        assert!(dir.join("Enemies/Yorp_.png").is_file());
        for (file, color) in [("500 points.png", 4), ("500 points (2).png", 5)] {
            let file = fs::File::open(dir.join("Items").join(file)).unwrap();
            let mut reader = png::Decoder::new(std::io::BufReader::new(file))
                .read_info()
                .unwrap();
            assert_eq!((reader.info().width, reader.info().height), (8, 16));
            let mut pixels = [0; 8 * 16];
            reader.next_frame(&mut pixels).unwrap();
            assert_eq!(pixels, [color; 8 * 16]);
        }

        // The next goes beside it, and no picture leaves no folder.
        let again = export(&names[..1]).unwrap();
        assert!(again.folder.ends_with("Keen 1 (2)"));
        assert!(matches!(export(&names[3..]), Err(Error::NotFound(_))));
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
    }
}
