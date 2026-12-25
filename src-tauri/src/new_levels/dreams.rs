//! Any one level of Keen Dreams, started on its own
//! (`.local/plans/level-starts.md`). As in Keen 1-3 (`vorticons`), the
//! launch's disposable copy gets a way: `DemoLoop` (`KD_DEMO.C`) starts a
//! new game in the level instead of showing the title. In `GameLoop`
//! (`KD_PLAY.C`), a level done leads to the high scores instead of the world
//! map, and "Exit to Tuberia" after a lost one ends the game. The second
//! time round, `DemoLoop` quits to DOS.
//!
//! The code goes into the title's loop, around the segment words DOS
//! relocates there, which have to stay. Both releases have the same code at
//! other addresses. QuickSave's is elsewhere (`tests::beside_quicksave`).

use super::{Files, LevelDifficulty, Patch, Stack};
use crate::catalog::Game;
use crate::custom_patches::{self, CustomStatus};
use crate::detect::sha256_hex;
use crate::patchfile::apply_writes;
use crate::recipe::Recipe;

/// The levels whose "done" the game keeps, the world map aside.
const LEVELS: std::ops::RangeInclusive<u8> = 1..=16;

/// Where one release has what the patch needs: offsets into the load
/// image, and two into the data segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Release {
    /// The SHA-256 of its load image, unpacked.
    image: &'static str,
    /// What patch files call it in `%version`.
    version: &'static str,
    /// The code segment of `KD_DEMO.C`.
    segment: usize,
    /// `DemoLoop`: the start of the loop, `loadedgame = false`. The rest
    /// is as far from it in every release.
    title: usize,
    /// `main`: the jump past "You must type START", without `detour`.
    detour: Option<usize>,
    /// `Quit`: the check for an error message, where the program goes on to
    /// LOADSCN.EXE without one.
    farewell: Option<usize>,
    /// `US_FinishTextScreen` (`ID_US.C`): the jump past "Press a Key", for a
    /// level started from the editor.
    ready: usize,
    /// Data: `restartgame`, `gamestate`.
    restart: u16,
    gamestate: u16,
}

const RELEASES: &[Release] = &[
    Release {
        image: "9ac6deaae5c727ea3943395b44bb14e341e9b45e17b85fd188b67a72bdbeec06",
        version: "1.13",
        segment: 0x3C00,
        title: 0x4377,
        detour: Some(0x3BD1),
        farewell: Some(0x39C0),
        ready: 0x13865,
        restart: 0x4716,
        gamestate: 0x70EE,
    },
    Release {
        image: "4782309bb2657d0ba99f86af4de0fc11bf70ec836c1dd583aeeaabf9145851ac",
        version: "1.93",
        segment: 0x3110,
        title: 0x388D,
        detour: None,
        farewell: None,
        ready: 0x12971,
        restart: 0x492A,
        gamestate: 0x703E,
    },
];

/// The release whose load image `image` is.
pub(super) fn identify(image: &[u8]) -> Option<Release> {
    let hash = sha256_hex(image);
    RELEASES.iter().find(|r| r.image == hash).copied()
}

/// A level started this way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    release: Release,
    level: u8,
    difficulty: LevelDifficulty,
    /// The files lack LOADSCN.EXE, which shows the farewell of v1.13, and
    /// the mod still calls it (Commander Keen Xmas 2010): the game would end
    /// with an error message.
    no_farewell: Option<usize>,
}

impl Release {
    /// `NewGame`.
    fn new_game(&self) -> usize {
        self.title - 0x774
    }

    /// After the segment of the loop's first far call.
    fn second(&self) -> usize {
        self.title + 0x1B
    }

    /// `Quit("Can't load TITLE SCREEN")`, the call.
    fn quit(&self) -> usize {
        self.title + 0x29
    }

    /// The call of `GameLoop` and the jump back.
    fn play(&self) -> usize {
        self.title + 0x159
    }

    /// `HandleDeath`: `gamestate.mapon = 0`, for Esc and for "Exit to
    /// Tuberia".
    fn exits(&self) -> [usize; 2] {
        [self.title + 0x190C, self.title + 0x194A]
    }

    /// `GameLoop`: `if (mapon != 0) gamestate.mapon = 0`, after a level
    /// done.
    fn done(&self) -> usize {
        self.title + 0x1AA0
    }

    /// `GameLoop`: the high scores.
    fn scores(&self) -> usize {
        self.title + 0x1ACB
    }

