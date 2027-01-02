//! The maps of a game or mod, what each of them is, and how those of a mod
//! differ from the game's.

use std::collections::{BTreeMap, BTreeSet};

use keen_graphics::maps::{Level, Maps};
use keen_graphics::tiles::{Tile, Tiles};
use keen_graphics::titlemap;
use serde::Serialize;
use specta::Type;

use crate::catalog::{Engine, Game};
use crate::covers;
use crate::new_levels;
use crate::patchfile::Files;
use crate::recipe::{self, Recipe};

/// A map as any of the games has it, to compare.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Map {
    pub width: u16,
    pub height: u16,
    pub planes: Vec<Vec<u16>>,
}

/// Maps by number, with their names.
pub(super) type AllMaps = BTreeMap<u8, (Option<String>, Map)>;

impl From<Level> for Map {
    fn from(l: Level) -> Self {
        Map {
            width: l.width,
            height: l.height,
            planes: l.planes.into(),
        }
    }
}

impl Map {
    /// The tiles that do something: of Keen 1-3 the only ones, of the others
    /// the foreground.
    pub fn tiles(&self, engine: Engine) -> Option<&[u16]> {
        self.plane(match engine {
            Engine::Vorticons => 0,
            Engine::Galaxy | Engine::Dreams => 1,
        })
    }

    /// The info plane: enemies, entrances and the like.
    pub fn info(&self, engine: Engine) -> Option<&[u16]> {
        self.plane(match engine {
            Engine::Vorticons => 1,
            Engine::Galaxy | Engine::Dreams => 2,
        })
    }

    fn plane(&self, n: usize) -> Option<&[u16]> {
        self.planes.get(n).map(Vec::as_slice)
    }
}

pub(super) fn all_maps(maps: &Maps) -> AllMaps {
    maps.numbers()
        .filter_map(|n| Some((n as u8, (maps.name(n), maps.level(n)?.into()))))
        .collect()
}

pub(super) fn dreams_maps(image: &[u8], data: &[u8]) -> Option<AllMaps> {
    let maps = titlemap::maps(image, data).ok()?;
    Some(
        maps.into_iter()
            .map(|(n, m)| {
                let tiles = Map {
                    width: m.width as u16,
                    height: m.height as u16,
                    planes: vec![m.background, m.foreground, m.info],
                };
                (n as u8, (Some(m.name).filter(|n| !n.is_empty()), tiles))
            })
            .collect(),
    )
}

/// The `LEVELnn` files of Keen 1-3, under the names the patched game opens.
pub(super) fn vorticons(game: &Game, recipe: &Recipe, files: &Files) -> AllMaps {
    let Ok(files) = covers::Files::new(files.0) else {
        return AllMaps::new();
    };
    let names = covers::vorticons_files(
        game,
        recipe,
        &files,
        (0..100).map(|n| format!("LEVEL{n:02}")),
    );
    let found: Vec<(u8, String)> = (0..)
        .zip(names)
        .filter(|(_, name)| files.has(name))
        .collect();
    // Under an extension of the mod's own, the game's levels aren't opened.
    let ext = format!("CK{}", episode(game));
    let renamed = found.iter().any(|(_, n)| !recipe::has_ext(n, &ext));
    found
        .into_iter()
        .filter(|(_, name)| !renamed || !recipe::has_ext(name, &ext))
        .filter_map(|(n, name)| {
            let map = new_levels::map::Map::read(&files.read(&name)?)?;
            let tiles = Map {
                width: map.width as u16,
                height: map.height as u16,
                planes: vec![
                    map.tiles().collect(),
                    map.spots().map(|(x, y)| map.info(x, y)).collect(),
                ],
            };
            Some((n, (None, tiles)))
        })
        .collect()
}

/// Whether a level can have enemies and items. The world map of Keen 1-3
/// can't: its info plane holds the numbers of the levels it leads to, and
/// tiles that are items elsewhere are only decoration.
pub(super) fn has_things(game: &Game, level: u8) -> bool {
    game.engine != Engine::Vorticons || kind_of(game, level) != LevelKind::WorldMap
}

/// The set of tiles [`Map::tiles`] are of.
pub(super) fn tile_set(engine: Engine, tiles: &Tiles) -> &[Option<Tile>] {
    match engine {
        Engine::Vorticons => &tiles.background,
        Engine::Galaxy | Engine::Dreams => &tiles.foreground,
    }
}

/// How many tiles a set has side by side, as level editors show it.
pub(super) fn tile_columns(engine: Engine) -> u16 {
    match engine {
        Engine::Vorticons => 13,
        Engine::Galaxy | Engine::Dreams => 18,
    }
}

