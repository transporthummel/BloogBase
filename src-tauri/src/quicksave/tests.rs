use std::path::PathBuf;

use super::patches::{KDREAMS_113, KEEN1, KEEN4, KEEN6};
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
    let mut image = vec![0u8; 0x1E000];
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
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../.local/mods/index-cache/374bbf6f22c5c1443b9f628d552555d0988a291ba52738e32a3485d1bd709c8c.zip",
    );
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    zip::ZipArchive::new(fs::File::open(archive).unwrap())
        .unwrap()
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
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../.local/mods/index-cache/c309a1f0279996f07d31736d5d6dca4caa3b66c09c7530f6eecc5286ad96b038.zip",
    );
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    zip::ZipArchive::new(fs::File::open(archive).unwrap())
        .unwrap()
        .extract(dir)
        .unwrap();
    let recipe = patch("PAT.PAT");
    assert_eq!(status(keen4(), &recipe, &[dir]), Some(QuickSave::Patchable));
    apply(keen4(), &recipe, dir).unwrap();
    assert_eq!(status(keen4(), &recipe, &[dir]), Some(QuickSave::BuiltIn));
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
    let archive = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../.local/mods/m.xky_rauh.save_the_quillsheep.k4.2007-07-14.zip");
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    zip::ZipArchive::new(fs::File::open(archive).unwrap())
        .unwrap()
        .extract(dir)
        .unwrap();
    let recipe = patch("xky4mm.PAT");
    assert_eq!(status(keen4(), &recipe, &[dir]), Some(QuickSave::Patchable));
    apply(keen4(), &recipe, dir).unwrap();
    assert_eq!(status(keen4(), &recipe, &[dir]), Some(QuickSave::BuiltIn));
    let bundled = ckpatch::bundled("keen4").unwrap().1;
    assert!(fs::read(dir.join("CK4PATCH.EXE")).unwrap() == *bundled);
    if let Some(out) = std::env::var_os("KEEN_OUT") {
        for file in fs::read_dir(dir).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), Path::new(&out).join(file.file_name())).unwrap();
        }
    }
}

