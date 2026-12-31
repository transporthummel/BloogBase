//! Any one level of Keen 1-3, started on its own (`.local/plans/level-starts.md`).
//! These releases have no way to start in a level, so the launch's
//! disposable copy gets one: `MenuLoop` (`KEENDEMO.C`) sets up a new game
//! as ever, then returns instead of showing the title, and `WorldMap` goes
//! into the level where it would wait with the "Keens left" window open. A
//! level lost is tried again until no Keens are left; one done leads to the
//! high scores. The second time round, `MenuLoop` quits to DOS.
//!
//! The code goes where such a run never gets: the title's loop and the
//! wait. QuickSave and one-button firing use neither, and `DemoLoop`'s call
//! of `WorldMap`, which QuickLoad knows by its address, stays
//! (`tests::beside_quicksave_and_firing`). v1.32 and v1.34 have the same
//! code at other addresses.

use std::fs;

use super::{Files, Patch, Stack};
use crate::catalog::Game;
use crate::patchfile::{Target, apply_writes, targets};
use crate::recipe::Recipe;

/// The last level whose "done" the game keeps, in a word each; a higher
/// number would write past them, into Keen's lives and ammo, so a run of
/// one doesn't write it down ([`Release::not_done`]).
const LAST: u8 = 16;
/// The same where a mod keeps it in a byte each, in the same space.
const LAST_IN_BYTES: u8 = 32;
/// The last level there can be a file for, `LEVELnn`.
const LAST_FILE: u8 = 99;

/// The part of the wait written over, from [`Release::wait`] on, that a mod
/// may have filled with NOPs so that the game doesn't wait.
const WAIT: std::ops::Range<usize> = 9..18;
const NOP: u8 = 0x90;

/// Where one release has what the patch needs: offsets into the load
/// image, which are also those in the code segment, and two into the data
/// segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Release {
    pub game: &'static str,
    /// The SHA-256 of its load image, unpacked.
    image: &'static str,
    /// What patch files call it in `%version`.
    version: &'static str,
    /// `DemoLoop`: `call MenuLoop`, `call WorldMap` and the jump back.
    demo: usize,
    /// `WorldMap` after `FadeIn`: `cmp [exitcode], 0` and the jump past the
    /// wait, then the wait.
    wait: usize,
    /// Going into the level chosen, from its sound on. Not from the look at
    /// whether it's done, before that: many mods let done levels be played
    /// again.
    enter: usize,
    /// There, after the look at whether Keen died in it.
    judged: usize,
    /// There, writing down that it's done: `shl bx, 1` and
    /// `mov word [bx + table], 1`, with `LevelNumber` in `bx`.
    done: usize,
    /// `WorldMap`: `call CheckHighScore` and the end.
    scores: usize,
    /// `MenuLoop`: the title's loop, after a new game's start values.
    title: usize,
    /// `MenuLoop`: the end.
    menu_end: usize,
    quit: usize,
    /// Keen 1 v1.32, `main`: the text shown first, which waits for a key, and
    /// what comes after it.
    greeting: Option<(usize, usize)>,
    /// Keen 1: as [`super::release::Release::pogo`].
    pogo: Option<usize>,
    /// Data: `LevelNumber`, and an empty string for `Quit`.
    level_number: u16,
    empty: u16,
}

