//! Any one level of a source mod with a program of its own, started on its
//! own. The launch's disposable copy gets a few writes so that the level
//! starts and leads to the high scores and back to DOS (in Return to the
//! Shadowlands, to the title) instead of the world map.
//!
//! The addresses come from the mods' published sources, which rebuild byte
//! for byte; every version needs its own. No word DOS relocates is touched,
//! nor what QuickSave writes (`tests::as_shipped`).

use std::fmt;

use super::galaxy::{self, EXIT};
use super::{Files, LevelDifficulty, LevelStart, Patch, Stack};
use crate::catalog::Game;
use crate::detect::sha256_hex;
use crate::recipe::Recipe;

/// Offsets into the load image, and their bytes.
type Writes = Vec<(usize, Vec<u8>)>;

/// One version of a source mod.
pub(super) struct SourceMod {
    name: &'static str,
    /// The SHA-256 of its load image, unpacked.
    image: &'static str,
    /// The levels it can play, the world map aside.
    levels: std::ops::RangeInclusive<u8>,
    /// Its maps that are no levels, where they aren't those of its game.
    scenes: Option<&'static [u8]>,
    command: Command,
    /// What starts and ends `level` as asked.
    writes: fn(level: u8, difficulty: LevelDifficulty) -> Writes,
}

impl PartialEq for SourceMod {
    fn eq(&self, other: &Self) -> bool {
        self.image == other.image
    }
}

impl Eq for SourceMod {}

/// By its name: what `Run::fingerprint` keeps has to stay the same from one
/// start of the app to the next, and the address of `writes` doesn't.
impl fmt::Debug for SourceMod {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.name)
    }
}

/// What the program reads from its command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    /// `/TEDLEVEL n` and a difficulty, as Keen 4-6.
    LevelAndDifficulty,
    /// `/TEDLEVEL n`.
    Level,
    Nothing,
}

const MODS: [SourceMod; 3] = [
    SourceMod {
        name: "Atroxian Realm v1.4",
        image: "b35ada7a7086d7a47a979cb27c0a2ade551e3b8f49faf2a2a1edc939c651ffb6",
        // Those it has names for; the maps after them are leftovers.
        levels: 1..=25,
        scenes: None,
        command: Command::Level,
        writes: atroxian_realm,
    },
    SourceMod {
        name: "Return to the Shadowlands v1.8",
        image: "918470ce666658a179ae4454bec71e3c89b5d809d705d7cba98e255be06fd37e",
        // It has no texts for later ones.
        levels: 1..=20,
        scenes: None,
        command: Command::LevelAndDifficulty,
        writes: |_, _| shadowlands(),
    },
    SourceMod {
        name: "Keen Dreams Gold Edition of 2026-05-31",
        image: "22ecc99e09dc5d77f2f5b89a34037b1e99ab5d69310388fa54f4ae69f822242a",
        // 23 on are those of the night mode, 47 the title.
        levels: 1..=46,
        // 19, Keen 4's high scores, is Castle Tuberia.
        scenes: Some(&[47]),
        command: Command::Nothing,
        writes: dreams_gold,
    },
];

