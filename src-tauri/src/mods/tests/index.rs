//! Installing from the index; standalone mods, mods played over others, and which copy of the game a mod goes on.

use super::*;

#[test]
fn curated_install_uses_the_index_recipe_and_updates_in_place() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("index-aurora-bliss.zip");
    write_zip(&zip, AURORA);
    let c = curated(aurora_patch(&["/nocheck"]));
    let m = install_curated(&paths, &db, &zip, &c, None, false).unwrap();
    assert_eq!(m.id, "aurora-bliss");
    assert_eq!(m.recipe, c.recipe);
    assert_eq!(m.source, ModSource::Index);
    assert_eq!(m.index_id.as_deref(), Some("aurora-bliss"));
    assert!(
        paths
            .mods
            .join("aurora-bliss/source/m.dave216.aurora.zip")
            .is_file()
    );
    let (url, wiki): (String, String) = db
        .conn()
        .query_row("SELECT source_url, keenwiki_url FROM mods", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(url, c.url);
    assert!(wiki.ends_with("Aurora_Bliss"));
    assert_eq!(cover_program(&db, "aurora-bliss").unwrap(), None);

    // A new version: same mod and profile, new files, saves kept.
    let state = paths.profiles.join("aurora-bliss/state/SAVEGAM0.CK4");
    fs::write(&state, b"save").unwrap();
    let mut v2: Vec<(&str, &[u8])> = AURORA.to_vec();
    v2[3] = ("Aurora/GAMEMAPS.CK4", b"better maps");
    write_zip(&zip, &v2);
    let c2 = Curated {
        sha256: sha256_hex(&fs::read(&zip).unwrap()),
        version: Some("1.3".into()),
        cover: Some("AURORA.EXE".into()),
        ..c.clone()
    };
    let updated = install_curated(&paths, &db, &zip, &c2, None, false).unwrap();
    assert_eq!(updated.id, "aurora-bliss");
    assert_eq!(
        cover_program(&db, "aurora-bliss").unwrap().as_deref(),
        Some("AURORA.EXE")
    );
    assert_eq!(updated.version.as_deref(), Some("1.3"));
    assert_eq!(list(&db).unwrap().len(), 1);
    assert_eq!(
        fs::read(paths.mods.join("aurora-bliss/files/GAMEMAPS.CK4")).unwrap(),
        b"better maps"
    );
    assert_eq!(fs::read(&state).unwrap(), b"save");
    let (sha, composed): (String, Option<String>) = db
        .conn()
        .query_row(
            "SELECT m.archive_sha256, p.composed_hash FROM mods m JOIN profiles p ON p.mod_id = m.id",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(sha, c2.sha256);
    assert_eq!(composed, None);
    assert!(!paths.cache.join("mod-aurora-bliss-update").exists());
}

#[test]
fn standalone_mods_play_without_their_game_and_follow_their_entry() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("foray.zip");
    write_zip(
        &zip,
        &[
            ("FITF.EXE", b"menu"),
            ("FITF-X.EXE", b"game"),
            ("GAMEMAPS.CKS", b"maps"),
        ],
    );
    let c = Curated {
        index_id: "foray-in-the-forest".into(),
        name: "Foray in the Forest".into(),
        requires: Vec::new(),
        standalone: true,
        own_files: true,
        ..curated(Recipe::Program {
            program: "FITF.EXE".into(),
            args: vec!["adlib".into()],
        })
    };
    // Not on the Keen 4 copy there is, and no game is missing.
    let m = install_curated(&paths, &db, &zip, &c, Some("keen4-1"), false).unwrap();
    let (p, layers) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!(
        (p.install_id, p.missing_game, p.standalone),
        (None, None, true)
    );
    assert_eq!(p.game_id, "keen4");
    assert_eq!(layers.lower, None);
    assert!(fitting_installs(&db, &m.id).unwrap().is_empty());
    assert!(set_install(&db, &m.id, "keen4-1").is_err());
    assert!(rehome(&db, None).unwrap().is_empty());
    // An update stays without it.
    install_curated(&paths, &db, &zip, &c, None, false).unwrap();
    assert_eq!(
        profiles::get(&db, &m.profile_id).unwrap().0.install_id,
        None
    );

    // An entry that drops it puts the mod on a copy, one that takes it up
    // takes the mod off again; the saves stay.
    let save = paths
        .profiles
        .join(&m.profile_id)
        .join("state/SAVEGAM0.CKS");
    fs::write(&save, b"save").unwrap();
    set_standalone(&db, "foray-in-the-forest", false, true).unwrap();
    let (p, _) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!(
        (p.install_id.as_deref(), p.standalone),
        (Some("keen4-1"), false)
    );
    set_standalone(&db, "foray-in-the-forest", true, true).unwrap();
    let (p, _) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!((p.install_id, p.standalone), (None, true));
    assert_eq!(fs::read(&save).unwrap(), b"save");
}