const RELEASES: &[Release] = &[
    Release {
        game: "keen1",
        image: "f2a38bf36ac19dba85fd6335b1c9fc0dea0a15647a3b0c0257f109c10df3400a",
        version: "1.31",
        demo: 0x7AAE,
        wait: 0x7EA5,
        enter: 0x7FD3,
        judged: 0x8000,
        done: 0x8013,
        scores: 0x8055,
        title: 0x9076,
        menu_end: 0x9280,
        quit: 0x1261,
        greeting: None,
        pogo: Some(0x900E),
        level_number: 0x6EC0,
        empty: 0x1D67,
    },
    Release {
        game: "keen2",
        image: "fecf8b912b4e258b73eef3aa4aebfacf809d5b925a10ce388d0e7b314d9096e3",
        version: "1.31",
        demo: 0x7EBE,
        wait: 0x82AD,
        enter: 0x83D2,
        judged: 0x83FF,
        done: 0x8412,
        scores: 0x845A,
        title: 0x8B0A,
        menu_end: 0x8D14,
        quit: 0x121B,
        greeting: None,
        pogo: None,
        level_number: 0x6E9C,
        empty: 0x210F,
    },
    Release {
        game: "keen3",
        image: "741d0bfcd8b166f99f777abc825deb4f5ee8d6a7469f847506bedcd69c5d1ebb",
        version: "1.31",
        demo: 0x87C7,
        wait: 0x8C50,
        enter: 0x8DA3,
        judged: 0x8DD3,
        done: 0x8DE1,
        scores: 0x8E14,
        title: 0x9952,
        menu_end: 0x9B64,
        quit: 0x11BF,
        greeting: None,
        pogo: None,
        level_number: 0x70EC,
        empty: 0x2247,
    },
    // From the maps of our rebuilds and the same code; Borland C++ 2.0's
    // differs in registers only. All but Keen 1 v1.32 come packed with PKLITE.
    Release {
        game: "keen1",
        image: "9cff4774a41327ccfcd32d182be2a732ee2ae6b47c19d937a0445fd87137445c",
        version: "1.32",
        demo: 0x7BA1,
        wait: 0x7F86,
        enter: 0x80B4,
        judged: 0x80E1,
        done: 0x80F4,
        scores: 0x8136,
        title: 0x913D,
        menu_end: 0x9349,
        quit: 0x1281,
        greeting: Some((0x12FA, 0x1358)),
        pogo: Some(0x90D5),
        level_number: 0x7FDC,
        empty: 0x1D69,
    },
    Release {
        game: "keen1",
        image: "2726a2f7e36aff575c5d3966d1cfe2ddc74e2b56f5575f77b830e485626e5e6f",
        version: "1.34",
        demo: 0x7B72,
        wait: 0x7F57,
        enter: 0x8085,
        judged: 0x80B2,
        done: 0x80C5,
        scores: 0x8107,
        title: 0x910E,
        menu_end: 0x92BE,
        quit: 0x1281,
        greeting: None,
        pogo: Some(0x90A6),
        level_number: 0x7D38,
        empty: 0x1D69,
    },
    Release {
        game: "keen2",
        image: "3ae0507b608bd307ac42d0cebd82f178d83f90d525d8d4f21d050630c24b7334",
        version: "1.32",
        demo: 0x7F5F,
        wait: 0x833C,
        enter: 0x8464,
        judged: 0x8494,
        done: 0x84A7,
        scores: 0x84FA,
        title: 0x8B83,
        menu_end: 0x8D40,
        quit: 0x1269,
        greeting: None,
        pogo: None,
        level_number: 0x7D6E,
        empty: 0x2111,
    },
    Release {
        game: "keen3",
        image: "403b0aa62b4a953f38d842372fc13307b9ddffc308b4d233c58a89d98c83eb31",
        version: "1.32",
        demo: 0x8841,
        wait: 0x8CB8,
        enter: 0x8E0B,
        judged: 0x8E3B,
        done: 0x8E49,
        scores: 0x8E7C,
        title: 0x99AD,
        menu_end: 0x9B6A,
        quit: 0x11B7,
        greeting: None,
        pogo: None,
        level_number: 0x7FCE,
        empty: 0x2249,
    },
];

/// Whether the table has a release with this hash.
#[cfg(test)]
pub(super) fn knows(image: &str) -> bool {
    RELEASES.iter().any(|r| r.image == image)
}

/// The release of `game` whose load image `image` is.
pub(super) fn identify(game: &str, image: &[u8]) -> Option<Release> {
    let hash = super::image_hash(image);
    RELEASES
        .iter()
        .find(|r| r.game == game && r.image == hash)
        .copied()
}

/// A level started this way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    release: Release,
    /// The last level with room for its "done"; `None` where it isn't known
    /// how that is written down.
    kept: Option<u8>,
    level: u8,
    pogo: bool,
}

