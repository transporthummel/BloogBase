//! What the program of a game or mod says about the things in its levels.

use std::collections::BTreeMap;

use super::maps::Map;
use super::tables::Tables;
use super::tile_info::TileInfo;

/// What tells the things in a game's levels.
pub(super) struct Program {
    pub tables: &'static Tables,
    /// As patched, and as it was.
    pub image: Option<Vec<u8>>,
    pub original: Option<Vec<u8>>,
    /// Where the map header is in it: of Keen 4-6 if it's a known release,
    /// of Keen Dreams if it's found.
    pub maphead: Option<usize>,
    /// A source mod's map header and tile properties, from its file.
    pub head_file: Option<Vec<u8>>,
    /// By number.
    pub levels: BTreeMap<u8, Map>,
}

impl Program {
    pub fn tile_info(&self) -> Option<TileInfo<'_>> {
        let (image, original, maphead) = match &self.head_file {
            Some(file) => (file, file, Some(0)),
            None => (self.image.as_ref()?, self.original.as_ref()?, self.maphead),
        };
        Some(TileInfo {
            tables: self.tables,
            image,
            original,
            maphead,
        })
    }

    pub fn spawns(&self) -> Spawns<'_> {
        Spawns {
            tables: self.tables,
            patched: self.image.as_deref(),
            original: self.original.as_deref(),
        }
    }

    /// The points of each item, by its id, where the list of them is found.
    pub fn points(&self) -> BTreeMap<&'static str, u32> {
        match (&self.original, &self.image) {
            (Some(original), Some(patched)) => points(self.tables, original, patched),
            _ => BTreeMap::new(),
        }
    }
}

/// What the game does with the info plane's values, as patched.
pub(super) struct Spawns<'a> {
    pub tables: &'static Tables,
    pub patched: Option<&'a [u8]>,
    pub original: Option<&'a [u8]>,
}

impl Spawns<'_> {
    /// Of each value that stands for something in the original game, or does
    /// now, the original's value for it: mods may have it become something
    /// else. `others`: values that aren't enemies or items.
    pub fn originals(&self, others: impl Iterator<Item = u16>) -> BTreeMap<u16, u16> {
        let mut values: Vec<u16> = self
            .tables
            .kinds()
            .flat_map(|k| k.values.concat())
            .collect();
        values.extend(others);
        let documented = self.documented();
        let last = self.tables.list.last;
        let original = |value: u16| {
            let now = self.entry(self.patched, value);
            if !documented || value > last || now == self.entry(self.original, value) {
                return Some(value);
            }
            let mut listed = values.iter().copied().filter(|&n| n <= last);
            listed.find(|&n| self.entry(self.original, n) == now)
        };
        values
            .iter()
            .filter_map(|&v| Some((v, original(v)?)))
            .collect()
    }

    /// Whether `value` may put Keen into a level, as those of `keens` do in
    /// the original game: also one that a mod has become something of its own,
    /// which can be anything (Buried in Oblivion has Keen ride up on a
    /// platform), and any where the list isn't found.
    pub fn may_be_keen(&self, value: u16, keens: &[u16]) -> bool {
        if keens.contains(&value) {
            return true;
        }
        if value == 0 || value > self.tables.list.last {
            return false;
        }
        if !self.documented() {
            return true;
        }
        let now = self.entry(self.patched, value);
        if now == self.entry(self.original, value) {
            return false;
        }
        let was = |n: &u16| self.entry(self.original, *n) == now;
        keens.iter().any(was) || !(1..=self.tables.list.last).any(|n| was(&n))
    }

    /// Where the program goes for value `n`.
    fn entry(&self, image: Option<&[u8]>, n: u16) -> Option<u16> {
        word(
            image?,
            self.tables.list.at + usize::from(n.checked_sub(1)?) * 2,
        )
    }

    /// Whether the list is where it's known to be.
    fn documented(&self) -> bool {
        [1, 2].map(|n| self.entry(self.original, n)) == self.tables.list.first.map(Some)
    }
}

