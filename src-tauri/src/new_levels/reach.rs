//! Which level entrances on a Keen 1-3 world map Keen reaches from the
//! start, as the game moves him: over the tiles' walls, with done levels
//! opening the way, Keen 1's teleporters and secret exits, Keen 3's
//! teleporters and Messie followed (`KEENDEMO.C`, `KEEN3ACT.C`). Some packs
//! redrew only the map's tiles and left the original's level numbers in the
//! info plane; those aren't reached.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::map::{DoneTiles, Map};

/// Keen 1's `warpspots`: where its teleporters go (the first two) and its
/// secret exits (the third), `KEENDEMO.C`.
pub const KEEN1_WARPS: [(usize, usize); 3] = [(28, 6), (36, 5), (62, 37)];

use super::map::START;

/// Messie's path in Keen 3, and where she lets Keen off.
const MESSIE: [u16; 2] = [0x2000, 0x2100];
const MESSIE_STOP: u16 = 0x2200;

/// The rules a world map is walked by.
pub struct Walk<'a> {
    pub game: &'a str,
    /// The levels with a file; other numbers aren't entrances.
    pub levels: &'a BTreeSet<u16>,
    /// The tile info's walls by tile: north, east, south, west.
    pub walls: [&'a [u16]; 4],
    pub done: DoneTiles,
}

