//! What the tiles of a game or mod do, from the lists its program has of
//! them.

use std::collections::BTreeMap;

use super::program::{find_points, word};
use super::tables::{POINTS, Tables, VORTICONS_POINT_ITEMS, VORTICONS_POINTS};
use crate::catalog::Engine;

/// Where the tile properties are. They are of the background tiles in Keen
/// 1-3, of the foreground ones in the others.
pub(super) struct TileInfo<'a> {
    pub tables: &'static Tables,
    /// What has them, as patched and as it was.
    pub image: &'a [u8],
    pub original: &'a [u8],
    /// Where the map header is in it, which they follow from Keen 4 on.
    pub maphead: Option<usize>,
}

impl TileInfo<'_> {
    /// What each tile does, by its number.
    pub fn behaviors(&self) -> Vec<(u16, u16)> {
        if self.tables.engine == Engine::Vorticons {
            let Some((at, tiles)) = self.vorticons() else {
                return Vec::new();
            };
            return (0..tiles)
                .filter_map(|n| Some((n as u16, word(self.image, at + (tiles + n) * 2)?)))
                .collect();
        }
        let Some((at, background, foreground)) = self.galaxy() else {
            return Vec::new();
        };
        // The sixth list: what it is.
        let at = at + 2 * background + 5 * foreground;
        (1..foreground)
            .filter_map(|n| Some((n as u16, u16::from(*self.image.get(at + n)?))))
            .collect()
    }

    /// The tile that follows each animated one.
    pub fn next_tiles(&self) -> BTreeMap<u16, u16> {
        let mut next = BTreeMap::new();
        if self.tables.engine == Engine::Vorticons {
            let Some((at, tiles)) = self.vorticons() else {
                return next;
            };
            // The first of 2 or 4 starts a loop of as many, whatever follows.
            let mut n = 0;
            while n < tiles {
                let frames = word(self.image, at + n * 2);
                let frames = frames.filter(|f| matches!(f, 2 | 4)).unwrap_or(1);
                for i in (0..frames).filter(|_| frames > 1) {
                    next.insert(n as u16 + i, n as u16 + (i + 1) % frames);
                }
                n += usize::from(frames);
            }
            return next;
        }
        let Some((at, background, foreground)) = self.galaxy() else {
            return next;
        };
        // The fifth list: how many tiles further on.
        let at = at + 2 * background + 4 * foreground;
        let step = |n: usize| Some(*self.image.get(at + n)? as i8);
        next.extend((1..foreground).filter_map(|n| {
            let step = step(n).filter(|&s| s != 0)?;
            Some((n as u16, (n as u16).checked_add_signed(step.into())?))
        }));
        next
    }

    /// What each tile is as an item.
    pub fn items(&self) -> BTreeMap<u16, &'static str> {
        let item = |behavior| match self.tables.engine {
            Engine::Vorticons => vorticons_item(self.tables, behavior),
            Engine::Galaxy => galaxy_item(behavior),
            // No tile is one.
            Engine::Dreams => None,
        };
        let renamed = |tile| self.tables.renamed_tiles.iter().find(|(n, _)| *n == tile);
        self.behaviors()
            .into_iter()
            .filter_map(|(n, behavior)| {
                let item = item(behavior)?;
                Some((n, renamed(n).map_or(item, |(_, own)| own)))
            })
            .collect()
    }

    /// Where Keen 1-3 have what their tiles do, and how many tiles there are:
    /// six lists of a word per tile, the length of its animation, what it does
    /// and how it blocks from each side. Every release has them elsewhere, but
    /// 8 to 10 KB before the points, after six words small enough to pass for
    /// a part of them.
    fn vorticons(&self) -> Option<(usize, usize)> {
        let &(tiles, _) = self.tables.tiles.first()?;
        let points = find_points(VORTICONS_POINTS, self.original)?;
        let there = |at: &usize| {
            let value = |n: usize| word(self.original, at + n * 2);
            let all = |from: usize, to: usize, ok: fn(i16) -> bool| {
                (from * tiles..to * tiles).all(|n| value(n).is_some_and(|v| ok(v as i16)))
            };
            all(0, 1, |v| matches!(v, 0 | 1 | 2 | 4))
                && all(1, 2, |v| (-2..=28).contains(&v))
                && all(2, 6, |v| (0..=4).contains(&v))
        };
        // Even addresses only; the points are at an odd one in Keen 3.
        let from = points.saturating_sub(10_400) & !1;
        let at = (from..points).step_by(2).find(there)?;
        Some((at + 12, tiles))
    }

    /// Where the tile properties of Keen 4-6 and Dreams are, after the map
    /// header, and how many background and foreground tiles there are: two
    /// lists of a byte per background tile, then seven per foreground tile.
    fn galaxy(&self) -> Option<(usize, usize, usize)> {
        let head = match self.tables.engine {
            Engine::Dreams => keen_graphics::titlemap::MAP_HEAD_LEN,
            _ => 402,
        };
        let at = self.maphead? + head;
        // A tile has a next one (the fifth list) if it has a speed (the last).
        let fits = |&&(background, foreground): &&(usize, usize)| {
            let list = |n: usize| self.image.get(at + 2 * background + n * foreground..);
            let (next, speed) = (list(4).unwrap_or_default(), list(6).unwrap_or_default());
            let both = next.iter().zip(speed).take(foreground);
            both.filter(|(n, s)| (**n != 0) == (**s != 0)).count()
        };
        // Of equals the first.
        let counts = self.tables.tiles.iter().rev();
        let &(background, foreground) = counts.max_by_key(fits)?;
        Some((at, background, foreground))
    }
}

