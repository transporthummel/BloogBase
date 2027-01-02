//! Any one level of a source mod with a program of its own, started on its
//! own. The launch's disposable copy gets a few writes so that the level
//! starts and leads to the high scores and back to DOS (in Return to the
//! Shadowlands, to the title) instead of the world map. Foray in the Forest's
//! menu is passed by.
//!
//! The addresses come from the mods' published sources, which rebuild byte
//! for byte, or from the symbols in their programs; every version needs its
//! own. No word DOS relocates is touched,
//! nor what QuickSave writes (`tests::as_shipped`).

use std::path::Path;
use std::{fmt, fs};

use super::galaxy::{self, EXIT};
use super::{Files, LevelDifficulty, LevelStart, Patch, Stack};
use crate::catalog::Game;
use crate::detect::sha256_hex;
use crate::patchfile;
use crate::recipe::{self, Recipe};

/// Offsets into the load image, and their bytes.
type Writes = Vec<(usize, Vec<u8>)>;

/// One version of a source mod.
pub(super) struct SourceMod {
    name: &'static str,
    /// The SHA-256 of the load images it is, unpacked: builds with the code
    /// at the same addresses.
    images: &'static [&'static str],
    /// The mod starts with a menu of its own, which starts one of several.
    menu: Option<Menu>,
    /// The levels it can play, the world map aside.
    levels: std::ops::RangeInclusive<u8>,
    /// Its maps that are no levels, where they aren't those of its game.
    scenes: Option<&'static [u8]>,
    /// The tables that say what is in its levels ("What's inside"): a game's
    /// or its own.
    things: Option<&'static str>,
    command: Command,
    /// What starts and ends `level` as asked.
    writes: fn(level: u8, difficulty: LevelDifficulty) -> Writes,
}

/// A menu that keeps the player's last choice, a word, in a file in `state/`.
#[derive(Debug)]
struct Menu {
    file: &'static str,
    /// What it starts for which choice, the usual one first.
    programs: &'static [(u8, &'static str)],
}

impl PartialEq for SourceMod {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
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
    /// `NOWAIT`, which skips the waits for a key.
    NoWait,
    Nothing,
}

