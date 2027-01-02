use std::path::PathBuf;

use super::patches::{KDREAMS_113, KEEN1, KEEN4, KEEN6};
use super::*;
use crate::catalog;
use crate::patchfile::tests::exe as unpacked_exe;
use crate::patchfile::{apply_writes, tokens, value};
use crate::source::testutil::write_folder;

fn keen4() -> &'static Game {
    catalog::game("keen4").unwrap()
}

/// An unpacked KEEN4E.EXE whose code is as shipped at the patch's sites,
/// with a relocation inside the first one.
pub fn exe() -> Vec<u8> {
    let mut image = vec![0u8; 0x1E000];
    ship(&mut image, KEEN4);
    let reloc = KEEN4[0].offset + 48;
    unpacked_exe(&[((reloc & 0xF) as u16, (reloc >> 4) as u16)], &image)
}

fn patch(name: &str) -> Recipe {
    Recipe::Patch {
        patcher: "CK4PATCH.EXE".into(),
        patch: name.into(),
        args: Vec::new(),
    }
}

/// Writes the code as shipped at `sites` into `image`.
fn ship(image: &mut [u8], sites: &[Site]) {
    for site in sites {
        image[site.offset..][..site.original.len()].copy_from_slice(site.original);
    }
}

/// `recipe` takes the patch in `dir`, and has it then.
fn takes_patch(game: &Game, recipe: &Recipe, dir: &Path) {
    let status = || status(game, recipe, &[dir]);
    assert_eq!(status(), Some(QuickSave::Patchable), "{recipe:?}");
    apply(game, recipe, dir).unwrap();
    assert_eq!(status(), Some(QuickSave::BuiltIn), "{recipe:?}");
}

/// An archive `pnpm index:check` cached, by SHA-256.
fn cached(sha256: &str) -> zip::ZipArchive<fs::File> {
    archive(&format!("index-cache/{sha256}.zip"))
}

/// An archive in `.local/mods`.
fn archive(name: &str) -> zip::ZipArchive<fs::File> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../.local/mods")
        .join(name);
    zip::ZipArchive::new(fs::File::open(path).expect(name)).unwrap()
}

/// Writes the archive's files that `wanted` takes by name into `dir`,
/// without their folders.
fn extract_flat(mut archive: zip::ZipArchive<fs::File>, dir: &Path, wanted: fn(&str) -> bool) {
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let name = String::from_utf8_lossy(file.name_raw()).into_owned();
        let name = name.rsplit('/').next().unwrap();
        if !name.is_empty() && wanted(name) {
            let mut out = fs::File::create(dir.join(name)).unwrap();
            std::io::copy(&mut file, &mut out).unwrap();
        }
    }
}

/// `$KEEN_GAMES`, the test games.
fn games() -> PathBuf {
    PathBuf::from(std::env::var("KEEN_GAMES").expect("KEEN_GAMES"))
}

/// `$KEEN_MOD`, a folder with the files of a mod that isn't in the index.
fn mod_files() -> Option<PathBuf> {
    let files = std::env::var_os("KEEN_MOD").map(PathBuf::from);
    if files.is_none() {
        eprintln!("no KEEN_MOD, nothing checked");
    }
    files
}

/// Copies the files in `from`, not its folders.
fn copy_files(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for file in fs::read_dir(from).unwrap() {
        let file = file.unwrap();
        if file.file_type().unwrap().is_file() {
            fs::copy(file.path(), to.join(file.file_name())).unwrap();
        }
    }
}

/// Copies the patched files in `dir` to `sub` in `$KEEN_OUT`, if it's set,
/// to play them.
fn keep(dir: &Path, sub: &str) {
    if let Some(out) = std::env::var_os("KEEN_OUT") {
        copy_files(dir, &Path::new(&out).join(sub));
    }
}

/// The relocations of an executable, as offsets into its load image.
fn relocations(exe: &[u8]) -> Vec<usize> {
    let word = |at: usize| usize::from(u16::from_le_bytes([exe[at], exe[at + 1]]));
    let table = word(0x18);
    (0..word(6))
        .map(|i| word(table + i * 4 + 2) * 16 + word(table + i * 4))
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
    assert_eq!(out.len(), header + 0x1E000);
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
            (
                "ep58.pat",
                b"%ext ck4\n%patch $1A3A8 $55 $8B $EC $83 $7E $06 $00\n%end\n",
            ),
        ],
    );
    let status = |p: &str| status(keen4(), &patch(p), &[dir]);
    assert_eq!(status("hooked.pat"), Some(QuickSave::ModPatches));
    assert_eq!(
        apply(keen4(), &patch("hooked.pat"), dir).unwrap(),
        QuickSave::ModPatches
    );
    assert_eq!(fs::read_to_string(dir.join("hooked.pat")).unwrap(), hooked);

    // Episode 58's own code in `US_CenterSaveWindow` isn't in the way.
    assert_eq!(status("ep58.pat"), Some(QuickSave::Patchable));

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
fn patch_files_stay_as_they_are_for_a_patcher_without_rw_values() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let plain = "%ext ck4\n%version 1.4\n%end\n";
    // Not one known to take `RW` values, as CKPatch 0.9.
    write_folder(
        dir,
        &[
            ("KEEN4E.EXE", &exe()),
            ("plain.pat", plain.as_bytes()),
            ("CK4PATCH.EXE", b"MZ old patcher"),
        ],
    );
    let recipe = patch("plain.pat");
    assert_eq!(
        status(keen4(), &recipe, &[dir]),
        Some(QuickSave::OldPatcher)
    );
    apply(keen4(), &recipe, dir).unwrap();
    assert_eq!(fs::read_to_string(dir.join("plain.pat")).unwrap(), plain);
    // Run directly, the game still gets it.
    assert_eq!(
        status(keen4(), &Recipe::Episode, &[dir]),
        Some(QuickSave::Patchable)
    );
}

