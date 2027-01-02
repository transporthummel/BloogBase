//! Which of the tiles that give the same are the same item: mods put
//! several to take that all give 500 points, say. The original games have
//! each on other backgrounds too, and as several pictures that take turns.

use std::collections::BTreeMap;

use keen_graphics::tiles::{TRANSPARENT, Tile};

use super::maps::{Map, has_things, tile_columns, tile_set};
use super::opened::TileSets;
use crate::catalog::{Engine, Game};

/// A tile that is an item, as it's in the levels.
#[derive(Default)]
pub(super) struct ItemTile {
    /// What it gives.
    pub id: &'static str,
    /// How many there are, and how many of them have the next tile of the
    /// set on their right, or the one a row further on in it below.
    pub count: u32,
    pub continued: [u32; 2],
    pub pixels: Option<Tile>,
    /// The tile most of them have next to them, for one that isn't masked.
    pub background: Option<Tile>,
}

/// How much of the smaller of two items has to be the same, in percent.
const SAME: usize = 70;
/// How many pixels an item has at least; one with less is hidden.
const VISIBLE: usize = 12;

/// The tiles in the levels that are items, with their pictures from the
/// first level that has them.
pub(super) fn item_tiles(
    game: &Game,
    levels: &BTreeMap<u8, Map>,
    tile_items: &BTreeMap<u16, &'static str>,
    sets: &mut TileSets,
) -> BTreeMap<u16, ItemTile> {
    let engine = game.engine;
    let columns = tile_columns(engine);
    // With the first level, and how often each other tile is next to it.
    let mut items: BTreeMap<u16, (u8, ItemTile, BTreeMap<u16, u32>)> = BTreeMap::new();
    for (&level, map) in levels.iter().filter(|(n, _)| has_things(game, **n)) {
        let width = usize::from(map.width);
        let plane = map.tiles(engine).unwrap_or_default();
        for (at, tile) in plane.iter().enumerate() {
            let Some(&id) = tile_items.get(tile) else {
                continue;
            };
            let (_, item, around) = items.entry(*tile).or_insert_with(|| {
                let item = ItemTile {
                    id,
                    ..ItemTile::default()
                };
                (level, item, BTreeMap::new())
            });
            item.count += 1;
            let there = |at: Option<usize>| at.and_then(|at| plane.get(at)).copied();
            let (right, below) = (there(Some(at + 1)), there(Some(at + width)));
            item.continued[0] += u32::from(right == Some(tile + 1));
            item.continued[1] += u32::from(below == Some(tile + columns));
            let (left, above) = (there(at.checked_sub(1)), there(at.checked_sub(width)));
            for other in [left, right, above].into_iter().flatten() {
                if !tile_items.contains_key(&other) {
                    *around.entry(other).or_default() += 1;
                }
            }
        }
    }
    items
        .into_iter()
        .map(|(n, (level, mut item, around))| {
            if let Some((tiles, _)) = sets.of(level) {
                let set = tile_set(engine, tiles);
                let picture = |n: u16| set.get(usize::from(n)).copied().flatten();
                item.pixels = set.get(usize::from(n)).copied().flatten();
                if let Some(pixels) = item.pixels.filter(|_| engine == Engine::Vorticons) {
                    item.background = background_of(&pixels, &around, picture);
                }
            }
            (n, item)
        })
        .collect()
}

/// What is behind an item: of the tiles often found `around` it, by how
/// often, the one it has most in common with.
fn background_of(
    item: &Tile,
    around: &BTreeMap<u16, u32>,
    picture: impl Fn(u16) -> Option<Tile>,
) -> Option<Tile> {
    let all: u32 = around.values().sum();
    let often = around.iter().filter(|&(_, count)| count * 20 >= all);
    let same = |tile: &Tile| item.iter().zip(tile).filter(|(a, b)| a == b).count();
    often.filter_map(|(&n, _)| picture(n)).max_by_key(same)
}