    fn map_on(&self) -> [u8; 2] {
        (self.gamestate + 0x36).to_le_bytes()
    }

    /// The writes that start `level`.
    fn writes(&self, level: u8, difficulty: LevelDifficulty) -> Vec<(usize, Vec<u8>)> {
        // The displacement of a jump or call whose operand is at `at`.
        let near = |at: usize, to: usize| (to as u16).wrapping_sub(at as u16 + 2).to_le_bytes();
        let short = |at: usize, to: usize| (to - (at + 1)) as u8;
        let (title, second, done) = (self.title, self.second(), self.done());
        let leave = self.quit() - 3;
        let flag = ((title + 1 - self.segment) as u16).to_le_bytes();
        let restart = self.restart.to_le_bytes();
        let new_game = near(title + 16, self.new_game());
        let map_on = self.map_on();
        let play = near(second + 7, self.play());
        let lives = (self.gamestate + 0x38).to_le_bytes();
        let hard = match difficulty {
            LevelDifficulty::Easy => 1,
            LevelDifficulty::Normal => 2,
            LevelDifficulty::Hard => 3,
        };
        let start = vec![
            0xEB,
            0, // jmp +0, from the second time on to `leave`
            0x2E,
            0xC6,
            0x06,
            flag[0],
            flag[1],                 // mov byte cs:[flag],
            short(title + 1, leave), //
            0xC7,
            0x06,
            restart[0],
            restart[1],
            hard,
            0, // mov [restartgame], hard
            0x0E,
            0xE8,
            new_game[0],
            new_game[1], // call NewGame
            0xEB,
            short(title + 19, second), // jmp second
        ];
        let enter = vec![
            0xC7, 0x06, map_on[0], map_on[1], level, 0, // mov [gamestate.mapon], level
            0xE9, play[0], play[1], // jmp play
        ];
        let mut writes = vec![
            (title, start),
            (second, enter),
            (leave, vec![0x33, 0xC0, 0x50]), // Quit(NULL)
            (done + 7, vec![0xEB, short(done + 8, self.scores())]),
            (self.ready, vec![0xEB]),
        ];
        // gamestate.lives = -1, as with no Keens left
        writes.extend(
            self.exits()
                .map(|at| (at + 2, vec![lives[0], lives[1], 0xFF, 0xFF])),
        );
        writes.extend(self.detour.map(|at| (at, vec![0xEB])));
        writes
    }

    /// The code that has to be as the release has it: what's written over,
    /// and what such a run goes through around it.
    fn untouched(&self) -> [std::ops::Range<usize>; 8] {
        let [esc, exit] = self.exits();
        [
            // Not what comes once the title is loaded, before `quit`: such a
            // run never gets there (Another Helping of Veggies).
            self.title..self.title + 0x20,
            self.quit()..self.quit() + 5,
            self.ready - 5..self.ready + 2,
            self.play()..self.play() + 8,
            esc..esc + 6,
            exit..exit + 6,
            // To the check of the lives, but for `GameFinale`'s call, which
            // comes before it.
            self.done()..self.done() + 15,
            self.done() + 21..self.done() + 32,
        ]
    }
}

impl Entry {
    /// For the program `recipe` runs from `stack`; `None` where it isn't a
    /// known release or the mod changes the places needed.
    pub(super) fn new(
        game: &Game,
        recipe: &Recipe,
        stack: &Stack,
        identify: &dyn Fn(&[u8]) -> Option<Release>,
    ) -> Option<Entry> {
        let dirs = stack.dirs();
        let files = Files(&dirs);
        let (original, patch) = super::program(game, recipe, &files)?;
        let release = identify(&original)?;
        let mut image = original.clone();
        if let Some(text) = &patch {
            apply_writes(&mut image, text, &files, release.version);
        }
        let same = |range: std::ops::Range<usize>| {
            original
                .get(range.clone())
                .is_some_and(|code| image.get(range) == Some(code))
        };
        if !release.untouched().into_iter().all(same) {
            return None;
        }
        let no_farewell = release
            .farewell
            .filter(|&at| files.find("LOADSCN.EXE").is_none() && same(at..at + 9));
        let entry = Entry {
            release,
            no_farewell,
            level: *LEVELS.start(),
            difficulty: LevelDifficulty::Normal,
        };
        let status = custom_patches::status(game, recipe, &dirs, &entry.patch().lines());
        (status == CustomStatus::Applied).then_some(entry)
    }

    pub(super) fn levels() -> Vec<u8> {
        LEVELS.collect()
    }