#[test]
fn an_executable_changed_where_the_patch_goes_is_the_mods_own() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut exe = exe();
    exe[0x20 + KEEN4[2].offset] = 0x90;
    write_folder(dir, &[("KEEN4E.EXE", &exe)]);
    assert_eq!(
        status(keen4(), &Recipe::Episode, &[dir]),
        Some(QuickSave::OwnExe)
    );
    assert_eq!(
        apply(keen4(), &Recipe::Episode, dir).unwrap(),
        QuickSave::OwnExe
    );
    assert_eq!(fs::read(dir.join("KEEN4E.EXE")).unwrap(), exe);
}

#[test]
fn a_batch_file_that_runs_neither_game_nor_patcher_is_unknown() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write_folder(
        dir,
        &[
            ("KEEN4E.EXE", &exe()),
            ("PLAY.BAT", b"@echo off\r\nRANDOM.EXE\r\n"),
        ],
    );
    let recipe = Recipe::Batch {
        file: "PLAY.BAT".into(),
    };
    assert_eq!(status(keen4(), &recipe, &[dir]), Some(QuickSave::Unknown));
    assert!(!QuickSave::Unknown.available());
}

/// A mod whose menu `play.bat` starts whole games in `KEEN/` and
/// `CRAIG/`, and one in `FUTURE/` it writes itself.
fn mod_with_parts(files: &Path) -> ModLayer {
    ModLayer {
        files: files.to_path_buf(),
        base: None,
        recipe: Recipe::Batch {
            file: "play.bat".into(),
        },
        save_dirs: ["KEEN", "CRAIG", "FUTURE"]
            .iter()
            .map(|d| serde_json::from_value(serde_json::json!({"dir": d, "name": d})).unwrap())
            .collect(),
    }
}

#[test]
fn games_in_folders_a_menu_starts_are_patched_each() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let pat = b"%ext ck4\n%end\n";
    let bat = b"@echo off\r\nCK4PATCH.EXE abiathar.pat\r\n";
    let patcher = ckpatch::bundled("keen4").unwrap().1;
    write_folder(dir, &[("play.bat", b"MKLAUNCH.EXE /b a.bat b.bat\r\n")]);
    for part in ["KEEN", "CRAIG"] {
        let files: [(&str, &[u8]); 5] = [
            ("KEEN4E.EXE", &exe()),
            ("CK4PATCH.EXE", patcher),
            ("abiathar.pat", pat),
            // Two batch files for one patch file: it goes in once.
            ("file.bat", bat),
            ("REVIVAL.bat", bat),
        ];
        write_folder(&dir.join(part), &files);
    }
    write_folder(&dir.join("FUTURE"), &[("CK4PATCH.EXE", patcher)]);
    let layer = mod_with_parts(dir);
    let status = || profile_status(keen4(), Some(&layer), &[dir]);
    assert_eq!(status(), Some(QuickSave::Patchable));
    apply_profile(keen4(), Some(&layer), dir).unwrap();
    assert_eq!(status(), Some(QuickSave::BuiltIn));
    for part in ["KEEN", "CRAIG"] {
        let text = fs::read_to_string(dir.join(part).join("abiathar.pat")).unwrap();
        assert_eq!(text.matches("# QuickSave").count(), 1, "{part}");
    }

    // One that can't take it stops it for all.
    let hooked = "%ext ck4\n%patch $7976 $90\n%end\n";
    fs::write(dir.join("KEEN/abiathar.pat"), pat).unwrap();
    fs::write(dir.join("CRAIG/abiathar.pat"), hooked).unwrap();
    assert_eq!(
        apply_profile(keen4(), Some(&layer), dir).unwrap(),
        QuickSave::ModPatches
    );
    assert_eq!(fs::read(dir.join("KEEN/abiathar.pat")).unwrap(), pat);
}

/// Revival of Bliss takes QuickSave as Keen and as Craig. Reads the
/// archive `pnpm index:check` cached.
///
/// `cargo test quicksave::tests::revival_of_bliss -- --ignored`
#[test]
#[ignore = "needs the index's cached downloads"]
fn revival_of_bliss() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    cached("374bbf6f22c5c1443b9f628d552555d0988a291ba52738e32a3485d1bd709c8c")
        .extract(dir)
        .unwrap();
    let layer = mod_with_parts(dir);
    let status = || profile_status(keen4(), Some(&layer), &[dir]);
    assert_eq!(status(), Some(QuickSave::Patchable));
    apply_profile(keen4(), Some(&layer), dir).unwrap();
    assert_eq!(status(), Some(QuickSave::BuiltIn));
    for part in ["KEEN", "CRAIG"] {
        let text = fs::read(dir.join(part).join("abiathar.pat")).unwrap();
        let text = String::from_utf8_lossy(&text);
        assert_eq!(text.matches("# QuickSave").count(), 1, "{part}");
    }
}