impl Walk<'_> {
    fn level(&self, info: u16) -> Option<u16> {
        let n = info & 0x7FFF;
        (n < 0x100 && self.levels.contains(&n)).then_some(n)
    }

    fn blocks(&self, side: usize, tile: u16, info: u16) -> bool {
        info & 0x8000 != 0
            || self.walls[side]
                .get(usize::from(tile))
                .is_some_and(|&w| w != 0)
    }

    /// Keen 3's teleporters, by their index (`ScanWorldMap`).
    fn teleporters(&self, map: &Map) -> BTreeMap<u16, (usize, usize)> {
        let mut teleporters = BTreeMap::new();
        if self.game == "keen3" {
            for (x, y) in map.spots() {
                let v = map.info(x, y) & 0x7FFF;
                if v & 0xF00 == 0xF00 {
                    teleporters.insert((v & 0xF0) >> 4, (x, y));
                }
            }
        }
        teleporters
    }

    /// Where Keen gets to without walking from `spot`, whose info is `v`:
    /// a teleporter's or Messie's destinations.
    fn jumps(
        &self,
        map: &Map,
        teleporters: &BTreeMap<u16, (usize, usize)>,
        spot: (usize, usize),
        v: u16,
    ) -> Vec<(usize, usize)> {
        if self.game == "keen1" && v & 0x20 != 0 && v < 0x100 && v != START {
            KEEN1_WARPS
                .get(usize::from(v & 3).wrapping_sub(1))
                .copied()
                .into_iter()
                .collect()
        } else if self.game == "keen3" && v & 0x7FFF & 0xF00 == 0xF00 {
            teleporters.get(&(v & 0xF)).copied().into_iter().collect()
        } else if self.game == "keen3" && MESSIE.contains(&v) {
            messie_stops(map, spot)
        } else {
            Vec::new()
        }
    }

    /// The entrances reached from `starts` in one go, and the spots Keen
    /// gets to from there without walking: teleporters and Messie.
    fn fill(
        &self,
        map: &Map,
        starts: &BTreeSet<(usize, usize)>,
    ) -> (BTreeSet<u16>, BTreeSet<(usize, usize)>) {
        let teleporters = self.teleporters(map);
        let mut seen = starts.clone();
        let mut todo: Vec<(usize, usize)> = starts.iter().copied().collect();
        let mut hits = BTreeSet::new();
        let mut jumps = BTreeSet::new();
        while let Some((x, y)) = todo.pop() {
            for (dx, dy, side) in STEPS {
                let Some(spot) = neighbour(map, (x, y), dx, dy) else {
                    continue;
                };
                let v = map.info(spot.0, spot.1);
                if dx != 0 && dy != 0 && !MESSIE.contains(&v) {
                    continue;
                }
                if let Some(n) = self.level(v) {
                    hits.insert(n);
                } else {
                    jumps.extend(self.jumps(map, &teleporters, spot, v));
                }
                let Some(side) = side else { continue };
                if seen.contains(&spot) || self.blocks(side, map.tile(spot.0, spot.1), v) {
                    continue;
                }
                seen.insert(spot);
                todo.push(spot);
            }
        }
        (hits, jumps)
    }

    /// Every level Keen reaches, each one done in turn opening the way on;
    /// `secret_exit` tells Keen 1 levels that lead to the third warp spot.
    /// `None` without a start.
    pub fn reachable(&self, map: &Map, secret_exit: impl Fn(u16) -> bool) -> Option<BTreeSet<u16>> {
        let start = map.start()?;
        let mut map = map.clone();
        let mut starts = BTreeSet::from([start]);
        let mut done: BTreeSet<u16> = BTreeSet::new();
        loop {
            let (hits, mut jumps) = self.fill(&map, &starts);
            let new: Vec<u16> = hits.difference(&done).copied().collect();
            if self.game == "keen1" && new.iter().any(|&n| secret_exit(n)) {
                jumps.insert(KEEN1_WARPS[2]);
            }
            jumps.retain(|j| !starts.contains(j));
            if new.is_empty() && jumps.is_empty() {
                return Some(done);
            }
            for &n in &new {
                map.mark_done(n, &self.done);
            }
            done.extend(new);
            starts.extend(jumps);
        }
    }

    /// The spots Keen could start on near an entrance of `levels`: the
    /// levels nearest to the start first (teleporters and Messie
    /// followed), and for each the spots up to [`NEAR`] steps from it,
    /// nearest first. Only plain spots (info 0) Keen walks to, where the
    /// game shows him ([`in_view`]). Empty where he starts beside one
    /// already. Entrances that show nothing ([`hidden`]) don't count.
    pub fn near(&self, map: &Map, levels: &BTreeSet<u16>) -> Vec<((usize, usize), u16)> {
        let Some(start) = map.start() else {
            return Vec::new();
        };
        let teleporters = self.teleporters(map);
        let hidden = hidden(map, |v| self.level(v).filter(|n| levels.contains(n)));
        let mut seen = BTreeSet::from([start]);
        let mut todo = VecDeque::from([start]);
        // The levels as Keen comes by them, with their entrances.
        let mut order: Vec<(u16, BTreeSet<(usize, usize)>)> = Vec::new();
        while let Some(spot) = todo.pop_front() {
            for (dx, dy, side) in STEPS {
                let Some(to) = neighbour(map, spot, dx, dy) else {
                    continue;
                };
                let v = map.info(to.0, to.1);
                if dx != 0 && dy != 0 && !MESSIE.contains(&v) {
                    continue;
                }
                let mut next = Vec::new();
                match self.level(v).filter(|n| levels.contains(n)) {
                    Some(n) if side.is_some() && !hidden.contains(&to) => {
                        if spot == start {
                            return Vec::new();
                        }
                        match order.iter_mut().find(|(m, _)| *m == n) {
                            Some((_, entrances)) => {
                                entrances.insert(to);
                            }
                            None => order.push((n, BTreeSet::from([to]))),
                        }
                    }
                    _ => next = self.jumps(map, &teleporters, to, v),
                }
                if let Some(side) = side
                    && !self.blocks(side, map.tile(to.0, to.1), v)
                {
                    next.push(to);
                }
                for to in next {
                    if seen.insert(to) {
                        todo.push_back(to);
                    }
                }
            }
        }
        let mut found = Vec::new();
        for (n, entrances) in order {
            // Rings around the entrances, over the spots Keen walks to.
            let mut reached = entrances.clone();
            let mut ring = entrances;
            for _ in 0..NEAR {
                ring = ring
                    .iter()
                    .flat_map(|&spot| {
                        STEPS[1..5]
                            .iter()
                            .filter_map(move |&(dx, dy, _)| neighbour(map, spot, dx, dy))
                    })
                    .filter(|to| seen.contains(to) && !reached.contains(to))
                    .collect();
                reached.extend(&ring);
                found.extend(
                    ring.iter()
                        .filter(|&&(x, y)| map.info(x, y) == 0 && in_view(map, (x, y)))
                        .map(|&spot| (spot, n)),
                );
            }
        }
        found
    }

    /// The entrances around Keen 1's third warp spot, where secret exits
    /// lead.
    pub fn behind_secret_exit(&self, map: &Map) -> BTreeSet<u16> {
        let (x, y) = KEEN1_WARPS[2];
        if x >= map.width || y >= map.height {
            return BTreeSet::new();
        }
        self.fill(map, &BTreeSet::from([(x, y)])).0
    }
}

