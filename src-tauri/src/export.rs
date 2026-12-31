//! Exports a mod or game into a folder that plays without BloogBase, with
//! what the player made: saves, settings and high scores (PLAN.md §9.5,
//! `plans/export.md`). The main folder is what DOS sees as drive C:, the
//! mod's files with the profile's `state/` over them, deletion markers
//! applied. A manifest (`bloogbase-export.json`) lets BloogBase import the
//! folder again; the import goes by the manifest alone, not by folder names.
//! `BLOOGBASE.txt` next to it tells a person what it is and how to start it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use specta::Type;
use walkdir::WalkDir;

use crate::catalog::{Game, glob_match};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::library::now;
use crate::mod_index::{Variant, fingerprint_sha256};
use crate::overlay_view;
use crate::paths::{AppPaths, free_folder_name, safe_name};
use crate::profiles::{self, Layers, Profile};
use crate::recipe::{Recipe, VersionRecipes};
use crate::{backups, captures, saves, variants, worlds};

/// The manifest in an export's main folder.
pub const MANIFEST: &str = "bloogbase-export.json";
/// The manifest's format; an import refuses newer ones.
pub const FORMAT: u32 = 1;
/// Appended to the folder's name while it's written.
const PART: &str = ".part";
/// Where the variants and worlds not played go, each in a folder.
const VARIANTS: &str = "Variants";
const WORLDS: &str = "Worlds";
const SCREENSHOTS: &str = "Screenshots";
const VIDEOS: &str = "Videos";
const BACKUPS: &str = "Backups";
/// The mod's original download as BloogBase keeps it; spaced, so it hardly
/// meets a mod's own folder (some ship a `SOURCE`).
const ARCHIVE: &str = "Original download";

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
    Screenshot,
    Video,
    /// A backup's archive.
    Backup,
    /// The mod's original download, or a further archive of it (§9.7).
    Archive,
}

/// What the player may leave out of an export.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    /// The game's files under a mod's, so the folder plays as it is.
    pub with_game: bool,
    /// The files of the mod a mod is played over under its own.
    pub with_base_mod: bool,
    /// Screenshots and videos.
    pub captures: bool,
    /// The backups the player made.
    pub backups: bool,
    /// The backups BloogBase made on its own, e.g. before each start.
    pub auto_backups: bool,
    /// The mod's original download, so it imports again exactly and offline.
    pub archive: bool,
    /// One ZIP file with the same layout instead of a folder.
    pub zip: bool,
    /// A DOSBox config that starts it with its settings, without BloogBase.
    pub dosbox_conf: bool,
}

impl ExportOptions {
    const ALL: ExportOptions = ExportOptions {
        with_game: true,
        with_base_mod: true,
        captures: true,
        backups: true,
        auto_backups: true,
        archive: true,
        zip: false,
        dosbox_conf: true,
    };
}

/// What an export is made of, each part with its own size in the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// The mod or game, saves and settings, variants and worlds.
    Main,
    Game,
    BaseMod,
    Captures,
    Backups,
    AutoBackups,
    Archive,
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
    /// The mod a mod is played over, whose files are in the main folder
    /// if they have the origin `baseMod`.
    #[serde(default)]
    pub base_mod: Option<BaseModRef>,
    /// The DOSBox settings the player changed for it
    /// (`config/override.conf`).
    pub dosbox_override: Option<String>,
    /// The custom patches of the game's copy.
    pub custom_patches: Option<String>,
    /// The player's notes on the game or mod.
    #[serde(default)]
    pub note: Option<String>,
    /// Keen 1-3 fired with Space (a setting of all games).
    pub one_button_firing: bool,
    /// The DOSBox config in the main folder that starts it, if one was
    /// asked for; not in `files`.
    #[serde(default)]
    pub dosbox_conf: Option<String>,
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
    /// The backups, each with what it was made of.
    #[serde(default)]
    pub backups: Vec<BackupEntry>,
    /// Every file but the manifest and `BLOOGBASE.txt`.
    pub files: Vec<FileEntry>,
}

/// The mod another one is played over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseModRef {
    pub id: String,
    pub name: String,
    pub index_id: Option<String>,
}

