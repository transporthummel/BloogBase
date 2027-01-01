//! "Play new levels" for level packs (`.local/plans/level-packs-play.md`).
//! Keen 1-3: a new game on a world map where the levels the pack doesn't
//! change are already done, with the pogo if one of those holds it. The
//! launch's disposable copy gets the world map rewritten as the game itself
//! marks done levels, and, for the pogo, the episode's start value patched.
//! Where the pack keeps the game's world map, Keen starts by its nearest
//! new level. Keen 4-6: one new level, picked at the start (`galaxy`).
//! "What's inside" starts any one level, in Keen 1-3 (`vorticons`) and Keen
//! Dreams (`dreams`) too, in some source mods (`source_mods`), and past a menu
//! that asks who plays (`characters`).

mod characters;
mod dreams;
pub(crate) mod galaxy;
pub(crate) mod map;
mod reach;
mod release;
mod source_mods;
mod vorticons;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use specta::Type;

use self::map::{DoneTiles, Map};
use self::reach::Walk;
use self::release::{DoneCode, Release};
use crate::catalog::Game;
use crate::custom_patches::{self, CustomStatus};
use crate::detect::{self, sha256_hex};
use crate::error::Result;
use crate::patchfile::{Files, Target, apply_writes, change_exe, targets, tokens, with_lines};
use crate::recipe::Recipe;

/// What such a run keeps open, as the app tells the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NewLevels {
    /// The pack's levels, by number.
    pub levels: Vec<u8>,
    /// Keen 1: levels the pack doesn't change, left open for their secret
    /// exit, which leads to one of the pack's.
    pub secret_exits: Vec<u8>,
    /// Keen starts with the pogo: a level written done holds it, no open
    /// one does.
    pub pogo: bool,
    /// Keen starts by this level of the pack's rather than where the world
    /// map starts him.
    #[serde(default)]
    pub start: Option<u8>,
    /// Keen 4-6: one of `levels` is picked at each start and plays on its
    /// own; the game ends after it.
    #[serde(default)]
    pub one_level: bool,
    /// Keen 4-6: the names the game shows for `levels`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    /// Keen 4-6: those of `levels` no entrance on the world map leads to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<u8>,
}

/// How hard a level of Keen 4-6 (as `/TEDLEVEL` takes it) or Keen Dreams is
/// played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LevelDifficulty {
    Easy,
    Normal,
    Hard,
}

/// The level a run starts, picked by the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LevelStart {
    pub level: u8,
    /// Keen 4-6 and Keen Dreams: Normal if not given.
    #[serde(default)]
    pub difficulty: Option<LevelDifficulty>,
    /// Keen 1: Keen has the pogo.
    #[serde(default)]
    pub pogo: bool,
    /// The folder of the whole game it is in, where a mod's own menu starts
    /// several.
    #[serde(default)]
    pub part: Option<String>,
    /// Who plays, where the mod has several characters
    /// ([`Run::characters`]); the first of them if not given.
    #[serde(default)]
    pub character: Option<String>,
}

/// How a launch plays only a level pack's new levels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// Keen 1-3: the world map with the others done.
    World,
    /// This level on its own.
    Level(LevelStart),
}

/// What a launch writes for such a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub shown: NewLevels,
    how: How,
    /// The folder of the mod it plays in, and what runs there; `None` for the
    /// drive root and the mod's recipe.
    pub part: Option<(String, Recipe)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum How {
    /// Keen 1-3: the world map written, the pogo given.
    World(World),
    /// Keen 4-6: the game exits after the level `/TEDLEVEL` starts.
    /// `number`: where the level has to be written, as the program doesn't
    /// read that. `scores`: what the high score level, of this number, needs
    /// besides.
    Level {
        exit: Patch,
        number: Option<usize>,
        scores: Option<(u8, Patch)>,
    },
    /// Keen 1-3: the game starts in the level.
    Entry(vorticons::Entry),
    /// Keen Dreams: likewise.
    Dreams(dreams::Entry),
    /// A source mod's own program: in its command, the program or both.
    SourceMod(source_mods::Entry),
    /// Past a menu that asks who plays: as [`How::Level`], with the patch file
    /// it would put together.
    Character(characters::Entry),
}

/// What a Keen 1-3 run writes into the world map.
#[derive(Debug, Clone, PartialEq, Eq)]
struct World {
    /// The world map, as the files call it (`LEVEL80.CK1`).
    map: String,
    /// The levels written done.
    done: Vec<u16>,
    tiles: DoneTiles,
    /// Starts a new game with the pogo.
    pogo: Option<Patch>,
    /// Where Keen starts instead, on the world map.
    start: Option<(usize, usize)>,
}

/// Bytes written into the episode, into the load image at `offset`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Patch {
    /// Where in the load image, and what.
    writes: Vec<(usize, Vec<u8>)>,
    /// What patch files call the release, for their `%version` section.
    version: Option<&'static str>,
    /// What it does, for the comment in a patch file.
    note: &'static str,
}

impl Patch {
    /// As a patch file has it.
    fn lines(&self) -> String {
        let line = |(offset, bytes): &(usize, Vec<u8>)| {
            let bytes: Vec<String> = bytes.iter().map(|b| format!("${b:02X}")).collect();
            format!("%patch ${offset:04X} {}", bytes.join(" "))
        };
        self.writes.iter().map(line).collect::<Vec<_>>().join("\n")
    }
}

impl Run {
    /// What tells this run's composed files from others'.
    pub fn fingerprint(&self) -> String {
        format!("{self:?}")
    }

    /// What follows the command to start the run as `start` asks; `None`
    /// where the two don't fit, or the level isn't one of `shown`'s.
    pub fn args(&self, start: Start) -> Option<Vec<String>> {
        match (&self.how, start) {
            (How::World(_), Start::World) => Some(Vec::new()),
            (How::Level { .. }, Start::Level(l)) if self.shown.levels.contains(&l.level) => {
                let difficulty = l.difficulty.unwrap_or(LevelDifficulty::Normal);
                Some(ted_level(l.level, difficulty))
            }
            (How::SourceMod(entry), Start::Level(l)) if self.shown.levels.contains(&l.level) => {
                Some(entry.picked(&l).args())
            }
            (How::Character(entry), Start::Level(l)) => {
                entry.picked(l.level, l.character.as_deref())?;
                let difficulty = l.difficulty.unwrap_or(LevelDifficulty::Normal);
                Some(ted_level(l.level, difficulty))
            }
            // It's in the program.
            (How::Entry(_) | How::Dreams(_), Start::Level(l))
                if self.shown.levels.contains(&l.level) =>
            {
                Some(Vec::new())
            }
            _ => None,
        }
    }

