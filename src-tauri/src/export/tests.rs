use std::collections::BTreeMap;
use std::fs;

use super::*;
use crate::detect::sha256_hex;
use crate::library;
use crate::mods::{self, InstallModRequest};
use crate::saves::tests::keen4_save;
use crate::source::testutil::*;

struct T {
    tmp: tempfile::TempDir,
    paths: AppPaths,
    db: Db,
}

/// A library with Keen 4.
fn setup() -> T {
    let tmp = tempfile::tempdir().unwrap();
    let paths = AppPaths::new(tmp.path().join("data"));
    paths.ensure().unwrap();
    let db = Db::open_in_memory().unwrap();
    let src = tmp.path().join("k4");
    write_folder(&src, KEEN4);
    library::import(&paths, &db, &src).unwrap();
    T { tmp, paths, db }
}

impl T {
    /// A manual mod of Keen 4 with these files, played on the library's
    /// copy; its profile.
    fn install(&self, name: &str, files: &[(&str, &[u8])]) -> String {
        let src = self.tmp.path().join(name);
        write_folder(&src, files);
        mods::install(
            &self.paths,
            &self.db,
            &InstallModRequest {
                path: src.display().to_string(),
                name: name.into(),
                recipe: Recipe::Patch {
                    patcher: "CK4PATCH.EXE".into(),
                    patch: "MOD.PAT".into(),
                    args: Vec::new(),
                },
                install_id: Some("keen4-1".into()),
                keenwiki: None,
                extends: None,
                replace: None,
            },
        )
        .unwrap()
        .profile_id
    }

    fn state(&self, profile: &str) -> PathBuf {
        let state = profiles::get(&self.db, profile).unwrap().1.upper;
        fs::create_dir_all(&state).unwrap();
        state
    }

    /// Where exports go, as a folder chosen in the dialog.
    fn dest(&self) -> PathBuf {
        let dest = self.tmp.path().join("out");
        fs::create_dir_all(&dest).unwrap();
        dest
    }

    fn export(&self, profile: &str) -> PathBuf {
        self.export_with(profile, &ExportOptions::default())
    }

    fn export_with(&self, profile: &str, options: &ExportOptions) -> PathBuf {
        let dest = self.dest();
        export(
            &self.paths,
            &self.db,
            profile,
            &dest,
            options,
            "1.2.3",
            |_, _| {},
        )
        .unwrap()
    }
}

const MOD: &[(&str, &[u8])] = &[
    ("CK4PATCH.EXE", b"patcher"),
    ("MOD.PAT", b"%ext ck4\n%version 1.4\n"),
    ("LEVEL01.CK4", b"level"),
    ("README.TXT", b"readme"),
];

fn read_manifest(dir: &Path) -> Manifest {
    serde_json::from_slice(&fs::read(dir.join(MANIFEST)).unwrap()).unwrap()
}

/// The files of an export, `/`-separated, without the manifest and the note.
fn files_in(dir: &Path) -> Vec<String> {
    walk(dir)
        .unwrap()
        .into_iter()
        .map(|(rel, _, _)| rel)
        .filter(|rel| rel != MANIFEST && rel != info::INFO)
        .collect()
}

#[test]
fn exports_a_mod_as_dos_sees_it_with_its_manifest() {
    let t = setup();
    let profile = t.install("Clouds Unseen", MOD);
    let state = t.state(&profile);
    fs::write(state.join("SAVEGAM0.CK4"), keen4_save("mine")).unwrap();
    fs::write(state.join("CONFIG.CK4"), b"keys").unwrap();
    // The player deleted the readme and changed a level, as DOS does.
    fs::write(state.join("DBOVERLAY_DEL_README.TXT"), b"").unwrap();
    fs::write(state.join("level01.ck4"), b"edited").unwrap();
    let dirs = t.paths.profile(&profile);
    fs::create_dir_all(&dirs.config).unwrap();
    fs::write(dirs.override_conf, "[cpu]\ncycles = 3000\n").unwrap();

    let out = t.export(&profile);
    assert_eq!(out, t.dest().join("Clouds Unseen"));
    assert_eq!(
        files_in(&out),
        [
            "CK4PATCH.EXE",
            "CONFIG.CK4",
            "MOD.PAT",
            "SAVEGAM0.CK4",
            "level01.ck4"
        ]
    );
    assert_eq!(fs::read(out.join("level01.ck4")).unwrap(), b"edited");
    // Nothing of BloogBase's own, and no folder left behind.
    assert!(!t.dest().join("Clouds Unseen.part").exists());

    let m = read_manifest(&out);
    assert_eq!((m.format, m.kind), (FORMAT, ExportKind::Mod));
    assert_eq!(m.app_version, "1.2.3");
    assert_eq!(
        (m.name.as_str(), m.game_id.as_str()),
        ("Clouds Unseen", "keen4")
    );
    let details = m.mod_details.unwrap();
    assert_eq!(details.source, "manual");
    assert!(matches!(details.recipe, Recipe::Patch { .. }));
    assert_eq!(m.dosbox_override.as_deref(), Some("[cpu]\ncycles = 3000\n"));
    let origin = |path: &str| m.files.iter().find(|f| f.path == path).unwrap().origin;
    assert_eq!(origin("MOD.PAT"), Origin::Mod);
    assert_eq!(origin("level01.ck4"), Origin::State);
    assert_eq!(origin("SAVEGAM0.CK4"), Origin::State);
    let save = m.files.iter().find(|f| f.path == "SAVEGAM0.CK4").unwrap();
    assert_eq!(save.sha256, sha256_hex(&keen4_save("mine")));
    assert_eq!(save.size, keen4_save("mine").len() as u64);
}

#[test]
fn exports_a_game_with_its_saves_and_numbers_a_taken_name() {
    let t = setup();
    let state = t.state("keen4-1");
    fs::write(state.join("SAVEGAM1.CK4"), keen4_save("game")).unwrap();
    let preview = preview(&t.paths, &t.db, "keen4-1", Some(&t.dest())).unwrap();
    assert_eq!(preview.kind, ExportKind::Game);
    // The one the import found next to the game, and this one.
    assert_eq!(preview.saves, 2);
    let name = preview.name.clone();
    assert_eq!(
        preview.folder.as_deref(),
        Some(t.dest().join(&name).display().to_string().as_str())
    );
    assert!(preview.free.is_some_and(|f| f > 0.0));
    // A folder remembered from the last export that's gone is as none.
    let gone =
        super::preview(&t.paths, &t.db, "keen4-1", Some(&t.tmp.path().join("gone"))).unwrap();
    assert_eq!((gone.folder, gone.zip, gone.free), (None, None, None));

    let first = t.export("keen4-1");
    let second = t.export("keen4-1");
    assert_eq!(first, t.dest().join(&name));
    assert_eq!(second, t.dest().join(format!("{name} (2)")));
    let m = read_manifest(&second);
    assert_eq!(m.kind, ExportKind::Game);
    assert!(m.mod_details.is_none());
    let mut expected: Vec<String> = KEEN4.iter().map(|(n, _)| n.to_string()).collect();
    expected.push("SAVEGAM1.CK4".into());
    expected.sort();
    assert_eq!(files_in(&second), expected);
    let state = ["SAVEGAM0.CK4", "SAVEGAM1.CK4", "config.ck4"];
    for f in &m.files {
        let expected = match state.contains(&f.path.as_str()) {
            true => Origin::State,
            false => Origin::Game,
        };
        assert_eq!(f.origin, expected, "{}", f.path);
    }
    let size: u64 = m.files.iter().map(|f| f.size).sum();
    assert_eq!(preview.sizes.main, size as f64);
    assert!(!preview.can_include_game);
}

#[test]
fn copies_of_a_game_name_their_version() {
    let t = setup();
    let game = crate::catalog::game("keen4").unwrap();
    let alone = t.export("keen4-1");
    assert_eq!(alone, t.dest().join(safe_name(&game.title, "")));
    // Another copy: the export's name says which one it is, the manifest
    // keeps the game's.
    let src = t.tmp.path().join("k4-other");
    write_folder(&src, KEEN4);
    fs::write(src.join("KEEN4E.EXE"), b"other exe").unwrap();
    library::import(&t.paths, &t.db, &src).unwrap();
    let version = profiles::get(&t.db, "keen4-1").unwrap().0.version_id;
    let label = crate::dosconf::version_label(game, version.as_deref(), None);
    let name = safe_name(&format!("{} ({label})", game.title), "");
    let preview = preview(&t.paths, &t.db, "keen4-1", Some(&t.dest())).unwrap();
    assert_eq!(preview.name, name);
    let folder = t.export("keen4-1");
    assert_eq!(folder, t.dest().join(&name));
    assert_eq!(read_manifest(&folder).name, game.title);
    let zip = t.export_with(
        "keen4-1",
        &ExportOptions {
            zip: true,
            ..ExportOptions::default()
        },
    );
    assert_eq!(zip, t.dest().join(format!("{name}.zip")));
}

