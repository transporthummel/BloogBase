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

    fn dest(&self) -> PathBuf {
        self.tmp.path().join("out")
    }

    fn export(&self, profile: &str) -> PathBuf {
        export(
            &self.paths,
            &self.db,
            profile,
            &self.dest(),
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

/// The files of an export, `/`-separated, without the manifest.
fn files_in(dir: &Path) -> Vec<String> {
    walk(dir)
        .unwrap()
        .into_iter()
        .map(|(rel, _, _)| rel)
        .filter(|rel| rel != MANIFEST)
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
    assert_eq!(preview.size, size as f64);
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
    let plan = plan(&t.paths, &t.db, &profile, "1").unwrap();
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