impl Release {
    /// The writes that start `level`.
    fn writes(&self, level: u8) -> Vec<(usize, Vec<u8>)> {
        // The displacement of a near jump or call whose operand is at `at`.
        let near = |at: usize, to: usize| (to as u16).wrapping_sub(at as u16 + 2).to_le_bytes();
        let number = self.level_number.to_le_bytes();
        // The level is over: to the high scores, not on to the map.
        let over = near(self.wait + 7, self.scores);
        let enter = near(self.wait + 16, self.enter);
        let wait = vec![
            0x74, 3, 0xE9, // je +3; jmp scores (Keen 1 has the two jumps)
            over[0], over[1], //
            0xC7, 0x06, number[0], number[1], level, 0, // mov [LevelNumber], level
            0xE9, enter[0], enter[1], // jmp enter
        ];
        let flag = (self.title as u16 + 1).to_le_bytes();
        let end = near(self.title + 9, self.menu_end);
        let empty = self.empty.to_le_bytes();
        let quit = near(self.title + 16, self.quit);
        let title = vec![
            0xEB, 0, // jmp +0, from the second time on to `mov ax`
            0x2E, 0xC6, 0x06, flag[0], flag[1], 9, // mov byte cs:[flag], 9
            0xE9, end[0], end[1], // jmp menu_end
            0xB8, empty[0], empty[1], // mov ax, ""
            0x50,     // push ax
            0xE8, quit[0], quit[1], // call Quit
        ];
        let mut writes = vec![(self.wait + 4, wait), (self.title, title)];
        writes.extend(
            self.greeting
                .map(|(at, after)| (at, vec![0xEB, (after - at - 2) as u8])),
        );
        writes
    }

    /// The write that keeps a level done from being written down, `nop`s for
    /// the `mov`: nothing in such a run needs it but the "done" tiles on the
    /// map, which only levels up to [`LAST`] get.
    fn not_done(&self) -> (usize, Vec<u8>) {
        (self.done + 2, vec![NOP; 6])
    }

    /// The code that has to be as the release has it: what's written over,
    /// and what such a run goes through around it.
    fn untouched(&self) -> [std::ops::Range<usize>; 8] {
        let greeting = self.greeting.map_or(0..0, |(at, _)| at..at + 2);
        [
            greeting,
            self.demo..self.demo + 8,
            // Not `ShowLives` before it, which many mods take out. The wait
            // itself they may take out too (`WAIT`).
            self.wait..self.wait + WAIT.start,
            // From after the sound to the switch on how the level ended.
            self.enter + 9..self.judged,
            self.scores..self.scores + 9,
            // But for the title's `cyclespeed`, which many mods set.
            self.title..self.title + 6,
            // And for how long the title stays, whose number comes next.
            self.title + 12..self.title + 16,
            self.menu_end..self.menu_end + 6,
        ]
    }

    /// The last level `image` has room for as done: more than in the
    /// `original` where a mod has the common patch for 32 levels, `nop; nop`
    /// (or `mov bh, 0`) and `mov byte [bx + table + 1], 1; nop`. `None`
    /// where it's written down in some other way.
    fn last_kept(&self, original: &[u8], image: &[u8]) -> Option<u8> {
        let code = self.done..self.done + 8;
        let was = original.get(code.clone())?;
        let is = image.get(code)?;
        let [0xD1, 0xE3, 0xC7, 0x87, low, high, 1, 0] = *was else {
            return None;
        };
        // The way there has to be the game's.
        let way = self.judged..self.done;
        if original.get(way.clone()) != image.get(way) {
            return None;
        }
        if is == was {
            return Some(LAST);
        }
        let [low, high] = (u16::from_le_bytes([low, high]).wrapping_add(1)).to_le_bytes();
        let bytes =
            matches!(is[..2], [NOP, NOP] | [0xB7, 0]) && is[2..] == [0xC6, 0x87, low, high, 1, NOP];
        bytes.then_some(LAST_IN_BYTES)
    }
}

impl Entry {
    /// For the program `recipe` runs from `stack`; `None` where it isn't a
    /// known release or the mod changes the places needed.
    pub(super) fn new(
        game: &Game,
        recipe: &Recipe,
        stack: &Stack,
        identify: &dyn Fn(&str, &[u8]) -> Option<Release>,
    ) -> Option<Entry> {
        let dirs = stack.dirs();
        let files = Files(&dirs);
        let (original, patch) = super::program(game, recipe, &files)?;
        let release = identify(&game.id, &original)?;
        let mut image = original.clone();
        if let Some(text) = &patch {
            apply_writes(&mut image, text, &files, release.version);
        }
        let same = |range: std::ops::Range<usize>| {
            original
                .get(range.clone())
                .is_some_and(|code| image.get(range) == Some(code))
        };
        let waits = release.wait + WAIT.start..release.wait + WAIT.end;
        let no_wait = |at| same(at..at + 1) || image.get(at) == Some(&NOP);
        if !release.untouched().into_iter().all(same) || !waits.into_iter().all(no_wait) {
            return None;
        }
        let entry = Entry {
            release,
            kept: release.last_kept(&original, &image),
            level: 1,
            pogo: false,
        };
        // `write_patch` writes into the program unpacked. What it is called
        // doesn't matter: Oddpie's `Clones.EXE` is `KEEN1.EXE`.
        let fits = match &targets(game, recipe, &files)[..] {
            [Target::Exe(exe)] => fs::read(exe)
                .ok()
                .is_some_and(|exe| keen_graphics::unpack_exe(&exe).is_ok()),
            _ => true,
        };
        fits.then_some(entry)
    }

