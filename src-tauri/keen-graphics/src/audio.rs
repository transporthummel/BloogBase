//! The sounds and music of a game. Keen 4-6 and Keen Dreams keep them in
//! `AUDIO` (`KDREAMS.AUD`), packed like EGAGRAPH, with the offsets and the
//! Huffman tree in the executable
//! (<https://moddingwiki.shikadi.net/wiki/AudioT_Format>); Keen 1 has PC
//! speaker sounds only in `SOUNDS`, Keen 2 and 3 the same in the executable
//! (<https://moddingwiki.shikadi.net/wiki/Inverse_Frequency_Sound_format>).

use crate::Error;
use crate::egagraph::read_offset;
use crate::huffman::{self, Dictionary};

/// As stored, unpacked; to compare and count.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Audio {
    /// By number, as the PC speaker and the AdLib card play it, one after
    /// the other; empty where a slot is.
    pub sounds: Vec<Vec<u8>>,
    pub music: Vec<Vec<u8>>,
}

/// Unpacks a chunk.
type Read = dyn Fn(&[u8]) -> Vec<u8>;

/// The tag Muse, which wrote these files, puts after each kind of chunk.
const TAG: &[u8] = b"!ID!";

impl Audio {
    /// `AUDIO` with its offsets from a file `head` of their own, else from
    /// the unpacked executable `image`, and the Huffman tree from there.
    pub fn from_galaxy(data: &[u8], head: Option<&[u8]>, image: &[u8]) -> Result<Audio, Error> {
        let found;
        let head = match head {
            Some(head) => head,
            None => {
                found = find_header(image, data.len())
                    .ok_or(Error::Format("AUDIOHED not found in the executable"))?;
                &found
            }
        };
        let offsets: Vec<usize> = head
            .as_chunks::<4>()
            .0
            .iter()
            .map(|o| read_offset(o))
            .collect();
        // Each with its size when unpacked before it.
        let chunks: Vec<&[u8]> = offsets
            .windows(2)
            .map(|w| data.get(w[0]..w[1].min(data.len())).unwrap_or_default())
            .map(|c| {
                if c.len() <= 8 && c.starts_with(TAG) {
                    &[]
                } else {
                    c
                }
            })
            .collect();
        let first = chunks
            .iter()
            .find(|c| c.len() > 4)
            .ok_or(Error::Format("no sounds"))?;
        // Mods may leave them unpacked and patch the program to match.
        let read: Box<Read> = if is_pc_sound(first) {
            Box::new(<[u8]>::to_vec)
        } else if sized(first).is_some_and(is_pc_sound) {
            Box::new(|c| sized(c).unwrap_or_default().to_vec())
        } else {
            let dict = huffman::candidates(image)
                .filter_map(|at| Dictionary::parse(&image[at..]).ok())
                .find(|d| unpack(d, first).is_ok_and(|s| is_pc_sound(&s)))
                .ok_or(Error::Format("AUDIODCT not found in the executable"))?;
            Box::new(move |c| unpack(&dict, c).unwrap_or_default())
        };
        let (count, music_at) = kinds(&chunks, &read);
        Ok(Audio {
            sounds: (0..count)
                .map(|n| {
                    let pc = played(read(chunks[n]), 4, SPEAKER);
                    [pc, played(read(chunks[count + n]), 4, ADLIB)].concat()
                })
                .collect(),
            music: chunks[music_at..]
                .iter()
                .filter(|c| !c.is_empty())
                .map(|c| played(read(c), 2, 2))
                .collect(),
        })
    }

    /// The sounds of a `SOUNDS` file, or of the one in the executable
    /// `data`. Some editors leave the header of a file blank; the game
    /// doesn't read it.
    pub fn from_vorticons(data: &[u8]) -> Result<Audio, Error> {
        if let Some(sounds) = sounds(data) {
            return Ok(Audio {
                sounds,
                music: Vec::new(),
            });
        }
        let missing = Error::Format("no sounds");
        let at = data
            .windows(4)
            .enumerate()
            .filter(|(_, w)| *w == b"SND\0")
            .map(|(at, _)| at)
            .find(|&at| sounds(&data[at..]).is_some())
            .ok_or(missing.clone())?;
        Ok(Audio {
            sounds: sounds(&data[at..]).ok_or(missing)?,
            music: Vec::new(),
        })
    }
}

/// How far past the end of the file an offset may lie.
const PAST: usize = 4096;