/// Skater Squirrel takes its own table. Reads the archive
/// `pnpm index:check` cached.
///
/// `cargo test quicksave::tests::skater_squirrel -- --ignored`
#[test]
#[ignore = "needs the index's cached downloads"]
fn skater_squirrel() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    cached("c309a1f0279996f07d31736d5d6dca4caa3b66c09c7530f6eecc5286ad96b038")
        .extract(dir)
        .unwrap();
    let recipe = patch("PAT.PAT");
    takes_patch(keen4(), &recipe, dir);
    let text = fs::read(dir.join("PAT.PAT")).unwrap();
    // The panel's call where the mod moved it.
    assert!(String::from_utf8_lossy(&text).contains("%patch $7990 $9A $CF $06 $1460RW\n"));
}

/// Save the Quillsheep takes its own table, with the patcher BloogBase
/// brings in place of its CK4PATCH 0.9.0. Reads the archive in
/// `.local/mods`, as the mod isn't in the index; `KEEN_OUT`, a folder,
/// gets the patched mod, to play it.
///
/// `cargo test quicksave::tests::quillsheep -- --ignored`
#[test]
#[ignore = "needs the mod's archive"]
fn quillsheep() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    archive("m.xky_rauh.save_the_quillsheep.k4.2007-07-14.zip")
        .extract(dir)
        .unwrap();
    let recipe = patch("xky4mm.PAT");
    takes_patch(keen4(), &recipe, dir);
    let bundled = ckpatch::bundled("keen4").unwrap().1;
    assert!(fs::read(dir.join("CK4PATCH.EXE")).unwrap() == *bundled);
    keep(dir, "");
}

/// The Composite CGA Editions take the patch for v1.4 CGA. Reads the
/// archives `pnpm index:check` cached; `KEEN_OUT`, a folder, gets the
/// patched mods, to play them.
///
/// `KEEN_GAMES=<absolute path> cargo test quicksave::tests::composite -- --ignored`
#[test]
#[ignore = "needs the index's cached downloads"]
fn composite_cga_editions() {
    let games = games();
    for (episode, sha256) in [
        (
            4,
            "a35f6cfa9b1f32b20b4b8d23a85cb93f7e2f2235915c1c7142b6db6f5ca04de6",
        ),
        (
            5,
            "939be7db71f58279ec49ca1d48b2ff7a97e64f1a00795907c54006b050e90f90",
        ),
    ] {
        let game = catalog::game(&format!("keen{episode}")).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        cached(sha256).extract(dir).unwrap();
        let shipped = games.join(format!("versions/Commander Keen {episode} v1.4 CGA"));
        let exe = format!("KEEN{episode}C.EXE");
        fs::copy(shipped.join(&exe), dir.join(&exe)).unwrap();
        let recipe = Recipe::Patch {
            patcher: format!("CK{episode}PATCH.EXE"),
            patch: format!("KEEN{episode}C16.PAT"),
            args: Vec::new(),
        };
        takes_patch(game, &recipe, dir);
        let text = fs::read(dir.join(format!("KEEN{episode}C16.PAT"))).unwrap();
        let text = String::from_utf8_lossy(&text);
        assert!(text.contains("%version cga-1.4\n# QuickSave"));
        keep(dir, &format!("keen{episode}"));
    }
}

/// The Prisoner's Dilemma takes the patch for Keen as for Rick: its
/// menu puts a patch file together from `patch1.ck6` or `patch2.ck6`
/// and `patch3.ck6`. Reads the archive `pnpm index:check` cached;
/// `KEEN_OUT`, a folder, gets the patched mod, to play it.
///
/// `KEEN_GAMES=<absolute path> cargo test quicksave::tests::prisoners -- --ignored`
#[test]
#[ignore = "needs the index's cached downloads"]
fn prisoners_dilemma() {
    let games = games();
    let game = catalog::game("keen6").unwrap();
    // v1.1 and v1.0
    for (sha256, menu) in [
        (
            "8e250a1bd43df6101124f9a0138fb0d38e44aa3a660041bf3667ccc41e8f887e",
            "DILEMMA.EXE",
        ),
        (
            "4a4f0fb8d5d75b5c16fced2f0111e765ad4179be177122e23b0f7a8bdeb68352",
            "CK6start.EXE",
        ),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        extract_flat(cached(sha256), dir, |_| true);
        fs::copy(
            games.join("versions/Commander Keen 6 v1.4/KEEN6.EXE"),
            dir.join("KEEN6.EXE"),
        )
        .unwrap();
        let recipe = Recipe::Program {
            program: menu.into(),
            args: Vec::new(),
        };
        // What the game runs as, with the patch file as the menu writes it.
        let played = |start: &str| {
            let mut text = fs::read(dir.join(start)).unwrap();
            text.extend(fs::read(dir.join("patch3.ck6")).unwrap());
            let mut image = crate::patchfile::image(&dir.join("KEEN6.EXE")).unwrap();
            let text = String::from_utf8_lossy(&text).into_owned();
            apply_writes(&mut image, &text, &Files(&[dir]), "1.4");
            image
        };
        let starts = ["patch1.ck6", "patch2.ck6"];
        let mut expected = starts.map(played);
        for image in &mut expected {
            for s in KEEN6 {
                let at = s.offset..s.offset + s.original.len();
                assert!(image[at.clone()] == *s.original, "{:#X}", s.offset);
                image[at].copy_from_slice(s.patched);
            }
        }
        takes_patch(game, &recipe, dir);
        assert!(starts.map(played) == expected);
        // Rick's saves have an extension of their own, for the notices.
        let layers = crate::profiles::Layers {
            lower: None,
            upper: dir.join("state"),
            mod_layer: Some(ModLayer {
                files: dir.to_path_buf(),
                base: None,
                recipe: recipe.clone(),
                save_dirs: Vec::new(),
            }),
        };
        let played = crate::saves::profile_game("keen6", &layers).unwrap();
        assert_eq!(played.saves, ["SAVEGAM?.CK6", "SAVEGAM?.RU6"], "{menu}");
        keep(dir, menu);
    }
}