    pub(super) fn levels(&self) -> Vec<u8> {
        (1..=self.kept.map_or(LAST, |_| LAST_FILE)).collect()
    }

    /// The same for the level picked.
    pub(super) fn picked(&self, level: u8, pogo: bool) -> Entry {
        Entry {
            level,
            pogo,
            ..self.clone()
        }
    }

    pub(super) fn patch(&self) -> Patch {
        let mut writes = self.release.writes(self.level);
        if let (true, Some(at)) = (self.pogo, self.release.pogo) {
            writes.push((at, vec![1]));
        }
        if self.kept.is_some_and(|kept| self.level > kept) {
            writes.push(self.release.not_done());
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
    use std::path::{Path, PathBuf};

    use super::super::{How, LevelStart, Run, Start, apply, entry_with};
    use super::*;
    use crate::source::testutil::write_folder;
    use crate::{catalog, firing, patchfile, quicksave};

    fn keen1() -> &'static Game {
        catalog::game("keen1").unwrap()
    }

    /// v1.31, its load image anything.
    fn release(game: &str) -> Release {
        *RELEASES.iter().find(|r| r.game == game).unwrap()
    }

    /// An unpacked executable with nothing in it but its size.
    fn exe() -> Vec<u8> {
        let mut exe = vec![0u8; 0x20 + 0xA000];
        exe[..2].copy_from_slice(b"MZ");
        exe[8] = 2;
        exe
    }

    fn start(level: u8, pogo: bool) -> Start {
        Start::Level(LevelStart {
            level,
            difficulty: None,
            pogo,
            part: None,
            character: None,
        })
    }

    fn patch() -> Recipe {
        Recipe::Patch {
            patcher: "CK1PATCH.EXE".into(),
            patch: "MOD.PAT".into(),
            args: Vec::new(),
        }
    }

    /// The game in a folder, with `pat` as a mod's patch file.
    fn folder(pat: &str) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        write_folder(
            tmp.path(),
            &[("KEEN1.EXE", &exe()), ("MOD.PAT", pat.as_bytes())],
        );
        tmp
    }

    fn run(dir: &Path, recipe: &Recipe) -> Option<Run> {
        run_of(keen1(), dir, recipe)
    }

    fn run_of(game: &Game, dir: &Path, recipe: &Recipe) -> Option<Run> {
        let stack = Stack {
            own: dir,
            base: None,
            install: None,
            own_files: false,
        };
        entry_with(game, recipe, &stack, &|id, _| Some(release(id)))
    }

    #[test]
    fn the_level_picked_is_written_into_the_game() {
        let tmp = folder("");
        let run = run(tmp.path(), &Recipe::Episode).unwrap();
        assert_eq!(run.shown.levels, (1..=16).collect::<Vec<u8>>());
        assert_eq!(run.args(start(5, false)), Some(vec![]));
        assert_eq!(run.args(start(17, false)), None);
        assert_eq!(run.args(Start::World), None);
        let five = run.clone().picked(start(5, true));
        assert_ne!(
            five.fingerprint(),
            run.picked(start(5, false)).fingerprint()
        );
        apply(keen1(), &Recipe::Episode, tmp.path(), &five).unwrap();
        let exe = fs::read(tmp.path().join("KEEN1.EXE")).unwrap();
        let at = |offset: usize, len: usize| &exe[0x20 + offset..0x20 + offset + len];
        assert_eq!(
            at(0x7EA9, 14),
            [
                0x74, 0x03, 0xE9, 0xA7, 0x01, // je 7EAEh; jmp 8055h
                0xC7, 0x06, 0xC0, 0x6E, 5, 0, // mov [6EC0h], 5
                0xE9, 0x1C, 0x01, // jmp 7FD3h
            ]
        );
        assert_eq!(
            at(0x9076, 18),
            [
                0xEB, 0x00, // jmp 9078h, then 9081h
                0x2E, 0xC6, 0x06, 0x77, 0x90, 0x09, // mov byte cs:[9077h], 9
                0xE9, 0xFF, 0x01, // jmp 9280h
                0xB8, 0x67, 0x1D, 0x50, 0xE8, 0xD9, 0x81, // Quit("")
            ]
        );
        assert_eq!(at(0x900E, 1), [1]);
    }