#[test]
fn a_fingerprint_is_the_mod_roots_files_but_documents_and_saves() {
    let tmp = tempfile::tempdir().unwrap();
    let zip = tmp.path().join("aurora.zip");
    let mut files = AURORA.to_vec();
    files.extend([
        ("Aurora/SAVEGAM0.CK4", b"save" as &[u8]),
        ("Aurora/extras/LEVEL99.CK4", b"extra"),
        ("Aurora/EXTRAS.RAR", b"rar"),
    ]);
    write_zip(&zip, &files);
    let source = Source::open(&zip).unwrap();
    let analysis = analyze(&source, &zip, None).unwrap();
    let f = super::index_add::fingerprint(&source, &analysis)
        .unwrap()
        .unwrap();
    assert_eq!(
        f.files,
        ["abiathar.pat", "CK4PATCH.EXE", "GAMEMAPS.CK4", "play.bat"]
    );
    let hashes: Vec<(String, String)> = f
        .files
        .iter()
        .map(|n| {
            let data = AURORA
                .iter()
                .find(|(p, _)| p.ends_with(&format!("/{n}")))
                .unwrap()
                .1;
            (n.clone(), sha256_hex(data))
        })
        .collect();
    assert_eq!(f.sha256, crate::mod_index::fingerprint_sha256(&hashes));
}

#[test]
fn a_players_source_mod_keeps_its_files_and_saves() {
    let (tmp, paths, db) = setup();
    let folder = tmp.path().join("My Games/OSI");
    write_folder(
        &folder,
        &[
            ("osidos32.exe", b"old build"),
            ("GAMEMAPS.CK5", b"maps"),
            ("SAVEGAM0.CK5", b"my save"),
            ("CONFIG.CK5", b"my settings"),
        ],
    );
    let c = Curated {
        index_id: "operation-station-infiltration".into(),
        game_id: "keen5".into(),
        name: "Operation Station Infiltration".into(),
        version: Some("1.0".into()),
        requires: Vec::new(),
        standalone: true,
        own_files: true,
        ..curated(Recipe::Program {
            program: "osidos32.exe".into(),
            args: Vec::new(),
        })
    };
    let m = install_players_files(&paths, &db, &folder, &c, None, false).unwrap();
    assert_eq!(m.recipe, c.recipe);
    assert_eq!(m.version.as_deref(), Some("1.0"));
    assert_eq!(
        m.index_id.as_deref(),
        Some("operation-station-infiltration")
    );
    let files = paths.mods.join(&m.id).join("files");
    let state = paths.profiles.join(&m.profile_id).join("state");
    assert_eq!(fs::read(files.join("GAMEMAPS.CK5")).unwrap(), b"maps");
    assert!(!files.join("SAVEGAM0.CK5").exists());
    assert_eq!(fs::read(state.join("SAVEGAM0.CK5")).unwrap(), b"my save");
    assert_eq!(fs::read(state.join("CONFIG.CK5")).unwrap(), b"my settings");
    // The player's folder stays as it was.
    assert!(folder.join("SAVEGAM0.CK5").is_file());
    // A source mod if the index says so; profiles of other entries aren't.
    let source_mod = |entry: &'static str| {
        profiles::list(&db, |_| false, |id| id == entry)
            .unwrap()
            .into_iter()
            .any(|p| p.id == m.profile_id && p.source_mod)
    };
    assert!(source_mod("operation-station-infiltration"));
    assert!(!source_mod("other"));
    // It counts as that download, so the newest one is an update.
    let sha: String = db
        .conn()
        .query_row("SELECT archive_sha256 FROM mods", [], |r| r.get(0))
        .unwrap();
    assert_eq!(sha, c.sha256);

    // Installed again over it: the saves played since win.
    fs::write(state.join("SAVEGAM0.CK5"), b"played on").unwrap();
    install_players_files(&paths, &db, &folder, &c, None, false).unwrap();
    assert_eq!(fs::read(state.join("SAVEGAM0.CK5")).unwrap(), b"played on");
    assert_eq!(list(&db).unwrap().len(), 1);
}

