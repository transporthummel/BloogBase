//! Exports a mod or game into a folder that plays without BloogBase, with
//! what the player made: saves, settings and high scores (PLAN.md §9.5,
//! `plans/export.md`). The main folder is what DOS sees as drive C:, the
//! mod's files with the profile's `state/` over them, deletion markers
//! applied. A manifest (`bloogbase-export.json`) lets BloogBase import the
//! folder again; the import goes by the manifest alone, not by folder names.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use specta::Type;
use walkdir::WalkDir;

use crate::catalog::Game;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::library::now;
use crate::mod_index::{Variant, fingerprint_sha256};
use crate::overlay_view;
use crate::paths::{AppPaths, free_folder_name, safe_name};
use crate::profiles::{self, Layers, Profile};
use crate::recipe::{Recipe, VersionRecipes};
use crate::{saves, variants, worlds};

/// The manifest in an export's main folder.
pub const MANIFEST: &str = "bloogbase-export.json";
/// The manifest's format; an import refuses newer ones.
pub const FORMAT: u32 = 1;
/// Appended to the folder's name while it's written.
const PART: &str = ".part";
/// Where the variants and worlds not played go, each in a folder.
const VARIANTS: &str = "Variants";
const WORLDS: &str = "Worlds";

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
    /// What a mod's generator wrote for a world (§9.6).
    World,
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
    /// The variant in the main folder (§9.7).
    #[serde(default)]
    pub variant: Option<String>,
    /// The others, each in a folder.
    #[serde(default)]
    pub variants: Vec<VariantFolder>,
    /// The world in the main folder (§9.6).
    #[serde(default)]
    pub world: Option<u32>,
    /// All worlds; those not played in a folder each.
    #[serde(default)]
    pub worlds: Vec<WorldEntry>,
    /// Every file but the manifest.
    pub files: Vec<FileEntry>,
}

/// A variant not played, in its own folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantFolder {
    pub id: String,
    pub name: String,
    /// `/`-separated, from the main folder.
    pub folder: String,
    /// Its files differ from those of the variant played, so the folder
    /// holds them all; else only its saves.
    pub own_files: bool,
}

/// A world and how it was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldEntry {
    pub id: u32,
    pub name: Option<String>,
    pub seed: Option<u32>,
    #[serde(default)]
    pub options: BTreeMap<String, u32>,
    pub created_at: u32,
    pub last_played_at: u32,
    #[serde(default)]
    pub favourite: bool,
    /// `/`-separated, from the main folder; `None` for the world played,
    /// which is in the main folder.
    pub folder: Option<String>,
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
    /// Variants and worlds not played, each in a folder.
    pub variants: u32,
    pub worlds: u32,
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