    /// The same for the level picked; Normal if no difficulty is.
    pub(super) fn picked(&self, level: u8, difficulty: Option<LevelDifficulty>) -> Entry {
        Entry {
            level,
            difficulty: difficulty.unwrap_or(LevelDifficulty::Normal),
            ..self.clone()
        }
    }

    pub(super) fn patch(&self) -> Patch {
        let mut writes = self.release.writes(self.level, self.difficulty);
        if let Some(at) = self.no_farewell {
            // Both jumps to LOADSCN.EXE's start, to `exit(1)` before it
            writes.extend([(at + 3, vec![0x33]), (at + 8, vec![0x2E])]);
        }
        Patch {
            writes,
            version: Some(self.release.version),
            note: "One level on its own, then the high scores and back to DOS",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::super::{LevelStart, Run, Start, any_level, apply, dreams_with};
    use super::*;
    use crate::source::testutil::write_folder;
    use crate::{catalog, patchfile, quicksave};

    fn dreams() -> &'static Game {
        catalog::game("kdreams").unwrap()
    }

    /// An unpacked executable with nothing in it but its size.
    fn exe() -> Vec<u8> {
        let mut exe = vec![0u8; 0x20 + 0x14000];
        exe[..2].copy_from_slice(b"MZ");
        exe[8] = 2;
        exe
    }

    fn start(level: u8, difficulty: Option<LevelDifficulty>) -> Start {
        Start::Level(LevelStart {
            level,
            difficulty,
            pogo: false,
        })
    }

    fn patch() -> Recipe {
        Recipe::Patch {
            patcher: "KDRPATCH.EXE".into(),
            patch: "MOD.PAT".into(),
            args: Vec::new(),
        }
    }

    /// The game in a folder, with `pat` as a mod's patch file.
    fn folder(pat: &str) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        write_folder(
            tmp.path(),
            &[("KDREAMS.EXE", &exe()), ("MOD.PAT", pat.as_bytes())],
        );
        tmp
    }