#[test]
fn source_mods_that_require_their_game_go_on_a_copy_of_it() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("pack.zip");
    write_zip(&zip, &[("RCK4.EXE", b"game"), ("GAMEMAPS.CK4", b"maps")]);
    let c = Curated {
        index_id: "pack".into(),
        name: "Pack".into(),
        requires: Vec::new(),
        standalone: false,
        own_files: true,
        ..curated(Recipe::Program {
            program: "RCK4.EXE".into(),
            args: vec![],
        })
    };
    let m = install_curated(&paths, &db, &zip, &c, None, false).unwrap();
    let (p, layers) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!(
        (p.install_id.as_deref(), p.standalone),
        (Some("keen4-1"), false)
    );
    assert!(layers.lower.is_some());
    assert!(own_files(&db, &m.id).unwrap());
    // Without the game it waits for one.
    crate::library::remove(&paths, &db, "keen4-1", false, false).unwrap();
    let (p, _) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!(p.install_id, None);
    assert!(p.missing_game.is_some());
}

#[test]
fn the_archive_name_from_the_url_stays_in_the_source_folder() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("index-aurora-bliss.zip");
    write_zip(&zip, AURORA);
    let c = Curated {
        url: r"https://example.com/..\..\..\evil.zip".into(),
        ..curated(aurora_patch(&["/nocheck"]))
    };
    install_curated(&paths, &db, &zip, &c, None, false).unwrap();
    let names: Vec<_> = fs::read_dir(paths.mods.join("aurora-bliss/source"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names.len(), 1);
    assert!(names[0].ends_with("evil.zip"));
    assert!(!paths.mods.join("evil.zip").exists());
    assert!(!paths.mods.parent().unwrap().join("evil.zip").exists());
}

#[test]
fn archives_from_urls_with_a_query_keep_only_their_file_name() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("index-aurora-bliss.zip");
    write_zip(&zip, AURORA);
    let c = Curated {
        url: "https://www.dropbox.com/scl/fi/abc/AURORA.ZIP?rlkey=xyz&dl=1".into(),
        ..curated(aurora_patch(&["/nocheck"]))
    };
    install_curated(&paths, &db, &zip, &c, None, false).unwrap();
    assert!(paths.mods.join("aurora-bliss/source/AURORA.ZIP").is_file());
}

#[test]
fn mods_played_over_another_need_it_and_go_with_it() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("index-pack.zip");
    // Levels only: the patcher and patch come from the mod below.
    write_zip(&zip, &[("Pack/GAMEMAPS.CK4", b"pack maps")]);
    let pack = Curated {
        index_id: "aurora-pack".into(),
        name: "Aurora Pack".into(),
        extends: Some("aurora-bliss".into()),
        url: "https://example.com/pack.zip".into(),
        ..curated(aurora_patch(&[]))
    };
    assert!(matches!(
        install_curated(&paths, &db, &zip, &pack, None, false),
        Err(Error::MissingGame(m)) if m == "aurora-bliss"
    ));

    let base = tmp.path().join("index-aurora-bliss.zip");
    write_zip(&base, AURORA);
    install_curated(&paths, &db, &base, &curated(aurora_patch(&[])), None, false).unwrap();
    let m = install_curated(&paths, &db, &zip, &pack, None, false).unwrap();
    assert_eq!(m.extends.as_deref(), Some("aurora-bliss"));
    let (profile, layers) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!(profile.missing_game, None);
    let layer = layers.mod_layer.as_ref().unwrap();
    assert_eq!(layer.base, Some(paths.mods.join("aurora-bliss/files")));
    assert_eq!(layers.sources().len(), 3);
    // A patch the mod below doesn't have either is still missing.
    let other = Curated {
        recipe: Recipe::Batch {
            file: "START.BAT".into(),
        },
        ..pack.clone()
    };
    assert!(matches!(
        install_curated(&paths, &db, &zip, &other, None, false),
        Err(Error::UnexpectedContent(_))
    ));

    assert_eq!(extensions(&db, "aurora-bliss").unwrap(), ["aurora-pack"]);
    delete(&paths, &db, "aurora-bliss", false).unwrap();
    assert!(list(&db).unwrap().is_empty());
    assert!(!paths.mods.join("aurora-pack").exists());
}