    /// As Oddpie and Justice and Freedom ship the game.
    #[test]
    fn the_game_under_another_name() {
        let tmp = tempfile::tempdir().unwrap();
        write_folder(tmp.path(), &[("KEEN1.EXE", &exe()), ("Clones.EXE", &exe())]);
        let recipe = Recipe::Program {
            program: "Clones.EXE".into(),
            args: Vec::new(),
        };
        let five = run(tmp.path(), &recipe).unwrap().picked(start(5, false));
        apply(keen1(), &recipe, tmp.path(), &five).unwrap();
        let read = |name: &str| fs::read(tmp.path().join(name)).unwrap();
        assert_eq!(read("Clones.EXE")[0x20 + 0x7EA9 + 9], 5);
        assert_eq!(read("KEEN1.EXE"), exe());
    }

    #[test]
    fn keen_3_has_its_own_places_and_no_pogo() {
        let keen3 = catalog::game("keen3").unwrap();
        let tmp = tempfile::tempdir().unwrap();
        write_folder(tmp.path(), &[("KEEN3.EXE", &exe())]);
        let run = run_of(keen3, tmp.path(), &Recipe::Episode).unwrap();
        let picked = run.clone().picked(start(16, true));
        apply(keen3, &Recipe::Episode, tmp.path(), &picked).unwrap();
        let exe = fs::read(tmp.path().join("KEEN3.EXE")).unwrap();
        let at = |offset: usize, len: usize| &exe[0x20 + offset..0x20 + offset + len];
        assert_eq!(
            at(0x8C54, 14),
            [
                0x74, 0x03, 0xE9, 0xBB, 0x01, // je 8C59h; jmp 8E14h
                0xC7, 0x06, 0xEC, 0x70, 16, 0, // mov [70ECh], 16
                0xE9, 0x41, 0x01, // jmp 8DA3h
            ]
        );
        assert_eq!(
            at(0x9952, 18),
            [
                0xEB, 0x00, // jmp 9954h, then 995Dh
                0x2E, 0xC6, 0x06, 0x53, 0x99, 0x09, // mov byte cs:[9953h], 9
                0xE9, 0x07, 0x02, // jmp 9B64h
                0xB8, 0x47, 0x22, 0x50, 0xE8, 0x5B, 0x78, // Quit("")
            ]
        );
        let written = exe[0x20..].iter().filter(|b| **b != 0).count();
        let ours: usize = [at(0x8C54, 14), at(0x9952, 18)]
            .iter()
            .map(|c| c.iter().filter(|b| **b != 0).count())
            .sum();
        assert_eq!(written, ours, "nothing for the pogo");
    }

    #[test]
    fn a_patch_file_gets_the_level() {
        // In a section only where the file has some: old patchers stop there.
        let tmp = folder("%ext ck1\n%patch $9100 $90\n%end\n");
        let run = run(tmp.path(), &patch()).unwrap().picked(start(2, false));
        apply(keen1(), &patch(), tmp.path(), &run).unwrap();
        let text = fs::read_to_string(tmp.path().join("MOD.PAT")).unwrap();
        assert!(text.contains("\n# One level"), "{text}");
        assert!(!text.contains("%version"), "{text}");
        assert!(text.contains("%patch $7EA9 $74 $03 $E9 $A7 $01 $C7 $06 $C0 $6E $02 $00"));
        assert!(!text.contains("$900E"));
        assert!(text.ends_with("%end\n"));

        let tmp = folder("%ext ck1\n%version 1.1\n%patch $9100 $90\n%end\n");
        let run = self::run(tmp.path(), &patch()).unwrap();
        apply(keen1(), &patch(), tmp.path(), &run).unwrap();
        let text = fs::read_to_string(tmp.path().join("MOD.PAT")).unwrap();
        assert!(text.contains("\n%version 1.31\n# One level"), "{text}");
    }