    /// Who can play `level`, where the mod asks; empty if there's no choice
    /// of characters in it at all.
    pub fn characters(&self, level: u8) -> Vec<String> {
        match &self.how {
            How::Character(entry) => entry.characters(level),
            _ => Vec::new(),
        }
    }

    /// Whether the episode runs itself, not the program its release starts
    /// with: Keen Dreams' START.EXE shows menus first.
    pub fn runs_episode(&self) -> bool {
        matches!(self.how, How::Dreams(_))
    }

    /// The run with what the player last picked in the mod's own menu, which
    /// keeps that in `state`.
    pub fn with_state(mut self, state: &Path) -> Run {
        if let How::SourceMod(entry) = self.how {
            self.how = How::SourceMod(entry.with_state(state));
        }
        self
    }

    /// What runs instead of the mod's `recipe`, if anything does: in the
    /// folder of its part, or past its menu.
    pub fn recipe(&self, recipe: &Recipe) -> Option<Recipe> {
        match (&self.part, &self.how) {
            (Some((_, recipe)), _) => Some(recipe.clone()),
            (None, How::SourceMod(entry)) => entry.recipe(recipe),
            (None, How::Character(entry)) => Some(entry.recipe()),
            _ => None,
        }
    }

    /// The run as `start` asks: Keen 1-3 and Keen Dreams have the level written
    /// into the program, Keen 4-6 where it doesn't read the argument, Keen 4
    /// the high score level's texts, source mods what they don't read.
    pub fn picked(mut self, start: Start) -> Run {
        match (&mut self.how, start) {
            (How::Entry(entry), Start::Level(l)) => *entry = entry.picked(l.level, l.pogo),
            (How::Dreams(entry), Start::Level(l)) => {
                *entry = entry.picked(l.level, l.difficulty);
            }
            (How::SourceMod(entry), Start::Level(l)) => *entry = entry.picked(&l),
            (How::Character(entry), Start::Level(l)) => {
                if let Some(picked) = entry.picked(l.level, l.character.as_deref()) {
                    *entry = picked;
                }
            }
            (
                How::Level {
                    exit,
                    number,
                    scores,
                },
                Start::Level(l),
            ) => {
                if let Some(at) = number.take() {
                    exit.writes.push(galaxy::level_number(at, l.level));
                }
                if let Some((n, texts)) = scores.take()
                    && n == l.level
                {
                    exit.writes.extend(texts.writes);
                }
            }
            _ => {}
        }
        self
    }
}

/// The arguments that start `level` in Keen 4-6.
fn ted_level(level: u8, difficulty: LevelDifficulty) -> Vec<String> {
    let difficulty = match difficulty {
        LevelDifficulty::Easy => "easy",
        LevelDifficulty::Normal => "normal",
        LevelDifficulty::Hard => "hard",
    };
    vec!["/TEDLEVEL".into(), level.to_string(), difficulty.into()]
}

/// The folders of a mod's run, as `profiles::Layers` has them.
pub struct Stack<'a> {
    /// The mod's own files (a variant's, for one).
    pub own: &'a Path,
    /// The mod it's played over: its levels are the old ones.
    pub base: Option<&'a Path>,
    /// The game copy's files.
    pub install: Option<&'a Path>,
    /// The mod brings all its files and plays without the copy's.
    pub own_files: bool,
}

impl<'a> Stack<'a> {
    /// Those whose files it plays with, topmost first.
    fn dirs(&self) -> Vec<&'a Path> {
        let mut dirs = vec![self.own];
        dirs.extend(self.base);
        if !self.own_files {
            dirs.extend(self.install);
        }
        dirs
    }
}

/// Levels not counted as levels: the world maps and Keen 1's level 90,
/// the title.
const NOT_LEVELS: [u16; 3] = [80, 81, 90];

/// Tile behaviours (the tile info's second array) in Keen 1: the pogo, a
/// secret exit.
const POGO: u16 = 16;
const SECRET_EXIT: u16 = 24;

/// What "Play new levels" does for the mod run with `recipe` from
/// `stack`; `None` where it isn't offered (`level-packs-play.md`,
/// "Offered when"). That the mod is a level pack is checked by the caller.
pub fn plan(game: &Game, recipe: &Recipe, stack: &Stack) -> Option<Run> {
    if matches!(game.id.as_str(), "keen4" | "keen5" | "keen6") {
        return galaxy_plan(game, recipe, stack, &|game, image| {
            galaxy::identify(game, image).copied()
        });
    }
    plan_with(game, recipe, stack, &|game, image| {
        release::identify(game, image).copied()
    })
}

/// Programs mods bring that are a release but for a few texts or the tables of
/// what is where in the data files, by the SHA-256 of their load image, and
/// that of the release: the code and the places of everything are the same.
const REWORDED: &[(&str, &str)] = &[
    // Birdman: three texts of Keen 4 v1.4, and a line end after it all
    (
        "90c66ee5fab2df27a539c3b104f41b688a4edabde338ddf1d20045d3da766198",
        "7b07ca9bc0784ef094fc4f1295613a9734ff0fe8480a66613079bb3bbf98929a",
    ),
    // The Search for the Sentinel: "TO BE CONTINUED...." of Keen 1 v1.31
    (
        "f9cd634f0af45b350aeaa658e4b1c00e4abdb4a564912e1d8bb59069d76e9abb",
        "f2a38bf36ac19dba85fd6335b1c9fc0dea0a15647a3b0c0257f109c10df3400a",
    ),
    // Zero X: where Keen 4 v1.4 finds its sounds, graphics and maps
    (
        "d3c29710d31fbd6a50d61c06e01cbbf4081aa0a978824946cc2cc64886957942",
        "7b07ca9bc0784ef094fc4f1295613a9734ff0fe8480a66613079bb3bbf98929a",
    ),
    // Mink's Puzzle Pack: likewise, Keen 5 v1.4
    (
        "4ba78b72a48f038698d62e4cae6482c2b07c6bb24acde491e58153befe0a5cf8",
        "3ba9564ef9827ec2e1b8e022b7f5b643fe5fd53e6c27faf16854576c41f13253",
    ),
];

