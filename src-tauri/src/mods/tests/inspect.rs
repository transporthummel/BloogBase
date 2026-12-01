//! Looking into a mod's files: what it is, its recipe, root and metadata.

use super::*;

#[test]
fn unknown_recipe_is_rejected() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("aurora.zip");
    write_zip(&zip, AURORA);
    let bad = Recipe::Batch {
        file: "EVIL.BAT".into(),
    };
    assert!(install(&paths, &db, &request(&zip, bad)).is_err());
}

#[test]
fn nothing_moddy() {
    let tmp = tempfile::tempdir().unwrap();
    write_folder(tmp.path(), &[("README.TXT", b"")]);
    assert!(matches!(inspect(tmp.path(), None), Err(Error::NoModFound)));
}

#[test]
fn dropped_things_are_told_apart() {
    let tmp = tempfile::tempdir().unwrap();
    let zip = tmp.path().join("aurora.zip");
    write_zip(&zip, AURORA);
    let Dropped::Mod { info: patched } = classify(&zip).unwrap() else {
        panic!("not a mod");
    };
    // A game of a version the catalog doesn't know is still a game…
    let game = tmp.path().join("k4");
    write_folder(&game, KEEN4);
    assert!(matches!(classify(&game).unwrap(), Dropped::Games));
    // …but the game's files with a patch are a mod.
    let modded = tmp.path().join("k4mod");
    write_folder(&modded, KEEN4);
    write_folder(
        &modded,
        &[
            ("CK4PATCH.EXE", b"patcher"),
            ("MOD.PAT", b"%ext ck4\n%version 1.4\n"),
        ],
    );
    assert!(matches!(classify(&modded).unwrap(), Dropped::Mod { .. }));
    let empty = tmp.path().join("empty");
    write_folder(&empty, &[("README.TXT", b"")]);
    assert!(matches!(classify(&empty).unwrap(), Dropped::Nothing));
    let text = tmp.path().join("notes.txt");
    fs::write(&text, "").unwrap();
    assert!(matches!(classify(&text), Err(Error::UnsupportedSource(_))));

    let with = |recipe| ModInfo {
        recipes: vec![RecipeOption {
            recipe,
            origin: "x".into(),
            game_versions: vec![],
            version_ids: vec![],
            missing_files: vec![],
            base_mod: None,
            made_for: None,
        }],
        ..(*patched).clone()
    };
    let batch = with(Recipe::Batch {
        file: "PLAY.BAT".into(),
    });
    assert!(matches!(decide(true, Some(batch)), Dropped::Mod { .. }));
    assert!(matches!(
        decide(true, Some(with(Recipe::Episode))),
        Dropped::Games
    ));
    assert!(matches!(decide(true, None), Dropped::Games));
    assert!(matches!(
        decide(false, Some(with(Recipe::Episode))),
        Dropped::Mod { .. }
    ));
    assert!(matches!(decide(false, None), Dropped::Nothing));
}

#[test]
fn leaves_out_keen_1_3_settings() {
    let tmp = tempfile::tempdir().unwrap();
    write_folder(
        tmp.path(),
        &[
            ("Ctlpanel.ck1", b"keys"),
            ("LEVEL01.CK1", b""),
            ("KEEN1.EXE", b"modded"),
            ("EXTRA/CTLPANEL.CK1", b"keys"),
        ],
    );
    let a = analyze(&Source::open(tmp.path()).unwrap(), tmp.path(), None).unwrap();
    assert_eq!(a.info.game_id, "keen1");
    assert!(
        !a.files
            .iter()
            .any(|f| f.eq_ignore_ascii_case("CTLPANEL.CK1"))
    );
    assert!(a.files.contains(&"LEVEL01.CK1".to_string()));
    assert!(a.files.contains(&"EXTRA/CTLPANEL.CK1".to_string()));
}

