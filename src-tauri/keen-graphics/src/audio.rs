//! The sounds and music of a game. Keen 4-6 and Keen Dreams keep them in
//! `AUDIO` (`KDREAMS.AUD`), packed like EGAGRAPH, with the offsets and the
//! Huffman tree in the executable
//! (<https://moddingwiki.shikadi.net/wiki/AudioT_Format>); Keen 1 has PC
//! speaker sounds only in `SOUNDS`, Keen 2 and 3 the same in the executable
//! (<https://moddingwiki.shikadi.net/wiki/Inverse_Frequency_Sound_format>).

use crate::Error;
use crate::egagraph::read_offset;
use crate::huffman::{self, Dictionary};

/// Unpacked, to compare, count and play ([`crate::synth`]).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Audio {
    /// By number; empty where a slot is.
    pub sounds: Vec<Sound>,
    /// What the AdLib card is told, without the length before it.
    pub music: Vec<Vec<u8>>,
}

/// A sound as the PC speaker and the AdLib card play it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Sound {
    /// Only Keen 1-3 have names.
    pub name: Option<String>,
    /// A sound of a lower one doesn't interrupt it; not read in Keen 1-3.
    pub priority: u16,
    /// What the timer's clock is divided by at each step, 0 for silence.
    pub speaker: Vec<u16>,
    /// The instrument, the octave and a pitch for each step; none in Keen
    /// 1-3.
    pub adlib: Vec<u8>,
}

