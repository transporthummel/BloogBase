//! Mods with variants.

use super::*;

const GREEN: &[(&str, &[u8])] = &[
    ("CK4PATCH.EXE", b"patcher"),
    ("x.pat", b"%ext ck4\n%version 1.4\n"),
    ("LEVEL01.CK4", b"green"),
];

fn variant(json: &str) -> crate::mod_index::Variant {
    serde_json::from_str(json).unwrap()
}

/// A mod with variants Hard (default), Easy, Green (a part) and Swap.
fn with_variants(tmp: &Path) -> (std::path::PathBuf, Curated) {
    let zip = tmp.join("index-clouds.zip");
    write_zip(&zip, LEVELS);
    let part = tmp.join("index-clouds-green.zip");
    write_zip(&part, GREEN);
    let mut c = curated(Recipe::Patch {
        patcher: "CK4PATCH.EXE".into(),
        patch: "x.pat".into(),
        args: Vec::new(),
    });
    c.index_id = "clouds".into();
    c.name = "Clouds".into();
    c.url = "https://example.com/clouds.zip".into();
    c.variants = vec![
        variant(r#"{"id": "hard", "default": true, "name": "Hard", "root": "HARD"}"#),
        variant(r#"{"id": "easy", "name": "Easy", "root": "EASY"}"#),
        variant(r#"{"id": "green", "name": "Green", "archive": "green"}"#),
        variant(
            r#"{"id": "swap", "name": "Swap", "root": "", "copyToRoot": ["sf", "HARD"],
                "files": {"LEVEL80.CK4": "HARD/LE.COG"}}"#,
        ),
    ];
    c.parts.insert(
        "green".into(),
        crate::mod_index::Part {
            url: "https://example.com/clouds-green.zip".into(),
            sha256: sha256_hex(&fs::read(&part).unwrap()),
            size: 1,
        },
    );
    c.part_files.insert("green".into(), part);
    (zip, c)
}

fn active_variant(db: &Db) -> (Option<String>, bool) {
    db.conn()
        .query_row(
            "SELECT active_variant, variant_chosen FROM profiles WHERE mod_id IS NOT NULL",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

#[test]
fn variants_are_installed_each_in_its_folder() {
    let (tmp, paths, db) = setup();
    let (zip, c) = with_variants(tmp.path());
    let m = install_curated(&paths, &db, &zip, &c, None, false).unwrap();
    let dir = paths.mods.join(&m.id);
    let read = |p: &str| fs::read(dir.join(p)).unwrap();
    assert_eq!(read("variants/hard/LEVEL01.CK4"), b"hard");
    assert_eq!(read("variants/easy/LEVEL01.CK4"), b"easy");
    assert_eq!(read("variants/green/LEVEL01.CK4"), b"green");
    // A shared folder and a renamed file.
    assert_eq!(read("variants/swap/SHARED.CK4"), b"shared");
    assert_eq!(read("variants/swap/LEVEL01.CK4"), b"hard");
    assert_eq!(read("variants/swap/LEVEL80.CK4"), b"swapped");
    assert!(!dir.join("files").exists());
    assert!(dir.join("source/clouds.zip").is_file());
    assert!(dir.join("source/clouds-green.zip").is_file());
    assert_eq!(active_variant(&db), (Some("hard".into()), false));
    let (profile, layers) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!(profile.variant_count, 4);
    assert_eq!(profile.active_variant.unwrap().name, "Hard");
    assert!(!profile.variant_chosen);
    assert_eq!(
        layers.mod_layer.unwrap().files,
        paths.mod_files(&m.id, Some("hard"))
    );
    assert_eq!(
        active_files(&paths, &db, &m.id).unwrap(),
        dir.join("variants/hard")
    );

    // A part that's missing, or a variant whose recipe isn't there.
    let (tmp2, paths2, db2) = setup();
    let (zip2, mut bad) = with_variants(tmp2.path());
    bad.part_files.clear();
    assert!(install_curated(&paths2, &db2, &zip2, &bad, None, false).is_err());
    let (_, mut bad) = with_variants(tmp2.path());
    bad.variants[1].recipe = Some(Recipe::Batch {
        file: "EASY.BAT".into(),
    });
    let err = install_curated(&paths2, &db2, &zip2, &bad, None, false).unwrap_err();
    assert!(err.to_string().contains("EASY.BAT"), "{err}");
    assert!(list(&db2).unwrap().is_empty());
}

#[test]
fn an_update_keeps_the_variant_played_or_finds_it_by_its_files() {
    let (tmp, paths, db) = setup();
    let (zip, c) = with_variants(tmp.path());
    // Installed before the entry had variants: the folder found, EASY.
    let old = install_curated(&paths, &db, &zip, &c.without_variants(), None, false).unwrap();
    assert_eq!(
        fs::read(paths.mods.join(&old.id).join("files/LEVEL01.CK4")).unwrap(),
        b"easy"
    );
    assert_eq!(active_variant(&db), (None, false));
    let state = paths.profiles.join(&old.id).join("state/SAVEGAM0.CK4");
    fs::write(&state, b"easy save").unwrap();
    let backup = backups::create(
        &paths,
        &db,
        &old.profile_id,
        Contents::State,
        backups::Origin::User(None),
    )
    .unwrap()
    .unwrap();
    assert_eq!(backup.variant, None);

    let mut c = c.clone();
    let files = paths.mods.join(&old.id).join("files");
    c.variants[1].fingerprint = variant_files::fingerprint_of(&files, "keen4").unwrap();
    assert!(c.variants[1].fingerprint.is_some());
    install_curated(&paths, &db, &zip, &c, None, false).unwrap();
    assert_eq!(active_variant(&db), (Some("easy".into()), false));
    assert!(!files.exists());
    assert_eq!(fs::read(&state).unwrap(), b"easy save");
    // Its backup holds Easy's saves.
    let variant_of = |id| backups::get(&db, id).unwrap().variant;
    assert_eq!(variant_of(backup.id).as_deref(), Some("easy"));

    // The one played stays; one the entry dropped gives way to the default.
    db.conn()
        .execute(
            "UPDATE profiles SET active_variant = 'green' WHERE mod_id IS NOT NULL",
            [],
        )
        .unwrap();
    install_curated(&paths, &db, &zip, &c, None, false).unwrap();
    assert_eq!(active_variant(&db).0.as_deref(), Some("green"));
    c.variants.retain(|v| v.id != "green");
    install_curated(&paths, &db, &zip, &c, None, false).unwrap();
    assert_eq!(active_variant(&db).0.as_deref(), Some("hard"));
    assert!(!paths.mods.join(&old.id).join("variants/green").exists());
}

#[test]
fn installed_mods_get_their_entrys_variants_and_keep_playing_theirs() {
    let (tmp, paths, db) = setup();
    let (zip, c) = with_variants(tmp.path());
    let old = install_curated(&paths, &db, &zip, &c.without_variants(), None, false).unwrap();
    let state = paths.profiles.join(&old.id).join("state");
    fs::write(state.join("SAVEGAM0.CK4"), b"easy save").unwrap();
    let backup = backups::create(
        &paths,
        &db,
        &old.profile_id,
        Contents::State,
        backups::Origin::User(None),
    )
    .unwrap()
    .unwrap();
    let files = paths.mod_files(&old.id, None);
    let running = crate::launcher::Running::default();

    // Without the part (no network), nothing changes.
    let mut offline = c.clone();
    offline.part_files.clear();
    assert!(convert_to_variants(&paths, &db, &running, &old.id, &offline, &zip).is_err());
    assert!(files.is_dir());
    assert_eq!(active_variant(&db), (None, false));
    // Nor while it runs.
    let claim = running.claim(&old.profile_id).unwrap();
    assert!(!convert_to_variants(&paths, &db, &running, &old.id, &c, &zip).unwrap());
    drop(claim);
    assert!(files.is_dir());

    // No fingerprints: the folder found then, EASY.
    assert!(convert_to_variants(&paths, &db, &running, &old.id, &c, &zip).unwrap());
    assert_eq!(active_variant(&db), (Some("easy".into()), false));
    assert!(!files.exists());
    assert_eq!(
        fs::read(paths.mod_files(&old.id, Some("green")).join("LEVEL01.CK4")).unwrap(),
        b"green"
    );
    assert_eq!(fs::read(state.join("SAVEGAM0.CK4")).unwrap(), b"easy save");
    assert_eq!(
        backups::get(&db, backup.id).unwrap().variant.as_deref(),
        Some("easy")
    );

    // An entry's new variant comes along; the one played stays.
    let mut more = c.clone();
    more.variants.push(variant(
        r#"{"id": "hard2", "name": "Hard 2", "root": "HARD"}"#,
    ));
    assert!(convert_to_variants(&paths, &db, &running, &old.id, &more, &zip).unwrap());
    assert!(paths.mod_files(&old.id, Some("hard2")).is_dir());
    assert_eq!(active_variant(&db).0.as_deref(), Some("easy"));
}

#[test]
fn the_variant_played_so_far_is_known_by_its_files() {
    let (tmp, paths, db) = setup();
    let (zip, mut c) = with_variants(tmp.path());
    let old = install_curated(&paths, &db, &zip, &c.without_variants(), None, false).unwrap();
    // Its files are Hard's now, e.g. from the player's own folder.
    let files = paths.mod_files(&old.id, None);
    fs::write(files.join("LEVEL01.CK4"), b"hard").unwrap();
    let staged = tmp.path().join("hard");
    write_folder(
        &staged,
        &[
            ("CK4PATCH.EXE", b"patcher"),
            ("x.pat", b"%ext ck4\n%version 1.4\n"),
            ("LEVEL01.CK4", b"hard"),
        ],
    );
    c.variants[0].fingerprint = variant_files::fingerprint_of(&staged, "keen4").unwrap();
    let running = crate::launcher::Running::default();
    assert!(convert_to_variants(&paths, &db, &running, &old.id, &c, &zip).unwrap());
    assert_eq!(active_variant(&db).0.as_deref(), Some("hard"));
}

#[test]
fn variants_of_the_same_files_are_told_apart_by_the_recipe_played() {
    let (tmp, paths, db) = setup();
    let zip = tmp.path().join("dash.zip");
    let files: &[(&str, &[u8])] = &[
        ("CK4PATCH.EXE", b"patcher"),
        ("NORMAL.PAT", b"%ext ck4\n%version 1.4\n"),
        ("EASY.PAT", b"%ext ck4\n%version 1.4\n#easy"),
        ("LEVEL01.CK4", b"levels"),
    ];
    write_zip(&zip, files);
    let staged = tmp.path().join("staged");
    write_folder(&staged, files);
    let fp = variant_files::fingerprint_of(&staged, "keen4").unwrap();
    let patch = |p: &str| Recipe::Patch {
        patcher: "CK4PATCH.EXE".into(),
        patch: p.into(),
        args: Vec::new(),
    };
    let mut c = curated(patch("NORMAL.PAT"));
    c.variants = vec![
        variant(r#"{"id": "normal", "default": true, "name": "Normal"}"#),
        variant(r#"{"id": "easy", "name": "Easy"}"#),
    ];
    c.variants[1].recipe = Some(patch("EASY.PAT"));
    for v in &mut c.variants {
        v.fingerprint = fp.clone();
    }
    // Installed before, with the entry's recipe of then: Easy's.
    let old = Curated {
        recipe: patch("EASY.PAT"),
        ..c.without_variants()
    };
    let m = install_curated(&paths, &db, &zip, &old, None, false).unwrap();
    let running = crate::launcher::Running::default();
    assert!(convert_to_variants(&paths, &db, &running, &m.id, &c, &zip).unwrap());
    assert_eq!(active_variant(&db).0.as_deref(), Some("easy"));
    let (_, layers) = profiles::get(&db, &m.profile_id).unwrap();
    assert_eq!(layers.mod_layer.unwrap().recipe, patch("EASY.PAT"));
}