/// How many steps from a level's entrance Keen may start: a level by the
/// map's edge has no spot beside it the game shows him on.
const NEAR: usize = 4;

/// A step, and the wall of the tile stepped on that stops it; diagonal
/// ones only on Messie's path.
const STEPS: [(isize, isize, Option<usize>); 9] = [
    (0, 0, None),
    (0, 1, Some(0)),
    (0, -1, Some(2)),
    (1, 0, Some(3)),
    (-1, 0, Some(1)),
    (1, 1, None),
    (1, -1, None),
    (-1, 1, None),
    (-1, -1, None),
];

/// Whether the game shows Keen when a new game starts him at `(x, y)`: it
/// puts the view 9 tiles left of him and 3 above (`KEENDEMO.C` 446), and
/// doesn't keep it on the map until he moves; on it, the view is 2 tiles
/// off the left and top edges, and a screen of 21 x 14 tiles and one off
/// the right and bottom (`KEENMAIN.C` 440).
pub fn in_view(map: &Map, (x, y): (usize, usize)) -> bool {
    (11..=map.width.saturating_sub(13)).contains(&x)
        && (5..=map.height.saturating_sub(12)).contains(&y)
}

/// The entrances that show nothing: spots of a level, side by side, none
/// of whose tiles stands out from the plain ground (info 0) next to it.
/// A.R.'s Keen 1 Levelpack has such spots for levels 83 and 84 by the
/// start, their entrances far off; Keen 1 BwB Level's spots under the
/// start count, the ship among them.
fn hidden(map: &Map, level: impl Fn(u16) -> Option<u16>) -> BTreeSet<(usize, usize)> {
    let blends_in = |spot: (usize, usize)| {
        STEPS[1..5]
            .iter()
            .filter_map(|&(dx, dy, _)| neighbour(map, spot, dx, dy))
            .any(|o| map.info(o.0, o.1) == 0 && map.tile(o.0, o.1) == map.tile(spot.0, spot.1))
    };
    let mut seen = BTreeSet::new();
    let mut hidden = BTreeSet::new();
    for spot in map.spots() {
        let Some(n) = level(map.info(spot.0, spot.1)) else {
            continue;
        };
        if !seen.insert(spot) {
            continue;
        }
        let mut group = vec![spot];
        let mut todo = vec![spot];
        while let Some(at) = todo.pop() {
            for &(dx, dy, _) in &STEPS[1..5] {
                if let Some(to) = neighbour(map, at, dx, dy)
                    && level(map.info(to.0, to.1)) == Some(n)
                    && seen.insert(to)
                {
                    group.push(to);
                    todo.push(to);
                }
            }
        }
        if group.iter().all(|&s| blends_in(s)) {
            hidden.extend(group);
        }
    }
    hidden
}

fn neighbour(map: &Map, (x, y): (usize, usize), dx: isize, dy: isize) -> Option<(usize, usize)> {
    let x = x.checked_add_signed(dx).filter(|&x| x < map.width)?;
    let y = y.checked_add_signed(dy).filter(|&y| y < map.height)?;
    Some((x, y))
}