#[test]
fn removes_what_it_wrote_when_it_fails() {
    let t = setup();
    let profile = t.install("Broken", MOD);
    let files = profiles::get(&t.db, &profile)
        .unwrap()
        .1
        .mod_layer
        .unwrap()
        .files;
    let plan = plan(&t.paths, &t.db, &profile, &ExportOptions::default(), "1").unwrap();
    // A file vanishes while the export is under way.
    fs::remove_file(files.join("README.TXT")).unwrap();
    assert!(write_export(&plan, &t.dest(), 0, &mut |_, _| {}).is_err());
    assert!(t.dest().is_dir());
    assert!(!t.dest().join("Broken.part").exists());
    assert!(!t.dest().join("Broken").exists());
}

/// An index mod of Keen 4 with these variants; its profile.
fn install_variants(t: &T, variants: &str, archive: &[(&str, &[u8])]) -> String {
    let zip = t.tmp.path().join("variants.zip");
    write_zip(&zip, archive);
    let entry = format!(
        r#"{{
        "id": "levels", "name": "Levels", "game": "keen4", "requires": [], "authors": ["A"],
        "added": "2026-11-20", "type": "episode", "links": {{}},
        "downloads": [{{"url": "https://example.com/levels.zip", "sha256": "00", "size": 1}}],
        "recipe": {{"type": "patch", "patcher": "CK4PATCH.EXE", "patch": "x.pat", "args": []}},
        "variants": {variants}
    }}"#
    );
    let entry: crate::mod_index::IndexEntry = serde_json::from_str(&entry).unwrap();
    mods::install_curated(
        &t.paths,
        &t.db,
        &zip,
        &mods::Curated::new(&entry, 0),
        None,
        false,
    )
    .unwrap()
    .profile_id
}

/// Saves `text` in the variant `id`, which is played afterwards.
fn save_in_variant(t: &T, profile: &str, id: &str, text: &str) {
    variants::switch(&t.paths, &t.db, profile, id).unwrap();
    fs::write(t.state(profile).join("SAVEGAM0.CK4"), keen4_save(text)).unwrap();
}

#[test]
fn variants_with_their_own_files_take_them_along() {
    let t = setup();
    let profile = install_variants(
        &t,
        r#"[{"id": "hard", "default": true, "name": "Hard", "root": "HARD"},
            {"id": "easy", "name": "Easy", "root": "EASY"}]"#,
        &[
            ("EASY/CK4PATCH.EXE", b"patcher"),
            ("EASY/x.pat", b"%ext ck4\n%version 1.4\n"),
            ("EASY/LEVEL01.CK4", b"easy"),
            ("HARD/CK4PATCH.EXE", b"patcher"),
            ("HARD/x.pat", b"%ext ck4\n%version 1.4\n"),
            ("HARD/LEVEL01.CK4", b"hard"),
        ],
    );
    save_in_variant(&t, &profile, "easy", "easy one");
    save_in_variant(&t, &profile, "hard", "hard one");

    let p = preview(&t.paths, &t.db, &profile, None).unwrap();
    assert_eq!((p.variants, p.worlds, p.saves), (1, 0, 2));
    let out = t.export(&profile);
    assert_eq!(
        files_in(&out),
        [
            "CK4PATCH.EXE",
            "LEVEL01.CK4",
            "SAVEGAM0.CK4",
            "Variants/Easy/CK4PATCH.EXE",
            "Variants/Easy/LEVEL01.CK4",
            "Variants/Easy/SAVEGAM0.CK4",
            "Variants/Easy/x.pat",
            "x.pat",
        ]
    );
    assert_eq!(fs::read(out.join("LEVEL01.CK4")).unwrap(), b"hard");
    assert_eq!(
        fs::read(out.join("Variants/Easy/LEVEL01.CK4")).unwrap(),
        b"easy"
    );
    assert_eq!(
        fs::read(out.join("Variants/Easy/SAVEGAM0.CK4")).unwrap(),
        keen4_save("easy one")
    );
    let m = read_manifest(&out);
    assert_eq!(m.variant.as_deref(), Some("hard"));
    assert_eq!(
        m.variants,
        [VariantFolder {
            id: "easy".into(),
            name: "Easy".into(),
            folder: "Variants/Easy".into(),
            own_files: true,
        }]
    );
}

#[test]
fn variants_with_the_same_files_take_only_their_saves() {
    let t = setup();
    let profile = install_variants(
        &t,
        r#"[{"id": "normal", "default": true, "name": "Normal"},
            {"id": "dash", "name": "Dash",
             "recipe": {"type": "patch", "patcher": "CK4PATCH.EXE", "patch": "y.pat", "args": []}}]"#,
        &[
            ("CK4PATCH.EXE", b"patcher"),
            ("x.pat", b"%ext ck4\n%version 1.4\n"),
            ("y.pat", b"%ext ck4\n%version 1.4\n%end\n"),
            ("LEVEL01.CK4", b"level"),
        ],
    );
    save_in_variant(&t, &profile, "dash", "dashing");
    save_in_variant(&t, &profile, "normal", "normal");

    let out = t.export(&profile);
    let files = files_in(&out);
    let dash: Vec<&String> = files
        .iter()
        .filter(|f| f.starts_with("Variants/"))
        .collect();
    assert_eq!(dash, ["Variants/Dash/SAVEGAM0.CK4"]);
    assert_eq!(
        fs::read(out.join("Variants/Dash/SAVEGAM0.CK4")).unwrap(),
        keen4_save("dashing")
    );
    let m = read_manifest(&out);
    assert!(!m.variants[0].own_files);
    let origin = |path: &str| m.files.iter().find(|f| f.path == path).unwrap().origin;
    assert_eq!(origin("Variants/Dash/SAVEGAM0.CK4"), Origin::State);
}

const WORLDS_DEF: &str = r#"{
    "new": {"type": "batch", "file": "GEN.BAT"},
    "play": {"type": "patch", "patcher": "CK4PATCH.EXE", "patch": "WORLD.PAT", "args": []},
    "files": ["WLEVEL*.CK4", "WORLD.PAT"],
    "seed": {"arg": "/SEED", "max": 65535, "read": {"file": "WORLD.PAT", "after": "Seed: "}}
}"#;

/// A world generated with `seed`, played and saved in.
fn new_world(t: &T, profile: &str, seed: u32, save: &str) -> u32 {
    let start = worlds::WorldStart::New {
        seed: None,
        options: BTreeMap::new(),
    };
    let run = worlds::prepare(&t.paths, &t.db, profile, Some(start))
        .unwrap()
        .unwrap();
    let state = t.state(profile);
    fs::write(state.join("WLEVEL01.CK4"), format!("level of {seed}")).unwrap();
    fs::write(state.join("WORLD.PAT"), format!("Seed: {seed}\n")).unwrap();
    fs::write(state.join("SAVEGAM0.CK4"), keen4_save(save)).unwrap();
    worlds::after_session(&t.paths, &t.db, profile, run.new.as_ref().unwrap())
        .unwrap()
        .unwrap()
}