pub(super) fn word(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*data.get(at)?, *data.get(at + 1)?]))
}

/// The points of each item, by its id: the list is where the original
/// program has it, read from the patched one.
fn points(tables: &Tables, original: &[u8], patched: &[u8]) -> BTreeMap<&'static str, u32> {
    let Some(at) = find_points(tables.points, original) else {
        return BTreeMap::new();
    };
    tables
        .point_items
        .iter()
        .enumerate()
        .filter_map(|(n, id)| Some((*id, word(patched, at + n * 2)?.into())))
        .collect()
}

pub(super) fn find_points(points: &[u16], image: &[u8]) -> Option<usize> {
    let pattern: Vec<u8> = points.iter().flat_map(|p| p.to_le_bytes()).collect();
    image.windows(pattern.len()).position(|w| w == pattern)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tables::{GALAXY_POINTS, tables};

    fn words(words: &[u16]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn a_value_a_mod_gives_to_another_creature_is_that_one() {
        let tables = tables("keen2").unwrap();
        let at = tables.list.at;
        let image = |list: [u16; 5]| [vec![0; at], words(&list)].concat();
        let original = image([0x3B5E, 0x3B68, 0x3B72, 0x3B7C, 1]);
        // The youths become scrubs, the elites something of the mod's own;
        // what follows the list is something else.
        let patched = image([0x3B5E, 0x3B7C, 0x9999, 0x3B7C, 2]);
        let spawns = |original| Spawns {
            tables,
            patched: Some(&patched),
            original: Some(original),
        };
        let values = |s: Spawns| {
            let originals = s.originals(std::iter::empty());
            [1, 2, 3, 4, 5].map(|v| originals.get(&v).copied())
        };
        let found = values(spawns(&original));
        assert_eq!(found, [Some(1), Some(4), None, Some(4), Some(5)]);
        // Another release has its list elsewhere: as in the original game.
        let found = values(spawns(&[]));
        assert_eq!(found, [1, 2, 3, 4, 5].map(Some));
    }

    #[test]
    fn a_value_puts_keen_in_a_level_or_something_of_the_mods_own() {
        let tables = tables("keen4").unwrap();
        let at = tables.list.at;
        let image = |list: [u16; 6]| {
            let mut list = list.to_vec();
            list.resize(254, 0x50D);
            [vec![0; at], words(&list)].concat()
        };
        let original = image([0x64, 0x90, 0xBC, 0xE8, 0x10D, 0x122]);
        // 4 becomes Keen, 5 the councilman and 6 something new.
        let patched = image([0x64, 0x90, 0xBC, 0x64, 0xE8, 0xA9]);
        let keen = |patched: &[u8], original: &[u8]| {
            let spawns = Spawns {
                tables,
                patched: Some(patched),
                original: Some(original),
            };
            [0, 1, 3, 4, 5, 6, 7, 0xC001].map(|v| spawns.may_be_keen(v, &[1, 2, 3]))
        };
        assert_eq!(
            keen(&original, &original),
            [false, true, true, false, false, false, false, false]
        );
        assert_eq!(
            keen(&patched, &original),
            [false, true, true, true, false, true, false, false]
        );
        // Another release has its list elsewhere, so that can't be told.
        assert_eq!(
            keen(&[], &[]),
            [false, true, true, true, true, true, true, false]
        );
    }

    #[test]
    fn points_as_patched_where_the_program_lists_them() {
        let tables = tables("keen4").unwrap();
        let original = [vec![7; 3], words(GALAXY_POINTS), words(&[0, 0])].concat();
        let mut patched = original.clone();
        // 100 points become 300, and a raygun gives 50.
        patched[3 + 4 * 2..][..2].copy_from_slice(&300u16.to_le_bytes());
        patched[3 + 11 * 2] = 50;
        let points = points(tables, &original, &patched);
        assert_eq!(points["points100"], 300);
        assert_eq!(points["points200"], 200);
        assert_eq!(points["raygun"], 50);
        assert!(super::points(tables, &[0; 9], &patched).is_empty());
    }
}