/// The Rapid Pack takes Keen 6's patch, with the patcher BloogBase
/// brings in place of its CK6PATCH 0.5.1 and its patch file rewritten.
/// Not in the index, so `KEEN_MOD` is a folder with its files;
/// `KEEN_OUT`, another, gets the patched mod.
///
/// `KEEN_GAMES=… KEEN_MOD=<folder> cargo test quicksave::tests::rapid_pack -- --ignored`
#[test]
#[ignore = "needs the mod's files"]
fn rapid_pack() {
    let Some(shipped) = mod_files() else {
        return;
    };
    let games = games();
    let game = catalog::game("keen6").unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for from in [games.join("versions/Commander Keen 6 v1.4"), shipped] {
        copy_files(&from, dir);
    }
    let recipe = Recipe::Batch {
        file: "GO6.BAT".into(),
    };
    takes_patch(game, &recipe, dir);
    let bundled = ckpatch::bundled("keen6").unwrap().1;
    assert!(fs::read(dir.join("CK6PATCH.EXE")).unwrap() == *bundled);
    keep(dir, "");
}

/// Shadow Jack takes Keen 1's patch: its `%patchfile` lines write only
/// parts of a big file. Not in the index, so `KEEN_MOD` is a folder with
/// its files; `KEEN_OUT`, another, gets the patched mod.
///
/// `KEEN_MOD=<folder> cargo test quicksave::tests::shadow_jack -- --ignored`
#[test]
#[ignore = "needs the mod's files"]
fn shadow_jack() {
    let recipe = Recipe::Batch {
        file: "Shadow.BAT".into(),
    };
    keen1_mod(&recipe, "Shad.pat");
}

/// Keen -6 takes Keen 1's patch: its `KEEN-6.EXE` runs `ck1patch
/// keen1.zat` on the v1.31 it brings. Not in the index, so `KEEN_MOD` is
/// a folder with its files; `KEEN_OUT`, another, gets the patched mod.
///
/// `KEEN_MOD=<folder> cargo test quicksave::tests::keen_minus_6 -- --ignored`
#[test]
#[ignore = "needs the mod's files"]
fn keen_minus_6() {
    let recipe = Recipe::Program {
        program: "KEEN-6.EXE".into(),
        args: Vec::new(),
    };
    keen1_mod(&recipe, "KEEN1.ZAT");
}

/// Keen 1 Randomiser writes its patch file at every start, so Keen 1's
/// patch goes into the executable. `KEEN_MOD` is a folder with its
/// files; `KEEN_OUT`, another, gets the patched mod.
///
/// `KEEN_MOD=<folder> cargo test quicksave::tests::keen_1_randomiser -- --ignored`
#[test]
#[ignore = "needs the mod's files"]
fn keen_1_randomiser() {
    let recipe = Recipe::Batch {
        file: "RNDKEEN1.BAT".into(),
    };
    keen1_mod(&recipe, "KEEN1.EXE");
}

#[test]
fn a_patch_file_made_at_start_leaves_the_executable() {
    let mut image = vec![0u8; 0x7000];
    ship(&mut image, KEEN1);
    let keen1 = unpacked_exe(&[], &image);

    let game = catalog::game("keen1").unwrap();
    let recipe = Recipe::Batch {
        file: "GO.BAT".into(),
    };
    let judged = |batch: &str, more: &[(&str, &[u8])]| {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut files: Vec<(&str, &[u8])> = vec![
            ("GO.BAT", batch.as_bytes()),
            ("KEEN1.EXE", &keen1),
            ("CK1PATCH.EXE", b"MZ"),
            ("MAKE.EXE", b"MZ"),
        ];
        files.extend(more);
        write_folder(dir, &files);
        let before = status(game, &recipe, &[dir]);
        apply(game, &recipe, dir).unwrap();
        (
            before,
            status(game, &recipe, &[dir]),
            fs::read(dir.join("KEEN1.EXE")).unwrap() != keen1,
        )
    };
    let (patchable, built_in, unknown) = (
        Some(QuickSave::Patchable),
        Some(QuickSave::BuiltIn),
        Some(QuickSave::Unknown),
    );
    let made = "MAKE %1\r\nCK1PATCH MADE.PAT\r\n";
    assert_eq!(judged(made, &[]), (patchable, built_in, true));
    // With the patch file there, the patch goes into it.
    let pat: &[u8] = b"%ext ck1\n%version 1.31\n%end\n";
    assert_eq!(
        judged(made, &[("MADE.PAT", pat)]),
        (patchable, built_in, false)
    );
    // Nothing makes it: it's only missing.
    assert_eq!(
        judged("CK1PATCH MADE.PAT\r\n", &[]),
        (unknown, unknown, false)
    );
}

