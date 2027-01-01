//! The sounds and music of a game or mod, how many a mod has of its own
//! (`.local/plans/mod-insight.md`, phase 3), playing and exporting them.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

use keen_graphics::audio::{self, Audio, Sound};
use keen_graphics::synth;
use serde::{Deserialize, Serialize};
use specta::Type;

use super::report::Opened;
use super::sound_names;
use crate::catalog::{Engine, Game};
use crate::db::Db;
use crate::detect::sha256_hex;
use crate::error::{Error, Result};
use crate::patchfile::{Files, tokens};
use crate::paths::{AppPaths, free_folder_name, safe_name};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Sounds {
    pub sounds: Count,
    /// None at all in Keen Dreams, and in Keen 1-3 without a mod's.
    pub music: Count,
    /// Those there are, by number.
    pub sound_list: Vec<SoundInfo>,
    pub music_list: Vec<Piece>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    pub total: u32,
    /// How many of them aren't the game's; `None` for a game and where
    /// there is nothing to compare with.
    pub own: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SoundInfo {
    /// As patches count them: from 1 in Keen 1-3, else from 0.
    pub number: u32,
    /// As the file has it, "KEENJUMPSND"; only in Keen 1-3.
    pub name: Option<String>,
    /// What it is for where the files don't say, as in the app's
    /// `inside.soundNames`.
    pub id: Option<String>,
    /// As in [`Count::own`].
    pub own: Option<bool>,
    /// What there is to hear of it.
    pub adlib: bool,
    pub speaker: bool,
}

/// A piece of music.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Piece {
    /// From 1.
    pub number: u32,
    /// A known one's title, else the name of its file.
    pub title: Option<String>,
    /// The levels of Keen 1-3 it plays in.
    pub levels: Vec<SongLevel>,
    pub own: Option<bool>,
    pub seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SongLevel {
    /// 80 the world map, 81 the ending, 90 the title and menus.
    pub level: u8,
    /// What the mod's author wrote beside it: the level or the piece.
    pub note: Option<String>,
}

/// What of a sound or piece of music to play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SoundKind {
    Music,
    Adlib,
    Speaker,
}

/// The music of Keen 4-6 as fans call it
/// (<https://keenwiki.shikadi.net/wiki/Patch:Music>), by number.
fn titles(game: &Game) -> &'static [&'static str] {
    match game.id.as_str() {
        "keen4" => &[
            "Shadowlands",
            "Eat Your Veggies",
            "Too Hot",
            "Slug Village",
            "Kick in the Pants",
            "Ancients",
        ],
        "keen5" => &[
            "Came In",
            "Armageddon Machine",
            "High Scores",
            "Snooping",
            "Bagpipes",
            "Wednesday on the Beach",
            "Unknown",
            "Security Center",
            "Help",
            "Be Sphereful With My Diamonds",
            "Make It Tighter",
            "Omegamatic",
            "Fanfare",
            "Quantum Explosion Dynamo",
        ],
        "keen6" => &[
            "A World of Wonderment",
            "Brer Tar",
            "To the Future",
            "Faster",
            "Space Funk",
            "Aliens Ate My Babysitter",
            "Ominous",
            "Metal",
            "Mamba Snake",
        ],
        _ => &[],
    }
}

/// Where a piece of music of a Keen 1-3 mod comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Song {
    file: String,
    levels: Vec<SongLevel>,
}

/// What a game or mod plays.
#[derive(Debug, Default)]
pub(super) struct Found {
    audio: Audio,
    /// By piece of music; none in Keen 4-6.
    songs: Vec<Song>,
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
) -> Option<Found> {
    if game.engine != Engine::Vorticons {
        let audio = read_galaxy(game, files, images, named, own)?;
        return Some(Found {
            audio,
            songs: Vec::new(),
        });
    }
    let number = game.id.trim_start_matches("keen");
    let sounds = own
        .iter()
        .cloned()
        .chain([format!("SOUNDS.CK{number}")])
        .filter_map(|name| fs::read(files.find(&name)?).ok())
        .chain(images.into_iter().flatten().map(<[u8]>::to_vec))
        .find_map(|data| Audio::from_vorticons(&data).ok());
    let (songs, music): (Vec<Song>, Vec<Vec<u8>>) = songs(files).into_iter().unzip();
    if sounds.is_none() && music.is_empty() {
        return None;
    }
    let sounds = sounds.unwrap_or_default().sounds;
    Some(Found {
        audio: Audio { sounds, music },
        songs,
    })
}

