//! Mods whose entry names a root folder (launchers like Revival of Bliss), and their saves.

use super::*;

/// Revival of Bliss: a launcher in the archive's root starts one of three
/// folders, each a whole game.
const REVIVAL: &[(&str, &[u8])] = &[
    ("play.bat", b"@echo off\r\ncls\r\n_lfilea.bat %1\r\n"),
    (
        "_lfilea.bat",
        b"@echo off\r\nmklaunch /b _lfileb.bat _lfilea.bat\r\n",
    ),
    ("MKLAUNCH.EXE", b"launcher"),
    ("LAUNCHER.DAT", b"menu"),
    ("CRAIG/CK4PATCH.EXE", b"patcher"),
    ("CRAIG/abiathar.pat", b"%ext ck4\n%version 1.4\n"),
    ("CRAIG/file.bat", b"CK4PATCH abiathar.pat\r\n"),
    ("CRAIG/GAMEMAPS.CK4", b"craig maps"),
    ("KEEN/CK4PATCH.EXE", b"patcher"),
    ("KEEN/abiathar.pat", b"%ext ck4\n%version 1.4\n"),
    ("KEEN/file.bat", b"CK4PATCH abiathar.pat\r\n"),
    ("KEEN/GAMEMAPS.CK4", b"keen maps"),
    ("FUTURE/CK4PATCH.EXE", b"patcher"),
    ("FUTURE/WRAPPER.COM", b"wrapper"),
];

fn revival(zip: &Path, root: Option<&str>) -> Curated {
    let (recipe, root) = match root {
        Some(r) => (
            Recipe::Batch {
                file: "play.bat".into(),
            },
            Some(r.to_string()),
        ),
        None => (aurora_patch(&[]), None),
    };
    Curated {
        index_id: "revival-of-bliss".into(),
        name: "Revival of Bliss".into(),
        requires: Vec::new(),
        standalone: true,
        own_files: true,
        url: "https://example.com/m.dave216.revival.zip".into(),
        sha256: sha256_hex(&fs::read(zip).unwrap()),
        save_dirs: match root {
            Some(_) => revival_dirs(),
            None => Vec::new(),
        },
        root,
        ..curated(recipe)
    }
}

fn revival_dirs() -> Vec<crate::mod_index::SaveDir> {
    serde_json::from_str(
        r#"[{"dir": "KEEN", "name": "Keen"},
            {"dir": "CRAIG", "name": "Craig", "oldRoot": true},
            {"dir": "FUTURE", "name": "Epilogue", "translations": {"de": {"name": "Epilog"}}}]"#,
    )
    .unwrap()
}

fn mod_root(db: &Db, id: &str) -> Option<String> {
    db.conn()
        .query_row("SELECT root FROM mods WHERE id = ?1", [id], |r| r.get(0))
        .unwrap()
}

#[test]
fn a_named_root_installs_the_launcher_with_every_folder() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("revival.zip");
    write_zip(&zip, REVIVAL);
    // Left to itself, the app takes one of the folders.
    let m = install_curated(&paths, &db, &zip, &revival(&zip, None), None, false).unwrap();
    assert!(paths.mods.join(&m.id).join("files/abiathar.pat").is_file());
    assert_eq!(mod_root(&db, &m.id), None);
    delete(&paths, &db, &m.id, false).unwrap();

    let m = install_curated(&paths, &db, &zip, &revival(&zip, Some("")), None, false).unwrap();
    let files = paths.mods.join(&m.id).join("files");
    for f in [
        "play.bat",
        "MKLAUNCH.EXE",
        "CRAIG/abiathar.pat",
        "KEEN/file.bat",
        "FUTURE/WRAPPER.COM",
    ] {
        assert!(files.join(f).is_file(), "{f}");
    }
    assert_eq!(mod_root(&db, &m.id).as_deref(), Some(""));
    assert_eq!(
        m.recipe,
        Recipe::Batch {
            file: "play.bat".into()
        }
    );

    // A root the archive lacks.
    let c = Curated {
        root: Some("PAST".into()),
        ..revival(&zip, Some(""))
    };
    assert!(install_curated(&paths, &db, &zip, &c, None, false).is_err());
}