/// The Keen 1 mod in `KEEN_MOD` takes the patch, in `changed` alone.
fn keen1_mod(recipe: &Recipe, changed: &str) {
    let Some(shipped) = mod_files() else {
        return;
    };
    let game = catalog::game("keen1").unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    copy_files(&shipped, dir);
    takes_patch(game, recipe, dir);
    // Only that file changes.
    for file in fs::read_dir(&shipped).unwrap() {
        let name = file.unwrap().file_name();
        let same = fs::read(shipped.join(&name)).unwrap() == fs::read(dir.join(&name)).unwrap();
        assert_eq!(same, !name.eq_ignore_ascii_case(changed), "{name:?}");
    }
    keep(dir, "");
}

/// A patcher `stands_in_for` knows in tests.
pub const OLD_PATCHER: &[u8] = b"MZ stands in for an old patcher";

#[test]
fn the_bundled_patcher_takes_the_place_of_a_known_old_one() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    // A value over $FF, which the old patcher wrote as its low byte.
    let plain = "%ext ck4\n%version 1.4\n%patch $10 $1234\n%end\n";
    write_folder(
        dir,
        &[
            ("KEEN4E.EXE", &exe()),
            ("plain.pat", plain.as_bytes()),
            ("CK4PATCH.EXE", OLD_PATCHER),
        ],
    );
    let recipe = patch("plain.pat");
    assert_eq!(status(keen4(), &recipe, &[dir]), Some(QuickSave::Patchable));
    apply(keen4(), &recipe, dir).unwrap();
    assert_eq!(
        fs::read(dir.join("CK4PATCH.EXE")).unwrap(),
        ckpatch::bundled("keen4").unwrap().1
    );
    let text = fs::read_to_string(dir.join("plain.pat")).unwrap();
    assert!(text.contains("%patch $10 $34\n"), "{text}");
    assert!(text.contains("%patch $7998 $9A $CF $06 $1460RW\n"));
    assert_eq!(status(keen4(), &recipe, &[dir]), Some(QuickSave::BuiltIn));
}

#[test]
fn strings_over_lines_are_rewritten_for_the_stand_in() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let text = "%ext ck4\n%version 1.4\n%patch $10 \"two\nlines\" $00\n%end\n";
    write_folder(
        dir,
        &[
            ("KEEN4E.EXE", &exe()),
            ("plain.pat", text.as_bytes()),
            ("CK4PATCH.EXE", OLD_PATCHER),
        ],
    );
    let recipe = patch("plain.pat");
    assert_eq!(status(keen4(), &recipe, &[dir]), Some(QuickSave::Patchable));
    apply(keen4(), &recipe, dir).unwrap();
    assert!(fs::read(dir.join("CK4PATCH.EXE")).unwrap() != OLD_PATCHER);
    let text = fs::read_to_string(dir.join("plain.pat")).unwrap();
    assert!(text.contains("%patch $10 \"two\\nlines\" $00\n"), "{text}");
    assert_eq!(status(keen4(), &recipe, &[dir]), Some(QuickSave::BuiltIn));
}

#[test]
fn the_bundled_patchers_take_rw_values() {
    for game in ["keen4", "keen5", "keen6", "kdreams"] {
        let exe = ckpatch::bundled(game).unwrap().1;
        assert!(
            READS_RW.contains(&detect::sha256_hex(exe).as_str()),
            "{game}"
        );
    }
}

