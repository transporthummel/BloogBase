//! One-button firing for Keen 1-3: Space shoots instead of Ctrl and Alt
//! together, and Enter opens the status window instead of Space. The patch
//! is KeenWiki's "One button firing in Vorticons" for version 1.31, and the
//! same at the addresses of v1.32 and v1.34, whose code doesn't differ there.
//!
//! Many mods already patch the controls this way, so the patch is applied
//! only where the code still is as the episode shipped it. The executable is
//! read as DOS would run it: with the changes the mod's patch files make
//! when the game starts.

use std::fs;
use std::path::Path;

use serde::Serialize;
use specta::Type;

use crate::catalog::Game;
use crate::db::Db;
use crate::error::Result;
use crate::patchfile::{Files, Target, change_exe, target_image, targets, with_lines};
use crate::recipe::Recipe;
use crate::settings;

pub(crate) const SETTING_KEY: &str = "games.one_button_firing";

/// The scancode of the key that fires unless another one is chosen.
pub const SPACE: u8 = 0x39;

/// The version KeenWiki's patch is for, as patch files call it. CKPatch
/// doesn't know the later ones, so mods with a patch file need this one.
const VERSION: &str = "1.31";

pub fn enabled(db: &Db) -> Result<bool> {
    Ok(settings::get(db, SETTING_KEY)?.is_none_or(|v| v == "1"))
}

pub fn set_enabled(db: &Db, on: bool) -> Result<()> {
    settings::set(db, SETTING_KEY, if on { "1" } else { "0" })
}

/// Where a game or mod stands with the patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Firing {
    /// Fires with Ctrl and Alt; the patch fits.
    Patchable,
    /// Already fires with Space.
    BuiltIn,
    /// The code isn't as the patch expects: another version, or a mod that
    /// changed it differently.
    Unavailable,
    /// The game's own executable is a version the patch doesn't fit, unlike
    /// 1.31.
    OtherVersion,
}

/// The patch's addresses in one release, as offsets into the load image.
struct Episode {
    game: &'static str,
    /// As patch files call it.
    version: &'static str,
    /// Where the status window's key is checked.
    status: [u32; 2],
    /// Key state addresses.
    space: u16,
    enter: u16,
    /// The flags for the two fire buttons, Ctrl and Alt by default.
    fire: [u16; 2],
    /// Where Keen checks both buttons before shooting.
    shots: [u32; 6],
    /// A jump past one of these checks.
    skip: u32,
}

const EPISODES: [Episode; 7] = [
    Episode {
        game: "keen1",
        version: VERSION,
        status: [0x1251, 0x7FA3],
        space: 0x5065,
        enter: 0x5048,
        fire: [0x7FCC, 0x7FCE],
        shots: [0x3B23, 0x3C4E, 0x3DB9, 0x3E6D, 0x3FFC, 0x40AA],
        skip: 0x3DCC,
    },
    Episode {
        game: "keen2",
        version: VERSION,
        status: [0x120B, 0x83A2],
        space: 0x5041,
        enter: 0x5024,
        fire: [0x946C, 0x946E],
        shots: [0x6965, 0x6A90, 0x6BFB, 0x6CAF, 0x6E3E, 0x6EEC],
        skip: 0x6C0E,
    },
    Episode {
        game: "keen3",
        version: VERSION,
        status: [0x11AF, 0x8D6E],
        space: 0x5291,
        enter: 0x5274,
        fire: [0x96BC, 0x96BE],
        shots: [0x71C9, 0x72FA, 0x7461, 0x7515, 0x76A1, 0x7750],
        skip: 0x7474,
    },
    // The releases QuickSave fits too (`quicksave/patches.rs`).
    Episode {
        game: "keen1",
        version: "1.32",
        status: [0x1271, 0x8084],
        space: 0x507F,
        enter: 0x5062,
        fire: [0x7FFC, 0x7FFE],
        shots: [0x3BE0, 0x3D10, 0x3E7D, 0x3F33, 0x40C4, 0x4174],
        skip: 0x3E90,
    },
    Episode {
        game: "keen1",
        version: "1.34",
        status: [0x1271, 0x8055],
        space: 0x4DD9,
        enter: 0x4DBC,
        fire: [0x7D58, 0x7D5A],
        shots: [0x3BA1, 0x3CD1, 0x3E3E, 0x3EF4, 0x4085, 0x4135],
        skip: 0x3E51,
    },
    Episode {
        game: "keen2",
        version: "1.32",
        status: [0x1259, 0x842C],
        space: 0x4E0F,
        enter: 0x4DF2,
        fire: [0x9256, 0x9258],
        shots: [0x6A19, 0x6B4A, 0x6CB1, 0x6D65, 0x6EF1, 0x6FA0],
        skip: 0x6CC4,
    },
    Episode {
        game: "keen3",
        version: "1.32",
        status: [0x11A7, 0x8DD6],
        space: 0x506F,
        enter: 0x5052,
        fire: [0x94B6, 0x94B8],
        shots: [0x724A, 0x737B, 0x74E2, 0x7596, 0x7722, 0x77D1],
        skip: 0x74F5,
    },
];

