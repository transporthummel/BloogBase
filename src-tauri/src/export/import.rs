//! Brings an export (see the module above) back in: the game if the
//! library has no copy, the mod, and into its profile the saves of every
//! variant and world, screenshots and videos, backups and DOSBox settings.
//! The manifest alone says what is what. Files the player saved in the
//! folder after the export count as long as they look like the game's.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;

use super::info::INFO;
use super::{ExportKind, MANIFEST, Manifest, Origin, read_manifest_file, walk};
use crate::backups::{self, Contents, Reason};
use crate::catalog::{self, Game};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::library::{self, Install, InstallSource};
use crate::mods::{self, InstallModRequest, KeenwikiOrigin, Mod};
use crate::overlay_view;
use crate::paths::{AppPaths, free_file};
use crate::profiles;
use crate::{saves, variants, worlds};

/// What the import dialog shows of an export.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportSummary {
    pub kind: ExportKind,
    pub name: String,
    pub game_id: String,
    pub version_id: Option<String>,
    /// The BloogBase that wrote it.
    pub app_version: String,
    /// Unix epoch seconds.
    pub exported_at: u32,
    pub index_id: Option<String>,
    /// Saves, those of the variants and worlds in their folders included.
    pub saves: u32,
    pub variants: u32,
    pub worlds: u32,
    pub captures: u32,
    pub backups: u32,
    /// The game's files are in it and the library has no copy to play on.
    pub game_to_import: bool,
    /// Some of the game's files are in it, if not all: a mod's export
    /// lacks those the mod replaces, so it plays as it is, which may leave
    /// no game to import.
    pub game_files: bool,
    /// The profile of the game or mod in the library already, whose saves
    /// the export's replace, after a backup.
    pub existing: Option<String>,
    /// The mod it's played over, which isn't installed.
    pub missing_base_mod: Option<MissingBaseMod>,
    /// No copy of the game to play on, in the library or the export: a
    /// mod waits for one, unless it plays without; a game's saves can't be
    /// imported.
    pub missing_game: bool,
    /// The versions of the game a waiting mod plays on, as catalog ids;
    /// empty when any, as for a free one to come along.
    pub requires: Vec<String>,
    /// The library's copies of the game the mod fits, the best first: of
    /// the version it was played on, then as mods go on them. None for a
    /// game, or a mod that plays without one.
    pub copies: Vec<String>,
    /// Files of the game or mod changed or gone since the export.
    pub changed: u32,
}

/// The mod an export's mod is played over, which the library lacks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MissingBaseMod {
    pub name: String,
    /// Its entry in the mod list, from which it comes along.
    pub index_id: Option<String>,
}

/// What to bring in besides the game or mod and its saves.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportOptions {
    /// The game's files, when the library has no copy. A game's export
    /// always brings them.
    pub with_game: bool,
    pub captures: bool,
    pub backups: bool,
    /// The copy of the game a mod goes on, one of the summary's `copies`;
    /// else that of the version it was played on, or the first.
    #[serde(default)]
    pub install_id: Option<String>,
}

/// The export's manifest in `dir`, if it is one.
pub fn manifest_in(dir: &Path) -> Result<Option<Manifest>> {
    if !dir.is_dir() {
        return Ok(None);
    }
    read_manifest_file(&dir.join(MANIFEST))
}