/// "4" for Keen 4, as in the extension of its files.
pub(super) fn episode(game: &Game) -> &str {
    game.id.trim_start_matches("keen")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LevelKind {
    Level,
    WorldMap,
    /// The map behind the title screen, the high scores or the ending.
    Scene,
}

/// What level `n` is in the game itself; in a mod, see [`has_world_map`] too.
/// The high scores of Keen 4-6 are a level the game plays as a demo; which
/// one is in the program (`Run::high_scores`).
pub fn kind_of(game: &Game, n: u8) -> LevelKind {
    match (game.engine, n) {
        (Engine::Vorticons, 80) | (Engine::Galaxy | Engine::Dreams, 0) => LevelKind::WorldMap,
        (Engine::Vorticons, 81 | 90) | (Engine::Dreams, 20) => LevelKind::Scene,
        _ => LevelKind::Level,
    }
}

/// Whether level 0 of Keen 4-6 is a world map. Some mods have none, and
/// their levels follow each other (Skater Squirrel) or lead nowhere: then no
/// level has an entrance to another. Taken to be one where that can't be
/// told.
pub(super) fn has_world_map(game: &Game, maps: &AllMaps) -> bool {
    let info = |(_, map): &(_, Map)| map.info(game.engine).is_some_and(|info| !info.is_empty());
    game.engine != Engine::Galaxy
        || !maps.get(&0).is_some_and(info)
        || !entrances(game, maps).is_empty()
}

/// The levels the world map leads to; none for Keen Dreams, which isn't
/// documented, and without a world map.
pub(super) fn entrances(game: &Game, maps: &AllMaps) -> BTreeSet<u8> {
    let info = |(_, map): &'_ (_, Map)| map.info(game.engine).unwrap_or_default().to_vec();
    match game.engine {
        Engine::Vorticons => maps
            .get(&80)
            .map(info)
            .unwrap_or_default()
            .into_iter()
            // The top bit blocks the way.
            .filter_map(|v| u8::try_from(v & 0x7FFF).ok())
            .filter(|&n| n > 0)
            .collect(),
        // Mods may have further maps with entrances, and more of them than
        // the game's 18.
        Engine::Galaxy => maps
            .values()
            .flat_map(info)
            .filter(|v| (0xC001..=0xC0FF).contains(v))
            .map(|v| v as u8)
            .collect(),
        Engine::Dreams => BTreeSet::new(),
    }
}

/// Keen Dreams' empty rooms in place of levels that were never made
/// ("TEMP1", "TEMP13").
pub(super) fn is_blank(game: &Game, name: Option<&str>, map: &Map) -> bool {
    let number = name.and_then(|n| n.strip_prefix("TEMP"));
    game.engine == Engine::Dreams
        && number.is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        && map.width == 26
        && matches!(map.height, 28 | 30)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LevelChange {
    /// The game has no level of this number, or quite another one.
    New,
    /// The game's, edited.
    Changed,
    Same,
}

/// Level `n` against what the mod is played over. Most mods put levels of
/// their own in the place of the game's. Of the installed ones those edited
/// keep more than 90 % of the game's tiles, new ones hardly ever 40 %.
pub(super) fn change(below: &AllMaps, n: u8, tiles: &Map) -> LevelChange {
    match below.get(&n) {
        None => LevelChange::New,
        Some((_, old)) if old == tiles => LevelChange::Same,
        Some((_, old)) if kept(old, tiles) < 0.6 => LevelChange::New,
        Some(_) => LevelChange::Changed,
    }
}

/// How much of `old`'s walls and platforms is still in place in `tiles`, 0-1.
fn kept(old: &Map, tiles: &Map) -> f64 {
    let (width, height) = (old.width.min(tiles.width), old.height.min(tiles.height));
    let at = |t: &Map, plane: usize, x: u16, y: u16| {
        let n = usize::from(y) * usize::from(t.width) + usize::from(x);
        t.planes.get(plane).and_then(|p| p.get(n)).copied()
    };
    let (mut same, mut all) = (0u32, 0u32);
    for plane in 0..2 {
        let mut counts = BTreeMap::new();
        for tile in old.planes.get(plane).into_iter().flatten() {
            *counts.entry(*tile).or_insert(0u32) += 1;
        }
        // What fills the level says nothing.
        let fill = counts.iter().max_by_key(|(_, n)| **n).map(|(t, _)| *t);
        for (x, y) in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
            let was = at(old, plane, x, y);
            if was != fill {
                all += 1;
                same += u32::from(was == at(tiles, plane, x, y));
            }
        }
    }
    f64::from(same) / f64::from(all.max(1))
}

/// Whether none of the `entrances` leads to level `n`.
pub(super) fn is_off_map(game: &Game, entrances: &BTreeSet<u8>, n: u8) -> bool {
    !entrances.is_empty()
        && kind_of(game, n) == LevelKind::Level
        && !entrances.contains(&n)
        // From 80 on Keen 1-3 have maps for other things.
        && !(game.engine == Engine::Vorticons && n >= 80)
}

/// Whether level `n` of a Keen 1-3 mod is a further scene after the ending
/// (81), as Keen Q has: from 80 on they're maps for other things, unless the
/// world map leads there.
pub(super) fn is_more_scenes(game: &Game, entrances: &BTreeSet<u8>, n: u8) -> bool {
    game.engine == Engine::Vorticons
        && (82..90).contains(&n)
        && !entrances.is_empty()
        && !entrances.contains(&n)
}

/// Whether a mod only has level `n` because the game does: nothing leads
/// there, and its tiles may be others by now.
pub(super) fn is_leftover(
    game: &Game,
    entrances: &BTreeSet<u8>,
    n: u8,
    change: LevelChange,
) -> bool {
    change == LevelChange::Same && is_off_map(game, entrances, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;

    #[test]
    fn levels_the_world_map_leads_to() {
        let map = |planes: usize, info: Vec<u16>| {
            let mut all = vec![vec![0; info.len()]; planes];
            all.push(info);
            let tiles = Map {
                width: 4,
                height: 1,
                planes: all,
            };
            (None, tiles)
        };
        let of = |id: &str, maps| entrances(catalog::game(id).unwrap(), &maps);
        // Level 2 is blocked; what levels hold are enemies.
        let keen1 = AllMaps::from([
            (80, map(1, vec![0, 1, 0x8002, 0])),
            (1, map(1, vec![3, 4, 0, 0])),
        ]);
        assert_eq!(of("keen1", keen1), BTreeSet::from([1, 2]));
        // A second world map leads to more.
        let keen4 = AllMaps::from([
            (0, map(2, vec![0xC001, 3, 0, 0])),
            (5, map(2, vec![0xC013, 0, 0, 0])),
        ]);
        assert_eq!(of("keen4", keen4), BTreeSet::from([1, 19]));
    }

    #[test]
    fn level_0_is_the_world_map_unless_the_maps_show_otherwise() {
        let of = |id: &str, planes: Vec<Vec<u16>>| {
            let tiles = Map {
                width: 2,
                height: 1,
                planes,
            };
            has_world_map(
                catalog::game(id).unwrap(),
                &AllMaps::from([(0, (None, tiles))]),
            )
        };
        let info = |info: Vec<u16>| vec![vec![0, 0], vec![0, 0], info];
        assert!(of("keen4", info(vec![3, 0xC001])));
        assert!(!of("keen4", info(vec![1, 0])));
        assert!(of("keen4", vec![vec![0, 0], vec![0, 0]]));
        assert!(of("kdreams", info(vec![1, 0])));
        assert!(has_world_map(
            catalog::game("keen4").unwrap(),
            &AllMaps::new()
        ));
    }

    #[test]
    fn a_level_edited_is_changed_and_one_built_anew_is_new() {
        let tiles = |walls: &[u16]| Map {
            width: 5,
            height: 2,
            planes: vec![[walls, &[1; 5]].concat(), vec![0; 10]],
        };
        let game = tiles(&[7, 8, 9, 7, 8]);
        let below: AllMaps = [(3, (None, tiles(&[7, 8, 9, 7, 8])))].into();
        assert_eq!(change(&below, 3, &game), LevelChange::Same);
        assert_eq!(
            change(&below, 3, &tiles(&[7, 8, 9, 7, 9])),
            LevelChange::Changed
        );
        assert_eq!(
            change(&below, 3, &tiles(&[9, 9, 8, 8, 7])),
            LevelChange::New
        );
        assert_eq!(change(&below, 4, &game), LevelChange::New);
    }

    #[test]
    fn vorticons_maps_after_the_ending_are_scenes_unless_the_world_map_leads_there() {
        let game = catalog::game("keen2").unwrap();
        let entrances = BTreeSet::from([1, 2, 83]);
        let scenes = (80..=90).filter(|&n| is_more_scenes(game, &entrances, n));
        assert!(scenes.eq([82, 84, 85, 86, 87, 88, 89]));
        // Where nothing says what they are.
        assert!(!is_more_scenes(game, &BTreeSet::new(), 82));
    }

    #[test]
    fn nothing_is_counted_on_the_world_map_of_keen_1_to_3() {
        let has = |id, level| has_things(catalog::game(id).unwrap(), level);
        assert!(["keen1", "keen2", "keen3"].iter().all(|id| !has(id, 80)));
        assert!(has("keen1", 1));
        // From Keen 4 on, entrances have values of their own.
        assert!(has("keen4", 0));
    }
}