/// The look of each of `items`, by tile number: 0 for the one there is most
/// of with its id, then 1 and so on. `next`: the tile that follows each in
/// its animation. `row`: how many tiles the set has in a row.
pub(super) fn looks(
    items: &BTreeMap<u16, ItemTile>,
    next: &BTreeMap<u16, u16>,
    row: u16,
) -> BTreeMap<u16, u8> {
    // Of each tile, the first of those it's the same item as.
    let mut first: BTreeMap<u16, u16> = items.keys().map(|&n| (n, n)).collect();
    let mut join = |a: u16, b: u16| {
        let (Some(&a), Some(&b)) = (first.get(&a), first.get(&b)) else {
            return;
        };
        let (low, high) = (a.min(b), a.max(b));
        for f in first.values_mut().filter(|f| **f == high) {
            *f = low;
        }
    };
    let same_id = |a: &ItemTile, n: u16| items.get(&n).is_some_and(|b| a.id == b.id);
    for (&n, item) in items {
        // The other pictures of an animation may not be in any level.
        let mut at = n;
        for _ in 0..8 {
            let Some(&then) = next.get(&at) else { break };
            if same_id(item, then) {
                join(n, then);
            }
            at = then;
        }
        for (step, count) in [1, row].into_iter().zip(item.continued) {
            if count * 2 > item.count && same_id(item, n + step) {
                join(n, n + step);
            }
        }
        for (&m, other) in items.range(n + 1..) {
            if item.id == other.id && look_alike(item, other) {
                join(n, m);
            }
        }
    }
    let mut groups: BTreeMap<(&str, u16), (u32, bool)> = BTreeMap::new();
    for (n, item) in items {
        let (count, visible) = groups.entry((item.id, first[n])).or_default();
        *count += item.count;
        *visible |= item.pixels.is_none() || own_pixels(item).count() >= VISIBLE;
    }
    // Most first; hidden ones have nothing to show, so they're the first's.
    let mut order: Vec<_> = groups.into_iter().collect();
    order.sort_by_key(|&((id, first), (count, visible))| {
        (id, !visible, std::cmp::Reverse(count), first)
    });
    let mut found: BTreeMap<&str, u8> = BTreeMap::new();
    let mut look_of = BTreeMap::new();
    for ((id, first), (_, visible)) in order {
        let next = found.entry(id).or_default();
        look_of.insert(first, if visible { *next } else { 0 });
        *next = next.saturating_add(visible.into());
    }
    first
        .iter()
        .map(|(&n, first)| (n, look_of[first]))
        .collect()
}

/// Makes the look that `sprite` shows the first of `id`'s. Keen 4-6 have
/// items as sprites too, which count as look 0 and are shown for it.
pub(super) fn lead(
    looks: &mut BTreeMap<u16, u8>,
    items: &BTreeMap<u16, ItemTile>,
    id: &str,
    sprite: Tile,
) {
    let sprite = ItemTile {
        pixels: Some(sprite),
        ..ItemTile::default()
    };
    let of_id = || items.iter().filter(|(_, item)| item.id == id);
    let alike = of_id().filter(|(_, item)| look_alike(item, &sprite));
    let Some(look) = alike.filter_map(|(n, _)| looks.get(n).copied()).min() else {
        return;
    };
    // Hidden ones stay with the first.
    for (n, _) in of_id().filter(|(_, item)| own_pixels(item).count() >= VISIBLE) {
        if let Some(l) = looks.get_mut(n) {
            *l = match *l {
                0 => look,
                l if l == look => 0,
                l => l,
            };
        }
    }
}

/// Where a tile differs from what's behind it; nowhere if it's plain.
fn own_pixels(item: &ItemTile) -> impl Iterator<Item = usize> {
    let pixels = item.pixels.filter(|p| p.iter().any(|&c| c != p[0]));
    let differs = move |i: &usize| {
        pixels
            .is_some_and(|p| p[*i] != TRANSPARENT && item.background.is_none_or(|b| p[*i] != b[*i]))
    };
    (0..256).filter(differs)
}