#[test]
fn a_source_mod_with_its_own_files_is_found_for_a_known_game() {
    // As Foray in the Forest: own executables, all data as *.CKS, nothing
    // that names Keen 4. The index entry says which game it's for.
    let tmp = tempfile::tempdir().unwrap();
    write_folder(
        tmp.path(),
        &[
            ("FITF/FITF.EXE", b"MZ"),
            ("FITF/FITF-X.EXE", b"MZ"),
            ("FITF/EGAGRAPH.CKS", b""),
            ("FITF/MAPTEMP.CKS", b""),
            ("FITF/HELPME.COM", b""),
            ("FITF/COPYING.TXT", b"GPL"),
        ],
    );
    let source = Source::open(tmp.path()).unwrap();
    let a = analyze(&source, tmp.path(), Some("keen4")).unwrap();
    assert_eq!(a.info.game_id, "keen4");
    assert_eq!(a.root, "FITF");
    assert!(a.files.contains(&"FITF/EGAGRAPH.CKS".to_string()));
    // Without knowing the game it's still nothing BloogBase recognises.
    assert!(matches!(
        analyze(&source, tmp.path(), None),
        Err(Error::NoModFound)
    ));
}

#[test]
fn patch_files_without_a_patcher_use_the_bundled_one() {
    // As Robot Rebellion: its menu runs `ck1patch ckrr.pat`, which the
    // player was to have already.
    let tmp = tempfile::tempdir().unwrap();
    write_folder(
        tmp.path(),
        &[
            ("ROBOKEEN.EXE", b"MZ"),
            (
                "ckrr.pat",
                b"%ext ck1\n%patchfile 0x12087 CKSCREEN.CK1\n%end\n",
            ),
            ("LEVEL01.CK1", b""),
        ],
    );
    let a = analyze(&Source::open(tmp.path()).unwrap(), tmp.path(), None).unwrap();
    assert_eq!(a.info.game_id, "keen1");
    let recipes: Vec<&Recipe> = a.info.recipes.iter().map(|o| &o.recipe).collect();
    let program = Recipe::Program {
        program: "ROBOKEEN.EXE".into(),
        args: Vec::new(),
    };
    let patch = Recipe::Patch {
        patcher: "CK1PATCH.EXE".into(),
        patch: "ckrr.pat".into(),
        args: Vec::new(),
    };
    assert_eq!(recipes, [&program, &patch]);
    // The patcher isn't one of the mod's files.
    assert!(
        !a.files
            .iter()
            .any(|f| f.eq_ignore_ascii_case("CK1PATCH.EXE"))
    );
}

#[test]
fn keeps_unknown_executables() {
    let tmp = tempfile::tempdir().unwrap();
    write_folder(
        tmp.path(),
        &[
            ("KDREAMS.EXE", b"modded"),
            ("KDREAMS.MAP", b""),
            ("KDRPATCH.EXE", b""),
        ],
    );
    let a = analyze(&Source::open(tmp.path()).unwrap(), tmp.path(), None).unwrap();
    assert!(a.files.contains(&"KDREAMS.EXE".to_string()));
    assert_eq!(a.info.game_id, "kdreams");
}

#[test]
fn renamed_patcher_and_patch_files_are_found() {
    // As Norp the Yorp 3: CK3PATCH as NORPER.EXE, one `.NY3` patch per
    // game version, each run by its own batch file.
    let tmp = tempfile::tempdir().unwrap();
    let norper = [b"MZ".as_slice(), &[0; 0x1E], b"Usage: CK3PATCH {patchfile}"].concat();
    let patch = b"#Text Files
%patchfile 0x17b00 DRAGON.NY3
%patch 0x1ba4c \"N3MAP\"
";
    write_folder(
        tmp.path(),
        &[
            ("NORPER.EXE", &norper),
            ("MAGMA.NY3", patch),
            ("PLASMA.NY3", patch),
            ("NORP3v131.bat", b"norper magma.ny3"),
            ("NORP3v10.bat", b"norper plasma.ny3"),
            ("N3MAP01.NY3", b""),
        ],
    );
    let a = analyze(&Source::open(tmp.path()).unwrap(), tmp.path(), None).unwrap();
    assert_eq!(a.info.game_id, "keen3");
    let recipes: Vec<&Recipe> = a.info.recipes.iter().map(|o| &o.recipe).collect();
    let patch = |p: &str| Recipe::Patch {
        patcher: "NORPER.EXE".into(),
        patch: p.into(),
        args: Vec::new(),
    };
    assert_eq!(recipes, [&patch("PLASMA.NY3"), &patch("MAGMA.NY3")]);
    assert!(!a.info.confident);
}