#[test]
fn mods_made_to_be_copied_over_another_are_found_by_its_files() {
    let tmp = tempfile::tempdir().unwrap();
    let zip = tmp.path().join("legolevs.zip");
    // As Lego Levels: its patch loads Lego Keen's tiles.
    write_zip(
        &zip,
        &[
            (
                "lego.pat",
                b"%ext ck1\n%patchfile 0x130F8 lego.tli\n%patch $8041 $90\n%end\n",
            ),
            ("LEVEL01.CK1", b"l"),
            (
                "readme.txt",
                b"LEGO LEVELS\nTo install, first install Lego Keen.\n",
            ),
        ],
    );
    let info = inspect(&zip, None).unwrap();
    let missing = &info.recipes[0].missing_files;
    assert_eq!(missing, &["lego.tli"]);
    // From the index, by the files its entry says it has; its name in
    // the readme doesn't count.
    let index = |n: &str, provides: &[&str]| BaseCandidate {
        name: n.into(),
        mod_id: None,
        index_id: Some(slug(n)),
        files: None,
        provides: provides.iter().map(|p| p.to_string()).collect(),
        standalone: false,
    };
    let entries = [
        index("Lego Keen", &[]),
        index("Bricks", &["lego.pat", "LEGO.TLI"]),
    ];
    assert_eq!(
        needed_mod(missing, &entries),
        Some(BaseMod {
            name: "Bricks".into(),
            mod_id: None,
            index_id: Some("bricks".into()),
            standalone: false,
        })
    );
    assert_eq!(needed_mod(missing, &entries[..1]), None);

    // An installed mod with the files counts too.
    let has = tmp.path().join("has");
    let lacks = tmp.path().join("lacks");
    write_folder(&has, &[("LEGO.TLI", b"t")]);
    write_folder(&lacks, &[("lego.pat", b"p")]);
    let installed = |n: &str, files: &Path| BaseCandidate {
        name: n.into(),
        mod_id: Some(slug(n)),
        index_id: None,
        files: Some(files.to_path_buf()),
        provides: Vec::new(),
        standalone: false,
    };
    let installed = [installed("Lego Levels", &lacks), installed("Blocks", &has)];
    let found = needed_mod(missing, &installed).unwrap();
    assert_eq!(found.mod_id.as_deref(), Some("blocks"));
    assert_eq!(needed_mod(missing, &installed[..1]), None);
    // An entry that provides them goes first, with its installed mod;
    // another installed one may only bring the files along.
    let mut entry = entries[1].clone();
    entry.mod_id = Some("bricks".into());
    let both = [installed[1].clone(), entry];
    assert_eq!(
        needed_mod(missing, &both).unwrap().mod_id.as_deref(),
        Some("bricks")
    );

    // Nothing missing: nothing needed.
    assert_eq!(needed_mod(&[], &entries), None);
}

#[test]
fn levels_alone_are_for_the_mod_their_archive_names() {
    let tmp = tempfile::tempdir().unwrap();
    let zip = tmp
        .path()
        .join("l.keen_community.episode_smile.2009-08-30.zip");
    write_zip(
        &zip,
        &[("LEVEL01.CK2", b"l"), ("LIST.txt", b"Level 1: Shikadi")],
    );
    let info = inspect(&zip, Some("keen2")).unwrap();
    assert!(info.recipes[0].missing_files.is_empty());
    assert_eq!(info.made_for.as_deref(), Some("Episode Smile"));

    let candidate = |n: &str| BaseCandidate {
        name: n.into(),
        mod_id: Some(slug(n)),
        index_id: None,
        files: None,
        provides: Vec::new(),
        standalone: false,
    };
    let installed = [candidate("Lego Keen"), candidate("Episode: Smile")];
    assert_eq!(
        named_mod("Episode Smile", &installed)
            .unwrap()
            .mod_id
            .as_deref(),
        Some("episode-smile")
    );
    assert_eq!(named_mod("Episode Smile", &installed[..1]), None);
    assert_eq!(named_mod("", &[candidate("")]), None);
}

#[test]
fn levels_alone_lack_the_start_their_readme_names() {
    let tmp = tempfile::tempdir().unwrap();
    let zip = tmp.path().join("xky1rooms.zip");
    // As xky1rooms, over Episode X. The game's own executable, the
    // patcher and web addresses don't count.
    let readme: &[u8] = b"To play, take a clean copy of XkyKeen1 and replace the \
        existing files. Then run XkyKeen1.bat.\nNot KEEN1.EXE, not ck1patch.exe, \
        see pckf.com. Again: xkykeen1.bat!\n";
    write_zip(&zip, &[("LEVEL01.CK1", b"l"), ("xky1rooms.txt", readme)]);
    let info = inspect(&zip, None).unwrap();
    assert_eq!(info.recipes.len(), 1);
    assert_eq!(info.recipes[0].recipe, Recipe::Episode);
    assert_eq!(info.recipes[0].missing_files, ["XkyKeen1.bat"]);

    // Shipped along, it's there.
    write_zip(
        &zip,
        &[
            ("LEVEL01.CK1", b"l"),
            ("xky1rooms.txt", readme),
            ("XKYKEEN1.BAT", b"keen1\r\n"),
        ],
    );
    let info = inspect(&zip, None).unwrap();
    assert!(info.recipes.iter().all(|o| o.missing_files.is_empty()));

    // A mod with a start of its own may name other ones.
    write_zip(
        &zip,
        &[
            ("LEVEL01.CK1", b"l"),
            ("readme.txt", b"Run gox.bat to play.\n"),
            ("go.bat", b"keen1\r\n"),
        ],
    );
    let info = inspect(&zip, None).unwrap();
    assert!(info.recipes.iter().all(|o| o.missing_files.is_empty()));
}

