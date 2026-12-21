//! The maps of Keen 4-6 (`GAMEMAPS`). See
//! <https://moddingwiki.shikadi.net/wiki/GameMaps_Format> and
//! <https://moddingwiki.shikadi.net/wiki/Carmack_compression>.

const RLEW_TAG: u16 = 0xABCD;
/// The tag and 100 offsets of 4 bytes.
const MAP_HEAD_LEN: usize = 2 + 100 * 4;
const HEADER_LEN: usize = 38;
/// The most tiles a plane has: more than the games have memory for.
const MAX_TILES: usize = 1 << 16;

/// A level's three planes (tiles, foreground, info), unpacked.
#[derive(Debug, PartialEq, Eq)]
pub struct Level {
    pub width: u16,
    pub height: u16,
    pub planes: [Vec<u16>; 3],
}

/// `GAMEMAPS` with its map header (`MAPHEAD`): the RLEW tag, then where
/// each map's header is ("Galaxy file formats", ModdingWiki).
pub struct Maps {
    tag: u16,
    offsets: Vec<u32>,
    data: Vec<u8>,
    carmack: bool,
}

impl Maps {
    /// `None` where `head` is too short for a header table.
    pub fn new(head: &[u8], data: Vec<u8>) -> Option<Maps> {
        let tag = u16::from_le_bytes(head.get(..2)?.try_into().ok()?);
        let offsets = head
            .get(2..2 + 100 * 4)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect();
        Some(Maps {
            tag,
            offsets,
            data,
            carmack: true,
        })
    }

    /// The maps of a `MAPTEMP`, as the level editor writes them before they
    /// are packed for the game: without the Carmack step. Some source mods
    /// play from it.
    pub fn new_unpacked(head: &[u8], data: Vec<u8>) -> Option<Maps> {
        Some(Maps {
            carmack: false,
            ..Maps::new(head, data)?
        })
    }

    /// The maps `data` holds, by the first header table in the executable
    /// `image` that leads to one: a source mod's executable has its own.
    pub fn find(image: &[u8], data: &[u8]) -> Option<Maps> {
        let head = image
            .windows(MAP_HEAD_LEN)
            .filter(|w| w[..2] == RLEW_TAG.to_le_bytes())
            .find(|w| {
                let mut any = false;
                w[2..].as_chunks::<4>().0.iter().all(|b| {
                    let at = u32::from_le_bytes(*b);
                    let none = at == 0 || at == u32::MAX;
                    any |= !none;
                    none || at as usize + HEADER_LEN <= data.len()
                }) && any
            })?;
        let maps = Maps::new(head, data.to_vec())?;
        let reads = maps.numbers().any(|n| maps.level(n).is_some());
        reads.then_some(maps)
    }

    /// The maps there are, by number.
    pub fn numbers(&self) -> impl Iterator<Item = u16> + '_ {
        (0..100).filter(|&n| self.header(n).is_some())
    }

    /// Map `n`'s header: where its planes are and how long, its size and
    /// name.
    fn header(&self, n: u16) -> Option<&[u8]> {
        let at = *self.offsets.get(usize::from(n))? as usize;
        if at == 0 || at == 0xFFFF_FFFF {
            return None;
        }
        self.data.get(at..at + HEADER_LEN)
    }

    /// The name map `n` has in the level editor.
    pub fn name(&self, n: u16) -> Option<String> {
        let name = &self.header(n)?[22..38];
        let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
        let name = String::from_utf8_lossy(&name[..end]).trim().to_string();
        (!name.is_empty()).then_some(name)
    }

    /// Map `n`, unpacked: Carmack, then RLEW.
    pub fn level(&self, n: u16) -> Option<Level> {
        let h = self.header(n)?;
        let word = |at: usize| u16::from_le_bytes([h[at], h[at + 1]]);
        let (width, height) = (word(18), word(20));
        let size = usize::from(width) * usize::from(height);
        if size == 0 || size > MAX_TILES {
            return None;
        }
        let plane = |p: usize| -> Option<Vec<u16>> {
            let start = u32::from_le_bytes(h[p * 4..p * 4 + 4].try_into().ok()?) as usize;
            let length = usize::from(word(12 + p * 2));
            if length == 0 {
                return Some(Vec::new());
            }
            let packed = self.data.get(start..start + length)?;
            if !self.carmack {
                let (words, _) = packed.as_chunks::<2>();
                let words: Vec<u16> = words.iter().map(|w| u16::from_le_bytes(*w)).collect();
                return Some(rlew(words.get(1..)?, self.tag, size));
            }
            let expanded = usize::from(u16::from_le_bytes(packed.get(..2)?.try_into().ok()?));
            let words = carmack(&packed[2..], expanded / 2)?;
            Some(rlew(words.get(1..)?, self.tag, size))
        };
        Some(Level {
            width,
            height,
            planes: [plane(0)?, plane(1)?, plane(2)?],
        })
    }
}

