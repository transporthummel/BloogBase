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