/// The music `songlist.lst` names, as TSRMUSIC reads it: `%l 80
/// "SONG80.IMF" #MAP - The Armageddon Machine` up to `%x`. Each file once,
/// with all its levels.
fn songs(files: &Files) -> Vec<(Song, Vec<u8>)> {
    let list = files.find("songlist.lst").and_then(|p| fs::read(p).ok());
    let list = list.unwrap_or_default();
    let mut songs: Vec<(Song, Vec<u8>)> = Vec::new();
    for line in String::from_utf8_lossy(&list).lines() {
        let line = line.trim();
        if line.to_ascii_lowercase().starts_with("%x") {
            break;
        }
        let words = tokens(line);
        let [command, level, file, ..] = words.as_slice() else {
            continue;
        };
        let Ok(level) = level.parse() else { continue };
        if !command.eq_ignore_ascii_case("%l") {
            continue;
        }
        let file = file.trim_matches('"');
        let note = line.split_once('#').map(|(_, note)| note);
        let note = note.map(|n| n.split_whitespace().collect::<Vec<_>>().join(" "));
        let level = SongLevel {
            level,
            note: note.filter(|n| !n.is_empty()),
        };
        if let Some((song, _)) = songs
            .iter_mut()
            .find(|(s, _)| s.file.eq_ignore_ascii_case(file))
        {
            song.levels.push(level);
            continue;
        }
        let data = find_below(files, file).and_then(|p| fs::read(p).ok());
        let data = data.map(audio::song).filter(|d| !d.is_empty());
        if let Some(data) = data {
            let song = Song {
                file: file.to_string(),
                levels: vec![level],
            };
            songs.push((song, data));
        }
    }
    songs
}

/// A file named with the folders it's in, `IMFs\l1.imf`; none outside those
/// of `files`.
fn find_below(files: &Files, path: &str) -> Option<PathBuf> {
    let mut folders: Vec<&str> = path.split(['\\', '/']).filter(|p| *p != ".").collect();
    let name = folders.pop()?;
    let mut dirs: Vec<PathBuf> = files.0.iter().map(|d| d.to_path_buf()).collect();
    for folder in folders {
        // Looked up among what is there, so ".." or a drive find nothing.
        dirs = dirs
            .iter()
            .filter_map(|dir| {
                let mut entries = fs::read_dir(dir).ok()?.filter_map(|e| e.ok());
                entries.find(|e| {
                    e.file_type().is_ok_and(|t| t.is_dir())
                        && e.file_name().eq_ignore_ascii_case(folder)
                })
            })
            .map(|e| e.path())
            .collect();
    }
    let dirs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    Files(&dirs).find(name)
}

/// [`read`] in Keen 4-6 and Keen Dreams.
fn read_galaxy(
    game: &Game,
    files: &Files,
    images: [Option<&[u8]>; 2],
    named: Option<String>,
    own: &[String],
) -> Option<Audio> {
    let read = |name: &str| fs::read(files.find(name)?).ok();
    let number = game.id.trim_start_matches("keen");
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

/// How many samples there are and what they are, and how many `below` has
/// otherwise.
pub(super) fn list(game: &Game, found: &Found, below: Option<&Found>) -> Sounds {
    let own = &found.audio;
    let below = below.map(|b| &b.audio);
    // A sound's number says when it plays; music goes by the level.
    let new_sound = |n: usize, sound: &Sound| {
        below.map(|b| b.sounds.get(n).is_none_or(|old| !old.plays_like(sound)))
    };
    let first = first_number(game);
    let sound_list: Vec<SoundInfo> = own
        .sounds
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.is_empty())
        .map(|(n, s)| SoundInfo {
            number: (n + first) as u32,
            name: s.name.clone(),
            id: None,
            own: new_sound(n, s),
            adlib: s.adlib.iter().skip(17).any(|note| *note != 0),
            speaker: s.speaker.iter().any(|tone| *tone != 0),
        })
        .collect();
    // The demos have fewer pieces, numbered otherwise.
    let released = below.unwrap_or(own);
    let titles = titles(game);
    let title = |music: &Vec<u8>| {
        let n = released.music.iter().position(|m| m == music)?;
        (released.music.len() == titles.len()).then(|| titles[n].to_string())
    };
    let music_list: Vec<Piece> = own
        .music
        .iter()
        .enumerate()
        .map(|(n, music)| {
            let song = found.songs.get(n);
            Piece {
                number: n as u32 + 1,
                title: song.map(|s| stem(&s.file)).or_else(|| title(music)),
                levels: song.map(|s| s.levels.clone()).unwrap_or_default(),
                own: below.map(|b| !b.music.contains(music)),
                seconds: synth::music_seconds(music),
            }
        })
        .collect();
    Sounds {
        sounds: count(sound_list.iter().map(|s| s.own), below.is_some()),
        music: count(music_list.iter().map(|m| m.own), below.is_some()),
        sound_list,
        music_list,
    }
}