/// Atroxian Realm goes on to the world map after the level, and always plays
/// on Normal. Its `CK_GameLoop` (`KD_GAME.C`) now leads to the high scores
/// and returns where the world map would be next, after which `DemoLoop`
/// quits to DOS. A level lost starts again until no Keens are left. The code
/// goes into what sets up a new game after "Game Over!".
fn atroxian_realm(_: u8, difficulty: LevelDifficulty) -> Writes {
    const SEGMENT: usize = 0xB820;
    /// Loads `ck_gameState.currentLevel` and plays it.
    const LOAD_LEVEL: usize = 0x1153;
    /// After Atroxus' talk at the end of level 15: the jump there, for 17.
    const ATROXUS: usize = 0x130A;
    /// `CK_SubmitHighScore`, and the return.
    const HIGH_SCORES: usize = 0x13B8;
    /// With Keens left: the jump to `LOAD_LEVEL`.
    const KEENS_LEFT: usize = 0x13DE;
    /// After "Game Over!": `numLives = 5` and so on, up to the jump there.
    const GAME_OVER: usize = 0x143B;
    const NEXT: usize = GAME_OVER + 3;
    /// `DemoLoop`: the value in `restartgame = D_Normal`.
    const DIFFICULTY: usize = 0xCCE0 + 0x312;

    let mut game_over = jump(GAME_OVER, HIGH_SCORES);
    // cmp [currentLevel], 0; je over the jump
    game_over.extend([0x83, 0x3E, 0x50, 0x9C, 0, 0x74, 3]);
    game_over.extend(jump(NEXT + 7, LOAD_LEVEL));
    game_over.extend(jump(NEXT + 10, HIGH_SCORES));
    vec![
        (SEGMENT + ATROXUS, jump(ATROXUS, HIGH_SCORES)),
        (SEGMENT + KEENS_LEFT, jump(KEENS_LEFT, NEXT)),
        (SEGMENT + GAME_OVER, game_over),
        (DIFFICULTY, vec![value(difficulty)]),
    ]
}

/// Return to the Shadowlands is built on Keen 4's code, so it ends a level
/// like Keen 4 does here (`galaxy`), and as there a level lost costs no Keen.
fn shadowlands() -> Writes {
    let ending = galaxy::Ending {
        game_loop: 0x5F50 + 0xDB1,
        check_score: 0x5F50 + 0xEBB,
        demo_loop: 0x3D30 + 0x420,
        tedlevel: 0x6BC0,
        playstate: 0x8F9A,
    };
    let exit = (0x3D30 + 0x31F, EXIT.to_vec());
    let ends = ending.writes().map(|(at, bytes, _)| (at, bytes));
    std::iter::once(exit).chain(ends).collect()
}

/// The Gold Edition reads no level from its command. `DemoLoop`
/// (`KDG_DEMO.C`) finds a new game asked for, which skips the title, and gets
/// the level's number after `NewGame`; when the game is over, it returns to
/// `main`, which quits. In `GameLoop` (`KDG_PLAY.C`), a level done leads to
/// the high scores, and "Exit to the Land of Tuberia" after a lost one ends
/// the game. The two waits for a key at the start go too.
fn dreams_gold(level: u8, difficulty: LevelDifficulty) -> Writes {
    const MAIN: usize = 0x4F00;
    const DEMO: usize = 0x6030;
    const PLAY: usize = 0x75E0;
    const USER: usize = 0x1CAA0;

    let mut enter = vec![0xC6, 0x06, 0x3B, 0x92, level]; // [gamestate.mapon]
    // greenball, as the menu sets it on Easy
    let green = u8::from(difficulty == LevelDifficulty::Easy);
    enter.extend([0xC7, 0x06, 0xBA, 0x71, green, 0]);
    enter.extend(jump(0x1502 + enter.len(), 0x15A6));
    vec![
        // InitGame: past the wait for Enter
        (MAIN + 0xFB7, vec![0xEB, 0x12]),
        // Quit(NULL) in place of "Demo loop exited???"
        (MAIN + 0x1126, vec![0, 0]),
        // restartgame = gd_Continue
        (DEMO + 0x10AF, vec![value(difficulty)]),
        (DEMO + 0x1502, enter),
        // After GameLoop: the return
        (DEMO + 0x15AB, jump(0x15AB, 0x15AE)),
        // HandleDeath: gamestate.lives = -1 in place of mapon = 0
        (PLAY + 0x374F, vec![0xC6, 0x06, 0x3C, 0x92, 0xFF]),
        // A level done: to `done`
        (PLAY + 0x3A43, jump(0x3A43, 0x3C6A)),
        // Past what turns the night mode off, which the settings keep
        (PLAY + 0x3D1A, jump(0x3D1A, 0x3D72)),
        // US_FinishTextScreen: past the wait for a key
        (USER + 0xB93, vec![0xEB]),
    ]
}

