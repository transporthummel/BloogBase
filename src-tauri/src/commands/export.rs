//! Exporting a game or mod into a folder or ZIP, and importing such an export.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};

use crate::db::Db;
use crate::error::{CommandResult, Error, Result};
use crate::export;
use crate::jobs::{self, JobKind, JobPhase};
use crate::launcher::Running;
use crate::library::Install;
use crate::mod_index::{self, ModIndex};
use crate::mods::{self, Curated};
use crate::paths::AppPaths;
use crate::profiles;

use super::index::convert_mod;
use super::index::link_installed;
use super::{blocking, open_path, with_profile_locked};

/// What exporting a game or mod would write, and with `dest` the folder
/// it would go to there and the space free.
#[tauri::command]
pub async fn export_preview(
    app: AppHandle,
    profile_id: String,
    dest: Option<String>,
) -> CommandResult<export::ExportPreview> {
    blocking(move || {
        export::preview(
            &app.state::<AppPaths>(),
            &app.state::<Db>(),
            &profile_id,
            dest.as_deref().map(Path::new),
        )
    })
    .await
}

/// Exports a game or mod into a new folder in `dest`, as a job; the
/// folder's path. Not while it runs, and it can't start meanwhile.
#[tauri::command]
pub async fn export_profile(
    app: AppHandle,
    profile_id: String,
    dest: String,
    options: export::ExportOptions,
) -> CommandResult<String> {
    let _claim = app.state::<Running>().claim(&profile_id)?;
    let version = app.package_info().version.to_string();
    let a = app.clone();
    let id = profile_id.clone();
    let folder = jobs::run(&app, JobKind::Export, Some(profile_id), move |reporter| {
        let (paths, db) = (a.state::<AppPaths>(), a.state::<Db>());
        // Not half of a switch of variants or worlds.
        crate::variants::recover(&paths, &db, &id)?;
        crate::worlds::recover(&paths, &db, &id)?;
        // A job's progress in whole percent, so a game's many files don't
        // flood the frontend with events.
        let mut shown = None;
        export::export(
            &paths,
            &db,
            &id,
            Path::new(&dest),
            &options,
            &version,
            |done, total| {
                let percent = (done * 100).checked_div(total).unwrap_or(0);
                if shown != Some(percent) {
                    shown = Some(percent);
                    reporter.progress(JobPhase::Copying, done, total);
                }
            },
        )
    })
    .await?;
    Ok(folder.display().to_string())
}

/// The folders with pictures and sounds written since the app started. They
/// have no manifest to tell them by.
#[derive(Default)]
pub struct Written(Mutex<HashSet<PathBuf>>);

impl Written {
    pub fn add(&self, folder: &str) {
        self.lock().insert(folder.into());
    }

    fn holds(&self, folder: &Path) -> bool {
        self.lock().contains(folder) && folder.is_dir()
    }

    fn lock(&self) -> MutexGuard<'_, HashSet<PathBuf>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Opens a folder an export wrote, known by its manifest or from [`Written`];
/// no others, as the path comes from the frontend.
#[tauri::command]
pub fn open_export_folder(app: AppHandle, path: String) -> CommandResult<()> {
    let at = Path::new(&path);
    // A ZIP export: the folder it's in, with it selected.
    if at.is_file()
        && at
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        use tauri_plugin_opener::OpenerExt;
        app.opener()
            .reveal_item_in_dir(at)
            .map_err(|e| Error::from(std::io::Error::other(e.to_string())))?;
        return Ok(());
    }
    if !at.join(export::MANIFEST).is_file() && !app.state::<Written>().holds(at) {
        return Err(Error::NotFound(format!("export in {path}")).into());
    }
    open_path(&app, at)
}

/// What [`import_export`] brought in.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportedExport {
    /// The profile the saves went into.
    pub profile_id: String,
    /// Copies of the game added to the library.
    pub games: Vec<Install>,
}