/// The SHA-256 of the load image `image` as the tables of releases have it.
fn image_hash(image: &[u8]) -> String {
    let hash = sha256_hex(image);
    REWORDED
        .iter()
        .find(|(own, _)| *own == hash)
        .map_or(hash, |(_, release)| (*release).to_string())
}

/// Whether `image`, a load image, is a release of Keen 1-3, whatever its file
/// is called: some mods ship the game under a name of their own.
pub fn is_vorticons_release(game: &Game, image: &[u8]) -> bool {
    vorticons::identify(&game.id, image).is_some()
}

/// The maps that are no levels but a title or the like in the source mod
/// `recipe` runs from `files`; `None` where they are those of its game.
pub fn own_scenes(game: &Game, recipe: &Recipe, files: &Files) -> Option<&'static [u8]> {
    source_mods::own_scenes(game, recipe, files)
}

/// Which tables of `insight` say what is in the levels of the source mod
/// `recipe` runs from `files`; `None` where that isn't known.
pub fn own_things(game: &Game, recipe: &Recipe, files: &Files) -> Option<&'static str> {
    source_mods::own_things(game, recipe, files)
}

/// The load image of the one program `recipe` runs from `files`, and its
/// patch file; `None` where it runs several.
fn program(game: &Game, recipe: &Recipe, files: &Files) -> Option<(Vec<u8>, Option<String>)> {
    let [target] = &targets(game, recipe, files)[..] else {
        return None;
    };
    let (exe, patch) = match target {
        Target::Exe(exe) => (exe.clone(), None),
        Target::Patch(path) => (
            files.episode_exe(game)?,
            Some(String::from_utf8_lossy(&fs::read(path).ok()?).into_owned()),
        ),
    };
    Some((release::load_image(&fs::read(&exe).ok()?)?, patch))
}

/// Starts any one level of a game or mod run with `recipe` from `stack`, a
/// level pack's new one or not: `shown.levels` are those the program can
/// start, whether it has a map for them or not. `None` where it can't, and
/// for the games without a way yet.
pub fn any_level(game: &Game, recipe: &Recipe, stack: &Stack) -> Option<Run> {
    if matches!(game.id.as_str(), "keen1" | "keen2" | "keen3") {
        return entry_with(game, recipe, stack, &vorticons::identify);
    }
    if game.id == "kdreams" {
        return dreams_with(game, recipe, stack, &dreams::identify);
    }
    if matches!(game.id.as_str(), "keen4" | "keen5")
        && let Some(run) = source_mod_with(game, recipe, stack, &source_mods::identify)
    {
        return Some(run);
    }
    if game.id == "keen6"
        && let Some(entry) = characters::Entry::new(game, recipe, stack)
    {
        return Some(Run {
            shown: one_of(entry.levels()),
            how: How::Character(entry),
            part: None,
        });
    }
    any_level_with(game, recipe, stack, &|game, image| {
        galaxy::identify(game, image).copied()
    })
}

/// [`any_level`] for Keen 1-3, with `identify` telling the release.
fn entry_with(
    game: &Game,
    recipe: &Recipe,
    stack: &Stack,
    identify: &dyn Fn(&str, &[u8]) -> Option<vorticons::Release>,
) -> Option<Run> {
    let entry = vorticons::Entry::new(game, recipe, stack, identify)?;
    Some(Run {
        shown: one_of(entry.levels()),
        how: How::Entry(entry),
        part: None,
    })
}

/// [`any_level`] for Keen Dreams, with `identify` telling the release.
fn dreams_with(
    game: &Game,
    recipe: &Recipe,
    stack: &Stack,
    identify: &dyn Fn(&[u8]) -> Option<dreams::Release>,
) -> Option<Run> {
    let entry = dreams::Entry::new(game, recipe, stack, identify)?;
    Some(Run {
        shown: one_of(dreams::Entry::levels()),
        how: How::Dreams(entry),
        part: None,
    })
}

/// [`any_level`] for source mods, with `identify` telling which.
fn source_mod_with(
    game: &Game,
    recipe: &Recipe,
    stack: &Stack,
    identify: &dyn Fn(&[u8]) -> Option<&'static source_mods::SourceMod>,
) -> Option<Run> {
    let entry = source_mods::Entry::new(game, recipe, stack, identify)?;
    Some(Run {
        shown: one_of(entry.levels()),
        how: How::SourceMod(entry),
        part: None,
    })
}

/// One of `levels`, picked at the start.
fn one_of(levels: Vec<u8>) -> NewLevels {
    NewLevels {
        levels,
        secret_exits: Vec::new(),
        pogo: false,
        start: None,
        one_level: true,
        names: Vec::new(),
        hidden: Vec::new(),
    }
}

/// [`any_level`] for Keen 4-6, with `identify` telling the release.
fn any_level_with(
    game: &Game,
    recipe: &Recipe,
    stack: &Stack,
    identify: &dyn Fn(&str, &[u8]) -> Option<galaxy::Release>,
) -> Option<Run> {
    if !matches!(game.id.as_str(), "keen4" | "keen5" | "keen6") {
        return None;
    }
    let program = galaxy::Program::new(game, recipe, stack, identify)?;
    Some(Run {
        shown: one_of(program.levels()),
        how: How::Level {
            exit: program.exit,
            number: program.number,
            scores: program.scores.map(|p| (program.high_scores as u8, p)),
        },
        part: None,
    })
}

/// [`plan`] for Keen 4-6, with `identify` telling the release.
fn galaxy_plan(
    game: &Game,
    recipe: &Recipe,
    stack: &Stack,
    identify: &dyn Fn(&str, &[u8]) -> Option<galaxy::Release>,
) -> Option<Run> {
    let offer = galaxy::plan_with(game, recipe, stack, identify)?;
    Some(Run {
        shown: NewLevels {
            levels: offer.levels,
            secret_exits: Vec::new(),
            pogo: false,
            start: None,
            one_level: true,
            names: offer.names,
            hidden: offer.hidden,
        },
        how: How::Level {
            exit: offer.exit,
            number: offer.number,
            scores: None,
        },
        part: None,
    })
}