/// A ZIP an export was written to, or a folder export zipped by hand (its
/// manifest at the top or in the one folder there), unpacked into the
/// cache: the folder with the manifest. `None` for any other path. The same
/// ZIP unchanged is unpacked once; another one's folder goes.
pub fn unpack(paths: &AppPaths, zip: &Path) -> Result<Option<PathBuf>> {
    let is_zip = zip.is_file()
        && zip
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    if !is_zip {
        return Ok(None);
    }
    let source = crate::source::Source::open(zip)?;
    let files = source.files()?;
    let top = files
        .iter()
        .filter_map(|f| match f.rsplit_once('/') {
            None if f == MANIFEST => Some(String::new()),
            Some((dir, MANIFEST)) if !dir.contains('/') => Some(format!("{dir}/")),
            _ => None,
        })
        .min_by_key(String::len);
    let Some(top) = top else {
        return Ok(None);
    };
    let meta = fs::metadata(zip)?;
    let key = crate::detect::sha256_hex(
        format!(
            "{}|{}|{:?}",
            zip.display(),
            meta.len(),
            meta.modified().ok()
        )
        .as_bytes(),
    );
    let base = paths.cache.join("import");
    let name = format!("zip-{}", &key[..16]);
    let dir = base.join(&name);
    let done = base.join(format!("{name}.done"));
    if done.is_file() && dir.is_dir() {
        return Ok(Some(dir));
    }
    // One at a time: what another ZIP left goes.
    if let Ok(entries) = fs::read_dir(&base) {
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().starts_with("zip-") {
                let path = e.path();
                let _ = match path.is_dir() {
                    true => fs::remove_dir_all(&path),
                    false => fs::remove_file(&path),
                };
            }
        }
    }
    for f in &files {
        if let Some(rel) = f.strip_prefix(&top) {
            source.copy_to(f, &dir.join(rel))?;
        }
    }
    fs::write(&done, b"")?;
    Ok(Some(dir))
}

/// Removes what [`unpack`] made of a ZIP.
pub fn forget_unpacked(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
    let mut done = dir.as_os_str().to_owned();
    done.push(".done");
    let _ = fs::remove_file(PathBuf::from(done));
}

/// The folders of an export that aren't part of what DOS sees.
fn own_folders(m: &Manifest) -> Vec<String> {
    let mut out: Vec<String> = m.variants.iter().map(|v| v.folder.clone()).collect();
    out.extend(m.worlds.iter().filter_map(|w| w.folder.clone()));
    out.extend(
        m.files
            .iter()
            .filter(|f| {
                matches!(
                    f.origin,
                    Origin::Screenshot | Origin::Video | Origin::Backup | Origin::Archive
                )
            })
            .filter_map(|f| f.path.rsplit_once('/').map(|(d, _)| d.to_string())),
    );
    out.sort();
    out.dedup();
    out
}

/// The files of the mod's original download in the export, as they were
/// exported: path, file name and SHA-256. Changed ones are left out.
pub fn archives(dir: &Path, m: &Manifest) -> Vec<(PathBuf, String, String)> {
    m.files
        .iter()
        .filter(|f| f.origin == Origin::Archive)
        .filter_map(|f| {
            let src = dir.join(&f.path);
            let data = fs::read(&src).ok()?;
            let sha = crate::detect::sha256_hex(&data);
            let name = f.path.rsplit('/').next().unwrap_or(&f.path).to_string();
            sha.eq_ignore_ascii_case(&f.sha256)
                .then_some((src, name, sha))
        })
        .collect()
}

/// Gives `mod_id` the original download of the export where it keeps none,
/// and the download's SHA-256 where it knows none and that's the one.
fn restore_archives(
    paths: &AppPaths,
    db: &Db,
    mod_id: &str,
    dir: &Path,
    m: &Manifest,
) -> Result<()> {
    let found = archives(dir, m);
    let source = paths.mods.join(mod_id).join("source");
    if found.is_empty() || !walk(&source)?.is_empty() {
        return Ok(());
    }
    for (src, name, _) in &found {
        put(src, &source.join(name))?;
    }
    if let Some(sha) = m
        .mod_details
        .as_ref()
        .and_then(|d| d.archive_sha256.as_ref())
        && found.iter().any(|(_, _, s)| s.eq_ignore_ascii_case(sha))
    {
        db.conn().execute(
            "UPDATE mods SET archive_sha256 = ?2 WHERE id = ?1 AND archive_sha256 IS NULL",
            [mod_id, sha.as_str()],
        )?;
    }
    Ok(())
}

/// A file of the export the game wrote or a generator made.
struct Found {
    /// `/`-separated, from its folder.
    rel: String,
    src: PathBuf,
}