#[test]
fn worlds_not_played_go_into_folders_named_after_them() {
    let t = setup();
    let profile = t.install(
        "Generator",
        &[
            ("GEN.BAT", b"GEN\r\n"),
            ("CK4PATCH.EXE", b"MZ"),
            ("MOD.PAT", b"%ext ck4\n%version 1.4\n"),
        ],
    );
    t.db.conn()
        .execute("UPDATE mods SET worlds_json = ?1", [WORLDS_DEF])
        .unwrap();
    let first = new_world(&t, &profile, 5, "first");
    let second = new_world(&t, &profile, 6, "second");
    let third = new_world(&t, &profile, 7, "third");
    worlds::rename(&t.db, &profile, second, Some("Mine")).unwrap();
    worlds::rename(&t.db, &profile, third, Some("mine")).unwrap();
    worlds::activate(&t.paths, &t.db, &profile, second).unwrap();

    let p = preview(&t.paths, &t.db, &profile, None).unwrap();
    assert_eq!((p.variants, p.worlds, p.saves), (0, 2, 3));
    let out = t.export(&profile);
    assert_eq!(
        files_in(&out),
        [
            "CK4PATCH.EXE",
            "GEN.BAT",
            "MOD.PAT",
            "SAVEGAM0.CK4",
            "WLEVEL01.CK4",
            "WORLD.PAT",
            "Worlds/Seed 5/SAVEGAM0.CK4",
            "Worlds/Seed 5/WLEVEL01.CK4",
            "Worlds/Seed 5/WORLD.PAT",
            "Worlds/mine/SAVEGAM0.CK4",
            "Worlds/mine/WLEVEL01.CK4",
            "Worlds/mine/WORLD.PAT",
        ]
    );
    assert_eq!(fs::read(out.join("WLEVEL01.CK4")).unwrap(), b"level of 6");
    let m = read_manifest(&out);
    assert_eq!(m.world, Some(second));
    let folder = |id: u32| m.worlds.iter().find(|w| w.id == id).unwrap().folder.clone();
    assert_eq!(folder(first).as_deref(), Some("Worlds/Seed 5"));
    assert_eq!(folder(second), None);
    assert_eq!(folder(third).as_deref(), Some("Worlds/mine"));
    let w = m.worlds.iter().find(|w| w.id == first).unwrap();
    assert_eq!((w.seed, w.name.as_deref()), (Some(5), None));
    let origin = |path: &str| m.files.iter().find(|f| f.path == path).unwrap().origin;
    assert_eq!(origin("WLEVEL01.CK4"), Origin::World);
    assert_eq!(origin("SAVEGAM0.CK4"), Origin::State);
    assert_eq!(origin("Worlds/Seed 5/WORLD.PAT"), Origin::World);
    assert_eq!(origin("Worlds/Seed 5/SAVEGAM0.CK4"), Origin::State);
}

#[test]
fn folders_of_the_same_name_get_a_number() {
    let mut folders = Subfolders::default();
    assert_eq!(folders.take(WORLDS, "Mine", "1"), "Worlds/Mine");
    assert_eq!(folders.take(WORLDS, "mine", "2"), "Worlds/mine (2)");
    assert_eq!(folders.take(VARIANTS, "Mine", "a"), "Variants/Mine");
    assert_eq!(folders.take(WORLDS, "  ", "3"), "Worlds/3");
}

/// Lego Levels over Lego Keen, both manual mods of Keen 4; the profile of
/// Lego Levels.
fn mod_over_mod(t: &T) -> String {
    let base = t.install(
        "Lego Keen",
        &[
            ("CK4PATCH.EXE", b"patcher"),
            ("MOD.PAT", b"%ext ck4\n%version 1.4\n"),
            ("LEVEL01.CK4", b"base 1"),
            ("LEVEL02.CK4", b"base 2"),
        ],
    );
    let base_mod = profiles::get(&t.db, &base).unwrap().0.mod_id.unwrap();
    // The base mod's saves are for its own levels: they stay behind.
    fs::write(
        t.paths.mod_files(&base_mod, None).join("SAVEGAM5.CK4"),
        keen4_save("base"),
    )
    .unwrap();
    let levels = t.install(
        "Lego Levels",
        &[
            ("CK4PATCH.EXE", b"patcher"),
            ("MOD.PAT", b"%ext ck4\n%version 1.4\n"),
            ("LEVEL01.CK4", b"child 1"),
            ("GAMEMAPS.CK4", b"child maps"),
        ],
    );
    let child = profiles::get(&t.db, &levels).unwrap().0.mod_id.unwrap();
    t.db.conn()
        .execute(
            "UPDATE mods SET extends = ?1 WHERE id = ?2",
            [&base_mod, &child],
        )
        .unwrap();
    levels
}

#[test]
fn takes_the_game_the_base_mod_captures_and_backups_where_asked() {
    let t = setup();
    let profile = mod_over_mod(&t);
    let state = t.state(&profile);
    fs::write(state.join("SAVEGAM0.CK4"), keen4_save("first")).unwrap();
    // The game's sounds, deleted as DOS does.
    fs::write(state.join("DBOVERLAY_DEL_AUDIO.CK4"), b"").unwrap();
    let capture = t.paths.profile(&profile).capture;
    fs::create_dir_all(&capture).unwrap();
    fs::write(capture.join("image0001.png"), b"png").unwrap();
    fs::write(capture.join("video0001.avi"), b"avi").unwrap();
    backups::create(
        &t.paths,
        &t.db,
        &profile,
        backups::Contents::State,
        backups::Origin::User(Some("Boss")),
    )
    .unwrap()
    .unwrap();
    fs::write(state.join("SAVEGAM0.CK4"), keen4_save("second")).unwrap();
    backups::create(
        &t.paths,
        &t.db,
        &profile,
        backups::Contents::State,
        backups::Reason::BeforeLaunch,
    )
    .unwrap()
    .unwrap();

    let p = preview(&t.paths, &t.db, &profile, None).unwrap();
    assert!(p.can_include_game);
    assert_eq!(p.base_mod.as_deref(), Some("Lego Keen"));
    assert_eq!(
        (p.screenshots, p.videos, p.backups, p.auto_backups),
        (1, 1, 1, 1)
    );
    // Not the game's files the mod replaces or the player deleted, nor the
    // base mod's the mod replaces or its saves.
    assert_eq!(p.sizes.game, (b"exe".len() + b"gfx".len()) as f64);
    assert_eq!(p.sizes.base_mod, b"base 2".len() as f64);
    assert_eq!(p.sizes.captures, 6.0);
    assert!(p.sizes.backups > 0.0 && p.sizes.auto_backups > 0.0);

    let bare = t.export(&profile);
    assert_eq!(
        files_in(&bare),
        [
            "CK4PATCH.EXE",
            "GAMEMAPS.CK4",
            "LEVEL01.CK4",
            "MOD.PAT",
            "SAVEGAM0.CK4"
        ]
    );
    let m = read_manifest(&bare);
    assert_eq!(m.base_mod.as_ref().unwrap().name, "Lego Keen");
    assert!(m.backups.is_empty());

    let all = ExportOptions {
        with_game: true,
        with_base_mod: true,
        captures: true,
        backups: true,
        auto_backups: true,
        archive: true,
        zip: false,
        dosbox_conf: false,
    };
    let out = t.export_with(&profile, &all);
    let m = read_manifest(&out);
    let date = crate::mods::date_of(m.backups[0].created_at as u64 / 86_400);
    let mut expected = vec![
        format!("Backups/{date} Before playing.zip"),
        format!("Backups/{date} Boss.zip"),
        "CK4PATCH.EXE".to_string(),
        "EGAGRAPH.CK4".to_string(),
        "GAMEMAPS.CK4".to_string(),
        "KEEN4E.EXE".to_string(),
        "LEVEL01.CK4".to_string(),
        "LEVEL02.CK4".to_string(),
        "MOD.PAT".to_string(),
        "SAVEGAM0.CK4".to_string(),
        "Screenshots/image0001.png".to_string(),
        "Videos/video0001.avi".to_string(),
    ];
    expected.sort();
    assert_eq!(files_in(&out), expected);
    assert_eq!(fs::read(out.join("LEVEL01.CK4")).unwrap(), b"child 1");
    let origin = |path: &str| m.files.iter().find(|f| f.path == path).unwrap().origin;
    assert_eq!(origin("KEEN4E.EXE"), Origin::Game);
    assert_eq!(origin("GAMEMAPS.CK4"), Origin::Mod);
    assert_eq!(origin("LEVEL02.CK4"), Origin::BaseMod);
    assert_eq!(origin("Screenshots/image0001.png"), Origin::Screenshot);
    assert_eq!(origin("Videos/video0001.avi"), Origin::Video);
    let auto = m.backups.iter().find(|b| b.auto).unwrap();
    assert_eq!(auto.reason.as_deref(), Some("before-launch"));
    assert_eq!(origin(&auto.path), Origin::Backup);
    let mine = m.backups.iter().find(|b| !b.auto).unwrap();
    assert_eq!(
        (mine.label.as_deref(), mine.reason.as_deref()),
        (Some("Boss"), None)
    );
}