/// [`plan`], with `identify` telling the release of an executable's load
/// image.
fn plan_with(
    game: &Game,
    recipe: &Recipe,
    stack: &Stack,
    identify: &dyn Fn(&str, &[u8]) -> Option<Release>,
) -> Option<Run> {
    if !matches!(game.id.as_str(), "keen1" | "keen2" | "keen3") {
        return None;
    }
    let dirs = stack.dirs();
    let files = Files(&dirs);
    // One program, whose executable is a known release.
    let (original, patch) = program(game, recipe, &files)?;
    let release = identify(&game.id, &original)?;
    let mut image = original.clone();
    if let Some(text) = &patch {
        apply_writes(&mut image, text, &files, release.patch_version?);
    }
    let code = DoneCode::find(&original)?;
    if !code.unchanged(&original, &image) {
        return None;
    }
    let tiles = code.tiles(&image)?;
    let count = release::tiles(&game.id);
    let arrays: Vec<Vec<u16>> = (0..6)
        .map(|a| {
            let at = release.tile_info + a * count * 2;
            image.get(at..at + count * 2).map(|b| {
                b.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|w| u16::from_le_bytes([w[0], w[1]]))
                    .collect()
            })
        })
        .collect::<Option<_>>()?;
    let behaviour = &arrays[1];

    let ext = patch
        .as_deref()
        .and_then(extension)
        .unwrap_or_else(|| format!("CK{}", &game.id[4..]));
    let map_name = format!("LEVEL80.{ext}");
    let map_path = files.find(&map_name)?;
    let world = Map::read(&fs::read(&map_path).ok()?)?;
    let levels: BTreeSet<u16> = files
        .names()
        .iter()
        .filter_map(|n| level_number(n, &ext))
        .filter(|n| !NOT_LEVELS.contains(n))
        .collect();
    let level_name = |n: u16| format!("LEVEL{n:02}.{ext}");
    // What each level holds, by its tiles' behaviour.
    let holds = |n: u16| -> BTreeSet<u16> {
        files
            .find(&level_name(n))
            .and_then(|p| fs::read(p).ok())
            .and_then(|d| Map::read(&d))
            .map(|m| {
                m.tiles()
                    .filter_map(|t| behaviour.get(usize::from(t)).copied())
                    .collect()
            })
            .unwrap_or_default()
    };
    let walk = Walk {
        game: &game.id,
        levels: &levels,
        walls: [&arrays[2], &arrays[3], &arrays[4], &arrays[5]],
        done: tiles,
    };
    let reached = walk.reachable(&world, |n| holds(n).contains(&SECRET_EXIT))?;

    // The pack's: its own file, unlike the one below and any release's.
    let own = Files(std::slice::from_ref(&stack.own));
    let below_dirs: Vec<&Path> = stack.base.into_iter().chain(stack.install).collect();
    let below = Files(&below_dirs);
    let changed = |n: u16| {
        let name = level_name(n);
        let Some(data) = own.find(&name).and_then(|p| fs::read(p).ok()) else {
            return false;
        };
        let old = below.find(&name).and_then(|p| fs::read(p).ok());
        old.is_none_or(|old| old != data) && !detect::is_original(&game.id, &name, &data)
    };
    let new: BTreeSet<u16> = reached.iter().copied().filter(|&n| changed(n)).collect();

    // Keen 1: a level of the pack behind the secret exit, and none of the
    // pack's leads there: the levels that do stay open.
    let secret_exits: BTreeSet<u16> = if game.id == "keen1"
        && !walk.behind_secret_exit(&world).is_disjoint(&new)
        && !new.iter().any(|&n| holds(n).contains(&SECRET_EXIT))
    {
        reached
            .difference(&new)
            .copied()
            .filter(|&n| holds(n).contains(&SECRET_EXIT))
            .collect()
    } else {
        BTreeSet::new()
    };
    let open: BTreeSet<u16> = new.union(&secret_exits).copied().collect();
    // Only old levels Keen reaches without the pack's secret exits count:
    // the original's secret level left behind one of the pack's levels
    // (Test Your Keen Skillz) is an extra, nothing to skip.
    let old = walk.reachable(&world, |n| {
        !new.contains(&n) && holds(n).contains(&SECRET_EXIT)
    })?;
    if new.is_empty() || old.is_subset(&open) {
        return None;
    }

    // Keen 1's pogo, where a skipped level holds it and no open one does;
    // level 1 is made to be played without it.
    let has_pogo = |n: &u16| holds(*n).contains(&POGO);
    let pogo = game.id == "keen1"
        && reached.difference(&open).any(has_pogo)
        && !open.iter().any(has_pogo)
        && new != BTreeSet::from([1]);
    let pogo = if pogo {
        Some(pogo_patch(
            game, recipe, &dirs, &release, &original, &image,
        )?)
    } else {
        None
    };

    let done: Vec<u16> = levels.difference(&open).copied().collect();
    // By the nearest of its levels, on the pack's world map too: a pack
    // that keeps old levels to skip keeps its author's start only where
    // no spot by a new level will do.
    let secret_exit = |n| holds(n).contains(&SECRET_EXIT);
    let start = new_start(&walk, &world, &done, &new, &open, &secret_exit);

    let as_u8 = |set: &BTreeSet<u16>| set.iter().map(|&n| n as u8).collect();
    Some(Run {
        shown: NewLevels {
            levels: as_u8(&new),
            secret_exits: as_u8(&secret_exits),
            pogo: pogo.is_some(),
            start: start.map(|(_, n)| n as u8),
            one_level: false,
            names: Vec::new(),
            hidden: Vec::new(),
        },
        how: How::World(World {
            map: map_name,
            done,
            tiles,
            pogo,
            start: start.map(|(spot, _)| spot),
        }),
        part: None,
    })
}