    #[test]
    fn not_where_a_mod_changes_the_places() {
        for at in ["$7AB1", "$7EA9", "$7EB0 $EB", "$7FE3", "$8055", "$9084"] {
            let tmp = folder(&format!("%ext ck1\n%patch {at} $90\n"));
            assert_eq!(run(tmp.path(), &patch()), None, "{at}");
        }
        // The "Keens left" window and the wait with it, playing done levels
        // again, the sound going in, how the level's end is judged, a new
        // game's start values, the title's speed and how long it stays are
        // the mod's business.
        for at in [
            "$7E99", "$7EB2", "$7FCA", "$7FD3", "$8020", "$9002", "$9080", "$9086",
        ] {
            let tmp = folder(&format!("%ext ck1\n%patch {at} $90\n"));
            assert!(run(tmp.path(), &patch()).is_some(), "{at}");
        }
    }

    /// `KEENn.EXE` with the game's code that writes a level down as done.
    fn exe_with_done(r: &Release) -> Vec<u8> {
        let mut exe = exe();
        exe[0x20 + r.done..][..8].copy_from_slice(&[0xD1, 0xE3, 0xC7, 0x87, 0xA4, 0xAA, 1, 0]);
        exe
    }

    /// The levels the game has no room for as done start too where it's
    /// known how they would be written down.
    #[test]
    fn levels_above_16_where_done_is_kept_as_known() {
        let last = |game: &str, pat: &str| {
            let tmp = tempfile::tempdir().unwrap();
            let name = format!("KEEN{}.EXE", &game[4..]);
            let exe = exe_with_done(&release(game));
            write_folder(
                tmp.path(),
                &[(name.as_str(), &exe), ("MOD.PAT", pat.as_bytes())],
            );
            let game = catalog::game(game).unwrap();
            let run = run_of(game, tmp.path(), &patch()).unwrap();
            let levels = run.shown.levels.clone();
            let last = *levels.last().unwrap();
            assert_eq!(levels, (1..=last).collect::<Vec<u8>>());
            assert_eq!(run.args(start(last, false)), Some(vec![]));
            assert_eq!(run.args(start(last + 1, false)), None);
            // What's written over "done" for a level, if anything is.
            let over = |level: u8| {
                let How::Entry(entry) = &run.clone().picked(start(level, false)).how else {
                    panic!("not an entry");
                };
                let at = entry.release.done + 2;
                let writes = entry.patch().writes;
                writes.into_iter().find(|w| w.0 == at).map(|w| w.1)
            };
            let kept = (1..=last).take_while(|&n| over(n).is_none()).count();
            for n in kept as u8 + 1..=last {
                assert_eq!(over(n), Some(vec![NOP; 6]), "{n}");
            }
            (last, kept)
        };
        assert_eq!(last("keen1", "%ext ck1\n"), (99, 16));
        assert_eq!(last("keen2", "%ext ck2\n"), (99, 16));
        assert_eq!(last("keen3", "%ext ck3\n"), (99, 16));
        // Art Pass Competition and others, and Keen Is At It Again!: "done"
        // in a byte per level, with room for 32.
        let nops = "$90 $90 $C6 $87 $A5 $AA $01 $90";
        let bh = "$B7 $00 $C6 $87 $AAA5W $01 $90";
        for (game, at, code) in [
            ("keen1", "$8013", nops),
            ("keen1", "$8013", bh),
            ("keen2", "$8412", nops),
            ("keen3", "$8DE1", nops),
        ] {
            let pat = format!("%ext ck{}\n%patch {at} {code}\n", &game[4..]);
            assert_eq!(last(game, &pat), (99, 32), "{pat}");
        }
        for other in [
            // Elsewhere, still doubled, words, or another way to get there.
            "%patch $8013 $90 $90 $C6 $87 $A6 $AA $01 $90",
            "%patch $8013 $D1 $E3 $C6 $87 $A5 $AA $01 $90",
            "%patch $8013 $90 $90",
            "%patch $8013 $90 $90 $C6 $87 $A5 $AA $01 $90\n%patch $8003 $90",
            "%patch $8003 $90",
        ] {
            let pat = format!("%ext ck1\n{other}\n");
            assert_eq!(last("keen1", &pat), (16, 16), "{other}");
        }
    }

    /// A.R.'s Keen 1 Levelpack: level files alone, up to 84.
    #[test]
    fn a_level_above_16_isnt_written_down_as_done() {
        let r = release("keen1");
        let tmp = tempfile::tempdir().unwrap();
        write_folder(tmp.path(), &[("KEEN1.EXE", &exe_with_done(&r))]);
        let run = run(tmp.path(), &Recipe::Episode).unwrap();
        let picked = run.picked(start(84, false));
        apply(keen1(), &Recipe::Episode, tmp.path(), &picked).unwrap();
        let exe = fs::read(tmp.path().join("KEEN1.EXE")).unwrap();
        assert_eq!(exe[0x20 + 0x7EA9 + 9], 84);
        assert_eq!(
            exe[0x20 + r.done..][..8],
            [0xD1, 0xE3, NOP, NOP, NOP, NOP, NOP, NOP]
        );
    }