#[test]
fn lines_stay_short_enough_for_the_patcher() {
    for patch in &PATCHES {
        let lines = patch.lines();
        let end = patch.sites.iter().map(|s| s.offset + s.patched.len());
        let mut image = vec![0u8; end.max().unwrap()];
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

/// The Grand Intelligence Gold's key check has its own patch, which
/// leaves the game's F1-F7 test as the mod changed it.
#[test]
fn a_key_check_for_esc_alone_stays_one() {
    let mut image = vec![0u8; 0x14000];
    ship(&mut image, KDREAMS_113);
    // The first key of the F1-F7 test, as the patch that fits has it.
    let first_key = |image: &[u8]| -> Vec<u8> {
        patches("kdreams")
            .filter(|p| p.classify(image) == Some(QuickSave::Patchable))
            .map(|p| p.sites[2].original[4])
            .collect()
    };
    assert_eq!(first_key(&image), [0x3B]);
    apply_writes(&mut image, "%patch $454C $90", &Files(&[]), "1.13");
    assert_eq!(first_key(&image), [0x90]);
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
/// `KEEN_OUT`, a folder, gets the patched executables, to play them.
///
/// `KEEN_GAMES=<absolute path> cargo test quicksave::tests::real -- --ignored`
#[test]
#[ignore]
fn real_executables() {
    let root = games();
    // Versions without a patch say so.
    for (game, folder, exe) in [
        ("keen1", "Commander Keen 1 v1.1", "KEEN1.EXE"),
        ("keen4", "Commander Keen 4 v1.0", "KEEN4E.EXE"),
        ("keen6", "Commander Keen 6 v1.0 CGA", "KEEN6.EXE"),
    ] {
        let dir = root.join("versions").join(folder);
        assert!(dir.join(exe).is_file(), "{folder}");
        assert_eq!(
            status(
                catalog::game(game).unwrap(),
                &Recipe::Episode,
                &[dir.as_path()]
            ),
            Some(QuickSave::OtherVersion),
            "{folder}"
        );
    }
    for (game, folder, exe) in [
        ("keen1", "Commander Keen 1 v1.31", "KEEN1.EXE"),
        ("keen1", "Commander Keen 1 v1.32", "KEEN1.EXE"),
        ("keen1", "Commander Keen 1 v1.34", "KEEN1.EXE"),
        ("keen2", "Commander Keen 2 v.1.31", "KEEN2.EXE"),
        ("keen3", "Commander Keen 3 v1.31", "KEEN3.EXE"),
        ("keen2", "Commander Keen 2 v1.32", "KEEN2.EXE"),
        ("keen3", "Commander Keen 3 v1.32", "KEEN3.EXE"),
        ("keen4", "Commander Keen 4 v1.4", "KEEN4E.EXE"),
        (
            "keen4",
            "Commander Keen 4 v1.4 FormGen Corporation EGA",
            "KEEN4E.EXE",
        ),
        ("keen5", "Commander Keen 5 v1.4", "KEEN5E.EXE"),
        (
            "keen4",
            "Commander Keen 4 v1.4 GT Interactive Software",
            "KEEN4.EXE",
        ),
        (
            "keen5",
            "Commander Keen 5 v1.4 GT Interactive Software",
            "KEEN5E.exe",
        ),
        ("keen4", "Commander Keen 4 v1.4 CGA", "KEEN4C.EXE"),
        (
            "keen4",
            "Commander Keen 4 v1.4 FormGen Corporation CGA",
            "KEEN4C.EXE",
        ),
        ("keen5", "Commander Keen 5 v1.4 CGA", "KEEN5C.EXE"),
        ("keen6", "Commander Keen 6 v1.4", "KEEN6.EXE"),
        ("keen6", "Commander Keen 6 v1.4 CGA", "KEEN6.EXE"),
        ("keen6", "Commander Keen 6 v1.5", "KEEN6.EXE"),
        ("keen6", "Commander Keen 6 v1.5 CGA", "KEEN6.EXE"),
        ("keen6", "Commander Keen 6 v1.5 (hacked)", "KEEN6.EXE"),
        ("kdreams", "Keen Dreams v1.93 REV 1", "KDREAMS.EXE"),
        ("kdreams", "Keen Dreams v1.13 Shareware", "KDREAMS.EXE"),
    ] {
        let game = catalog::game(game).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let original = root.join("versions").join(folder).join(exe);
        fs::copy(&original, dir.join(exe)).unwrap();
        let shipped = crate::patchfile::image(&original).unwrap();
        let ext = match game.id.as_str() {
            "kdreams" => "kdr".to_string(),
            id => format!("ck{}", &id[4..]),
        };
        let pat = format!("%ext {ext}\n%end\n");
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

        if let Some(out) = std::env::var_os("KEEN_OUT") {
            let out = Path::new(&out).join(folder);
            fs::create_dir_all(&out).unwrap();
            fs::copy(dir.join(exe), out.join(exe)).unwrap();
        }

        // What runs directly is what the patcher would make, and only
        // the patch's bytes changed.
        let direct = crate::patchfile::image(&dir.join(exe)).unwrap();
        let mut via_patcher = shipped.clone();
        let lines = patch_for(game, &shipped).lines();
        apply_writes(
            &mut via_patcher,
            &lines,
            &Files(&dirs),
            patch_for(game, &shipped).version,
        );
        // The patch file has them if its patcher takes them.
        let text = fs::read_to_string(dir.join("q.pat")).unwrap();
        let relocates = patch_for(game, &shipped)
            .sites
            .iter()
            .any(|s| !s.segments.is_empty());
        let rw = patcher_reads_rw(game, &patch("q.pat"), &Files(&dirs));
        assert_eq!(text.contains(&lines), rw || !relocates, "{folder}");
        let first = direct.iter().zip(&via_patcher).position(|(a, b)| a != b);
        assert_eq!((direct.len(), first), (via_patcher.len(), None), "{folder}");
        let changed = shipped.iter().zip(&direct).filter(|(a, b)| a != b).count();
        let most: usize = patch_for(game, &shipped)
            .sites
            .iter()
            .map(|s| s.patched.len())
            .sum();
        assert!(changed <= most, "{folder}");
    }
}

/// Source mods' executables take the patch. Reads the archives
/// `pnpm index:check` cached, by SHA-256. `KEEN_OUT`, a folder, gets the
/// patched executables, to play them.
///
/// `cargo test quicksave::tests::source_mods -- --ignored`
#[test]
#[ignore = "needs the index's cached downloads"]
fn source_mods() {
    // The archive, the program the recipe runs, the ones patched, and
    // how they stand with the patch then.
    let foray: &[&str] = &["FITF-X.EXE", "FITF-C.EXE"];
    for (episode, sha256, program, patched, after) in [
        (
            "keen4",
            "b09318ee02e4a3200005a6f67ad95f3f8fd498e681aaf7ea5bff3829b0d9bb8b",
            "RTTS.EXE",
            &["RTTS.EXE"][..],
            QuickSave::BuiltIn,
        ),
        (
            "keen4",
            "b806be54748e8719b4e81ec34e4118dd5215659445cc5170cbeff5690300d5c0",
            "AREALM.EXE",
            &["AREALM.EXE"],
            QuickSave::BuiltIn,
        ),
        (
            "keen4",
            "349d430301a975905ca3ec4af9bd35a38ec5c0fc7b0c0581bc1a6edcfdf2399e",
            "KDGOLD.EXE",
            &["KDGOLD.EXE"],
            QuickSave::BuiltIn,
        ),
        (
            "keen4",
            "d67f2287f0195b0c1d6b604dd7d27f70d229d71bef73d45766eda5d96aee6bda",
            "KDGOLD.EXE",
            &["KDGOLD.EXE"],
            QuickSave::BuiltIn,
        ),
        (
            "keen5",
            "0a9ea1216d956a5d9c547fd06a4f7632837378a113eee66b50d8a2d09e6620d4",
            "OSI.EXE",
            &["OSI.EXE"],
            QuickSave::BuiltIn,
        ),
        (
            "keen5",
            "f4c8a535fc215d17c33dd95bee8cdb6334bdfd2ca55da2d8e16c38ce8964452c",
            "RCK5.EXE",
            &["RCK5.EXE"],
            QuickSave::BuiltIn,
        ),
        // v2.0a and v2.0
        (
            "keen4",
            "f3b22297d1723a27f357e0e27dbf7de4cff851723aaf42ae94a88ac634dc9649",
            "FITF.EXE",
            foray,
            QuickSave::ModsOwn,
        ),
        (
            "keen4",
            "8b494d04881768e984eace5439a65d945eb0dc7bb2428b01442622ca8092a27d",
            "FITF.EXE",
            foray,
            QuickSave::ModsOwn,
        ),
    ] {
        let game = catalog::game(episode).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        extract_flat(cached(sha256), dir, |name| {
            name.to_ascii_uppercase().ends_with(".EXE")
        });
        let read = |name: &str| fs::read(dir.join(name)).expect(name);
        let starter = read(program);
        let shipped: Vec<Vec<u8>> = patched.iter().map(|n| read(n)).collect();
        let recipe = Recipe::Program {
            program: program.into(),
            args: Vec::new(),
        };
        assert_eq!(
            status(game, &recipe, &[dir]),
            Some(QuickSave::Patchable),
            "{program}"
        );
        apply(game, &recipe, dir).unwrap();
        assert_eq!(status(game, &recipe, &[dir]), Some(after), "{program}");
        if !patched.contains(&program) {
            assert!(read(program) == starter, "{program} stays as it is");
        }

        for (exe, shipped) in patched.iter().zip(&shipped) {
            // Only the patch's places changed, and its far calls relocate.
            let patched = read(exe);
            if let Some(out) = std::env::var_os("KEEN_OUT") {
                let out = Path::new(&out).join("source-mods");
                fs::create_dir_all(&out).unwrap();
                fs::write(out.join(exe), &patched).unwrap();
            }
            let image = keen_graphics::load_image(shipped).unwrap();
            let sites = patch_for(game, &image).sites;
            if after == QuickSave::BuiltIn {
                assert!(saves_as_the_game(&image, sites), "{exe}");
            }
            let mut expected = image.clone();
            // A packed executable's header doesn't list its relocations.
            let unpacked = keen_graphics::unpack_exe(shipped).unwrap();
            let mut relocs: Vec<usize> = relocations(&unpacked);
            for s in sites {
                let end = s.offset + s.patched.len();
                expected[s.offset..end].copy_from_slice(s.patched);
                relocs.retain(|&at| at + 1 < s.offset || at >= end);
            }
            for s in sites {
                relocs.extend(s.segments.iter().map(|at| s.offset + at));
            }
            assert!(
                keen_graphics::load_image(&patched).unwrap() == expected,
                "{exe}"
            );
            let mut got = relocations(&patched);
            got.sort_unstable();
            relocs.sort_unstable();
            assert_eq!(got, relocs, "{exe}");
        }
    }
}

/// Whether QuickSave writes the header of the slot the game's own menu would:
/// `&Games[5]`, as long as a slot is. The game works out `&Games[n]` as
/// `n * size + Games`.
fn saves_as_the_game(image: &[u8], sites: &[Site]) -> bool {
    let word = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]);
    let mut headers = sites
        .iter()
        .flat_map(|s| s.patched.windows(8))
        // mov ax, size; push ax; mov ax, header; push ax
        .filter(|w| w[0] == 0xB8 && w[3] == 0x50 && w[4] == 0xB8 && w[7] == 0x50)
        .map(|w| (word(&w[1..]), word(&w[5..])));
    let known = |(size, header): (u16, u16)| {
        let games = header.wrapping_sub(5 * size).to_le_bytes();
        let size = size.to_le_bytes();
        // mov dx, size; imul dx; add ax, Games
        let long = [0xBA, size[0], size[1], 0xF7, 0xEA, 0x05, games[0], games[1]];
        // imul ax, ax, size; add ax, Games
        let short = [0x6B, 0xC0, size[0], 0x05, games[0], games[1]];
        image.windows(long.len()).any(|w| w == long)
            || image.windows(short.len()).any(|w| w == short)
    };
    let first = headers.next();
    first.is_some_and(known) && headers.all(known)
}

/// The patch for the version whose load image is `shipped`.
fn patch_for(game: &Game, shipped: &[u8]) -> &'static Patch {
    patches(&game.id)
        .find(|p| p.classify(shipped) == Some(QuickSave::Patchable))
        .unwrap()
}

