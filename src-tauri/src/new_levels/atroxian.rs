//! Any one level of Atroxian Realm, started on its own. The source mod still
//! takes `/TEDLEVEL n` (`DemoLoop`, `KD_MAIN.C`), but goes on to the world
//! map after the level, and always plays on Normal. The launch's disposable
//! copy gets a `CK_GameLoop` (`KD_GAME.C`) that leads to the high scores and
//! returns where the world map would be next, after which `DemoLoop` quits to
//! DOS. A level lost starts again until no Keens are left.
//!
//! The code goes into what sets up a new game after "Game Over!", which such
//! a run doesn't need. No word DOS relocates is touched, nor what QuickSave
//! writes (`tests::release_as_shipped`).

use super::{Files, LevelDifficulty, Patch, Stack};
use crate::catalog::Game;
use crate::detect::sha256_hex;
use crate::recipe::Recipe;

/// The levels the program has names for (`ck_levelNames`), the world map
/// aside; the maps after them are leftovers.
const LEVELS: std::ops::RangeInclusive<u8> = 1..=25;

/// The SHA-256 of v1.4's load image.
const IMAGE: &str = "b35ada7a7086d7a47a979cb27c0a2ade551e3b8f49faf2a2a1edc939c651ffb6";

/// The code segment of `KD_GAME.C` in the load image; the places in
/// `CK_GameLoop` below are offsets into it.
const SEGMENT: usize = 0xB820;
/// Loads `ck_gameState.currentLevel` and plays it.
const LOAD_LEVEL: usize = 0x1153;
/// After Atroxus' talk at the end of level 15: the jump to [`LOAD_LEVEL`],
/// for level 17.
const ATROXUS: usize = 0x130A;
/// `CK_SubmitHighScore`, and the return.
const HIGH_SCORES: usize = 0x13B8;
/// With Keens left: the jump to [`LOAD_LEVEL`].
const KEENS_LEFT: usize = 0x13DE;
/// After "Game Over!": `numLives = 5` and the rest of a new game, up to the
/// jump to [`LOAD_LEVEL`].
const GAME_OVER: usize = 0x143B;

/// Data: `ck_gameState.currentLevel`.
const CURRENT_LEVEL: u16 = 0x9C50;
/// `DemoLoop`: the value in `restartgame = D_Normal`, for a level asked for.
const DIFFICULTY: usize = 0xCCE0 + 0x312;

/// Whether `image` is the load image of the version known.
pub(super) fn identify(image: &[u8]) -> bool {
    sha256_hex(image) == IMAGE
}

/// A level started this way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    difficulty: LevelDifficulty,
}

impl Entry {
    /// For the program `recipe` runs from `stack`; `None` where it isn't the
    /// version known.
    pub(super) fn new(
        game: &Game,
        recipe: &Recipe,
        stack: &Stack,
        identify: &dyn Fn(&[u8]) -> bool,
    ) -> Option<Entry> {
        if !matches!(recipe, Recipe::Program { .. }) {
            return None;
        }
        let dirs = stack.dirs();
        let (image, _) = super::program(game, recipe, &Files(&dirs))?;
        identify(&image).then_some(Entry {
            difficulty: LevelDifficulty::Normal,
        })
    }

    pub(super) fn levels() -> Vec<u8> {
        LEVELS.collect()
    }

    /// The same on the difficulty picked; Normal if none is.
    pub(super) fn picked(difficulty: Option<LevelDifficulty>) -> Entry {
        Entry {
            difficulty: difficulty.unwrap_or(LevelDifficulty::Normal),
        }
    }