#[test]
fn only_files_the_starting_patch_loads_can_be_missing() {
    let tmp = tempfile::tempdir().unwrap();
    let zip = tmp.path().join("mod.zip");
    let patch: &[u8] = b"%ext ck1\n%patchfile $100 patch\\Loader.bin\n%end\n";
    // As Mura: a file in a folder, named with a backslash. As The
    // Electromagnet: another patch file it doesn't start with, loading a
    // file that isn't there.
    write_zip(
        &zip,
        &[
            ("Mod/play.bat", b"ck1patch mura.pat\r\n"),
            ("Mod/CK1PATCH.EXE", b"MZ"),
            ("Mod/mura.pat", patch),
            ("Mod/patch/loader.bin", b"b"),
            (
                "Mod/tileinfo.pat",
                b"%ext ck1\n%patchfile $200 tileinfo.tli\n%end\n",
            ),
            ("Mod/LEVEL01.CK1", b"l"),
        ],
    );
    let info = inspect(&zip, None).unwrap();
    assert_eq!(info.recipes[0].origin, "play.bat");
    assert_eq!(info.recipes[0].missing_files, Vec::<String>::new());
    // Picked instead, the leftover lacks its file.
    let leftover = info
        .recipes
        .iter()
        .find(|o| o.recipe.patch_file() == Some("tileinfo.pat"))
        .unwrap();
    assert_eq!(leftover.missing_files, ["tileinfo.tli"]);

    // Without the folder, the file it starts with is missing.
    write_zip(
        &zip,
        &[
            ("Mod/play.bat", b"ck1patch mura.pat\r\n"),
            ("Mod/CK1PATCH.EXE", b"MZ"),
            ("Mod/mura.pat", patch),
            ("Mod/LEVEL01.CK1", b"l"),
        ],
    );
    assert_eq!(
        inspect(&zip, None).unwrap().recipes[0].missing_files,
        ["patch\\Loader.bin"]
    );
}

