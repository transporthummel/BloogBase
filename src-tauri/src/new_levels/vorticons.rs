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
//! (`tests::beside_quicksave_and_firing`).

use super::{Files, Patch, Stack};
use crate::catalog::Game;
use crate::custom_patches::{self, CustomStatus};
use crate::detect::sha256_hex;
use crate::patchfile::apply_writes;
use crate::recipe::Recipe;

/// The levels whose "done" the game keeps; a higher number would write
/// past them, into Keen's lives and ammo.
const LEVELS: std::ops::RangeInclusive<u8> = 1..=16;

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
    /// `WorldMap` after `FadeIn`: `cmp [exitcode], 0; je +3; jmp …`, then
    /// the wait.
    wait: usize,
    /// Going into the level chosen, from its sound on. Not from the look at
    /// whether it's done, before that: many mods let done levels be played
    /// again.
    enter: usize,
    /// `WorldMap`: `call CheckHighScore` and the end.
    scores: usize,
    /// `MenuLoop`: the title's loop, after a new game's start values.
    title: usize,
    /// `MenuLoop`: the end.
    menu_end: usize,
    quit: usize,
    /// Keen 1: as [`super::release::Release::pogo`].
    pogo: Option<usize>,
    /// Data: `LevelNumber`, and an empty string for `Quit`.
    level_number: u16,
    empty: u16,
}

const RELEASES: &[Release] = &[Release {
    game: "keen1",
    image: "f2a38bf36ac19dba85fd6335b1c9fc0dea0a15647a3b0c0257f109c10df3400a",
    version: "1.31",
    demo: 0x7AAE,
    wait: 0x7EA5,
    enter: 0x7FD3,
    scores: 0x8055,
    title: 0x9076,
    menu_end: 0x9280,
    quit: 0x1261,
    pogo: Some(0x900E),
    level_number: 0x6EC0,
    empty: 0x1D67,
}];

/// The release of `game` whose load image `image` is.
pub(super) fn identify(game: &str, image: &[u8]) -> Option<Release> {
    let hash = sha256_hex(image);
    RELEASES
        .iter()
        .find(|r| r.game == game && r.image == hash)
        .copied()
}

/// A level started this way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    release: Release,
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
        vec![(self.wait + 7, wait), (self.title, title)]
    }

    /// The code that has to be as the release has it: what's written over,
    /// and what such a run goes through around it.
    fn untouched(&self) -> [std::ops::Range<usize>; 7] {
        [
            self.demo..self.demo + 8,
            // Not `ShowLives` before it, which many mods take out.
            self.wait..self.wait + 18,
            // To the switch on how the level ended.
            self.enter..self.enter + 0x2D,
            self.scores..self.scores + 9,
            // But for the title's `cyclespeed`, which many mods set.
            self.title..self.title + 6,
            self.title + 12..self.title + 18,
            self.menu_end..self.menu_end + 6,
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
        if !release.untouched().into_iter().all(same) {
            return None;
        }
        let entry = Entry {
            release,
            level: *LEVELS.start(),
            pogo: false,
        };
        let status = custom_patches::status(game, recipe, &dirs, &entry.patch().lines());
        (status == CustomStatus::Applied).then_some(entry)
    }

    pub(super) fn levels() -> Vec<u8> {
        LEVELS.collect()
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

    use super::super::{LevelStart, Run, Start, apply, entry_with};
    use super::*;
    use crate::source::testutil::write_folder;
    use crate::{catalog, firing, patchfile, quicksave};

    fn keen1() -> &'static Game {
        catalog::game("keen1").unwrap()
    }

    /// v1.31, its load image anything.
    fn release() -> Release {
        RELEASES[0]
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
        let stack = Stack {
            own: dir,
            base: None,
            install: None,
            own_files: false,
        };
        entry_with(keen1(), recipe, &stack, &|_, _| Some(release()))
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
        // jmp 8055h; mov [6EC0h], 5; jmp 7FD3h
        assert_eq!(
            at(0x7EAC, 11),
            [0xA7, 0x01, 0xC7, 0x06, 0xC0, 0x6E, 5, 0, 0xE9, 0x1C, 0x01]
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

    #[test]
    fn a_patch_file_gets_the_level() {
        // In a section only where the file has some: old patchers stop there.
        let tmp = folder("%ext ck1\n%patch $9100 $90\n%end\n");
        let run = run(tmp.path(), &patch()).unwrap().picked(start(2, false));
        apply(keen1(), &patch(), tmp.path(), &run).unwrap();
        let text = fs::read_to_string(tmp.path().join("MOD.PAT")).unwrap();
        assert!(text.contains("\n# One level"), "{text}");
        assert!(!text.contains("%version"), "{text}");
        assert!(text.contains("%patch $7EAC $A7 $01 $C7 $06 $C0 $6E $02 $00"));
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
        for at in ["$7AB1", "$7EB0", "$7FE3", "$8055", "$9084"] {
            let tmp = folder(&format!("%ext ck1\n%patch {at} $90\n"));
            assert_eq!(run(tmp.path(), &patch()), None, "{at}");
        }
        // The "Keens left" window, playing done levels again, how the level's
        // end is judged, a new game's start values and the title's speed are
        // the mod's business.
        for at in ["$7E99", "$7FCA", "$8020", "$9002", "$9080"] {
            let tmp = folder(&format!("%ext ck1\n%patch {at} $90\n"));
            assert!(run(tmp.path(), &patch()).is_some(), "{at}");
        }
    }

    /// The folder of each release in `.local/games/versions`.
    const SHIPPED: &[(&str, &str)] = &[("keen1", "Commander Keen 1 v1.31")];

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
            // cmp [exitcode], 0; je +3; jmp
            let exitcode = image[r.wait + 2];
            assert_eq!(
                image[r.wait..r.wait + 7],
                [0x83, 0x7E, exitcode, 0, 0x74, 3, 0xE9]
            );
            // PlaySound(WLDENTERSND); LevelLoop(LevelNumber & 0xFF)
            let number = r.level_number.to_le_bytes();
            assert_eq!(image[r.enter..r.enter + 4], [0xB8, 3, 0, 0x50]);
            assert_eq!(
                image[r.enter + 9..r.enter + 12],
                [0xA1, number[0], number[1]]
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
            let run = run.picked(start(3, true));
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
            for one in &alone {
                assert!(*one != original, "{folder}: a patch didn't fit");
            }
            let r = identify(id, &original).unwrap();
            assert_eq!(all[r.demo..r.demo + 8], original[r.demo..r.demo + 8]);
        }
    }
}
