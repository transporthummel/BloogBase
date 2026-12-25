//! Keen Dreams v1.13 quits by running LOADSCN.EXE, which shows a farewell
//! screen from LAST.SHL. Mods that bring all their files but not that one
//! (Commander Keen Xmas 2010, Keen Dreams Plus, Keen Dreams Modette) end
//! with "Couldn't find executable LOADSCN.EXE". Where it's missing, the
//! launch's disposable copy of the game quits without it.

use std::fs;
use std::path::Path;

use crate::catalog::Game;
use crate::error::Result;
use crate::patchfile::{self, Files, Target, change_exe, targets, with_lines};
use crate::recipe::Recipe;

/// The program v1.13 runs last.
pub const PROGRAM: &str = "LOADSCN.EXE";

/// What patch files call the release in `%version`.
const VERSION: &str = "1.13";

/// `Quit` (`KD_MAIN.C`), offsets into the load image: `if (error && *error)`,
/// whose two jumps lead to LOADSCN.EXE's start, and the `exit(1)` before that.
const CHECK: (usize, [u8; 9]) = (
    0x39C0,
    [0x0B, 0xF6, 0x74, 0x3E, 0x80, 0x3C, 0x00, 0x74, 0x39],
);
const EXIT: (usize, [u8; 5]) = (0x39F7, [0xB8, 0x01, 0x00, 0x50, 0x9A]);

/// Both jumps, to that `exit(1)` instead.
const WRITES: [(usize, u8); 2] = [(0x39C3, 0x33), (0x39C8, 0x2E)];

/// Whether `game` may need this.
pub fn supports(game_id: &str) -> bool {
    game_id == "kdreams"
}

/// Has what `recipe` runs from `dir`, a disposable copy, quit without
/// LOADSCN.EXE if that's missing. Other releases, and mods that change the
/// place themselves, stay as they are. Returns whether anything changed.
pub fn apply(game: &Game, recipe: &Recipe, dir: &Path) -> Result<bool> {
    let dirs = [dir];
    let files = Files(&dirs);
    if !supports(&game.id) || files.find(PROGRAM).is_some() {
        return Ok(false);
    }
    let mut changed = false;
    for target in targets(game, recipe, &files) {
        let fits = patchfile::target_image(game, &target, &files, VERSION)
            .is_some_and(|image| has(&image, CHECK.0, &CHECK.1) && has(&image, EXIT.0, &EXIT.1));
        if !fits {
            continue;
        }
        match target {
            Target::Patch(path) => {
                let mut lines = format!("\n# Quits without {PROGRAM}, added by BloogBase\n");
                for (at, byte) in WRITES {
                    lines.push_str(&format!("%patch ${at:04X} ${byte:02X}\n"));
                }
                let text = fs::read(&path)?;
                fs::write(&path, with_lines(&text, &lines, VERSION, false))?;
            }
            Target::Exe(path) => change_exe(&path, |image| {
                for (at, byte) in WRITES {
                    image[at] = byte;
                }
            })?,
        }
        changed = true;
    }
    Ok(changed)
}

fn has(image: &[u8], at: usize, code: &[u8]) -> bool {
    image.get(at..at + code.len()) == Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;
    use crate::source::testutil::write_folder;

    const LINES: &str = "%patch $39C3 $33\n%patch $39C8 $2E\n";

    fn dreams() -> &'static Game {
        catalog::game("kdreams").unwrap()
    }

    /// An unpacked executable with nothing but the code looked at.
    fn exe() -> Vec<u8> {
        let mut image = vec![0u8; 0x4000];
        image[CHECK.0..CHECK.0 + 9].copy_from_slice(&CHECK.1);
        image[EXIT.0..EXIT.0 + 5].copy_from_slice(&EXIT.1);
        let mut exe = vec![0u8; 0x20];
        exe[..2].copy_from_slice(b"MZ");
        exe[8] = 2;
        exe.extend(image);
        exe
    }

    fn patch() -> Recipe {
        Recipe::Patch {
            patcher: "KDRPATCH.EXE".into(),
            patch: "MOD.PAT".into(),
            args: Vec::new(),
        }
    }

    /// The patch file of a mod after [`apply`], with `more` beside it.
    fn patched(exe: &[u8], pat: &str, more: &[(&str, &[u8])]) -> String {
        let tmp = tempfile::tempdir().unwrap();
        write_folder(
            tmp.path(),
            &[("KDREAMS.EXE", exe), ("MOD.PAT", pat.as_bytes())],
        );
        write_folder(tmp.path(), more);
        let changed = apply(dreams(), &patch(), tmp.path()).unwrap();
        let text = fs::read_to_string(tmp.path().join("MOD.PAT")).unwrap();
        assert_eq!(changed, text != pat);
        text
    }

    #[test]
    fn a_mod_without_loadscn_quits_without_it() {
        let pat = "%ext kdr\n%end\n";
        assert!(patched(&exe(), pat, &[]).contains(LINES));
        assert_eq!(patched(&exe(), pat, &[("loadscn.exe", b"MZ")]), pat);
        // Another release.
        assert_eq!(patched(&vec![0; 0x4020], pat, &[]), pat);
        // The mod sees to it itself.
        let own = "%ext kdr\n%patch $39C0 $B8 $01 $00\n%end\n";
        assert_eq!(patched(&exe(), own, &[]), own);
    }

    #[test]
    fn a_program_run_directly_is_changed() {
        let tmp = tempfile::tempdir().unwrap();
        write_folder(tmp.path(), &[("KDREAMS.EXE", &exe())]);
        assert!(apply(dreams(), &Recipe::Episode, tmp.path()).unwrap());
        let after = fs::read(tmp.path().join("KDREAMS.EXE")).unwrap();
        let mut want = exe();
        for (at, byte) in WRITES {
            want[0x20 + at] = byte;
        }
        assert_eq!(after, want);
        // Both jumps lead to `exit(1)`.
        assert_eq!(0x39C4 + 0x33, EXIT.0);
        assert_eq!(0x39C9 + 0x2E, EXIT.0);
    }

    /// `cargo test --lib farewell -- --ignored`
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn as_shipped() {
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../.local/games/versions/Keen Dreams v1.13 Shareware/KDREAMS.EXE");
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("KDREAMS.EXE");
        fs::copy(&shipped, &exe).unwrap();
        assert!(apply(dreams(), &Recipe::Episode, tmp.path()).unwrap());
        let (was, now) = (
            patchfile::image(&shipped).unwrap(),
            patchfile::image(&exe).unwrap(),
        );
        let changed: Vec<(usize, u8)> = (0..was.len())
            .filter(|&i| was[i] != now[i])
            .map(|i| (i, now[i]))
            .collect();
        assert_eq!(changed, WRITES);
    }
}
