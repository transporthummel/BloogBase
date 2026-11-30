//! Exports a mod or game into a folder that plays without BloogBase, with
//! what the player made: saves, settings and high scores (PLAN.md §9.5,
//! `plans/export.md`). The main folder is what DOS sees as drive C:, the
//! mod's files with the profile's `state/` over them, deletion markers
//! applied. A manifest (`bloogbase-export.json`) lets BloogBase import the
//! folder again; the import goes by the manifest alone, not by folder names.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use specta::Type;
use walkdir::WalkDir;

use crate::db::Db;
use crate::error::{Error, Result};
use crate::library::now;
use crate::overlay_view;
use crate::paths::{AppPaths, free_folder_name, safe_name};
use crate::profiles::{self, Layers, Profile};
use crate::recipe::{Recipe, VersionRecipes};

/// The manifest in an export's main folder.
pub const MANIFEST: &str = "bloogbase-export.json";
/// The manifest's format; an import refuses newer ones.
pub const FORMAT: u32 = 1;
/// Appended to the folder's name while it's written.
const PART: &str = ".part";

/// What is exported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ExportKind {
    Game,
    Mod,
}

/// Where a file of an export comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// The game's own files.
    Game,
    /// The files of the mod a mod is played over.
    BaseMod,
    /// The mod's files.
    Mod,
    /// What the game wrote: saves, settings, high scores.
    State,
}

/// A file of an export, as the manifest lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    /// `/`-separated, from the export's main folder.
    pub path: String,
    pub origin: Origin,
    pub size: u64,
    pub sha256: String,
}

/// An exported mod as it was installed, for the import to install it again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModDetails {
    pub id: String,
    pub index_id: Option<String>,
    /// `index`, `keenwiki` or `manual`.
    pub source: String,
    pub source_url: Option<String>,
    pub archive_sha256: Option<String>,
    pub keenwiki_url: Option<String>,
    pub authors: Vec<String>,
    #[serde(default)]
    pub author_links: BTreeMap<String, String>,
    pub version: Option<String>,
    pub description: Option<String>,
    pub released: Option<String>,
    pub homepage: Option<String>,
    pub pckf: Option<String>,
    pub keenmodding: Option<String>,
    pub status: Option<String>,
    pub recipe: Recipe,
    #[serde(default)]
    pub version_recipes: VersionRecipes,
    #[serde(default)]
    pub standalone: bool,
}

/// `bloogbase-export.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub format: u32,
    pub app_version: String,
    /// Unix epoch seconds.
    pub exported_at: i64,
    pub kind: ExportKind,
    pub name: String,
    pub game_id: String,
    pub version_id: Option<String>,
    #[serde(rename = "mod")]
    pub mod_details: Option<ModDetails>,
    /// The DOSBox settings the player changed for it
    /// (`config/override.conf`).
    pub dosbox_override: Option<String>,
    /// The custom patches of the game's copy.
    pub custom_patches: Option<String>,
    /// Keen 1-3 fired with Space (a setting of all games).
    pub one_button_firing: bool,
    /// Every file but the manifest.
    pub files: Vec<FileEntry>,
}

/// What the export dialog shows before anything is written.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportPreview {
    pub kind: ExportKind,
    /// The folder's name, before a number makes it free.
    pub name: String,
    /// The folder it goes to in the destination given.
    pub folder: Option<String>,
    /// Bytes free there; `None` without a destination or where that can't
    /// be told.
    pub free: Option<f64>,
    /// Saves, those of the variants and worlds not played included.
    pub saves: u32,
    /// Bytes.
    pub size: f64,
}

/// A file to copy into the export.
#[derive(Debug, Clone)]
struct Item {
    src: PathBuf,
    /// `/`-separated, from the main folder.
    rel: String,
    origin: Origin,
    size: u64,
}

/// What an export of a profile is made of.
struct Plan {
    items: Vec<Item>,
    manifest: Manifest,
    saves: u32,
}

/// The files of a drive as DOS sees them: layers copied over each other,
/// DOS names, so case doesn't matter.
#[derive(Default)]
struct Drive {
    /// Upper-cased path → file.
    files: BTreeMap<String, Item>,
}

impl Drive {
    /// Puts the files below `root` over those there, `keep` taking which.
    fn layer(&mut self, root: &Path, origin: Origin, keep: impl Fn(&str) -> bool) -> Result<()> {
        for (rel, src, size) in walk(root)? {
            if keep(&rel) {
                self.files.insert(
                    rel.to_ascii_uppercase(),
                    Item {
                        src,
                        rel,
                        origin,
                        size,
                    },
                );
            }
        }
        Ok(())
    }