/// The jump after the first button check at each of the `shots`; the same
/// in every release.
const SHOT_JUMPS: [[u8; 2]; 6] = [
    [0x74, 0x41],
    [0x74, 0x33],
    [0x74, 0x41],
    [0x75, 0x0D],
    [0x74, 0x33],
    [0x74, 0x33],
];
const SKIP_JUMP: [u8; 2] = [0x75, 0x33];

/// Bytes the patch changes: as shipped, and patched.
struct Site {
    offset: usize,
    original: Vec<u8>,
    patched: Vec<u8>,
}

impl Episode {
    /// The patch as KeenWiki has it, which is what's looked for in mods.
    fn sites(&self) -> Vec<Site> {
        self.sites_for(SPACE)
    }

    /// The patch with `fire` as the key. The key states are a table indexed
    /// by scancode, so the address of any key follows from Space's.
    fn sites_for(&self, fire: u8) -> Vec<Site> {
        let key_state = self.space - u16::from(SPACE) + u16::from(fire);
        let le = |w: u16| w.to_le_bytes();
        let mut sites: Vec<Site> = self
            .status
            .iter()
            .map(|&offset| Site {
                offset: offset as usize,
                original: le(self.space).to_vec(),
                patched: le(self.enter).to_vec(),
            })
            .collect();
        for (&offset, jump) in self.shots.iter().zip(SHOT_JUMPS) {
            // `cmp word [fire1], 0; j.. ; cmp word [fire2], 0` becomes
            // `cmp byte [space], 0` after the jump is gone.
            let [a, b] = self.fire.map(le);
            let mut original = vec![0x83, 0x3E, a[0], a[1], 0x00];
            original.extend(jump);
            original.extend([0x83, 0x3E, b[0], b[1], 0x00]);
            let mut patched = vec![0x90; 7];
            patched.extend([0x80, 0x3E]);
            patched.extend(le(key_state));
            patched.push(0x00);
            sites.push(Site {
                offset: offset as usize,
                original,
                patched,
            });
        }
        sites.push(Site {
            offset: self.skip as usize,
            original: SKIP_JUMP.to_vec(),
            patched: vec![0x90; 2],
        });
        sites
    }

    /// The patch as patch file lines.
    fn patch_lines(&self, fire: u8) -> String {
        let mut out = String::from("\n# One-button firing, added by BloogBase\n");
        for site in self.sites_for(fire) {
            out.push_str(&format!("%patch ${:04X}", site.offset));
            for b in &site.patched {
                out.push_str(&format!(" ${b:02X}"));
            }
            out.push('\n');
        }
        out
    }
}

/// The releases of a game the patch is for, v1.31 first.
fn episodes(game_id: &str) -> impl Iterator<Item = &'static Episode> + '_ {
    EPISODES.iter().filter(move |e| e.game == game_id)
}

/// Whether the patch exists for the game at all.
pub fn supports(game_id: &str) -> bool {
    episodes(game_id).next().is_some()
}

