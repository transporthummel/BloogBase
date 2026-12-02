//! The games: the catalog, installs, profiles and their covers, free games and store installs.

use std::path::Path;

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};

use crate::catalog::{self, Game};
use crate::covers;
use crate::db::Db;
use crate::error::CommandResult;
use crate::free_games::{self, FreeGame};
use crate::jobs::{self, Job, JobKind};
use crate::launcher::Running;
use crate::library::{self, Install};
use crate::mod_index::ModIndex;
use crate::mods;
use crate::paths::AppPaths;
use crate::profiles::{self, Profile};
use crate::stores::{self, Store, StoreInstall};

use super::{blocking, warn_if_damaged};

#[tauri::command]
#[specta::specta]
pub fn list_games() -> Vec<Game> {
    catalog::games().to_vec()
}

#[tauri::command]
#[specta::specta]
pub fn list_installs(db: State<'_, Db>) -> CommandResult<Vec<Install>> {
    Ok(library::list(&db)?)
}

/// Imports all games found in a folder or ZIP file.
#[tauri::command]
#[specta::specta]
pub async fn import_games(app: AppHandle, path: String) -> CommandResult<Vec<Install>> {
    blocking(move || {
        let path = Path::new(&path);
        let installs = library::import(&app.state::<AppPaths>(), &app.state::<Db>(), path)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        warn_if_damaged(&app, path, &name);
        Ok(installs)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn list_profiles(app: AppHandle) -> CommandResult<Vec<Profile>> {
    // Counting saves reads every profile's folders: not on the main thread.
    blocking(move || {
        let running = app.state::<Running>();
        let source_mods: std::collections::HashSet<String> = app
            .state::<ModIndex>()
            .entries()
            .into_iter()
            .filter(|e| e.is_source_mod())
            .map(|e| e.id)
            .collect();
        profiles::list(
            &app.state::<Db>(),
            |id| running.contains(id),
            |index_id| source_mods.contains(index_id),
        )
    })
    .await
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProfileCover {
    pub path: String,
    /// The graphics files don't fit together, so the game shows scrambled
    /// graphics (as Keen Static does on purpose).
    pub scrambled: bool,
}

/// The profile's title screen as a PNG path, extracted on first use; `None`
/// keeps the placeholder.
#[tauri::command]
#[specta::specta]
pub async fn profile_cover(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
) -> CommandResult<Option<ProfileCover>> {
    blocking(move || {
        let (paths, db) = (app.state::<AppPaths>(), app.state::<Db>());
        Ok(
            covers::cover_of(&paths, &db, &profile_id, variant.as_deref())?.map(|c| ProfileCover {
                path: c.png.display().to_string(),
                scrambled: c.scrambled,
            }),
        )
    })
    .await
}

/// Per profile, in their order, what tells its cover apart ([`covers::digest`]):
/// a game's Versions tab shows covers only where its versions' differ.
#[tauri::command]
#[specta::specta]
pub async fn cover_digests(
    app: AppHandle,
    profile_ids: Vec<String>,
) -> CommandResult<Vec<Option<String>>> {
    blocking(move || {
        let (paths, db) = (app.state::<AppPaths>(), app.state::<Db>());
        profile_ids
            .iter()
            .map(|id| covers::digest(&paths, &db, id))
            .collect()
    })
    .await
}

/// A mod played on a copy of a game and, were the copy removed, the copy
/// it would move to (`None`: it would wait for the game).
#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModMove {
    pub profile_id: String,
    pub install_id: Option<String>,
}

/// Where the mods played on `install_id` go when it is removed without
/// them: the removal dialog of one of several versions names it.
#[tauri::command]
#[specta::specta]
pub async fn mods_after_removal(app: AppHandle, install_id: String) -> CommandResult<Vec<ModMove>> {
    blocking(move || {
        Ok(mods::rehome_plan(&app.state::<Db>(), Some(&install_id))?
            .into_iter()
            .filter(|r| r.from.as_deref() == Some(install_id.as_str()))
            .map(|r| ModMove {
                profile_id: r.profile_id,
                install_id: r.to,
            })
            .collect())
    })
    .await
}

/// Uninstalls a game; `with_mods` removes the mods played on it too, else
/// they move to another fitting game or wait for one.
#[tauri::command]
#[specta::specta]
pub async fn remove_game(
    app: AppHandle,
    install_id: String,
    keep_saves: bool,
    with_mods: bool,
) -> CommandResult<()> {
    // None of the profiles on it may start or run meanwhile.
    let affected: Vec<String> = profiles::list(&app.state::<Db>(), |_| false, |_| false)?
        .into_iter()
        .filter(|p| p.install_id.as_deref() == Some(install_id.as_str()))
        .map(|p| p.id)
        .collect();
    let _claim = app.state::<Running>().claim_all(affected)?;
    let a = app.clone();
    blocking(move || {
        library::remove(
            &a.state::<AppPaths>(),
            &a.state::<Db>(),
            &install_id,
            keep_saves,
            with_mods,
        )
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn free_games(db: State<'_, Db>) -> CommandResult<Vec<FreeGame>> {
    Ok(free_games::list(&db)?)
}

/// Starts downloading a free game version into the library.
#[tauri::command]
#[specta::specta]
pub fn install_free_game(app: AppHandle, version_id: String) -> Job {
    let a = app.clone();
    let id = version_id.clone();
    jobs::start(
        &app,
        JobKind::FreeGame,
        Some(version_id),
        |report| async move {
            free_games::install(
                &a.state::<AppPaths>(),
                &a.state::<Db>(),
                &id,
                |phase, received, total| report.progress(phase, received, total),
            )
            .await
        },
    )
}

/// Looks for Commander Keen in the Steam and GOG library folders.
#[tauri::command]
#[specta::specta]
pub async fn scan_stores(app: AppHandle) -> CommandResult<Vec<StoreInstall>> {
    blocking(move || stores::scan(&app.state::<AppPaths>(), &app.state::<Db>())).await
}

/// Imports the chosen episodes from a folder found by `scan_stores`.
#[tauri::command]
#[specta::specta]
pub async fn import_store_games(
    app: AppHandle,
    store: Store,
    path: String,
    game_ids: Vec<String>,
) -> CommandResult<Vec<Install>> {
    blocking(move || {
        library::import_from(
            &app.state::<AppPaths>(),
            &app.state::<Db>(),
            Path::new(&path),
            store.install_source(),
            &path,
            Some(&game_ids),
        )
    })
    .await
}