#[test]
fn backups_go_with_their_variant() {
    let t = setup();
    let profile = install_variants(
        &t,
        r#"[{"id": "hard", "default": true, "name": "Hard", "root": "HARD"},
            {"id": "easy", "name": "Easy", "root": "EASY"}]"#,
        &[
            ("EASY/CK4PATCH.EXE", b"patcher"),
            ("EASY/x.pat", b"%ext ck4\n%version 1.4\n"),
            ("HARD/CK4PATCH.EXE", b"patcher"),
            ("HARD/x.pat", b"%ext ck4\n%version 1.4\n"),
        ],
    );
    save_in_variant(&t, &profile, "easy", "easy one");
    let mine = backups::Origin::User(None);
    backups::create(&t.paths, &t.db, &profile, backups::Contents::State, mine).unwrap();
    save_in_variant(&t, &profile, "hard", "hard one");
    for _ in 0..2 {
        backups::create(
            &t.paths,
            &t.db,
            &profile,
            backups::Contents::State,
            backups::Origin::User(None),
        )
        .unwrap();
    }

    let options = ExportOptions {
        backups: true,
        ..ExportOptions::default()
    };
    let out = t.export_with(&profile, &options);
    let m = read_manifest(&out);
    let date = crate::mods::date_of(m.backups[0].created_at as u64 / 86_400);
    let mut paths: Vec<&str> = m.backups.iter().map(|b| b.path.as_str()).collect();
    paths.sort();
    assert_eq!(
        paths,
        [
            format!("Backups/{date} Backup (2).zip"),
            format!("Backups/{date} Backup.zip"),
            format!("Variants/Easy/Backups/{date} Backup.zip"),
        ]
    );
    let easy = m
        .backups
        .iter()
        .find(|b| b.path.starts_with("Variants"))
        .unwrap();
    assert_eq!(easy.variant.as_deref(), Some("easy"));
}

/// What `import_export` does for a manual mod or a game, without the app:
/// the game, the mod (in place of one already there), the saves.
fn import_here(t: &T, dir: &Path, options: &ImportOptions) -> String {
    let m = manifest_in(dir).unwrap().unwrap();
    import_game(&t.paths, &t.db, dir, dir, &m, options).unwrap();
    let profile = match (&m.mod_details, existing(&t.db, &m).unwrap()) {
        (None, _) => game_target(&t.db, &m).unwrap(),
        (Some(_), found) => {
            let replace = found
                .as_ref()
                .map(|p| profiles::get(&t.db, p).unwrap().0.mod_id.unwrap());
            let staging = stage(&t.paths, dir, &m, &[Origin::Mod]).unwrap();
            let installed = install_mod(
                &t.paths,
                &t.db,
                &staging,
                &m,
                replace,
                options.install_id.as_deref(),
            )
            .unwrap();
            installed.profile_id
        }
    };
    restore(&t.paths, &t.db, &profile, dir, &m, options).unwrap();
    profile
}

const ALL_IN: ImportOptions = ImportOptions {
    with_game: true,
    captures: true,
    backups: true,
    install_id: None,
};

/// A library without games.
fn empty() -> T {
    let tmp = tempfile::tempdir().unwrap();
    let paths = AppPaths::new(tmp.path().join("data"));
    paths.ensure().unwrap();
    let db = Db::open_in_memory().unwrap();
    T { tmp, paths, db }
}

#[test]
fn a_mod_comes_back_with_its_game_saves_captures_and_backups() {
    let t = setup();
    let profile = t.install("Clouds Unseen", MOD);
    let state = t.state(&profile);
    fs::write(state.join("SAVEGAM0.CK4"), keen4_save("mine")).unwrap();
    fs::write(state.join("CONFIG.CK4"), b"keys").unwrap();
    let capture = t.paths.profile(&profile).capture;
    fs::create_dir_all(&capture).unwrap();
    fs::write(capture.join("image0001.png"), b"png").unwrap();
    let made = backups::create(
        &t.paths,
        &t.db,
        &profile,
        backups::Contents::State,
        backups::Origin::User(Some("Boss")),
    )
    .unwrap()
    .unwrap();
    let dirs = t.paths.profile(&profile);
    fs::create_dir_all(&dirs.config).unwrap();
    fs::write(&dirs.override_conf, "[cpu]\ncycles = 3000\n").unwrap();
    let all = ExportOptions {
        with_game: true,
        with_base_mod: true,
        captures: true,
        backups: true,
        auto_backups: true,
        archive: true,
        zip: false,
        // Not a save when it comes back.
        dosbox_conf: true,
    };
    let out = t.export_with(&profile, &all);
    assert!(out.join(info::DOSBOX_CONF).is_file());
    // Played on outside BloogBase: a new save.
    fs::write(out.join("SAVEGAM1.CK4"), keen4_save("outside")).unwrap();

    let other = empty();
    let m = manifest_in(&out).unwrap().unwrap();
    let s = summary(&other.paths, &other.db, &out, &m).unwrap();
    assert!(s.game_to_import && !s.missing_game);
    assert_eq!(s.existing, None);
    assert_eq!((s.saves, s.captures, s.backups, s.changed), (2, 1, 1, 0));

    let imported = import_here(&other, &out, &ALL_IN);
    let (p, layers) = profiles::get(&other.db, &imported).unwrap();
    assert_eq!(p.label, "Clouds Unseen");
    assert!(p.install_id.is_some(), "plays on the game from the export");
    let state = layers.upper;
    assert_eq!(
        fs::read(state.join("SAVEGAM0.CK4")).unwrap(),
        keen4_save("mine")
    );
    assert_eq!(
        fs::read(state.join("SAVEGAM1.CK4")).unwrap(),
        keen4_save("outside")
    );
    assert_eq!(fs::read(state.join("CONFIG.CK4")).unwrap(), b"keys");
    // The mod's files went to the mod, not the saves.
    assert!(!state.join("MOD.PAT").exists());
    assert!(!state.join(info::DOSBOX_CONF).exists());
    let theirs = other.paths.profile(&imported);
    assert!(theirs.capture.join("image0001.png").is_file());
    assert_eq!(
        fs::read_to_string(theirs.override_conf).unwrap(),
        "[cpu]\ncycles = 3000\n"
    );
    let kept = backups::list(&other.db, &imported).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        (kept[0].label.as_deref(), kept[0].created_at, kept[0].auto),
        (Some("Boss"), made.created_at, false)
    );
}

#[test]
fn notes_stay_out_of_an_export() {
    let t = setup();
    let profile = t.install("Clouds Unseen", MOD);
    let note = "Secret behind the tree";
    crate::notes::set(&t.db, &profile, note).unwrap();
    let out = t.export(&profile);
    for entry in walkdir::WalkDir::new(&out) {
        let entry = entry.unwrap();
        if entry.file_type().is_file() {
            let bytes = fs::read(entry.path()).unwrap();
            let found = bytes.windows(note.len()).any(|w| w == note.as_bytes());
            assert!(!found, "{}", entry.path().display());
        }
    }
    let other = empty();
    let imported = import_here(&other, &out, &ALL_IN);
    assert_eq!(crate::notes::get(&other.db, &imported).unwrap(), "");
    // An import leaves the notes of the library alone.
    crate::notes::set(&other.db, &imported, "Mine").unwrap();
    import_here(&other, &out, &ALL_IN);
    assert_eq!(crate::notes::get(&other.db, &imported).unwrap(), "Mine");
}

#[test]
fn a_game_whose_export_makes_no_game_needs_a_copy_of_its_version() {
    let t = setup();
    let out = t.export("keen4-1");
    // Lost on the way: what's left is no Keen 4.
    fs::remove_file(out.join("KEEN4E.EXE")).unwrap();
    let m = manifest_in(&out).unwrap().unwrap();
    let other = empty();
    let s = summary(&other.paths, &other.db, &out, &m).unwrap();
    assert!(!s.game_to_import && s.missing_game);
    // With the copy, it's no longer missing.
    assert!(!summary(&t.paths, &t.db, &out, &m).unwrap().missing_game);
}