/// The files of `folder` (`""` for the main one) the game wrote or a
/// generator made: those the manifest lists as such and still there, and
/// any the player saved since that look like the game's.
fn written_in(dir: &Path, m: &Manifest, folder: &str, game: &Game) -> Result<Vec<Found>> {
    let prefix = match folder {
        "" => String::new(),
        f => format!("{f}/"),
    };
    let others: Vec<String> = own_folders(m)
        .into_iter()
        .filter(|f| f != folder)
        .map(|f| format!("{}/", f.to_ascii_uppercase()))
        .collect();
    let listed: BTreeMap<String, Origin> = m
        .files
        .iter()
        .filter_map(|f| {
            let rel = f.path.strip_prefix(&prefix)?;
            Some((rel.to_ascii_uppercase(), f.origin))
        })
        .collect();
    let mut out = Vec::new();
    for (rel, src, _) in walk(&dir.join(folder))? {
        let whole = format!("{prefix}{rel}").to_ascii_uppercase();
        if rel == MANIFEST || others.iter().any(|o| whole.starts_with(o)) {
            continue;
        }
        let written = match listed.get(&rel.to_ascii_uppercase()) {
            Some(o) => matches!(o, Origin::State | Origin::World),
            // The export's note and DOSBox config aren't the game's.
            None => {
                !rel.eq_ignore_ascii_case(INFO)
                    && m.dosbox_conf
                        .as_ref()
                        .is_none_or(|c| !(folder.is_empty() && rel.eq_ignore_ascii_case(c)))
                    && game.is_state_file(&rel)
            }
        };
        if written {
            out.push(Found { rel, src });
        }
    }
    Ok(out)
}

/// The files of the main folder with these origins, as listed.
fn listed_main(dir: &Path, m: &Manifest, origins: &[Origin]) -> Vec<(String, PathBuf, String)> {
    let own = own_folders(m);
    m.files
        .iter()
        .filter(|f| origins.contains(&f.origin))
        .filter(|f| !own.iter().any(|o| f.path.starts_with(&format!("{o}/"))))
        .map(|f| (f.path.clone(), dir.join(&f.path), f.sha256.clone()))
        .collect()
}

/// How many of the game's or mod's files are changed or gone.
fn changed(dir: &Path, m: &Manifest) -> u32 {
    listed_main(dir, m, &[Origin::Game, Origin::Mod, Origin::BaseMod])
        .iter()
        .filter(|(_, src, sha)| {
            fs::read(src).map_or(true, |d| {
                !crate::detect::sha256_hex(&d).eq_ignore_ascii_case(sha)
            })
        })
        .count() as u32
}

/// The copies of the export's game in the library.
fn copies(db: &Db, game_id: &str) -> Result<Vec<Install>> {
    Ok(library::list(db)?
        .into_iter()
        .filter(|i| i.game_id == game_id)
        .collect())
}

/// The profile the export's saves go into, if the library has its game or
/// mod already: a game's copy of the same version, a mod from the same
/// index entry, or else of the same game and name.
pub fn existing(db: &Db, m: &Manifest) -> Result<Option<String>> {
    match &m.mod_details {
        None => Ok(copies(db, &m.game_id)?
            .into_iter()
            .find(|i| i.version_id == m.version_id)
            .and_then(|i| game_profile(db, &i.id).ok().flatten())),
        Some(d) => {
            let all = mods::list(db)?;
            let found = match &d.index_id {
                Some(index) => all.iter().find(|x| x.index_id.as_deref() == Some(index)),
                None => all.iter().find(|x| {
                    x.index_id.is_none()
                        && x.game_id == m.game_id
                        && x.name.eq_ignore_ascii_case(&m.name)
                }),
            };
            Ok(found.map(|x| x.profile_id.clone()))
        }
    }
}

/// The game profile of a copy in the library.
fn game_profile(db: &Db, install_id: &str) -> Result<Option<String>> {
    use rusqlite::OptionalExtension;
    Ok(db
        .conn()
        .query_row(
            "SELECT id FROM profiles WHERE install_id = ?1 AND mod_id IS NULL",
            [install_id],
            |r| r.get(0),
        )
        .optional()?)
}

/// The installed mod a mod is played over, by its index entry or name.
fn installed_base(db: &Db, m: &Manifest) -> Result<Option<Mod>> {
    let Some(base) = &m.base_mod else {
        return Ok(None);
    };
    Ok(mods::list(db)?.into_iter().find(|x| match &base.index_id {
        Some(index) => x.index_id.as_deref() == Some(index),
        None => x.game_id == m.game_id && x.name.eq_ignore_ascii_case(&base.name),
    }))
}