impl Sounds {
    /// Says what each is for, of the `found` ones they were listed from.
    /// `tables`: as [`super::report::Program::tables`].
    pub(super) fn identify(mut self, tables: &str, found: &Found) -> Self {
        let ids = sound_names::ids(tables, found.audio.sounds.len());
        for sound in &mut self.sound_list {
            let id = ids.get(sound.number as usize).copied().flatten();
            sound.id = id.map(Into::into);
        }
        self
    }
}

fn count(own: impl ExactSizeIterator<Item = Option<bool>>, compared: bool) -> Count {
    Count {
        total: own.len() as u32,
        own: compared.then(|| own.filter(|o| *o == Some(true)).count() as u32),
    }
}

/// `IMFs\l1.imf` as "l1".
fn stem(file: &str) -> String {
    let name = file.rsplit(['\\', '/']).next().unwrap_or(file);
    name.rsplit_once('.').map_or(name, |(s, _)| s).to_string()
}

fn first_number(game: &Game) -> usize {
    usize::from(game.engine == Engine::Vorticons)
}

/// The folder the frontend may play from.
pub fn dir(paths: &AppPaths) -> PathBuf {
    paths.cache.join("sounds")
}

/// Bump when the same data sounds different.
const SYNTH_VERSION: u8 = 1;

/// Writes sound or piece `number` of the profile's game or mod as a WAV
/// file, unless it's there from before, and returns its path.
pub fn play(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    variant: Option<&str>,
    kind: SoundKind,
    number: u32,
) -> Result<PathBuf> {
    let opened = Opened::new(db, profile_id, variant)?;
    let missing = || Error::NotFound(format!("{kind:?} {number}"));
    let found = opened.sounds().ok_or_else(missing)?;
    let sound = pick(opened.game, &found, kind, number).ok_or_else(missing)?;
    let path = dir(paths).join(format!("{}.wav", sound.key()));
    if !path.exists() {
        fs::create_dir_all(dir(paths))?;
        // Whole or not at all, also if it's asked for twice at once.
        static WRITES: AtomicU32 = AtomicU32::new(0);
        let part = path.with_extension(WRITES.fetch_add(1, Relaxed).to_string());
        fs::write(&part, wav(&sound.samples()))?;
        fs::rename(&part, &path)?;
    }
    Ok(path)
}

/// Removes what [`play`] wrote before the app was last closed.
pub fn clear(paths: &AppPaths) -> std::io::Result<()> {
    match fs::remove_dir_all(dir(paths)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => fs::create_dir_all(dir(paths)),
    }
}

/// A sound or piece of music to export, by its English name.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SoundName {
    pub kind: SoundKind,
    pub number: u32,
    pub name: String,
    /// The folder within the exported one it goes into, with others of its
    /// kind.
    pub folder: String,
}

/// What [`export`] wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportedSounds {
    pub folder: String,
    pub files: u32,
}

/// Writes `names` as WAV files into a new folder `folder` in `dest`, each as
/// "Music/01 - Name.wav". A folder of that name that is there already stays as
/// it is; the new one gets a number.
pub fn export(
    db: &Db,
    profile_id: &str,
    variant: Option<&str>,
    names: &[SoundName],
    dest: &Path,
    folder: &str,
) -> Result<ExportedSounds> {
    let opened = Opened::new(db, profile_id, variant)?;
    let found = opened
        .sounds()
        .ok_or_else(|| Error::NotFound("sounds".into()))?;
    let folder = safe_name(folder, profile_id);
    write_sounds(opened.game, &found, names, dest, &folder)
}