#[test]
fn levels_added_by_hand_play_over_the_mod_they_name() {
    let (tmp, paths, db) = setup();
    let base = tmp.path().join("index-aurora-bliss.zip");
    write_zip(&base, AURORA);
    install_curated(&paths, &db, &base, &curated(aurora_patch(&[])), None, false).unwrap();

    // Levels only: they start the way the mod below does.
    let zip = tmp.path().join("pack.zip");
    write_zip(
        &zip,
        &[("Pack/LEVEL01.CK4", b"l"), ("Pack/GAMEMAPS.CK4", b"maps")],
    );
    assert_eq!(
        inspect(&zip, None).unwrap().recipes[0].recipe,
        Recipe::Episode
    );
    let req = InstallModRequest {
        name: "Pack".into(),
        extends: Some("aurora-bliss".into()),
        ..request(&zip, Recipe::Episode)
    };
    let m = install(&paths, &db, &req).unwrap();
    assert_eq!(m.extends.as_deref(), Some("aurora-bliss"));
    assert_eq!(m.recipe, aurora_patch(&[]));
    let requires: Option<String> = db
        .conn()
        .query_row(
            "SELECT requires_json FROM mods WHERE id = ?1",
            [&m.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(requires.as_deref(), Some(r#"["keen4-1.4-ega"]"#));
    let (profile, layers) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!(
        profile.played_over,
        Some(profiles::PlayedOver {
            profile_id: "aurora-bliss".into(),
            name: "Aurora Bliss".into(),
        })
    );
    assert_eq!(
        layers.mod_layer.unwrap().base,
        Some(paths.mods.join("aurora-bliss/files"))
    );

    // Not over a mod that's played over another one, nor another game's.
    let again = InstallModRequest {
        extends: Some(m.id.clone()),
        ..req.clone()
    };
    assert!(matches!(
        install(&paths, &db, &again),
        Err(Error::IncompatibleInstall(_))
    ));
    let k5 = tmp.path().join("k5.zip");
    write_zip(&k5, &[("LEVEL01.CK5", b"l")]);
    let other = InstallModRequest {
        install_id: None,
        ..request(&k5, Recipe::Episode)
    };
    let other = InstallModRequest {
        extends: Some(m.id.clone()),
        ..other
    };
    assert!(install(&paths, &db, &other).is_err());

    delete(&paths, &db, "aurora-bliss", false).unwrap();
    assert!(list(&db).unwrap().is_empty());
}

#[test]
fn levels_over_a_standalone_mod_need_no_game_either() {
    let (tmp, paths, db) = setup();
    let base = tmp.path().join("index-aurora-bliss.zip");
    // All of the game's files, as Episode X has Keen 1's.
    let mut files = AURORA.to_vec();
    files.extend([
        ("Aurora/KEEN4E.EXE", b"MZ".as_slice()),
        ("Aurora/EGAGRAPH.CK4", b"g"),
        ("Aurora/AUDIO.CK4", b"a"),
    ]);
    write_zip(&base, &files);
    let c = Curated {
        standalone: true,
        ..curated(aurora_patch(&[]))
    };
    install_curated(&paths, &db, &base, &c, None, false).unwrap();

    // xky1rooms over Episode X: not on the player's Keen 1, like the mod below.
    let zip = tmp.path().join("pack.zip");
    write_zip(&zip, &[("Pack/LEVEL01.CK4", b"l")]);
    let req = InstallModRequest {
        name: "Pack".into(),
        extends: Some("aurora-bliss".into()),
        ..request(&zip, Recipe::Episode)
    };
    let m = install(&paths, &db, &req).unwrap();
    assert!(standalone(&db, &m.id).unwrap());
    let (profile, layers) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!(profile.install_id, None);
    assert_eq!(profile.missing_game, None);
    assert!(profile.standalone);
    // A mod of its game, not a source mod.
    assert!(!profile.source_mod);
    assert_eq!(
        layers.mod_layer.unwrap().base,
        Some(paths.mods.join("aurora-bliss/files"))
    );
}

#[test]
fn mods_played_over_one_follow_it_when_it_turns_standalone() {
    let (tmp, paths, db) = setup();
    let base = tmp.path().join("index-aurora-bliss.zip");
    write_zip(&base, AURORA);
    install_curated(&paths, &db, &base, &curated(aurora_patch(&[])), None, false).unwrap();
    let zip = tmp.path().join("pack.zip");
    write_zip(&zip, &[("Pack/LEVEL01.CK4", b"l")]);
    let req = InstallModRequest {
        name: "Pack".into(),
        extends: Some("aurora-bliss".into()),
        ..request(&zip, Recipe::Episode)
    };
    let pack = install(&paths, &db, &req).unwrap();
    let install_of = |id: &str| profiles::get(&db, id).unwrap().0.install_id;
    assert_eq!(install_of(&pack.profile_id).as_deref(), Some("keen4-1"));

    // Lego Keen turns standalone: Lego Levels over it leaves the copy too.
    set_standalone(&db, "aurora-bliss", true, false).unwrap();
    assert!(standalone(&db, &pack.id).unwrap());
    assert_eq!(install_of(&pack.profile_id), None);
    assert_eq!(install_of("aurora-bliss"), None);

    // And back onto the copy with it.
    set_standalone(&db, "aurora-bliss", false, false).unwrap();
    assert!(!standalone(&db, &pack.id).unwrap());
    assert_eq!(install_of(&pack.profile_id).as_deref(), Some("keen4-1"));

    // One an earlier change left behind catches up.
    db.conn()
        .execute("UPDATE mods SET standalone = 1 WHERE id = ?1", [&pack.id])
        .unwrap();
    set_standalone(&db, "aurora-bliss", false, false).unwrap();
    assert!(!standalone(&db, &pack.id).unwrap());
}

#[test]
fn curated_install_checks_the_download_and_the_library() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("index-x.zip");
    write_zip(&zip, AURORA);
    let missing = curated(Recipe::Batch {
        file: "START.BAT".into(),
    });
    assert!(matches!(
        install_curated(&paths, &db, &zip, &missing, None, false),
        Err(Error::UnexpectedContent(_))
    ));
    let other_game = Curated {
        game_id: "keen5".into(),
        ..curated(aurora_patch(&[]))
    };
    assert!(matches!(
        install_curated(&paths, &db, &zip, &other_game, None, false),
        Err(Error::UnexpectedContent(_))
    ));

    let k5 = tmp.path().join("k5.zip");
    write_zip(&k5, &[("GAMEMAPS.CK5", b""), ("LEVEL.CK5", b"")]);
    let needs_k5 = Curated {
        game_id: "keen5".into(),
        requires: vec!["keen5-1.4-ega".into()],
        ..curated(Recipe::Episode)
    };
    match install_curated(&paths, &db, &k5, &needs_k5, None, false) {
        Err(Error::MissingGame(what)) => assert!(what.ends_with("(v1.4 EGA)"), "{what}"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        install_curated(
            &paths,
            &db,
            &zip,
            &curated(aurora_patch(&[])),
            Some("nope"),
            false
        ),
        Err(Error::IncompatibleInstall(_))
    ));
    assert_eq!(fs::read_dir(&paths.mods).unwrap().count(), 0);
}

#[test]
fn mods_wait_for_their_game_and_move_when_it_goes() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = AppPaths::new(tmp.path().join("data"));
    paths.ensure().unwrap();
    let db = Db::open_in_memory().unwrap();
    let zip = tmp.path().join("aurora.zip");
    write_zip(&zip, AURORA);
    let info = inspect(&zip, None).unwrap();
    let req = InstallModRequest {
        install_id: None,
        ..request(&zip, info.recipes[0].recipe.clone())
    };
    let m = install(&paths, &db, &req).unwrap();
    let (p, layers) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!((p.install_id, p.game_id.as_str()), (None, "keen4"));
    assert_eq!(
        p.missing_game.as_deref(),
        Some("Commander Keen 4: Secret of the Oracle (v1.4 EGA)")
    );
    assert_eq!(layers.lower, None);
    let k5 = tmp.path().join("k5.zip");
    write_zip(&k5, &[("GAMEMAPS.CK5", b""), ("LEVEL.CK5", b"")]);
    let needs_k5 = Curated {
        game_id: "keen5".into(),
        requires: vec![],
        ..curated(Recipe::Episode)
    };
    let k5_mod = install_curated(&paths, &db, &k5, &needs_k5, None, true).unwrap();
    let install_of = |id: &str| profiles::get(&db, id).unwrap().0.install_id;
    assert_eq!(install_of(&k5_mod.profile_id), None);

    // The game arrives, of an unknown version, which may be the right one.
    let src = tmp.path().join("k4");
    write_folder(&src, KEEN4);
    library::import(&paths, &db, &src).unwrap();
    assert_eq!(install_of("aurora").as_deref(), Some("keen4-1"));
    assert_eq!(profiles::get(&db, "aurora").unwrap().0.missing_game, None);
    assert_eq!(install_of(&k5_mod.profile_id), None);

    // Removing it moves the mod to another release, else it waits again.
    let other = tmp.path().join("k4b");
    write_folder(&other, KEEN4);
    fs::write(other.join("KEEN4E.EXE"), b"other").unwrap();
    library::import(&paths, &db, &other).unwrap();
    // Said before, as the removal dialog does: only the mod on it.
    let on = |except: &str| {
        rehome_plan(&db, Some(except))
            .unwrap()
            .into_iter()
            .filter(|r| r.from.as_deref() == Some(except))
            .collect::<Vec<_>>()
    };
    let plan = on("keen4-1");
    assert_eq!(plan.len(), 1);
    assert_eq!(plan[0].profile_id, "aurora");
    assert_eq!(plan[0].to.as_deref(), Some("keen4-2"));
    assert_eq!(install_of("aurora").as_deref(), Some("keen4-1"));
    library::remove(&paths, &db, "keen4-1", false, false).unwrap();
    assert_eq!(install_of("aurora").as_deref(), Some("keen4-2"));
    assert_eq!(on("keen4-2")[0].to, None);
    library::remove(&paths, &db, "keen4-2", false, false).unwrap();
    assert_eq!(install_of("aurora"), None);
    assert!(paths.mods.join("aurora/files/GAMEMAPS.CK4").is_file());
    assert_eq!(list(&db).unwrap().len(), 2);
}

#[test]
fn mods_move_to_another_fitting_copy() {
    let (tmp, paths, db) = setup();
    let other = tmp.path().join("k4b");
    write_folder(&other, KEEN4);
    fs::write(other.join("KEEN4E.EXE"), b"other").unwrap();
    library::import(&paths, &db, &other).unwrap();
    let zip = tmp.path().join("aurora.zip");
    write_zip(&zip, AURORA);
    let info = inspect(&zip, None).unwrap();
    let m = install(&paths, &db, &request(&zip, info.recipes[0].recipe.clone())).unwrap();
    let ids = |v: Vec<Install>| v.into_iter().map(|i| i.id).collect::<Vec<_>>();
    assert_eq!(
        ids(fitting_installs(&db, &m.id).unwrap()),
        ["keen4-1", "keen4-2"]
    );

    set_install(&db, &m.id, "keen4-2").unwrap();
    let p = profiles::get(&db, &m.profile_id).unwrap().0;
    assert_eq!(p.install_id.as_deref(), Some("keen4-2"));
    assert!(matches!(
        set_install(&db, &m.id, "keen5-1"),
        Err(Error::IncompatibleInstall(_))
    ));
    assert_eq!(
        profiles::get(&db, &m.profile_id)
            .unwrap()
            .0
            .install_id
            .as_deref(),
        Some("keen4-2")
    );
    assert!(set_install(&db, "nope", "keen4-1").is_err());
}

#[test]
fn a_mod_moved_to_another_copy_is_classified_again() {
    let (tmp, paths, db) = setup();
    let other = tmp.path().join("k4b");
    write_folder(&other, KEEN4);
    fs::write(other.join("KEEN4E.EXE"), b"other").unwrap();
    library::import(&paths, &db, &other).unwrap();
    let zip = tmp.path().join("aurora.zip");
    write_zip(&zip, AURORA);
    let info = inspect(&zip, None).unwrap();
    let m = install(&paths, &db, &request(&zip, info.recipes[0].recipe.clone())).unwrap();
    // What it changes, and plays like, depends on the copy below it.
    let stale = || {
        db.conn()
            .execute(
                "UPDATE mods SET contents_json = 'stale' WHERE id = ?1",
                [&m.id],
            )
            .unwrap();
    };
    let contents = || -> Option<String> {
        db.conn()
            .query_row(
                "SELECT contents_json FROM mods WHERE id = ?1",
                [&m.id],
                |r| r.get(0),
            )
            .unwrap()
    };
    stale();
    set_install(&db, &m.id, "keen4-2").unwrap();
    assert_ne!(contents().as_deref(), Some("stale"));
    stale();
    library::remove(&paths, &db, "keen4-2", false, false).unwrap();
    assert_ne!(contents().as_deref(), Some("stale"), "moved back by rehome");
}

#[test]
fn a_known_version_the_mod_doesnt_name_isnt_used() {
    let k6 = catalog::game("keen6").unwrap();
    let install = Install {
        id: "keen6-1".into(),
        game_id: "keen6".into(),
        version_id: Some("keen6-1.4-ega".into()),
        label: String::new(),
        source: library::InstallSource::Folder,
        path: String::new(),
        added_at: 0,
    };
    let requires = parse_requires(Some(r#"["keen6-1.0"]"#));
    assert!(!fits(k6, requires.as_deref(), &install));
    assert!(fits(k6, parse_requires(None).as_deref(), &install));
    assert_eq!(
        needed_game(k6, requires.as_deref()),
        format!("{} (v1.0 EGA)", k6.title)
    );
}

#[test]
fn curated_versions_and_ranking() {
    let k6 = catalog::game("keen6").unwrap();
    let install = |v: Option<&str>| Install {
        id: "i".into(),
        game_id: "keen6".into(),
        version_id: v.map(str::to_string),
        label: String::new(),
        source: library::InstallSource::Folder,
        path: String::new(),
        added_at: 0,
    };
    let v10 = vec!["keen6-1.0".to_string()];
    let v14 = vec!["keen6-1.4-ega".to_string()];
    assert!(fits(k6, Some(&v10), &install(Some("keen6-1.0-nocp"))));
    assert!(!fits(k6, Some(&v14), &install(Some("keen6-1.0-nocp"))));
    assert!(fits(k6, Some(&v14), &install(None)));
    assert!(fits(k6, None, &install(Some("keen6-1.0"))));
    // A patch naming versions the catalog doesn't know.
    assert!(!fits(k6, Some(&[]), &install(Some("keen6-1.0"))));
    assert!(!fits(catalog::game("keen4").unwrap(), None, &install(None)));
    let rank = |v| fit_rank(k6, &install(v));
    assert!(rank(Some("keen6-1.0")) < rank(Some("keen6-1.0-nocp")));
    assert!(rank(Some("keen6-1.0-nocp")) < rank(None));
    // Releases by the game's preferred versions, builds after all of them.
    assert!(rank(Some("keen6-1.4-ega")) < rank(Some("keen6-1.5-ega")));
    assert!(rank(Some("keen6-1.5-ega")) < rank(Some("keen6-1.0")));
    assert!(rank(Some("keen6-1.4-cga")) < rank(Some("keen6-1.0-cga-anthology")));
    assert!(rank(Some("keen6-1.0-cga-anthology")) < rank(Some("keen6-1.5-cga")));
    assert!(rank(Some("keen6-demo")) < rank(Some("keen6-demo-apogee")));
    assert!(rank(Some("keen6-demo-apogee")) < rank(Some("keen6-1.5-ega-nocp")));
    assert!(rank(Some("keen6-1.5-ega-nocp")) < rank(Some("keen6-1.0-nocp")));
    let k1 = catalog::game("keen1").unwrap();
    let k1_rank = |v: &str| {
        let i = Install {
            game_id: "keen1".into(),
            ..install(Some(v))
        };
        fit_rank(k1, &i)
    };
    assert!(k1_rank("keen1-1.1") < k1_rank("keen1-beta-dec"));
    // Same game files as the original: as good as it.
    let kdreams = catalog::game("kdreams").unwrap();
    let v193 = vec!["kdreams-1.93".to_string()];
    let anthology = Install {
        game_id: "kdreams".into(),
        ..install(Some("kdreams-1.93-anthology"))
    };
    assert!(fits(kdreams, Some(&v193), &anthology));
    assert_eq!(fit_rank(kdreams, &anthology), (0, 0));
}