/// The offsets in the executable `image`: from 0 to the size of the sound
/// file. The digitized sounds, which there are none of, may lie past the
/// start of the music (Keen 4-6) or the end of the file (Keen Dreams).
fn find_header(image: &[u8], len: usize) -> Option<Vec<u8>> {
    let needle = u32::try_from(len).ok()?.to_le_bytes();
    let ends = image.windows(4).enumerate().filter(|(_, w)| *w == needle);
    ends.filter_map(|(end, _)| {
        let mut at = end;
        while at >= 4 {
            at -= 4;
            match read_offset(&image[at..at + 4]) {
                0 if end - at < 16 => return None,
                0 => {
                    // Empty slots at the end have it too.
                    let rest = image[end..].as_chunks::<4>().0.iter();
                    let same = rest.take_while(|o| **o == needle).count();
                    return Some(image[at..end + same * 4].to_vec());
                }
                o if o > len + PAST => return None,
                _ => {}
            }
        }
        None
    })
    .next()
}

/// What comes before a sound's samples: their number and a priority; for
/// the AdLib card also the instrument and the octave.
const SPEAKER: usize = 6;
const ADLIB: usize = SPEAKER + 16 + 1;

/// `chunk` without what follows the part the game plays, which tools leave
/// there: its first `word` bytes say how much comes after `head`.
fn played(mut chunk: Vec<u8>, word: usize, head: usize) -> Vec<u8> {
    let len = chunk.iter().take(word).rev();
    let len = len.fold(0, |n, &b| n << 8 | usize::from(b));
    chunk.truncate(head.saturating_add(len));
    chunk
}

/// A chunk stored as it is after its size.
fn sized(chunk: &[u8]) -> Option<&[u8]> {
    let (len, rest) = chunk.split_first_chunk::<4>()?;
    rest.get(..u32::from_le_bytes(*len) as usize)
}

fn unpack(dict: &Dictionary, chunk: &[u8]) -> Result<Vec<u8>, Error> {
    let (len, packed) = chunk
        .split_first_chunk::<4>()
        .ok_or(Error::Format("chunk too short"))?;
    let len = u32::from_le_bytes(*len) as usize;
    if len > 1 << 20 {
        return Err(Error::Format("chunk implausibly large"));
    }
    dict.decode(packed, len)
}

/// Whether a chunk states its own length: that of the samples, after which
/// come a priority and mostly a zero byte or two.
fn is_pc_sound(chunk: &[u8]) -> bool {
    chunk.split_first_chunk::<4>().is_some_and(|(len, _)| {
        let len = u32::from_le_bytes(*len) as usize;
        (len + 6..=len + 8).contains(&chunk.len())
    })
}

/// How many sounds there are and where the music starts. The PC speaker's
/// come first, then as many for the AdLib card and as many digitized ones,
/// which no game has: their slots are empty or, in some mods, left out.
fn kinds(chunks: &[&[u8]], read: &Read) -> (usize, usize) {
    // As many as the releases of Keen 4, 5 and 6, the Keen 6 demos and
    // Keen Dreams have: mods fill the digitized ones' slots with something.
    match chunks.len() {
        162 => return (52, 156),
        206 => return (64, 192),
        189 => return (60, 180),
        146 => return (47, 141),
        84 => return (28, 84),
        _ => {}
    }
    // More may follow the last one's samples, as the tag, but not as much
    // as an AdLib sound has besides them.
    let speaker = |chunk: &&[u8]| {
        let chunk = read(chunk);
        let len = chunk.first_chunk::<4>().map(|l| u32::from_le_bytes(*l));
        len.and_then(|len| chunk.len().checked_sub(len as usize))
            .is_some_and(|more| (SPEAKER..ADLIB).contains(&more))
    };
    let half = &chunks[..chunks.len() / 2];
    let count = half.iter().rposition(speaker);
    let count = count.map_or(0, |last| last + 1);
    (count, count * 2)
}

