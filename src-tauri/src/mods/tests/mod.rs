use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::backups::{self, Contents};
use crate::catalog;
use crate::db::Db;
use crate::detect::sha256_hex;
use crate::error::Error;
use crate::keenwiki::WikiMod;
use crate::library::{self, Install};
use crate::mod_index::ModStatus;
use crate::paths::AppPaths;
use crate::recipe::{self, Recipe, VersionRecipes};
use crate::source::Source;

use super::analyze::{analyze, decide, find_root, version_ids};
use super::fit::fit_rank;
use super::install::{check_install, slug};
use super::metadata::{guess_metadata, title_case};
use super::*;
use crate::profiles;
use crate::source::testutil::*;

mod follow;
mod index;
mod inspect;
mod install;
mod roots;
mod variants;

fn setup() -> (tempfile::TempDir, AppPaths, Db) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = AppPaths::new(tmp.path().join("data"));
    paths.ensure().unwrap();
    let db = Db::open_in_memory().unwrap();
    let src = tmp.path().join("k4");
    write_folder(&src, KEEN4);
    library::import(&paths, &db, &src).unwrap();
    (tmp, paths, db)
}

const AURORA: &[(&str, &[u8])] = &[
    (
        "Aurora/play.bat",
        b"@echo off\r\nCK4PATCH.EXE abiathar.pat\r\n",
    ),
    ("Aurora/CK4PATCH.EXE", b"patcher"),
    ("Aurora/abiathar.pat", b"%ext ck4\n%version 1.4\n"),
    ("Aurora/GAMEMAPS.CK4", b"new maps"),
    ("Aurora/READ ME.txt", b"hi"),
    ("Aurora/Thumbs.db", b""),
    ("__MACOSX/Aurora/._play.bat", b""),
    ("info.txt", b"outside the mod"),
];

fn request(path: &Path, recipe: Recipe) -> InstallModRequest {
    InstallModRequest {
        path: path.display().to_string(),
        name: String::new(),
        recipe,
        install_id: Some("keen4-1".into()),
        keenwiki: None,
        extends: None,
        replace: None,
    }
}

fn curated(recipe: Recipe) -> Curated {
    Curated {
        index_id: "aurora-bliss".into(),
        game_id: "keen4".into(),
        name: "Aurora Bliss".into(),
        authors: vec!["Dave216".into()],
        author_links: BTreeMap::new(),
        version: Some("1.2".into()),
        description: Some("A Keen 4 mod.".into()),
        released: None,
        recipe,
        version_recipes: VersionRecipes::new(),
        copy_to_root: Vec::new(),
        extends: None,
        cover: None,
        standalone: false,
        own_files: false,
        requires: vec!["keen4-1.4-ega".into()],
        keenwiki_url: Some("https://keenwiki.shikadi.net/wiki/Aurora_Bliss".into()),
        url: "https://example.com/m.dave216.aurora.zip".into(),
        sha256: "ab".repeat(32),
        worlds: None,
        root: None,
        save_dirs: Vec::new(),
        cover_from: None,
        variants: Vec::new(),
        parts: BTreeMap::new(),
        part_files: BTreeMap::new(),
    }
}

fn aurora_patch(args: &[&str]) -> Recipe {
    Recipe::Patch {
        patcher: "CK4PATCH.EXE".into(),
        patch: "ABIATHAR.PAT".into(),
        args: args.iter().map(|a| a.to_string()).collect(),
    }
}

const LEVELS: &[(&str, &[u8])] = &[
    ("EASY/CK4PATCH.EXE", b"patcher"),
    ("EASY/x.pat", b"%ext ck4\n%version 1.4\n"),
    ("EASY/LEVEL01.CK4", b"easy"),
    ("EASY/README.TXT", b"Difficulty is now implemented"),
    ("HARD/CK4PATCH.EXE", b"patcher"),
    ("HARD/x.pat", b"%ext ck4\n%version 1.4\n"),
    ("HARD/LEVEL01.CK4", b"hard"),
    ("HARD/LE.COG", b"swapped"),
    ("sf/SHARED.CK4", b"shared"),
];