fn write_sounds(
    game: &Game,
    found: &Found,
    names: &[SoundName],
    dest: &Path,
    folder: &str,
) -> Result<ExportedSounds> {
    let sounds: Vec<(&SoundName, Playable)> = names
        .iter()
        .filter_map(|n| Some((n, pick(game, found, n.kind, n.number)?)))
        .collect();
    if sounds.is_empty() {
        return Err(Error::NotFound("sounds to export".into()));
    }
    let dir = dest.join(free_folder_name(folder, |n| dest.join(n).exists()));
    fs::create_dir(&dir)?;
    let write = |(name, sound): &(&SoundName, Playable)| {
        let dir = dir.join(safe_name(&name.folder, "Sounds"));
        fs::create_dir_all(&dir)?;
        let file = safe_name(&format!("{:02} - {}", name.number, name.name), "");
        fs::write(dir.join(format!("{file}.wav")), wav(&sound.samples()))
    };
    // Computing the samples takes most of the time. Some of the processors
    // stay free.
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 2 + 1);
    let next = AtomicUsize::new(0);
    let written: std::io::Result<()> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    while let Some(sound) = sounds.get(next.fetch_add(1, Relaxed)) {
                        // The others needn't go on after a failure.
                        write(sound).inspect_err(|_| next.store(sounds.len(), Relaxed))?;
                    }
                    Ok(())
                })
            })
            .collect();
        // All are waited for, so none writes while the folder is removed.
        let results: Vec<_> = threads.into_iter().map(|t| t.join()).collect();
        results
            .into_iter()
            .try_for_each(|r| r.unwrap_or_else(|e| std::panic::resume_unwind(e)))
    });
    if let Err(e) = written {
        // Half an export is of no use, e.g. on a full disk.
        let _ = fs::remove_dir_all(&dir);
        return Err(e.into());
    }
    tracing::info!("exported {} sounds to {}", sounds.len(), dir.display());
    Ok(ExportedSounds {
        folder: dir.display().to_string(),
        files: sounds.len() as u32,
    })
}

/// Something to play.
#[derive(Debug, PartialEq)]
enum Playable<'a> {
    Music(&'a [u8]),
    Adlib(&'a [u8]),
    /// With how many steps there are a second.
    Speaker(&'a [u16], f64),
}

fn pick<'a>(game: &Game, found: &'a Found, kind: SoundKind, number: u32) -> Option<Playable<'a>> {
    let audio = &found.audio;
    let number = number as usize;
    if kind == SoundKind::Music {
        let music = audio.music.get(number.checked_sub(1)?)?;
        return Some(Playable::Music(music));
    }
    let sound = audio.sounds.get(number.checked_sub(first_number(game))?)?;
    let rate = match game.engine {
        Engine::Vorticons => synth::VORTICONS_RATE,
        Engine::Galaxy | Engine::Dreams => synth::GALAXY_RATE,
    };
    match kind {
        SoundKind::Adlib if !sound.adlib.is_empty() => Some(Playable::Adlib(&sound.adlib)),
        SoundKind::Speaker if !sound.speaker.is_empty() => {
            Some(Playable::Speaker(&sound.speaker, rate))
        }
        _ => None,
    }
}

impl Playable<'_> {
    #[cfg(test)]
    fn name(&self) -> &'static str {
        match self {
            Playable::Music(_) => "music",
            Playable::Adlib(_) => "adlib",
            Playable::Speaker(..) => "speaker",
        }
    }

    /// The same for what sounds the same.
    fn key(&self) -> String {
        let (head, data) = match self {
            Playable::Music(data) => ("music".to_string(), data.to_vec()),
            Playable::Adlib(data) => ("adlib".to_string(), data.to_vec()),
            Playable::Speaker(tones, rate) => (
                format!("speaker {rate}"),
                tones.iter().flat_map(|t| t.to_le_bytes()).collect(),
            ),
        };
        let head = format!("{SYNTH_VERSION} {head}\n");
        sha256_hex(&[head.as_bytes(), &data].concat())
    }

    fn samples(&self) -> Vec<i16> {
        match self {
            Playable::Music(data) => synth::music(data),
            Playable::Adlib(data) => synth::adlib(data),
            Playable::Speaker(tones, rate) => synth::speaker(tones, *rate),
        }
    }
}