const MODS: [SourceMod; 7] = [
    SourceMod {
        name: "Atroxian Realm v1.4",
        images: &["b35ada7a7086d7a47a979cb27c0a2ade551e3b8f49faf2a2a1edc939c651ffb6"],
        menu: None,
        // Those it has names for; the maps after them are leftovers.
        levels: 1..=25,
        scenes: None,
        things: Some("atroxian"),
        command: Command::Level,
        writes: atroxian_realm,
    },
    SourceMod {
        name: "Return to the Shadowlands v1.8",
        images: &["918470ce666658a179ae4454bec71e3c89b5d809d705d7cba98e255be06fd37e"],
        menu: None,
        // It has no texts for later ones.
        levels: 1..=20,
        scenes: None,
        things: Some("shadowlands"),
        command: Command::LevelAndDifficulty,
        writes: |_, _| shadowlands(),
    },
    SourceMod {
        name: "Keen Dreams Gold Edition of 2026-05-31",
        images: &["22ecc99e09dc5d77f2f5b89a34037b1e99ab5d69310388fa54f4ae69f822242a"],
        menu: None,
        // 23 on are those of the night mode, 47 the title.
        levels: 1..=46,
        // 19, Keen 4's high scores, is Castle Tuberia.
        scenes: Some(&[47]),
        things: Some("gold"),
        command: Command::Nothing,
        writes: |level, difficulty| dreams_gold(&GOLD_2026, level, difficulty),
    },
    SourceMod {
        name: "Keen Dreams Gold Edition of 2027-01-02",
        images: &["89e0b923a41fe728a06fe020cd752ffa6476c7d53391ecb0be7cda4b08e2ab8e"],
        menu: None,
        // 23 on are those of the night mode, 47 the title.
        levels: 1..=46,
        // 19, Keen 4's high scores, is Castle Tuberia.
        scenes: Some(&[47]),
        things: Some("gold-2027"),
        command: Command::Nothing,
        writes: |level, difficulty| dreams_gold(&GOLD_2027, level, difficulty),
    },
    SourceMod {
        name: "Foray in the Forest v2.0 and v2.0a",
        images: &[
            // v2.0a, with Xky's Keen and the classic one, then v2.0
            "1588e1c51ea4bcafb4559ce03f4426ca016b10b6062bd1495dfa0dd64e3f22d8",
            "0068c3a408842e811343d3cffe81730bb4a5beed872b81e21c2b533a6069f380",
            "b944f8849c67e7328695c0e5bb6ab38e0a089f4c4ed74a8fd014feee2a0b34aa",
            "ddb0343562516b9fac2379a98732410c1b563940b130c78743a8b64cf7942bf6",
        ],
        menu: Some(Menu {
            file: "LAUNCHER.CFG",
            programs: &[(3, "FITF-X.EXE"), (2, "FITF-C.EXE")],
        }),
        // Those from 30 and 60 on are Easy's and Hard's of the same levels,
        // which the game takes by itself.
        levels: 1..=26,
        // 19, Keen 4's high scores, is the Slugidarium.
        scenes: Some(&[21]),
        things: Some("foray"),
        command: Command::NoWait,
        writes: foray,
    },
    SourceMod {
        name: "DarkAle's New Keen 5 Levelpack v1.1",
        images: &["a653d3ad8779401f35c8d564675af5ce2db87e58eda26175423fa4a96e7cbe08"],
        menu: None,
        levels: 1..=15,
        scenes: None,
        // It puts the same in its levels as Keen 5, value by value.
        things: Some("keen5"),
        command: Command::LevelAndDifficulty,
        writes: |_, _| darkale(),
    },
    SourceMod {
        name: "Operation Station Infiltration v1.4",
        images: &["bc25675f11bc49444c90fb0c354589630035506fedbf6c699015388b8d412fd4"],
        menu: None,
        levels: 1..=19,
        // 15, Keen 5's high scores, is Sec Ops 2.
        scenes: Some(&[19]),
        things: Some("infiltration"),
        command: Command::Level,
        writes: station_infiltration,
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
    like_a_game(0x3D30 + 0x31F, &ending)
}

/// DarkAle's levelpack is Keen 5 v1.4's source, rebuilt: it ends a level like
/// Keen 5 does here (`galaxy`).
fn darkale() -> Writes {
    let ending = galaxy::Ending {
        game_loop: 0x5D60 + 0xE34,
        check_score: 0x5D60 + 0xF41,
        demo_loop: 0x3920 + 0x41A,
        tedlevel: 0x6FD2,
        playstate: 0x6F66,
    };
    like_a_game(0x3920 + 0x323, &ending)
}

/// What `galaxy` writes into a release: `exit` as in [`galaxy::Release`].
fn like_a_game(exit: usize, ending: &galaxy::Ending) -> Writes {
    let ends = ending.writes().map(|(at, bytes, _)| (at, bytes));
    std::iter::once((exit, EXIT.to_vec())).chain(ends).collect()
}

/// Operation Station Infiltration goes on to the world map after the level,
/// and always plays on Normal. Its `CK_GameLoop` now enters the score after a
/// level done, also one with a fuse, and returns; "Exit to Omegamatrix" after
/// a lost one ends the game. As in the mod, "Game Over!" enters no score.
/// `DemoLoop` then shows the high scores and quits to DOS. The addresses come
/// from the symbols in the program, as the source is that of another build.
fn station_infiltration(_: u8, difficulty: LevelDifficulty) -> Writes {
    const GAME: usize = 0xE430;
    const MAIN: usize = 0xFB80;
    /// `CK_SubmitHighScore`, and the return.
    const SUBMIT: usize = 0x16F2;
    /// `CK_DoHighScores` after a game.
    const HIGH_SCORES: usize = 0x350;
    const AFTER: usize = HIGH_SCORES + 5;
    /// `Quit`
    const QUIT: usize = 0x92;

    // mov es:[numLives], -1 in place of es:[currentLevel], 0
    let give_up = vec![0x26, 0xC7, 0x06, 0x52, 0, 0xFF, 0xFF];
    // xor ax, ax; push ax; push cs; call Quit
    let mut quit = vec![0x33, 0xC0, 0x50, 0x0E];
    let [a, b] = (QUIT as u16)
        .wrapping_sub((AFTER + quit.len()) as u16 + 3)
        .to_le_bytes();
    quit.extend([0xE8, a, b]);
    vec![
        // CK_TryAgainMenu: Esc, and the second item
        (GAME + 0x1058, give_up.clone()),
        (GAME + 0x109B, give_up),
        // A level done, and one with a fuse; there are two bytes each
        (GAME + 0x169C, vec![0xEB, (SUBMIT - 0x169E) as u8]),
        (GAME + 0x16E1, vec![0xEB, (SUBMIT - 0x16E3) as u8]),
        // After "Game Over!": past CK_DoHighScores, which follows anyway
        (GAME + 0x172A, vec![0xEB, 3]),
        // restartgame = D_Normal
        (MAIN + 0x2DC, vec![value(difficulty)]),
        // After CK_GameLoop
        (MAIN + 0x2E3, jump(0x2E3, HIGH_SCORES)),
        (MAIN + AFTER, quit),
    ]
}

/// Where the places [`dreams_gold`] writes are in one version of the Gold
/// Edition. Segments are offsets into the load image, the others are in them.
struct Gold {
    play: usize,
    user: usize,
    /// `gamestate.mapon`, which `gamestate.lives` follows, and `greenball`.
    mapon: u16,
    greenball: u16,
    /// `DemoLoop`: `restartgame = gd_Continue`, after `NewGame`, `GameLoop();`
    restart: usize,
    new_game: usize,
    game_loop: usize,
    /// `HandleDeath`: `gamestate.mapon = 0`
    death: usize,
    /// `GameLoop`: a level done, `done`, and the code turning the night mode
    /// off with what follows it
    level_done: usize,
    done: usize,
    night_off: usize,
    after_night_off: usize,
    /// `US_FinishTextScreen`: the jump past the wait for a key
    wait: usize,
}

const GOLD_2026: Gold = Gold {
    play: 0x75E0,
    user: 0x1CAA0,
    mapon: 0x923B,
    greenball: 0x71BA,
    restart: 0x10AB,
    new_game: 0x1502,
    game_loop: 0x15A6,
    death: 0x374F,
    level_done: 0x3A43,
    done: 0x3C6A,
    night_off: 0x3D1A,
    after_night_off: 0x3D72,
    wait: 0xB93,
};

const GOLD_2027: Gold = Gold {
    play: 0x7600,
    user: 0x1CAD0,
    mapon: 0x92B9,
    greenball: 0x7238,
    restart: 0x107A,
    new_game: 0x1522,
    game_loop: 0x15C6,
    death: 0x3734,
    level_done: 0x3A13,
    done: 0x3BBB,
    night_off: 0x3C6B,
    after_night_off: 0x3CC3,
    wait: 0xB97,
};

/// The Gold Edition reads no level from its command. `DemoLoop`
/// (`KDG_DEMO.C`) finds a new game asked for, which skips the title, and gets
/// the level's number after `NewGame`; when the game is over, it returns to
/// `main`, which quits. In `GameLoop` (`KDG_PLAY.C`), a level done leads to
/// the high scores, and "Exit to the Land of Tuberia" after a lost one ends
/// the game. The two waits for a key at the start go too.
fn dreams_gold(at: &Gold, level: u8, difficulty: LevelDifficulty) -> Writes {
    const MAIN: usize = 0x4F00;
    const DEMO: usize = 0x6030;

    // mov byte [at], value
    let set = |at: u16, value: u8| {
        let [a, b] = at.to_le_bytes();
        vec![0xC6, 0x06, a, b, value]
    };
    let mut enter = set(at.mapon, level);
    // greenball, as the menu sets it on Easy
    let green = u8::from(difficulty == LevelDifficulty::Easy);
    let [a, b] = at.greenball.to_le_bytes();
    enter.extend([0xC7, 0x06, a, b, green, 0]);
    enter.extend(jump(at.new_game + enter.len(), at.game_loop));
    // The jump back after GameLoop, and the return after that
    let back = at.game_loop + 5;
    vec![
        // InitGame: past the wait for Enter
        (MAIN + 0xFB7, vec![0xEB, 0x12]),
        // Quit(NULL) in place of "Demo loop exited???"
        (MAIN + 0x1126, vec![0, 0]),
        (DEMO + at.restart + 4, vec![value(difficulty)]),
        (DEMO + at.new_game, enter),
        (DEMO + back, jump(back, back + 3)),
        // gamestate.lives = -1 in place of mapon = 0
        (at.play + at.death, set(at.mapon + 1, 0xFF)),
        // A level done: to `done`
        (at.play + at.level_done, jump(at.level_done, at.done)),
        // Past what turns the night mode off, which the settings keep
        (
            at.play + at.night_off,
            jump(at.night_off, at.after_night_off),
        ),
        (at.user + at.wait, vec![0xEB]),
    ]
}

/// Foray in the Forest has `/TEDLEVEL` only in its developers' builds. As
/// there, `DemoLoop` (`CK_MAIN.C`) begins with the level now, then come the
/// high scores and `Quit(NULL)`. `GameLoop` (`CK_GAME.C`) returns, by way of a
/// new high score, where the world map would be next, and after "Game Over!"
/// in place of the offer to continue there. Two levels lead on to another
/// one: the Temple of Doom, and the Pink Cave by its secret; these end too.
/// The Magic Forest still goes on to the Pink Cave, its second half.
fn foray(level: u8, difficulty: LevelDifficulty) -> Writes {
    const MAIN: usize = 0x15AA0;
    const GAME: usize = 0xEEA0;
    /// `loadLevel`, which loads `gamestate.mapon`.
    const LOAD_LEVEL: usize = 0x14A3;
    /// `if (!gamestate.cheated) CheckHighScore(...)`, and the return.
    const HIGH_SCORES: usize = 0x1839;
    /// After `GameOver()`: `if (CK_ContinueMenu())`.
    const CONTINUE: usize = 0x1754;
    const NEXT: usize = CONTINUE + 3;

    let mut start = vec![0xC7, 0x06, 0x36, 0x75, 0x20, 0x4E]; // [nextextra], 20000
    start.extend([0xC6, 0x06, 0x48, 0x75, level]); // [mapon]
    start.extend([0xC6, 0x06, 0xFA, 0x4B, value(difficulty)]); // [restartgame]
    start.extend(jump(0x376 + start.len(), 0x3D8)); // GameLoop();
    // push 0; push cs; call Quit
    let quit = vec![0x6A, 0, 0x0E, 0xE8, 0x1B, 0xFD];
    let mut next = jump(CONTINUE, HIGH_SCORES);
    // cmp [mapon], 0; je to the jump before it
    next.extend([0x83, 0x3E, 0x48, 0x75, 0, 0x74, 0xF6]);
    next.extend(jump(NEXT + 7, LOAD_LEVEL));
    vec![
        (MAIN + 0x376, start),
        // After ShowHighScores
        (MAIN + 0x3E2, jump(0x3E2, 0x3E7)),
        (MAIN + 0x3E7, quit),
        // The secret's mapon = 23, the temple's mapon = 24
        (GAME + 0x15AB, vec![0]),
        (GAME + 0x15ED, vec![0]),
        // With Keens left
        (GAME + 0x174D, jump(0x174D, NEXT)),
        (GAME + CONTINUE, next),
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
    MODS.iter().find(|m| m.images.contains(&&*hash))
}

type Identify<'a> = &'a dyn Fn(&[u8]) -> Option<&'static SourceMod>;

/// The mod `recipe` runs from `files`, and which of its programs its menu can
/// start, the usual one first; none where the recipe runs it itself.
fn find(
    game: &Game,
    recipe: &Recipe,
    files: &Files,
    identify: Identify,
) -> Option<(&'static SourceMod, Vec<&'static str>)> {
    let Recipe::Program { program, .. } = recipe else {
        return None;
    };
    let (image, _) = super::program(game, recipe, files)?;
    if let Some(program) = identify(&image) {
        return Some((program, Vec::new()));
    }
    let menu = fs::read(files.find(program)?).ok()?;
    MODS.iter().find_map(|m| {
        let programs = m.menu.as_ref()?.programs.iter().map(|(_, name)| *name);
        let programs: Vec<_> = programs
            .filter(|name| recipe::names_file(&menu, name))
            .filter(|name| {
                files
                    .find(name)
                    .and_then(|path| patchfile::image(&path))
                    .is_some_and(|image| identify(&image) == Some(m))
            })
            .collect();
        (!programs.is_empty()).then_some((m, programs))
    })
}

/// [`super::own_scenes`]
pub(super) fn own_scenes(game: &Game, recipe: &Recipe, files: &Files) -> Option<&'static [u8]> {
    find(game, recipe, files, &identify)?.0.scenes
}

/// [`super::own_things`]
pub(super) fn own_things(game: &Game, recipe: &Recipe, files: &Files) -> Option<&'static str> {
    find(game, recipe, files, &identify)?.0.things
}

