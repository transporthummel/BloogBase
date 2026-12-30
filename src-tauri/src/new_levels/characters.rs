//! Any one level of a mod whose menu asks who plays, started on its own. The
//! menu puts the patch file together before it runs the patcher: that of the
//! character picked, and one for all of them (`patchfile::patch_text`). A run
//! here does the same, past the menu, with what Keen 4-6 need for a level
//! (`galaxy`) in the character's.

use std::fs;
use std::path::Path;

use super::galaxy::{self, Program};
use super::{Patch, Stack, write_patch};
use crate::catalog::Game;
use crate::custom_patches::{self, CustomStatus};
use crate::detect::sha256_hex;
use crate::error::{Error, Result};
use crate::patchfile::{self, Files, apply_writes};
use crate::recipe::Recipe;

/// A menu that asks who plays.
struct Menu {
    /// The SHA-256 of its program, in each version of the mod.
    programs: &'static [&'static str],
    patcher: &'static str,
    characters: &'static [Character],
}

#[derive(Debug, PartialEq, Eq)]
struct Character {
    /// As the player and the frontend know them.
    name: &'static str,
    patch: &'static str,
    /// The menu writes the name in place of this one.
    instead_of: Option<&'static str>,
    /// Levels made for another one.
    not: &'static [u8],
}

const MENUS: &[Menu] = &[
    // The Prisoner's Dilemma v1.1 and v1.0. Keen starts Rick's levels five
    // tiles lower than he does: 9 and 14 end at once, in 15 he dies at once,
    // over and over. 8, 11 and 13 are Keen's, though Rick could start them.
    Menu {
        programs: &[
            "48d3190981f877a93b238452ee0ae0eaf1b16ccf9c69396cd719ff8dafdeec9b",
            "6ef59abefaf0156564e9207529af80a3da1f6005f79c65d2380852a4198e588f",
        ],
        patcher: "CK6PATCH.EXE",
        characters: &[
            Character {
                name: "Keen",
                patch: "PATCH1.CK6",
                instead_of: None,
                not: &[9, 14, 15],
            },
            Character {
                name: "Rick",
                patch: "PATCH2.CK6",
                instead_of: Some("Keen"),
                not: &[8, 11, 13],
            },
        ],
    },
];

/// The patch file put together. Not by the name the menu gives it: its last
/// one is in the profile's `state/`, over this one.
const PATCH: &str = "ONELEVEL.CK6";

/// What one of the characters can start, and what that writes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Side {
    character: &'static Character,
    levels: Vec<u8>,
    exit: Patch,
}

/// A level started this way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    patcher: &'static str,
    sides: Vec<Side>,
    /// Who plays, in `sides`.
    picked: usize,
}

impl Entry {
    /// For the menu `recipe` runs from `stack`; `None` where it isn't one
    /// known, or the game not a release a level can be started in.
    pub(super) fn new(game: &Game, recipe: &Recipe, stack: &Stack) -> Option<Entry> {
        Entry::with(game, recipe, stack, &sha256_hex, &|game, image| {
            galaxy::identify(game, image).copied()
        })
    }

    /// [`Entry::new`], with `hash` of the menu and `identify` telling the
    /// release.
    fn with(
        game: &Game,
        recipe: &Recipe,
        stack: &Stack,
        hash: &dyn Fn(&[u8]) -> String,
        identify: &dyn Fn(&str, &[u8]) -> Option<galaxy::Release>,
    ) -> Option<Entry> {
        let Recipe::Program { program, .. } = recipe else {
            return None;
        };
        let dirs = stack.dirs();
        let files = Files(&dirs);
        let hash = hash(&fs::read(files.find(program)?).ok()?);
        let menu = MENUS.iter().find(|m| m.programs.contains(&&*hash))?;
        files.find(menu.patcher)?;
        let original = patchfile::image(&files.episode_exe(game)?)?;
        let takes = |lines: &str| {
            custom_patches::status(game, recipe, &dirs, lines) == CustomStatus::Applied
        };
        let sides = menu.characters.iter().map(|character| {
            let text = put_together(recipe, character, &files)?;
            let release = identify(&game.id, &original)?;
            let mut image = original.clone();
            apply_writes(&mut image, &text, &files, release.patch_version?);
            let program = Program::of(game, release, original.clone(), image, Some(text), &takes)?;
            // Neither release needs more than what goes with every level.
            if program.number.is_some() || program.scores.is_some() {
                return None;
            }
            let mut levels = program.levels(game);
            // Level 0 is the world map in these mods.
            levels.retain(|n| *n != 0 && !character.not.contains(n));
            Some(Side {
                character,
                levels,
                exit: program.exit,
            })
        });
        Some(Entry {
            patcher: menu.patcher,
            sides: sides.collect::<Option<_>>()?,
            picked: 0,
        })
    }