fn has_game_files(m: &Manifest) -> bool {
    m.files.iter().any(|f| f.origin == Origin::Game)
}

/// Whether the game's files from the export are needed and make a game:
/// for a game, when the library has no copy of its version; for a mod, of
/// the game at all. The game's files a mod replaced aren't in the export,
/// and what's left may be no game any more.
fn game_to_import(paths: &AppPaths, db: &Db, dir: &Path, m: &Manifest) -> Result<bool> {
    if !has_game_files(m) {
        return Ok(false);
    }
    let copies = copies(db, &m.game_id)?;
    let needed = match m.kind {
        ExportKind::Game => !copies.iter().any(|i| i.version_id == m.version_id),
        ExportKind::Mod => copies.is_empty(),
    };
    if !needed {
        return Ok(false);
    }
    let staging = stage(paths, dir, m, &[Origin::Game])?;
    let found = crate::source::Source::open(&staging)
        .and_then(|s| crate::detect::detect(&s))
        .map(|d| d.iter().any(|d| d.game_id == m.game_id));
    let _ = fs::remove_dir_all(&staging);
    found
}

/// Whether the export's mod needs the game, as installing it finds: the
/// versions it plays on (empty for any), or `None` when it plays without,
/// as one bringing the whole shareware does, whatever it was exported as.
fn game_needed(paths: &AppPaths, db: &Db, dir: &Path, m: &Manifest) -> Result<Option<Vec<String>>> {
    let Some(d) = &m.mod_details else {
        return Ok(Some(Vec::new()));
    };
    if d.standalone {
        return Ok(None);
    }
    // A mod over a standalone one plays without the game too; over another
    // one where that one plays, unless its patch names versions. One that
    // isn't installed counts as playing anywhere.
    let below = match &m.base_mod {
        None => None,
        Some(_) => match installed_base(db, m)? {
            Some(b) if mods::standalone(db, &b.id)? => return Ok(None),
            Some(b) => Some(base_requires(db, &b.id)?),
            None => Some(Vec::new()),
        },
    };
    let staging = stage(paths, dir, m, &[Origin::Mod])?;
    let found = mods::inspect(&staging, Some(&m.game_id));
    let _ = fs::remove_dir_all(&staging);
    let Ok(info) = found else {
        return Ok(Some(below.unwrap_or_default()));
    };
    if info.standalone && below.is_none() {
        return Ok(None);
    }
    // As `mods::install` takes them: a complete mod plays on any version,
    // a patch that names versions on those only.
    let own = info
        .recipes
        .iter()
        .find(|o| o.recipe == d.recipe)
        .filter(|o| !o.game_versions.is_empty())
        .map(|o| o.version_ids.clone());
    Ok(Some(match below {
        None if info.complete => Vec::new(),
        None => own.unwrap_or_default(),
        Some(below) => own.unwrap_or(below),
    }))
}

/// The versions installed mod `mod_id` plays on; empty for any.
fn base_requires(db: &Db, mod_id: &str) -> Result<Vec<String>> {
    let json: Option<String> = db.conn().query_row(
        "SELECT requires_json FROM mods WHERE id = ?1",
        [mod_id],
        |r| r.get(0),
    )?;
    Ok(mods::parse_requires(json.as_deref()).unwrap_or_default())
}

/// The library's copies of `m`'s game that a mod playing on `requires`
/// (empty: any) fits, those of the version it was played on first, then
/// as [`mods::fit_rank`] ranks them.
fn fitting_copies(db: &Db, m: &Manifest, requires: &[String]) -> Result<Vec<Install>> {
    let game = saves::game_of(&m.game_id)?;
    let requires = (!requires.is_empty()).then_some(requires);
    let mut fitting: Vec<Install> = copies(db, &m.game_id)?
        .into_iter()
        .filter(|i| mods::fits(game, requires, i))
        .collect();
    fitting.sort_by_key(|i| (i.version_id != m.version_id, mods::fit_rank(game, i)));
    Ok(fitting)
}