/// As the games number them.
fn value(difficulty: LevelDifficulty) -> u8 {
    match difficulty {
        LevelDifficulty::Easy => 1,
        LevelDifficulty::Normal => 2,
        LevelDifficulty::Hard => 3,
    }
}

/// `jmp to`, at `at`, both in one segment.
fn jump(at: usize, to: usize) -> Vec<u8> {
    let [a, b] = (to as u16).wrapping_sub(at as u16 + 3).to_le_bytes();
    vec![0xE9, a, b]
}

/// The mod whose load image `image` is.
pub(super) fn identify(image: &[u8]) -> Option<&'static SourceMod> {
    let hash = sha256_hex(image);
    MODS.iter().find(|m| m.image == hash)
}

/// [`super::own_scenes`]
pub(super) fn own_scenes(image: &[u8]) -> Option<&'static [u8]> {
    identify(image)?.scenes
}

/// A level started this way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    program: &'static SourceMod,
    level: u8,
    difficulty: LevelDifficulty,
}

impl Entry {
    /// For the program `recipe` runs from `stack`; `None` where it isn't one
    /// known.
    pub(super) fn new(
        game: &Game,
        recipe: &Recipe,
        stack: &Stack,
        identify: &dyn Fn(&[u8]) -> Option<&'static SourceMod>,
    ) -> Option<Entry> {
        if !matches!(recipe, Recipe::Program { .. }) {
            return None;
        }
        let dirs = stack.dirs();
        let (image, _) = super::program(game, recipe, &Files(&dirs))?;
        let program = identify(&image)?;
        Some(Entry {
            program,
            level: *program.levels.start(),
            difficulty: LevelDifficulty::Normal,
        })
    }

    pub(super) fn levels(&self) -> Vec<u8> {
        self.program.levels.clone().collect()
    }

    /// The same for the level picked; Normal if no difficulty is.
    pub(super) fn picked(&self, start: &LevelStart) -> Entry {
        Entry {
            level: start.level,
            difficulty: start.difficulty.unwrap_or(LevelDifficulty::Normal),
            ..self.clone()
        }
    }

    /// What follows the command.
    pub(super) fn args(&self) -> Vec<String> {
        let mut args = super::ted_level(self.level, self.difficulty);
        args.truncate(match self.program.command {
            Command::LevelAndDifficulty => 3,
            Command::Level => 2,
            Command::Nothing => 0,
        });
        args
    }