#[test]
fn curated_version_recipes_and_copies_to_root() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("aurora.zip");
    let mut files: Vec<(&str, &[u8])> = AURORA.to_vec();
    files.push(("Aurora/other.pat", b"%ext ck4\n"));
    files.push(("Aurora/1/CREATURE.CK4", b"big sprites"));
    write_zip(&zip, &files);
    let other = Recipe::Patch {
        patcher: "CK4PATCH.EXE".into(),
        patch: "other.pat".into(),
        args: Vec::new(),
    };
    let c = Curated {
        version_recipes: [("keen4-1.4-ega".to_string(), other.clone())].into(),
        copy_to_root: vec!["1".into()],
        ..curated(aurora_patch(&[]))
    };
    let m = install_curated(&paths, &db, &zip, &c, None, false).unwrap();
    let files_dir = paths.mods.join(&m.id).join("files");
    assert_eq!(
        fs::read(files_dir.join("CREATURE.CK4")).unwrap(),
        b"big sprites"
    );
    assert!(files_dir.join("1/CREATURE.CK4").exists());
    // Played on 1.4 EGA, the mod starts with that version's recipe.
    assert_eq!(list(&db).unwrap()[0].recipe, aurora_patch(&[]));
    db.conn()
        .execute("UPDATE installs SET version_id = 'keen4-1.4-ega'", [])
        .unwrap();
    assert_eq!(list(&db).unwrap()[0].recipe, other);
    let (_, layers) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!(layers.mod_layer.unwrap().recipe, other);

    // Elsewhere the default one.
    let by_version = c.version_recipes.clone();
    let default = aurora_patch(&[]);
    assert_eq!(
        recipe::for_version(&default, &by_version, "keen4", Some("keen4-1.4-cga")),
        &default
    );
    assert_eq!(
        recipe::for_version(&default, &by_version, "keen4", None),
        &default
    );

    let missing = Curated {
        copy_to_root: vec!["2".into()],
        ..c
    };
    assert!(matches!(
        install_curated(&paths, &db, &zip, &missing, None, false),
        Err(Error::UnexpectedContent(_))
    ));
}

