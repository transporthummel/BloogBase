//! QuickSave and QuickLoad: F11 saves the running game in the last slot,
//! named QUICK, and F12 loads it again, with no menu and no questions. A
//! built-in patch of the games, like one-button firing: the keys call the
//! game's own save and load code, so the result is an ordinary save.
//!
//! For Keen 1 v1.31 and Keen 4 v1.4 EGA so far. Keen 1 saves and loads only
//! on the world map, as its own menu does. The code was written against
//! the reconstructed sources of the games (docs/patching.md).
//!
//! The patch goes only where the code is still as the episode shipped it,
//! read as DOS runs it: with the mod's patch file writes.

use std::fs;
use std::path::Path;

use keen_graphics::lzexe;

use crate::catalog::Game;
use crate::error::Result;
use crate::patchfile::{Files, Target, patch_exe, target_image, targets, with_lines};
use crate::recipe::Recipe;

/// Where a game or mod stands with the patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickSave {
    /// The code is as shipped; the patch fits.
    Patchable,
    /// The patch is already in.
    BuiltIn,
    /// The code isn't as the patch expects: another version, or a mod that
    /// changed it.
    Unavailable,
}

/// Bytes the patch changes, at an offset into the load image: as shipped,
/// and patched.
struct Site {
    offset: usize,
    original: &'static [u8],
    patched: &'static [u8],
    /// Where in `patched` a segment word starts that has to be relocated:
    /// a far call into another segment.
    segments: &'static [usize],
}

/// The patch for one version of an episode.
struct Patch {
    game: &'static str,
    /// The version as patch files call it.
    version: &'static str,
    sites: &'static [Site],
}

/// The most values the patcher takes in one `%patch` line; CKPatch stops at
/// longer ones with "Parameter is too long".
const MAX_VALUES: usize = 96;

impl Patch {
    /// The patch as patch file lines, relocated words as `RW` values.
    fn lines(&self) -> String {
        let mut out = String::from("\n# QuickSave (F11) and QuickLoad (F12), added by BloogBase\n");
        for site in self.sites {
            let mut at = 0;
            while at < site.patched.len() {
                out.push_str(&format!("%patch ${:04X}", site.offset + at));
                let mut values = 0;
                while at < site.patched.len() && values < MAX_VALUES {
                    if site.segments.contains(&at) {
                        let w = u16::from_le_bytes([site.patched[at], site.patched[at + 1]]);
                        out.push_str(&format!(" ${w:04X}RW"));
                        at += 2;
                    } else {
                        out.push_str(&format!(" ${:02X}", site.patched[at]));
                        at += 1;
                    }
                    values += 1;
                }
                out.push('\n');
            }
        }
        out
    }

    fn classify(&self, image: &[u8]) -> QuickSave {
        let at = |site: &Site| image.get(site.offset..site.offset + site.original.len());
        if self.sites.iter().all(|s| at(s) == Some(s.patched)) {
            QuickSave::BuiltIn
        } else if self.sites.iter().all(|s| at(s) == Some(s.original)) {
            QuickSave::Patchable
        } else {
            QuickSave::Unavailable
        }
    }

    fn judge(&self, game: &Game, target: &Target, files: &Files) -> QuickSave {
        target_image(game, target, files, self.version)
            .map_or(QuickSave::Unavailable, |i| self.classify(&i))
    }
}

fn patch(game_id: &str) -> Option<&'static Patch> {
    PATCHES.iter().find(|p| p.game == game_id)
}

/// Whether the patch exists for the game at all.
pub fn supports(game_id: &str) -> bool {
    patch(game_id).is_some()
}

/// Where a profile stands with the patch; `None` for games without it.
/// `dirs` are its files, topmost first, e.g. the mod's over the install's.
pub fn status(game: &Game, recipe: &Recipe, dirs: &[&Path]) -> Option<QuickSave> {
    let patch = patch(&game.id)?;
    let files = Files(dirs);
    let judged: Vec<QuickSave> = targets(game, recipe, &files)
        .iter()
        .map(|t| patch.judge(game, t, &files))
        .collect();
    Some(
        if judged.is_empty() || judged.contains(&QuickSave::Unavailable) {
            QuickSave::Unavailable
        } else if judged.iter().all(|q| *q == QuickSave::BuiltIn) {
            QuickSave::BuiltIn
        } else {
            QuickSave::Patchable
        },
    )
}