    /// Those any of the characters can start.
    pub(super) fn levels(&self) -> Vec<u8> {
        let mut levels: Vec<u8> = self.sides.iter().flat_map(|s| s.levels.clone()).collect();
        levels.sort_unstable();
        levels.dedup();
        levels
    }

    /// Who can start `level`.
    pub(super) fn characters(&self, level: u8) -> Vec<String> {
        self.sides
            .iter()
            .filter(|s| s.levels.contains(&level))
            .map(|s| s.character.name.to_string())
            .collect()
    }

    /// The same for `level` as `character`, the first who can if none is
    /// given; `None` if that one can't.
    pub(super) fn picked(&self, level: u8, character: Option<&str>) -> Option<Entry> {
        let picked = self.sides.iter().position(|s| {
            s.levels.contains(&level) && character.is_none_or(|name| name == s.character.name)
        })?;
        Some(Entry {
            picked,
            ..self.clone()
        })
    }

    /// What runs instead of the menu.
    pub(super) fn recipe(&self) -> Recipe {
        Recipe::Patch {
            patcher: self.patcher.into(),
            patch: PATCH.into(),
            args: Vec::new(),
        }
    }

    /// Writes the patch file into `dir`, where the character's has what else
    /// goes into the game (QuickSave, custom patches) already.
    pub(super) fn apply(&self, game: &Game, menu: &Recipe, dir: &Path) -> Result<()> {
        let dirs = [dir];
        let files = Files(&dirs);
        let side = &self.sides[self.picked];
        let own = Recipe::Patch {
            patcher: self.patcher.into(),
            patch: side.character.patch.into(),
            args: Vec::new(),
        };
        write_patch(game, &own, &files, &side.exit)?;
        let text = put_together(menu, side.character, &files)
            .ok_or_else(|| Error::NotFound(side.character.patch.into()))?;
        fs::write(dir.join(PATCH), text)?;
        Ok(())
    }
}