#[test]
fn root_is_the_folder_with_most_keen_files() {
    let files: Vec<String> = [
        "Mod/LEVEL01.CK1",
        "Mod/LEVEL02.CK1",
        "Mod/extras/LEVEL01.CK1",
        "readme.txt",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(find_root(&files, |_| false).as_deref(), Some("Mod"));
    assert_eq!(find_root(&["a.txt".to_string()], |_| false), None);

    // As Keen Rescue: more levels in a subfolder than files next to the
    // patcher.
    let mut files = vec![
        "krescue/CK3PATCH.EXE".to_string(),
        "krescue/martakr.pat".into(),
    ];
    files.extend((1..=5).map(|n| format!("krescue/levels/LEVEL0{n}.CK3")));
    assert_eq!(find_root(&files, |_| false).as_deref(), Some("krescue"));
}

#[test]
fn metadata_from_names() {
    let m = guess_metadata(
        Path::new("m.88vega.fireblaze_curse_of_the_dragonlords.k1.2018-11-18.zip"),
        "Fireblaze_Curse_of_the_Dragonlords",
    );
    assert_eq!(m.name, "Fireblaze Curse of the Dragonlords");
    assert_eq!(m.episode, Some("keen1"));
    assert_eq!(m.version, None);

    let m = guess_metadata(
        Path::new("l.alopex.back_to_fribbulus_xax_v1.0.k6.2024-10-03.zip"),
        "",
    );
    assert_eq!(
        (m.name.as_str(), m.version.as_deref()),
        ("Back to Fribbulus Xax", Some("1.0"))
    );

    let m = guess_metadata(
        Path::new("m.shikadi.simulator_keen.v.1.1.k3.2023-03-25.zip"),
        "",
    );
    assert_eq!(
        (m.name.as_str(), m.version.as_deref()),
        ("Simulator Keen", Some("1.1"))
    );
    let m = guess_metadata(Path::new("l.shikadi.k1.2008-02-14.zip"), "");
    assert_eq!(
        (m.name.as_str(), m.episode),
        ("Shikadi Level Pack", Some("keen1"))
    );
    // KeenWiki's packs for mods name no episode; a level pack's name is
    // the mod it's for, which it mustn't pass for.
    let m = guess_metadata(Path::new("l.keen_community.lego_keen.2012-02-10.zip"), "");
    assert_eq!(
        (m.name.as_str(), m.episode, m.released.as_deref()),
        ("Lego Keen Level Pack", None, Some("2012-02-10"))
    );
    assert_eq!(m.authors, ["keen_community"]);
    assert_eq!(m.made_for.as_deref(), Some("Lego Keen"));
    let m = guess_metadata(Path::new("m.someone.bricks_v2.1.2015-01-01.zip"), "");
    assert_eq!(
        (m.name.as_str(), m.version.as_deref()),
        ("Bricks", Some("2.1"))
    );

    assert_eq!(
        guess_metadata(Path::new("x/btower.zip"), "BTOWER").name,
        "BTOWER"
    );
    assert_eq!(guess_metadata(Path::new("x/my_mod.zip"), "").name, "My Mod");
    assert_eq!(
        guess_metadata(
            Path::new("m.keen_community.patchwork_mod_iii.k3.2008-10-29.zip"),
            ""
        )
        .name,
        "Patchwork Mod III"
    );
    assert_eq!(title_case("vi xiv mix ivy x"), "VI XIV Mix Ivy X");
    assert_eq!(
        guess_metadata(Path::new("x/magnet.zip"), "stuff/magnet").name,
        "Magnet"
    );
}

#[test]
fn third_party_builds_count_as_their_original() {
    let k6 = catalog::game("keen6").unwrap();
    assert_eq!(
        version_ids(k6, &["1.0".into()]),
        ["keen6-1.0", "keen6-1.0-nocp"]
    );
    // Not the CGA release of the same number.
    assert_eq!(version_ids(k6, &["1.4".into()]), ["keen6-1.4-ega"]);
    let kdreams = catalog::game("kdreams").unwrap();
    assert_eq!(
        version_ids(kdreams, &["1.93".into()]),
        ["kdreams-1.93-anthology", "kdreams-1.93"]
    );
}

#[test]
fn slugs() {
    assert_eq!(
        slug("The Grand Intelligence: Gold!"),
        "the-grand-intelligence-gold"
    );
    assert_eq!(slug("  ***  "), "mod");
    assert_eq!(slug("Ünïcode"), "n-code");
}

#[test]
fn counts_the_saves_in_the_mods_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let zip = tmp.path().join("aurora.zip");
    let mut files = AURORA.to_vec();
    files.push(("Aurora/SAVEGAM0.CK4", b"save"));
    files.push(("Aurora/SAVEGAM3.CK4", b"save"));
    files.push(("Aurora/old/SAVEGAM1.CK4", b"not where the game looks"));
    write_zip(&zip, &files);
    let info = inspect(&zip, None).unwrap();
    assert_eq!(info.file_count, 8);
    assert_eq!(info.save_count, 2);
}

