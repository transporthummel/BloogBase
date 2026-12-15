//! Installing a mod from a folder, a ZIP or KeenWiki; replacing and removing it.

use super::*;

#[test]
fn inspects_zip_with_folder_and_metadata_from_name() {
    let tmp = tempfile::tempdir().unwrap();
    let zip = tmp
        .path()
        .join("m.dave216.aurora_bliss_v.1.2.k4.2023-08-23.zip");
    write_zip(&zip, AURORA);
    let info = inspect(&zip, None).unwrap();
    assert_eq!(info.name, "Aurora Bliss");
    assert_eq!(info.authors, ["dave216"]);
    assert_eq!(info.version.as_deref(), Some("1.2"));
    assert_eq!(info.released.as_deref(), Some("2023-08-23"));
    assert_eq!(info.game_id, "keen4");
    assert!(info.confident);
    assert_eq!(info.file_count, 5);
    assert_eq!(info.save_count, 0);
    assert_eq!(
        info.recipes[0],
        RecipeOption {
            recipe: Recipe::Patch {
                patcher: "CK4PATCH.EXE".into(),
                patch: "abiathar.pat".into(),
                args: vec![]
            },
            origin: "play.bat".into(),
            game_versions: vec!["1.4".into()],
            version_ids: vec!["keen4-1.4-ega".into()],
            missing_files: vec![],
            base_mod: None,
            made_for: None,
        }
    );
}