fn classify(episode: &Episode, image: &[u8]) -> Firing {
    let mut original = true;
    let mut patched = true;
    for site in episode.sites() {
        let bytes = image.get(site.offset..site.offset + site.original.len());
        original &= bytes == Some(&site.original[..]);
        patched &= bytes == Some(&site.patched[..]);
    }
    if patched {
        Firing::BuiltIn
    } else if original {
        Firing::Patchable
    } else {
        Firing::Unavailable
    }
}

/// How `target` leaves the episode's code, and the release it is. A patch
/// file only runs on v1.31: the patchers don't know the later ones.
fn judge(game: &Game, target: &Target, files: &Files) -> Option<(&'static Episode, Firing)> {
    let image = target_image(game, target, files, VERSION)?;
    episodes(&game.id)
        .filter(|e| e.version == VERSION || matches!(target, Target::Exe(_)))
        .map(|e| (e, classify(e, &image)))
        .find(|(_, firing)| *firing != Firing::Unavailable)
}

/// The executable a profile runs as DOS loads it, with the writes of its
/// patch file. `dirs` are its files, topmost first.
pub fn image_as_dos_runs(game: &Game, recipe: &Recipe, dirs: &[&Path]) -> Option<Vec<u8>> {
    let files = Files(dirs);
    let target = targets(game, recipe, &files).into_iter().next()?;
    target_image(game, &target, &files, VERSION)
}

/// Where a profile stands with the patch; `None` for games without it.
/// `dirs` are its files, topmost first, e.g. the mod's over the install's.
pub fn status(game: &Game, recipe: &Recipe, dirs: &[&Path]) -> Option<Firing> {
    if !supports(&game.id) {
        return None;
    }
    let files = Files(dirs);
    let targets = targets(game, recipe, &files);
    let judged: Vec<Firing> = targets
        .iter()
        .map(|t| judge(game, t, &files).map_or(Firing::Unavailable, |(_, f)| f))
        .collect();
    Some(
        if judged.is_empty() || judged.contains(&Firing::Unavailable) {
            Firing::Unavailable
        } else if judged.iter().all(|f| *f == Firing::BuiltIn) {
            Firing::BuiltIn
        } else {
            Firing::Patchable
        },
    )
}

/// Like `status` for a profile on an install of `version_id`, the last of
/// `dirs`: where the episode's executable is the install's own and not
/// version 1.31, that's why the patch doesn't fit, or a mod's patch file
/// can't run.
pub fn profile_status(
    game: &Game,
    recipe: &Recipe,
    dirs: &[&Path],
    version_id: Option<&str>,
) -> Option<Firing> {
    let status = status(game, recipe, dirs)?;
    let other_version = version_id.is_some_and(|v| v != format!("{}-1.31", game.id));
    let install_exe = Files(dirs)
        .episode_exe(game)
        .is_some_and(|exe| dirs.last().is_some_and(|d| exe.starts_with(d)));
    Some(
        if status == Firing::Unavailable && other_version && install_exe {
            Firing::OtherVersion
        } else {
            status
        },
    )
}