#[test]
fn mods_with_all_of_the_games_files_need_no_copy_or_version() {
    let (tmp, paths, db) = setup();
    let k4: &[(&str, &[u8])] = &[
        ("KEEN4E.EXE", b"unpacked 1.4"),
        ("CK4PATCH.EXE", b"patcher"),
        ("MOD.PAT", b"%ext ck4\n%version 1.4\n"),
        ("EGAGRAPH.CK4", b"graphics"),
        ("GAMEMAPS.CK4", b"maps"),
        ("AUDIO.CK4", b"sounds"),
    ];
    let src = tmp.path().join("complete");
    write_folder(&src, k4);
    let info = inspect(&src, None).unwrap();
    assert!(info.complete && info.standalone);
    // The version the patch is for comes along.
    assert!(info.recipes[0].game_versions.is_empty());
    assert!(info.recipes[0].version_ids.is_empty());
    let mut req = request(&src, info.recipes[0].recipe.clone());
    req.install_id = None;
    let m = install(&paths, &db, &req).unwrap();
    let (p, _) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!((p.install_id, p.standalone), (None, true));
    assert!(p.missing_game.is_none());
    assert!(own_files(&db, &m.id).unwrap());

    // Without its sounds it reads the copy's, of the version it's made for.
    let src = tmp.path().join("partial");
    write_folder(&src, &k4[..5]);
    let info = inspect(&src, None).unwrap();
    assert!(!info.complete && !info.standalone);
    assert!(
        info.recipes[0]
            .version_ids
            .contains(&"keen4-1.4-ega".to_string())
    );

    // Keen 5 has no free shareware: any copy of it, but one.
    let src = tmp.path().join("k5");
    write_folder(
        &src,
        &[
            ("KEEN5E.EXE", b"unpacked 1.4"),
            ("CK5PATCH.EXE", b"patcher"),
            ("MOD.PAT", b"%ext ck5\n%version 1.4\n"),
            ("EGAGRAPH.CK5", b"graphics"),
            ("GAMEMAPS.CK5", b"maps"),
            ("AUDIO.CK5", b"sounds"),
        ],
    );
    let info = inspect(&src, None).unwrap();
    assert!(info.complete && !info.standalone);
    let mut req = request(&src, info.recipes[0].recipe.clone());
    req.install_id = None;
    let m = install(&paths, &db, &req).unwrap();
    let (p, _) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!((p.install_id, p.standalone), (None, false));
    assert!(p.missing_game.is_some());
    assert!(own_files(&db, &m.id).unwrap());
}

#[test]
fn installed_mods_without_their_executable_stay_on_their_copy() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("bounty.zip");
    write_zip(
        &zip,
        &[
            ("KEEN4E.EXE", b"the game's own"),
            ("CK4PATCH.EXE", b"patcher"),
            ("ABIATHAR.PAT", b"%ext ck4\n%version 1.4\n"),
            ("EGAGRAPH.CK4", b"graphics"),
            ("GAMEMAPS.CK4", b"maps"),
            ("AUDIO.CK4", b"sounds"),
        ],
    );
    // As installed before the entry turned standalone; older apps left out
    // the game's unchanged executable.
    let c = curated(aurora_patch(&[]));
    let m = install_curated(&paths, &db, &zip, &c, Some("keen4-1"), false).unwrap();
    let files = paths.mods.join(&m.id).join("files");
    fs::remove_file(files.join("KEEN4E.EXE")).unwrap();
    set_standalone(&db, "aurora-bliss", true, true).unwrap();
    let (p, _) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!(
        (p.install_id.as_deref(), p.standalone),
        (Some("keen4-1"), false)
    );
    assert!(!own_files(&db, &m.id).unwrap());

    // An update brings it, and then the mod needs no game.
    let c = Curated {
        standalone: true,
        own_files: true,
        requires: Vec::new(),
        ..c
    };
    install_curated(&paths, &db, &zip, &c, None, false).unwrap();
    assert!(files.join("KEEN4E.EXE").is_file());
    set_standalone(&db, "aurora-bliss", true, true).unwrap();
    let (p, _) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!((p.install_id, p.standalone), (None, true));
}

/// A mod's levels copied over a real Keen 3 make the folder a mod, and its
/// game isn't offered for the library.
///
/// `cargo test --lib levels_copied_over -- --ignored`
#[test]
#[ignore = "needs the real games"]
fn levels_copied_over_the_game_are_a_mod() {
    let games = std::env::var_os("KEEN_GAMES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.local/games"));
    let original = games.join("versions/Commander Keen 3 v1.31");
    let tmp = tempfile::tempdir().unwrap();
    let game = tmp.path().join("keen3");
    fs::create_dir(&game).unwrap();
    for entry in fs::read_dir(&original).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), game.join(entry.file_name())).unwrap();
    }
    assert!(matches!(classify(&game).unwrap(), Dropped::Games));

    let level = fs::read(game.join("LEVEL02.CK3")).unwrap();
    fs::write(game.join("LEVEL01.CK3"), level).unwrap();
    let Dropped::Mod { info } = classify(&game).unwrap() else {
        panic!("not a mod");
    };
    assert_eq!(info.game_id, "keen3");
    let (_dir, _paths, db) = setup();
    assert_eq!(
        crate::library::bundled_game(&db, &game, "keen3").unwrap(),
        None
    );
}