/// A level started this way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    program: &'static SourceMod,
    /// What the mod's menu can start, the one to run first.
    programs: Vec<&'static str>,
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
        identify: Identify,
    ) -> Option<Entry> {
        let (program, programs) = find(game, recipe, &Files(&stack.dirs()), identify)?;
        Some(Entry {
            program,
            programs,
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

    /// The same with the program last picked in the mod's menu, which keeps
    /// that in `state`.
    pub(super) fn with_state(mut self, state: &Path) -> Entry {
        if let Some(menu) = &self.program.menu
            && let Some(path) = Files(&[state]).find(menu.file)
            && let Ok(choice) = fs::read(path)
            && let Some((_, name)) = menu.programs.iter().find(|(n, _)| choice == [*n, 0])
        {
            // To the front, if it's there.
            self.programs.sort_by_key(|p| p != name);
        }
        self
    }

    /// What runs instead of `recipe`: past the mod's menu, the program it
    /// would start, which it gives its own arguments.
    pub(super) fn recipe(&self, recipe: &Recipe) -> Option<Recipe> {
        match (self.programs.first(), recipe) {
            (Some(program), Recipe::Program { args, .. }) => Some(Recipe::Program {
                program: (*program).into(),
                args: args.clone(),
            }),
            _ => None,
        }
    }

    /// What follows the command.
    pub(super) fn args(&self) -> Vec<String> {
        let mut args = super::ted_level(self.level, self.difficulty);
        match self.program.command {
            Command::LevelAndDifficulty => {}
            Command::Level => args.truncate(2),
            Command::NoWait => args = vec!["NOWAIT".into()],
            Command::Nothing => args.clear(),
        }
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
    use std::io::Read;

    use super::super::{Run, Start, any_level, apply, source_mod_with};
    use super::*;
    use crate::source::testutil::write_folder;
    use crate::{catalog, quicksave};

    fn keen4() -> &'static Game {
        catalog::game("keen4").unwrap()
    }

    /// The game `name` is a mod of.
    fn game_of(name: &str) -> &'static Game {
        match name {
            "DarkAle" | "Operation" => catalog::game("keen5").unwrap(),
            _ => keen4(),
        }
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
            character: None,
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
            ("Foray", 26, &["NOWAIT"]),
            ("DarkAle", 15, &["/TEDLEVEL", "3", "hard"]),
            ("Operation", 19, &["/TEDLEVEL", "3"]),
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

    #[test]
    fn station_infiltration_ends_after_the_level() {
        for (picked, value) in [
            (Some(LevelDifficulty::Easy), 1),
            (None, 2),
            (Some(LevelDifficulty::Hard), 3),
        ] {
            let expected: [(usize, &[u8]); 8] = [
                (0xF488, &[0x26, 0xC7, 0x06, 0x52, 0, 0xFF, 0xFF]),
                (0xF4CB, &[0x26, 0xC7, 0x06, 0x52, 0, 0xFF, 0xFF]),
                (0xFACC, &[0xEB, 0x54]), // jmp 16F2h
                (0xFB11, &[0xEB, 0x0F]), // jmp 16F2h
                (0xFB5A, &[0xEB, 0x03]), // jmp 172Fh
                (0xFE5C, &[value]),
                (0xFE63, &[0xE9, 0x6A, 0x00]), // jmp 350h
                (0xFED5, &[0x33, 0xC0, 0x50, 0x0E, 0xE8, 0x36, 0xFD]), // call 92h
            ];
            written("Operation", start(3, picked), &expected);
        }
    }

    #[test]
    fn foray_starts_past_its_menu() {
        // The menu, and two programs with their names in them.
        let exe = |text: &[u8]| {
            let mut exe = vec![0u8; 0x20 + 0x1E000];
            exe[..2].copy_from_slice(b"MZ");
            exe[8] = 2;
            exe[0x20..][..text.len()].copy_from_slice(text);
            exe
        };
        let tmp = tempfile::tempdir().unwrap();
        write_folder(
            tmp.path(),
            &[
                ("FITF.EXE", &exe(b"FITF-X.EXE\0FITF-C.EXE\0")),
                ("FITF-X.EXE", &exe(b"Xky")),
                ("FITF-C.EXE", &exe(b"Classic")),
            ],
        );
        let recipe = Recipe::Program {
            program: "FITF.EXE".into(),
            args: vec!["adlib".into()],
        };
        let foray = known("Foray");
        let identify = |image: &[u8]| {
            (image.starts_with(b"Xky") || image.starts_with(b"Classic")).then_some(foray)
        };
        let run = source_mod_with(keen4(), &recipe, &stack(tmp.path()), &identify).unwrap();

        // As last picked in the menu; Xky's Keen before that.
        let state = tempfile::tempdir().unwrap();
        for (choice, program, other) in [
            (None, "FITF-X.EXE", "FITF-C.EXE"),
            (Some(2), "FITF-C.EXE", "FITF-X.EXE"),
            (Some(3), "FITF-X.EXE", "FITF-C.EXE"),
            (Some(0), "FITF-X.EXE", "FITF-C.EXE"),
        ] {
            if let Some(n) = choice {
                write_folder(state.path(), &[("LAUNCHER.CFG", &[n, 0])]);
            }
            let run = run.clone().with_state(state.path());
            let run = run.picked(start(5, Some(LevelDifficulty::Hard)));
            let runs = run.recipe(&recipe).unwrap();
            assert_eq!(runs.command().unwrap(), format!("{program} adlib"));

            let dir = tempfile::tempdir().unwrap();
            for name in ["FITF.EXE", "FITF-X.EXE", "FITF-C.EXE"] {
                fs::copy(tmp.path().join(name), dir.path().join(name)).unwrap();
            }
            apply(keen4(), &recipe, dir.path(), &run).unwrap();
            let written = fs::read(dir.path().join(program)).unwrap();
            assert_eq!(
                written[0x20 + 0x15E16..][..19],
                [
                    0xC7, 0x06, 0x36, 0x75, 0x20, 0x4E, // mov [nextextra], 20000
                    0xC6, 0x06, 0x48, 0x75, 5, // mov [mapon], 5
                    0xC6, 0x06, 0xFA, 0x4B, 3, // mov [restartgame], 3
                    0xE9, 0x4F, 0x00, // jmp 3D8h
                ]
            );
            for name in ["FITF.EXE", other] {
                let same = |dir: &Path| fs::read(dir.join(name)).unwrap();
                assert!(same(dir.path()) == same(tmp.path()), "{name}");
            }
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
    /// Foray in the Forest, in all its builds.
    const FORAY: &[(usize, &[u8])] = &[
        // DemoLoop: push si; xor si, si; mov [playstate], 0
        (0x15E16, &[0x56, 0x33, 0xF6, 0xC7, 6, 0x8C, 0x75, 0, 0]),
        // call GameLoop; call ShowHighScores; call CheckLastScan
        (0x15E78, &[0x9A, 0x77, 0x14, 0xEA, 0x0E, 0x9A, 0xE1, 0x1B]),
        (0x15E82, &[0x9A, 0x29, 0]),
        // cmp [playstate], ex_resetgame; je
        (0x15E87, &[0x83, 0x3E, 0x8C, 0x75, 4, 0x74]),
        // Quit: push bp; mov bp, sp
        (0x15BA8, &[0x55, 0x8B, 0xEC]),
        // mov [mapon], 23 and 24
        (0x10447, &[0xC7, 6, 0x48, 0x75, 0x17, 0]),
        (0x10489, &[0xC7, 6, 0x48, 0x75, 0x18, 0]),
        // cmp [lives], 0; jl; jmp loadLevel; GameOver; CK_ContinueMenu
        (
            0x105E6,
            &[0x83, 0x3E, 0x4A, 0x75, 0, 0x7C, 3, 0xE9, 0x53, 0xFD],
        ),
        (0x105F0, &[0x0E, 0xE8, 0x18, 0xEA, 0x0E, 0xE8, 0x26, 0xFB]),
        // cmp [cheated], 0
        (0x106D9, &[0x83, 0x3E, 0x54, 0x75, 0]),
    ];
    const FORAY_20A: &str = "f3b22297d1723a27f357e0e27dbf7de4cff851723aaf42ae94a88ac634dc9649";
    const FORAY_20: &str = "8b494d04881768e984eace5439a65d945eb0dc7bb2428b01442622ca8092a27d";
    const SHIPPED: [Shipped; 10] = [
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
            "Keen Dreams Gold Edition of 2026",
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
        (
            "Keen Dreams Gold Edition of 2027",
            "d67f2287f0195b0c1d6b604dd7d27f70d229d71bef73d45766eda5d96aee6bda",
            "KDGOLD.EXE",
            &[
                // while ((bioskey(0) >> 8) != sc_Return)
                (0x5EB7, &[0x33, 0xC0, 0x50, 0x9A]),
                (0x5EC6, &[0x3D, 0x1C, 0x00, 0x75, 0xEC]),
                // Quit("Demo loop exited???")
                (0x6025, &[0xB8, 0x03, 0x04, 0x50, 0x0E, 0xE8]),
                // mov [restartgame], 0
                (0x70AA, &[0xC7, 0x06, 0x4E, 0x63, 0x00, 0x00]),
                // NewGame; cmp [loadedgame], 0; jne; jmp 15C6h
                (0x754E, &[0x0E, 0xE8, 0xC4, 0xEB, 0x83, 0x3E, 0xBE, 0xE7]),
                (0x7559, &[0xE9, 0x9A, 0x00]),
                // GameLoop; jmp back; mov sp, bp; pop bp; retf
                (
                    0x75F6,
                    &[
                        0x9A, 0xBA, 0x37, 0x60, 0x07, 0xE9, 0x38, 0xFF, 0x8B, 0xE5, 0x5D, 0xCB,
                    ],
                ),
                // mov [mapon], 0
                (0xAD34, &[0xC6, 0x06, 0xB9, 0x92, 0x00]),
                // jne; jmp for the world map; cmp [gamestate.mapon], 23
                (
                    0xB00E,
                    &[0x75, 0x03, 0xE9, 0x84, 0x00, 0x80, 0x3E, 0xB9, 0x92, 0x17],
                ),
                // done: cmp [mapon], 23
                (0xB1BB, &[0x83, 0x3E, 0x3C, 0xB0, 0x17]),
                // cmp [enternightmodecode], 0; je
                (0xB26B, &[0x83, 0x3E, 0xBC, 0xE7, 0x00, 0x74, 0x23]),
                // cmp [storedemo], 0, after it
                (0xB2C3, &[0x83, 0x3E, 0x10, 0x5C, 0x00]),
                // cmp [tedlevel], 0; jne past the wait
                (0x1D662, &[0x83, 0x3E, 0xAC, 0x72, 0x00, 0x75, 0x0A]),
            ],
        ),
        ("Foray", FORAY_20A, "FITF-X.EXE", FORAY),
        ("Foray", FORAY_20A, "FITF-C.EXE", FORAY),
        ("Foray", FORAY_20, "FITF-X.EXE", FORAY),
        ("Foray", FORAY_20, "FITF-C.EXE", FORAY),
        (
            "DarkAle",
            "f4c8a535fc215d17c33dd95bee8cdb6334bdfd2ca55da2d8e16c38ce8964452c",
            "RCK5.EXE",
            &[
                // TEDDeath: push cs; call ShutdownId; execlp
                (0x3C3F, &[0x0E, 0xE8, 0x52, 0xFD, 0x33, 0xC0, 0x50, 0xB8]),
                // call TEDDeath; xor di, di; mov [playstate], 0
                (
                    0x3D3A,
                    &[
                        0x0E, 0xE8, 0xFE, 0xFE, 0x33, 0xFF, 0xC7, 6, 0x66, 0x6F, 0, 0,
                    ],
                ),
                // cmp [playstate], ex_died; jne; jmp; call TEDDeath
                (0x6B8A, &[0x83, 0x3E, 0x66, 0x6F, 1, 0x75, 3]),
                (0x6B94, &[0x9A, 0x1C, 0x03, 0x92, 0x03]),
                // GameOver, then check_score
                (0x6C9C, &[0x9A, 0xFC, 8, 0xEA, 0x0E, 0x33, 0xF6, 0x56]),
            ],
        ),
        (
            "Operation",
            "0a9ea1216d956a5d9c547fd06a4f7632837378a113eee66b50d8a2d09e6620d4",
            "OSI.EXE",
            &[
                // mov es:[currentLevel], 0; IN_ClearKeysDown, and jmp out
                (0xF488, &[0x26, 0xC7, 6, 0x50, 0, 0, 0, 0x9A, 0x27, 7]),
                (0xF4CB, &[0x26, 0xC7, 6, 0x50, 0, 0, 0, 0xEB, 0x2F]),
                // levelsDone = 1; jmp 1710h
                (0xFAC5, &[0x26, 0xC7, 0x87, 4, 0, 1, 0, 0xEB, 0x72]),
                // mov es:[currentLevel], 0; jmp 1710h
                (0xFB0A, &[0x26, 0xC7, 6, 0x50, 0, 0, 0, 0xEB, 0x2D]),
                // push 0 and the score
                (0xFB22, &[0x33, 0xC0, 0x50, 0xB8]),
                // cmp es:[numLives], 0; jl
                (0xFB45, &[0x26, 0x83, 0x3E, 0x52, 0, 0, 0x7C, 3]),
                // CK_DoHighScores; mov sp, bp; pop bp; retf
                (
                    0xFB5A,
                    &[0x9A, 0x5F, 0x1D, 0x6C, 0x0C, 0x8B, 0xE5, 0x5D, 0xCB],
                ),
                // mov [restartgame], 2; CK_GameLoop; Quit(0)
                (0xFE58, &[0xC7, 6, 0x6A, 0x61, 2, 0, 0x9A, 0x51, 0x14]),
                (0xFE63, &[0x33, 0xC0, 0x50, 0x0E, 0xE8, 0xA8, 0xFD]),
                // CK_DoHighScores; cmp [levelState], LS_ResetGame
                (0xFED0, &[0x9A, 0x5F, 0x1D, 0x6C, 0x0C, 0x83, 0x3E]),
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
        let builds: usize = MODS.iter().map(|m| m.images.len()).sum();
        assert_eq!(SHIPPED.len(), builds);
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
            let game = game_of(name);
            let recipe = recipe(program);
            let run = any_level(game, &recipe, &stack(tmp.path())).unwrap();
            let run = run.picked(start(3, Some(LevelDifficulty::Easy)));
            let writes = (known(name).writes)(3, LevelDifficulty::Easy);
            for (at, bytes) in &writes {
                let hit = relocs.iter().any(|&w| w + 1 >= *at && w < at + bytes.len());
                assert!(!hit, "{name}: {at:04X} is relocated");
            }

            quicksave::apply(game, &recipe, tmp.path()).unwrap();
            let saves = patchfile::image(&path).unwrap();
            assert_ne!(saves, image);
            for (at, bytes) in &writes {
                let range = *at..at + bytes.len();
                assert_eq!(saves[range.clone()], image[range], "{name}: {at:04X}");
            }
            apply(game, &recipe, tmp.path(), &run).unwrap();
            let both = patchfile::image(&path).unwrap();
            for (at, bytes) in &writes {
                assert_eq!(&both[*at..][..bytes.len()], &bytes[..], "{name}: {at:04X}");
            }
        }
    }
}