/// Applies the patch to the files in `dir`, a disposable copy, wherever what
/// the profile runs fits it. Patch files get the patch's lines; an
/// executable run directly is rewritten unpacked and patched.
pub fn apply(game: &Game, recipe: &Recipe, dir: &Path) -> Result<QuickSave> {
    let dirs = [dir];
    let Some(status) = status(game, recipe, &dirs) else {
        return Ok(QuickSave::Unavailable);
    };
    if status != QuickSave::Patchable {
        return Ok(status);
    }
    let patch = patch(&game.id).expect("status said it exists");
    let files = Files(&dirs);
    for target in targets(game, recipe, &files) {
        if patch.judge(game, &target, &files) != QuickSave::Patchable {
            continue;
        }
        match target {
            Target::Patch(path) => {
                let text = fs::read(&path)?;
                fs::write(
                    &path,
                    with_lines(&text, &patch.lines(), patch.version, false),
                )?;
            }
            Target::Exe(path) => {
                let Ok(exe) = lzexe::unpack_exe(&fs::read(&path)?) else {
                    continue;
                };
                let writes: Vec<(usize, &[u8])> =
                    patch.sites.iter().map(|s| (s.offset, s.patched)).collect();
                let segments: Vec<usize> = patch
                    .sites
                    .iter()
                    .flat_map(|s| s.segments.iter().map(|at| s.offset + at))
                    .collect();
                if let Some(exe) = patch_exe(&exe, &writes, &segments) {
                    fs::write(&path, exe)?;
                }
            }
        }
    }
    Ok(status)
}

