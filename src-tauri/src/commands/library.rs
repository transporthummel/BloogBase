//! The games: the catalog, installs, profiles and their covers, free games and store installs.

use std::path::Path;

use serde::Serialize;
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::catalog::{self, Game};
use crate::covers;
use crate::db::Db;
use crate::error::CommandResult;
use crate::free_games::{self, FreeGame};
use crate::insight::export::ExportedFiles;
use crate::insight::pictures::{self, GraphicsSheets, TileSheets};
use crate::insight::sounds::{self, SoundKind};
use crate::insight::things::{self, Things};
use crate::insight::{self, Insight, SaveLevelName};
use crate::jobs::{self, Job, JobKind};
use crate::launcher::Running;
use crate::library::{self, Install};
use crate::mod_index::ModIndex;
use crate::mods;
use crate::new_levels::LevelDifficulty;
use crate::notes;
use crate::paths::AppPaths;
use crate::profiles::{self, Profile};
use crate::stores::{self, Store, StoreInstall};

use super::export::Written;
use super::{blocking, warn_if_damaged};

#[tauri::command]
pub fn list_games() -> Vec<Game> {
    catalog::games().to_vec()
}

/// The player's notes on a profile's game, shared by its versions, or mod,
/// shared by its variants and worlds.
#[tauri::command]
pub fn profile_note(db: State<'_, Db>, profile_id: String) -> CommandResult<String> {
    Ok(notes::get(&db, &profile_id)?)
}

#[tauri::command]
pub fn set_profile_note(db: State<'_, Db>, profile_id: String, text: String) -> CommandResult<()> {
    Ok(notes::set(&db, &profile_id, &text)?)
}

#[tauri::command]
pub fn list_installs(db: State<'_, Db>) -> CommandResult<Vec<Install>> {
    Ok(library::list(&db)?)
}

/// Imports all games found in a folder or ZIP file.
#[tauri::command]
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

/// What the game calls the levels the profile's saves can be in.
#[tauri::command]
pub async fn level_names(app: AppHandle, profile_id: String) -> CommandResult<Vec<SaveLevelName>> {
    blocking(move || insight::level_names(&app.state::<Db>(), &profile_id)).await
}

/// What the profile's game or mod holds and changes, read from its files.
#[tauri::command]
pub async fn profile_insight(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
) -> CommandResult<Insight> {
    blocking(move || insight::insight(&app.state::<Db>(), &profile_id, variant.as_deref())).await
}

/// A picture of level `level` of the profile's game or mod, as a `data:`
/// URL, with its items, and with Keen, enemies and platforms as on a
/// `difficulty`; `None` where it can't be drawn. Only in Keen 4-6 does it
/// matter which.
#[tauri::command]
pub async fn insight_map(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
    level: u8,
    difficulty: Option<LevelDifficulty>,
) -> CommandResult<Option<String>> {
    blocking(move || {
        pictures::level(
            &app.state::<Db>(),
            &profile_id,
            variant.as_deref(),
            level,
            difficulty,
        )
    })
    .await
}

/// Small pictures of the levels, sent one by one as they're drawn. Returns how
/// many: the last ones may arrive after that.
#[tauri::command]
pub async fn insight_thumbnails(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
    on_drawn: Channel<pictures::LevelThumbnail>,
) -> CommandResult<u32> {
    blocking(move || {
        pictures::thumbnails(&app.state::<Db>(), &profile_id, variant.as_deref(), |t| {
            // Nobody listens any more once the window is closed.
            let _ = on_drawn.send(t);
        })
    })
    .await
}

/// Writes pictures of `levels` of the profile's game or mod in original
/// size into a new folder `folder` in `dest`.
#[tauri::command]
pub async fn export_level_pictures(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
    levels: Vec<pictures::LevelName>,
    dest: String,
    folder: String,
) -> CommandResult<pictures::ExportedLevels> {
    blocking(move || {
        let done = pictures::export(
            &app.state::<Db>(),
            &profile_id,
            variant.as_deref(),
            &levels,
            std::path::Path::new(&dest),
            &folder,
        )?;
        app.state::<Written>().add(&done.folder);
        Ok(done)
    })
    .await
}

/// Pictures of all tiles of the profile's game or mod.
#[tauri::command]
pub async fn insight_tiles(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
) -> CommandResult<TileSheets> {
    blocking(move || pictures::tiles(&app.state::<Db>(), &profile_id, variant.as_deref())).await
}

/// Pictures of the menus, sprites and such of the profile's game, or those
/// a mod has of its own.
#[tauri::command]
pub async fn insight_graphics(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
) -> CommandResult<GraphicsSheets> {
    blocking(move || pictures::graphics(&app.state::<Db>(), &profile_id, variant.as_deref())).await
}

/// Sound or piece of music `number` of the profile's game or mod as a WAV
/// file; the page plays it through the asset protocol.
#[tauri::command]
pub async fn insight_sound(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
    kind: SoundKind,
    number: u32,
) -> CommandResult<String> {
    blocking(move || {
        let paths = app.state::<AppPaths>();
        let db = app.state::<Db>();
        let path = sounds::play(&paths, &db, &profile_id, variant.as_deref(), kind, number)?;
        Ok(path.to_string_lossy().into_owned())
    })
    .await
}

/// Writes `sounds` of the profile's game or mod as WAV files into a new
/// folder `folder` in `dest`.
#[tauri::command]
pub async fn export_sounds(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
    sounds: Vec<sounds::SoundName>,
    dest: String,
    folder: String,
) -> CommandResult<ExportedFiles> {
    blocking(move || {
        let done = sounds::export(
            &app.state::<Db>(),
            &profile_id,
            variant.as_deref(),
            &sounds,
            std::path::Path::new(&dest),
            &folder,
        )?;
        app.state::<Written>().add(&done.folder);
        Ok(done)
    })
    .await
}

/// The enemies and items in the levels of the profile's game or mod.
#[tauri::command]
pub async fn insight_things(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
) -> CommandResult<Things> {
    blocking(move || things::things(&app.state::<Db>(), &profile_id, variant.as_deref())).await
}

/// Writes pictures of `things`, enemies and items of the profile's game or
/// mod, into a new folder `folder` in `dest`.
#[tauri::command]
pub async fn export_things(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
    things: Vec<things::ThingName>,
    dest: String,
    folder: String,
) -> CommandResult<ExportedFiles> {
    blocking(move || {
        let done = things::export(
            &app.state::<Db>(),
            &profile_id,
            variant.as_deref(),
            &things,
            std::path::Path::new(&dest),
            &folder,
        )?;
        app.state::<Written>().add(&done.folder);
        Ok(done)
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
pub fn free_games(db: State<'_, Db>) -> CommandResult<Vec<FreeGame>> {
    Ok(free_games::list(&db)?)
}

/// Starts downloading a free game version into the library.
#[tauri::command]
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
pub async fn scan_stores(app: AppHandle) -> CommandResult<Vec<StoreInstall>> {
    blocking(move || stores::scan(&app.state::<AppPaths>(), &app.state::<Db>())).await
}

/// Imports the chosen episodes from a folder found by `scan_stores`.
#[tauri::command]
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