/// What `dir`, an export, holds, for the import dialog.
pub fn summary(paths: &AppPaths, db: &Db, dir: &Path, m: &Manifest) -> Result<ExportSummary> {
    let game = saves::game_of(&m.game_id)?;
    // As the export counted them: those a mod came with too.
    let own = own_folders(m);
    let count = |folder: &str| -> Result<u32> {
        let prefix = match folder {
            "" => String::new(),
            f => format!("{f}/"),
        };
        let others: Vec<String> = own
            .iter()
            .filter(|f| f.as_str() != folder)
            .map(|f| format!("{}/", f.to_ascii_uppercase()))
            .collect();
        Ok(walk(&dir.join(folder))?
            .iter()
            .filter(|(rel, _, _)| {
                let whole = format!("{prefix}{rel}").to_ascii_uppercase();
                !others.iter().any(|o| whole.starts_with(o)) && saves::is_save(game, rel)
            })
            .count() as u32)
    };
    let mut saves = count("")?;
    for v in &m.variants {
        saves += count(&v.folder)?;
    }
    for w in m.worlds.iter().filter_map(|w| w.folder.as_deref()) {
        saves += count(w)?;
    }
    let captures = m
        .files
        .iter()
        .filter(|f| matches!(f.origin, Origin::Screenshot | Origin::Video))
        .count() as u32;
    let game_to_import = game_to_import(paths, db, dir, m)?;
    let (missing_game, requires, copies) = match m.kind {
        ExportKind::Game => (
            !game_to_import
                && !copies(db, &m.game_id)?
                    .iter()
                    .any(|i| i.version_id == m.version_id),
            Vec::new(),
            Vec::new(),
        ),
        ExportKind::Mod => match game_needed(paths, db, dir, m)? {
            None => (false, Vec::new(), Vec::new()),
            Some(requires) => {
                let fitting = fitting_copies(db, m, &requires)?;
                let missing = fitting.is_empty() && !game_to_import;
                let copies = fitting.into_iter().map(|i| i.id).collect();
                (missing, if missing { requires } else { Vec::new() }, copies)
            }
        },
    };
    Ok(ExportSummary {
        kind: m.kind,
        name: m.name.clone(),
        game_id: m.game_id.clone(),
        version_id: m.version_id.clone(),
        app_version: m.app_version.clone(),
        exported_at: m.exported_at.clamp(0, i64::from(u32::MAX)) as u32,
        index_id: m.mod_details.as_ref().and_then(|d| d.index_id.clone()),
        saves,
        variants: m.variants.len() as u32,
        worlds: m.worlds.iter().filter(|w| w.folder.is_some()).count() as u32,
        captures,
        backups: m.backups.len() as u32,
        game_to_import,
        game_files: has_game_files(m),
        existing: existing(db, m)?,
        missing_base_mod: match &m.base_mod {
            Some(b) if installed_base(db, m)?.is_none() => Some(MissingBaseMod {
                name: b.name.clone(),
                index_id: b.index_id.clone(),
            }),
            _ => None,
        },
        missing_game,
        requires,
        copies,
        changed: changed(dir, m),
    })
}

/// A fresh folder in the cache with the main folder's files of these
/// origins, to install from.
pub fn stage(paths: &AppPaths, dir: &Path, m: &Manifest, origins: &[Origin]) -> Result<PathBuf> {
    let staging =
        paths
            .cache
            .join("import")
            .join(format!("{}-{:?}", crate::library::now(), origins.first()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)?;
    for (rel, src, _) in listed_main(dir, m, origins) {
        if !src.is_file() {
            continue;
        }
        let to = staging.join(&rel);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&src, &to)?;
    }
    Ok(staging)
}