/// The patches' layouts: the games' own, none for source mods.
#[test]
fn the_games_name_their_layout() {
    use super::patches as p;
    let source_mods = [
        p::SHADOWLANDS.as_ptr(),
        p::ATROXIAN_REALM.as_ptr(),
        p::DREAMS_GOLD.as_ptr(),
        p::DREAMS_GOLD_2027.as_ptr(),
        p::FORAY.as_ptr(),
        p::STATION_INFILTRATION.as_ptr(),
        p::DARKALE_LEVELPACK.as_ptr(),
    ];
    let mut without = 0;
    for patch in &PATCHES {
        let layout = if source_mods.contains(&patch.sites.as_ptr()) {
            without += 1;
            None
        } else {
            Some(match patch.game {
                "keen4" => SaveLayout::Levels { at: 128 },
                "keen5" => SaveLayout::Levels { at: 130 },
                "keen6" => SaveLayout::Levels { at: 132 },
                "kdreams" => SaveLayout::Levels { at: 100 },
                _ => SaveLayout::Vorticons,
            })
        };
        assert_eq!(patch.saves, layout, "{} {}", patch.game, patch.version);
    }
    assert_eq!(without, source_mods.len());
}

#[test]
fn a_games_own_exe_has_a_layout() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write_folder(dir, &[("KEEN4E.EXE", &exe())]);
    let layout = || save_layout(keen4(), None, &[dir]);
    assert_eq!(layout(), Some(SaveLayout::Levels { at: 128 }));
    apply(keen4(), &Recipe::Episode, dir).unwrap();
    assert_eq!(layout(), Some(SaveLayout::Levels { at: 128 }));
}