/// Each sound's samples up to the end mark; `None` where `data` isn't a
/// sound file. How many there are tells the start of the first, right after
/// the list.
fn sounds(data: &[u8]) -> Option<Vec<Vec<u8>>> {
    let word = |at: usize| {
        Some(usize::from(u16::from_le_bytes([
            *data.get(at)?,
            *data.get(at + 1)?,
        ])))
    };
    let first = word(16)?;
    // Some leave a word or two between.
    if first % 16 > 4 || !(32..=257 * 16).contains(&first) {
        return None;
    }
    let count = first / 16 - 1;
    let sounds: Vec<Vec<u8>> = (1..=count)
        .map(|n| {
            let samples = data.get(word(n * 16)?..)?.as_chunks::<2>().0;
            let end = samples.iter().position(|s| *s == [0xFF, 0xFF])?;
            Some(samples[..end].concat())
        })
        .map(Option::unwrap_or_default)
        .collect();
    // In something else's bytes there are hardly any.
    let there = sounds.iter().filter(|s| !s.is_empty()).count();
    (there * 2 >= count).then_some(sounds)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sound of one sample as the PC speaker plays it, and what's
    /// compared of it.
    fn pc(sample: u8) -> Vec<u8> {
        vec![1, 0, 0, 0, 5, 0, sample, 0]
    }

    /// The same for the AdLib card, with a name after it.
    fn adlib(sample: u8) -> Vec<u8> {
        let mut chunk = vec![1, 0, 0, 0, 5, 0];
        chunk.extend([9; 17]);
        chunk.extend([sample, b'S', b'N', b'D', 0]);
        chunk
    }

    fn sound(sample: u8) -> Vec<u8> {
        [&pc(sample)[..7], &adlib(sample)[..24]].concat()
    }

    const MUSIC: [u8; 9] = [4, 0, 1, 2, 3, 4, b'M', b'U', b'S'];

    fn file(chunks: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>) {
        let mut head = vec![0; 4];
        let mut data = Vec::new();
        for chunk in chunks {
            data.extend(chunk);
            head.extend((data.len() as u32).to_le_bytes());
        }
        (data, head)
    }

    #[test]
    fn sounds_come_before_the_digitized_ones_no_game_has_and_the_music() {
        let none = Vec::new;
        // As in the Keen 4 demo, not packed; the tag isn't a sound.
        let (data, head) = file(&[
            pc(7),
            pc(8),
            adlib(7),
            adlib(8),
            none(),
            TAG.to_vec(),
            MUSIC.to_vec(),
        ]);
        let exe = [vec![0x55; 9], head.clone()].concat();
        for head in [Some(&*head), None] {
            let audio = Audio::from_galaxy(&data, head, &exe).unwrap();
            assert_eq!(audio.sounds.len(), 2);
            assert_eq!(audio.sounds[1], sound(8));
            assert_eq!(audio.music, [&MUSIC[..6]]);
        }
        // Each after its size, without a dictionary.
        let sized: Vec<Vec<u8>> = [pc(7), adlib(7), none(), MUSIC.to_vec()]
            .iter()
            .filter(|c| !c.is_empty())
            .map(|c| [&(c.len() as u32).to_le_bytes(), &**c].concat())
            .collect();
        let (data, head) = file(&[sized[0].clone(), sized[1].clone(), none(), sized[2].clone()]);
        let audio = Audio::from_galaxy(&data, Some(&head), &[]).unwrap();
        assert_eq!(audio.sounds, [sound(7)]);
        assert_eq!(audio.music, [&MUSIC[..6]]);
        // Keen Dreams has no music.
        let (data, head) = file(&[pc(7), pc(8), adlib(7), adlib(8)]);
        let audio = Audio::from_galaxy(&data, Some(&head), &[]).unwrap();
        assert_eq!((audio.sounds.len(), audio.music.len()), (2, 0));
        assert!(Audio::from_galaxy(&data, None, &[]).is_err());
    }

    #[test]
    fn empty_slots_may_point_past_the_music_or_the_file() {
        let head =
            |offsets: &[u32]| -> Vec<u8> { offsets.iter().flat_map(|o| o.to_le_bytes()).collect() };
        for offsets in [
            [0, 8, 30, 30, 20, 50],
            [0, 8, 60, 60, 60, 50],
            [0, 8, 9, 50, 50, 50],
        ] {
            let exe = [head(&[9, 0]), head(&offsets), vec![1; 9]].concat();
            assert_eq!(find_header(&exe, 50), Some(head(&offsets)));
        }
        assert_eq!(find_header(&head(&[0, 8, 9999, 30, 50]), 50), None);
        assert_eq!(find_header(&head(&[0, 50]), 50), None);
    }

    #[test]
    fn keen_1_sounds_end_at_their_mark() {
        let mut file = b"SND\0".to_vec();
        file.extend([54, 0, 0x3C, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
        for start in [48u8, 52] {
            file.extend([start, 0, 1, 8]);
            file.extend([0; 12]);
        }
        file.extend([1, 2, 0xFF, 0xFF, 0xFF, 0xFF]);
        let sounds = vec![vec![1, 2], vec![]];
        assert_eq!(Audio::from_vorticons(&file).unwrap().sounds, sounds);
        // Keen 2 and 3 have it in the program, past a text that only looks
        // like it.
        let exe = [b"SND\0abc".to_vec(), file].concat();
        assert_eq!(Audio::from_vorticons(&exe).unwrap().sounds, sounds);
        assert!(Audio::from_vorticons(b"SND\0").is_err());
        // A blank header, as some editors write it.
        let mut blank = exe[7..].to_vec();
        blank[..16].fill(b' ');
        assert_eq!(Audio::from_vorticons(&blank).unwrap().sounds, sounds);
    }
}