/// Adds the export's game to the library when it has no copy to play on,
/// for a mod only when `options` take it; the copies added, as added from
/// `origin` (the folder or ZIP dropped).
pub fn import_game(
    paths: &AppPaths,
    db: &Db,
    dir: &Path,
    origin: &Path,
    m: &Manifest,
    options: &ImportOptions,
) -> Result<Vec<Install>> {
    let wanted = options.with_game || m.kind == ExportKind::Game;
    if !wanted || !game_to_import(paths, db, dir, m)? {
        return Ok(Vec::new());
    }
    let staging = stage(paths, dir, m, &[Origin::Game])?;
    let only = [m.game_id.clone()];
    let origin = origin.display().to_string();
    let imported = library::import_from(
        paths,
        db,
        &staging,
        InstallSource::Folder,
        &origin,
        Some(&only),
    );
    let _ = fs::remove_dir_all(&staging);
    let imported = imported?;
    if let (Some(text), Some(install)) = (&m.custom_patches, imported.first())
        && crate::custom_patches::set(db, &install.id, text)?.is_some()
    {
        tracing::warn!("the custom patches of the export don't fit {}", install.id);
    }
    Ok(imported)
}

/// The copy of the game a mod from the export plays on: the one picked,
/// else of the version it was played on, else any.
pub fn install_for(db: &Db, m: &Manifest, picked: Option<&str>) -> Result<Option<String>> {
    if let Some(id) = picked {
        return Ok(Some(id.to_string()));
    }
    let copies = copies(db, &m.game_id)?;
    Ok(copies
        .iter()
        .find(|i| i.version_id == m.version_id)
        .or(copies.first())
        .map(|i| i.id.clone()))
}

/// The profile of a game export: that of the copy of its version.
pub fn game_target(db: &Db, m: &Manifest) -> Result<String> {
    copies(db, &m.game_id)?
        .iter()
        .find(|i| i.version_id == m.version_id)
        .and_then(|i| game_profile(db, &i.id).ok().flatten())
        .ok_or_else(|| {
            Error::MissingGame(
                catalog::game(&m.game_id).map_or(m.game_id.clone(), |g| g.title.clone()),
            )
        })
}

/// Installs a mod from the export's files as a manual or KeenWiki mod,
/// with the recipe it was played with; with `replace`, over that mod.
pub fn install_mod(
    paths: &AppPaths,
    db: &Db,
    staging: &Path,
    m: &Manifest,
    replace: Option<String>,
    picked: Option<&str>,
) -> Result<Mod> {
    let d = m
        .mod_details
        .as_ref()
        .ok_or_else(|| Error::NotFound("the mod of the export".into()))?;
    let extends = match &m.base_mod {
        Some(b) => Some(
            installed_base(db, m)?
                .ok_or_else(|| Error::MissingGame(b.name.clone()))?
                .id,
        ),
        None => None,
    };
    let keenwiki = d.keenwiki_url.as_ref().map(|page| KeenwikiOrigin {
        page_url: page.clone(),
        download_url: d.source_url.clone().unwrap_or_default(),
        game_id: Some(m.game_id.clone()),
        authors: d.authors.clone(),
        author_links: d.author_links.clone(),
        version: d.version.clone(),
        description: d.description.clone(),
        released: d.released.clone(),
        homepage: d.homepage.clone(),
        pckf: d.pckf.clone(),
        keenmodding: d.keenmodding.clone(),
        status: d.status.clone(),
    });
    mods::install(
        paths,
        db,
        &InstallModRequest {
            path: staging.display().to_string(),
            name: m.name.clone(),
            recipe: d.recipe.clone(),
            install_id: install_for(db, m, picked)?,
            keenwiki,
            extends,
            replace,
        },
    )
}

/// Copies `src` to `dest`, keeping its time.
fn put(src: &Path, dest: &Path) -> Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(src, dest)?;
    if let Ok(time) = fs::metadata(src).and_then(|m| m.modified()) {
        fs::File::options()
            .write(true)
            .open(dest)?
            .set_modified(time)?;
    }
    Ok(())
}

/// Writes files into `state/`, past the deletion markers that would hide
/// them.
fn put_in_state(upper: &Path, files: &[&Found]) -> Result<()> {
    for f in files {
        overlay_view::prepare_write(upper, &f.rel)?;
        put(&f.src, &upper.join(&f.rel))?;
    }
    Ok(())
}