/// An install from before the entry named its root: Craig's files, with
/// saves, settings and a marker in its state.
fn old_revival() -> (tempfile::TempDir, AppPaths, Db, Mod, std::path::PathBuf) {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("revival.zip");
    write_zip(&zip, REVIVAL);
    let m = install_curated(&paths, &db, &zip, &revival(&zip, None), None, false).unwrap();
    let state = paths.profiles.join(&m.profile_id).join("state");
    fs::write(state.join("SAVEGAM0.CK4"), b"save").unwrap();
    fs::write(state.join("CONFIG.CK4"), b"config").unwrap();
    fs::write(state.join("DBOVERLAY_DEL_X.CK4"), b"empty").unwrap();
    db.conn()
        .execute("UPDATE profiles SET composed_hash = 'old'", [])
        .unwrap();
    (tmp, paths, db, m, zip)
}

#[test]
fn an_install_from_before_the_root_moves_there_with_its_saves() {
    let (_tmp, paths, db, m, zip) = old_revival();
    let running = crate::launcher::Running::default();
    let c = revival(&zip, Some(""));
    assert!(follow_root(&paths, &db, &running, &m.id, &c, Some("CRAIG")).unwrap());

    let files = paths.mods.join(&m.id).join("files");
    assert!(files.join("play.bat").is_file());
    assert!(files.join("CRAIG/abiathar.pat").is_file());
    assert!(!files.join("abiathar.pat").exists());
    let state = paths.profiles.join(&m.profile_id).join("state");
    assert_eq!(fs::read(state.join("CRAIG/SAVEGAM0.CK4")).unwrap(), b"save");
    assert_eq!(fs::read(state.join("CRAIG/CONFIG.CK4")).unwrap(), b"config");
    assert!(!state.join("SAVEGAM0.CK4").exists());
    assert!(state.join("DBOVERLAY_DEL_X.CK4").exists());
    assert_eq!(mod_root(&db, &m.id).as_deref(), Some(""));
    let (recipe, composed): (String, Option<String>) = db
        .conn()
        .query_row(
            "SELECT m.recipe_json, p.composed_hash FROM mods m JOIN profiles p ON p.mod_id = m.id",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(recipe.contains("play.bat"), "{recipe}");
    assert_eq!(composed, None);
    assert!(
        paths
            .mods
            .join(&m.id)
            .join("source/m.dave216.revival.zip")
            .is_file()
    );
}

#[test]
fn a_running_mod_moves_to_its_root_later() {
    let (_tmp, paths, db, m, zip) = old_revival();
    let running = crate::launcher::Running::default();
    let claim = running.claim(&m.profile_id).unwrap();
    let c = revival(&zip, Some(""));
    assert!(!follow_root(&paths, &db, &running, &m.id, &c, Some("CRAIG")).unwrap());
    assert_eq!(mod_root(&db, &m.id), None);
    let state = paths.profiles.join(&m.profile_id).join("state");
    assert!(state.join("SAVEGAM0.CK4").is_file());
    drop(claim);
    assert!(follow_root(&paths, &db, &running, &m.id, &c, Some("CRAIG")).unwrap());
}

#[test]
fn a_failed_move_to_the_root_changes_nothing() {
    let (_tmp, paths, db, m, zip) = old_revival();
    let running = crate::launcher::Running::default();
    // The recipe isn't in the root.
    let c = Curated {
        recipe: Recipe::Batch {
            file: "START.BAT".into(),
        },
        ..revival(&zip, Some(""))
    };
    assert!(follow_root(&paths, &db, &running, &m.id, &c, Some("CRAIG")).is_err());
    let files = paths.mods.join(&m.id).join("files");
    assert!(files.join("abiathar.pat").is_file());
    assert!(!files.join("play.bat").exists());
    let state = paths.profiles.join(&m.profile_id).join("state");
    assert_eq!(fs::read(state.join("SAVEGAM0.CK4")).unwrap(), b"save");
    assert!(!state.join("CRAIG").exists());
    assert_eq!(mod_root(&db, &m.id), None);

    // Files that can't be swapped (Windows keeps open ones in place).
    #[cfg(windows)]
    {
        let c = revival(&zip, Some(""));
        use std::os::windows::fs::OpenOptionsExt;
        let open = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(files.join("abiathar.pat"))
            .unwrap();
        assert!(follow_root(&paths, &db, &running, &m.id, &c, Some("CRAIG")).is_err());
        drop(open);
        assert!(files.join("abiathar.pat").is_file());
        assert_eq!(fs::read(state.join("SAVEGAM0.CK4")).unwrap(), b"save");
        assert!(!state.join("CRAIG").exists());
        assert_eq!(mod_root(&db, &m.id), None);
    }
}

#[test]
fn saves_in_a_launchers_folders_count_and_come_back() {
    use crate::saves::tests::keen4_save;
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("revival.zip");
    write_zip(&zip, REVIVAL);
    let m = install_curated(&paths, &db, &zip, &revival(&zip, Some("")), None, false).unwrap();
    let state = paths.profiles.join(&m.profile_id).join("state");
    for dir in ["KEEN", "CRAIG", "OTHER"] {
        fs::create_dir_all(state.join(dir)).unwrap();
    }
    fs::write(state.join("KEEN/SAVEGAM0.CK4"), keen4_save("keen")).unwrap();
    fs::write(state.join("CRAIG/SAVEGAM4.CK4"), keen4_save("craig")).unwrap();
    fs::write(state.join("CRAIG/CONFIG.CK4"), b"config").unwrap();
    // Not a folder of the entry's.
    fs::write(state.join("OTHER/SAVEGAM1.CK4"), keen4_save("other")).unwrap();

    let saves = crate::saves::list(&db, &m.profile_id).unwrap();
    let got: Vec<(&str, Option<u32>)> = saves.iter().map(|s| (s.file.as_str(), s.slot)).collect();
    assert_eq!(
        got,
        [
            ("KEEN/SAVEGAM0.CK4", Some(1)),
            ("CRAIG/SAVEGAM4.CK4", Some(5))
        ]
    );
    let listed = profiles::list(&db, |_| false, |_| false).unwrap();
    assert_eq!(
        listed
            .iter()
            .find(|p| p.id == m.profile_id)
            .unwrap()
            .save_count,
        2
    );

    let b = backups::create(
        &paths,
        &db,
        &m.profile_id,
        Contents::State,
        backups::Reason::BeforeDelete,
    )
    .unwrap()
    .unwrap();
    assert_eq!((b.saves, b.settings, b.other), (2, 1, 1));
    fs::remove_file(state.join("KEEN/SAVEGAM0.CK4")).unwrap();
    backups::restore(&paths, &db, b.id, None, None, false).unwrap();
    assert_eq!(
        fs::read(state.join("KEEN/SAVEGAM0.CK4")).unwrap(),
        keen4_save("keen")
    );
}

#[test]
fn saves_from_a_folder_go_into_a_launchers_part() {
    use crate::saves::tests::keen4_save;
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("revival.zip");
    write_zip(&zip, REVIVAL);
    let m = install_curated(&paths, &db, &zip, &revival(&zip, Some("")), None, false).unwrap();
    let state = paths.profiles.join(&m.profile_id).join("state");
    let put = |dir: &Path, files: &[(&str, Vec<u8>)]| {
        for (name, data) in files {
            let path = dir.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }
    };

    // A whole copy: each folder's saves go into its part, the root's nowhere.
    let copy = tmp.path().join("Revival");
    put(
        &copy,
        &[
            ("play.bat", b"x".to_vec()),
            ("SAVEGAM5.CK4", keen4_save("root")),
            ("keen/SAVEGAM0.CK4", keen4_save("keen")),
            ("CRAIG/SAVEGAM0.CK4", keen4_save("craig")),
            ("CRAIG/CONFIG.CK4", b"config".to_vec()),
        ],
    );
    let found = backups::folder_saves(&db, &m.profile_id, &copy).unwrap();
    let names: Vec<_> = found.saves.iter().map(|s| s.file.as_str()).collect();
    assert_eq!(names, ["CRAIG/SAVEGAM0.CK4", "KEEN/SAVEGAM0.CK4"]);
    assert_eq!((found.settings, found.loose), (1, false));
    backups::restore_folder(&paths, &db, &m.profile_id, &copy, None, None, None, true).unwrap();
    assert_eq!(
        fs::read(state.join("KEEN/SAVEGAM0.CK4")).unwrap(),
        keen4_save("keen")
    );
    assert_eq!(fs::read(state.join("CRAIG/CONFIG.CK4")).unwrap(), b"config");
    assert!(!state.join("SAVEGAM5.CK4").exists());

    // One part's folder, by its name.
    let part = tmp.path().join("old/future");
    put(&part, &[("SAVEGAM1.CK4", keen4_save("future"))]);
    let found = backups::folder_saves(&db, &m.profile_id, &part).unwrap();
    assert_eq!(found.saves[0].file, "FUTURE/SAVEGAM1.CK4");
    assert!(!found.loose);

    // Any other folder: the player says which part, into a slot of it.
    let loose = tmp.path().join("forum");
    put(&loose, &[("SAVEGAM2.CK4", keen4_save("loose"))]);
    let found = backups::folder_saves(&db, &m.profile_id, &loose).unwrap();
    assert_eq!(found.saves[0].file, "SAVEGAM2.CK4");
    assert!(found.loose);
    assert!(
        backups::restore_folder(&paths, &db, &m.profile_id, &loose, None, None, None, false)
            .is_err()
    );
    assert!(
        backups::restore_folder(
            &paths,
            &db,
            &m.profile_id,
            &loose,
            Some("OTHER"),
            None,
            None,
            false
        )
        .is_err()
    );
    backups::restore_folder(
        &paths,
        &db,
        &m.profile_id,
        &loose,
        Some("craig"),
        Some("CRAIG/SAVEGAM2.CK4"),
        Some("CRAIG/SAVEGAM4.CK4"),
        false,
    )
    .unwrap();
    assert_eq!(
        fs::read(state.join("CRAIG/SAVEGAM4.CK4")).unwrap(),
        keen4_save("loose")
    );
    assert!(!state.join("SAVEGAM2.CK4").exists());
}

#[test]
fn a_zip_of_saves_keeps_a_launchers_folders() {
    use crate::saves::tests::keen4_save;
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("revival.zip");
    write_zip(&zip, REVIVAL);
    let m = install_curated(&paths, &db, &zip, &revival(&zip, Some("")), None, false).unwrap();
    let saves = tmp.path().join("saves.zip");
    let (keen, craig, loose) = (keen4_save("keen"), keen4_save("craig"), keen4_save("loose"));
    write_zip(
        &saves,
        &[
            ("Revival/keen/SAVEGAM0.CK4", &keen),
            ("Revival/CRAIG/SAVEGAM0.CK4", &craig),
            ("SAVEGAM3.CK4", &loose),
        ],
    );
    let b = backups::import(&paths, &db, &m.profile_id, &saves).unwrap();
    assert_eq!(
        b.files,
        ["CRAIG/SAVEGAM0.CK4", "KEEN/SAVEGAM0.CK4", "SAVEGAM3.CK4"]
    );
    backups::restore(&paths, &db, b.id, None, None, false).unwrap();
    let state = paths.profiles.join(&m.profile_id).join("state");
    assert_eq!(fs::read(state.join("KEEN/SAVEGAM0.CK4")).unwrap(), keen);
    assert_eq!(fs::read(state.join("CRAIG/SAVEGAM0.CK4")).unwrap(), craig);
    // One without a folder goes where older backups' do.
    assert_eq!(fs::read(state.join("CRAIG/SAVEGAM3.CK4")).unwrap(), loose);
}

#[test]
fn saves_of_backups_from_before_the_root_go_to_its_old_folder() {
    let (_tmp, paths, db, m, zip) = old_revival();
    let old = backups::create(
        &paths,
        &db,
        &m.profile_id,
        Contents::State,
        backups::Reason::BeforeDelete,
    )
    .unwrap()
    .unwrap();
    let running = crate::launcher::Running::default();
    assert!(
        follow_root(
            &paths,
            &db,
            &running,
            &m.id,
            &revival(&zip, Some("")),
            Some("CRAIG")
        )
        .unwrap()
    );
    let state = paths.profiles.join(&m.profile_id).join("state");
    fs::remove_file(state.join("CRAIG/SAVEGAM0.CK4")).unwrap();

    let names: Vec<String> = backups::saves_in(&db, old.id)
        .unwrap()
        .into_iter()
        .map(|s| s.file)
        .collect();
    assert_eq!(names, ["CRAIG/SAVEGAM0.CK4"]);
    backups::restore(&paths, &db, old.id, Some("CRAIG/SAVEGAM0.CK4"), None, false).unwrap();
    assert_eq!(fs::read(state.join("CRAIG/SAVEGAM0.CK4")).unwrap(), b"save");
    assert!(!state.join("SAVEGAM0.CK4").exists());
}

#[test]
fn deleting_a_save_a_launchers_folder_ships_hides_it_there() {
    use crate::saves::tests::keen4_save;
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("revival.zip");
    let shipped = keen4_save("shipped");
    let mut files = REVIVAL.to_vec();
    files.push(("KEEN/SAVEGAM9.CK4", &shipped));
    write_zip(&zip, &files);
    let m = install_curated(&paths, &db, &zip, &revival(&zip, Some("")), None, false).unwrap();
    crate::saves::delete(&paths, &db, &m.profile_id, "KEEN/SAVEGAM9.CK4").unwrap();
    let state = paths.profiles.join(&m.profile_id).join("state");
    assert!(state.join("KEEN/DBOVERLAY_DEL_SAVEGAM9.CK4").is_file());
    assert!(crate::saves::list(&db, &m.profile_id).unwrap().is_empty());
}