/// Where Messie lets Keen off when he gets on at `at`: every stop next to
/// her path, which runs on diagonally too.
fn messie_stops(map: &Map, at: (usize, usize)) -> Vec<(usize, usize)> {
    let around = |spot| {
        (-1..=1)
            .flat_map(move |dx| (-1..=1).map(move |dy| (dx, dy)))
            .filter_map(move |(dx, dy)| neighbour(map, spot, dx, dy))
    };
    let mut path = BTreeSet::from([at]);
    let mut todo = vec![at];
    while let Some(spot) = todo.pop() {
        for next in around(spot) {
            if MESSIE.contains(&map.info(next.0, next.1)) && path.insert(next) {
                todo.push(next);
            }
        }
    }
    path.iter()
        .flat_map(|&spot| around(spot))
        .filter(|&(x, y)| map.info(x, y) == MESSIE_STOP)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::map::tests::map_file;
    use super::*;

    const DONE: DoneTiles = DoneTiles {
        single: 77,
        wide: [78, 79, 80, 81],
    };

    /// Tile 1 is a wall on all sides, 0 and the done tiles open.
    fn walls() -> Vec<u16> {
        (0..100).map(|t| u16::from(t == 1)).collect()
    }

    fn walk<'a>(game: &'a str, levels: &'a BTreeSet<u16>, walls: &'a [u16]) -> Walk<'a> {
        Walk {
            game,
            levels,
            walls: [walls; 4],
            done: DONE,
        }
    }

    #[test]
    fn done_levels_open_the_way() {
        // Start at the left; level 1 blocks the corridor to level 2;
        // level 3 is walled in; 9 has no file.
        #[rustfmt::skip]
        let tiles = [
            1, 1, 1, 1, 1, 1,
            0, 0, 0, 0, 0, 1,
            1, 1, 1, 1, 1, 1,
            1, 0, 1, 1, 1, 1,
        ];
        #[rustfmt::skip]
        let info = [
            0, 0, 0, 0, 0, 0,
            0xFF, 0, 0x8001, 0, 2, 9,
            0, 0, 0, 0, 0, 0,
            0, 3, 0, 0, 0, 0,
        ];
        let map = Map::read(&map_file(6, 4, &tiles, &info)).unwrap();
        let levels = BTreeSet::from([1, 2, 3]);
        let walls = walls();
        let reached = walk("keen2", &levels, &walls).reachable(&map, |_| false);
        assert_eq!(reached, Some(BTreeSet::from([1, 2])));
    }

    #[test]
    fn keen1_teleporters_and_secret_exits_are_followed() {
        let (w, h) = (64, 40);
        let mut tiles = vec![1u16; w * h];
        let mut info = vec![0u16; w * h];
        // From the start a teleporter to the first warp spot, where level
        // 1 is; its secret exit leads to level 14 at the third.
        for (x, y, v) in [
            (1, 1, 0xFF),
            (2, 1, 0x21),
            (28, 6, 0),
            (29, 6, 1),
            (62, 37, 0),
            (63, 37, 14),
        ] {
            tiles[y * w + x] = 0;
            info[y * w + x] = v;
        }
        let map = Map::read(&map_file(w, h, &tiles, &info)).unwrap();
        let levels = BTreeSet::from([1, 14]);
        let walls = walls();
        let walk = walk("keen1", &levels, &walls);
        assert_eq!(
            walk.reachable(&map, |n| n == 1),
            Some(BTreeSet::from([1, 14]))
        );
        assert_eq!(walk.reachable(&map, |_| false), Some(BTreeSet::from([1])));
        assert_eq!(walk.behind_secret_exit(&map), BTreeSet::from([14]));
    }

    #[test]
    fn keen3_teleporters_and_messie_are_followed() {
        let (w, h) = (12, 3);
        let mut tiles = vec![1u16; w * h];
        let mut info = vec![0u16; w * h];
        // A teleporter (index 1) to the one with index 2, next to level 1;
        // Messie, whose path runs diagonally, to a stop next to level 2.
        for (x, y, v) in [
            (0, 0, 0xFF),
            (1, 0, 0xF12),
            (5, 0, 0xF21),
            (6, 0, 1),
            (9, 1, 0x2200),
            (10, 1, 2),
        ] {
            tiles[y * w + x] = 0;
            info[y * w + x] = v;
        }
        let path = [(0, 1, 0x2000), (1, 2, 0x2100), (2, 1, 0x2000)];
        let path = path.into_iter().chain((3..9).map(|x| (x, 1, 0x2000)));
        for (x, y, v) in path {
            info[y * w + x] = v;
        }
        let map = Map::read(&map_file(w, h, &tiles, &info)).unwrap();
        let levels = BTreeSet::from([1, 2]);
        let walls = walls();
        let reached = walk("keen3", &levels, &walls).reachable(&map, |_| false);
        assert_eq!(reached, Some(BTreeSet::from([1, 2])));
    }

    #[test]
    fn no_start_reaches_nothing() {
        let map = Map::read(&map_file(2, 1, &[0, 0], &[1, 0])).unwrap();
        let levels = BTreeSet::from([1]);
        let walls = walls();
        assert_eq!(
            walk("keen2", &levels, &walls).reachable(&map, |_| false),
            None
        );
    }
}