/// Backs up what the slot played has in `state/` before the export's saves
/// go there.
fn back_up(paths: &AppPaths, db: &Db, profile_id: &str) -> Result<()> {
    backups::create(
        paths,
        db,
        profile_id,
        Contents::State,
        Reason::BeforeRestore,
    )?;
    Ok(())
}

/// Brings the saves of the export in `dir` into `profile_id`: those of each
/// variant and world, settings and high scores, and as `options` say,
/// screenshots, videos and backups, the DOSBox settings, and the notes where
/// it has none. What the
/// profile had is backed up first. Not while the game runs: the caller
/// holds the profile.
pub fn restore(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    dir: &Path,
    m: &Manifest,
    options: &ImportOptions,
) -> Result<()> {
    variants::recover(paths, db, profile_id)?;
    worlds::recover(paths, db, profile_id)?;
    let (profile, layers) = profiles::get(db, profile_id)?;
    if let Some(mod_id) = &profile.mod_id {
        restore_archives(paths, db, mod_id, dir, m)?;
    }
    let game = saves::profile_game(&profile.game_id, &layers)?;
    let t = Target {
        paths,
        db,
        profile_id,
        upper: layers.upper.clone(),
    };
    fs::create_dir_all(&t.upper)?;
    let main = written_in(dir, m, "", game)?;

    t.variants(dir, m)?;
    // With worlds, `state/` is backed up before them.
    let (placed, world_ids) = match worlds::definition(db, profile_id)? {
        Some(def) => t.worlds(dir, m, game, &def, &main)?,
        None => {
            back_up(paths, db, profile_id)?;
            Default::default()
        }
    };
    // What's left of the main folder: the saves of the variant or game
    // played, settings and high scores.
    let rest: Vec<&Found> = main
        .iter()
        .filter(|f| !placed.contains(&f.rel.to_ascii_uppercase()))
        .collect();
    put_in_state(&t.upper, &rest)?;

    let dirs = paths.profile(profile_id);
    if let Some(conf) = &m.dosbox_override {
        fs::create_dir_all(&dirs.config)?;
        fs::write(&dirs.override_conf, conf)?;
    }
    // Notes written here since aren't replaced.
    if let Some(note) = &m.note
        && crate::notes::get(db, profile_id)?.is_empty()
    {
        crate::notes::set(db, profile_id, note)?;
    }
    if options.captures {
        restore_captures(&dirs.capture, dir, m)?;
    }
    if options.backups {
        t.backups(dir, m, &world_ids)?;
    }
    db.conn().execute(
        "UPDATE profiles SET composed_hash = NULL WHERE id = ?1",
        [profile_id],
    )?;
    tracing::info!("{profile_id}: imported the saves of {}", dir.display());
    Ok(())
}

/// The profile [`restore`] brings an export's saves into, and its `state/`.
struct Target<'a> {
    paths: &'a AppPaths,
    db: &'a Db,
    profile_id: &'a str,
    upper: PathBuf,
}