/// Where Keen starts on `world` with `done` written done: by the nearest
/// of the pack's levels `new` from where the map starts him, if
/// he still reaches every level kept `open` from there (teleporters,
/// Messie and secret exits lead one way); with that level.
fn new_start(
    walk: &Walk,
    world: &Map,
    done: &[u16],
    new: &BTreeSet<u16>,
    open: &BTreeSet<u16>,
    secret_exit: &dyn Fn(u16) -> bool,
) -> Option<((usize, usize), u16)> {
    let mut map = world.clone();
    for &n in done {
        map.mark_done(n, &walk.done);
    }
    walk.near(&map, new)
        .into_iter()
        .take(64)
        .find(|&(spot, _)| {
            let mut moved = map.clone();
            moved.move_start(spot);
            walk.reachable(&moved, secret_exit)
                .is_some_and(|reached| reached.is_superset(open))
        })
}

/// The patch giving the pogo, where the run takes it: its patch file gets
/// a line in a section for its release, an episode executable run directly
/// is written unpacked (LZEXE only). Not where the mod's patches write to
/// the start value themselves.
fn pogo_patch(
    game: &Game,
    recipe: &Recipe,
    dirs: &[&Path],
    release: &Release,
    original: &[u8],
    image: &[u8],
) -> Option<Patch> {
    let offset = release.pogo?;
    let around = offset - 4..offset + 2;
    if original.get(around.clone()) != image.get(around) {
        return None;
    }
    let pogo = Patch {
        writes: vec![(offset, vec![0x01])],
        version: release.patch_version,
        note: "Only the new levels: Keen starts with the pogo",
    };
    let status = custom_patches::status(game, recipe, dirs, &pogo.lines());
    (status == CustomStatus::Applied).then_some(pogo)
}

/// Writes `run` into `dir`, the launch's disposable copy of the files.
pub fn apply(game: &Game, recipe: &Recipe, dir: &Path, run: &Run) -> Result<()> {
    let (recipe, dir) = match &run.part {
        Some((part, recipe)) => (recipe, &*dir.join(part)),
        None => (recipe, dir),
    };
    let dirs = [dir];
    let files = Files(&dirs);
    let run = match &run.how {
        How::World(world) => world,
        How::Level { exit, .. } => {
            // A batch file passes the level on to what it runs.
            if let Recipe::Batch { file } = recipe {
                let path = files
                    .find(file)
                    .ok_or_else(|| crate::error::Error::NotFound(file.clone()))?;
                if let Some(text) = galaxy::batch_with_args(game, &fs::read(&path)?, &files) {
                    fs::write(&path, text)?;
                }
            }
            return write_patch(game, recipe, &files, exit);
        }
        How::Entry(entry) => return write_patch(game, recipe, &files, &entry.patch()),
        How::Dreams(entry) => return write_patch(game, recipe, &files, &entry.patch()),
        How::SourceMod(entry) => {
            let past_menu = entry.recipe(recipe);
            let recipe = past_menu.as_ref().unwrap_or(recipe);
            return write_patch(game, recipe, &files, &entry.patch());
        }
        How::Character(entry) => return entry.apply(game, recipe, dir),
    };
    let path = files
        .find(&run.map)
        .ok_or_else(|| crate::error::Error::NotFound(run.map.clone()))?;
    let mut world = Map::read(&fs::read(&path)?)
        .ok_or_else(|| crate::error::Error::NotFound(format!("world map {}", run.map)))?;
    for &n in &run.done {
        world.mark_done(n, &run.tiles);
    }
    if let Some(spot) = run.start {
        world.move_start(spot);
    }
    fs::write(&path, world.write())?;
    match &run.pogo {
        Some(pogo) => write_patch(game, recipe, &files, pogo),
        None => Ok(()),
    }
}

/// Writes `patch` into what `recipe` runs from `files`: its patch files
/// get it in a section for its release if they have sections, an episode
/// executable run directly is written unpacked. A section in a
/// file without any would lose the patch to the old patchers many mods
/// ship (CK1PATCH of 9608 bytes, for one), which write nothing after it;
/// the plan knows the release from the executable anyway.
fn write_patch(game: &Game, recipe: &Recipe, files: &Files, patch: &Patch) -> Result<()> {
    for target in targets(game, recipe, files) {
        match target {
            Target::Patch(path) => {
                let Some(version) = patch.version else {
                    continue;
                };
                let lines = format!("\n# {}, added by BloogBase\n{}", patch.note, patch.lines());
                let text = fs::read(&path)?;
                fs::write(&path, with_lines(&text, &lines, version, false))?;
            }
            Target::Exe(path) => change_exe(&path, |image| {
                for (offset, bytes) in &patch.writes {
                    if let Some(to) = image.get_mut(*offset..offset + bytes.len()) {
                        to.copy_from_slice(bytes);
                    }
                }
            })?,
        }
    }
    Ok(())
}

/// The extension a patch file's `%ext` gives the data files.
fn extension(patch: &str) -> Option<String> {
    patch.lines().find_map(|line| {
        let words = tokens(line.split('#').next().unwrap_or(""));
        (words.first()?.eq_ignore_ascii_case("%ext"))
            .then(|| words.get(1).map(|e| e.to_ascii_uppercase()))
            .flatten()
    })
}