/// A backup's archive in the export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    /// `/`-separated, from the main folder.
    pub path: String,
    pub created_at: u32,
    pub label: Option<String>,
    /// Why BloogBase made it, for one it made on its own
    /// (`backups::Reason`'s key).
    pub reason: Option<String>,
    pub auto: bool,
    pub variant: Option<String>,
    pub world: Option<u32>,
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
    /// The folder it goes to in the destination given; `None` without one
    /// or when it's gone (one remembered from the last export, on a drive
    /// since pulled), as `zip` and `free`.
    pub folder: Option<String>,
    /// The ZIP file it goes to there instead, as one.
    pub zip: Option<String>,
    /// Bytes free there; `None` without a destination or where that can't
    /// be told.
    pub free: Option<f64>,
    /// Saves, those of the variants and worlds not played included.
    pub saves: u32,
    /// Variants and worlds not played, each in a folder.
    pub variants: u32,
    pub worlds: u32,
    /// The game's copy may go along: the mod needs one and has one.
    pub can_include_game: bool,
    /// The name of the mod it's played over, which may go along.
    pub base_mod: Option<String>,
    pub screenshots: u32,
    pub videos: u32,
    pub backups: u32,
    pub auto_backups: u32,
    /// Files of the mod's original download BloogBase keeps.
    pub archives: u32,
    pub sizes: ExportSizes,
}

/// Bytes of each part of an export; floats, as JavaScript numbers can't
/// hold every u64.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportSizes {
    /// What always goes along.
    pub main: f64,
    pub game: f64,
    pub base_mod: f64,
    pub captures: f64,
    pub backups: f64,
    pub auto_backups: f64,
    pub archive: f64,
}

/// A file to copy into the export.
#[derive(Debug, Clone)]
struct Item {
    src: PathBuf,
    /// `/`-separated, from the main folder.
    rel: String,
    origin: Origin,
    size: u64,
    part: Part,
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
    /// The export's folder or ZIP name, before a number makes it free.
    folder: String,
    /// `BLOOGBASE.txt`; none where the game or mod has a file of that name.
    info: Option<String>,
    /// The DOSBox config's text, named as the manifest has it.
    dosbox_conf: Option<String>,
    saves: u32,
    can_include_game: bool,
    counts: Counts,
}

