//! Draws the sprites of a game or mod in its levels, where the game puts them
//! when the level starts (`.local/plans/mod-insight.md`): items, which "What's
//! inside" always shows, and Keen, enemies and platforms, which it shows by
//! difficulty.

use std::collections::BTreeMap;

use keen_graphics::Image;
use keen_graphics::graphics::Graphics;
use keen_graphics::tiles::{self, Tile, draw_in_front, draw_sprite, masked};

use super::maps::{LevelKind, Map, kind_of, tile_set};
use super::opened::Opened;
use super::program::Program;
use super::tables::{ByValue, EarlyMap, HARD, IN_FRONT, Place, by_value};
use crate::catalog::{Engine, Game};
use crate::new_levels::LevelDifficulty;

/// How a tile is in front of sprites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Front {
    Whole,
    /// But for what the tile after it has white.
    Masked,
}

/// The tiles in front of sprites, by what they do.
fn fronts(engine: Engine, behaviors: Vec<(u16, u16)>) -> BTreeMap<u16, Front> {
    let front = |behavior: u16| match (engine, behavior as i16) {
        (Engine::Vorticons, -1) => Some(Front::Whole),
        (Engine::Vorticons, -2) => Some(Front::Masked),
        (Engine::Vorticons, _) => None,
        _ => (behavior & 0x80 != 0).then_some(Front::Whole),
    };
    behaviors
        .into_iter()
        .filter_map(|(n, b)| Some((n, front(b)?)))
        .collect()
}

fn upside_down(image: &Image) -> Image {
    let rows = image.pixels.chunks(image.width.max(1)).rev();
    Image {
        width: image.width,
        height: image.height,
        pixels: rows.flatten().copied().collect(),
    }
}

/// Something in a level.
struct There {
    /// The tile it's at.
    at: usize,
    place: Place,
    /// From which difficulty on it's there.
    from: usize,
    item: bool,
}

/// Keen, and Messie in the middle of the first row that has it swim there.
fn on_early_world_map(early: &EarlyMap, info: &[u16], width: usize) -> Vec<There> {
    let there = |at, place| There {
        at,
        place,
        from: 0,
        item: false,
    };
    let messie = early.messie.and_then(|messie| {
        let at = (width / 2..info.len())
            .step_by(width.max(1))
            .find(|&at| messie.values.contains(&info[at]))?;
        Some(there(at, messie))
    });
    let keen = info.iter().position(|v| early.keen.values.contains(v));
    let keen = keen.map(|at| there(at, early.keen));
    messie.into_iter().chain(keen).collect()
}

/// The sprites of a game or mod, ready to put in its levels.
pub(super) struct LevelSprites {
    game: &'static Game,
    enemies: ByValue,
    items: ByValue,
    program: Program,
    graphics: Graphics,
    fronts: BTreeMap<u16, Front>,
}

impl LevelSprites {
    /// `None` where it can't be told what is in the levels or there are no
    /// known sprites: most source mods have their own, the demos number them
    /// otherwise.
    pub fn new(opened: &Opened) -> Option<LevelSprites> {
        let game = opened.game;
        let program = opened.program()?;
        let (graphics, _) = opened
            .own_graphics()
            .inspect_err(|e| tracing::info!("no sprites: {e}"))
            .ok()?;
        if graphics.sprites.len() < program.tables.sprites {
            return None;
        }
        let behaviors = program
            .tile_info()
            .map(|info| info.behaviors())
            .unwrap_or_default();
        Some(LevelSprites {
            game,
            enemies: by_value(program.tables.enemies()),
            items: by_value(program.tables.items.iter()),
            program,
            graphics,
            fronts: fronts(game.engine, behaviors),
        })
    }