    /// The folder of each release in `.local/games/versions`.
    const SHIPPED: &[(&str, &str)] = &[
        ("keen1", "Commander Keen 1 v1.31"),
        ("keen2", "Commander Keen 2 v.1.31"),
        ("keen3", "Commander Keen 3 v1.31"),
        ("keen1", "Commander Keen 1 v1.32"),
        ("keen1", "Commander Keen 1 v1.34"),
        ("keen2", "Commander Keen 2 v1.32"),
        ("keen3", "Commander Keen 3 v1.32"),
    ];

    fn shipped(folder: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../.local/games/versions")
            .join(folder)
    }

    /// Every release has the code where the table says.
    ///
    /// `cargo test --lib new_levels::vorticons -- --ignored`
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn releases_as_shipped() {
        assert_eq!(SHIPPED.len(), RELEASES.len());
        for (game, folder) in SHIPPED {
            let exe = shipped(folder).join(format!("KEEN{}.EXE", &game[4..]));
            let image = patchfile::image(&exe).unwrap();
            let r = identify(game, &image).unwrap_or_else(|| panic!("{folder} unknown"));
            assert!(folder.ends_with(r.version), "{folder}");
            // No write touches a word DOS relocates.
            let whole = keen_graphics::unpack_exe(&fs::read(&exe).unwrap()).unwrap();
            let word = |at: usize| usize::from(u16::from_le_bytes([whole[at], whole[at + 1]]));
            for i in 0..word(6) {
                let entry = word(0x18) + i * 4;
                let at = word(entry + 2) * 16 + word(entry);
                let hit = |(to, bytes): &(usize, Vec<u8>)| at + 1 >= *to && at < to + bytes.len();
                let writes = r.writes(16).into_iter().chain([r.not_done()]);
                assert!(!writes.into_iter().any(|w| hit(&w)), "{folder}: {at:04X}");
            }
            // movedata(introscn + 7, .., 4000) to gotoxy(1, 21), then the
            // extension
            if let Some((at, after)) = r.greeting {
                assert_eq!(image[at..at + 4], [0xB8, 0xA0, 0x0F, 0x50]);
                assert_eq!(image[after - 3..after], [0x83, 0xC4, 4]);
                assert_eq!(image[after], 0xB8);
                assert_eq!(image[after + 4..after + 6], [0xFF, 0x36]);
                assert!(after - at - 2 < 0x80);
            }
            // Keen 1's pogo: mov [gamestate.gotPogo], 0
            if let Some(at) = r.pogo {
                assert_eq!(image[at - 4..at - 2], [0xC7, 0x06], "{folder}");
                assert_eq!(image[at..at + 2], [0, 0], "{folder}");
            }
            // Where the jump or call at `at` leads.
            let leads = |at: usize, op: u8| {
                assert_eq!(image[at], op, "{folder}: {at:04X}");
                let by = u16::from_le_bytes([image[at + 1], image[at + 2]]);
                usize::from((at as u16 + 3).wrapping_add(by))
            };
            let (menu, world) = (leads(r.demo, 0xE8), leads(r.demo + 3, 0xE8));
            assert_eq!(image[r.demo + 6..r.demo + 8], [0xEB, 0xF8]);
            assert!((menu..menu + 0x100).contains(&r.title), "{folder}");
            assert!((world..world + 0x600).contains(&r.wait), "{folder}");
            // cmp [exitcode], 0; je +3; jmp, or jne past more than we write
            let exitcode = [0x83, 0x7E, image[r.wait + 2], 0];
            assert_eq!(image[r.wait..r.wait + 4], exitcode);
            match image[r.wait + 4] {
                0x74 => assert_eq!(image[r.wait + 5..r.wait + 7], [3, 0xE9]),
                op => assert!(op == 0x75 && (12..0x80).contains(&image[r.wait + 5])),
            }
            // PlaySound(WLDENTERSND); LevelLoop(LevelNumber & 0xFF)
            let number = r.level_number.to_le_bytes();
            assert_eq!(image[r.enter..r.enter + 4], [0xB8, 3, 0, 0x50]);
            leads(r.enter + 4, 0xE8);
            let argument = r.enter + if image[r.enter + 7] == 0x59 { 8 } else { 9 };
            assert_eq!(image[argument..argument + 3], [0xA1, number[0], number[1]]);
            // cmp [exitcode], 0; je
            assert_eq!(image[r.judged - 6..r.judged - 2], exitcode);
            assert_eq!(image[r.judged - 2], 0x74);
            // mov bx, [LevelNumber]; shl bx, 1; mov word [bx + table], 1.
            // The lives come after the table's 17 words (from level 0 on).
            let done = &image[r.done - 4..r.done + 8];
            assert_eq!(
                done[..8],
                [0x8B, 0x1E, number[0], number[1], 0xD1, 0xE3, 0xC7, 0x87]
            );
            assert_eq!(done[10..], [1, 0], "{folder}");
            let table = u16::from_le_bytes([done[8], done[9]]);
            let lives = (table + 34).to_le_bytes();
            let dec = [0xFF, 0x0E, lives[0], lives[1]];
            assert!(
                image[r.done..r.scores].windows(4).any(|w| w == dec),
                "{folder}"
            );
            leads(r.scores, 0xE8);
            assert_eq!(image[r.scores + 8], 0xC3, "{folder}");
            // The title loop's `cyclespeed` and `EGApage`, after the last
            // loop over the levels.
            assert_eq!(image[r.title - 2], 0x7C, "{folder}");
            assert_eq!(image[r.title..r.title + 2], [0xC7, 0x06]);
            assert_eq!(image[r.title + 6..r.title + 8], [0xC7, 0x06]);
            assert_eq!(
                image[r.menu_end..r.menu_end + 6],
                [0x5F, 0x5E, 0x8B, 0xE5, 0x5D, 0xC3]
            );
            // Quit goes to text mode; the string is empty.
            assert_eq!(
                image[r.quit + 7..r.quit + 12],
                [0xB8, 3, 0, 0xCD, 0x10],
                "{folder}"
            );
            assert_eq!(image[0], 0xBA);
            let data = usize::from(u16::from_le_bytes([image[1], image[2]])) * 16;
            assert_eq!(image[data + usize::from(r.empty)], 0, "{folder}");
        }
    }