/// Keen 1 v1.31: the code goes into `SaveScreenshot`, which the version
/// never calls, and the last compare of `DoFkeys` jumps to it. F11 on the
/// world map fills `gamestate` as `SaveMenu` does and writes `SAVED9.CK1`;
/// off the map it calls `SaveMenu`, which says saving works only there. F12
/// on the world map loads `SAVED9.CK1` as `RestoreMenu` does and starts
/// `WorldMap` again, as after loading from the main menu.
const KEEN1: &[Site] = &[
    Site {
        offset: 0x00AF2,
        original: &[
            0x55, 0x8B, 0xEC, 0x56, 0xB8, 0x05, 0x00, 0x50, 0xB8, 0xCE, 0x03, 0x50, 0xE8, 0x16,
            0xCB, 0x83, 0xC4, 0x04, 0xB0, 0x04, 0x50, 0xB8, 0xCE, 0x03, 0x50, 0xE8, 0x15, 0xCB,
            0x83, 0xC4, 0x04, 0xB0, 0x00, 0x50, 0xB8, 0xCF, 0x03, 0x50, 0xE8, 0x08, 0xCB, 0x83,
            0xC4, 0x04, 0x33, 0xF6, 0xEB, 0x26, 0xB8, 0x28, 0x00, 0x50, 0x8B, 0xC6, 0xBA, 0x28,
            0x00, 0xF7, 0xEA, 0x50, 0xFF, 0x36, 0xCA, 0x6E, 0x8B, 0xC6, 0xBA, 0x30, 0x00, 0xF7,
            0xEA, 0x05, 0x04, 0x00, 0x50, 0xFF, 0x36, 0xB4, 0x35, 0xE8, 0x0D, 0xC9, 0x83, 0xC4,
            0x0A, 0x46, 0x81, 0xFE, 0xC8, 0x00, 0x7C, 0xD4, 0xB0, 0x04, 0x50, 0xB8, 0xCE, 0x03,
            0x50, 0xE8, 0xCB, 0xCA, 0x83, 0xC4, 0x04, 0xB0, 0x01, 0x50, 0xB8, 0xCF, 0x03, 0x50,
            0xE8, 0xBE, 0xCA, 0x83, 0xC4, 0x04, 0x33, 0xF6, 0xEB, 0x29, 0xB8, 0x28, 0x00, 0x50,
            0x8B, 0xC6, 0xBA, 0x28, 0x00, 0xF7, 0xEA, 0x05, 0x00, 0x20, 0x50, 0xFF, 0x36, 0xCA,
            0x6E, 0x8B, 0xC6, 0xBA, 0x30, 0x00, 0xF7, 0xEA, 0x05, 0x04, 0x00, 0x50, 0xFF, 0x36,
            0xB4, 0x35, 0xE8, 0xC0, 0xC8, 0x83, 0xC4, 0x0A, 0x46, 0x81, 0xFE, 0xC8, 0x00, 0x7C,
            0xD1, 0xB0, 0x04, 0x50, 0xB8, 0xCE, 0x03, 0x50, 0xE8, 0x7E, 0xCA, 0x83, 0xC4, 0x04,
            0xB0, 0x02, 0x50, 0xB8, 0xCF, 0x03, 0x50, 0xE8, 0x71, 0xCA, 0x83, 0xC4, 0x04, 0x33,
            0xF6, 0xEB, 0x29, 0xB8, 0x28, 0x00, 0x50, 0x8B, 0xC6, 0xBA, 0x28, 0x00, 0xF7, 0xEA,
            0x05, 0x00, 0x40, 0x50, 0xFF, 0x36, 0xCA, 0x6E, 0x8B, 0xC6, 0xBA, 0x30, 0x00, 0xF7,
            0xEA, 0x05, 0x04, 0x00, 0x50, 0xFF, 0x36, 0xB4, 0x35, 0xE8, 0x73, 0xC8, 0x83, 0xC4,
            0x0A, 0x46, 0x81, 0xFE, 0xC8, 0x00, 0x7C, 0xD1, 0xB0, 0x04, 0x50, 0xB8, 0xCE, 0x03,
            0x50, 0xE8, 0x31, 0xCA, 0x83, 0xC4, 0x04, 0xB0, 0x03, 0x50, 0xB8, 0xCF, 0x03, 0x50,
            0xE8, 0x24, 0xCA, 0x83, 0xC4, 0x04, 0x33,
        ],
        patched: &[
            0x3D, 0x57, 0x00, 0x74, 0x0B, 0x3D, 0x58, 0x00, 0x75, 0x03, 0xE9, 0x88, 0x00, 0xE9,
            0x28, 0x02, 0xE8, 0x3F, 0xB4, 0x83, 0x3E, 0xFC, 0xAA, 0x00, 0x75, 0x07, 0xE8, 0xA5,
            0x8F, 0x46, 0xE9, 0x19, 0x02, 0xA1, 0x04, 0xA7, 0x8B, 0x16, 0x02, 0xA7, 0x89, 0x16,
            0xD6, 0xAA, 0xA3, 0xD8, 0xAA, 0xA1, 0x08, 0xA7, 0x8B, 0x16, 0x06, 0xA7, 0x89, 0x16,
            0xDA, 0xAA, 0xA3, 0xDC, 0xAA, 0xA1, 0xFC, 0xA6, 0x8B, 0x16, 0xFA, 0xA6, 0x89, 0x16,
            0xCE, 0xAA, 0xA3, 0xD0, 0xAA, 0xA1, 0x00, 0xA7, 0x8B, 0x16, 0xFE, 0xA6, 0x89, 0x16,
            0xD2, 0xAA, 0xA3, 0xD4, 0xAA, 0x83, 0xEC, 0x10, 0x8B, 0xDC, 0xC7, 0x07, 0x53, 0x41,
            0xC7, 0x47, 0x02, 0x56, 0x45, 0xC7, 0x47, 0x04, 0x44, 0x39, 0xC7, 0x47, 0x06, 0x2E,
            0x00, 0xFF, 0x36, 0x06, 0x25, 0x53, 0xE8, 0xAF, 0xCB, 0x83, 0xC4, 0x04, 0x8B, 0xDC,
            0x33, 0xC0, 0xBA, 0x5C, 0x00, 0x50, 0x52, 0xB8, 0x94, 0xAA, 0x1E, 0x50, 0x53, 0xE8,
            0xE3, 0x51, 0x83, 0xC4, 0x1A, 0x46, 0xE9, 0xA5, 0x01, 0x83, 0x3E, 0xFC, 0xAA, 0x00,
            0x75, 0x03, 0xE9, 0x99, 0x01, 0x8B, 0xDD, 0x36, 0x81, 0x7F, 0x02, 0xB4, 0x7A, 0x74,
            0x0A, 0x36, 0x8B, 0x1F, 0x0B, 0xDB, 0x75, 0xF1, 0xE9, 0x85, 0x01, 0x53, 0xE8, 0x9B,
            0xB3, 0x83, 0xEC, 0x10, 0x8B, 0xDC, 0xC7, 0x07, 0x53, 0x41, 0xC7, 0x47, 0x02, 0x56,
            0x45, 0xC7, 0x47, 0x04, 0x44, 0x39, 0xC7, 0x47, 0x06, 0x2E, 0x00, 0xFF, 0x36, 0x06,
            0x25, 0x53, 0xE8, 0x51, 0xCB, 0x83, 0xC4, 0x04, 0x8B, 0xDC, 0x53, 0xE8, 0x99, 0x57,
            0x83, 0xC4, 0x02, 0x0B, 0xD2, 0x75, 0x23, 0x3D, 0x5C, 0x00, 0x75, 0x1E, 0x8B, 0xDC,
            0x1E, 0xB8, 0x94, 0xAA, 0x50, 0x53, 0xE8, 0xCF, 0x50, 0x83, 0xC4, 0x16, 0xC7, 0x06,
            0x8E, 0xAA, 0x01, 0x00, 0xE8, 0x45, 0x50, 0x5B, 0x8B, 0xE3, 0x5D, 0xE9, 0x08, 0x70,
            0x83, 0xC4, 0x12, 0x46, 0xE9, 0x29, 0x01,
        ],
        segments: &[],
    },
    Site {
        offset: 0x00CA6,
        original: &[0xE9, 0x81, 0x00],
        patched: &[0xE9, 0x49, 0xFE],
        segments: &[],
    },
];