/// The patch file as the `menu` puts it together for `character`.
fn put_together(menu: &Recipe, character: &Character, files: &Files) -> Option<String> {
    let text = patchfile::patch_text(menu, &files.find(character.patch)?, files)?;
    Some(match character.instead_of {
        Some(name) => text.replace(name, character.name),
        None => text,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{How, LevelDifficulty, LevelStart, Run, Start, any_level, one_of};
    use super::*;
    use crate::source::testutil::write_folder;
    use crate::{catalog, quicksave};

    fn keen6() -> &'static Game {
        catalog::game("keen6").unwrap()
    }

    fn menu(program: &str) -> Recipe {
        Recipe::Program {
            program: program.into(),
            args: Vec::new(),
        }
    }

    fn start(level: u8, character: Option<&str>) -> Start {
        Start::Level(LevelStart {
            level,
            difficulty: Some(LevelDifficulty::Hard),
            pogo: false,
            part: None,
            character: character.map(str::to_string),
        })
    }

    fn run() -> Run {
        let side = |character, levels: &[u8]| Side {
            character,
            levels: levels.to_vec(),
            exit: Patch {
                writes: vec![(4, vec![0xAB])],
                version: Some("1.4"),
                note: "Ends",
            },
        };
        let [keen, rick] = MENUS[0].characters else {
            panic!("two characters");
        };
        let entry = Entry {
            patcher: MENUS[0].patcher,
            sides: vec![side(keen, &[1, 8]), side(rick, &[1, 9])],
            picked: 0,
        };
        Run {
            shown: one_of(entry.levels()),
            how: How::Character(entry),
            part: None,
        }
    }

    #[test]
    fn only_who_can_play_a_level_starts_it() {
        let run = run();
        assert_eq!(run.shown.levels, [1, 8, 9]);
        assert_eq!(run.characters(1), ["Keen", "Rick"]);
        assert_eq!(run.characters(9), ["Rick"]);
        let args = |level, who| run.args(start(level, who));
        let started = |level: &str| Some(vec!["/TEDLEVEL".into(), level.into(), "hard".into()]);
        assert_eq!(args(1, Some("Rick")), started("1"));
        assert_eq!(args(9, None), started("9"));
        assert_eq!(args(9, Some("Keen")), None);
        assert_eq!(args(1, Some("Craig")), None);
        assert_eq!(args(2, None), None);
        assert_eq!(run.args(Start::World), None);
    }

    #[test]
    fn the_patch_file_is_put_together_past_the_menu() {
        let menu = menu("MENU.EXE");
        for (level, who, first, name) in [
            (1, None, "keen.ck6", "Keen"),
            (1, Some("Rick"), "rick.ck6", "Rick"),
            (9, None, "rick.ck6", "Rick"),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            write_folder(
                tmp.path(),
                &[
                    ("MENU.EXE", b"patch1.ck6\0patch3.ck6\0patch2.ck6\0"),
                    ("patch1.ck6", b"%ext ck6\n%audio keen.ck6\n"),
                    ("patch2.ck6", b"%ext ck6\n%audio rick.ck6\n"),
                    ("patch3.ck6", b"%patch $9 \"Keen\" $00\n%end\n"),
                ],
            );
            let run = run().picked(start(level, who));
            super::super::apply(keen6(), &menu, tmp.path(), &run).unwrap();
            assert_eq!(
                run.recipe(&menu).unwrap().command().unwrap(),
                "CK6PATCH.EXE ONELEVEL.CK6"
            );
            let text = fs::read_to_string(tmp.path().join("ONELEVEL.CK6")).unwrap();
            let expected = format!(
                "%ext ck6\n%audio {first}\n\n# Ends, added by BloogBase\n%patch $0004 $AB\n\n\
                 %patch $9 \"{name}\" $00\n%end\n"
            );
            assert_eq!(text, expected);
        }
    }

    /// Each version of the mods known: who can start which levels, and that
    /// the patch file has all the menu's has, QuickSave and what the level
    /// needs. `KEEN_OUT`, a folder, gets the files of both, to play them.
    ///
    /// `cargo test --lib new_levels::characters -- --ignored`
    #[test]
    #[ignore = "needs the index's cached downloads and the games"]
    fn as_shipped() {
        let local = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.local");
        for (archive, program) in [
            (
                "8e250a1bd43df6101124f9a0138fb0d38e44aa3a660041bf3667ccc41e8f887e",
                "DILEMMA.EXE",
            ),
            (
                "4a4f0fb8d5d75b5c16fced2f0111e765ad4179be177122e23b0f7a8bdeb68352",
                "CK6start.EXE",
            ),
        ] {
            let zip = local.join(format!("mods/index-cache/{archive}.zip"));
            let mut zip = zip::ZipArchive::new(fs::File::open(zip).unwrap()).unwrap();
            for character in MENUS[0].characters {
                let tmp = tempfile::tempdir().unwrap();
                let dir = tmp.path();
                for i in 0..zip.len() {
                    let mut file = zip.by_index(i).unwrap();
                    let name = file.enclosed_name().unwrap();
                    if file.is_file() {
                        let mut out =
                            fs::File::create(dir.join(name.file_name().unwrap())).unwrap();
                        std::io::copy(&mut file, &mut out).unwrap();
                    }
                }
                fs::copy(
                    local.join("games/versions/Commander Keen 6 v1.4/KEEN6.EXE"),
                    dir.join("KEEN6.EXE"),
                )
                .unwrap();
                let recipe = menu(program);
                let played = |text: &str| {
                    let mut image = patchfile::image(&dir.join("KEEN6.EXE")).unwrap();
                    apply_writes(&mut image, text, &Files(&[dir]), "1.4");
                    image
                };
                let together = || put_together(&recipe, character, &Files(&[dir])).unwrap();
                let before = played(&together());

                let stack = Stack {
                    own: dir,
                    base: None,
                    install: None,
                    own_files: true,
                };
                let run = any_level(keen6(), &recipe, &stack).unwrap();
                assert_eq!(run.shown.levels, (1..=18).collect::<Vec<u8>>());
                let own: Vec<u8> = (1..=18)
                    .filter(|&n| run.characters(n).iter().any(|c| c == character.name))
                    .collect();
                assert_eq!(own.len(), 18 - character.not.len());

                quicksave::apply(keen6(), &recipe, dir).unwrap();
                let mut expected = played(&together());
                assert_ne!(expected, before, "QuickSave");
                let run = run.picked(start(1, Some(character.name)));
                let How::Character(entry) = &run.how else {
                    panic!("{program} asks who plays");
                };
                for (at, bytes) in &entry.sides[entry.picked].exit.writes {
                    let range = *at..at + bytes.len();
                    assert_eq!(expected[range.clone()], before[range.clone()], "{at:04X}");
                    expected[range].copy_from_slice(bytes);
                }
                super::super::apply(keen6(), &recipe, dir, &run).unwrap();
                let text = fs::read_to_string(dir.join(PATCH)).unwrap();
                assert!(played(&text) == expected, "{program}, {}", character.name);

                if let Some(out) = std::env::var_os("KEEN_OUT") {
                    let out = Path::new(&out).join(format!("{program}-{}", character.name));
                    fs::create_dir_all(&out).unwrap();
                    for file in fs::read_dir(dir).unwrap() {
                        let file = file.unwrap();
                        fs::copy(file.path(), out.join(file.file_name())).unwrap();
                    }
                }
            }
        }
    }
}