    /// What there is in level `n`, the ones to draw first before the others.
    fn there(&self, n: u8, map: &Map) -> Vec<There> {
        let kind = kind_of(self.game, n);
        if kind == LevelKind::Scene {
            return Vec::new();
        }
        let tables = self.program.tables;
        let info = map.info(self.game.engine).unwrap_or_default();
        if let (LevelKind::WorldMap, Some(early)) = (kind, &tables.early_map) {
            return on_early_world_map(early, info, map.width.into());
        }
        let originals = self.program.spawns().originals(tables.placed_values());
        let mut there = Vec::new();
        for (at, value) in info.iter().enumerate() {
            let value = (tables.meaning)(n, *value);
            let Some(&value) = value.and_then(|v| originals.get(&v)) else {
                continue;
            };
            if let Some(&(kind, from)) = self.items.get(&value)
                && let Some(sprite) = kind.sprite
            {
                there.push(There {
                    at,
                    place: tables.item_place(value, sprite),
                    from,
                    item: true,
                });
            }
            let from = self.enemies.get(&value).map_or(0, |&(_, from)| from);
            let here = tables.places().filter(|p| p.values.contains(&value));
            there.extend(here.map(|&place| There {
                at,
                place,
                from: from.max(place.from),
                item: false,
            }));
        }
        there.sort_by_key(|t| t.place.priority);
        there
    }