/// Keen 4 v1.4 EGA: the code goes into functions nothing calls,
/// `US_CenterSaveWindow`/`US_RestoreSaveWindow` (next to
/// `USL_GiveSaveName`) and `IN_ClearButtonLatch`/`LatchSndHook`/
/// `IN_LatchButtons`. `CheckKeys` calls it for the F2-F7/Esc test and in
/// place of `US_ControlPanel`. F11 does what `USL_DoSaveGame` does for slot
/// 6, `SAVEGAM5.CK4`, named QUICK; F12 goes through the control panel's
/// steps around it, for music, refresh and the score box, and loads as
/// `USL_DoLoadGame` does, without the panel.
const KEEN4: &[Site] = &[
    Site {
        offset: 0x1A3A8,
        original: &[
            0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x06, 0x56, 0x57, 0x8B, 0x76, 0x06, 0x8B, 0x7E, 0x08,
            0xB8, 0x28, 0x00, 0x2B, 0xC6, 0xD1, 0xE8, 0x89, 0x46, 0xFE, 0xB8, 0x19, 0x00, 0x2B,
            0xC7, 0xD1, 0xE8, 0x89, 0x46, 0xFC, 0x8B, 0xC6, 0xF7, 0xEF, 0x33, 0xD2, 0x52, 0x50,
            0xFF, 0x76, 0x0A, 0x9A, 0x12, 0x07, 0x5E, 0x15, 0x83, 0xC4, 0x06, 0x8B, 0x5E, 0xFC,
            0xD1, 0xE3, 0xA1, 0xB4, 0xA7, 0x03, 0x06, 0xB0, 0xA7, 0x03, 0x87, 0x54, 0xA5, 0x03,
            0x46, 0xFE, 0x89, 0x46, 0xFA, 0x57, 0x56, 0x8B, 0x5E, 0x0A, 0xFF, 0x37, 0x50, 0x9A,
            0x9F, 0x05, 0x0A, 0x1E, 0x83, 0xC4, 0x08, 0x57, 0x56, 0xB8, 0x19, 0x00, 0x2B, 0xC7,
            0xD1, 0xE8, 0x50, 0xB8, 0x28, 0x00, 0x2B, 0xC6, 0xD1, 0xE8, 0x50, 0x0E, 0xE8, 0x26,
            0xFE, 0x83, 0xC4, 0x08, 0x5F, 0x5E, 0x8B, 0xE5, 0x5D, 0xCB, 0x55, 0x8B, 0xEC, 0x83,
            0xEC, 0x02, 0x56, 0x8B, 0x76, 0x06, 0x8B, 0x1E, 0xDE, 0xA7, 0xD1, 0xE3, 0xA1, 0xB4,
            0xA7, 0x03, 0x06, 0xB0, 0xA7, 0x03, 0x87, 0x54, 0xA5,
        ],
        patched: &[
            0xA0, 0x45, 0xA5, 0x3C, 0x3C, 0x72, 0x04, 0x3C, 0x41, 0x76, 0x12, 0x3C, 0x01, 0x74,
            0x0E, 0x3C, 0x58, 0x74, 0x0A, 0x3C, 0x57, 0x75, 0x03, 0xE8, 0x07, 0x00, 0x33, 0xC0,
            0xCB, 0xB8, 0x01, 0x00, 0xCB, 0x56, 0xC7, 0x06, 0xD8, 0xE7, 0x51, 0x55, 0xC7, 0x06,
            0xDA, 0xE7, 0x49, 0x43, 0xC7, 0x06, 0xDC, 0xE7, 0x4B, 0x00, 0xC7, 0x06, 0xD4, 0xE7,
            0x37, 0xA5, 0xB8, 0x05, 0x00, 0x50, 0x0E, 0xE8, 0x6A, 0xF0, 0x83, 0xC4, 0x02, 0xBA,
            0x80, 0x81, 0x52, 0xBA, 0x02, 0x81, 0x52, 0x50, 0x9A, 0x8D, 0x1D, 0x00, 0x00, 0x83,
            0xC4, 0x06, 0x3D, 0xFF, 0xFF, 0x74, 0x33, 0x8B, 0xF0, 0xB8, 0x2A, 0x00, 0x50, 0xB8,
            0xD0, 0xE7, 0x50, 0x56, 0x9A, 0xB3, 0x14, 0x00, 0x00, 0x83, 0xC4, 0x06, 0x3D, 0x2A,
            0x00, 0x75, 0x12, 0x56, 0xFF, 0x1E, 0x02, 0xE8, 0x83, 0xC4, 0x02, 0x0B, 0xC0, 0x74,
            0x06, 0xC7, 0x06, 0xD6, 0xE7, 0x01, 0x00, 0x56, 0x9A, 0x6D, 0x02, 0x00, 0x00, 0x83,
            0xC4, 0x02, 0x9A, 0xA8, 0x08, 0x60, 0x14, 0x5E, 0xC3,
        ],
        segments: &[81, 105, 137, 145],
    },
    Site {
        offset: 0x14CCF,
        original: &[
            0x55, 0x8B, 0xEC, 0x9C, 0xFA, 0xC7, 0x06, 0x01, 0xCC, 0x00, 0x00, 0xC7, 0x06, 0xFF,
            0xCB, 0x00, 0x00, 0x33, 0xD2, 0xEB, 0x13, 0x8B, 0xDA, 0xD1, 0xE3, 0x33, 0xC0, 0x89,
            0x87, 0xEF, 0xCB, 0x8B, 0xDA, 0xD1, 0xE3, 0x89, 0x87, 0xF7, 0xCB, 0x42, 0x83, 0xFA,
            0x04, 0x7C, 0xE8, 0x9D, 0x5D, 0xCB, 0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x02, 0x56, 0x57,
            0x33, 0xF6, 0xEB, 0x45, 0x8B, 0xDE, 0xD1, 0xE3, 0x8B, 0xBF, 0x0D, 0xCC, 0x83, 0xFF,
            0x02, 0x74, 0x05, 0x83, 0xFF, 0x03, 0x75, 0x32, 0x8B, 0xC7, 0x05, 0xFE, 0xFF, 0x50,
            0x0E, 0xE8, 0x18, 0xFD, 0x83, 0xC4, 0x02, 0x89, 0x46, 0xFE, 0xF7, 0x46, 0xFE, 0x01,
            0x00, 0x74, 0x0A, 0x8B, 0xDE, 0xD1, 0xE3, 0xC7, 0x87, 0xF7, 0xCB, 0x01, 0x00, 0xF7,
            0x46, 0xFE, 0x02, 0x00, 0x74, 0x0A, 0x8B, 0xDE,
        ],
        patched: &[
            0x80, 0x3E, 0x45, 0xA5, 0x58, 0x74, 0x05, 0xEA, 0x82, 0x25, 0x89, 0x1A, 0x56, 0xB8,
            0x05, 0x00, 0x50, 0x9A, 0x44, 0x01, 0x31, 0x19, 0x83, 0xC4, 0x02, 0xBA, 0x01, 0x80,
            0x52, 0x50, 0x9A, 0x8D, 0x1D, 0x00, 0x00, 0x83, 0xC4, 0x04, 0x3D, 0xFF, 0xFF, 0x74,
            0x4B, 0x8B, 0xF0, 0x9A, 0xCD, 0x14, 0xA6, 0x12, 0xB8, 0x2A, 0x00, 0x50, 0xB8, 0xD0,
            0xE7, 0x50, 0x56, 0x9A, 0x10, 0x1F, 0x00, 0x00, 0x83, 0xC4, 0x06, 0x3D, 0x2A, 0x00,
            0x75, 0x1A, 0x56, 0xFF, 0x1E, 0xFE, 0xE7, 0x83, 0xC4, 0x02, 0x0B, 0xC0, 0x74, 0x0E,
            0xC7, 0x06, 0x3B, 0xA5, 0x01, 0x00, 0xC7, 0x06, 0xD6, 0xE7, 0x01, 0x00, 0xEB, 0x06,
            0xC7, 0x06, 0x2F, 0xC6, 0x01, 0x00, 0x56, 0x9A, 0x6D, 0x02, 0x00, 0x00, 0x83, 0xC4,
            0x02, 0x9A, 0xED, 0x14, 0xA6, 0x12, 0x5E, 0xCB,
        ],
        segments: &[10, 20, 33, 48, 62, 108, 116],
    },
    Site {
        offset: 0x07976,
        original: &[
            0x80, 0x3E, 0x45, 0xA5, 0x3C, 0x72, 0x07, 0x80, 0x3E, 0x45, 0xA5, 0x41, 0x76, 0x0A,
            0x80, 0x3E, 0x45, 0xA5, 0x01,
        ],
        patched: &[
            0x9A, 0x98, 0x10, 0x31, 0x19, 0x0B, 0xC0, 0x75, 0x0F, 0xE9, 0xB9, 0x00, 0x90, 0x90,
            0x90, 0x90, 0x90, 0x90, 0x90,
        ],
        segments: &[3],
    },
    Site {
        offset: 0x07998,
        original: &[0x9A, 0x82, 0x25, 0x89, 0x1A],
        patched: &[0x9A, 0xCF, 0x06, 0x60, 0x14],
        segments: &[3],
    },
];