/// What Keen 1-3 do when Keen touches a tile, by the tile's number: 6 and
/// up are items (<https://moddingwiki.shikadi.net/wiki/Keen_1-3_Tileinfo_format>).
fn vorticons_item(tables: &Tables, behavior: u16) -> Option<&'static str> {
    Some(match behavior {
        6..=10 => VORTICONS_POINT_ITEMS[usize::from(behavior) - 6],
        11 => "joystick",
        12 => "battery",
        13 => "vacuum",
        14 => "whiskey",
        15 => "raygun",
        16 => "pogo",
        18 => "yellowCard",
        19 => "redCard",
        20 => "greenCard",
        21 => "blueCard",
        _ => {
            let mut more = tables.more_tile_items.iter();
            more.find(|(n, _)| *n == behavior)?.1
        }
    })
}

fn galaxy_item(behavior: u16) -> Option<&'static str> {
    Some(match behavior & 0x7F {
        4 => "drop",
        p @ 21..=26 => POINTS[usize::from(p) - 21],
        27 => "extraLife",
        28 => "raygun",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tables::tables;

    fn info<'a>(
        id: &str,
        image: &'a [u8],
        original: &'a [u8],
        maphead: Option<usize>,
    ) -> TileInfo<'a> {
        TileInfo {
            tables: tables(id).unwrap(),
            image,
            original,
            maphead,
        }
    }

    fn points() -> impl Iterator<Item = u8> {
        VORTICONS_POINTS.iter().flat_map(|w| w.to_le_bytes())
    }

    #[test]
    fn keen_1_items_by_what_the_patched_tiles_do() {
        // Code, six words, the lists, more data and the points.
        let at = 5000;
        let mut original = vec![0xFF; at + 8000];
        original[at - 12..at + 611 * 12].fill(0);
        original.extend(points());
        let mut patched = original.clone();
        for (tile, behavior) in [(200, 7), (201, 15), (202, 1), (203, 27)] {
            patched[at + (611 + tile) * 2] = behavior;
        }
        let items = info("keen1", &patched, &original, None).items();
        assert_eq!(items, BTreeMap::from([(200, "points100"), (201, "raygun")]));
    }

    #[test]
    fn keen_4_items_by_the_tile_properties() {
        let mut image = vec![0; 402 + 2 * 1296 + 6 * 2916];
        let property = 402 + 2 * 1296 + 5 * 2916;
        // In front of Keen or not.
        image[property + 9] = 4;
        image[property + 10] = 0x80 | 25;
        let items = info("keen4", &image, &image, Some(0)).items();
        assert_eq!(items, BTreeMap::from([(9, "drop"), (10, "points2000")]));
    }

    #[test]
    fn atroxian_realm_has_more_tiles_than_keen_4() {
        let mut image = vec![0; 402 + 2 * 1386 + 7 * 3204];
        let property = 402 + 2 * 1386 + 5 * 3204;
        image[property + 9] = 4;
        image[property + 3203] = 0x80 | 27;
        let items = |id| info(id, &image, &image, Some(0)).items();
        let expected = BTreeMap::from([(9, "drop"), (3203, "extraLife")]);
        assert_eq!(items("atroxian"), expected);
        assert_ne!(items("keen4"), expected);
    }

    #[test]
    fn foray_in_the_forest_has_slug_soda() {
        let mut image = vec![0; 402 + 2 * 3168 + 7 * 3780];
        let property = 402 + 2 * 3168 + 5 * 3780;
        image[property + 9] = 4;
        image[property + 0x5B] = 21;
        image[property + 0x5C] = 21;
        let items = info("foray", &image, &image, Some(0)).items();
        let expected = [
            (9, "drop"),
            (0x5B, "points100"),
            (0x5C, "Super Secret Slug Slime Soda"),
        ];
        assert_eq!(items, BTreeMap::from(expected));
    }

    #[test]
    fn the_keen_6_demos_have_fewer_tiles() {
        let mut image = vec![0; 402 + 2 * 1296 + 7 * 2736];
        let list = |n: usize| 402 + 2 * 1296 + n * 2736;
        // Two pictures by turns.
        for (tile, step) in [(1039, 1), (1040, 0xFF)] {
            image[list(4) + tile] = step;
            image[list(5) + tile] = 4;
            image[list(6) + tile] = 8;
        }
        let items = info("keen6", &image, &image, Some(0)).items();
        assert_eq!(items, BTreeMap::from([(1039, "drop"), (1040, "drop")]));
        let next = info("keen6", &image, &image, Some(0)).next_tiles();
        assert_eq!(next, BTreeMap::from([(1039, 1040), (1040, 1039)]));
    }

    #[test]
    fn a_loop_of_tiles_starts_with_the_first_animated_one() {
        let at = 5000;
        let mut image = vec![0xFF; at + 8000];
        image[at - 12..at + 611 * 12].fill(0);
        image.extend(points());
        for tile in [95, 96, 97, 98, 120] {
            image[at + tile * 2] = if tile == 120 { 2 } else { 4 };
        }
        let next = info("keen1", &image, &image, None).next_tiles();
        let loops = [
            (95, 96),
            (96, 97),
            (97, 98),
            (98, 95),
            (120, 121),
            (121, 120),
        ];
        assert_eq!(next, BTreeMap::from(loops));
    }
}