#[test]
fn an_unknown_exe_has_no_layout() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    assert_eq!(save_layout(keen4(), None, &[dir]), None);
    let other = unpacked_exe(&[], &vec![0u8; 0x1E000]);
    write_folder(dir, &[("KEEN4E.EXE", &other)]);
    assert_eq!(save_layout(keen4(), None, &[dir]), None);
}

#[test]
fn games_in_folders_share_a_layout_or_have_none() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let bat = b"@echo off\r\nKEEN4E.EXE\r\n";
    write_folder(dir, &[("play.bat", b"MKLAUNCH.EXE /b a.bat b.bat\r\n")]);
    for part in ["KEEN", "CRAIG"] {
        write_folder(
            &dir.join(part),
            &[("KEEN4E.EXE", &exe()), ("file.bat", bat)],
        );
    }
    let layer = mod_with_parts(dir);
    let layout = || save_layout(keen4(), Some(&layer), &[dir]);
    assert_eq!(layout(), Some(SaveLayout::Levels { at: 128 }));
    let other = unpacked_exe(&[], &vec![0u8; 0x1E000]);
    fs::write(dir.join("CRAIG/KEEN4E.EXE"), other).unwrap();
    assert_eq!(layout(), None);
}

/// Prints the saves in `$KEEN_SAVES` and its folders that don't read as
/// complete with their game's own layout. Source mods and other versions
/// may well be among them.
///
/// `KEEN_SAVES=<absolute path> cargo test quicksave::tests::saves_at_hand -- --ignored --nocapture`
#[test]
#[ignore]
fn saves_at_hand() {
    let root = PathBuf::from(std::env::var_os("KEEN_SAVES").expect("KEEN_SAVES"));
    let (mut dirs, mut whole, mut not) = (vec![root], 0, 0);
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_uppercase();
            let Some(game) = [
                "keen1", "keen2", "keen3", "keen4", "keen5", "keen6", "kdreams",
            ]
            .into_iter()
            .filter_map(catalog::game)
            .find(|g| crate::saves::is_save(g, &name)) else {
                continue;
            };
            let layout = patches(&game.id).next().unwrap().saves.unwrap();
            if keen_saves::is_complete(layout, &fs::read(&path).unwrap()) {
                whole += 1;
            } else {
                not += 1;
                println!("not complete: {}", path.display());
            }
        }
    }
    println!("{whole} complete, {not} not");
    assert!(whole > 0);
}