    /// The three patches together: each byte one writes stays as it wrote
    /// it, and `WorldMap`'s call stays where QuickLoad looks for it.
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn beside_quicksave_and_firing() {
        for (id, folder) in SHIPPED {
            let game = catalog::game(id).unwrap();
            let name = format!("KEEN{}.EXE", &id[4..]);
            let exe = shipped(folder).join(&name);
            let original = patchfile::image(&exe).unwrap();
            let with = |change: &dyn Fn(&Path)| {
                let tmp = tempfile::tempdir().unwrap();
                fs::copy(&exe, tmp.path().join(&name)).unwrap();
                change(tmp.path());
                patchfile::image(&tmp.path().join(&name)).unwrap()
            };
            let episode = &Recipe::Episode;
            let fire = |dir: &Path| {
                firing::apply(game, episode, dir, firing::SPACE).unwrap();
            };
            let save = |dir: &Path| {
                quicksave::apply(game, episode, dir).unwrap();
            };
            // Planned, as for a launch, from the files without the others.
            let stack = Stack {
                own: &shipped(folder),
                base: None,
                install: None,
                own_files: false,
            };
            let run = super::super::any_level(game, episode, &stack).unwrap();
            // Above 16, for the write over "done" as well.
            let run = run.picked(start(84, true));
            let level = |dir: &Path| apply(game, episode, dir, &run).unwrap();
            let alone = [with(&fire), with(&save), with(&level)];
            // As a launch does it: ours last.
            let all = with(&|dir| {
                fire(dir);
                save(dir);
                level(dir);
            });
            for (i, was) in original.iter().enumerate() {
                let written: Vec<u8> = alone.iter().map(|a| a[i]).filter(|b| b != was).collect();
                assert!(written.len() < 2, "{folder}: {i:04X} written twice");
                assert_eq!(all[i], *written.first().unwrap_or(was), "{folder}: {i:04X}");
            }
            let r = identify(id, &original).unwrap();
            for one in &alone {
                assert!(*one != original, "{folder}: a patch didn't fit");
            }
            assert_eq!(all[r.demo..r.demo + 8], original[r.demo..r.demo + 8]);
        }
    }
}