    /// The difficulties level `n` looks different on: all or just one,
    /// none where there is nothing but items in it.
    pub fn difficulties(&self, n: u8, map: &Map) -> &'static [LevelDifficulty] {
        let there = self.there(n, map);
        let mut there = there.iter().filter(|t| !t.item).peekable();
        if there.peek().is_none() {
            &[]
        } else if there.all(|t| t.from == 0 && t.place.last == HARD) {
            &[LevelDifficulty::Normal]
        } else {
            &[
                LevelDifficulty::Easy,
                LevelDifficulty::Normal,
                LevelDifficulty::Hard,
            ]
        }
    }

    /// Draws the items of level `n` on its picture, and what else there is on
    /// a `difficulty`, behind the tiles that are in front of them.
    pub fn draw(
        &self,
        image: &mut Image,
        n: u8,
        map: &Map,
        tiles: &tiles::Tiles,
        difficulty: Option<LevelDifficulty>,
    ) {
        let difficulty = difficulty.map(|d| match d {
            LevelDifficulty::Easy => 0,
            LevelDifficulty::Normal => 1,
            LevelDifficulty::Hard => HARD,
        });
        let mut there = self.there(n, map);
        there
            .retain(|t| t.item || difficulty.is_some_and(|d| (t.from..=t.place.last).contains(&d)));
        if there.is_empty() {
            return;
        }
        let (width, height) = (usize::from(map.width), usize::from(map.height));
        let draw = |image: &mut Image, there: &[There]| {
            for There { at, place, .. } in there {
                let tables = self.program.tables;
                let Some(sprite) = tables.shown_sprite(&self.graphics.sprites, place.sprite) else {
                    continue;
                };
                let Some(picture) = &self.graphics.sprites[sprite] else {
                    continue;
                };
                let origin = self.graphics.origins.get(sprite).copied();
                let (right, mut down) = origin.unwrap_or_default();
                let mut turned = None;
                if place.flipped {
                    down = 0;
                    turned = Some(upside_down(picture));
                }
                let picture = turned.as_ref().unwrap_or(picture);
                let [x, y] = place.offset;
                let pixel = |tile: usize, offset: i32| tile as i32 * 16 + offset.div_euclid(16);
                let (x, y) = (pixel(at % width, x + right), pixel(at / width, y + down));
                draw_sprite(image, (width, height), picture, x, y);
            }
        };
        let (behind, before) =
            there.split_at(there.partition_point(|t| t.place.priority < IN_FRONT));
        draw(image, behind);
        if let Some(plane) = map.tiles(self.game.engine) {
            let set = tile_set(self.game.engine, tiles);
            draw_in_front(image, width, plane, &self.in_front(set));
        }
        draw(image, before);
    }

    /// Of a level's `tiles`, those in front of sprites, as they're drawn
    /// there.
    fn in_front(&self, tiles: &[Option<Tile>]) -> BTreeMap<u16, Tile> {
        let tile = |n: usize| tiles.get(n).copied().flatten();
        self.fronts
            .iter()
            .filter_map(|(&n, front)| {
                let own = tile(n.into())?;
                Some(match front {
                    Front::Whole => (n, own),
                    Front::Masked => (n, masked(&own, &tile(usize::from(n) + 1)?)),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::game;
    use crate::insight::tables::tables;

    #[test]
    fn turns_a_sprite_upside_down() {
        let image = Image {
            width: 2,
            height: 3,
            pixels: vec![1, 2, 3, 4, 5, 6],
        };
        assert_eq!(upside_down(&image).pixels, [5, 6, 3, 4, 1, 2]);
    }

    #[test]
    fn tiles_in_front_of_sprites() {
        let of = |engine, behaviors: &[(u16, i16)]| {
            fronts(
                engine,
                behaviors.iter().map(|&(n, b)| (n, b as u16)).collect(),
            )
        };
        let keen1 = of(Engine::Vorticons, &[(1, 0), (2, -1), (3, -2), (4, 0x80)]);
        assert_eq!(
            keen1,
            BTreeMap::from([(2, Front::Whole), (3, Front::Masked)])
        );
        let keen4 = of(Engine::Galaxy, &[(1, 4), (2, 0x80), (3, 0x83)]);
        assert_eq!(
            keen4,
            BTreeMap::from([(2, Front::Whole), (3, Front::Whole)])
        );
    }

    #[test]
    fn sprites_by_difficulty_behind_tiles_and_at_their_place() {
        let sprite = |color| {
            Some(Image {
                width: 8,
                height: 24,
                pixels: vec![color; 8 * 24],
            })
        };
        let tables = tables("keen4").unwrap();
        let mut sprites = vec![sprite(1); tables.sprites];
        sprites[315 - tables.first_sprite] = sprite(9);
        sprites[227 - tables.first_sprite] = sprite(12);
        let mut origins = vec![(0, 0); tables.sprites];
        origins[315 - tables.first_sprite] = (32, 0);
        let found = LevelSprites {
            game: game("keen4").unwrap(),
            enemies: by_value(tables.enemies()),
            items: by_value(tables.items.iter()),
            program: Program {
                tables,
                head_file: None,
                image: None,
                original: None,
                maphead: None,
                levels: BTreeMap::new(),
            },
            graphics: Graphics {
                pictures: Vec::new(),
                sprites,
                origins,
            },
            fronts: BTreeMap::from([(1, Front::Whole)]),
        };
        // Two by three tiles; slugs in the last row, the second from normal
        // on, a tile in front of the first one's feet, and 100 points at the
        // top.
        let map = Map {
            width: 2,
            height: 3,
            planes: vec![
                vec![0; 6],
                vec![0, 0, 0, 0, 1, 0],
                vec![0, 61, 0, 0, 22, 43],
            ],
        };
        let tiles = tiles::Tiles {
            background: vec![Some([2; 256])],
            foreground: vec![None, Some([3; 256])],
        };
        let drawn = |difficulty| {
            let mut image = tiles.draw(2, &map.planes[0], &map.planes[1]).unwrap();
            found.draw(&mut image, 1, &map, &tiles, difficulty);
            move |x: usize, y: usize| image.pixels[y * 32 + x]
        };
        let easy = drawn(Some(LevelDifficulty::Easy));
        // 113 sixteenths up is 8 pixels, the origin 2 to the right.
        assert_eq!([easy(1, 24), easy(2, 23), easy(2, 24)], [2, 2, 9]);
        assert_eq!([easy(9, 31), easy(10, 31), easy(2, 32)], [9, 2, 3]);
        assert_eq!(easy(18, 40), 2);
        assert_eq!(drawn(Some(LevelDifficulty::Normal))(18, 40), 9);
        // Items are there without the others too.
        let empty = drawn(None);
        assert_eq!([empty(16, 0), easy(16, 0), empty(2, 24)], [12, 12, 2]);
        assert_eq!(found.difficulties(1, &map).len(), 3);
        // On the high scores too.
        assert_eq!(found.difficulties(19, &map).len(), 3);
        // One picture is enough where all are the same.
        let same = |info: Vec<u16>| {
            let map = Map {
                planes: vec![vec![0; 6], vec![0; 6], info],
                ..map
            };
            found.difficulties(1, &map)
        };
        assert_eq!(same(vec![0, 0, 0, 0, 1, 27]), [LevelDifficulty::Normal]);
        assert!(same(vec![0, 0, 61, 0, 0, 0]).is_empty());
    }
}