/// Applies the patch with `fire` as the key to the files in `dir`, a
/// disposable copy, wherever what the profile runs fits it. Patch files get
/// the patch's lines; an executable run directly is rewritten unpacked and
/// patched. Where the patch is built in, only another key than Space changes
/// anything.
pub fn apply(game: &Game, recipe: &Recipe, dir: &Path, fire: u8) -> Result<Firing> {
    let dirs = [dir];
    let Some(status) = status(game, recipe, &dirs) else {
        return Ok(Firing::Unavailable);
    };
    let wanted = |firing: Firing| {
        firing == Firing::Patchable || (firing == Firing::BuiltIn && fire != SPACE)
    };
    if !wanted(status) {
        return Ok(status);
    }
    let files = Files(&dirs);
    for target in targets(game, recipe, &files) {
        let Some((episode, firing)) = judge(game, &target, &files) else {
            continue;
        };
        if !wanted(firing) {
            continue;
        }
        match target {
            Target::Patch(path) => {
                let text = fs::read(&path)?;
                fs::write(
                    &path,
                    with_lines(&text, &episode.patch_lines(fire), episode.version, false),
                )?;
            }
            Target::Exe(path) => change_exe(&path, |image| {
                for site in episode.sites_for(fire) {
                    image[site.offset..][..site.patched.len()].copy_from_slice(&site.patched);
                }
            })?,
        }
    }
    Ok(status)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::catalog;
    use crate::patchfile::image;
    use crate::source::testutil::write_folder;

    fn keen1() -> &'static Game {
        catalog::game("keen1").unwrap()
    }

    /// An unpacked KEEN1.EXE whose code is as shipped at the patch's sites.
    pub fn exe() -> Vec<u8> {
        exe_of(&EPISODES[0])
    }

    fn exe_of(episode: &Episode) -> Vec<u8> {
        let mut image = vec![0u8; 0x9000];
        for site in episode.sites() {
            image[site.offset..site.offset + site.original.len()].copy_from_slice(&site.original);
        }
        let mut exe = vec![0u8; 0x20];
        exe[..2].copy_from_slice(b"MZ");
        exe[8] = 2; // header paragraphs
        exe.extend(image);
        exe
    }

    fn patch(name: &str) -> Recipe {
        Recipe::Patch {
            patcher: "CK1PATCH.EXE".into(),
            patch: name.into(),
            args: Vec::new(),
        }
    }

    /// The patch's lines as a mod would write them, with words for the addresses.
    const MOD_LINES: &str = "\
%patch $1251  $5048W
%patch $7FA3  $48
%patch $3B23  $90 $90 $90 $90 $90 $90 $90 $80 $3E $5065W $00
%patch $3C4E  $90 $90 $90 $90 $90 $90 $90 $80 $3E $5065W $00
%patch $3DB9  $90 $90 $90 $90 $90 $90 $90
              $80 $3E $65 $50 $00