impl Sound {
    /// `speaker` and `adlib` as a chunk each.
    fn from_galaxy(speaker: Vec<u8>, adlib: Vec<u8>) -> Sound {
        let speaker = played(speaker, 4, SPEAKER);
        let adlib = played(adlib, 4, ADLIB);
        Sound {
            name: None,
            priority: speaker
                .get(4..6)
                .map_or(0, |p| u16::from_le_bytes([p[0], p[1]])),
            speaker: speaker
                .get(SPEAKER..)
                .unwrap_or_default()
                .iter()
                .map(|s| u16::from(*s) * 60)
                .collect(),
            adlib: adlib.get(SPEAKER..).unwrap_or_default().to_vec(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.speaker.is_empty() && self.adlib.is_empty()
    }

    /// Whether it plays the same, whatever it's called.
    pub fn plays_like(&self, other: &Sound) -> bool {
        (self.priority, &self.speaker, &self.adlib)
            == (other.priority, &other.speaker, &other.adlib)
    }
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
                // The exact size first: a shorter one is more of a guess.
                found = (0..=TAIL.min(data.len()))
                    .find_map(|tail| find_header(image, data.len() - tail))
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
        // Mods may leave them unpacked and patch the program to match. One
        // after its size looks like a longer one without.
        let read: Box<Read> = if sized(first).is_some_and(is_pc_sound) {
            Box::new(|c| sized(c).unwrap_or_default().to_vec())
        } else if is_pc_sound(first) {
            Box::new(<[u8]>::to_vec)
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
                .map(|n| Sound::from_galaxy(read(chunks[n]), read(chunks[count + n])))
                .collect(),
            music: chunks[music_at..]
                .iter()
                .filter(|c| !c.is_empty())
                .map(|c| song(read(c)))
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

/// How many bytes tools may leave after the last chunk, which the offsets
/// don't count; Keen Dreams Gold Edition has 6.
const TAIL: usize = 8;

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

/// The music in `chunk` or a file, without its length and what tools leave
/// after it.
pub fn song(mut chunk: Vec<u8>) -> Vec<u8> {
    if chunk.starts_with(b"KMF\x1A") {
        return from_kmf(&chunk);
    }
    let Some(&[low, high, a, b, register, ..]) = chunk.first_chunk::<8>() else {
        return Vec::new();
    };
    let len = usize::from(u16::from_le_bytes([low, high]));
    // Files without a length start with a pair of zeros and no wait.
    if len == 0 || len + 2 > chunk.len() {
        return chunk;
    }
    // The Keen 4 demo has a length twice as wide, and the first register
    // right after it.
    let wide = [a, b] == [0, 0] && register >= 0x20 && len + 4 <= chunk.len();
    let head = if wide { 4 } else { 2 };
    chunk.truncate(head + len);
    chunk.drain(..head);
    chunk
}

/// The music of Foray in the Forest, shorter by writing each wait once:
/// after the rate and the size how many registers to set, how long to wait
/// after, and the registers with their values.
fn from_kmf(chunk: &[u8]) -> Vec<u8> {
    let size = chunk
        .get(6..8)
        .map_or(0, |s| u16::from_le_bytes([s[0], s[1]]));
    let mut rest = chunk.get(8..).unwrap_or_default();
    rest = &rest[..rest.len().min(size.into())];
    let mut out = Vec::new();
    while let Some((&[count, wait], after)) = rest.split_first_chunk() {
        let (pairs, after) = after.split_at(after.len().min(usize::from(count) * 2));
        for pair in pairs.as_chunks::<2>().0 {
            out.extend([pair[0], pair[1], 0, 0]);
        }
        // Register 0 does nothing.
        out.extend([0, 0, wait, 0]);
        rest = after;
    }
    out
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
    let released = match chunks.len() {
        162 => Some((52, 156)),
        206 => Some((64, 192)),
        189 => Some((60, 180)),
        146 => Some((47, 141)),
        84 => Some((28, 84)),
        _ => None,
    };
    // More may follow the last one's samples, as the tag, but not as much
    // as an AdLib sound has besides them.
    let speaker = |chunk: &&[u8]| {
        let chunk = read(chunk);
        let len = chunk.first_chunk::<4>().map(|l| u32::from_le_bytes(*l));
        len.and_then(|len| chunk.len().checked_sub(len as usize))
            .is_some_and(|more| (SPEAKER..ADLIB).contains(&more))
    };
    // Operation Station Infiltration has as many chunks as Keen 5, but more
    // sounds in them.
    if let Some((count, music_at)) = released
        && !speaker(&chunks[count])
    {
        return (count, music_at);
    }
    let half = &chunks[..chunks.len() / 2];
    let count = half.iter().rposition(speaker);
    let count = count.map_or(0, |last| last + 1);
    (count, count * 2)
}

/// The names tools give to unused slots.
const UNNAMED: &str = "__UnNamed__";

/// Each sound's samples up to the end mark; `None` where `data` isn't a
/// sound file. How many there are tells the start of the first, right after
/// the list.
fn sounds(data: &[u8]) -> Option<Vec<Sound>> {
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
    let sounds: Vec<Sound> = (1..=count)
        .map(|n| {
            let samples = data.get(word(n * 16)?..)?.as_chunks::<2>().0;
            let end = samples.iter().position(|s| *s == [0xFF, 0xFF])?;
            let name = data.get(n * 16 + 4..n * 16 + 16)?;
            let name = name.split(|b| *b == 0).next()?;
            let name = str::from_utf8(name).ok().map(str::trim);
            let readable = |n: &&str| {
                !n.is_empty()
                    && *n != UNNAMED
                    && n.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
            };
            Some(Sound {
                name: name.filter(readable).map(str::to_string),
                speaker: samples[..end]
                    .iter()
                    .map(|s| u16::from_le_bytes(*s))
                    .collect(),
                ..Sound::default()
            })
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

    fn sound(sample: u8) -> Sound {
        Sound {
            name: None,
            priority: 5,
            speaker: vec![u16::from(sample) * 60],
            adlib: [&[9; 17][..], &[sample]].concat(),
        }
    }

    const MUSIC: [u8; 9] = [4, 0, 1, 2, 3, 4, b'M', b'U', b'S'];

    #[test]
    fn music_of_foray_in_the_forest() {
        let mut chunk = b"KMF\x1A".to_vec();
        chunk.extend([0x30, 2, 8, 0]);
        chunk.extend([2, 5, 0xA0, 1, 0xB0, 2, 0, 7]);
        chunk.extend(b"rest");
        let units = [[0xA0, 1, 0, 0], [0xB0, 2, 0, 0], [0, 0, 5, 0], [0, 0, 7, 0]];
        assert_eq!(song(chunk), units.concat());
        assert!(song(b"KMF\x1A".to_vec()).is_empty());
    }

    #[test]
    fn music_has_a_length_of_either_size_or_none() {
        let data = [0xA8, 0xB2, 0, 0, 0xB8, 6, 1, 0];
        let zeros = [0, 0, 0, 0, 0xBD, 0, 0, 0];
        // K5T07 waits right at the start.
        let waits = [0, 0, 1, 0, 0xBD, 0, 0, 0];
        for data in [data, zeros, waits] {
            let chunk = [&[8, 0], &data[..], b"MOASIS\0"].concat();
            assert_eq!(song(chunk), data);
        }
        // The Keen 4 demo's.
        let chunk = [&[8, 0, 0, 0], &data[..], b"MOASIS\0"].concat();
        assert_eq!(song(chunk), data);
        assert_eq!(song(zeros.to_vec()), zeros);
        assert_eq!(song(vec![4, 0, 1]), []);
    }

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
            assert_eq!(audio.music, [&MUSIC[2..6]]);
        }
        // With a few bytes more than the offsets in the program say.
        for (tail, found) in [(6, true), (TAIL + 1, false)] {
            let data = [&*data, &vec![b'L'; tail]].concat();
            assert_eq!(Audio::from_galaxy(&data, None, &exe).is_ok(), found);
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
        assert_eq!(audio.music, [&MUSIC[2..6]]);
        // Secret of the Sorcerer's first one: its size and what follows look
        // like a sound of 11 samples.
        let first = [&[4, 0, 0, 0, 20, 0][..], &[0x87; 4], &[0]].concat();
        let chunks = [first, adlib(7), MUSIC.to_vec()]
            .map(|c| [&(c.len() as u32).to_le_bytes(), &*c].concat());
        let (data, head) = file(&[
            chunks[0].clone(),
            chunks[1].clone(),
            none(),
            chunks[2].clone(),
        ]);
        let audio = Audio::from_galaxy(&data, Some(&head), &[]).unwrap();
        assert_eq!(audio.sounds[0].speaker, [0x87 * 60; 4]);
        assert_eq!(audio.music, [&MUSIC[2..6]]);
        // Keen Dreams has no music.
        let (data, head) = file(&[pc(7), pc(8), adlib(7), adlib(8)]);
        let audio = Audio::from_galaxy(&data, Some(&head), &[]).unwrap();
        assert_eq!((audio.sounds.len(), audio.music.len()), (2, 0));
        assert!(Audio::from_galaxy(&data, None, &[]).is_err());
    }

    #[test]
    fn as_many_chunks_as_keen_5_may_hold_more_sounds() {
        for count in [64, 77] {
            let mut chunks = vec![pc(7); count];
            chunks.extend(vec![adlib(8); count]);
            chunks.resize(192, Vec::new());
            chunks.resize(206, MUSIC.to_vec());
            let (data, head) = file(&chunks);
            let audio = Audio::from_galaxy(&data, Some(&head), &[]).unwrap();
            assert_eq!(audio.sounds.len(), count);
            let last = audio.sounds.last().unwrap();
            assert_eq!(
                (&last.speaker, &last.adlib),
                (&sound(7).speaker, &sound(8).adlib)
            );
            assert_eq!(audio.music.len(), 14);
        }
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
        for (start, name) in [(48u8, b"KEENJUMPSND\0"), (52, b"__UnNamed__\0")] {
            file.extend([start, 0, 1, 8]);
            file.extend(name);
        }
        file.extend([1, 2, 0xFF, 0xFF, 0xFF, 0xFF]);
        let sounds = [
            Sound {
                name: Some("KEENJUMPSND".into()),
                speaker: vec![0x201],
                ..Sound::default()
            },
            Sound::default(),
        ];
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