/// Whether two tiles show the same, maybe on another background: what is
/// behind them isn't always known right, so the smaller one counts.
fn look_alike(a: &ItemTile, b: &ItemTile) -> bool {
    let (Some(pa), Some(pb)) = (&a.pixels, &b.pixels) else {
        return false;
    };
    let (a, b): (Vec<_>, Vec<_>) = (own_pixels(a).collect(), own_pixels(b).collect());
    let own = if a.len() <= b.len() { a } else { b };
    let same = own.iter().filter(|&&i| pa[i] == pb[i]).count();
    own.len() >= VISIBLE && same * 100 >= own.len() * SAME
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_look_of_the_sprite_comes_first() {
        let items = BTreeMap::from([
            (1, item("points1000", 200, 1, 0, TRANSPARENT)),
            (2, item("points1000", 60, 2, 4, TRANSPARENT)),
            (3, item("points1000", 3, 3, 0, TRANSPARENT)),
            (4, item("points500", 9, 2, 4, TRANSPARENT)),
        ]);
        let mut looks = looks(&items, &BTreeMap::new(), 18);
        let of = |looks: &BTreeMap<u16, u8>| looks.values().copied().collect::<Vec<_>>();
        assert_eq!(of(&looks), [0, 1, 2, 0]);
        let sprite = |color| item("", 1, color, 4, TRANSPARENT).pixels.unwrap();
        // Like none of them: as it was.
        lead(&mut looks, &items, "points1000", sprite(7));
        assert_eq!(of(&looks), [0, 1, 2, 0]);
        lead(&mut looks, &items, "points1000", sprite(2));
        assert_eq!(of(&looks), [1, 0, 2, 0]);
    }

    /// A square of `color` from `from` on, on a plain `background`.
    fn item(id: &'static str, count: u32, color: u8, from: usize, background: u8) -> ItemTile {
        let square = |i: usize| (from..from + 8).contains(&(i / 16)) && i % 16 < 10;
        ItemTile {
            id,
            count,
            pixels: Some(std::array::from_fn(|i| {
                if square(i) { color } else { background }
            })),
            background: Some([background; 256]),
            ..ItemTile::default()
        }
    }

    #[test]
    fn items_that_give_the_same_but_look_different() {
        let mut hidden = item("points500", 9, 7, 0, 7);
        hidden.count = 90;
        let items = BTreeMap::from([
            // Four pictures of one, by turns.
            (95, item("points500", 33, 1, 0, 7)),
            (96, item("points500", 42, 2, 0, 7)),
            (98, item("points500", 27, 3, 0, 7)),
            (201, item("points500", 143, 6, 4, 7)),
            // The same on another background.
            (202, item("points500", 5, 6, 4, 1)),
            (203, item("points100", 5, 6, 4, 1)),
            (204, hidden),
        ]);
        let next = BTreeMap::from([(95, 96), (96, 97), (97, 98), (98, 95)]);
        let looks = looks(&items, &next, 13);
        let expected = [
            (95, 1),
            (96, 1),
            (98, 1),
            (201, 0),
            (202, 0),
            (203, 0),
            (204, 0),
        ];
        assert_eq!(looks, BTreeMap::from(expected));
    }

    #[test]
    fn one_picture_of_several_tiles_is_one_item() {
        let mut items = BTreeMap::from([
            (10, item("battery", 2, 1, 0, 7)),
            (11, item("battery", 2, 2, 0, 7)),
            (23, item("battery", 2, 3, 0, 7)),
            (24, item("battery", 2, 4, 0, 7)),
        ]);
        let all = |items: &BTreeMap<u16, ItemTile>| {
            let looks = looks(items, &BTreeMap::new(), 13);
            looks.into_values().collect::<Vec<_>>()
        };
        assert_eq!(all(&items), [0, 1, 2, 3]);
        items.get_mut(&10).unwrap().continued = [2, 2];
        items.get_mut(&11).unwrap().continued = [0, 2];
        assert_eq!(all(&items), [0; 4]);
    }
}