%patch $3DCC  $90 $90
%patch $3E6D  $90 $90 $90 $90 $90 $90 $90 $80 $3E $5065W $00
%patch $3FFC  $90 $90 $90 $90 $90 $90 $90 $80 $3E $5065W $00
%patch $40AA  $90 $90 $90 $90 $90 $90 $90 $80 $3E $5065W $00
";

    #[test]
    fn patch_files_get_the_lines_unless_the_mod_has_them() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let plain = "%ext ck1\n%version 1.31\n%patch $10 $01\n%end\n# notes\n";
        let built_in = format!("%ext ck1\n#Space fires\n{MOD_LINES}%end\n");
        let other = "%ext ck1\n%patch $3B23 $EB $10\n%end\n";
        // For another version only: doesn't count.
        let elsewhere = "%ext ck1\n%version 1.0\n%patch $3B23 $EB $10\n%end\n";
        write_folder(
            dir,
            &[
                ("KEEN1.EXE", &exe()),
                ("plain.pat", plain.as_bytes()),
                ("BUILTIN.PAT", built_in.as_bytes()),
                ("other.pat", other.as_bytes()),
                ("elsewhere.pat", elsewhere.as_bytes()),
            ],
        );
        let status = |p: &str| status(keen1(), &patch(p), &[dir]);
        assert_eq!(status("plain.pat"), Some(Firing::Patchable));
        assert_eq!(status("builtin.pat"), Some(Firing::BuiltIn));
        assert_eq!(status("other.pat"), Some(Firing::Unavailable));
        assert_eq!(status("elsewhere.pat"), Some(Firing::Patchable));
        assert_eq!(status("missing.pat"), Some(Firing::Unavailable));

        assert_eq!(
            apply(keen1(), &patch("plain.pat"), dir, SPACE).unwrap(),
            Firing::Patchable
        );
        let text = fs::read_to_string(dir.join("plain.pat")).unwrap();
        assert!(text.starts_with("%ext ck1\n%version 1.31\n%patch $10 $01\n\n%version 1.31\n"));
        assert!(text.contains("%patch $3B23 $90 $90 $90 $90 $90 $90 $90 $80 $3E $65 $50 $00\n"));
        assert!(text.ends_with("%patch $3DCC $90 $90\n\n%end\n# notes\n"));
        assert_eq!(status("plain.pat"), Some(Firing::BuiltIn));
        // The executable is left alone; the patcher changes it.
        assert_eq!(fs::read(dir.join("KEEN1.EXE")).unwrap(), exe());

        assert_eq!(
            apply(keen1(), &patch("other.pat"), dir, SPACE).unwrap(),
            Firing::Unavailable
        );
        assert_eq!(fs::read_to_string(dir.join("other.pat")).unwrap(), other);
    }

    #[test]
    fn executables_run_directly_are_patched() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write_folder(dir, &[("keen1.exe", &exe()), ("MENU.EXE", b"MZ")]);
        assert_eq!(
            status(keen1(), &Recipe::Episode, &[dir]),
            Some(Firing::Patchable)
        );
        let menu = Recipe::Program {
            program: "MENU.EXE".into(),
            args: Vec::new(),
        };
        assert_eq!(status(keen1(), &menu, &[dir]), Some(Firing::Unavailable));

        assert_eq!(
            apply(keen1(), &Recipe::Episode, dir, SPACE).unwrap(),
            Firing::Patchable
        );
        let patched = fs::read(dir.join("keen1.exe")).unwrap();
        assert_eq!(&patched[0x20 + 0x1251..][..2], &[0x48, 0x50]);
        assert_eq!(&patched[0x20 + 0x3DCC..][..2], &[0x90, 0x90]);
        assert_eq!(
            status(keen1(), &Recipe::Episode, &[dir]),
            Some(Firing::BuiltIn)
        );
        assert_eq!(
            apply(keen1(), &Recipe::Episode, dir, SPACE).unwrap(),
            Firing::BuiltIn
        );
    }

    #[test]
    fn batch_files_count_every_patch_they_run() {
        let tmp = tempfile::tempdir().unwrap();
        let (base, modf) = (tmp.path().join("base"), tmp.path().join("mod"));
        write_folder(&base, &[("KEEN1.EXE", &exe())]);
        let built_in = format!("{MOD_LINES}%end\n");
        write_folder(
            &modf,
            &[
                ("CK1PATCH.EXE", b"p"),
                ("EASY.PAT", built_in.as_bytes()),
                ("HARD.PAT", built_in.as_bytes()),
                ("PLAIN.PAT", b"%patch $10 $01\n"),
                (
                    "both.bat",
                    b"@echo off\r\nck1patch easy\r\nCK1PATCH.EXE hard.pat\r\n",
                ),
                (
                    "mixed.bat",
                    b"ck1patch easy.pat\r\nck1patch plain.pat\r\nkeen1\r\n",
                ),
                ("menu.bat", b"choice\r\ngoto end\r\n"),
                // A renamed patcher and patch, as Norp the Yorp 3 ships.
                ("NORPER.EXE", b"MZ\0\0\0\0\0\0\x02\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0Usage: CK1PATCH {patchfile}"),
                ("EASY.NY1", built_in.as_bytes()),
                ("renamed.bat", b"norper easy.ny1\r\n"),
                // A long name called by its DOS alias, as Merry Keenmas does.
                ("dunepatch.EXE", b"MZ\0\0\0\0\0\0\x02\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0Usage: CK1PATCH {patchfile}"),
                ("short.bat", b"dunepa~1 easy.ny1\r\n"),
            ],
        );
        let dirs = [modf.as_path(), base.as_path()];
        let batch = |f: &str| Recipe::Batch { file: f.into() };
        assert_eq!(
            status(keen1(), &batch("both.bat"), &dirs),
            Some(Firing::BuiltIn)
        );
        assert_eq!(
            status(keen1(), &batch("mixed.bat"), &dirs),
            Some(Firing::Patchable)
        );
        assert_eq!(
            status(keen1(), &batch("menu.bat"), &dirs),
            Some(Firing::Unavailable)
        );
        assert_eq!(
            status(keen1(), &batch("renamed.bat"), &dirs),
            Some(Firing::BuiltIn)
        );
        assert_eq!(
            status(keen1(), &batch("short.bat"), &dirs),
            Some(Firing::BuiltIn)
        );
        assert_eq!(
            status(catalog::game("keen4").unwrap(), &Recipe::Episode, &dirs),
            None
        );
    }

    #[test]
    fn launchers_patch_every_patch_file_they_name() {
        // As Keen Q's KEENQ.COM, a compiled batch file swapping two patches.
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write_folder(
            dir,
            &[
                ("KEEN1.EXE", &exe()),
                ("CK1PATCH.EXE", b"p"),
                ("GEEL.PAT", b"%ext ck1\n%end\n"),
                ("GEEL3.PAT", b"%ext ck1\n%end\n"),
                (
                    "KEENQ.COM",
                    b"RENAME GEEL3.PAT GEEL.PAT\0CK1patch.exe\0 geel.pat\r",
                ),
            ],
        );
        let launcher = Recipe::Program {
            program: "KEENQ.COM".into(),
            args: Vec::new(),
        };
        assert_eq!(status(keen1(), &launcher, &[dir]), Some(Firing::Patchable));
        assert_eq!(
            apply(keen1(), &launcher, dir, SPACE).unwrap(),
            Firing::Patchable
        );
        for name in ["GEEL.PAT", "GEEL3.PAT"] {
            let text = fs::read_to_string(dir.join(name)).unwrap();
            assert!(text.contains("%patch $3DCC $90 $90\n"), "{name}");
        }
        assert_eq!(status(keen1(), &launcher, &[dir]), Some(Firing::BuiltIn));
    }

    #[test]
    fn other_versions_of_the_game_are_named() {
        let tmp = tempfile::tempdir().unwrap();
        let (base, modf) = (tmp.path().join("base"), tmp.path().join("mod"));
        // A beta's executable: the code is elsewhere.
        write_folder(&base, &[("KEEN1.EXE", b"MZ       ")]);
        write_folder(&modf, &[("LEVEL01.CK1", b"l")]);
        let dirs = [modf.as_path(), base.as_path()];
        let status = |v| profile_status(keen1(), &Recipe::Episode, &dirs, v);
        assert_eq!(status(Some("keen1-beta-dec")), Some(Firing::OtherVersion));
        assert_eq!(status(Some("keen1-1.31")), Some(Firing::Unavailable));
        assert_eq!(status(None), Some(Firing::Unavailable));

        // With its own executable the mod doesn't depend on the version.
        write_folder(&modf, &[("KEEN1.EXE", b"MZ       ")]);
        assert_eq!(status(Some("keen1-beta-dec")), Some(Firing::Unavailable));
        write_folder(&modf, &[("KEEN1.EXE", &exe())]);
        assert_eq!(status(Some("keen1-beta-dec")), Some(Firing::Patchable));
    }

    /// Every release as shipped takes the patch, packed or not, and none of
    /// its writes touches anything else.
    ///
    /// `cargo test --lib firing -- --ignored`
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn releases_as_shipped() {
        let folders = [
            "Commander Keen 1 v1.31",
            "Commander Keen 2 v.1.31",
            "Commander Keen 3 v1.31",
            "Commander Keen 1 v1.32",
            "Commander Keen 1 v1.34",
            "Commander Keen 2 v1.32",
            "Commander Keen 3 v1.32",
        ];
        for (episode, folder) in EPISODES.iter().zip(folders) {
            assert!(folder.ends_with(episode.version), "{folder}");
            let tmp = tempfile::tempdir().unwrap();
            let game = catalog::game(episode.game).unwrap();
            let exe = &game.executables[0];
            let shipped = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../.local/games/versions")
                .join(folder)
                .join(exe);
            fs::copy(&shipped, tmp.path().join(exe)).unwrap();
            let dirs = [tmp.path()];
            let status = || status(game, &Recipe::Episode, &dirs);
            assert_eq!(status(), Some(Firing::Patchable), "{folder}");
            apply(game, &Recipe::Episode, tmp.path(), 0x1E).unwrap();
            let mut want = image(&shipped).unwrap();
            for site in episode.sites_for(0x1E) {
                want[site.offset..][..site.patched.len()].copy_from_slice(&site.patched);
            }
            assert_eq!(image(&tmp.path().join(exe)), Some(want), "{folder}");
            fs::copy(&shipped, tmp.path().join(exe)).unwrap();
            apply(game, &Recipe::Episode, tmp.path(), SPACE).unwrap();
            assert_eq!(status(), Some(Firing::BuiltIn), "{folder}");
        }
    }

    #[test]
    fn later_releases_only_without_a_patch_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let later = episodes("keen1").find(|e| e.version == "1.34").unwrap();
        write_folder(
            dir,
            &[
                ("KEEN1.EXE", &exe_of(later)),
                ("mod.pat", b"%ext ck1\n%end\n"),
            ],
        );
        let version = Some("keen1-1.34");
        assert_eq!(
            profile_status(keen1(), &patch("mod.pat"), &[dir], version),
            Some(Firing::OtherVersion)
        );
        assert_eq!(
            profile_status(keen1(), &Recipe::Episode, &[dir], version),
            Some(Firing::Patchable)
        );
        apply(keen1(), &Recipe::Episode, dir, SPACE).unwrap();
        let patched = fs::read(dir.join("KEEN1.EXE")).unwrap();
        assert_eq!(patched[0x20 + 0x1271..][..2], [0xBC, 0x4D]);
        assert_eq!(
            patched[0x20 + 0x3BA1 + 7..][..5],
            [0x80, 0x3E, 0xD9, 0x4D, 0]
        );
    }

    #[test]
    fn fire_key_address_follows_the_scancode() {
        for episode in &EPISODES {
            let at = (episode.space - 0x39 + 0x1E).to_le_bytes();
            let site = &episode.sites_for(0x1E)[2];
            assert_eq!(&site.patched[9..11], &at[..], "{}", episode.game);
            assert_eq!(
                episode.sites_for(SPACE)[2].patched,
                episode.sites()[2].patched
            );
        }
        // Enter stays the status window.
        assert_eq!(
            EPISODES[0].sites_for(0x1E)[0].patched,
            0x5048u16.to_le_bytes()
        );
    }

    #[test]
    fn built_in_patch_gets_the_key() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let built_in = format!("%ext ck1\n#Space fires\n{MOD_LINES}%end\n");
        write_folder(
            dir,
            &[("KEEN1.EXE", &exe()), ("mod.pat", built_in.as_bytes())],
        );
        apply(keen1(), &patch("mod.pat"), dir, SPACE).unwrap();
        assert_eq!(fs::read_to_string(dir.join("mod.pat")).unwrap(), built_in);

        apply(keen1(), &patch("mod.pat"), dir, 0x1E).unwrap();
        let text = fs::read_to_string(dir.join("mod.pat")).unwrap();
        // 0x502C + 0x1E, after the mod's own lines.
        let line = "%patch $3B23 $90 $90 $90 $90 $90 $90 $90 $80 $3E $4A $50 $00\n";
        assert!(text.find(line).unwrap() > text.find("#Space fires").unwrap());
    }

    #[test]
    fn space_writes_what_it_always_did() {
        assert_eq!(EPISODES[0].patch_lines(SPACE).matches("$65 $50").count(), 6);
    }

    #[test]
    fn other_keys_patch_an_executable_run_directly() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write_folder(dir, &[("KEEN1.EXE", &exe())]);
        apply(keen1(), &Recipe::Episode, dir, 0x1E).unwrap();
        let out = fs::read(dir.join("KEEN1.EXE")).unwrap();
        let at = 0x20 + 0x3B23 + 9;
        assert_eq!(&out[at..at + 2], &0x504Au16.to_le_bytes());
    }
}