#[test]
fn a_game_comes_back_into_its_copy_and_backs_up_what_it_had() {
    let t = setup();
    let state = t.state("keen4-1");
    fs::write(state.join("SAVEGAM1.CK4"), keen4_save("exported")).unwrap();
    let out = t.export("keen4-1");

    // Into another library, which has no copy of it: the game comes along,
    // whatever the options say.
    let other = empty();
    let m = manifest_in(&out).unwrap().unwrap();
    let s = summary(&other.paths, &other.db, &out, &m).unwrap();
    assert!(s.game_to_import && !s.missing_game);
    let profile = import_here(&other, &out, &ImportOptions::default());
    let state = profiles::get(&other.db, &profile).unwrap().1.upper;
    assert_eq!(
        fs::read(state.join("SAVEGAM1.CK4")).unwrap(),
        keen4_save("exported")
    );

    // Into the same one: the game stays, its saves are replaced after a
    // backup.
    fs::write(t.state("keen4-1").join("SAVEGAM1.CK4"), keen4_save("newer")).unwrap();
    let s = summary(&t.paths, &t.db, &out, &m).unwrap();
    assert_eq!(s.existing.as_deref(), Some("keen4-1"));
    assert!(!s.game_to_import);
    assert_eq!(import_here(&t, &out, &ALL_IN), "keen4-1");
    assert_eq!(library::list(&t.db).unwrap().len(), 1);
    assert_eq!(
        fs::read(t.state("keen4-1").join("SAVEGAM1.CK4")).unwrap(),
        keen4_save("exported")
    );
    let backed_up = backups::list(&t.db, "keen4-1").unwrap();
    assert_eq!(backed_up[0].reason, Some(backups::Reason::BeforeRestore));
}

#[test]
fn variants_and_worlds_get_their_saves_back() {
    let t = setup();
    let variants_def = r#"[{"id": "hard", "default": true, "name": "Hard", "root": "HARD"},
            {"id": "easy", "name": "Easy", "root": "EASY"}]"#;
    let archive: &[(&str, &[u8])] = &[
        ("EASY/CK4PATCH.EXE", b"patcher"),
        ("EASY/x.pat", b"%ext ck4\n%version 1.4\n"),
        ("HARD/CK4PATCH.EXE", b"patcher"),
        ("HARD/x.pat", b"%ext ck4\n%version 1.4\n"),
        ("HARD/LEVEL01.CK4", b"hard"),
    ];
    let profile = install_variants(&t, variants_def, archive);
    save_in_variant(&t, &profile, "hard", "hard one");
    save_in_variant(&t, &profile, "easy", "easy one");
    let out = t.export(&profile);

    // The other library installs the mod from the index as it would.
    let other = setup();
    let theirs = install_variants(&other, variants_def, archive);
    let m = manifest_in(&out).unwrap().unwrap();
    assert_eq!(
        existing(&other.db, &m).unwrap().as_deref(),
        Some(theirs.as_str())
    );
    restore(
        &other.paths,
        &other.db,
        &theirs,
        &out,
        &m,
        &ImportOptions::default(),
    )
    .unwrap();
    let list = variants::list(&other.paths, &other.db, &theirs)
        .unwrap()
        .unwrap();
    assert_eq!(list.active.as_deref(), Some("easy"));
    assert!(list.chosen);
    let state = other.state(&theirs);
    assert_eq!(
        fs::read(state.join("SAVEGAM0.CK4")).unwrap(),
        keen4_save("easy one")
    );
    variants::switch(&other.paths, &other.db, &theirs, "hard").unwrap();
    assert_eq!(
        fs::read(state.join("SAVEGAM0.CK4")).unwrap(),
        keen4_save("hard one")
    );

    // Worlds come back as new ones, the one played in the export played.
    let t = setup();
    let generator: &[(&str, &[u8])] = &[
        ("GEN.BAT", b"GEN\r\n"),
        ("CK4PATCH.EXE", b"MZ"),
        ("MOD.PAT", b"%ext ck4\n%version 1.4\n"),
    ];
    let profile = t.install("Generator", generator);
    t.db.conn()
        .execute("UPDATE mods SET worlds_json = ?1", [WORLDS_DEF])
        .unwrap();
    let first = new_world(&t, &profile, 5, "first");
    new_world(&t, &profile, 6, "second");
    worlds::rename(&t.db, &profile, first, Some("Mine")).unwrap();
    let out = t.export(&profile);

    let other = setup();
    let theirs = other.install("Generator", generator);
    other
        .db
        .conn()
        .execute("UPDATE mods SET worlds_json = ?1", [WORLDS_DEF])
        .unwrap();
    // One world of its own, which stays.
    let own = new_world(&other, &theirs, 9, "own");
    let m = manifest_in(&out).unwrap().unwrap();
    restore(
        &other.paths,
        &other.db,
        &theirs,
        &out,
        &m,
        &ImportOptions::default(),
    )
    .unwrap();
    let list = worlds::list(&other.paths, &other.db, &theirs)
        .unwrap()
        .unwrap();
    assert_eq!(list.worlds.len(), 3);
    let played = list.worlds.iter().find(|w| w.active).unwrap();
    assert_eq!(played.seed, Some(6));
    assert_ne!(played.id, own);
    let state = other.state(&theirs);
    assert_eq!(fs::read(state.join("WLEVEL01.CK4")).unwrap(), b"level of 6");
    assert_eq!(
        fs::read(state.join("SAVEGAM0.CK4")).unwrap(),
        keen4_save("second")
    );
    let mine = list
        .worlds
        .iter()
        .find(|w| w.name.as_deref() == Some("Mine"))
        .unwrap();
    worlds::activate(&other.paths, &other.db, &theirs, mine.id).unwrap();
    assert_eq!(fs::read(state.join("WLEVEL01.CK4")).unwrap(), b"level of 5");
    assert_eq!(
        fs::read(state.join("SAVEGAM0.CK4")).unwrap(),
        keen4_save("first")
    );
}

#[test]
fn tells_what_an_import_is_missing() {
    let t = setup();
    let profile = mod_over_mod(&t);
    t.db.conn()
        .execute(
            "UPDATE mods SET index_id = 'lego-keen' WHERE name = 'Lego Keen'",
            [],
        )
        .unwrap();
    let out = t.export(&profile);
    fs::write(out.join("LEVEL01.CK4"), b"edited").unwrap();
    fs::remove_file(out.join("MOD.PAT")).unwrap();

    let other = empty();
    let m = manifest_in(&out).unwrap().unwrap();
    let s = summary(&other.paths, &other.db, &out, &m).unwrap();
    assert_eq!(
        s.missing_base_mod,
        Some(MissingBaseMod {
            name: "Lego Keen".into(),
            index_id: Some("lego-keen".into()),
        })
    );
    assert!(s.missing_game && !s.game_to_import);
    assert_eq!(s.changed, 2);
    let staging = stage(&other.paths, &out, &m, &[Origin::Mod]).unwrap();
    assert!(matches!(
        install_mod(&other.paths, &other.db, &staging, &m, None, None),
        Err(Error::MissingGame(name)) if name == "Lego Keen"
    ));
    // Not an export.
    assert!(manifest_in(other.tmp.path()).unwrap().is_none());
}

