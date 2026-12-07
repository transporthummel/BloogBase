//! Keen 1-3 levels as the games read them: a 32-bit unpacked size, then
//! RLEW words (`$FEFE`, a count, a word). 16 header words (width 0, height
//! 1, a plane's size in bytes 7), the tile plane from word 16, the info
//! plane after it ("Keen 1-3 Level format", ModdingWiki).

/// A level or world map, unpacked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    pub width: usize,
    pub height: usize,
    /// All words, as many as the file states, padded where it ends early.
    words: Vec<u16>,
    /// The size the file states, in words.
    stated: usize,
}

const MARKER: u16 = 0xFEFE;

/// The info value of the start, where Keen stands at a new game.
pub const START: u16 = 0xFF;
const HEADER: usize = 16;

impl Map {
    /// Reads a level file; `None` if it isn't one. Some world maps state a
    /// size a few bytes short (Keen 2.5's info plane lacks its last two
    /// words): the missing words are 0, as the game finds them.
    pub fn read(data: &[u8]) -> Option<Map> {
        let size = u32::from_le_bytes(data.get(..4)?.try_into().ok()?) as usize / 2;
        if !(HEADER..=1 << 20).contains(&size) {
            return None;
        }
        let mut input = data[4..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|w| u16::from_le_bytes([w[0], w[1]]));
        let mut words = Vec::with_capacity(size);
        while words.len() < size {
            match input.next() {
                Some(MARKER) => {
                    let (count, value) = input.next().zip(input.next())?;
                    words.extend(std::iter::repeat_n(value, usize::from(count)));
                }
                Some(w) => words.push(w),
                None => break,
            }
        }
        words.truncate(size);
        let (width, height) = (usize::from(words[0]), usize::from(words[1]));
        let plane = usize::from(words[7]) / 2;
        if width == 0 || height == 0 || plane < width * height {
            return None;
        }
        let stated = size;
        let wanted = HEADER + 2 * plane;
        if words.len() < wanted {
            words.resize(wanted, 0);
        }
        Some(Map {
            width,
            height,
            words,
            stated,
        })
    }

    /// The file, packed again; as long as the original stated.
    pub fn write(&self) -> Vec<u8> {
        let words = &self.words[..self.stated.min(self.words.len())];
        let mut out = ((words.len() * 2) as u32).to_le_bytes().to_vec();
        let mut put = |w: u16| out.extend(w.to_le_bytes());
        let mut i = 0;
        while i < words.len() {
            let w = words[i];
            let run = words[i..]
                .iter()
                .take(usize::from(u16::MAX))
                .take_while(|&&x| x == w)
                .count();
            if run > 3 || w == MARKER {
                put(MARKER);
                put(run as u16);
                put(w);
            } else {
                for _ in 0..run {
                    put(w);
                }
            }
            i += run;
        }
        out
    }

    fn plane(&self) -> usize {
        usize::from(self.words[7]) / 2
    }

    fn at(&self, plane: usize, x: usize, y: usize) -> usize {
        HEADER + plane * self.plane() + y * self.width + x
    }

    pub fn tile(&self, x: usize, y: usize) -> u16 {
        self.words[self.at(0, x, y)]
    }

    pub fn info(&self, x: usize, y: usize) -> u16 {
        self.words[self.at(1, x, y)]
    }

    pub fn set_tile(&mut self, x: usize, y: usize, tile: u16) {
        let at = self.at(0, x, y);
        self.words[at] = tile;
    }

    pub fn set_info(&mut self, x: usize, y: usize, info: u16) {
        let at = self.at(1, x, y);
        self.words[at] = info;
    }

    /// Every tile of the tile plane.
    pub fn tiles(&self) -> impl Iterator<Item = u16> + '_ {
        let start = self.at(0, 0, 0);
        self.words[start..start + self.width * self.height]
            .iter()
            .copied()
    }

    /// Every spot, row by row.
    pub fn spots(&self) -> impl Iterator<Item = (usize, usize)> + use<> {
        let (w, h) = (self.width, self.height);
        (0..h).flat_map(move |y| (0..w).map(move |x| (x, y)))
    }

    /// Where a new game starts Keen: the first spot, row by row, with
    /// [`START`] (`GetPlayerPosition`, `KEENDEMO.C`).
    pub fn start(&self) -> Option<(usize, usize)> {
        self.spots().find(|&(x, y)| self.info(x, y) == START)
    }

    /// Starts Keen at `(x, y)` instead.
    pub fn move_start(&mut self, (x, y): (usize, usize)) {
        if let Some((sx, sy)) = self.start() {
            self.set_info(sx, sy, 0);
        }
        self.set_info(x, y, START);
    }

    /// Where the game finds the entrance of `level` (`ScanWorldMap`,
    /// `KEENDEMO.C`): the first spot, row by row, whose info is the number,
    /// the `$8000` that blocks the way left out; 2x2 tiles when the spot to
    /// its right has the same value.
    pub fn entrance(&self, level: u16) -> Option<Entrance> {
        let (x, y) = self
            .spots()
            .find(|&(x, y)| self.info(x, y) & 0x7FFF == level)?;
        let wide = x + 1 < self.width && self.info(x + 1, y) & 0x7FFF == level;
        Some(Entrance { x, y, wide })
    }

    /// Marks `level` done as the game does on reading the world map: its
    /// number off the info plane, and the "done" tiles on.
    pub fn mark_done(&mut self, level: u16, done: &DoneTiles) {
        let Some(Entrance { x, y, wide }) = self.entrance(level) else {
            return;
        };
        if !wide {
            self.set_info(x, y, 0);
            self.set_tile(x, y, done.single);
            return;
        }
        for (i, (dx, dy)) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
            if x + dx < self.width && y + dy < self.height {
                self.set_info(x + dx, y + dy, 0);
                self.set_tile(x + dx, y + dy, done.wide[i]);
            }
        }
    }
}