/// Imports a folder BloogBase exported a game or mod to: the game if the
/// library has no copy and `options` take it, the mod (from the index where
/// the files are an entry's, with its variants), and the saves of every
/// variant and world, captures and backups into its profile. A game or mod
/// in the library already keeps its profile; what it had is backed up
/// first.
#[tauri::command]
pub async fn import_export(
    app: AppHandle,
    path: String,
    options: export::ImportOptions,
) -> CommandResult<ImportedExport> {
    let origin = PathBuf::from(&path);
    let (a, o) = (app.clone(), origin.clone());
    // A ZIP's as unpacked when it was dropped.
    let unpacked = blocking(move || export::unpack(&a.state::<AppPaths>(), &o)).await?;
    let dir = unpacked.clone().unwrap_or_else(|| origin.clone());
    let imported = import_export_from(&app, &dir, &origin, options).await;
    if let Some(dir) = unpacked {
        export::forget_unpacked(&dir);
    }
    imported
}

/// [`import_export`] from the export's folder `dir`, dropped as `origin`.
async fn import_export_from(
    app: &AppHandle,
    dir: &Path,
    origin: &Path,
    options: export::ImportOptions,
) -> CommandResult<ImportedExport> {
    let (app, dir) = (app.clone(), dir.to_path_buf());
    let d = dir.clone();
    let m = blocking(move || export::manifest_in(&d)?.ok_or(Error::UnsupportedSource(d))).await?;
    let (a, d, o, mm, opts) = (
        app.clone(),
        dir.clone(),
        origin.to_path_buf(),
        m.clone(),
        options.clone(),
    );
    let games = blocking(move || {
        export::import_game(&a.state::<AppPaths>(), &a.state::<Db>(), &d, &o, &mm, &opts)
    })
    .await?;
    let (a, mm) = (app.clone(), m.clone());
    let existing = blocking(move || export::existing(&a.state::<Db>(), &mm)).await?;
    let profile_id = match (&m.mod_details, existing) {
        (None, _) => {
            let (a, mm) = (app.clone(), m.clone());
            blocking(move || export::game_target(&a.state::<Db>(), &mm)).await?
        }
        // An index mod updates from the index; another one takes the
        // export's files over its own.
        (Some(details), Some(profile_id)) => {
            if details.index_id.is_none() {
                // It stays on its copy unless another one was picked.
                let (profile, _) = profiles::get(&app.state::<Db>(), &profile_id)?;
                let mod_id = profile.mod_id;
                let picked = options.install_id.clone().or(profile.install_id);
                let (a, d, mm) = (app.clone(), dir.clone(), m.clone());
                blocking(move || {
                    let _claim = a.state::<Running>().claim_all(mod_id.clone())?;
                    let paths = a.state::<AppPaths>();
                    let staging = export::stage(&paths, &d, &mm, &[export::Origin::Mod])?;
                    let installed = export::install_mod(
                        &paths,
                        &a.state::<Db>(),
                        &staging,
                        &mm,
                        mod_id,
                        picked.as_deref(),
                    );
                    let _ = std::fs::remove_dir_all(&staging);
                    installed
                })
                .await?;
            }
            profile_id
        }
        (Some(_), None) => import_mod(&app, &dir, &m, options.install_id.as_deref()).await?,
    };
    let (d, mm, id) = (dir.clone(), m.clone(), profile_id.clone());
    with_profile_locked(&app, &profile_id, move |paths, db| {
        export::restore(paths, db, &id, &d, &mm, &options)
    })
    .await?;
    link_installed(&app);
    Ok(ImportedExport { profile_id, games })
}