#[test]
fn a_mod_goes_on_the_copy_it_fits() {
    let t = setup();
    let profile = t.install("Clouds Unseen", MOD);
    let out = t.export_with(
        &profile,
        &ExportOptions {
            with_game: false,
            ..ExportOptions::default()
        },
    );
    let m = manifest_in(&out).unwrap().unwrap();

    // Two copies, the first another version than the patch names.
    let other = setup();
    let src = other.tmp.path().join("k4b");
    let second: Vec<(&str, &[u8])> = KEEN4
        .iter()
        .map(|&(name, bytes)| match name {
            "KEEN4E.EXE" => (name, &b"another exe"[..]),
            _ => (name, bytes),
        })
        .collect();
    write_folder(&src, &second);
    library::import(&other.paths, &other.db, &src).unwrap();
    other
        .db
        .conn()
        .execute_batch(
            "UPDATE installs SET version_id = 'keen4-1.0' WHERE id = 'keen4-1';
             UPDATE installs SET version_id = 'keen4-1.4-ega' WHERE id = 'keen4-2';",
        )
        .unwrap();
    let s = summary(&other.paths, &other.db, &out, &m).unwrap();
    assert_eq!(s.copies, ["keen4-2"]);
    assert!(!s.missing_game);
    assert_eq!(
        install_for(&other.db, &m, Some("keen4-2"))
            .unwrap()
            .as_deref(),
        Some("keen4-2")
    );
    let staging = stage(&other.paths, &out, &m, &[Origin::Mod]).unwrap();
    let installed =
        install_mod(&other.paths, &other.db, &staging, &m, None, Some("keen4-2")).unwrap();
    let (_, layers) = profiles::get(&other.db, &installed.profile_id).unwrap();
    assert!(layers.lower.is_some());
    let install: Option<String> = other
        .db
        .conn()
        .query_row(
            "SELECT install_id FROM profiles WHERE id = ?1",
            [&installed.profile_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(install.as_deref(), Some("keen4-2"));
}

#[test]
fn a_game_or_a_mod_without_the_game_offers_no_copy() {
    let t = setup();
    let game: String =
        t.db.conn()
            .query_row("SELECT id FROM profiles WHERE mod_id IS NULL", [], |r| {
                r.get(0)
            })
            .unwrap();
    let out = t.export(&game);
    let m = manifest_in(&out).unwrap().unwrap();
    let s = summary(&t.paths, &t.db, &out, &m).unwrap();
    assert!(s.copies.is_empty());
}

#[test]
fn a_mod_waits_for_the_versions_its_patch_names() {
    let t = setup();
    let profile = t.install("Clouds Unseen", MOD);
    let out = t.export_with(
        &profile,
        &ExportOptions {
            with_game: false,
            ..ExportOptions::default()
        },
    );
    let m = manifest_in(&out).unwrap().unwrap();
    let other = empty();
    let s = summary(&other.paths, &other.db, &out, &m).unwrap();
    assert!(s.missing_game && !s.game_to_import && !s.game_files);
    assert!(
        s.requires.contains(&"keen4-1.4-ega".to_string()),
        "{:?}",
        s.requires
    );
    assert!(
        s.requires.iter().all(|v| v.starts_with("keen4-1.4")),
        "{:?}",
        s.requires
    );
}

#[test]
fn a_mod_bringing_the_whole_game_waits_for_none() {
    let t = setup();
    let whole: Vec<(&str, &[u8])> = KEEN4.iter().copied().chain(MOD.iter().copied()).collect();
    let profile = t.install("The Pyramid of the Allowed", &whole);
    // Exported as needing the game, as by an older BloogBase.
    t.db.conn()
        .execute("UPDATE mods SET standalone = 0", [])
        .unwrap();
    let out = t.export_with(
        &profile,
        &ExportOptions {
            with_game: false,
            ..ExportOptions::default()
        },
    );
    let m = manifest_in(&out).unwrap().unwrap();
    assert!(!m.mod_details.as_ref().unwrap().standalone);
    let other = empty();
    let s = summary(&other.paths, &other.db, &out, &m).unwrap();
    assert!(!s.missing_game, "{s:?}");
    assert!(s.requires.is_empty());
}

#[test]
fn worlds_imported_into_their_own_profile_stay_the_same_worlds() {
    let t = setup();
    let generator: &[(&str, &[u8])] = &[
        ("GEN.BAT", b"GEN\r\n"),
        ("CK4PATCH.EXE", b"MZ"),
        ("MOD.PAT", b"%ext ck4\n%version 1.4\n"),
    ];
    let profile = t.install("Generator", generator);
    t.db.conn()
        .execute("UPDATE mods SET worlds_json = ?1", [WORLDS_DEF])
        .unwrap();
    let first = new_world(&t, &profile, 5, "first");
    let second = new_world(&t, &profile, 6, "second");
    let out = t.export(&profile);
    // Played on since: both worlds' saves changed.
    fs::write(t.state(&profile).join("SAVEGAM0.CK4"), keen4_save("later")).unwrap();
    let parked = worlds::dir(&t.paths, &profile).join(first.to_string());
    fs::write(parked.join("SAVEGAM0.CK4"), keen4_save("first later")).unwrap();

    let m = manifest_in(&out).unwrap().unwrap();
    restore(
        &t.paths,
        &t.db,
        &profile,
        &out,
        &m,
        &ImportOptions::default(),
    )
    .unwrap();
    let list = worlds::list(&t.paths, &t.db, &profile).unwrap().unwrap();
    let mut ids: Vec<u32> = list.worlds.iter().map(|w| w.id).collect();
    ids.sort();
    assert_eq!(ids, [first, second]);
    assert_eq!(list.active, Some(second));
    assert_eq!(
        fs::read(t.state(&profile).join("SAVEGAM0.CK4")).unwrap(),
        keen4_save("second")
    );
    assert_eq!(
        fs::read(parked.join("SAVEGAM0.CK4")).unwrap(),
        keen4_save("first")
    );
    // What they had is in backups, of each world.
    let kept = backups::list(&t.db, &profile).unwrap();
    assert!(kept.iter().any(|b| b.world == Some(first)));
    assert!(kept.iter().any(|b| b.world == Some(second)));
}

#[test]
fn an_import_counts_the_saves_an_export_counted() {
    let t = setup();
    let profile = install_variants(
        &t,
        r#"[{"id": "hard", "default": true, "name": "Hard", "root": "HARD"},
            {"id": "easy", "name": "Easy", "root": "EASY"}]"#,
        &[
            ("EASY/CK4PATCH.EXE", b"patcher"),
            ("EASY/x.pat", b"%ext ck4\n%version 1.4\n"),
            ("EASY/SAVEGAM1.CK4", b"the author's"),
            ("HARD/CK4PATCH.EXE", b"patcher"),
            ("HARD/x.pat", b"%ext ck4\n%version 1.4\n"),
        ],
    );
    save_in_variant(&t, &profile, "hard", "hard one");
    let counted = preview(&t.paths, &t.db, &profile, None).unwrap().saves;
    assert_eq!(counted, 2);
    let out = t.export(&profile);
    let m = manifest_in(&out).unwrap().unwrap();
    assert_eq!(summary(&t.paths, &t.db, &out, &m).unwrap().saves, counted);
}

#[test]
fn a_game_the_mod_replaced_files_of_waits_instead() {
    let t = setup();
    let profile = t.install(
        "Rewrite",
        &[
            ("CK4PATCH.EXE", b"patcher"),
            ("MOD.PAT", b"%ext ck4\n%version 1.4\n"),
            ("KEEN4E.EXE", b"modded exe"),
            ("GAMEMAPS.CK4", b"modded maps"),
        ],
    );
    let all = ExportOptions {
        with_game: true,
        ..ExportOptions::default()
    };
    let out = t.export_with(&profile, &all);
    let m = manifest_in(&out).unwrap().unwrap();
    assert!(m.files.iter().any(|f| f.origin == Origin::Game));

    // What's left of the game is no game: the mod waits for one.
    let other = empty();
    let s = summary(&other.paths, &other.db, &out, &m).unwrap();
    assert!(!s.game_to_import && s.missing_game);
    assert!(s.game_files);
    let none = import_game(&other.paths, &other.db, &out, &out, &m, &ALL_IN).unwrap();
    assert!(none.is_empty());
}

#[test]
fn worlds_imported_anew_need_no_backup() {
    let t = setup();
    let generator: &[(&str, &[u8])] = &[
        ("GEN.BAT", b"GEN\r\n"),
        ("CK4PATCH.EXE", b"MZ"),
        ("MOD.PAT", b"%ext ck4\n%version 1.4\n"),
    ];
    let profile = t.install("Generator", generator);
    t.db.conn()
        .execute("UPDATE mods SET worlds_json = ?1", [WORLDS_DEF])
        .unwrap();
    new_world(&t, &profile, 5, "first");
    let out = t.export(&profile);

    let other = setup();
    let theirs = other.install("Generator", generator);
    other
        .db
        .conn()
        .execute("UPDATE mods SET worlds_json = ?1", [WORLDS_DEF])
        .unwrap();
    let m = manifest_in(&out).unwrap().unwrap();
    restore(
        &other.paths,
        &other.db,
        &theirs,
        &out,
        &m,
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(backups::list(&other.db, &theirs).unwrap().len(), 0);
}

#[test]
fn refuses_a_manifest_whose_paths_leave_the_folder() {
    let t = setup();
    let profile = t.install("Clouds Unseen", MOD);
    let out = t.export(&profile);
    let manifest = out.join(MANIFEST);
    let good = fs::read_to_string(&manifest).unwrap();
    for bad in [
        "../evil.exe",
        "/etc/passwd",
        "C:/Windows/evil.exe",
        "a/../../evil",
    ] {
        let text = good.replacen(
            "\"path\": \"CK4PATCH.EXE\"",
            &format!("\"path\": \"{bad}\""),
            1,
        );
        assert_ne!(text, good);
        fs::write(&manifest, text).unwrap();
        assert!(
            matches!(manifest_in(&out), Err(Error::UnexpectedContent(_))),
            "{bad}"
        );
    }
    let text = good.replacen(
        "\"variants\": []",
        "\"variants\": [{\"id\": \"x\", \"name\": \"x\", \"folder\": \"..\", \"ownFiles\": false}]",
        1,
    );
    assert_ne!(text, good);
    fs::write(&manifest, text).unwrap();
    assert!(matches!(
        manifest_in(&out),
        Err(Error::UnexpectedContent(_))
    ));
}

#[test]
fn tells_a_person_what_the_export_is_and_how_to_start_it() {
    let t = setup();
    let profile = t.install("Clouds Unseen", MOD);
    fs::write(t.state(&profile).join("SAVEGAM0.CK4"), keen4_save("mine")).unwrap();
    let dirs = t.paths.profile(&profile);
    fs::create_dir_all(&dirs.config).unwrap();
    fs::write(dirs.override_conf, "# Yours.\n[cpu]\ncycles = 3000\n").unwrap();

    let out = t.export(&profile);
    let info = fs::read_to_string(out.join(info::INFO)).unwrap();
    assert!(!info.contains("# Yours."), "{info}");
    assert!(
        info.starts_with("Clouds Unseen\r\nA mod for Commander Keen 4"),
        "{info}"
    );
    assert!(info.contains("1.2.3"), "{info}");
    assert!(info.contains("with 1 saved game."), "{info}");
    assert!(info.contains("\r\n    CK4PATCH.EXE MOD.PAT\r\n"), "{info}");
    assert!(info.contains("    cycles = 3000"), "{info}");
    assert!(
        info.ends_with(
            "\r\n--\r\nBloogBase by transporthummel\r\nhttps://transporthummel.github.io/BloogBase/\r\n"
        ),
        "{info}"
    );
    // A manual mod's source is a path here, no link.
    assert!(
        !info.contains(&t.tmp.path().display().to_string()),
        "{info}"
    );
    // Without the game's files, it says so; the patcher is there.
    assert!(
        info.contains("The game's own files aren't in this folder"),
        "{info}"
    );
    assert!(!info.contains("CKPatch"), "{info}");
    // Not a file of the mod, and not a save when it comes back.
    let m = read_manifest(&out);
    assert!(!m.files.iter().any(|f| f.path == info::INFO));

    // With the game, only the patcher is missing for one that leaves it out.
    let bare: Vec<_> = MOD
        .iter()
        .filter(|(n, _)| *n != "CK4PATCH.EXE")
        .copied()
        .collect();
    let bare = t.install("Bare", &bare);
    // Only the template's comments: nothing changed, nothing said.
    let dirs = t.paths.profile(&bare);
    fs::create_dir_all(&dirs.config).unwrap();
    fs::write(
        dirs.override_conf,
        "# Your settings.\n# [autoexec] is ignored.\n",
    )
    .unwrap();
    let out = t.export_with(
        &bare,
        &ExportOptions {
            with_game: true,
            ..ExportOptions::default()
        },
    );
    let info = fs::read_to_string(out.join(info::INFO)).unwrap();
    assert!(!info.contains("The game's own files"), "{info}");
    assert!(info.contains("CK4PATCH.EXE isn't in this folder"), "{info}");
    assert!(!info.contains("DOSBox settings"), "{info}");
}

#[test]
fn a_game_starts_its_episode_and_a_mod_keeps_its_own_note() {
    let t = setup();
    let info = fs::read_to_string(t.export("keen4-1").join(info::INFO)).unwrap();
    let exe = KEEN4
        .iter()
        .map(|(n, _)| *n)
        .find(|n| n.to_ascii_uppercase().ends_with(".EXE"))
        .unwrap();
    assert!(info.contains(&format!("\r\n    {exe}\r\n")), "{info}");

    let mut files = MOD.to_vec();
    files.push(("bloogbase.txt", b"the mod's own"));
    let profile = t.install("Own Note", &files);
    let out = t.export(&profile);
    assert_eq!(
        fs::read(out.join("bloogbase.txt")).unwrap(),
        b"the mod's own"
    );
    assert!(files_in(&out).contains(&"bloogbase.txt".to_string()));
}

#[test]
fn the_original_download_goes_along_and_comes_back() {
    let t = setup();
    let zip = t.tmp.path().join("clouds.zip");
    write_zip(&zip, MOD);
    let profile = mods::install(
        &t.paths,
        &t.db,
        &InstallModRequest {
            path: zip.display().to_string(),
            name: "Clouds Unseen".into(),
            recipe: Recipe::Patch {
                patcher: "CK4PATCH.EXE".into(),
                patch: "MOD.PAT".into(),
                args: Vec::new(),
            },
            install_id: Some("keen4-1".into()),
            keenwiki: None,
            extends: None,
            replace: None,
        },
    )
    .unwrap()
    .profile_id;
    let sha = sha256_hex(&fs::read(&zip).unwrap());
    let p = preview(&t.paths, &t.db, &profile, None).unwrap();
    assert_eq!(p.archives, 1);
    assert_eq!(p.sizes.archive, fs::metadata(&zip).unwrap().len() as f64);

    // Left out unless asked for.
    let out = t.export(&profile);
    assert!(!files_in(&out).iter().any(|f| f.starts_with(ARCHIVE)));
    let out = t.export_with(
        &profile,
        &ExportOptions {
            archive: true,
            ..ExportOptions::default()
        },
    );
    let m = read_manifest(&out);
    let kept = m
        .files
        .iter()
        .find(|f| f.origin == Origin::Archive)
        .unwrap();
    assert_eq!(kept.path, format!("{ARCHIVE}/clouds.zip"));
    assert_eq!(kept.sha256, sha);
    let info = fs::read_to_string(out.join(info::INFO)).unwrap();
    assert!(info.contains(&format!("{ARCHIVE}/: the mod as it was downloaded")));

    // Into a library without it: the mod keeps its download again, and
    // the archive isn't a save or a file of the mod.
    let other = setup();
    let imported = import_here(&other, &out, &ALL_IN);
    let (p, layers) = profiles::get(&other.db, &imported).unwrap();
    let mod_id = p.mod_id.unwrap();
    let source = other.paths.mods.join(&mod_id).join("source");
    assert_eq!(
        fs::read(source.join("clouds.zip")).unwrap(),
        fs::read(&zip).unwrap()
    );
    let stored: Option<String> = other
        .db
        .conn()
        .query_row(
            "SELECT archive_sha256 FROM mods WHERE id = ?1",
            [&mod_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, Some(sha));
    assert!(!layers.upper.join(ARCHIVE).exists());
    assert!(!other.paths.mod_files(&mod_id, None).join(ARCHIVE).exists());
}

#[test]
fn the_download_folder_takes_a_number_beside_a_mod_folder_of_its_name() {
    let t = setup();
    let zip = t.tmp.path().join("odd.zip");
    let mut files = MOD.to_vec();
    files.push(("Original download/NOTE.TXT", b"the mod's own"));
    write_zip(&zip, &files);
    let profile = mods::install(
        &t.paths,
        &t.db,
        &InstallModRequest {
            path: zip.display().to_string(),
            name: "Odd".into(),
            recipe: Recipe::Patch {
                patcher: "CK4PATCH.EXE".into(),
                patch: "MOD.PAT".into(),
                args: Vec::new(),
            },
            install_id: Some("keen4-1".into()),
            keenwiki: None,
            extends: None,
            replace: None,
        },
    )
    .unwrap()
    .profile_id;
    let out = t.export_with(
        &profile,
        &ExportOptions {
            archive: true,
            ..ExportOptions::default()
        },
    );
    let m = read_manifest(&out);
    let kept = m
        .files
        .iter()
        .find(|f| f.origin == Origin::Archive)
        .unwrap();
    assert_eq!(kept.path, format!("{ARCHIVE} (2)/odd.zip"));
    assert_eq!(
        fs::read(out.join(ARCHIVE).join("NOTE.TXT")).unwrap(),
        b"the mod's own"
    );
}

#[test]
fn an_export_as_a_zip_comes_back_as_a_folder_does() {
    let t = setup();
    let profile = t.install("Clouds Unseen", MOD);
    let save = t.state(&profile).join("SAVEGAM0.CK4");
    fs::write(&save, keen4_save("mine")).unwrap();
    let saved_at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    File::options()
        .write(true)
        .open(&save)
        .unwrap()
        .set_modified(saved_at)
        .unwrap();
    let as_zip = ExportOptions {
        zip: true,
        ..ExportOptions::default()
    };
    let p = preview(&t.paths, &t.db, &profile, Some(&t.dest())).unwrap();
    let zip = t.export_with(&profile, &as_zip);
    assert_eq!(zip, t.dest().join("Clouds Unseen.zip"));
    assert_eq!(p.zip.as_deref(), Some(zip.display().to_string().as_str()));
    assert!(!t.dest().join("Clouds Unseen.zip.part").exists());
    assert_eq!(
        t.export_with(&profile, &as_zip),
        t.dest().join("Clouds Unseen (2).zip")
    );

    // Laid out as the folder, the manifest's hashes those of the files.
    let source = crate::source::Source::open(&zip).unwrap();
    let names = source.files().unwrap();
    assert!(names.contains(&MANIFEST.to_string()));
    assert!(names.contains(&info::INFO.to_string()));
    let unpacked = unpack(&t.paths, &zip).unwrap().unwrap();
    let m = manifest_in(&unpacked).unwrap().unwrap();
    for f in &m.files {
        let data = fs::read(unpacked.join(&f.path)).unwrap();
        assert_eq!(sha256_hex(&data), f.sha256, "{}", f.path);
    }
    // Unpacked once.
    assert_eq!(unpack(&t.paths, &zip).unwrap().unwrap(), unpacked);

    let other = setup();
    let imported = import_here(&other, &unpacked, &ALL_IN);
    let state = profiles::get(&other.db, &imported).unwrap().1.upper;
    let back = state.join("SAVEGAM0.CK4");
    assert_eq!(fs::read(&back).unwrap(), keen4_save("mine"));
    assert_eq!(fs::metadata(&back).unwrap().modified().unwrap(), saved_at);
    forget_unpacked(&unpacked);
    assert!(!unpacked.exists());
}

#[test]
fn a_folder_export_zipped_by_hand_unpacks_and_other_zips_dont() {
    let t = setup();
    let profile = t.install("Clouds Unseen", MOD);
    let out = t.export(&profile);
    // As Explorer zips a folder: the folder in it.
    let files: Vec<(String, Vec<u8>)> = walk(&out)
        .unwrap()
        .into_iter()
        .map(|(rel, src, _)| (format!("Clouds Unseen/{rel}"), fs::read(src).unwrap()))
        .collect();
    let entries: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, d)| (n.as_str(), d.as_slice()))
        .collect();
    let zip = t.tmp.path().join("by hand.zip");
    write_zip(&zip, &entries);
    let unpacked = unpack(&t.paths, &zip).unwrap().unwrap();
    assert!(unpacked.join(MANIFEST).is_file());
    assert!(unpacked.join("MOD.PAT").is_file());

    let plain = t.tmp.path().join("mod.zip");
    write_zip(&plain, MOD);
    assert_eq!(unpack(&t.paths, &plain).unwrap(), None);
    assert_eq!(unpack(&t.paths, &out).unwrap(), None);
}

/// An export with its DOSBox config.
fn with_conf() -> ExportOptions {
    ExportOptions {
        dosbox_conf: true,
        ..ExportOptions::default()
    }
}

#[test]
fn a_dosbox_config_starts_it_without_bloogbase() {
    let t = setup();
    let profile = t.install("Clouds Unseen", MOD);
    let dirs = t.paths.profile(&profile);
    fs::create_dir_all(&dirs.config).unwrap();
    fs::write(dirs.override_conf, "[cpu]\ncpu_cycles = 7000\n").unwrap();

    // Not unless asked for.
    let out = t.export(&profile);
    assert!(!out.join(info::DOSBOX_CONF).exists());
    assert_eq!(read_manifest(&out).dosbox_conf, None);

    let out = t.export_with(&profile, &with_conf());
    let conf = fs::read_to_string(out.join(info::DOSBOX_CONF)).unwrap();
    assert!(conf.contains("\r\ncycles = fixed 7000\r\n"), "{conf}");
    assert!(conf.contains("\r\ncpu_cycles = 7000\r\n"), "{conf}");
    assert!(
        conf.ends_with(
            "[autoexec]\r\n@mount c . > NUL\r\n@c:\r\n@CK4PATCH.EXE MOD.PAT\r\n@exit\r\n"
        ),
        "{conf}"
    );
    let (_, warnings) = crate::dosconf::parse(&conf, crate::dosconf::ConfigLayer::Profile);
    assert_eq!(warnings.len(), 1, "only [autoexec]: {warnings:?}");
    // Not a file of the mod; the manifest and the note name it.
    let m = read_manifest(&out);
    assert_eq!(m.dosbox_conf.as_deref(), Some(info::DOSBOX_CONF));
    assert!(!m.files.iter().any(|f| f.path == info::DOSBOX_CONF));
    let info = fs::read_to_string(out.join(info::INFO)).unwrap();
    assert!(info.contains("dosbox.conf starts it"), "{info}");
    assert!(info.contains("    CK4PATCH.EXE MOD.PAT"), "{info}");

    // In a ZIP as in a folder.
    let zipped = t.export_with(
        &profile,
        &ExportOptions {
            zip: true,
            ..with_conf()
        },
    );
    let mut zip = zip::ZipArchive::new(File::open(zipped).unwrap()).unwrap();
    let mut text = String::new();
    zip.by_name(info::DOSBOX_CONF)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, conf);

    // A game starts its episode.
    let out = t.export_with("keen4-1", &with_conf());
    let conf = fs::read_to_string(out.join(info::DOSBOX_CONF)).unwrap();
    let exe = KEEN4
        .iter()
        .map(|(n, _)| *n)
        .find(|n| n.to_ascii_uppercase().ends_with(".EXE"))
        .unwrap();
    assert!(conf.contains(&format!("\r\n@{exe}\r\n@exit\r\n")), "{conf}");
}