impl Target<'_> {
    /// The variants: each one's saves while it's played, the one played in
    /// the export last.
    fn variants(&self, dir: &Path, m: &Manifest) -> Result<()> {
        let (paths, db, profile_id) = (self.paths, self.db, self.profile_id);
        let def = variants::definition(db, profile_id)?;
        if def.is_empty() {
            return Ok(());
        }
        let has = |id: &str| def.iter().any(|v| v.id == id);
        for v in m.variants.iter().filter(|v| has(&v.id)) {
            variants::switch(paths, db, profile_id, &v.id)?;
            back_up(paths, db, profile_id)?;
            let v_game = variants::variant_game(db, profile_id, &v.id)?;
            let found = written_in(dir, m, &v.folder, v_game)?;
            let saves: Vec<&Found> = found
                .iter()
                .filter(|f| saves::is_save(v_game, &f.rel))
                .collect();
            put_in_state(&self.upper, &saves)?;
        }
        if let Some(id) = m.variant.as_deref().filter(|id| has(id)) {
            variants::switch(paths, db, profile_id, id)?;
            variants::set_chosen(db, profile_id)?;
        }
        Ok(())
    }

    /// The worlds: new ones each, never in place of the profile's own; the
    /// one played in the export becomes the one played. `state/` is backed
    /// up first. The files of the main folder placed (upper case), and the
    /// export's world ids → the profile's.
    fn worlds(
        &self,
        dir: &Path,
        m: &Manifest,
        game: &Game,
        def: &worlds::Worlds,
        main: &[Found],
    ) -> Result<(BTreeSet<String>, BTreeMap<u32, u32>)> {
        let (paths, db, profile_id, upper) = (self.paths, self.db, self.profile_id, &self.upper);
        let mut placed = BTreeSet::new();
        let mut world_ids = BTreeMap::new();
        let mut played = None;
        let active = worlds::active_world(db, profile_id)?;
        back_up(paths, db, profile_id)?;
        for w in &m.worlds {
            let kept = worlds::KeptWorld {
                id: w.id,
                name: w.name.clone(),
                seed: w.seed,
                options: w.options.clone(),
                created_at: w.created_at,
                last_played_at: w.last_played_at,
                favourite: w.favourite,
            };
            // A world brought in again stays the one it is.
            let id = match worlds::same_as(db, profile_id, &kept)? {
                Some(id) => id,
                None => worlds::add(db, profile_id, &kept)?,
            };
            world_ids.insert(w.id, id);
            // The one played has its files in `state/`, backed up above;
            // another one's are backed up before they're replaced.
            let slot = match active == Some(id) {
                true => upper.clone(),
                false => worlds::dir(paths, profile_id).join(id.to_string()),
            };
            if active != Some(id) {
                let mut had = Vec::new();
                for (rel, src, _) in walk(&slot)? {
                    had.push((rel, fs::read(src)?));
                }
                if !had.is_empty() {
                    backups::create_of_world(
                        paths,
                        db,
                        profile_id,
                        had,
                        Reason::BeforeRestore,
                        id,
                    )?;
                }
            }
            let found = match &w.folder {
                Some(folder) => written_in(dir, m, folder, game)?,
                None => {
                    played = Some(id);
                    Vec::new()
                }
            };
            let theirs = match &w.folder {
                Some(_) => found.iter().collect::<Vec<_>>(),
                None => main
                    .iter()
                    .filter(|f| def.holds(&f.rel) || saves::is_save(game, &f.rel))
                    .collect(),
            };
            for f in theirs {
                placed.insert(f.rel.to_ascii_uppercase());
                if slot == *upper {
                    overlay_view::prepare_write(upper, &f.rel)?;
                }
                put(&f.src, &slot.join(&f.rel))?;
            }
        }
        if let Some(id) = played.filter(|id| active != Some(*id)) {
            worlds::activate(paths, db, profile_id, id)?;
        }
        Ok((placed, world_ids))
    }

    /// The export's backups, each with where it came from; the world ids
    /// are the export's, mapped by `world_ids`. One that won't import is
    /// left out.
    fn backups(&self, dir: &Path, m: &Manifest, world_ids: &BTreeMap<u32, u32>) -> Result<()> {
        for b in &m.backups {
            let src = dir.join(&b.path);
            if !src.is_file() {
                continue;
            }
            let imported = match backups::import(self.paths, self.db, self.profile_id, &src) {
                Ok(i) => i,
                Err(e) => {
                    tracing::warn!("backup {} not imported: {e}", b.path);
                    continue;
                }
            };
            let world = b.world.and_then(|w| world_ids.get(&w).copied());
            backups::set_origin(
                self.db,
                imported.id,
                b.created_at,
                b.label.as_deref(),
                b.reason.as_deref(),
                b.auto,
                b.variant.as_deref(),
                world,
            )?;
        }
        Ok(())
    }
}

/// The export's screenshots and videos, into `capture`, beside what's
/// there.
fn restore_captures(capture: &Path, dir: &Path, m: &Manifest) -> Result<()> {
    fs::create_dir_all(capture)?;
    for f in m
        .files
        .iter()
        .filter(|f| matches!(f.origin, Origin::Screenshot | Origin::Video))
    {
        let src = dir.join(&f.path);
        let name = f.path.rsplit('/').next().unwrap_or(&f.path);
        if src.is_file() {
            put(&src, &free_file(capture, name))?;
        }
    }
    Ok(())
}