const PATCHES: [Patch; 2] = [
    Patch {
        game: "keen1",
        version: "1.31",
        sites: KEEN1,
    },
    Patch {
        game: "keen4",
        version: "1.4",
        sites: KEEN4,
    },
];

#[cfg(test)]
pub mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::catalog;
    use crate::patchfile::{apply_writes, tokens, value};
    use crate::source::testutil::write_folder;

    fn keen4() -> &'static Game {
        catalog::game("keen4").unwrap()
    }

    /// An unpacked KEEN4E.EXE whose code is as shipped at the patch's sites,
    /// with a relocation inside the first one.
    pub fn exe() -> Vec<u8> {
        let mut image = vec![0u8; 0x1B000];
        for site in KEEN4 {
            image[site.offset..site.offset + site.original.len()].copy_from_slice(site.original);
        }
        let reloc = KEEN4[0].offset + 48;
        let mut exe = vec![0u8; 0x20];
        exe[..2].copy_from_slice(b"MZ");
        let size = 0x20 + image.len();
        exe[2..4].copy_from_slice(&((size % 512) as u16).to_le_bytes());
        exe[4..6].copy_from_slice(&(size.div_ceil(512) as u16).to_le_bytes());
        exe[6] = 1;
        exe[8] = 2; // header paragraphs
        exe[0x18] = 0x1C;
        exe[0x1C..0x1E].copy_from_slice(&((reloc & 0xF) as u16).to_le_bytes());
        exe[0x1E..0x20].copy_from_slice(&((reloc >> 4) as u16).to_le_bytes());
        exe.extend(image);
        exe
    }

    fn patch(name: &str) -> Recipe {
        Recipe::Patch {
            patcher: "CK4PATCH.EXE".into(),
            patch: name.into(),
            args: Vec::new(),
        }
    }

    /// The relocations of an executable, as offsets into its load image.
    fn relocations(exe: &[u8]) -> Vec<usize> {
        let word = |at: usize| usize::from(u16::from_le_bytes([exe[at], exe[at + 1]]));
        (0..word(6))
            .map(|i| word(0x1C + i * 4 + 2) * 16 + word(0x1C + i * 4))
            .collect()
    }

    #[test]
    fn executables_run_directly_are_patched_and_relocated() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write_folder(dir, &[("KEEN4E.EXE", &exe())]);
        let status = || status(keen4(), &Recipe::Episode, &[dir]);
        assert_eq!(status(), Some(QuickSave::Patchable));
        assert_eq!(
            apply(keen4(), &Recipe::Episode, dir).unwrap(),
            QuickSave::Patchable
        );
        assert_eq!(status(), Some(QuickSave::BuiltIn));
        let out = fs::read(dir.join("KEEN4E.EXE")).unwrap();
        let header = usize::from(out[8]) * 16;
        for site in KEEN4 {
            assert_eq!(
                &out[header + site.offset..][..site.patched.len()],
                site.patched
            );
        }
        let mut want: Vec<usize> = KEEN4
            .iter()
            .flat_map(|s| s.segments.iter().map(|at| s.offset + at))
            .collect();
        want.sort();
        let mut relocs = relocations(&out);
        relocs.sort();
        // The one inside the code that's gone is gone too.
        assert_eq!(relocs, want);
        assert_eq!(out.len(), header + 0x1B000);
    }

    #[test]
    fn patch_files_get_the_lines_with_relocated_words() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let plain = "%ext ck4\n%version 1.4\n%patch $10 $01\n%end\n";
        // Changes the F2-F7/Esc test, where the patch goes in.
        let hooked = "%ext ck4\n%patch $7976 $9A $00 $00 $00RW $00\n%end\n";
        write_folder(
            dir,
            &[
                ("KEEN4E.EXE", &exe()),
                ("plain.pat", plain.as_bytes()),
                ("hooked.pat", hooked.as_bytes()),
            ],
        );
        let status = |p: &str| status(keen4(), &patch(p), &[dir]);
        assert_eq!(status("hooked.pat"), Some(QuickSave::Unavailable));
        assert_eq!(
            apply(keen4(), &patch("hooked.pat"), dir).unwrap(),
            QuickSave::Unavailable
        );
        assert_eq!(fs::read_to_string(dir.join("hooked.pat")).unwrap(), hooked);

        assert_eq!(status("plain.pat"), Some(QuickSave::Patchable));
        apply(keen4(), &patch("plain.pat"), dir).unwrap();
        let text = fs::read_to_string(dir.join("plain.pat")).unwrap();
        assert!(text.contains("\n%version 1.4\n# QuickSave"));
        assert!(text.contains("%patch $7998 $9A $CF $06 $1460RW\n"));
        assert!(text.ends_with("\n%end\n"));
        assert_eq!(status("plain.pat"), Some(QuickSave::BuiltIn));
        // The executable is left alone; the patcher changes it.
        assert_eq!(fs::read(dir.join("KEEN4E.EXE")).unwrap(), exe());
    }

    #[test]
    fn lines_stay_short_enough_for_the_patcher() {
        for patch in &PATCHES {
            let lines = patch.lines();
            let mut image = vec![0u8; 0x1B000];
            apply_writes(&mut image, &lines, &Files(&[]), patch.version);
            for site in patch.sites {
                assert_eq!(&image[site.offset..][..site.patched.len()], site.patched);
            }
            for line in lines.lines().filter(|l| l.starts_with("%patch")) {
                let values = &tokens(line)[2..];
                assert!(values.len() <= MAX_VALUES, "{line}");
                assert!(values.iter().all(|v| value(v).is_some()), "{line}");
            }
        }
    }

    #[test]
    fn sites_are_whole() {
        for patch in &PATCHES {
            for site in patch.sites {
                assert_eq!(site.original.len(), site.patched.len());
                assert!(site.segments.iter().all(|&at| at + 2 <= site.patched.len()));
            }
        }
    }

    /// The real executables in `$KEEN_GAMES/versions` take the patch, run
    /// directly and through a patch file alike.
    ///
    /// `KEEN_GAMES=<absolute path> cargo test quicksave::tests::real -- --ignored`
    #[test]
    #[ignore]
    fn real_executables() {
        let root = PathBuf::from(std::env::var("KEEN_GAMES").expect("KEEN_GAMES"));
        for (game, folder, exe) in [
            ("keen1", "Commander Keen 1 v1.31", "KEEN1.EXE"),
            ("keen4", "Commander Keen 4 v1.4", "KEEN4E.EXE"),
            (
                "keen4",
                "Commander Keen 4 v1.4 FormGen Corporation EGA",
                "KEEN4E.EXE",
            ),
        ] {
            let game = catalog::game(game).unwrap();
            let tmp = tempfile::tempdir().unwrap();
            let dir = tmp.path();
            let original = root.join("versions").join(folder).join(exe);
            fs::copy(&original, dir.join(exe)).unwrap();
            let shipped = crate::patchfile::image(&original).unwrap();
            let pat = format!("%ext ck{}\n%end\n", &game.id[4..]);
            write_folder(dir, &[("q.pat", pat.as_bytes())]);
            let dirs = [dir];
            assert_eq!(
                status(game, &Recipe::Episode, &dirs),
                Some(QuickSave::Patchable),
                "{folder}"
            );
            // The patch file first: it's judged against the executable.
            apply(game, &patch("q.pat"), dir).unwrap();
            apply(game, &Recipe::Episode, dir).unwrap();
            assert_eq!(
                status(game, &Recipe::Episode, &dirs),
                Some(QuickSave::BuiltIn)
            );

            // What runs directly is what the patcher would make, and only
            // the patch's bytes changed.
            let direct = crate::patchfile::image(&dir.join(exe)).unwrap();
            let mut via_patcher = shipped.clone();
            let text = fs::read_to_string(dir.join("q.pat")).unwrap();
            apply_writes(
                &mut via_patcher,
                &text,
                &Files(&dirs),
                patch_for(game).version,
            );
            let first = direct.iter().zip(&via_patcher).position(|(a, b)| a != b);
            assert_eq!((direct.len(), first), (via_patcher.len(), None), "{folder}");
            let changed = shipped.iter().zip(&direct).filter(|(a, b)| a != b).count();
            let most: usize = patch_for(game).sites.iter().map(|s| s.patched.len()).sum();
            assert!(changed <= most, "{folder}");
        }
    }

    fn patch_for(game: &Game) -> &'static Patch {
        super::patch(&game.id).unwrap()
    }
}