impl Item {
    /// The item in `folder` of the export.
    fn in_folder(self, folder: &str) -> Item {
        Item {
            rel: format!("{folder}/{}", self.rel),
            ..self
        }
    }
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

/// The saves among `items`.
fn count_saves(game: &Game, items: &[Item]) -> u32 {
    items
        .iter()
        .filter(|i| saves::is_save(game, &i.rel))
        .count() as u32
}

/// The names of the folders of variants and worlds, numbered where two
/// would be the same, as DOS names, ignoring case.
#[derive(Default)]
struct Subfolders(BTreeSet<String>);

impl Subfolders {
    /// A free folder for `name` in `parent`, e.g. `Variants/Easy`.
    fn take(&mut self, parent: &str, name: &str, fallback: &str) -> String {
        let name = safe_name(name, fallback);
        let free = free_folder_name(&name, |n| {
            self.0
                .contains(&format!("{parent}/{n}").to_ascii_uppercase())
        });
        let folder = format!("{parent}/{free}");
        self.0.insert(folder.to_ascii_uppercase());
        folder
    }
}

/// A world's folder name: its own, else after its seed or number, in
/// English as all folders of an export.
fn world_name(w: &worlds::World) -> String {
    match (&w.name, w.seed) {
        (Some(name), _) => name.clone(),
        (None, Some(seed)) => format!("Seed {seed}"),
        (None, None) => format!("World {}", w.id),
    }
}

/// Whether two variants have the same files: by their fingerprints from
/// the index, else by the files of their roots apart from what the game
/// writes.
fn same_files(
    a: &Variant,
    b: &Variant,
    a_dir: &Path,
    b_dir: &Path,
    a_game: &Game,
    b_game: &Game,
) -> Result<bool> {
    if let (Some(x), Some(y)) = (&a.fingerprint, &b.fingerprint) {
        return Ok(x.sha256 == y.sha256);
    }
    Ok(root_hash(a_dir, a_game)? == root_hash(b_dir, b_game)?)
}

/// One SHA-256 over the files below `dir` but saves and settings, as a
/// fingerprint's.
fn root_hash(dir: &Path, game: &Game) -> Result<String> {
    let mut files = Vec::new();
    for (rel, src, _) in walk(dir)? {
        if !game.is_state_file(&rel) {
            files.push((rel, crate::detect::sha256_hex(&fs::read(src)?)));
        }
    }
    Ok(fingerprint_sha256(&files))
}

/// What exporting `profile_id` copies, and its manifest without the files.
fn plan(paths: &AppPaths, db: &Db, profile_id: &str, app_version: &str) -> Result<Plan> {
    let (profile, layers) = profiles::get(db, profile_id)?;
    let game = saves::profile_game(&profile.game_id, &layers)?;
    let kind = match profile.mod_id {
        Some(_) => ExportKind::Mod,
        None => ExportKind::Game,
    };
    let mut items: Vec<Item> = main_folder(&profile, &layers)?.into_items().collect();
    let mut saves = count_saves(game, &items);
    let mut subfolders = Subfolders::default();

    let variant = profile.active_variant.as_ref().map(|v| v.id.clone());
    let mut variant_folders = Vec::new();
    if let (Some(mod_id), Some(active)) = (&profile.mod_id, &profile.active_variant) {
        let active_files = paths.mod_files(mod_id, Some(&active.id));
        for v in variants::definition(db, profile_id)? {
            if v.id == active.id {
                continue;
            }
            let files = paths.mod_files(mod_id, Some(&v.id));
            let v_game = variants::variant_game(db, profile_id, &v.id)?;
            let own_files = !same_files(active, &v, &active_files, &files, game, v_game)?;
            let mut drive = Drive::default();
            drive.layer(&files, Origin::Mod, |_| true)?;
            drive.overlay(&variants::dir(paths, profile_id).join(&v.id))?;
            let folder = subfolders.take(VARIANTS, &v.name, &v.id);
            let these: Vec<Item> = drive
                .into_items()
                .filter(|i| own_files || saves::is_save(v_game, &i.rel))
                .collect();
            saves += count_saves(v_game, &these);
            items.extend(these.into_iter().map(|i| i.in_folder(&folder)));
            variant_folders.push(VariantFolder {
                id: v.id.clone(),
                name: v.name.clone(),
                folder,
                own_files,
            });
        }
    }

    let mut world = None;
    let mut world_entries = Vec::new();
    if let Some(list) = worlds::list(paths, db, profile_id)? {
        let def = &list.definition;
        // The world played: its generated files are in `state/`.
        for item in &mut items {
            if item.origin == Origin::State && def.holds(&item.rel) {
                item.origin = Origin::World;
            }
        }
        for w in list.worlds {
            let folder = match w.active {
                true => {
                    world = Some(w.id);
                    None
                }
                false => {
                    let folder = subfolders.take(WORLDS, &world_name(&w), &w.id.to_string());
                    let dir = worlds::dir(paths, profile_id).join(w.id.to_string());
                    let these: Vec<Item> = walk(&dir)?
                        .into_iter()
                        .map(|(rel, src, size)| Item {
                            origin: match def.holds(&rel) {
                                true => Origin::World,
                                false => Origin::State,
                            },
                            src,
                            rel,
                            size,
                        })
                        .collect();
                    saves += count_saves(game, &these);
                    items.extend(these.into_iter().map(|i| i.in_folder(&folder)));
                    Some(folder)
                }
            };
            world_entries.push(WorldEntry {
                id: w.id,
                name: w.name,
                seed: w.seed,
                options: w.options,
                created_at: w.created_at,
                last_played_at: w.last_played_at,
                favourite: w.favourite,
                folder,
            });
        }
    }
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
        variant,
        variants: variant_folders,
        world,
        worlds: world_entries,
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
        variants: plan.manifest.variants.len() as u32,
        worlds: plan
            .manifest
            .worlds
            .iter()
            .filter(|w| w.folder.is_some())
            .count() as u32,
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