/// Installs the mod of an export: as its index entry from the original
/// download the export holds, where that is the entry's newest; else where
/// the files are one of its downloads, getting the other variants as an
/// install from the player's files does; else with the recipe it was played
/// with. Its profile.
async fn import_mod(
    app: &AppHandle,
    dir: &Path,
    m: &export::Manifest,
    picked: Option<&str>,
) -> Result<String> {
    let entry = m
        .mod_details
        .as_ref()
        .and_then(|d| d.index_id.as_deref())
        .and_then(|id| app.state::<ModIndex>().entry(id));
    if let Some(entry) = &entry
        && let Some(installed) = import_from_archive(app, dir, m, entry, picked).await?
    {
        return Ok(installed);
    }
    let (a, d, mm) = (app.clone(), dir.to_path_buf(), m.clone());
    let staging = tauri::async_runtime::spawn_blocking(move || {
        export::stage(&a.state::<AppPaths>(), &d, &mm, &[export::Origin::Mod])
    })
    .await??;
    let download = entry
        .as_ref()
        .and_then(|e| mod_index::players_download(e, &staging));
    let (a, s, mm, e) = (app.clone(), staging.clone(), m.clone(), entry.clone());
    let picked = picked.map(str::to_string);
    let installed = tauri::async_runtime::spawn_blocking(move || {
        let (paths, db) = (a.state::<AppPaths>(), a.state::<Db>());
        match (e, download) {
            (Some(entry), Some(download)) => {
                let curated = Curated::new(&entry, download).without_variants();
                let install_id = export::install_for(&db, &mm, picked.as_deref())?;
                let without_game = install_id.is_none();
                mods::install_players_files(
                    &paths,
                    &db,
                    &s,
                    &curated,
                    install_id.as_deref(),
                    without_game,
                )
            }
            _ => export::install_mod(&paths, &db, &s, &mm, None, picked.as_deref()),
        }
    })
    .await
    .map_err(Error::from)
    .and_then(|r| r);
    let _ = std::fs::remove_dir_all(&staging);
    let installed = installed?;
    if let (Some(entry), Some(0)) = (&entry, download)
        && !entry.variants.is_empty()
        && let Err(e) = convert_mod(app, &installed.id, entry, &|_, _| {}).await
    {
        // It's installed; the next index check tries again.
        tracing::warn!("mod {} gets its variants later: {e}", installed.id);
    }
    Ok(installed.profile_id)
}

/// Installs an export's index mod from the original download it holds, as
/// a download from the index would, with every variant; the further
/// archives from the export too, else downloaded. `None` where it holds
/// none, or not the entry's newest.
async fn import_from_archive(
    app: &AppHandle,
    dir: &Path,
    m: &export::Manifest,
    entry: &mod_index::IndexEntry,
    picked: Option<&str>,
) -> Result<Option<String>> {
    let Some(newest) = entry.downloads.first() else {
        return Ok(None);
    };
    let (d, mm) = (dir.to_path_buf(), m.clone());
    let found = tauri::async_runtime::spawn_blocking(move || export::archives(&d, &mm)).await?;
    let Some((main, _, _)) = found
        .iter()
        .find(|(_, _, sha)| sha.eq_ignore_ascii_case(&newest.sha256))
    else {
        return Ok(None);
    };
    let own = found
        .iter()
        .map(|(path, _, sha)| (sha.to_ascii_lowercase(), path.clone()))
        .collect();
    let paths = app.state::<AppPaths>().inner().clone();
    let mut curated = Curated::new(entry, 0);
    let parts = match entry.variants.is_empty() {
        true => std::collections::BTreeMap::new(),
        false => mod_index::parts(&paths.cache, entry, &own, &|_, _| {}).await?,
    };
    curated.part_files = parts.clone();
    let (a, mm, main) = (app.clone(), m.clone(), main.clone());
    let picked = picked.map(str::to_string);
    let installed = tauri::async_runtime::spawn_blocking(move || {
        let db = a.state::<Db>();
        let install_id = export::install_for(&db, &mm, picked.as_deref())?;
        let without_game = install_id.is_none();
        mods::install_curated(
            &a.state::<AppPaths>(),
            &db,
            &main,
            &curated,
            install_id.as_deref(),
            without_game,
        )
    })
    .await
    .map_err(Error::from)
    .and_then(|r| r);
    for path in parts.values() {
        let _ = std::fs::remove_file(path);
    }
    Ok(Some(installed?.profile_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_folders_written_and_still_there_are_opened() {
        let dir = tempfile::tempdir().unwrap();
        let written = Written::default();
        assert!(!written.holds(dir.path()));
        written.add(&dir.path().display().to_string());
        assert!(written.holds(dir.path()));
        assert!(!written.holds(dir.path().parent().unwrap()));
        let gone = dir.path().join("gone");
        written.add(&gone.display().to_string());
        assert!(!written.holds(&gone));
    }
}