#[test]
fn a_dosbox_config_goes_beside_the_mods_own() {
    let t = setup();
    let mut files = MOD.to_vec();
    files.push(("DOSBOX.CONF", b"[cpu]\ncycles = max\n"));
    let profile = t.install("Own Config", &files);

    let out = t.export_with(&profile, &with_conf());
    assert_eq!(
        fs::read(out.join("DOSBOX.CONF")).unwrap(),
        b"[cpu]\ncycles = max\n"
    );
    let conf = fs::read_to_string(out.join(info::DOSBOX_CONF_BESIDE)).unwrap();
    assert!(conf.contains("@CK4PATCH.EXE MOD.PAT\r\n"), "{conf}");
    let m = read_manifest(&out);
    assert_eq!(m.dosbox_conf.as_deref(), Some(info::DOSBOX_CONF_BESIDE));
    let info = fs::read_to_string(out.join(info::INFO)).unwrap();
    assert!(info.contains("-conf dosbox-bloogbase.conf"), "{info}");
}

#[test]
fn a_batch_file_dos_cant_start_goes_into_the_config() {
    let t = setup();
    let item = |rel: &str, text: &[u8]| {
        let src = t.tmp.path().join(rel);
        fs::write(&src, text).unwrap();
        Item {
            src,
            rel: rel.into(),
            origin: Origin::Mod,
            size: text.len() as u64,
            part: Part::Main,
        }
    };
    let items = [
        item(
            "Start The Mod.bat",
            b"@echo off\r\nCK4PATCH.EXE Can't.pat\r\n\r\n",
        ),
        item("GO.BAT", b"KEEN4E.EXE\r\n"),
    ];
    assert_eq!(
        start_lines("start the mod.bat", &items).unwrap(),
        ["@echo off", "CK4PATCH.EXE Can't.pat"]
    );
    // One DOS starts is called, so DOSBox quits after it.
    assert_eq!(start_lines("GO.BAT", &items).unwrap(), ["@call GO.BAT"]);
    assert_eq!(
        start_lines("CK4PATCH.EXE Can't.pat", &items).unwrap(),
        ["@CK4PATCH.EXE Can't.pat"]
    );
}