/// A level's entrance on the world map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entrance {
    pub x: usize,
    pub y: usize,
    /// 2x2 tiles rather than one.
    pub wide: bool,
}

/// The tiles a done level's entrance gets: Keen 1 and 2 77, and 78-81 for
/// a 2x2 one; Keen 3 56, 52-55. Mods may patch them (Episode Smile).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoneTiles {
    pub single: u16,
    /// Top left, top right, bottom left, bottom right.
    pub wide: [u16; 4],
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A map of `width` x `height` with `tiles` and `info`, row by row, as
    /// a file; planes padded to 16 bytes as the editors write them.
    pub(crate) fn map_file(width: usize, height: usize, tiles: &[u16], info: &[u16]) -> Vec<u8> {
        let plane = (width * height * 2).div_ceil(16) * 16;
        let mut words = vec![0u16; HEADER + plane];
        words[0] = width as u16;
        words[1] = height as u16;
        words[7] = plane as u16;
        words[HEADER..HEADER + tiles.len()].copy_from_slice(tiles);
        let info_at = HEADER + plane / 2;
        words[info_at..info_at + info.len()].copy_from_slice(info);
        let map = Map {
            width,
            height,
            stated: words.len(),
            words,
        };
        map.write()
    }

    const DONE: DoneTiles = DoneTiles {
        single: 77,
        wide: [78, 79, 80, 81],
    };

    #[test]
    fn reads_and_writes_the_same_file() {
        let tiles: Vec<u16> = (0..12).map(|i| if i < 6 { 5 } else { 0xFEFE }).collect();
        let file = map_file(4, 3, &tiles, &[0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255]);
        let map = Map::read(&file).unwrap();
        assert_eq!((map.width, map.height), (4, 3));
        assert_eq!(map.tile(1, 1), 5);
        assert_eq!(map.tile(3, 2), 0xFEFE);
        assert_eq!(map.info(1, 0), 1);
        assert_eq!(map.info(3, 2), 255);
        assert_eq!(map.write(), file);
        assert_eq!(Map::read(&map.write()), Some(map));
    }

    #[test]
    fn a_size_stated_short_reads_with_zeros() {
        // 2x2 planes of 8 words each: the header, 8 tile words, then the
        // info plane; the size leaves out the info plane's last 5 words.
        let mut file = map_file(2, 2, &[1, 2, 3, 4], &[5, 6, 7, 8]);
        let size = ((HEADER + 8 + 3) * 2) as u32;
        file[..4].copy_from_slice(&size.to_le_bytes());
        let short = Map::read(&file).unwrap();
        assert_eq!((short.info(0, 1), short.info(1, 1)), (7, 0));
        assert_eq!(&short.write()[..4], &size.to_le_bytes());
        assert_eq!(Map::read(&short.write()), Some(short));
        assert!(Map::read(b"\x02\0\0\0\0\0").is_none());
    }

    #[test]
    fn done_levels_are_marked_as_the_game_marks_them() {
        // Level 1 one tile, level 2 2x2 and blocking the way.
        #[rustfmt::skip]
        let info = [
            0, 1, 0, 0,
            0, 0x8002, 0x8002, 0,
            0, 0x8002, 0x8002, 1,
        ];
        let file = map_file(4, 3, &[9; 12], &info);
        let mut map = Map::read(&file).unwrap();
        assert_eq!(
            map.entrance(2),
            Some(Entrance {
                x: 1,
                y: 1,
                wide: true
            })
        );
        map.mark_done(1, &DONE);
        map.mark_done(2, &DONE);
        map.mark_done(3, &DONE);
        assert_eq!((map.info(1, 0), map.tile(1, 0)), (0, 77));
        // The game marks the first spot only.
        assert_eq!((map.info(3, 2), map.tile(3, 2)), (1, 9));
        let wide: Vec<(u16, u16)> = [(1, 1), (2, 1), (1, 2), (2, 2)]
            .iter()
            .map(|&(x, y)| (map.info(x, y), map.tile(x, y)))
            .collect();
        assert_eq!(wide, [(0, 78), (0, 79), (0, 80), (0, 81)]);
    }
}