/// `count` words unpacked from Carmack compression: `$A7` and a count
/// copy words from a byte's distance back, `$A8` from a word's offset from
/// the start; a count of 0 is the tag's own word, its low byte following.
fn carmack(data: &[u8], count: usize) -> Option<Vec<u16>> {
    let mut out: Vec<u16> = Vec::with_capacity(count);
    let mut bytes = data.iter().copied();
    while out.len() < count {
        let (low, high) = (bytes.next()?, bytes.next()?);
        let n = usize::from(low);
        match high {
            0xA7 | 0xA8 if n == 0 => out.push(u16::from_le_bytes([bytes.next()?, high])),
            0xA7 | 0xA8 => {
                let from = if high == 0xA7 {
                    out.len().checked_sub(usize::from(bytes.next()?))?
                } else {
                    usize::from(u16::from_le_bytes([bytes.next()?, bytes.next()?]))
                };
                for i in from..from + n {
                    out.push(*out.get(i)?);
                }
            }
            _ => out.push(u16::from_le_bytes([low, high])),
        }
    }
    out.truncate(count);
    Some(out)
}

/// `size` words unpacked from RLEW: `tag`, a count, a word; 0 where the
/// data ends early.
fn rlew(words: &[u16], tag: u16, size: usize) -> Vec<u16> {
    let mut out = Vec::with_capacity(size);
    let mut input = words.iter().copied();
    while out.len() < size {
        match input.next() {
            Some(w) if w == tag => {
                let (Some(n), Some(v)) = (input.next(), input.next()) else {
                    break;
                };
                out.extend(std::iter::repeat_n(v, usize::from(n)));
            }
            Some(w) => out.push(w),
            None => break,
        }
    }
    out.resize(size, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carmack_copies_near_and_far() {
        // 1, 2, the two again from 2 back, $A7 as a word, the first three
        // again from the start.
        let data = [
            0x01, 0x00, 0x02, 0x00, 0x02, 0xA7, 0x02, 0x00, 0xA7, 0x33, 0x03, 0xA8, 0x00, 0x00,
        ];
        assert_eq!(carmack(&data, 8).unwrap(), [1, 2, 1, 2, 0xA733, 1, 2, 1]);
        assert_eq!(carmack(&[0x05, 0xA7, 0x09], 5), None);
    }

    #[test]
    fn rlew_repeats_and_pads() {
        assert_eq!(rlew(&[7, 0xABCD, 3, 9, 8], 0xABCD, 6), [7, 9, 9, 9, 8, 0]);
    }

    #[test]
    fn finds_the_header_table_in_a_program() {
        // Map 2, one tile: each plane is its unpacked size, then RLEW data
        // (its size, one word).
        let mut data = b"TED5v1.0".to_vec();
        let plane = data.len() as u32;
        data.extend([4, 0, 2, 0, 9, 0]);
        let at = data.len() as u32;
        for _ in 0..3 {
            data.extend(plane.to_le_bytes());
        }
        for word in [6u16, 6, 6, 1, 1] {
            data.extend(word.to_le_bytes());
        }
        data.extend(*b"Slug Village\0\0\0\0");
        // The tag alone, as code may have it, isn't one.
        let mut image = vec![0xCD, 0xAB, 0xFF, 0xFF, 0x00, 0x7F];
        image.extend([0x90; 500]);
        image.extend(RLEW_TAG.to_le_bytes());
        for n in 0..100u32 {
            image.extend((if n == 2 { at } else { 0 }).to_le_bytes());
        }
        let maps = Maps::find(&image, &data).unwrap();
        assert_eq!(maps.numbers().collect::<Vec<_>>(), [2]);
        assert_eq!(maps.name(2).as_deref(), Some("Slug Village"));
        assert_eq!(maps.level(2).unwrap().planes[0], [9]);
        assert!(Maps::find(&image[..400], &data).is_none());
    }
}