    /// Puts an overlay directory over the files there: its deletion markers
    /// hide the files and folders below, its other files go over them.
    fn overlay(&mut self, upper: &Path) -> Result<()> {
        let files = walk(upper)?;
        for (rel, _, _) in &files {
            let (dir, name) = split(rel);
            if let Some(hidden) = overlay_view::deleted_name(name) {
                self.files.remove(&join(dir, hidden).to_ascii_uppercase());
            } else if let Some(hidden) = overlay_view::removed_dir_name(name) {
                let prefix = format!("{}/", join(dir, hidden).to_ascii_uppercase());
                self.files.retain(|k, _| !k.starts_with(&prefix));
            }
        }
        for (rel, src, size) in files {
            if !overlay_view::is_marker(split(&rel).1) {
                self.files.insert(
                    rel.to_ascii_uppercase(),
                    Item {
                        src,
                        rel,
                        origin: Origin::State,
                        size,
                    },
                );
            }
        }
        Ok(())
    }

    fn into_items(self) -> impl Iterator<Item = Item> {
        self.files.into_values()
    }
}

/// `rel` as directory and file name.
fn split(rel: &str) -> (&str, &str) {
    rel.rsplit_once('/').unwrap_or(("", rel))
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

/// The files below `root`, as `/`-separated paths with their sizes; none
/// when it doesn't exist.
fn walk(root: &Path) -> Result<Vec<(String, PathBuf, u64)>> {
    let mut out = Vec::new();
    if !root.is_dir() {
        return Ok(out);
    }
    for entry in WalkDir::new(root).follow_links(false).sort_by_file_name() {
        let entry = entry.map_err(io::Error::from)?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(root)
            .expect("walkdir yields children")
            .to_string_lossy()
            .replace('\\', "/");
        let size = entry.metadata().map_err(io::Error::from)?.len();
        out.push((rel, entry.path().to_path_buf(), size));
    }
    Ok(out)
}

/// The profile's files as DOS sees them: the game's or the mod's, with
/// `state/` over them.
fn main_folder(profile: &Profile, layers: &Layers) -> Result<Drive> {
    let mut drive = Drive::default();
    match &layers.mod_layer {
        Some(m) => drive.layer(&m.files, Origin::Mod, |_| true)?,
        None => {
            let base = layers
                .lower
                .as_deref()
                .ok_or_else(|| Error::NotFound(format!("files of {}", profile.id)))?;
            drive.layer(base, Origin::Game, |_| true)?;
        }
    }
    drive.overlay(&layers.upper)?;
    Ok(drive)
}

fn mod_details(db: &Db, mod_id: &str) -> Result<ModDetails> {
    db.conn()
        .query_row(
            "SELECT id, index_id, source, source_url, archive_sha256, keenwiki_url, authors,
                    author_links, version, description, released, homepage, pckf,
                    keenmodding, status, recipe_json, version_recipes_json, standalone
             FROM mods WHERE id = ?1",
            [mod_id],
            |r| {
                let json = |i: usize| r.get::<_, Option<String>>(i);
                Ok(ModDetails {
                    id: r.get(0)?,
                    index_id: r.get(1)?,
                    source: r.get(2)?,
                    source_url: r.get(3)?,
                    archive_sha256: r.get(4)?,
                    keenwiki_url: r.get(5)?,
                    authors: serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or_default(),
                    author_links: json(7)?
                        .and_then(|j| serde_json::from_str(&j).ok())
                        .unwrap_or_default(),
                    version: r.get(8)?,
                    description: r.get(9)?,
                    released: r.get(10)?,
                    homepage: r.get(11)?,
                    pckf: r.get(12)?,
                    keenmodding: r.get(13)?,
                    status: r.get(14)?,
                    recipe: serde_json::from_str(&r.get::<_, String>(15)?)
                        .unwrap_or(Recipe::Episode),
                    version_recipes: json(16)?
                        .and_then(|j| serde_json::from_str(&j).ok())
                        .unwrap_or_default(),
                    standalone: r.get(17)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("mod {mod_id}")))
}

/// What exporting `profile_id` copies, and its manifest without the files.
fn plan(paths: &AppPaths, db: &Db, profile_id: &str, app_version: &str) -> Result<Plan> {
    let (profile, layers) = profiles::get(db, profile_id)?;
    let game = crate::saves::profile_game(&profile.game_id, &layers)?;
    let kind = match profile.mod_id {
        Some(_) => ExportKind::Mod,
        None => ExportKind::Game,
    };
    let items: Vec<Item> = main_folder(&profile, &layers)?.into_items().collect();
    let saves = items
        .iter()
        .filter(|i| i.origin == Origin::State && crate::saves::is_save(game, &i.rel))
        .count() as u32;
    let mod_details = match &profile.mod_id {
        Some(id) => Some(mod_details(db, id)?),
        None => None,
    };
    let custom_patches = match &profile.install_id {
        Some(id) => crate::custom_patches::text(db, id)?,
        None => None,
    };
    let dosbox_override = match fs::read_to_string(paths.profile(profile_id).override_conf) {
        Ok(text) if !text.trim().is_empty() => Some(text),
        Ok(_) => None,
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let manifest = Manifest {
        format: FORMAT,
        app_version: app_version.to_string(),
        exported_at: now(),
        kind,
        name: profile.label.clone(),
        game_id: profile.game_id.clone(),
        version_id: profile.version_id.clone(),
        mod_details,
        dosbox_override,
        custom_patches,
        one_button_firing: crate::firing::enabled(db)?,
        files: Vec::new(),
    };
    Ok(Plan {
        items,
        manifest,
        saves,
    })
}

/// The export's folder name in `dest`: the profile's name, numbered when
/// taken.
fn folder_in(dest: &Path, name: &str) -> PathBuf {
    let name = safe_name(name, "Export");
    dest.join(free_folder_name(&name, |n| {
        dest.join(n).exists() || dest.join(format!("{n}{PART}")).exists()
    }))
}

/// What exporting `profile_id` to `dest` would write.
pub fn preview(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    dest: Option<&Path>,
) -> Result<ExportPreview> {
    let plan = plan(paths, db, profile_id, "")?;
    let name = safe_name(&plan.manifest.name, "Export");
    Ok(ExportPreview {
        kind: plan.manifest.kind,
        folder: dest.map(|d| folder_in(d, &name).display().to_string()),
        free: dest.and_then(crate::storage::free_space).map(|f| f as f64),
        saves: plan.saves,
        size: plan.items.iter().map(|i| i.size).sum::<u64>() as f64,
        name,
    })
}

/// Exports `profile_id` into a new folder in `dest`, named after it, and
/// returns that folder. `progress` hears bytes written and to write. Not while the game runs: the caller holds the profile.
pub fn export(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    dest: &Path,
    app_version: &str,
    mut progress: impl FnMut(u64, u64),
) -> Result<PathBuf> {
    let plan = plan(paths, db, profile_id, app_version)?;
    let total: u64 = plan.items.iter().map(|i| i.size).sum();
    if let Some(free) = crate::storage::free_space(dest)
        && free < total
    {
        return Err(Error::NotEnoughSpace {
            needed: total,
            free,
        });
    }
    let target = write_export(&plan, dest, total, &mut progress)?;
    tracing::info!("exported {profile_id} to {}", target.display());
    Ok(target)
}

/// Writes `plan` into a new folder in `dest`: `<name>.part` first, renamed
/// when complete, removed when anything fails.
fn write_export(
    plan: &Plan,
    dest: &Path,
    total: u64,
    progress: &mut impl FnMut(u64, u64),
) -> Result<PathBuf> {
    fs::create_dir_all(dest)?;
    let target = folder_in(dest, &plan.manifest.name);
    let part = PathBuf::from(format!("{}{PART}", target.display()));
    let written = write(plan, &part, total, progress).and_then(|()| {
        // Another export may have taken the name meanwhile.
        let target = match target.exists() {
            true => dest.join(free_folder_name(
                &safe_name(&plan.manifest.name, "Export"),
                |n| dest.join(n).exists(),
            )),
            false => target,
        };
        fs::rename(&part, &target)?;
        Ok(target)
    });
    if written.is_err()
        && let Err(err) = fs::remove_dir_all(&part)
        && err.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!("could not remove {}: {err}", part.display());
    }
    written
}

fn write(plan: &Plan, dir: &Path, total: u64, progress: &mut impl FnMut(u64, u64)) -> Result<()> {
    fs::create_dir(dir)?;
    let mut manifest = plan.manifest.clone();
    let mut done = 0;
    progress(done, total);
    for item in &plan.items {
        let sha256 = copy_file(&item.src, &dir.join(&item.rel))?;
        done += item.size;
        progress(done, total);
        manifest.files.push(FileEntry {
            path: item.rel.clone(),
            origin: item.origin,
            size: item.size,
            sha256,
        });
    }
    let json = serde_json::to_vec_pretty(&manifest).expect("manifest serializes");
    fs::write(dir.join(MANIFEST), json)?;
    Ok(())
}

/// Copies `src` to `dest`, keeping its time (saves show it), and returns
/// its SHA-256.
fn copy_file(src: &Path, dest: &Path) -> Result<String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut from = File::open(src)?;
    let mut to = File::create(dest)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0; 64 * 1024];
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        to.write_all(&buf[..n])?;
    }
    if let Ok(time) = from.metadata().and_then(|m| m.modified()) {
        to.set_modified(time)?;
    }
    Ok(crate::detect::hex(&hasher.finalize()))
}

#[cfg(test)]
mod tests;