    pub(super) fn patch(&self) -> Patch {
        let [c0, c1] = CURRENT_LEVEL.to_le_bytes();
        let next = GAME_OVER + 3;
        let mut game_over = jump(GAME_OVER, HIGH_SCORES);
        // cmp [currentLevel], 0; je over the jump
        game_over.extend([0x83, 0x3E, c0, c1, 0, 0x74, 3]);
        game_over.extend(jump(next + 7, LOAD_LEVEL));
        game_over.extend(jump(next + 10, HIGH_SCORES));
        let difficulty = match self.difficulty {
            LevelDifficulty::Easy => 1,
            LevelDifficulty::Normal => 2,
            LevelDifficulty::Hard => 3,
        };
        Patch {
            writes: vec![
                (SEGMENT + ATROXUS, jump(ATROXUS, HIGH_SCORES)),
                (SEGMENT + KEENS_LEFT, jump(KEENS_LEFT, next)),
                (SEGMENT + GAME_OVER, game_over),
                (DIFFICULTY, vec![difficulty]),
            ],
            version: None,
            note: "One level on its own, then the high scores and back to DOS",
        }
    }
}

/// `jmp to`, at `at`, both in one segment.
fn jump(at: usize, to: usize) -> Vec<u8> {
    let [a, b] = (to as u16).wrapping_sub(at as u16 + 3).to_le_bytes();
    vec![0xE9, a, b]
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Read;
    use std::path::Path;

    use super::super::{LevelStart, Run, Start, any_level, apply, atroxian_with};
    use super::*;
    use crate::source::testutil::write_folder;
    use crate::{catalog, patchfile, quicksave};

    fn keen4() -> &'static Game {
        catalog::game("keen4").unwrap()
    }

    fn recipe() -> Recipe {
        Recipe::Program {
            program: "arealm.exe".into(),
            args: Vec::new(),
        }
    }

    fn stack(dir: &Path) -> Stack<'_> {
        Stack {
            own: dir,
            base: None,
            install: None,
            own_files: true,
        }
    }

    fn start(level: u8, difficulty: Option<LevelDifficulty>) -> Start {
        Start::Level(LevelStart {
            level,
            difficulty,
            pogo: false,
            part: None,
        })
    }

    fn run(dir: &Path, recipe: &Recipe, known: bool) -> Option<Run> {
        atroxian_with(keen4(), recipe, &stack(dir), &|_| known)
    }

    #[test]
    fn the_level_follows_the_command_and_the_difficulty_is_written() {
        let tmp = tempfile::tempdir().unwrap();
        // An unpacked executable with nothing in it but its size.
        let mut exe = vec![0u8; 0x20 + 0xD100];
        exe[..2].copy_from_slice(b"MZ");
        exe[8] = 2;
        write_folder(tmp.path(), &[("AREALM.EXE", &exe), ("KEEN4E.EXE", &exe)]);
        assert_eq!(run(tmp.path(), &recipe(), false), None);
        assert_eq!(run(tmp.path(), &Recipe::Episode, true), None);
        let run = run(tmp.path(), &recipe(), true).unwrap();
        assert_eq!(run.shown.levels, (1..=25).collect::<Vec<u8>>());
        let args = |level| run.args(start(level, Some(LevelDifficulty::Hard)));
        assert_eq!(args(25), Some(vec!["/TEDLEVEL".into(), "25".into()]));
        assert_eq!((args(0), args(26)), (None, None));
        assert_eq!(run.args(Start::World), None);

        for (picked, value) in [
            (Some(LevelDifficulty::Easy), 1),
            (None, 2),
            (Some(LevelDifficulty::Hard), 3),
        ] {
            let run = run.clone().picked(start(3, picked));
            apply(keen4(), &recipe(), tmp.path(), &run).unwrap();
            let exe = fs::read(tmp.path().join("AREALM.EXE")).unwrap();
            let at = |offset: usize, len: usize| &exe[0x20 + offset..0x20 + offset + len];
            assert_eq!(at(0xCFF2, 1), [value]);
            assert_eq!(at(0xCB2A, 3), [0xE9, 0xAB, 0x00]); // jmp 13B8h
            assert_eq!(at(0xCBFE, 3), [0xE9, 0x5D, 0x00]); // jmp 143Eh
            assert_eq!(
                at(0xCC5B, 16),
                [
                    0xE9, 0x7A, 0xFF, // jmp 13B8h
                    0x83, 0x3E, 0x50, 0x9C, 0, // cmp [9C50h], 0
                    0x74, 3, // je 1448h
                    0xE9, 0x0B, 0xFD, // jmp 1153h
                    0xE9, 0x6D, 0xFF, // jmp 13B8h
                ]
            );
        }
    }

    /// The code is where the constants say, no write touches a word DOS
    /// relocates, and QuickSave writes elsewhere.
    #[test]
    #[ignore = "needs the index's cached downloads"]
    fn release_as_shipped() {
        let zip = Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../.local/mods/index-cache/b806be54748e8719b4e81ec34e4118dd5215659445cc5170cbeff5690300d5c0.zip",
        );
        let mut zip = zip::ZipArchive::new(fs::File::open(zip).unwrap()).unwrap();
        let name = zip
            .file_names()
            .map(|n| n.unwrap().into_owned())
            .find(|n| n.ends_with("AREALM.EXE"));
        let name = name.unwrap();
        let mut exe = Vec::new();
        zip.by_name(&name).unwrap().read_to_end(&mut exe).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("AREALM.EXE");
        fs::write(&path, &exe).unwrap();
        let image = patchfile::image(&path).unwrap();
        assert!(identify(&image));

        let code = |at: usize, bytes: &[u8]| {
            assert_eq!(&image[at..at + bytes.len()], bytes, "{at:04X}");
        };
        let [c0, c1] = CURRENT_LEVEL.to_le_bytes();
        for at in [ATROXUS, KEENS_LEFT, GAME_OVER + 0x2A] {
            code(SEGMENT + at, &jump(at, LOAD_LEVEL));
        }
        // currentLevel = 17
        code(SEGMENT + ATROXUS - 6, &[0xC7, 0x06, c0, c1, 17, 0]);
        // cmp [numLives], 0; jl over the jump
        code(SEGMENT + KEENS_LEFT - 3, &[0, 0x7C, 3]);
        // mov [numLives], 5
        code(SEGMENT + GAME_OVER, &[0xC7, 0x06, 0x52, 0x9C, 5, 0]);
        // push [hyperstarCount], and the score
        code(SEGMENT + HIGH_SCORES, &[0xFF, 0x36, 0x7C, 0x9C, 0xFF, 0x36]);
        // mov [restartgame], 2
        code(DIFFICULTY - 4, &[0xC7, 0x06, 0x42, 0x62, 2, 0]);

        let word = |at: usize| usize::from(u16::from_le_bytes([exe[at], exe[at + 1]]));
        let relocs: Vec<usize> = (0..word(6))
            .map(|i| word(0x18) + i * 4)
            .map(|at| word(at + 2) * 16 + word(at))
            .collect();
        assert!(relocs.len() > 100);
        let run = any_level(keen4(), &recipe(), &stack(tmp.path())).unwrap();
        let run = run.picked(start(3, Some(LevelDifficulty::Hard)));
        let writes = Entry::picked(Some(LevelDifficulty::Hard)).patch().writes;
        for (at, bytes) in &writes {
            let hit = relocs.iter().any(|&w| w + 1 >= *at && w < at + bytes.len());
            assert!(!hit, "{at:04X} is relocated");
        }

        quicksave::apply(keen4(), &recipe(), tmp.path()).unwrap();
        let saves = patchfile::image(&path).unwrap();
        assert_ne!(saves, image);
        for (at, bytes) in &writes {
            let range = *at..at + bytes.len();
            assert_eq!(saves[range.clone()], image[range], "{at:04X}");
        }
        apply(keen4(), &recipe(), tmp.path(), &run).unwrap();
        let both = patchfile::image(&path).unwrap();
        for (at, bytes) in &writes {
            assert_eq!(&both[*at..at + bytes.len()], &bytes[..], "{at:04X}");
        }
    }
}