    fn stack(dir: &Path) -> Stack<'_> {
        Stack {
            own: dir,
            base: None,
            install: None,
            own_files: false,
        }
    }

    fn run(dir: &Path, recipe: &Recipe) -> Option<Run> {
        dreams_with(dreams(), recipe, &stack(dir), &|_| Some(RELEASES[0]))
    }

    #[test]
    fn the_level_picked_is_written_into_the_game() {
        let tmp = folder("");
        let run = run(tmp.path(), &Recipe::Episode).unwrap();
        assert_eq!(run.shown.levels, (1..=16).collect::<Vec<u8>>());
        assert_eq!(run.args(start(5, None)), Some(vec![]));
        assert_eq!(run.args(start(0, None)), None);
        assert_eq!(run.args(start(17, None)), None);
        assert_eq!(run.args(Start::World), None);
        assert!(run.runs_episode());
        let hard = run.clone().picked(start(5, Some(LevelDifficulty::Hard)));
        let normal = run.picked(start(5, None));
        assert_ne!(hard.fingerprint(), normal.fingerprint());
        apply(dreams(), &Recipe::Episode, tmp.path(), &hard).unwrap();
        let exe = fs::read(tmp.path().join("KDREAMS.EXE")).unwrap();
        let at = |offset: usize, len: usize| &exe[0x20 + offset..0x20 + offset + len];
        assert_eq!(
            at(0x4377, 20),
            [
                0xEB, 0x00, // jmp 4379h, then 439Dh
                0x2E, 0xC6, 0x06, 0x78, 0x07, 0x24, // mov byte cs:[0778h], 24h
                0xC7, 0x06, 0x16, 0x47, 3, 0, // mov [restartgame], 3
                0x0E, 0xE8, 0x7A, 0xF8, // call 3C03h
                0xEB, 0x07, // jmp 4392h
            ]
        );
        assert_eq!(
            at(0x4392, 9),
            [
                0xC7, 0x06, 0x24, 0x71, 5, 0, // mov [gamestate.mapon], 5
                0xE9, 0x35, 0x01, // jmp 44D0h
            ]
        );
        assert_eq!(at(0x439D, 3), [0x33, 0xC0, 0x50]);
        assert_eq!(at(0x5E1E, 2), [0xEB, 0x22]); // jmp 5E42h
        assert_eq!(at(0x5C85, 4), [0x26, 0x71, 0xFF, 0xFF]);
        assert_eq!(at(0x5CC3, 4), [0x26, 0x71, 0xFF, 0xFF]);
        assert_eq!(at(0x3BD1, 1), [0xEB]);
        assert_eq!(at(0x13865, 1), [0xEB]);
    }

    #[test]
    fn without_loadscn_the_game_ends_without_an_error() {
        const EXIT: &str = "%patch $39C3 $33\n%patch $39C8 $2E";
        let composed = |tmp: &tempfile::TempDir| {
            let run = run(tmp.path(), &patch()).unwrap();
            apply(dreams(), &patch(), tmp.path(), &run).unwrap();
            fs::read_to_string(tmp.path().join("MOD.PAT")).unwrap()
        };
        let tmp = folder("%ext kdr\n%end\n");
        assert!(composed(&tmp).contains(EXIT));
        let tmp = folder("%ext kdr\n%end\n");
        write_folder(tmp.path(), &[("LOADSCN.EXE", b"MZ")]);
        assert!(!composed(&tmp).contains("$39C3"));
        // The mod sees to it itself.
        let tmp = folder("%ext kdr\n%patch $39C0 $B8 $01 $00\n%end\n");
        assert!(!composed(&tmp).contains("$39C3"));
    }

    #[test]
    fn a_patch_file_gets_the_level() {
        let tmp = folder("%ext kdr\n%patch $9100 $90\n%end\n");
        let run = run(tmp.path(), &patch()).unwrap().picked(start(2, None));
        apply(dreams(), &patch(), tmp.path(), &run).unwrap();
        let text = fs::read_to_string(tmp.path().join("MOD.PAT")).unwrap();
        assert!(!text.contains("%version"), "{text}");
        assert!(text.contains("%patch $4392 $C7 $06 $24 $71 $02 $00"));
        assert!(text.ends_with("%end\n"));
    }

    #[test]
    fn not_where_a_mod_changes_the_places() {
        for at in [
            "$4377", "$43A1", "$44D1", "$5C84", "$5CC3", "$5E1E", "$5E30",
        ] {
            let tmp = folder(&format!("%ext kdr\n%patch {at} $90\n"));
            assert_eq!(run(tmp.path(), &patch()), None, "{at}");
        }
        // A new game's start values, the start without START.EXE, the title
        // and the finale's call are the mod's business.
        for at in ["$3C26", "$3BD1", "$4397", "$5E27"] {
            let tmp = folder(&format!("%ext kdr\n%patch {at} $90\n"));
            assert!(run(tmp.path(), &patch()).is_some(), "{at}");
        }
    }

    /// The folder of each release in `.local/games/versions`.
    const SHIPPED: [&str; 2] = ["Keen Dreams v1.13 Shareware", "Keen Dreams v1.93 REV 1"];

    fn shipped(folder: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../.local/games/versions")
            .join(folder)
    }

    /// Where an unpacked executable has words DOS relocates, in the load
    /// image.
    fn relocated(exe: &[u8]) -> Vec<usize> {
        let word = |at: usize| usize::from(u16::from_le_bytes([exe[at], exe[at + 1]]));
        (0..word(6))
            .map(|i| word(0x18) + i * 4)
            .map(|at| word(at + 2) * 16 + word(at))
            .collect()
    }

    /// Every release has the code where the table says, and no write
    /// touches a word DOS relocates.
    ///
    /// `cargo test --lib new_levels::dreams -- --ignored`
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn releases_as_shipped() {
        assert_eq!(SHIPPED.len(), RELEASES.len());
        for folder in SHIPPED {
            let exe = fs::read(shipped(folder).join("KDREAMS.EXE")).unwrap();
            let exe = keen_graphics::unpack_exe(&exe).unwrap();
            let image = keen_graphics::load_image(&exe).unwrap();
            let r = identify(&image).unwrap_or_else(|| panic!("{folder} unknown"));
            let code = |at: usize, bytes: &[u8]| {
                assert_eq!(&image[at..at + bytes.len()], bytes, "{folder}: {at:04X}");
            };
            let relocs = relocated(&exe);
            assert!(relocs.len() > 1000);
            let word = |at: usize| u16::from_le_bytes([image[at], image[at + 1]]);
            // Where the far call at `at` leads.
            let far = |at: usize| {
                code(at, &[0x9A]);
                assert!(relocs.contains(&(at + 3)), "{folder}: {at:04X}");
                usize::from(word(at + 3)) * 16 + usize::from(word(at + 1))
            };
            for (at, bytes) in r.writes(16, LevelDifficulty::Hard) {
                let hit = relocs.iter().any(|&w| w + 1 >= at && w < at + bytes.len());
                assert!(!hit, "{folder}: {at:04X} is relocated");
            }
            let restart = r.restart.to_le_bytes();
            let map_on = r.map_on();
            // restartgame = gd_Continue, before the loop
            code(r.title - 0x29, &[0xC7, 0x06, restart[0], restart[1], 0, 0]);
            code(r.title, &[0xC7, 0x06]);
            // Quit(FileName): push bp; mov bp, sp; push si; mov si, [bp+6]
            let quit = far(r.quit());
            code(quit, &[0x55, 0x8B, 0xEC, 0x56, 0x8B, 0x76, 0x06]);
            // ... if (error && *error)
            code(quit + 11, &[0x0B, 0xF6, 0x74]);
            // NewGame: push si; mov [..], 0
            code(r.new_game(), &[0x56, 0xC7, 0x06]);
            // GameLoop: difficulty = restartgame
            let game_loop = far(r.play());
            code(game_loop + 8, &[0xA1, restart[0], restart[1], 0xA3]);
            assert!((game_loop..game_loop + 0x190).contains(&r.done()));
            code(r.play() + 5, &[0xE9]);
            let back = (r.play() as u16 + 8).wrapping_add(word(r.play() + 6));
            assert_eq!(usize::from(back), r.title);
            let to_map = [0xC7, 0x06, map_on[0], map_on[1], 0, 0];
            for at in r.exits() {
                code(at, &to_map);
            }
            code(r.done(), &[0x83, 0x3E]);
            code(r.done() + 4, &[0, 0x74]);
            code(r.done() + 7, &to_map);
            // The victory's `goto done`, and cities = 0
            code(r.done() + 19, &[0xEB, 0x16]);
            code(r.scores(), &[0x33, 0xFF]);
            assert_eq!(r.done() + 21 + 0x16, r.scores());
            // cmp [gamestate.lives], -1
            let lives = (r.gamestate + 0x38).to_le_bytes();
            code(r.done() + 21, &[0x83, 0x3E, lives[0], lives[1], 0xFF]);
            // cmp [tedlevel], 0; jne past the two calls
            code(r.ready - 5, &[0x83, 0x3E]);
            code(r.ready - 1, &[0, 0x75, 10, 0x9A]);
            far(r.ready + 2);
            far(r.ready + 7);
            // or si, si; je; cmp byte [si], 0; je, both to `_argc = 2`, and
            // exit(1) before that
            if let Some(at) = r.farewell {
                code(at, &[0x0B, 0xF6, 0x74, 0x3E, 0x80, 0x3C, 0, 0x74, 0x39]);
                code(at + 4 + 0x33, &[0xB8, 1, 0, 0x50]);
                assert_eq!(at + 4 + 0x33, at + 9 + 0x2E);
                far(at + 4 + 0x33 + 4);
            }
            if let Some(at) = r.detour {
                code(at, &[0x75, 0x1A]);
            }
        }
    }

    /// Both patches together: each byte one writes stays as it wrote it.
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn beside_quicksave() {
        for folder in SHIPPED {
            let exe = shipped(folder).join("KDREAMS.EXE");
            let original = patchfile::image(&exe).unwrap();
            let with = |change: &dyn Fn(&Path)| {
                let tmp = tempfile::tempdir().unwrap();
                fs::copy(&exe, tmp.path().join("KDREAMS.EXE")).unwrap();
                change(tmp.path());
                patchfile::image(&tmp.path().join("KDREAMS.EXE")).unwrap()
            };
            let episode = &Recipe::Episode;
            let save = |dir: &Path| {
                quicksave::apply(dreams(), episode, dir).unwrap();
            };
            let run = any_level(dreams(), episode, &stack(&shipped(folder))).unwrap();
            let run = run.picked(start(3, None));
            let level = |dir: &Path| apply(dreams(), episode, dir, &run).unwrap();
            let alone = [with(&save), with(&level)];
            let all = with(&|dir| {
                save(dir);
                level(dir);
            });
            for (i, was) in original.iter().enumerate() {
                let written: Vec<u8> = alone.iter().map(|a| a[i]).filter(|b| b != was).collect();
                assert!(written.len() < 2, "{folder}: {i:04X} written twice");
                assert_eq!(all[i], *written.first().unwrap_or(was), "{folder}: {i:04X}");
            }
            for one in &alone {
                assert!(*one != original, "{folder}: a patch didn't fit");
            }
        }
    }
}