/// What the parts the player may leave out hold.
#[derive(Default)]
struct Counts {
    screenshots: u32,
    videos: u32,
    backups: u32,
    auto_backups: u32,
    archives: u32,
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
    fn layer(
        &mut self,
        root: &Path,
        origin: Origin,
        part: Part,
        keep: impl Fn(&str) -> bool,
    ) -> Result<()> {
        for (rel, src, size) in walk(root)? {
            if keep(&rel) {
                self.files.insert(
                    rel.to_ascii_uppercase(),
                    Item {
                        src,
                        rel,
                        origin,
                        size,
                        part,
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
                        part: Part::Main,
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
/// `state/` over them. A mod's go over those of the mod it's played over,
/// but not that one's saves (as `compose` does), and those over the
/// game's, as far as `options` take them.
fn main_folder(
    profile: &Profile,
    layers: &Layers,
    game: &Game,
    options: &ExportOptions,
) -> Result<Drive> {
    let mut drive = Drive::default();
    match &layers.mod_layer {
        Some(m) => {
            if let Some(lower) = layers.lower.as_deref().filter(|_| options.with_game) {
                drive.layer(lower, Origin::Game, Part::Game, |_| true)?;
            }
            if let Some(below) = m.base.as_deref().filter(|_| options.with_base_mod) {
                drive.layer(below, Origin::BaseMod, Part::BaseMod, |rel| {
                    !game.saves.iter().any(|p| glob_match(p, rel))
                })?;
            }
            drive.layer(&m.files, Origin::Mod, Part::Main, |_| true)?;
        }
        None => {
            let base = layers
                .lower
                .as_deref()
                .ok_or_else(|| Error::NotFound(format!("files of {}", profile.id)))?;
            drive.layer(base, Origin::Game, Part::Main, |_| true)?;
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
                let json = |name: &str| r.get::<_, Option<String>>(name);
                Ok(ModDetails {
                    id: r.get("id")?,
                    index_id: r.get("index_id")?,
                    source: r.get("source")?,
                    source_url: r.get("source_url")?,
                    archive_sha256: r.get("archive_sha256")?,
                    keenwiki_url: r.get("keenwiki_url")?,
                    authors: serde_json::from_str(&r.get::<_, String>("authors")?)
                        .unwrap_or_default(),
                    author_links: json("author_links")?
                        .and_then(|j| serde_json::from_str(&j).ok())
                        .unwrap_or_default(),
                    version: r.get("version")?,
                    description: r.get("description")?,
                    released: r.get("released")?,
                    homepage: r.get("homepage")?,
                    pckf: r.get("pckf")?,
                    keenmodding: r.get("keenmodding")?,
                    status: r.get("status")?,
                    recipe: serde_json::from_str(&r.get::<_, String>("recipe_json")?)
                        .unwrap_or(Recipe::Episode),
                    version_recipes: json("version_recipes_json")?
                        .and_then(|j| serde_json::from_str(&j).ok())
                        .unwrap_or_default(),
                    standalone: r.get("standalone")?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("mod {mod_id}")))
}

/// The mod `mod_id` is played over, if any.
fn base_mod_of(db: &Db, mod_id: &str) -> Result<Option<BaseModRef>> {
    Ok(db
        .conn()
        .query_row(
            "SELECT b.id, b.name, b.index_id FROM mods m JOIN mods b ON b.id = m.extends
             WHERE m.id = ?1",
            [mod_id],
            |r| {
                Ok(BaseModRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    index_id: r.get(2)?,
                })
            },
        )
        .optional()?)
}

/// A backup's file name: its date, and its label or why BloogBase made it,
/// in English as all names of an export.
fn backup_file_name(b: &backups::Backup) -> String {
    let date = crate::mods::date_of(u64::from(b.created_at) / 86_400);
    let what = match (&b.label, b.reason) {
        (Some(label), _) => label.clone(),
        (None, Some(reason)) => reason_text(reason).to_string(),
        (None, None) => "Backup".to_string(),
    };
    format!("{}.zip", safe_name(&format!("{date} {what}"), &date))
}

fn reason_text(reason: backups::Reason) -> &'static str {
    use backups::Reason::*;
    match reason {
        BeforeLaunch => "Before playing",
        BeforeOverwrite => "Before a save was overwritten",
        BeforeRestore => "Before restoring",
        BeforeDelete => "Before deleting a save",
        ModRemoved => "Mod removed",
        GameRemoved => "Game removed",
        LauncherReset => "Launcher reset",
        BeforeWorlds => "Before worlds",
        WorldDeleted => "World deleted",
    }
}

/// `file`, or "name (2).ext" and so on, whichever isn't in `taken` (upper
/// case); takes it.
fn free_file_name(file: &str, taken: &mut BTreeSet<String>) -> String {
    let (stem, ext) = match file.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, format!(".{ext}")),
        _ => (file, String::new()),
    };
    let free = std::iter::once(file.to_string())
        .chain((2..).map(|n| format!("{stem} ({n}){ext}")))
        .find(|n| !taken.contains(&n.to_ascii_uppercase()))
        .expect("a free name");
    taken.insert(free.to_ascii_uppercase());
    free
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
fn plan(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    options: &ExportOptions,
    app_version: &str,
) -> Result<Plan> {
    let (profile, layers) = profiles::get(db, profile_id)?;
    let game = saves::profile_game(&profile.game_id, &layers)?;
    let kind = match profile.mod_id {
        Some(_) => ExportKind::Mod,
        None => ExportKind::Game,
    };
    let can_include_game = profile.mod_id.is_some() && layers.lower.is_some();
    let items: Vec<Item> = main_folder(&profile, &layers, game, options)?
        .into_items()
        .collect();
    let mut g = Gathered {
        saves: count_saves(game, &items),
        items,
        subfolders: Subfolders::default(),
        counts: Counts::default(),
    };
    let (variant_folders, variant_commands) = g.variants(paths, db, &profile, game)?;
    let (world, world_entries) = g.worlds(paths, db, profile_id, game)?;
    if let Some(mod_id) = profile.mod_id.as_deref().filter(|_| options.archive) {
        g.archive(paths, mod_id)?;
    }
    if options.captures {
        g.captures(paths, profile_id)?;
    }
    let backup_entries = g.backups(db, profile_id, options, &variant_folders, &world_entries)?;
    let Gathered {
        items,
        saves,
        counts,
        ..
    } = g;

    let mod_details = match &profile.mod_id {
        Some(id) => Some(mod_details(db, id)?),
        None => None,
    };
    let base_mod = match profile.mod_id.as_deref().map(|id| base_mod_of(db, id)) {
        Some(found) => found?,
        None => None,
    };
    let custom_patches = match &profile.install_id {
        Some(id) => crate::custom_patches::text(db, id)?,
        None => None,
    };
    let recipe = layers.mod_layer.as_ref().map(|m| &m.recipe);
    let dosbox_conf = match options.dosbox_conf {
        true => {
            let command = info::start_command(game, profile.version_id.as_deref(), recipe, &items);
            let text = crate::dosconf::export_conf(
                paths,
                db,
                profile_id,
                game.engine,
                &layers,
                &profile.label,
                &start_lines(&command, &items)?,
            )?;
            let name = match info::at_root(&items, info::DOSBOX_CONF) {
                Some(_) => info::DOSBOX_CONF_BESIDE,
                None => info::DOSBOX_CONF,
            };
            Some((name, text))
        }
        false => None,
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
        base_mod,
        dosbox_override: dosbox_override(paths, profile_id)?,
        custom_patches,
        note: Some(crate::notes::get(db, profile_id)?).filter(|n| !n.is_empty()),
        one_button_firing: crate::firing::enabled(db)?,
        dosbox_conf: dosbox_conf.as_ref().map(|(name, _)| name.to_string()),
        variant: profile.active_variant.as_ref().map(|v| v.id.clone()),
        variants: variant_folders,
        world,
        worlds: world_entries,
        backups: backup_entries,
        files: Vec::new(),
    };
    let has_info_file = items.iter().any(|i| i.rel.eq_ignore_ascii_case(info::INFO));
    let info = (!has_info_file).then(|| {
        info::Info {
            manifest: &manifest,
            game,
            recipe,
            items: &items,
            saves,
            variants: manifest
                .variants
                .iter()
                .map(|folder| info::VariantStart {
                    folder,
                    command: variant_commands.get(&folder.id).cloned().flatten(),
                })
                .collect(),
        }
        .text()
    });
    // Copies of the same game would otherwise only differ by a number.
    let folder = crate::library::copy_name(db, &profile, &manifest.name)?;
    Ok(Plan {
        items,
        manifest,
        folder,
        info,
        dosbox_conf: dosbox_conf.map(|(_, text)| text),
        saves,
        can_include_game,
        counts,
    })
}

/// What the exported DOSBox config runs once it's on drive C:: `command`
/// as [`launcher::run_line`](crate::launcher::run_line) has it, so a batch
/// file returns and DOSBox quits after it. DOS can't start a batch file
/// with a space in its name, so its lines go in instead.
fn start_lines(command: &str, items: &[Item]) -> Result<Vec<String>> {
    let batch = (command.contains(' ') && crate::launcher::is_batch(command))
        .then(|| info::at_root(items, command))
        .flatten();
    Ok(match batch {
        Some(item) => String::from_utf8_lossy(&fs::read(&item.src)?)
            .lines()
            .map(|l| l.trim_end().to_string())
            .filter(|l| !l.is_empty())
            .collect(),
        None => vec![crate::launcher::run_line(command)],
    })
}

/// Variant id → the command its own files start with, where it has one.
type VariantCommands = BTreeMap<String, Option<String>>;

/// What [`plan`] has gathered so far: the files, how many saves they hold,
/// the subfolders named and what goes along.
struct Gathered {
    items: Vec<Item>,
    saves: u32,
    subfolders: Subfolders,
    counts: Counts,
}

impl Gathered {
    /// The variants not played, each in its folder: all of its files where
    /// they differ from the one played, else only its saves. Their folders,
    /// and the command each one's own files start with, where it has its
    /// own.
    fn variants(
        &mut self,
        paths: &AppPaths,
        db: &Db,
        profile: &Profile,
        game: &'static Game,
    ) -> Result<(Vec<VariantFolder>, VariantCommands)> {
        let mut variant_folders = Vec::new();
        let mut variant_commands = BTreeMap::new();
        let (Some(mod_id), Some(active)) = (&profile.mod_id, &profile.active_variant) else {
            return Ok((variant_folders, variant_commands));
        };
        let profile_id = profile.id.as_str();
        let active_files = paths.mod_files(mod_id, Some(&active.id));
        for v in variants::definition(db, profile_id)? {
            if v.id == active.id {
                continue;
            }
            let files = paths.mod_files(mod_id, Some(&v.id));
            let v_game = variants::variant_game(db, profile_id, &v.id)?;
            let own_files = !same_files(active, &v, &active_files, &files, game, v_game)?;
            let mut drive = Drive::default();
            drive.layer(&files, Origin::Mod, Part::Main, |_| true)?;
            drive.overlay(&variants::dir(paths, profile_id).join(&v.id))?;
            let folder = self.subfolders.take(VARIANTS, &v.name, &v.id);
            let these: Vec<Item> = drive
                .into_items()
                .filter(|i| own_files || saves::is_save(v_game, &i.rel))
                .collect();
            self.saves += count_saves(v_game, &these);
            self.items
                .extend(these.into_iter().map(|i| i.in_folder(&folder)));
            if own_files {
                variant_commands.insert(v.id.clone(), v.recipe.as_ref().and_then(Recipe::command));
            }
            variant_folders.push(VariantFolder {
                id: v.id.clone(),
                name: v.name.clone(),
                folder,
                own_files,
            });
        }
        Ok((variant_folders, variant_commands))
    }

    /// The worlds: the one played is in `state/`, the others each in its
    /// folder. Which one is played, and all of them.
    fn worlds(
        &mut self,
        paths: &AppPaths,
        db: &Db,
        profile_id: &str,
        game: &Game,
    ) -> Result<(Option<u32>, Vec<WorldEntry>)> {
        let mut world = None;
        let mut world_entries = Vec::new();
        let Some(list) = worlds::list(paths, db, profile_id)? else {
            return Ok((world, world_entries));
        };
        let def = &list.definition;
        // The world played: its generated files are in `state/`.
        for item in &mut self.items {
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
                    let folder = self
                        .subfolders
                        .take(WORLDS, &world_name(&w), &w.id.to_string());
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
                            part: Part::Main,
                        })
                        .collect();
                    self.saves += count_saves(game, &these);
                    self.items
                        .extend(these.into_iter().map(|i| i.in_folder(&folder)));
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
        Ok((world, world_entries))
    }

    /// The mod's original download, in a folder named so no folder of the
    /// main one has the name.
    fn archive(&mut self, paths: &AppPaths, mod_id: &str) -> Result<()> {
        let roots: BTreeSet<String> = self
            .items
            .iter()
            .filter_map(|i| i.rel.split_once('/').map(|(d, _)| d.to_ascii_uppercase()))
            .collect();
        let folder = free_folder_name(ARCHIVE, |n| roots.contains(&n.to_ascii_uppercase()));
        for (rel, src, size) in walk(&paths.mods.join(mod_id).join("source"))? {
            self.counts.archives += 1;
            self.items.push(Item {
                src,
                rel: format!("{folder}/{rel}"),
                origin: Origin::Archive,
                size,
                part: Part::Archive,
            });
        }
        Ok(())
    }

    /// Screenshots and videos.
    fn captures(&mut self, paths: &AppPaths, profile_id: &str) -> Result<()> {
        let screenshots = captures::screenshots(paths, profile_id)?;
        let videos = captures::videos(paths, profile_id)?;
        self.counts.screenshots = screenshots.len() as u32;
        self.counts.videos = videos.len() as u32;
        let shots = screenshots.into_iter().map(|s| (s.path, s.file, s.size));
        let shots = shots.map(|c| (c, SCREENSHOTS, Origin::Screenshot));
        let films = videos.into_iter().map(|v| (v.path, v.file, v.size));
        let films = films.map(|c| (c, VIDEOS, Origin::Video));
        for ((path, file, size), folder, origin) in shots.chain(films) {
            self.items.push(Item {
                src: PathBuf::from(path),
                rel: format!("{folder}/{file}"),
                origin,
                size: size.into(),
                part: Part::Captures,
            });
        }
        Ok(())
    }

    /// The player's backups and the automatic ones, as `options` asks,
    /// each in the folder of its variant or world, if that has one.
    fn backups(
        &mut self,
        db: &Db,
        profile_id: &str,
        options: &ExportOptions,
        variant_folders: &[VariantFolder],
        world_entries: &[WorldEntry],
    ) -> Result<Vec<BackupEntry>> {
        let mut backup_entries = Vec::new();
        if !(options.backups || options.auto_backups) {
            return Ok(backup_entries);
        }
        let mut names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for b in backups::list(db, profile_id)? {
            if !(if b.auto {
                options.auto_backups
            } else {
                options.backups
            }) {
                continue;
            }
            let in_variant = b.variant.as_ref().and_then(|id| {
                variant_folders
                    .iter()
                    .find(|v| &v.id == id)
                    .map(|v| v.folder.clone())
            });
            let in_world = b.world.and_then(|id| {
                world_entries
                    .iter()
                    .find(|w| w.id == id)
                    .and_then(|w| w.folder.clone())
            });
            let folder = match in_variant.or(in_world) {
                Some(f) => format!("{f}/{BACKUPS}"),
                None => BACKUPS.to_string(),
            };
            let taken = names.entry(folder.clone()).or_default();
            let file = free_file_name(&backup_file_name(&b), taken);
            let src = backups::archive(db, b.id)?;
            let size = fs::metadata(&src)?.len();
            let path = format!("{folder}/{file}");
            match b.auto {
                true => self.counts.auto_backups += 1,
                false => self.counts.backups += 1,
            }
            self.items.push(Item {
                src,
                rel: path.clone(),
                origin: Origin::Backup,
                size,
                part: if b.auto {
                    Part::AutoBackups
                } else {
                    Part::Backups
                },
            });
            backup_entries.push(BackupEntry {
                path,
                created_at: b.created_at,
                label: b.label,
                reason: b.reason.map(|r| r.key().to_string()),
                auto: b.auto,
                variant: b.variant,
                world: b.world,
            });
        }
        Ok(backup_entries)
    }
}

/// The profile's own DOSBox settings, unless empty.
fn dosbox_override(paths: &AppPaths, profile_id: &str) -> Result<Option<String>> {
    match fs::read_to_string(paths.profile(profile_id).override_conf) {
        Ok(text) if !text.trim().is_empty() => Ok(Some(text)),
        Ok(_) => Ok(None),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// The export's folder in `dest`: `name` (the plan's `folder`), numbered
/// when taken.
fn folder_in(dest: &Path, name: &str) -> PathBuf {
    let name = safe_name(name, "Export");
    dest.join(free_folder_name(&name, |n| {
        dest.join(n).exists() || dest.join(format!("{n}{PART}")).exists()
    }))
}

/// The export's ZIP file in `dest`: `name`, numbered when taken.
fn zip_in(dest: &Path, name: &str) -> PathBuf {
    let name = safe_name(name, "Export");
    let free = free_folder_name(&name, |n| {
        dest.join(format!("{n}.zip")).exists() || dest.join(format!("{n}.zip{PART}")).exists()
    });
    dest.join(format!("{free}.zip"))
}

/// What exporting `profile_id` to `dest` would write, with every part the
/// player may leave out.
pub fn preview(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    dest: Option<&Path>,
) -> Result<ExportPreview> {
    let plan = plan(paths, db, profile_id, &ExportOptions::ALL, "")?;
    let name = safe_name(&plan.folder, "Export");
    let dest = dest.filter(|d| d.is_dir());
    let mut sizes = ExportSizes::default();
    for item in &plan.items {
        let size = item.size as f64;
        match item.part {
            Part::Main => sizes.main += size,
            Part::Game => sizes.game += size,
            Part::BaseMod => sizes.base_mod += size,
            Part::Captures => sizes.captures += size,
            Part::Backups => sizes.backups += size,
            Part::AutoBackups => sizes.auto_backups += size,
            Part::Archive => sizes.archive += size,
        }
    }
    let m = &plan.manifest;
    Ok(ExportPreview {
        kind: m.kind,
        folder: dest.map(|d| folder_in(d, &name).display().to_string()),
        zip: dest.map(|d| zip_in(d, &name).display().to_string()),
        free: dest.and_then(crate::storage::free_space).map(|f| f as f64),
        saves: plan.saves,
        variants: m.variants.len() as u32,
        worlds: m.worlds.iter().filter(|w| w.folder.is_some()).count() as u32,
        can_include_game: plan.can_include_game,
        base_mod: m.base_mod.as_ref().map(|b| b.name.clone()),
        screenshots: plan.counts.screenshots,
        videos: plan.counts.videos,
        backups: plan.counts.backups,
        auto_backups: plan.counts.auto_backups,
        archives: plan.counts.archives,
        sizes,
        name,
    })
}

/// Exports `profile_id` into a new folder in `dest`, named after it, or a
/// ZIP file as `options` say, and returns that folder or file. `progress` hears bytes written and to write. Not
/// while the game runs: the caller holds the profile.
pub fn export(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    dest: &Path,
    options: &ExportOptions,
    app_version: &str,
    mut progress: impl FnMut(u64, u64),
) -> Result<PathBuf> {
    let plan = plan(paths, db, profile_id, options, app_version)?;
    let total: u64 = plan.items.iter().map(|i| i.size).sum();
    if let Some(free) = crate::storage::free_space(dest)
        && free < total
    {
        return Err(Error::NotEnoughSpace {
            needed: total,
            free,
        });
    }
    let target = match options.zip {
        true => write_zip_export(&plan, dest, total, &mut progress)?,
        false => write_export(&plan, dest, total, &mut progress)?,
    };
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
    let target = folder_in(dest, &plan.folder);
    let part = PathBuf::from(format!("{}{PART}", target.display()));
    let written = write(plan, &part, total, progress).and_then(|()| {
        // Another export may have taken the name meanwhile.
        let target = match target.exists() {
            true => dest.join(free_folder_name(&safe_name(&plan.folder, "Export"), |n| {
                dest.join(n).exists()
            })),
            false => target,
        };
        crate::fs_retry::rename(&part, &target)?;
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
    if let Some(info) = &plan.info {
        fs::write(dir.join(info::INFO), info)?;
    }
    if let (Some(name), Some(text)) = (&manifest.dosbox_conf, &plan.dosbox_conf) {
        fs::write(dir.join(name), text)?;
    }
    Ok(())
}

/// Writes `plan` into a new ZIP file in `dest`, laid out as the folder:
/// `<name>.zip.part` first, renamed when complete, removed when anything
/// fails.
fn write_zip_export(
    plan: &Plan,
    dest: &Path,
    total: u64,
    progress: &mut impl FnMut(u64, u64),
) -> Result<PathBuf> {
    fs::create_dir_all(dest)?;
    let target = zip_in(dest, &plan.folder);
    let part = PathBuf::from(format!("{}{PART}", target.display()));
    let written = zip_into(plan, &part, total, progress).and_then(|()| {
        // Another export may have taken the name meanwhile.
        let target = match target.exists() {
            true => zip_in(dest, &plan.folder),
            false => target,
        };
        crate::fs_retry::rename(&part, &target)?;
        Ok(target)
    });
    if written.is_err()
        && let Err(err) = fs::remove_file(&part)
        && err.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!("could not remove {}: {err}", part.display());
    }
    written
}

fn zip_into(
    plan: &Plan,
    file: &Path,
    total: u64,
    progress: &mut impl FnMut(u64, u64),
) -> Result<()> {
    let mut zip = zip::ZipWriter::new(io::BufWriter::new(File::create_new(file)?));
    let mut manifest = plan.manifest.clone();
    let mut done = 0;
    progress(done, total);
    let mut buf = vec![0; 64 * 1024];
    for item in &plan.items {
        let mut from = File::open(&item.src)?;
        let modified = from.metadata()?.modified().ok();
        zip.start_file(item.rel.as_str(), zip_options(&item.rel, modified)?)?;
        let mut hasher = Sha256::new();
        loop {
            let n = from.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            zip.write_all(&buf[..n])?;
        }
        done += item.size;
        progress(done, total);
        manifest.files.push(FileEntry {
            path: item.rel.clone(),
            origin: item.origin,
            size: item.size,
            sha256: crate::detect::hex(&hasher.finalize()),
        });
    }
    let json = serde_json::to_vec_pretty(&manifest).expect("manifest serializes");
    let now = Some(std::time::SystemTime::now());
    zip.start_file(MANIFEST, zip_options(MANIFEST, now)?)?;
    zip.write_all(&json)?;
    if let Some(info) = &plan.info {
        zip.start_file(info::INFO, zip_options(info::INFO, now)?)?;
        zip.write_all(info.as_bytes())?;
    }
    if let (Some(name), Some(text)) = (&manifest.dosbox_conf, &plan.dosbox_conf) {
        zip.start_file(name.as_str(), zip_options(name, now)?)?;
        zip.write_all(text.as_bytes())?;
    }
    zip.finish()?.flush()?;
    Ok(())
}

/// How a file goes into an export's ZIP: packed unless it is already, with
/// its time, which saves show: Info-ZIP's extended timestamp (UTC, read
/// back exactly) and the DOS time every entry has, taken as UTC as
/// `Source` reads it.
fn zip_options(
    rel: &str,
    modified: Option<std::time::SystemTime>,
) -> Result<zip::write::FullFileOptions<'static, 'static>> {
    let packed = ["zip", "png", "jpg", "avi", "mp4", "mkv", "webm", "gif"];
    let method = match rel.rsplit_once('.') {
        Some((_, ext)) if packed.iter().any(|p| ext.eq_ignore_ascii_case(p)) => {
            zip::CompressionMethod::Stored
        }
        _ => zip::CompressionMethod::Deflated,
    };
    let mut options = zip::write::FullFileOptions::default()
        .compression_method(method)
        .large_file(false);
    let secs = modified
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    if let Some(secs) = secs.filter(|s| *s <= u64::from(u32::MAX)) {
        let date = crate::mods::date_of(secs / 86_400);
        let ymd: Vec<u16> = date.split('-').filter_map(|p| p.parse().ok()).collect();
        let time = secs % 86_400;
        if let [y, m, d] = ymd[..]
            && let Ok(dos) = zip::DateTime::from_date_and_time(
                y,
                m as u8,
                d as u8,
                (time / 3600) as u8,
                (time / 60 % 60) as u8,
                (time % 60) as u8,
            )
        {
            options = options.last_modified_time(dos);
        }
        let mut extended = vec![1u8];
        extended.extend_from_slice(&(secs as u32).to_le_bytes());
        options.add_extra_field(0x5455, extended, false)?;
    }
    Ok(options)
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

/// Whether a path from a manifest stays inside the export's folder:
/// relative, `/`-separated, without `..` or a drive.
fn inside(path: &str) -> bool {
    !path.is_empty()
        && !path.contains(['\\', ':'])
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Reads an export's manifest; `None` for a file that isn't one.
fn read_manifest_file(path: &Path) -> Result<Option<Manifest>> {
    let data = match fs::read(path) {
        Ok(d) => d,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    match serde_json::from_slice::<Manifest>(&data) {
        Ok(m) if m.format <= FORMAT => {
            // A folder from anywhere: its paths must stay inside it.
            let paths = m.files.iter().map(|f| f.path.as_str());
            let folders = m.variants.iter().map(|v| v.folder.as_str());
            let worlds = m.worlds.iter().filter_map(|w| w.folder.as_deref());
            let backups = m.backups.iter().map(|b| b.path.as_str());
            match paths
                .chain(folders)
                .chain(worlds)
                .chain(backups)
                .find(|p| !inside(p))
            {
                Some(bad) => Err(Error::UnexpectedContent(format!(
                    "a path outside the export: {bad}"
                ))),
                None => Ok(Some(m)),
            }
        }
        Ok(m) => Err(Error::UnsupportedDownload(format!(
            "export format {} of BloogBase {}",
            m.format, m.app_version
        ))),
        Err(e) => {
            tracing::warn!("unreadable {}: {e}", path.display());
            Ok(None)
        }
    }
}

mod import;
mod info;
pub use import::*;

#[cfg(test)]
mod tests;
