//! The sounds and music of a game or mod, and how many a mod has of its own
//! (`.local/plans/mod-insight.md`, phase 3).

use std::fs;

use keen_graphics::audio::Audio;
use serde::Serialize;
use specta::Type;

use crate::catalog::{Engine, Game};
use crate::patchfile::Files;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Sounds {
    pub sounds: Count,
    /// None at all in Keen 1-3 and Keen Dreams.
    pub music: Count,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    pub total: u32,
    /// How many of them aren't the game's; `None` for a game and where
    /// there is nothing to compare with.
    pub own: Option<u32>,
}

/// What the game plays: from the files `own` a mod brings, else those the
/// game opens. `images` are its program as patched and as it was, with the
/// header and dictionary, which patches for something else may damage;
/// `named` is the file a patch file names.
pub(super) fn read(
    game: &Game,
    files: &Files,
    images: [Option<&[u8]>; 2],
    named: Option<String>,
    own: &[String],
) -> Option<Audio> {
    let read = |name: &str| fs::read(files.find(name)?).ok();
    let number = game.id.trim_start_matches("keen");
    if game.engine == Engine::Vorticons {
        return own
            .iter()
            .cloned()
            .chain([format!("SOUNDS.CK{number}")])
            .filter_map(|name| read(&name))
            .chain(images.into_iter().flatten().map(<[u8]>::to_vec))
            .find_map(|data| Audio::from_vorticons(&data).ok());
    }
    let part = |name: &str| {
        let upper = name.to_ascii_uppercase();
        let is = |stem: &str| upper.contains(stem);
        (is("HED") || is("HHD"), is("DCT") || is("DICT"))
    };
    let standard = match game.engine {
        Engine::Dreams => vec!["KDREAMS.AUD".into(), "AUDIO.KDR".into()],
        _ => ["AUDIO", "AUDIOT", "AUDIOHED"]
            .map(|stem| format!("{stem}.CK{number}"))
            .to_vec(),
    };
    let names: Vec<String> = named
        .into_iter()
        .chain(own.iter().cloned())
        .chain(standard)
        .collect();
    let heads = names.iter().filter(|n| part(n).0).filter_map(|n| read(n));
    let heads: Vec<Vec<u8>> = heads.collect();
    // A dictionary in a file is looked for like one in the program.
    let mut dicts = Vec::new();
    for name in names.iter().filter(|n| part(n).1) {
        dicts.extend(read(name).unwrap_or_default());
        // Often without the last node, which is empty.
        dicts.extend([0; 4]);
    }
    let images: Vec<Vec<u8>> = images
        .into_iter()
        .flatten()
        .map(|image| [image, &dicts].concat())
        .collect();
    names
        .iter()
        .filter(|n| part(n) == (false, false))
        .filter_map(|n| read(n))
        .find_map(|data| {
            images.iter().find_map(|image| {
                std::iter::once(None)
                    .chain(heads.iter().map(|h| Some(h.as_slice())))
                    .find_map(|head| Audio::from_galaxy(&data, head, image).ok())
            })
        })
}

/// How many there are, and how many `below` has otherwise.
pub(super) fn count(own: &Audio, below: Option<&Audio>) -> Sounds {
    let there = |s: &&Vec<u8>| !s.is_empty();
    // A sound's number says when it plays; music goes by the level.
    let new_sounds = |b: &Audio| {
        let changed = |(n, s): &(usize, &Vec<u8>)| b.sounds.get(*n) != Some(s) && !s.is_empty();
        own.sounds.iter().enumerate().filter(changed).count() as u32
    };
    let new_music = |b: &Audio| own.music.iter().filter(|m| !b.music.contains(m)).count() as u32;
    Sounds {
        sounds: Count {
            total: own.sounds.iter().filter(there).count() as u32,
            own: below.map(new_sounds),
        },
        music: Count {
            total: own.music.len() as u32,
            own: below.map(new_music),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_count_by_their_number_and_music_anywhere() {
        let audio = |sounds: &[&[u8]], music: &[&[u8]]| Audio {
            sounds: sounds.iter().map(|s| s.to_vec()).collect(),
            music: music.iter().map(|m| m.to_vec()).collect(),
        };
        let game = audio(&[&[1], &[2], &[3]], &[&[7], &[8]]);
        let own = audio(&[&[1], &[3], &[], &[4]], &[&[8], &[9], &[7]]);
        let counts = count(&own, Some(&game));
        assert_eq!(
            counts.sounds,
            Count {
                total: 3,
                own: Some(2)
            }
        );
        assert_eq!(
            counts.music,
            Count {
                total: 3,
                own: Some(1)
            }
        );
        assert_eq!(
            count(&game, None).sounds,
            Count {
                total: 3,
                own: None
            }
        );
    }
}