    pub(super) fn patch(&self) -> Patch {
        Patch {
            writes: (self.program.writes)(self.level, self.difficulty),
            version: None,
            note: "One level on its own, then the high scores",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Read;
    use std::path::Path;

    use super::super::{Run, Start, any_level, apply, source_mod_with};
    use super::*;
    use crate::source::testutil::write_folder;
    use crate::{catalog, patchfile, quicksave};

    fn keen4() -> &'static Game {
        catalog::game("keen4").unwrap()
    }

    fn recipe(program: &str) -> Recipe {
        Recipe::Program {
            program: program.into(),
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

    /// An unpacked executable with nothing in it but its size.
    fn folder() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let mut exe = vec![0u8; 0x20 + 0x1E000];
        exe[..2].copy_from_slice(b"MZ");
        exe[8] = 2;
        write_folder(tmp.path(), &[("MOD.EXE", &exe), ("KEEN4E.EXE", &exe)]);
        tmp
    }

    fn run(dir: &Path, recipe: &Recipe, known: Option<&'static SourceMod>) -> Option<Run> {
        source_mod_with(keen4(), recipe, &stack(dir), &|_| known)
    }

    fn known(name: &str) -> &'static SourceMod {
        MODS.iter().find(|m| m.name.starts_with(name)).unwrap()
    }

    #[test]
    fn only_a_known_program_of_the_mods_own() {
        let tmp = folder();
        let atroxian = Some(known("Atroxian"));
        assert_eq!(run(tmp.path(), &recipe("mod.exe"), None), None);
        assert_eq!(run(tmp.path(), &Recipe::Episode, atroxian), None);
        assert!(run(tmp.path(), &recipe("mod.exe"), atroxian).is_some());
    }

    #[test]
    fn the_command_has_what_the_program_reads() {
        let tmp = folder();
        for (name, last, args) in [
            ("Atroxian", 25, &["/TEDLEVEL", "3"][..]),
            ("Return", 20, &["/TEDLEVEL", "3", "hard"]),
            ("Keen Dreams", 46, &[]),
        ] {
            let run = run(tmp.path(), &recipe("mod.exe"), Some(known(name))).unwrap();
            assert_eq!(run.shown.levels, (1..=last).collect::<Vec<u8>>());
            let hard = Some(LevelDifficulty::Hard);
            let expected = args.iter().map(ToString::to_string).collect();
            assert_eq!(run.args(start(3, hard)), Some(expected), "{name}");
            assert_eq!(run.args(start(0, None)), None);
            let shown = run.fingerprint();
            assert!(
                shown.contains(known(name).name) && !shown.contains("0x"),
                "{shown}"
            );
            assert_eq!(run.args(start(last + 1, None)), None);
            assert_eq!(run.args(Start::World), None);
        }
    }

    /// The bytes at each offset once `picked` is written.
    fn written(name: &str, picked: Start, expected: &[(usize, &[u8])]) {
        let tmp = folder();
        let recipe = recipe("mod.exe");
        let run = run(tmp.path(), &recipe, Some(known(name))).unwrap();
        apply(keen4(), &recipe, tmp.path(), &run.picked(picked)).unwrap();
        let exe = fs::read(tmp.path().join("MOD.EXE")).unwrap();
        for (at, bytes) in expected {
            assert_eq!(&exe[0x20 + at..][..bytes.len()], *bytes, "{at:04X}");
        }
    }

    #[test]
    fn atroxian_realm_ends_after_the_level() {
        for (picked, value) in [
            (Some(LevelDifficulty::Easy), 1),
            (None, 2),
            (Some(LevelDifficulty::Hard), 3),
        ] {
            let expected: [(usize, &[u8]); 4] = [
                (0xCFF2, &[value]),
                (0xCB2A, &[0xE9, 0xAB, 0x00]), // jmp 13B8h
                (0xCBFE, &[0xE9, 0x5D, 0x00]), // jmp 143Eh
                (
                    0xCC5B,
                    &[
                        0xE9, 0x7A, 0xFF, // jmp 13B8h
                        0x83, 0x3E, 0x50, 0x9C, 0, // cmp [9C50h], 0
                        0x74, 3, // je 1448h
                        0xE9, 0x0B, 0xFD, // jmp 1153h
                        0xE9, 0x6D, 0xFF, // jmp 13B8h
                    ],
                ),
            ];
            written("Atroxian", start(3, picked), &expected);
        }
    }

    #[test]
    fn dreams_gold_gets_level_and_difficulty_written() {
        for (picked, value, green) in [(Some(LevelDifficulty::Easy), 1, 1), (None, 2, 0)] {
            let expected: [(usize, &[u8]); 3] = [
                (0x70DF, &[value]),
                (
                    0x7532,
                    &[
                        0xC6, 0x06, 0x3B, 0x92, 30, // mov [mapon], 30
                        0xC7, 0x06, 0xBA, 0x71, green, 0, // mov [greenball]
                        0xE9, 0x96, 0x00, // jmp 15A6h
                    ],
                ),
                (0xB023, &[0xE9, 0x24, 0x02]), // jmp 3C6Ah
            ];
            written("Keen Dreams", start(30, picked), &expected);
        }
    }

    /// Of each mod: the archive, the program, and code around the places
    /// written, as it is before.
    type Shipped = (
        &'static str,
        &'static str,
        &'static str,
        &'static [(usize, &'static [u8])],
    );
    const SHIPPED: [Shipped; 3] = [
        (
            "Atroxian",
            "b806be54748e8719b4e81ec34e4118dd5215659445cc5170cbeff5690300d5c0",
            "AREALM.EXE",
            &[
                // currentLevel = 17; jmp LOAD_LEVEL
                (0xCB24, &[0xC7, 6, 0x50, 0x9C, 17, 0, 0xE9, 0x46, 0xFE]),
                // push [hyperstarCount], and the score
                (0xCBD8, &[0xFF, 0x36, 0x7C, 0x9C, 0xFF, 0x36]),
                // cmp [numLives], 0; jl; jmp LOAD_LEVEL
                (0xCBFA, &[0x9C, 0, 0x7C, 3, 0xE9, 0x72, 0xFD]),
                // mov [numLives], 5 ... jmp LOAD_LEVEL
                (0xCC5B, &[0xC7, 0x06, 0x52, 0x9C, 5, 0]),
                (0xCC85, &[0xE9, 0xEB, 0xFC]),
                // mov [restartgame], 2
                (0xCFEE, &[0xC7, 0x06, 0x42, 0x62, 2, 0]),
            ],
        ),
        (
            "Return",
            "b09318ee02e4a3200005a6f67ad95f3f8fd498e681aaf7ea5bff3829b0d9bb8b",
            "RTTS.EXE",
            &[
                // TEDDeath: push cs; call ShutdownId; execlp
                (0x404B, &[0x0E, 0xE8, 0x61, 0xFD, 0x33, 0xC0, 0x50, 0xB8]),
                // call TEDDeath; xor di, di; mov [playstate], 0
                (
                    0x4150,
                    &[
                        0x0E, 0xE8, 0xF7, 0xFE, 0x33, 0xFF, 0xC7, 6, 0x9A, 0x8F, 0, 0,
                    ],
                ),
                // cmp [playstate], ex_died; jne; jmp; jmp; call TEDDeath
                (0x6CF5, &[0x83, 0x3E, 0x9A, 0x8F, 1, 0x75, 5]),
                (0x6D01, &[0x9A, 0x1B, 0x03, 0xD3, 0x03]),
                // GameOver, then check_score
                (0x6E07, &[0x0E, 0xE8, 0xD1, 0xF1, 0xFF, 0x36]),
            ],
        ),
        (
            "Keen Dreams",
            "349d430301a975905ca3ec4af9bd35a38ec5c0fc7b0c0581bc1a6edcfdf2399e",
            "KDGOLD.EXE",
            &[
                // while ((bioskey(0) >> 8) != sc_Return)
                (0x5EB7, &[0x33, 0xC0, 0x50, 0x9A]),
                (0x5EC6, &[0x3D, 0x1C, 0, 0x75, 0xEC]),
                // Quit("Demo loop exited???")
                (0x6025, &[0xB8, 0x03, 0x04, 0x50, 0x0E, 0xE8]),
                // mov [restartgame], 0
                (0x70DB, &[0xC7, 0x06, 0xD0, 0x62, 0, 0]),
                // NewGame; cmp [loadedgame], 0; jne; jmp 15A6h
                (0x752E, &[0x0E, 0xE8, 0xE4, 0xEB, 0x83, 0x3E, 0x40, 0xE7]),
                (0x7539, &[0xE9, 0x9A, 0]),
                // GameLoop; jmp back; mov sp, bp; pop bp; retf
                (
                    0x75D6,
                    &[
                        0x9A, 0xD5, 0x37, 0x5E, 0x07, 0xE9, 0x38, 0xFF, 0x8B, 0xE5, 0x5D, 0xCB,
                    ],
                ),
                // mov [mapon], 0
                (0xAD2F, &[0xC6, 0x06, 0x3B, 0x92, 0]),
                // jne; jmp for the world map; cmp [gamestate.mapon], 23
                (0xB01E, &[0x75, 3, 0xE9, 3, 1, 0x80, 0x3E, 0x3B, 0x92, 0x17]),
                // done: cmp [mapon], 23
                (0xB24A, &[0x83, 0x3E, 0xBE, 0xAF, 0x17]),
                // cmp [enternightmodecode], 0; je
                (0xB2FA, &[0x83, 0x3E, 0x3E, 0xE7, 0, 0x74, 0x23]),
                // cmp [storedemo], 0, after it
                (0xB352, &[0x83, 0x3E, 0x92, 0x5B, 0]),
                // cmp [tedlevel], 0; jne past the wait
                (0x1D62E, &[0x83, 0x3E, 0x2E, 0x72, 0, 0x75, 10]),
            ],
        ),
    ];

    /// The code is where the writes expect it, none touches a word DOS
    /// relocates, and QuickSave writes elsewhere.
    ///
    /// `cargo test --lib new_levels::source_mods -- --ignored`
    #[test]
    #[ignore = "needs the index's cached downloads"]
    fn as_shipped() {
        assert_eq!(SHIPPED.len(), MODS.len());
        for (name, archive, program, code) in SHIPPED {
            let zip = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../.local/mods/index-cache/{archive}.zip"));
            let mut zip = zip::ZipArchive::new(fs::File::open(zip).unwrap()).unwrap();
            let entry = zip
                .file_names()
                .map(|n| n.unwrap().into_owned())
                .find(|n| n.to_ascii_uppercase().ends_with(program))
                .unwrap();
            let mut exe = Vec::new();
            zip.by_name(&entry).unwrap().read_to_end(&mut exe).unwrap();
            let tmp = tempfile::tempdir().unwrap();
            let path = tmp.path().join(program);
            fs::write(&path, &exe).unwrap();
            let image = patchfile::image(&path).unwrap();
            assert_eq!(identify(&image), Some(known(name)));
            let gold = name == "Keen Dreams";
            assert_eq!(own_scenes(&image), gold.then_some(&[47][..]));
            for (at, bytes) in code {
                assert_eq!(&image[*at..][..bytes.len()], *bytes, "{name}: {at:04X}");
            }

            let exe = keen_graphics::unpack_exe(&exe).unwrap();
            let word = |at: usize| usize::from(u16::from_le_bytes([exe[at], exe[at + 1]]));
            let relocs: Vec<usize> = (0..word(6))
                .map(|i| word(0x18) + i * 4)
                .map(|at| word(at + 2) * 16 + word(at))
                .collect();
            assert!(relocs.len() > 100);
            let recipe = recipe(program);
            let run = any_level(keen4(), &recipe, &stack(tmp.path())).unwrap();
            let run = run.picked(start(3, Some(LevelDifficulty::Easy)));
            let writes = (known(name).writes)(3, LevelDifficulty::Easy);
            for (at, bytes) in &writes {
                let hit = relocs.iter().any(|&w| w + 1 >= *at && w < at + bytes.len());
                assert!(!hit, "{name}: {at:04X} is relocated");
            }

            quicksave::apply(keen4(), &recipe, tmp.path()).unwrap();
            let saves = patchfile::image(&path).unwrap();
            assert_ne!(saves, image);
            for (at, bytes) in &writes {
                let range = *at..at + bytes.len();
                assert_eq!(saves[range.clone()], image[range], "{name}: {at:04X}");
            }
            apply(keen4(), &recipe, tmp.path(), &run).unwrap();
            let both = patchfile::image(&path).unwrap();
            for (at, bytes) in &writes {
                assert_eq!(&both[*at..][..bytes.len()], &bytes[..], "{name}: {at:04X}");
            }
        }
    }
}