#[test]
fn installs_mod_with_profile_and_removes_it_keeping_saves() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("aurora.zip");
    write_zip(&zip, AURORA);
    let info = inspect(&zip, None).unwrap();
    assert_eq!(info.name, "Aurora");

    // The fake Keen 4 has an unknown version, which is allowed.
    let m = install(&paths, &db, &request(&zip, info.recipes[0].recipe.clone())).unwrap();
    assert_eq!((m.id.as_str(), m.profile_id.as_str()), ("aurora", "aurora"));
    let files = paths.mods.join("aurora/files");
    assert!(files.join("GAMEMAPS.CK4").is_file());
    assert!(files.join("READ ME.txt").is_file());
    assert!(!files.join("Thumbs.db").exists());
    assert!(!paths.mods.join("aurora/files/info.txt").exists());
    assert!(paths.mods.join("aurora/source/aurora.zip").is_file());
    assert!(paths.profiles.join("aurora/state").is_dir());
    assert_eq!(list(&db).unwrap().len(), 1);
    // Linked to the game it runs on; the game itself to nothing.
    assert_eq!(
        profiles::get(&db, "aurora")
            .unwrap()
            .0
            .game_profile_id
            .as_deref(),
        Some("keen4-1")
    );
    assert_eq!(
        profiles::get(&db, "keen4-1").unwrap().0.game_profile_id,
        None
    );
    assert_eq!(fs::read_dir(&paths.cache).unwrap().count(), 0);

    // Same name again gets its own id.
    let second = install(&paths, &db, &request(&zip, info.recipes[0].recipe.clone())).unwrap();
    assert_eq!(second.id, "aurora-2");

    fs::write(paths.profiles.join("aurora/state/SAVEGAM0.CK4"), b"save").unwrap();
    // An automatic backup goes with the profile, one the player made
    // stays with the saves; the one made for the removal is made even
    // though the automatic one holds the same.
    backups::before_launch(&paths, &db, "aurora").unwrap();
    let mine = backups::create(
        &paths,
        &db,
        "aurora",
        Contents::State,
        backups::Origin::User(Some("mine")),
    )
    .unwrap()
    .unwrap();
    delete(&paths, &db, "aurora", true).unwrap();
    assert!(!paths.mods.join("aurora").exists());
    assert!(!paths.profiles.join("aurora").exists());
    let labels: Vec<Option<String>> = db
        .conn()
        .prepare("SELECT label FROM save_backups WHERE profile_id = 'aurora' ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(
        labels,
        [
            Some("mine".to_string()),
            Some("bloogbase:mod-removed".to_string())
        ]
    );
    let (archive, files): (String, String) = db
        .conn()
        .query_row(
            "SELECT archive_path, files_json FROM save_backups
             WHERE profile_id = 'aurora' AND id != ?1",
            [mine.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(files, r#"["SAVEGAM0.CK4"]"#);
    let mut backup = zip::ZipArchive::new(fs::File::open(archive).unwrap()).unwrap();
    assert_eq!(backup.by_index(0).unwrap().name().unwrap(), "SAVEGAM0.CK4");
    assert_eq!(list(&db).unwrap().len(), 1);

    // Without keeping saves, the player's backups go too.
    fs::write(paths.profiles.join("aurora-2/state/SAVEGAM1.CK4"), b"save").unwrap();
    backups::create(
        &paths,
        &db,
        "aurora-2",
        Contents::State,
        backups::Origin::User(None),
    )
    .unwrap()
    .unwrap();
    delete(&paths, &db, "aurora-2", false).unwrap();
    assert!(list(&db).unwrap().is_empty());
    let left: u32 = db
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM save_backups WHERE profile_id = 'aurora-2'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
    assert!(matches!(
        delete(&paths, &db, "aurora-2", false),
        Err(Error::NotFound(_))
    ));

    // Installed again, it gets its id back and is offered the saves.
    let again = install(&paths, &db, &request(&zip, info.recipes[0].recipe.clone())).unwrap();
    assert_eq!(again.profile_id, "aurora");
    let offer = backups::earlier(&db, "aurora").unwrap().unwrap();
    assert_eq!(offer.backup.reason, Some(backups::Reason::ModRemoved));
    assert!(backups::earlier(&db, "keen4-1").unwrap().is_none());
}

#[test]
fn keenwiki_install_keeps_the_page_and_can_be_suggested() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("aurora.zip");
    // A patch without `%ext` and no patcher: nothing names the episode.
    write_zip(
        &zip,
        &[(
            "Aurora/MOD.PAT",
            b"%version 1.4
",
        )],
    );
    assert!(matches!(inspect(&zip, None), Err(Error::NoModFound)));
    let info = inspect(&zip, Some("keen4")).unwrap();
    assert_eq!(info.game_id, "keen4");

    let page = "https://keenwiki.shikadi.net/wiki/Aurora_Bliss";
    let download = "https://files.shikadi.net/keenwiki/mods/Keen4/aurora.zip";
    let mut req = request(&zip, info.recipes[0].recipe.clone());
    req.name = "Aurora Bliss".into();
    req.keenwiki = Some(KeenwikiOrigin {
        page_url: page.into(),
        download_url: download.into(),
        game_id: Some("keen4".into()),
        authors: vec!["Dave216".into()],
        author_links: BTreeMap::from([(
            "Dave216".into(),
            "https://keenwiki.shikadi.net/wiki/User:Dave216".into(),
        )]),
        version: Some("1.2".into()),
        description: Some("Blissful.".into()),
        released: Some("2012-05-01".into()),
        homepage: Some("http://aurora.example/".into()),
        pckf: Some("https://pckf.com/viewtopic.php?t=1".into()),
        keenmodding: None,
        status: None,
    });
    let m = install(&paths, &db, &req).unwrap();
    assert_eq!(m.source, ModSource::Keenwiki);
    assert_eq!(m.authors, ["Dave216"]);
    assert_eq!(m.version.as_deref(), Some("1.2"));
    assert_eq!(m.keenwiki_url.as_deref(), Some(page));
    let listed = &list(&db).unwrap()[0];
    assert_eq!(listed.keenwiki_url.as_deref(), Some(page));
    assert_eq!(listed.description.as_deref(), Some("Blissful."));
    assert_eq!(listed.released.as_deref(), Some("2012-05-01"));
    assert_eq!(listed.homepage.as_deref(), Some("http://aurora.example/"));
    assert_eq!(
        listed.pckf.as_deref(),
        Some("https://pckf.com/viewtopic.php?t=1")
    );
    assert_eq!(
        listed.author_links["Dave216"],
        "https://keenwiki.shikadi.net/wiki/User:Dave216"
    );

    let url = reqwest::Url::parse(&index_suggestion(&db, &m.id).unwrap()).unwrap();
    assert_eq!(
        url.as_str().split('?').next(),
        Some("https://github.com/transporthummel/BloogBase/issues/new")
    );
    let query: BTreeMap<_, _> = url.query_pairs().collect();
    assert_eq!(query["title"], "Index suggestion: Aurora Bliss");
    let body = &query["body"];
    let sha = sha256_hex(&fs::read(&zip).unwrap());
    for line in [
        "id: aurora-bliss\n",
        "name: \"Aurora Bliss\"\n",
        "game: keen4\n",
        "authors: [\"Dave216\"]\n",
        "authorLinks:\n  \"Dave216\": https://keenwiki.shikadi.net/wiki/User:Dave216\n",
        &format!("  keenwiki: {page}\n  pckf: https://pckf.com/viewtopic.php?t=1\n"),
        "  homepage: http://aurora.example/\n",
        &format!("  - url: {download}\n    sha256: {sha}\n    version: \"1.2\"\n"),
        "recipe:\n  type: \"episode\"\n",
    ] {
        assert!(body.contains(line), "{line} missing in\n{body}");
    }
    assert!(matches!(
        index_suggestion(&db, "nope"),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn takes_over_what_the_keenwiki_page_now_says() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("aurora.zip");
    write_zip(&zip, AURORA);
    let recipe = inspect(&zip, None).unwrap().recipes[0].recipe.clone();
    let mut req = request(&zip, recipe);
    let page_url = "https://keenwiki.shikadi.net/wiki/Aurora_Bliss";
    req.keenwiki = Some(KeenwikiOrigin {
        page_url: page_url.into(),
        download_url: "https://files.shikadi.net/aurora.zip".into(),
        game_id: Some("keen4".into()),
        authors: vec!["Dave216".into()],
        author_links: BTreeMap::new(),
        version: None,
        description: Some("Blissful.".into()),
        released: Some("2012-05-01".into()),
        homepage: Some("http://aurora.example/".into()),
        pckf: None,
        keenmodding: None,
        status: Some("Beta".into()),
    });
    let m = install(&paths, &db, &req).unwrap();
    assert_eq!(list(&db).unwrap()[0].status, Some(ModStatus::Beta));
    // The game's profile comes first when the mod's was made a second later.
    let profiles = crate::profiles::list(&db, |_| false, |_| false).unwrap();
    let profile = profiles.iter().find(|p| p.id == m.profile_id).unwrap();
    assert_eq!(profile.mod_status, Some(ModStatus::Beta));

    let mut page = WikiMod {
        page_url: page_url.into(),
        name: "Aurora Bliss".into(),
        game_id: Some("keen4".into()),
        authors: vec!["Dave216".into()],
        author_links: BTreeMap::from([(
            "Dave216".into(),
            "https://keenwiki.shikadi.net/wiki/User:Dave216".into(),
        )]),
        status: Some("Abandoned".into()),
        released: Some("2012-05-01".into()),
        updated: None,
        levels: None,
        pckf: Some("https://pckf.com/viewtopic.php?t=1".into()),
        keenmodding: Some("https://keenmodding.org/viewtopic.php?t=2".into()),
        // The page no longer says.
        homepage: None,
        description: Some("Even more blissful.".into()),
        credits: vec![],
        downloads: vec![],
    };
    assert_eq!(
        refresh_details(&db, &m.id, &page).unwrap(),
        [
            PageDetail::Authors,
            PageDetail::Description,
            PageDetail::Pckf,
            PageDetail::Keenmodding,
            PageDetail::Status
        ]
    );
    let listed = &list(&db).unwrap()[0];
    assert_eq!(
        listed.author_links["Dave216"],
        "https://keenwiki.shikadi.net/wiki/User:Dave216"
    );
    assert_eq!(listed.description.as_deref(), Some("Even more blissful."));
    assert_eq!(listed.pckf.as_deref(), page.pckf.as_deref());
    assert_eq!(listed.keenmodding.as_deref(), page.keenmodding.as_deref());
    assert_eq!(listed.status, Some(ModStatus::Abandoned));
    assert_eq!(listed.homepage.as_deref(), Some("http://aurora.example/"));
    // Nothing new the second time.
    assert!(refresh_details(&db, &m.id, &page).unwrap().is_empty());
    page.released = Some("2012-05-02".into());
    assert_eq!(
        refresh_details(&db, &m.id, &page).unwrap(),
        [PageDetail::Released]
    );
}

#[test]
fn wont_replace_a_mod_from_the_index() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("aurora.zip");
    write_zip(&zip, AURORA);
    let recipe = inspect(&zip, None).unwrap().recipes[0].recipe.clone();
    let old = install(&paths, &db, &request(&zip, recipe.clone())).unwrap();
    db.conn()
        .execute(
            "UPDATE mods SET index_id = 'aurora' WHERE id = ?1",
            [&old.id],
        )
        .unwrap();
    let err = install(
        &paths,
        &db,
        &InstallModRequest {
            replace: Some(old.id.clone()),
            ..request(&zip, recipe)
        },
    )
    .unwrap_err();
    assert!(matches!(err, Error::IncompatibleInstall(_)), "{err:?}");
    assert_eq!(list(&db).unwrap().len(), 1);
}

#[test]
fn renames_a_mod_unless_it_is_from_the_index() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("aurora.zip");
    write_zip(&zip, AURORA);
    let recipe = inspect(&zip, None).unwrap().recipes[0].recipe.clone();
    let m = install(&paths, &db, &request(&zip, recipe)).unwrap();
    let names = || {
        let m = list(&db).unwrap().remove(0);
        let (profile, _) = profiles::get(&db, &m.profile_id).unwrap();
        (m.id, m.name, profile.label)
    };
    let renamed = ("aurora".into(), "My Aurora".into(), "My Aurora".into());

    rename(&db, &m.id, "  My Aurora ").unwrap();
    assert_eq!(names(), renamed);
    assert!(matches!(
        rename(&db, &m.id, "  "),
        Err(Error::InvalidSetting(_))
    ));
    assert!(matches!(
        rename(&db, "nope", "Name"),
        Err(Error::NotFound(_))
    ));
    // Tied to an index entry, it goes by the entry's name.
    let entry = curated(aurora_patch(&[]));
    tie_to_index(&db, &m.id, &entry).unwrap();
    assert!(matches!(
        rename(&db, &m.id, "Other"),
        Err(Error::NotFound(_))
    ));
    let from_index = ("aurora".into(), entry.name.clone(), entry.name);
    assert_eq!(names(), from_index);
}

#[test]
fn replaces_another_version_keeping_saves_and_page() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("aurora.zip");
    write_zip(&zip, AURORA);
    let recipe = inspect(&zip, None).unwrap().recipes[0].recipe.clone();
    let mut req = request(&zip, recipe.clone());
    req.keenwiki = Some(KeenwikiOrigin {
        page_url: "https://keenwiki.shikadi.net/wiki/Aurora_Bliss".into(),
        download_url: "https://files.shikadi.net/aurora.zip".into(),
        game_id: Some("keen4".into()),
        authors: vec!["Dave216".into()],
        author_links: BTreeMap::new(),
        version: Some("1.1".into()),
        description: Some("Blissful.".into()),
        released: None,
        homepage: Some("http://aurora.example/".into()),
        pckf: Some("https://pckf.com/viewtopic.php?t=1".into()),
        keenmodding: None,
        status: None,
    });
    let old = install(&paths, &db, &req).unwrap();
    fs::write(paths.profiles.join("aurora/state/SAVEGAM0.CK4"), b"save").unwrap();

    let newer = tmp.path().join("m.dave216.aurora_v.1.2.k4.2023-08-23.zip");
    let mut files = AURORA.to_vec();
    files[3] = ("Aurora/GAMEMAPS.CK4", b"newer maps");
    write_zip(&newer, &files);
    let m = install(
        &paths,
        &db,
        &InstallModRequest {
            replace: Some(old.id.clone()),
            ..request(&newer, recipe.clone())
        },
    )
    .unwrap();
    assert_eq!((m.id.as_str(), m.profile_id.as_str()), ("aurora", "aurora"));
    assert_eq!(m.source, ModSource::Manual);
    assert_eq!(m.version.as_deref(), Some("1.2"));
    assert_eq!(m.description.as_deref(), Some("Blissful."));
    assert_eq!(m.keenwiki_url, old.keenwiki_url);
    assert_eq!(m.homepage, old.homepage);
    assert_eq!(m.pckf, old.pckf);
    assert_eq!(list(&db).unwrap().len(), 1);
    let files = paths.mods.join("aurora/files");
    assert_eq!(fs::read(files.join("GAMEMAPS.CK4")).unwrap(), b"newer maps");
    assert!(
        paths
            .mods
            .join("aurora/source")
            .join(newer.file_name().unwrap())
            .is_file()
    );
    assert!(!paths.mods.join("aurora/source/aurora.zip").exists());
    assert!(paths.profiles.join("aurora/state/SAVEGAM0.CK4").is_file());
    assert_eq!(fs::read_dir(&paths.cache).unwrap().count(), 0);

    let k5 = tmp.path().join("k5mod");
    write_folder(&k5, &[("LEVEL01.CK5", b"x")]);
    let k5_recipe = inspect(&k5, None).unwrap().recipes[0].recipe.clone();
    let other_game = InstallModRequest {
        replace: Some("aurora".into()),
        install_id: None,
        ..request(&k5, k5_recipe)
    };
    assert!(matches!(
        install(&paths, &db, &other_game),
        Err(Error::IncompatibleInstall(_))
    ));
    let missing = InstallModRequest {
        replace: Some("nope".into()),
        ..request(&newer, recipe)
    };
    assert!(matches!(
        install(&paths, &db, &missing),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn refuses_other_games_and_versions() {
    let (tmp, paths, db) = setup();
    let src = tmp.path().join("k5mod");
    write_folder(&src, &[("LEVEL.CK5", b""), ("GAMEMAPS.CK5", b"")]);
    let info = inspect(&src, None).unwrap();
    assert_eq!(info.game_id, "keen5");
    let err = install(&paths, &db, &request(&src, Recipe::Episode)).unwrap_err();
    assert!(matches!(err, Error::IncompatibleInstall(_)));
    // Nothing left behind.
    assert_eq!(fs::read_dir(&paths.mods).unwrap().count(), 0);

    let option = RecipeOption {
        recipe: Recipe::Episode,
        origin: String::new(),
        game_versions: vec!["1.4".into()],
        version_ids: vec!["keen4-1.4-ega".into()],
        missing_files: vec![],
        base_mod: None,
        made_for: None,
    };
    let mut i = library::list(&db).unwrap().remove(0);
    check_install("keen4", &option, &i).unwrap();
    i.version_id = Some("keen4-1.0".into());
    assert!(check_install("keen4", &option, &i).is_err());
    i.version_id = Some("keen4-1.4-ega".into());
    check_install("keen4", &option, &i).unwrap();

    // A patch for a version the catalog doesn't know: the EGA one isn't it.
    let cga = RecipeOption {
        game_versions: vec!["cga-2.0".into()],
        version_ids: vec![],
        ..option
    };
    assert!(check_install("keen4", &cga, &i).is_err());
    i.version_id = None;
    check_install("keen4", &cga, &i).unwrap();
}

#[test]
fn identifies_versions_the_catalog_learned_for_installed_mods() {
    let (tmp, paths, db) = setup();
    let src = tmp.path().join("cga");
    write_folder(
        &src,
        &[
            (
                "play.bat",
                b"CK4PATCH.EXE KEEN4C16.PAT
",
            ),
            ("CK4PATCH.EXE", b"patcher"),
            (
                "KEEN4C16.PAT",
                b"%ext ck4
%version cga-1.4
",
            ),
        ],
    );
    let info = inspect(&src, None).unwrap();
    assert_eq!(info.recipes[0].version_ids, ["keen4-1.4-cga"]);
    let m = install(&paths, &db, &request(&src, info.recipes[0].recipe.clone())).unwrap();
    // As installed before the catalog knew the version, its game since
    // identified as that one.
    db.conn()
        .execute_batch(
            "UPDATE mods SET requires_json = '[]';
             UPDATE profiles SET install_id = NULL WHERE mod_id IS NOT NULL;
             UPDATE installs SET version_id = 'keen4-1.4-cga';",
        )
        .unwrap();
    assert!(fitting_installs(&db, &m.id).unwrap().is_empty());

    identify_requirements(&paths, &db).unwrap();
    assert_eq!(fitting_installs(&db, &m.id).unwrap()[0].id, "keen4-1");
    let install_id: Option<String> = db
        .conn()
        .query_row(
            "SELECT install_id FROM profiles WHERE mod_id = ?1",
            [&m.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(install_id.as_deref(), Some("keen4-1"));
}

#[test]
fn patches_for_all_versions_fit_every_version() {
    let (tmp, paths, db) = setup();
    let src = tmp.path().join("moon");
    write_folder(
        &src,
        &[
            ("CK4PATCH.EXE", b"patcher"),
            ("MOON.PAT", b"%ext ck4\n%version all\n%patch $1 $2\n"),
        ],
    );
    let info = inspect(&src, None).unwrap();
    assert!(info.recipes[0].game_versions.is_empty());
    let m = install(&paths, &db, &request(&src, info.recipes[0].recipe.clone())).unwrap();
    // As The Last Moon was installed, when "all" counted as a version.
    db.conn()
        .execute_batch(
            "UPDATE mods SET requires_json = '[]';
             UPDATE installs SET version_id = 'keen4-1.4-ega';",
        )
        .unwrap();
    assert!(fitting_installs(&db, &m.id).unwrap().is_empty());

    identify_requirements(&paths, &db).unwrap();
    let requires: Option<String> = db
        .conn()
        .query_row("SELECT requires_json FROM mods", [], |r| r.get(0))
        .unwrap();
    assert_eq!(requires, None);
    assert_eq!(fitting_installs(&db, &m.id).unwrap()[0].id, "keen4-1");
}