/// The Composite CGA Editions take the patch for v1.4 CGA. Reads the
/// archives `pnpm index:check` cached; `KEEN_OUT`, a folder, gets the
/// patched mods, to play them.
///
/// `KEEN_GAMES=<absolute path> cargo test quicksave::tests::composite -- --ignored`
#[test]
#[ignore = "needs the index's cached downloads"]
fn composite_cga_editions() {
    let games = PathBuf::from(std::env::var("KEEN_GAMES").expect("KEEN_GAMES"));
    let cache = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.local/mods/index-cache");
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
        let archive = fs::File::open(cache.join(format!("{sha256}.zip"))).unwrap();
        zip::ZipArchive::new(archive).unwrap().extract(dir).unwrap();
        let shipped = games.join(format!("versions/Commander Keen {episode} v1.4 CGA"));
        let exe = format!("KEEN{episode}C.EXE");
        fs::copy(shipped.join(&exe), dir.join(&exe)).unwrap();
        let recipe = Recipe::Patch {
            patcher: format!("CK{episode}PATCH.EXE"),
            patch: format!("KEEN{episode}C16.PAT"),
            args: Vec::new(),
        };
        assert_eq!(status(game, &recipe, &[dir]), Some(QuickSave::Patchable));
        apply(game, &recipe, dir).unwrap();
        assert_eq!(status(game, &recipe, &[dir]), Some(QuickSave::BuiltIn));
        let text = fs::read(dir.join(format!("KEEN{episode}C16.PAT"))).unwrap();
        let text = String::from_utf8_lossy(&text);
        assert!(text.contains("%version cga-1.4\n# QuickSave"));
        if let Some(out) = std::env::var_os("KEEN_OUT") {
            let out = Path::new(&out).join(format!("keen{episode}"));
            fs::create_dir_all(&out).unwrap();
            for file in fs::read_dir(dir).unwrap() {
                let file = file.unwrap();
                fs::copy(file.path(), out.join(file.file_name())).unwrap();
            }
        }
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
    let games = PathBuf::from(std::env::var("KEEN_GAMES").expect("KEEN_GAMES"));
    let cache = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.local/mods/index-cache");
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
        let archive = fs::File::open(cache.join(format!("{sha256}.zip"))).unwrap();
        let mut archive = zip::ZipArchive::new(archive).unwrap();
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).unwrap();
            let name = String::from_utf8_lossy(file.name_raw()).into_owned();
            if !name.ends_with('/') {
                let mut out = fs::File::create(dir.join(name.rsplit('/').next().unwrap())).unwrap();
                std::io::copy(&mut file, &mut out).unwrap();
            }
        }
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
        assert_eq!(status(game, &recipe, &[dir]), Some(QuickSave::Patchable));
        apply(game, &recipe, dir).unwrap();
        assert_eq!(status(game, &recipe, &[dir]), Some(QuickSave::BuiltIn));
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
        if let Some(out) = std::env::var_os("KEEN_OUT") {
            let out = Path::new(&out).join(menu);
            fs::create_dir_all(&out).unwrap();
            for file in fs::read_dir(dir).unwrap() {
                let file = file.unwrap();
                fs::copy(file.path(), out.join(file.file_name())).unwrap();
            }
        }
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
    let Some(shipped) = std::env::var_os("KEEN_MOD").map(PathBuf::from) else {
        eprintln!("no KEEN_MOD, nothing checked");
        return;
    };
    let games = PathBuf::from(std::env::var("KEEN_GAMES").expect("KEEN_GAMES"));
    let game = catalog::game("keen6").unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for from in [games.join("versions/Commander Keen 6 v1.4"), shipped] {
        for file in fs::read_dir(from).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), dir.join(file.file_name())).unwrap();
        }
    }
    let recipe = Recipe::Batch {
        file: "GO6.BAT".into(),
    };
    assert_eq!(status(game, &recipe, &[dir]), Some(QuickSave::Patchable));
    apply(game, &recipe, dir).unwrap();
    assert_eq!(status(game, &recipe, &[dir]), Some(QuickSave::BuiltIn));
    let bundled = ckpatch::bundled("keen6").unwrap().1;
    assert!(fs::read(dir.join("CK6PATCH.EXE")).unwrap() == *bundled);
    if let Some(out) = std::env::var_os("KEEN_OUT") {
        for file in fs::read_dir(dir).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), Path::new(&out).join(file.file_name())).unwrap();
        }
    }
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
    for site in KEEN1 {
        image[site.offset..][..site.original.len()].copy_from_slice(site.original);
    }
    let mut keen1 = vec![0u8; 0x20];
    keen1[..2].copy_from_slice(b"MZ");
    let size = 0x20 + image.len();
    keen1[2..4].copy_from_slice(&((size % 512) as u16).to_le_bytes());
    keen1[4..6].copy_from_slice(&(size.div_ceil(512) as u16).to_le_bytes());
    keen1[8] = 2; // header paragraphs
    keen1[0x18] = 0x1C;
    keen1.extend(image);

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
    let Some(shipped) = std::env::var_os("KEEN_MOD").map(PathBuf::from) else {
        eprintln!("no KEEN_MOD, nothing checked");
        return;
    };
    let game = catalog::game("keen1").unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let copy = |from: &Path, to: &Path| {
        for file in fs::read_dir(from).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), to.join(file.file_name())).unwrap();
        }
    };
    copy(&shipped, dir);
    assert_eq!(status(game, recipe, &[dir]), Some(QuickSave::Patchable));
    apply(game, recipe, dir).unwrap();
    assert_eq!(status(game, recipe, &[dir]), Some(QuickSave::BuiltIn));
    // Only that file changes.
    for file in fs::read_dir(&shipped).unwrap() {
        let name = file.unwrap().file_name();
        let same = fs::read(shipped.join(&name)).unwrap() == fs::read(dir.join(&name)).unwrap();
        assert_eq!(same, !name.eq_ignore_ascii_case(changed), "{name:?}");
    }
    if let Some(out) = std::env::var_os("KEEN_OUT") {
        copy(dir, Path::new(&out));
    }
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
    for site in KDREAMS_113 {
        image[site.offset..site.offset + site.original.len()].copy_from_slice(site.original);
    }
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
    let root = PathBuf::from(std::env::var("KEEN_GAMES").expect("KEEN_GAMES"));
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
    use std::io::Read;

    let cache = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.local/mods/index-cache");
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
        let archive = fs::File::open(cache.join(format!("{sha256}.zip"))).expect(program);
        let mut archive = zip::ZipArchive::new(archive).unwrap();
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).unwrap();
            let name = String::from_utf8_lossy(file.name_raw()).into_owned();
            let name = name.rsplit('/').next().unwrap();
            if name.to_ascii_uppercase().ends_with(".EXE") {
                let mut exe = Vec::new();
                file.read_to_end(&mut exe).unwrap();
                fs::write(dir.join(name), exe).unwrap();
            }
        }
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

/// The patch for the version whose load image is `shipped`.
fn patch_for(game: &Game, shipped: &[u8]) -> &'static Patch {
    patches(&game.id)
        .find(|p| p.classify(shipped) == Some(QuickSave::Patchable))
        .unwrap()
}