/// The number of `LEVELnn.ext`.
fn level_number(name: &str, ext: &str) -> Option<u16> {
    let upper = name.to_ascii_uppercase();
    let (stem, e) = upper.split_once('.')?;
    let digits = stem.strip_prefix("LEVEL")?;
    (e == ext && digits.len() == 2 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::map::tests::map_file;
    use super::*;
    use crate::catalog;
    use crate::source::testutil::write_folder;

    /// Where the made-up release keeps its tile info and the pogo's start
    /// value.
    const TILE_INFO: usize = 0x100;
    const POGO_AT: usize = 0x84;
    /// Where the "done" tile of a single entrance is.
    const SINGLE_DONE_AT: usize = 0x1C + 7 + 3;

    fn keen1() -> &'static Game {
        catalog::game("keen1").unwrap()
    }

    /// By their images' hashes: each stands for a release that is known.
    #[test]
    fn reworded_programs_are_of_known_releases() {
        for (own, release) in REWORDED {
            assert_ne!(own, release);
            assert!(
                galaxy::knows(release) || vorticons::knows(release),
                "{release}"
            );
        }
        assert_eq!(image_hash(b"other"), sha256_hex(b"other"));
    }

    /// An unpacked Keen 1 executable: the code marking done levels, a new
    /// game's pogo, and the tile info. Tile 1 is a wall, 5 the pogo, 6 a
    /// secret exit.
    fn exe() -> Vec<u8> {
        let n = release::tiles("keen1");
        let mut image = vec![0u8; TILE_INFO + 12 * n];
        image[0x10..0x1A]
            .copy_from_slice(&[0x0B, 0xC0, 0x74, 0x08, 0x3D, 0x01, 0x00, 0x74, 0x30, 0xE9]);
        for (i, v) in [0u16, 77, 0, 0, 0, 0, 78, 79, 80, 81]
            .into_iter()
            .enumerate()
        {
            let at = 0x1C + i * 7;
            image[at..at + 3].copy_from_slice(&[0x26, 0xC7, 0x07]);
            image[at + 3..at + 5].copy_from_slice(&v.to_le_bytes());
        }
        image[POGO_AT - 4..POGO_AT + 2].copy_from_slice(&[0xC7, 0x06, 0x34, 0x12, 0, 0]);
        let mut set = |array: usize, tile: usize, v: u16| {
            let at = TILE_INFO + (array * n + tile) * 2;
            image[at..at + 2].copy_from_slice(&v.to_le_bytes());
        };
        set(1, 5, POGO);
        set(1, 6, SECRET_EXIT);
        for side in 2..6 {
            set(side, 1, 1);
        }
        let mut exe = vec![0u8; 0x20];
        exe[..2].copy_from_slice(b"MZ");
        exe[8] = 2;
        exe.extend(image);
        exe
    }

    /// A level whose tiles are `tiles`.
    fn level(tiles: &[u16]) -> Vec<u8> {
        map_file(tiles.len(), 1, tiles, &vec![0; tiles.len()])
    }

    /// A corridor from the start through levels 1, 2 and 3, the first two
    /// in the way until done.
    fn world() -> Vec<u8> {
        #[rustfmt::skip]
        let tiles = [
            1, 1, 1, 1, 1,
            0, 0, 0, 0, 0,
            1, 1, 1, 1, 1,
        ];
        #[rustfmt::skip]
        let info = [
            0, 0, 0, 0, 0,
            0xFF, 0x8001, 0x8002, 3, 0,
            0, 0, 0, 0, 0,
        ];
        map_file(5, 3, &tiles, &info)
    }

    struct Setup {
        _tmp: tempfile::TempDir,
        install: PathBuf,
        own: PathBuf,
    }

    /// The game with `world` and levels 1-3, level 3 holding the pogo; the
    /// mod with `files`.
    fn setup(world: &[u8], files: &[(&str, &[u8])]) -> Setup {
        let tmp = tempfile::tempdir().unwrap();
        let install = tmp.path().join("base");
        let own = tmp.path().join("mod");
        write_folder(
            &install,
            &[
                ("KEEN1.EXE", &exe()),
                ("LEVEL80.CK1", world),
                ("LEVEL01.CK1", &level(&[0, 0])),
                ("LEVEL02.CK1", &level(&[0, 0, 0])),
                ("LEVEL03.CK1", &level(&[0, 5])),
                ("LEVEL90.CK1", &level(&[0])),
            ],
        );
        write_folder(&own, files);
        Setup {
            _tmp: tmp,
            install,
            own,
        }
    }

    impl Setup {
        fn plan(&self, recipe: &Recipe) -> Option<Run> {
            let stack = Stack {
                own: &self.own,
                base: None,
                install: Some(&self.install),
                own_files: false,
            };
            plan_with(keen1(), recipe, &stack, &|_, _| {
                Some(release::test_keen1(TILE_INFO, POGO_AT))
            })
        }

        /// The files as a launch composes them.
        fn composed(&self) -> PathBuf {
            let dir = self._tmp.path().join("composed");
            fs::create_dir_all(&dir).unwrap();
            for from in [&self.install, &self.own] {
                for entry in fs::read_dir(from).unwrap() {
                    let entry = entry.unwrap();
                    fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
                }
            }
            dir
        }
    }

    impl Run {
        fn world(&self) -> &World {
            match &self.how {
                How::World(world) => world,
                _ => panic!("a run without a world map"),
            }
        }
    }

    fn patch(name: &str) -> Recipe {
        Recipe::Patch {
            patcher: "CK1PATCH.EXE".into(),
            patch: name.into(),
            args: Vec::new(),
        }
    }

    #[test]
    fn the_other_levels_are_done_and_keen_has_the_pogo() {
        let s = setup(&world(), &[("level02.ck1", &level(&[0, 1, 0]))]);
        let run = s.plan(&Recipe::Episode).unwrap();
        assert_eq!(
            run.shown,
            NewLevels {
                levels: vec![2],
                secret_exits: vec![],
                pogo: true,
                // The map is too small for the view to start elsewhere.
                start: None,
                one_level: false,
                names: vec![],
                hidden: vec![],
            }
        );
        let dir = s.composed();
        apply(keen1(), &Recipe::Episode, &dir, &run).unwrap();
        let map = Map::read(&fs::read(dir.join("LEVEL80.CK1")).unwrap()).unwrap();
        let spot = |x| (map.info(x, 1), map.tile(x, 1));
        assert_eq!([spot(1), spot(2), spot(3)], [(0, 77), (0x8002, 0), (0, 77)]);
        let exe = fs::read(dir.join("KEEN1.EXE")).unwrap();
        assert_eq!(exe[0x20 + POGO_AT], 1);
    }

    #[test]
    fn a_pack_of_level_1_alone_gets_no_pogo() {
        let s = setup(&world(), &[("LEVEL01.CK1", &level(&[1, 1]))]);
        let run = s.plan(&Recipe::Episode).unwrap();
        assert_eq!(run.shown.levels, [1]);
        assert!(!run.shown.pogo);
        let dir = s.composed();
        apply(keen1(), &Recipe::Episode, &dir, &run).unwrap();
        assert_eq!(fs::read(dir.join("KEEN1.EXE")).unwrap(), exe());
    }

    #[test]
    fn not_for_a_pack_that_changes_every_level_or_none() {
        let all = setup(
            &world(),
            &[
                ("LEVEL01.CK1", &level(&[1])),
                ("LEVEL02.CK1", &level(&[1])),
                ("LEVEL03.CK1", &level(&[1])),
            ],
        );
        assert_eq!(all.plan(&Recipe::Episode), None);
        // A copy of the game's level isn't the pack's.
        let same = setup(&world(), &[("LEVEL01.CK1", &level(&[0, 0]))]);
        assert_eq!(same.plan(&Recipe::Episode), None);
        // Nor is a level no entrance leads to.
        let unreachable = setup(&world(), &[("LEVEL07.CK1", &level(&[1]))]);
        assert_eq!(unreachable.plan(&Recipe::Episode), None);
    }

    #[test]
    fn a_patch_file_gets_the_pogo() {
        let pat = b"%ext ck1\n%patch $90 $01\n%end\n";
        let s = setup(&world(), &[("MOD.PAT", pat), ("LEVEL02.CK1", &level(&[1]))]);
        let run = s.plan(&patch("MOD.PAT")).unwrap();
        assert!(run.shown.pogo);
        let dir = s.composed();
        apply(keen1(), &patch("MOD.PAT"), &dir, &run).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("MOD.PAT")).unwrap(),
            "%ext ck1\n%patch $90 $01\n\n\
             # Only the new levels: Keen starts with the pogo, added by BloogBase\n\
             %patch $0084 $01\n%end\n"
        );
        assert_eq!(fs::read(dir.join("KEEN1.EXE")).unwrap(), exe());
    }

    #[test]
    fn the_done_tiles_are_the_ones_the_patches_put() {
        let pat = format!("%ext ck1\n%patch ${SINGLE_DONE_AT:X} $63\n");
        let s = setup(
            &world(),
            &[("MOD.PAT", pat.as_bytes()), ("LEVEL02.CK1", &level(&[1]))],
        );
        let run = s.plan(&patch("MOD.PAT")).unwrap();
        let dir = s.composed();
        apply(keen1(), &patch("MOD.PAT"), &dir, &run).unwrap();
        let map = Map::read(&fs::read(dir.join("LEVEL80.CK1")).unwrap()).unwrap();
        assert_eq!(map.tile(1, 1), 0x63);
    }

    #[test]
    fn not_where_patches_change_how_done_levels_are_kept_or_give_the_pogo() {
        let level2 = level(&[1]);
        for pat in ["%patch $12 $90 $90\n", "%patch $84 $01\n"] {
            let s = setup(
                &world(),
                &[("MOD.PAT", pat.as_bytes()), ("LEVEL02.CK1", &level2)],
            );
            assert_eq!(s.plan(&patch("MOD.PAT")), None, "{pat}");
        }
        // Without the pogo, the start value is the pack's business.
        let s = setup(
            &world(),
            &[
                ("MOD.PAT", b"%patch $84 $01\n"),
                ("LEVEL03.CK1", &level(&[1])),
            ],
        );
        assert!(s.plan(&patch("MOD.PAT")).is_some());
    }

    #[test]
    fn keen1_keeps_a_secret_exit_open_for_the_packs_secret_level() {
        let (w, h) = (64, 40);
        let mut tiles = vec![1u16; w * h];
        let mut info = vec![0u16; w * h];
        for (x, y, v) in [
            (0, 1, 0xFF),
            (1, 1, 1),
            (2, 1, 13),
            (62, 37, 0),
            (63, 37, 14),
        ] {
            tiles[y * w + x] = 0;
            info[y * w + x] = v;
        }
        let s = setup(
            &map_file(w, h, &tiles, &info),
            &[
                ("LEVEL13.CK1", &level(&[0, 6])),
                ("LEVEL14.CK1", &level(&[1])),
            ],
        );
        // Level 13 is the game's, given here.
        fs::rename(s.own.join("LEVEL13.CK1"), s.install.join("LEVEL13.CK1")).unwrap();
        let run = s.plan(&Recipe::Episode).unwrap();
        assert_eq!(run.shown.levels, [14]);
        assert_eq!(run.shown.secret_exits, [13]);
        assert_eq!(run.world().done, [1, 2, 3]);
        // With a secret exit of its own, the pack needs none of the game's.
        fs::write(s.own.join("LEVEL02.CK1"), level(&[6])).unwrap();
        let mut tiles2 = tiles.clone();
        let mut info2 = info.clone();
        tiles2[w + 3] = 0;
        info2[w + 3] = 2;
        fs::write(
            s.install.join("LEVEL80.CK1"),
            map_file(w, h, &tiles2, &info2),
        )
        .unwrap();
        let run = s.plan(&Recipe::Episode).unwrap();
        assert_eq!(run.shown.levels, [2, 14]);
        assert!(run.shown.secret_exits.is_empty());
    }

    #[test]
    fn an_old_level_behind_the_packs_secret_exit_isnt_skipped() {
        // Level 1 by the start; level 14 at Keen 1's secret exit spot,
        // reached only through the pack's level 1.
        let (w, h) = (64, 40);
        let mut tiles = vec![1u16; w * h];
        let mut info = vec![0u16; w * h];
        for (x, y, v) in [(0, 1, 0xFF), (1, 1, 1), (62, 37, 0), (63, 37, 14)] {
            tiles[y * w + x] = 0;
            info[y * w + x] = v;
        }
        let s = setup(
            &map_file(w, h, &tiles, &info),
            &[("LEVEL01.CK1", &level(&[0, 6]))],
        );
        fs::write(s.install.join("LEVEL14.CK1"), level(&[1])).unwrap();
        assert_eq!(s.plan(&Recipe::Episode), None);
        // With an old level of its own on the way, the pack's run skips
        // that one and the secret level both.
        tiles[w + 2] = 0;
        info[w + 2] = 2;
        fs::write(s.install.join("LEVEL80.CK1"), map_file(w, h, &tiles, &info)).unwrap();
        let run = s.plan(&Recipe::Episode).unwrap();
        assert_eq!(run.shown.levels, [1]);
        assert_eq!(run.world().done, [2, 3, 14]);
    }

    /// A world map of `width` x `height`, walls but for `spots`: ground,
    /// tile 2 where their info isn't 0 or the start.
    fn open_map(width: usize, height: usize, spots: &[(usize, usize, u16)]) -> Vec<u8> {
        let mut tiles = vec![1u16; width * height];
        let mut info = vec![0u16; width * height];
        for &(x, y, v) in spots {
            tiles[y * width + x] = if v == 0 || v == 0xFF { 0 } else { 2 };
            info[y * width + x] = v;
        }
        map_file(width, height, &tiles, &info)
    }

    /// A corridor from the start past the game's level 1, in the way until
    /// done, to levels 2 and 3.
    fn corridor() -> Vec<u8> {
        let mut spots: Vec<(usize, usize, u16)> = (11..=20).map(|x| (x, 8, 0)).collect();
        for (x, v) in [(11, 0xFF), (13, 0x8001), (16, 2), (19, 3)] {
            spots[x - 11].2 = v;
        }
        open_map(30, 20, &spots)
    }

    #[test]
    fn keen_starts_beside_the_nearest_new_level() {
        let s = setup(
            &corridor(),
            &[
                ("LEVEL02.CK1", &level(&[1, 1])),
                ("LEVEL03.CK1", &level(&[1, 1, 1])),
            ],
        );
        let run = s.plan(&Recipe::Episode).unwrap();
        assert_eq!(run.shown.levels, [2, 3]);
        assert_eq!(run.shown.start, Some(2));
        let dir = s.composed();
        apply(keen1(), &Recipe::Episode, &dir, &run).unwrap();
        let map = Map::read(&fs::read(dir.join("LEVEL80.CK1")).unwrap()).unwrap();
        let info = |x| map.info(x, 8);
        assert_eq!([info(11), info(13), info(15), info(16)], [0, 0, 0xFF, 2]);
        assert_eq!(map.tile(13, 8), 77);
    }

    #[test]
    fn a_pack_with_its_own_world_map_starts_by_its_nearest_new_level() {
        // The pack moves level 2 further along (Adurdin's 1st Levelpack
        // moves Keen 2's level 16 and puts its own where it was).
        let mut own_map = Map::read(&corridor()).unwrap();
        own_map.set_info(16, 8, 0);
        own_map.set_tile(16, 8, 0);
        own_map.set_info(18, 8, 2);
        own_map.set_tile(18, 8, 2);
        let s = setup(
            &corridor(),
            &[
                ("LEVEL80.CK1", &own_map.write()),
                ("LEVEL02.CK1", &level(&[1, 1])),
            ],
        );
        let run = s.plan(&Recipe::Episode).unwrap();
        assert_eq!(run.shown.start, Some(2));
        let dir = s.composed();
        apply(keen1(), &Recipe::Episode, &dir, &run).unwrap();
        let map = Map::read(&fs::read(dir.join("LEVEL80.CK1")).unwrap()).unwrap();
        let info = |x| map.info(x, 8);
        assert_eq!([info(11), info(17), info(18)], [0, 0xFF, 2]);
    }

    #[test]
    fn an_entrance_that_shows_nothing_isnt_the_nearest() {
        // Level 3 also on the ground just past level 1, as A.R.'s Keen 1
        // Levelpack has levels 83 and 84 by the start.
        let mut map = Map::read(&corridor()).unwrap();
        map.set_info(14, 8, 3);
        let s = setup(
            &map.write(),
            &[
                ("LEVEL02.CK1", &level(&[1, 1])),
                ("LEVEL03.CK1", &level(&[1, 1, 1])),
            ],
        );
        let run = s.plan(&Recipe::Episode).unwrap();
        assert_eq!(run.shown.levels, [2, 3]);
        assert_eq!(run.shown.start, Some(2));
    }

    #[test]
    fn keen_isnt_put_where_he_cant_get_back_from() {
        // A teleporter next to the start leads to an island with level 2,
        // nearer than level 3 down the corridor but with no way back.
        let mut spots: Vec<(usize, usize, u16)> = (11..=22).map(|x| (x, 8, 0)).collect();
        for (x, v) in [(11, 0xFF), (12, 0x21), (15, 0x8001), (22, 3)] {
            spots[x - 11].2 = v;
        }
        spots.extend([(28, 6, 0), (29, 6, 2)]);
        let s = setup(
            &open_map(42, 20, &spots),
            &[
                ("LEVEL02.CK1", &level(&[1, 1])),
                ("LEVEL03.CK1", &level(&[1, 1, 1])),
            ],
        );
        let run = s.plan(&Recipe::Episode).unwrap();
        assert_eq!(run.shown.levels, [2, 3]);
        assert_eq!(run.shown.start, Some(3));
        assert_eq!(run.world().start, Some((21, 8)));
    }

    #[test]
    fn keen_starts_only_where_the_game_shows_him() {
        // The game puts the view 9 tiles left of Keen and 3 above, and
        // keeps it 2 tiles off the left and top edges and a screen (21 x 14
        // tiles) and one off the right and bottom.
        let map = Map::read(&open_map(30, 20, &[])).unwrap();
        assert!(reach::in_view(&map, (11, 5)));
        assert!(reach::in_view(&map, (17, 8)));
        assert!(!reach::in_view(&map, (10, 8)));
        assert!(!reach::in_view(&map, (18, 8)));
        assert!(!reach::in_view(&map, (12, 4)));
        assert!(!reach::in_view(&map, (12, 9)));
    }

    #[test]
    fn by_the_maps_edge_keen_starts_a_few_steps_off() {
        // Level 2 at the bottom of a corridor down from the start, below
        // where the view can start (y 8 at most on this map).
        let mut spots: Vec<(usize, usize, u16)> = (5..=12).map(|y| (12, y, 0)).collect();
        spots[7].2 = 2;
        spots.extend([(13, 5, 0xFF), (14, 5, 1)]);
        let s = setup(
            &open_map(30, 20, &spots),
            &[("LEVEL02.CK1", &level(&[1, 1]))],
        );
        let run = s.plan(&Recipe::Episode).unwrap();
        assert_eq!(run.shown.start, Some(2));
        assert_eq!(run.world().start, Some((12, 8)));
    }

    #[test]
    fn data_files_go_by_the_patch_files_extension() {
        let s = setup(
            &world(),
            &[("MOD.PAT", b"%ext ckq\n"), ("LEVEL02.CK1", &level(&[1]))],
        );
        assert_eq!(s.plan(&patch("MOD.PAT")), None);
        assert_eq!(
            extension("# x\n%EXT ckq # renamed\n").as_deref(),
            Some("CKQ")
        );
        assert_eq!(level_number("level07.ckq", "CKQ"), Some(7));
        assert_eq!(level_number("LEVEL7.CKQ", "CKQ"), None);
    }
}