/// A WAV file of 16-bit mono; its header takes 44 bytes, which the player
/// skips (`src/inside/player.ts`).
fn wav(samples: &[i16]) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    // Plain samples, one channel.
    out.extend([1, 0, 1, 0]);
    out.extend(synth::RATE.to_le_bytes());
    out.extend((synth::RATE * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::game;
    use crate::source::testutil::write_folder;

    fn sound(tone: u16) -> Sound {
        Sound {
            speaker: vec![tone],
            ..Sound::default()
        }
    }

    fn found(sounds: &[Sound], music: &[&[u8]]) -> Found {
        Found {
            audio: Audio {
                sounds: sounds.to_vec(),
                music: music.iter().map(|m| m.to_vec()).collect(),
            },
            songs: Vec::new(),
        }
    }

    #[test]
    fn says_what_the_sounds_of_keen_4_are_for() {
        let keen4 = crate::catalog::game("keen4").unwrap();
        // The empty ones aren't listed, so the number counts, not the place.
        let mut all = vec![Sound::default(); 52];
        all[2].adlib = vec![1; 30];
        all[42].adlib = vec![1; 30];
        let found = found(&all, &[]);
        let ids = |tables| -> Vec<(u32, Option<String>)> {
            let sounds = list(keen4, &found, None).identify(tables, &found);
            sounds
                .sound_list
                .into_iter()
                .map(|s| (s.number, s.id))
                .collect()
        };
        assert_eq!(
            ids("keen4"),
            [(2, Some("keenjumpsnd".into())), (42, Some("burp".into()))]
        );
        assert_eq!(ids("keen5"), [(2, None), (42, None)]);
    }

    #[test]
    fn sounds_count_by_their_number_and_music_anywhere() {
        let keen4 = game("keen4").unwrap();
        let below = found(&[sound(1), sound(2), sound(3)], &[&[7], &[8]]);
        let own = found(
            &[sound(1), sound(3), Sound::default(), sound(4)],
            &[&[8], &[9], &[7]],
        );
        let sounds = list(keen4, &own, Some(&below));
        let count = |total, own| Count { total, own };
        assert_eq!(sounds.sounds, count(3, Some(2)));
        assert_eq!(sounds.music, count(3, Some(1)));
        // The empty one keeps its number.
        let numbers: Vec<_> = sounds
            .sound_list
            .iter()
            .map(|s| (s.number, s.own))
            .collect();
        assert_eq!(
            numbers,
            [(0, Some(false)), (1, Some(true)), (3, Some(true))]
        );
        let game_alone = list(keen4, &below, None);
        assert_eq!(game_alone.sounds, count(3, None));
        assert_eq!(game_alone.sound_list[0].own, None);
        // A name doesn't make a sound new.
        let named = Sound {
            name: Some("JUMP".into()),
            ..sound(1)
        };
        let named = list(keen4, &found(&[named], &[]), Some(&below));
        assert_eq!(named.sounds, count(1, Some(0)));
    }

    #[test]
    fn known_music_keeps_its_title_wherever_a_mod_puts_it() {
        let keen4 = game("keen4").unwrap();
        let pieces: Vec<Vec<u8>> = (1..=6).map(|n| vec![n; 4]).collect();
        let pieces: Vec<&[u8]> = pieces.iter().map(Vec::as_slice).collect();
        let below = found(&[], &pieces);
        let own = found(&[], &[pieces[3], &[9; 4]]);
        let titles = |s: Sounds| {
            s.music_list
                .into_iter()
                .map(|m| m.title)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            titles(list(keen4, &own, Some(&below))),
            [Some("Slug Village".to_string()), None]
        );
        // The demo's two pieces aren't the first two of the game.
        assert_eq!(
            titles(list(keen4, &found(&[], &pieces[..2]), None)),
            [None, None]
        );
    }

    #[test]
    fn a_song_list_names_the_music_of_keen_1_to_3() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("mod");
        let list = b"#Song list\r\n%l 1 \"IMFs\\l1.imf\"\t#Mine:  \tLet's go!\r\n\
            %l 80 \"MAP.IMF\"\r\n  %L 5 \"imfs\\L1.IMF\"\r\n%l 6 \"gone.imf\"\r\n\
            %l 7 \"..\\outside.imf\"\r\n%l x \"MAP.IMF\"\r\n%x\r\n%l 9 \"late.imf\"";
        let song: &[u8] = &[8, 0, 0, 0, 0, 0, 0xBD, 0, 1, 0];
        write_folder(
            &root,
            &[
                ("songlist.lst", list),
                ("imfs/L1.IMF", song),
                ("map.imf", song),
                ("late.imf", song),
            ],
        );
        write_folder(tmp.path(), &[("outside.imf", song)]);
        let dirs = [root.as_path()];
        let keen1 = game("keen1").unwrap();
        let read = |dirs| read(keen1, &Files(dirs), [None, None], None, &[]);
        let found = read(&dirs).unwrap();
        assert_eq!(found.audio.music, [&song[2..], &song[2..]]);
        let sounds = list_of(keen1, &found);
        let level = |level, note: Option<&str>| SongLevel {
            level,
            note: note.map(str::to_string),
        };
        assert_eq!(sounds.music_list[0].title.as_deref(), Some("l1"));
        assert_eq!(
            sounds.music_list[0].levels,
            [level(1, Some("Mine: Let's go!")), level(5, None)]
        );
        assert_eq!(sounds.music_list[1].levels, [level(80, None)]);
        // Against a game, which has none, all of it is the mod's.
        assert_eq!(sounds.music.own, Some(2));
        assert!(read(&[]).is_none());
    }

    fn list_of(game: &Game, of: &Found) -> Sounds {
        list(game, of, Some(&Found::default()))
    }

    #[test]
    fn plays_by_the_number_shown() {
        let (keen1, keen4) = (game("keen1").unwrap(), game("keen4").unwrap());
        let found = found(&[sound(1), sound(2)], &[&[1; 4]]);
        let tone = |game, number| match pick(game, &found, SoundKind::Speaker, number) {
            Some(Playable::Speaker(tones, _)) => Some(tones[0]),
            _ => None,
        };
        assert_eq!([0, 1, 2].map(|n| tone(keen1, n)), [None, Some(1), Some(2)]);
        assert_eq!([0, 1, 2].map(|n| tone(keen4, n)), [Some(1), Some(2), None]);
        assert!(pick(keen4, &found, SoundKind::Adlib, 0).is_none());
        assert!(pick(keen4, &found, SoundKind::Music, 0).is_none());
        let music = pick(keen4, &found, SoundKind::Music, 1).unwrap();
        assert_eq!(music, Playable::Music(&[1; 4]));
        // Keen 1's sounds are quicker, so the same tones are another file.
        let speaker = |game| pick(game, &found, SoundKind::Speaker, 1).unwrap().key();
        assert_ne!(speaker(keen1), speaker(keen4));
    }

    #[test]
    fn exports_into_a_folder_for_each_kind() {
        let tmp = tempfile::tempdir().unwrap();
        let keen4 = game("keen4").unwrap();
        let found = found(&[sound(1), sound(2)], &[&[0, 0, 1, 0]]);
        let name = |kind, number, name: &str, folder: &str| SoundName {
            kind,
            number,
            name: name.into(),
            folder: folder.into(),
        };
        let names = [
            name(SoundKind::Music, 1, "What?", "Music"),
            name(SoundKind::Speaker, 0, "Sound 0", "Sounds (PC Speaker)"),
            name(SoundKind::Speaker, 1, "Sound 1", "Sounds (PC Speaker)"),
            // Not there.
            name(SoundKind::Adlib, 0, "Sound 0", "Sounds (AdLib)"),
        ];
        let export = |names| write_sounds(keen4, &found, names, tmp.path(), "Keen 4");
        let done = export(&names).unwrap();
        let dir = tmp.path().join("Keen 4");
        assert_eq!(done.folder, dir.display().to_string());
        assert_eq!(done.files, 3);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        let music = fs::read(dir.join("Music/01 - What_.wav")).unwrap();
        assert_eq!(music, wav(&synth::music(&[0, 0, 1, 0])));
        for file in ["00 - Sound 0.wav", "01 - Sound 1.wav"] {
            assert!(dir.join("Sounds (PC Speaker)").join(file).is_file());
        }

        // The next goes beside it, and nothing to hear leaves no folder.
        let again = export(&names[..1]).unwrap();
        assert!(again.folder.ends_with("Keen 4 (2)"));
        assert!(matches!(export(&names[3..]), Err(Error::NotFound(_))));
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
    }

    /// Plays every sound and piece of music of the games and mods installed
    /// in the debug data folder, or of those in `BLOOGBASE_PROFILES` (ids with
    /// commas between), and lists the silent and endless ones.
    ///
    /// `cargo test --lib insight::sounds::tests::installed_sounds -- --ignored --nocapture`
    #[test]
    #[ignore = "needs installed games and mods"]
    fn installed_sounds() {
        use std::collections::{HashMap, HashSet};
        use std::sync::Mutex;
        use std::time::Instant;

        let (_tmp, db) = crate::insight::stored::tests::dev_data();
        let ids: Vec<String> = db
            .conn()
            .prepare("SELECT id FROM profiles ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let only = std::env::var("BLOOGBASE_PROFILES").ok();
        let asked = |id: &str| only.as_ref().is_none_or(|o| o.split(',').any(|p| p == id));
        let opened: Vec<_> = ids
            .iter()
            .filter(|id| asked(id))
            .filter_map(|id| Some((id, Opened::new(&db, id, None).ok()?)))
            .collect();
        let started = Instant::now();
        let seen = Mutex::new(HashSet::new());
        let lines = Mutex::new(Vec::new());
        let slowest = Mutex::new((0, String::new()));
        let kinds = Mutex::new(HashMap::<&str, u32>::new());
        let next = AtomicU32::new(0);
        // Some of the processors stay free.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 2 + 1);
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    while let Some((id, o)) = opened.get(next.fetch_add(1, Relaxed) as usize) {
                        let Some(found) = o.sounds() else {
                            lines.lock().unwrap().push(format!("{id}: NOTHING READ"));
                            continue;
                        };
                        let listed = list(o.game, &found, None);
                        let sounds = listed.sound_list.iter().flat_map(|s| {
                            [
                                (SoundKind::Adlib, s.adlib, s.number),
                                (SoundKind::Speaker, s.speaker, s.number),
                            ]
                        });
                        let music = listed.music_list.iter();
                        let music = music.map(|m| (SoundKind::Music, true, m.number));
                        for (kind, _, number) in sounds.chain(music).filter(|(_, there, _)| *there)
                        {
                            let what = pick(o.game, &found, kind, number).unwrap();
                            if !seen.lock().unwrap().insert(what.key()) {
                                continue;
                            }
                            let begun = Instant::now();
                            let samples = what.samples();
                            let took = begun.elapsed().as_millis();
                            let peak = samples.iter().map(|s| s.unsigned_abs()).max();
                            let peak = peak.unwrap_or(0);
                            let seconds = samples.len() / synth::RATE as usize;
                            let mut kinds = kinds.lock().unwrap();
                            *kinds.entry(what.name()).or_default() += 1;
                            drop(kinds);
                            if peak < 100 || seconds >= 600 {
                                lines.lock().unwrap().push(format!(
                                    "{id}: {kind:?} {number}: peak {peak}, {seconds} s"
                                ));
                            }
                            let mut slowest = slowest.lock().unwrap();
                            if took > slowest.0 {
                                *slowest = (took, format!("{id}: {kind:?} {number}, {seconds} s"));
                            }
                        }
                    }
                });
            }
        });
        let mut lines = lines.into_inner().unwrap();
        lines.sort();
        eprintln!("{}", lines.join("\n"));
        eprintln!(
            "{} games and mods, {:?} different, in {:?}; slowest {:?} ms",
            opened.len(),
            kinds.into_inner().unwrap(),
            started.elapsed(),
            slowest.into_inner().unwrap()
        );
    }

    #[test]
    fn a_wav_file_says_how_long_it_is() {
        let file = wav(&[1, -1]);
        assert_eq!(file.len(), 48);
        assert_eq!(file[4..8], 40u32.to_le_bytes());
        assert_eq!(file[40..], [4, 0, 0, 0, 1, 0, 0xFF, 0xFF]);
    }
}
