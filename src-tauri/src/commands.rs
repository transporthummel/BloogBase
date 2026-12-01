//! Tauri commands exposed to the frontend. Keep these thin: validate input,
//! call into the core modules, map errors via `CommandError`.

use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;

use crate::app_window;
use crate::backups::{self, Backup, BackupSettings, Contents, Origin, SaveVersion};
use crate::captures::{self, Kind, Screenshot, Video, VideoIndex};
use crate::catalog::{self, Game};
use crate::covers;
use crate::custom_patches;
use crate::db::Db;
use crate::diagnostics;
use crate::dosconf::{self, ConfigView, ConfigWarning, Machine};
use crate::error::{CommandResult, Error, Result};
use crate::export;
use crate::firing::{self, Firing};
use crate::free_games::{self, FreeGame};
use crate::jobs::{self, Job, JobKind, JobPhase, Jobs};
use crate::keenwiki::{self, UpdateStatus, WikiMod};
use crate::keymap;
use crate::launcher::{
    ControllerTooLate, GameLaunch, LaunchPhase, LogEvent, PlaySessionEnded, Playing, Running,
};
use crate::library::{self, Install};
use crate::mod_index::{self, IndexMod, IndexStatus, IndexUpdated, ModIndex};
use crate::mods::{self, Curated, Dropped, InstallModRequest, Mod, ModInfo};
use crate::paths::{self, AppPaths};
use crate::profiles::{self, Profile};
use crate::readme::{self, Readme};
use crate::recipe::Recipe;
use crate::runtime::{self, RuntimeStatus};
use crate::saves::{self, SaveFile};
use crate::session::{self, Started};
use crate::settings::{self, IndexNews, SetupStatus};
use crate::source::{ArchiveDamaged, Source};
use crate::storage::{self, StorageUsage};
use crate::stores::{self, Store, StoreInstall};

/// Where the data folder pointer lives, and the default data folder.
pub struct DataLocation {
    pub config_dir: PathBuf,
    pub default_root: PathBuf,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub data_dir: String,
    pub default_data_dir: String,
    pub schema_version: u32,
    /// A package manager installed BloogBase and brings its updates (the
    /// AUR package), so the app neither looks for nor installs any.
    pub updates_by_package_manager: bool,
}

/// Where a Linux package that brings BloogBase's updates itself leaves a
/// file. The updater would otherwise install the `.deb` with `dpkg` or
/// overwrite a file the package manager owns.
const PACKAGE_MANAGER_MARKER: &str = "/usr/share/bloogbase/package-manager";

fn updates_by_package_manager() -> bool {
    cfg!(target_os = "linux") && Path::new(PACKAGE_MANAGER_MARKER).is_file()
}

#[tauri::command]
#[specta::specta]
pub fn app_info(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    location: State<'_, DataLocation>,
    db: State<'_, Db>,
) -> CommandResult<AppInfo> {
    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        data_dir: paths.root.display().to_string(),
        default_data_dir: location.default_root.display().to_string(),
        schema_version: db.schema_version()?,
        updates_by_package_manager: updates_by_package_manager(),
    })
}

/// The diagnostics for a bug report, as Markdown.
#[tauri::command]
#[specta::specta]
pub fn diagnostics(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    location: State<'_, DataLocation>,
    db: State<'_, Db>,
) -> CommandResult<String> {
    let info = report_info(&app, &paths, &location);
    Ok(diagnostics::report(&paths, &db, &info)?)
}

/// What reports say about the app itself.
fn report_info(app: &AppHandle, paths: &AppPaths, location: &DataLocation) -> diagnostics::App {
    diagnostics::App {
        version: app.package_info().version.to_string(),
        webview: tauri::webview_version().ok(),
        moved: paths.root != location.default_root,
    }
}

/// The report for a mod that doesn't start, as Markdown.
#[tauri::command]
#[specta::specta]
pub fn mod_report(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    location: State<'_, DataLocation>,
    db: State<'_, Db>,
    profile_id: String,
) -> CommandResult<String> {
    let info = report_info(&app, &paths, &location);
    Ok(diagnostics::mod_report(&paths, &db, &info, &profile_id)?)
}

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

/// Disk space per area of the data folder; walks it, so it takes a moment.
#[tauri::command]
#[specta::specta]
pub async fn storage_usage(app: AppHandle) -> CommandResult<StorageUsage> {
    blocking(move || Ok(storage::usage(&app.state::<AppPaths>()))).await
}

/// Starts a profile in DOSBox. Returns once the process is running; emits
/// `GameLaunch` as it gets going and `PlaySessionEnded` when it exits.
#[tauri::command]
#[specta::specta]
pub async fn launch_profile(
    app: AppHandle,
    profile_id: String,
    world: Option<crate::worlds::WorldStart>,
    variant: Option<String>,
    // The app's, which names the variant in DOSBox's window.
    language: String,
) -> CommandResult<()> {
    let runtime = runtime::active(&app.state::<Db>())?;
    let claim = app.state::<Running>().play(&profile_id)?;
    let asked = variant.clone();
    let launch = |phase| {
        let _ = GameLaunch {
            profile_id: profile_id.clone(),
            phase,
            variant: asked.clone(),
        }
        .emit(&app);
    };
    launch(LaunchPhase::Starting);
    let fullscreen = app_window::is_fullscreen(&app);
    let letters = keymap::host_letters(&app).await;
    let a = app.clone();
    let id = profile_id.clone();
    let started = blocking(move || {
        let on_log = {
            let (app, profile_id, asked) = (a.clone(), id.clone(), variant.clone());
            move |event| match event {
                LogEvent::Shown => {
                    let _ = GameLaunch {
                        profile_id: profile_id.clone(),
                        phase: LaunchPhase::Shown,
                        variant: asked.clone(),
                    }
                    .emit(&app);
                }
                LogEvent::NoController => {
                    watch_for_late_controller(app.clone(), profile_id.clone());
                }
            }
        };
        session::start(
            &a.state::<AppPaths>(),
            &a.state::<Db>(),
            &runtime,
            &id,
            world,
            variant.as_deref(),
            fullscreen,
            &letters,
            &language,
            on_log,
        )
    })
    .await;
    let Started {
        mut child,
        session,
        backup,
        new_world,
    } = match started {
        Ok(s) => s,
        Err(e) => {
            launch(LaunchPhase::Failed);
            return Err(e);
        }
    };

    let mut stop = app.state::<Playing>().add(&profile_id, session);
    tauri::async_runtime::spawn(async move {
        let (status, quitting) = tokio::select! {
            status = child.wait() => (status, false),
            // Quitting BloogBase with the games: the session ends as usual.
            Ok(()) = &mut stop => {
                tracing::info!("stopping {profile_id} as BloogBase quits");
                let _ = child.start_kill();
                (child.wait().await, true)
            }
        };
        let exit_code = match status {
            Ok(status) => status.code(),
            Err(e) => {
                tracing::error!("lost track of DOSBox for {profile_id}: {e}");
                None
            }
        };
        app.state::<Playing>().remove(&profile_id);
        // Still locked, so nothing changes the saves while they're compared.
        let ended = session::end(
            &app.state::<AppPaths>(),
            &app.state::<Db>(),
            &profile_id,
            session,
            backup,
            new_world.as_ref(),
            exit_code,
            quitting,
        );
        drop(claim);
        let _ = PlaySessionEnded {
            profile_id,
            exit_code,
            seconds: ended.seconds,
            message: ended.message,
            start_problem: ended.start_problem,
            no_world: ended.no_world,
        }
        .emit(&app);
    });
    Ok(())
}

/// How often to look for a controller while a game runs without one.
const LATE_CONTROLLER_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// While the game runs, looks for a controller now and then; at the first,
/// tells the frontend that DOSBox only finds it after a restart. Only where
/// a controller can be found (Windows and Linux).
fn watch_for_late_controller(app: AppHandle, profile_id: String) {
    if !cfg!(any(windows, target_os = "linux")) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(LATE_CONTROLLER_EVERY).await;
            if !app.state::<Running>().contains(&profile_id) {
                return;
            }
            let found = tauri::async_runtime::spawn_blocking(crate::controller::connected)
                .await
                .ok()
                .flatten();
            if found.is_some() {
                tracing::info!("controller connected after {profile_id} started");
                let _ = ControllerTooLate { profile_id }.emit(&app);
                return;
            }
        }
    });
}

/// Runs `f` with the profile marked as running, so the game can't start
/// while BloogBase changes its files (§11: locked while running).
async fn with_profile_locked<T: Send + 'static>(
    app: &AppHandle,
    profile_id: &str,
    f: impl FnOnce(&AppPaths, &Db) -> Result<T> + Send + 'static,
) -> CommandResult<T> {
    let _claim = app.state::<Running>().claim(profile_id)?;
    let a = app.clone();
    blocking(move || f(&a.state::<AppPaths>(), &a.state::<Db>())).await
}

/// The worlds of a profile whose mod keeps them (§9.6), else `None`.
#[tauri::command]
#[specta::specta]
pub async fn profile_worlds(
    app: AppHandle,
    profile_id: String,
) -> CommandResult<Option<crate::worlds::ProfileWorlds>> {
    // Without holding the profile: that would show it as running.
    blocking(move || crate::worlds::list(&app.state::<AppPaths>(), &app.state::<Db>(), &profile_id))
        .await
}

/// Names a world; without a name it gets its default back.
#[tauri::command]
#[specta::specta]
pub async fn rename_world(
    app: AppHandle,
    profile_id: String,
    world_id: u32,
    name: Option<String>,
) -> CommandResult<()> {
    blocking(move || {
        crate::worlds::rename(&app.state::<Db>(), &profile_id, world_id, name.as_deref())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn set_world_favourite(
    app: AppHandle,
    profile_id: String,
    world_id: u32,
    favourite: bool,
) -> CommandResult<()> {
    blocking(move || {
        crate::worlds::set_favourite(&app.state::<Db>(), &profile_id, world_id, favourite)
    })
    .await
}

/// The variants of a profile's mod (§9.7), or `None` if it has none.
#[tauri::command]
#[specta::specta]
pub async fn list_variants(
    app: AppHandle,
    profile_id: String,
) -> CommandResult<Option<crate::variants::ProfileVariants>> {
    // Without holding the profile: that would show it as running.
    blocking(move || {
        let (paths, db) = (app.state::<AppPaths>(), app.state::<Db>());
        let Some(mut list) = crate::variants::list(&paths, &db, &profile_id)? else {
            return Ok(None);
        };
        // Thumbnails show nothing where every variant has the same cover.
        let covers: Vec<Option<String>> = list
            .variants
            .iter()
            .map(|v| {
                covers::cover_of(&paths, &db, &profile_id, Some(&v.variant.id))
                    .ok()
                    .flatten()
                    .and_then(|c| std::fs::read(c.png).ok())
                    .map(|data| crate::detect::sha256_hex(&data))
            })
            .collect();
        list.same_covers = covers.windows(2).all(|w| w[0] == w[1]);
        Ok(Some(list))
    })
    .await
}

/// Makes a variant the one played without starting it, so its saves show,
/// and counts as the player's choice; not while the game runs.
#[tauri::command]
#[specta::specta]
pub async fn set_variant(app: AppHandle, profile_id: String, variant: String) -> CommandResult<()> {
    with_profile_locked(&app, &profile_id.clone(), move |paths, db| {
        crate::variants::switch(paths, db, &profile_id, &variant)?;
        crate::variants::set_chosen(db, &profile_id)
    })
    .await
}

/// Makes a world the one played without starting it, so its saves show;
/// not while the game runs.
#[tauri::command]
#[specta::specta]
pub async fn activate_world(
    app: AppHandle,
    profile_id: String,
    world_id: u32,
) -> CommandResult<()> {
    with_profile_locked(&app, &profile_id.clone(), move |paths, db| {
        crate::worlds::activate(paths, db, &profile_id, world_id)
    })
    .await
}

/// Deletes a world after backing it up; not while the game runs.
#[tauri::command]
#[specta::specta]
pub async fn delete_world(app: AppHandle, profile_id: String, world_id: u32) -> CommandResult<()> {
    with_profile_locked(&app, &profile_id.clone(), move |paths, db| {
        crate::worlds::delete(paths, db, &profile_id, world_id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn list_saves(app: AppHandle, profile_id: String) -> CommandResult<Vec<SaveFile>> {
    blocking(move || saves::list(&app.state::<Db>(), &profile_id)).await
}

/// The earlier versions of a save that backups hold, newest first.
#[tauri::command]
#[specta::specta]
pub async fn save_versions(
    app: AppHandle,
    profile_id: String,
    file: String,
) -> CommandResult<Vec<SaveVersion>> {
    blocking(move || backups::save_versions(&app.state::<Db>(), &profile_id, &file)).await
}

/// Deletes a save; it's backed up first. Returns that backup, to undo from.
#[tauri::command]
#[specta::specta]
pub async fn delete_save(app: AppHandle, profile_id: String, file: String) -> CommandResult<u32> {
    let id = profile_id.clone();
    with_profile_locked(&app, &profile_id, move |paths, db| {
        saves::delete(paths, db, &id, &file)
    })
    .await
}

/// Screenshots taken in DOSBox, newest first.
#[tauri::command]
#[specta::specta]
pub fn list_screenshots(
    paths: State<'_, AppPaths>,
    db: State<'_, Db>,
    profile_id: String,
) -> CommandResult<Vec<Screenshot>> {
    profiles::get(&db, &profile_id)?;
    Ok(captures::screenshots(&paths, &profile_id)?)
}

#[tauri::command]
#[specta::specta]
pub fn delete_screenshot(
    paths: State<'_, AppPaths>,
    db: State<'_, Db>,
    profile_id: String,
    file: String,
) -> CommandResult<()> {
    profiles::get(&db, &profile_id)?;
    Ok(captures::delete(
        &paths,
        &profile_id,
        Kind::Screenshot,
        &file,
    )?)
}

/// Videos recorded in DOSBox, newest first.
#[tauri::command]
#[specta::specta]
pub async fn list_videos(app: AppHandle, profile_id: String) -> CommandResult<Vec<Video>> {
    blocking(move || {
        profiles::get(&app.state::<Db>(), &profile_id)?;
        captures::videos(&app.state::<AppPaths>(), &profile_id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn delete_video(
    paths: State<'_, AppPaths>,
    db: State<'_, Db>,
    profile_id: String,
    file: String,
) -> CommandResult<()> {
    profiles::get(&db, &profile_id)?;
    Ok(captures::delete(&paths, &profile_id, Kind::Video, &file)?)
}

/// Where a video's frames and sound are, for playing it in the app.
#[tauri::command]
#[specta::specta]
pub async fn video_index(
    app: AppHandle,
    profile_id: String,
    file: String,
) -> CommandResult<VideoIndex> {
    blocking(move || {
        profiles::get(&app.state::<Db>(), &profile_id)?;
        captures::video_index(&app.state::<AppPaths>(), &profile_id, &file)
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

/// Opens the folder DOSBox writes screenshots and recordings to.
#[tauri::command]
#[specta::specta]
pub fn open_capture_folder(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    db: State<'_, Db>,
    profile_id: String,
) -> CommandResult<()> {
    profiles::get(&db, &profile_id)?;
    let dir = paths.profile(&profile_id).capture;
    std::fs::create_dir_all(&dir).map_err(Error::from)?;
    open_path(&app, &dir)
}

/// Copies the screenshots and videos of profiles into a folder the player
/// chose, one folder per profile named after it (a game's with its version
/// when there are several); with `kind`, only those.
#[tauri::command]
#[specta::specta]
pub async fn copy_captures(
    app: AppHandle,
    profile_ids: Vec<String>,
    kind: Option<Kind>,
    dest: String,
) -> CommandResult<captures::CopiedCaptures> {
    blocking(move || {
        let db = app.state::<Db>();
        let profiles = profile_ids
            .into_iter()
            .map(|id| {
                let profile = profiles::get(&db, &id)?.0;
                let name = crate::library::copy_name(&db, &profile, &profile.label)?;
                Ok((id, name))
            })
            .collect::<crate::error::Result<Vec<_>>>()?;
        captures::copy_to(
            &app.state::<AppPaths>(),
            &profiles,
            kind,
            std::path::Path::new(&dest),
        )
    })
    .await
}

/// Opens the folder with a mod's installed files.
#[tauri::command]
#[specta::specta]
pub fn open_mod_folder(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    db: State<'_, Db>,
    mod_id: String,
) -> CommandResult<()> {
    if !mods::list(&db)?.iter().any(|m| m.id == mod_id) {
        return Err(Error::NotFound(format!("mod {mod_id}")).into());
    }
    open_path(&app, &mods::active_files(&paths, &db, &mod_id)?)
}

/// Opens the folder with a game's files in the library, for a full game,
/// shareware episode or demo alike.
#[tauri::command]
#[specta::specta]
pub fn open_game_folder(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    db: State<'_, Db>,
    install_id: String,
) -> CommandResult<()> {
    if !library::list(&db)?.iter().any(|i| i.id == install_id) {
        return Err(Error::NotFound(format!("install {install_id}")).into());
    }
    open_path(&app, &paths.library.join(&install_id).join("base"))
}

/// Opens a web page or Word document shipped with a mod in the browser or
/// its app; the app never shows HTML itself.
#[tauri::command]
#[specta::specta]
pub async fn open_mod_readme(app: AppHandle, mod_id: String, file: String) -> CommandResult<()> {
    let path = {
        let app = app.clone();
        blocking(move || {
            readme::file_path(
                &app.state::<AppPaths>(),
                &app.state::<Db>(),
                &part_name(&app),
                &mod_id,
                &file,
            )
        })
        .await?
    };
    open_path(&app, &path)
}

/// Opens a web page or Word document of a game in the library, as
/// [`open_mod_readme`].
#[tauri::command]
#[specta::specta]
pub async fn open_game_readme(
    app: AppHandle,
    install_id: String,
    file: String,
) -> CommandResult<()> {
    let path = {
        let app = app.clone();
        blocking(move || {
            readme::game_file_path(
                &app.state::<AppPaths>(),
                &app.state::<Db>(),
                &install_id,
                &file,
            )
        })
        .await?
    };
    open_path(&app, &path)
}

/// The documents in a folder or ZIP not installed yet, the README first.
#[tauri::command]
#[specta::specta]
pub async fn readmes_at(path: String) -> CommandResult<Vec<Readme>> {
    blocking(move || readme::at(Path::new(&path))).await
}

/// Opens a web page or Word document in a folder or ZIP not installed yet,
/// as [`open_mod_readme`].
#[tauri::command]
#[specta::specta]
pub async fn open_readme_at(app: AppHandle, path: String, file: String) -> CommandResult<()> {
    let page = {
        let app = app.clone();
        blocking(move || readme::file_path_at(&app.state::<AppPaths>(), Path::new(&path), &file))
            .await?
    };
    open_path(&app, &page)
}

/// Shows a folder in the system's file manager, or a file in its app.
fn open_path(app: &AppHandle, path: &Path) -> CommandResult<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_path(path.display().to_string(), None::<&str>)
        .map_err(|e| Error::from(std::io::Error::other(e.to_string())))?;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn list_backups(db: State<'_, Db>, profile_id: String) -> CommandResult<Vec<Backup>> {
    Ok(backups::list(&db, &profile_id)?)
}

/// Backs up one save, or with `file` unset everything the game wrote.
/// `None` if there was nothing to back up.
#[tauri::command]
#[specta::specta]
pub async fn create_backup(
    app: AppHandle,
    profile_id: String,
    label: Option<String>,
    file: Option<String>,
) -> CommandResult<Option<Backup>> {
    let id = profile_id.clone();
    with_profile_locked(&app, &profile_id, move |paths, db| {
        let files: Vec<String> = file.into_iter().collect();
        let contents = if files.is_empty() {
            Contents::State
        } else {
            Contents::Files(&files)
        };
        backups::create(paths, db, &id, contents, Origin::User(label.as_deref()))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn backup_saves(app: AppHandle, backup_id: u32) -> CommandResult<Vec<SaveFile>> {
    blocking(move || backups::saves_in(&app.state::<Db>(), backup_id)).await
}

/// The backup made when this mod or game was removed before, to offer
/// when it's added again.
#[tauri::command]
#[specta::specta]
pub async fn earlier_backup(
    app: AppHandle,
    profile_id: String,
) -> CommandResult<Option<backups::EarlierBackup>> {
    blocking(move || backups::earlier(&app.state::<Db>(), &profile_id)).await
}

/// Restores or declines the backup [`earlier_backup`] offered.
#[tauri::command]
#[specta::specta]
pub async fn answer_earlier_backup(
    app: AppHandle,
    profile_id: String,
    backup_id: u32,
    restore: bool,
) -> CommandResult<()> {
    let id = profile_id.clone();
    with_profile_locked(&app, &id, move |paths, db| {
        backups::answer_earlier(paths, db, &profile_id, backup_id, restore)
    })
    .await
}

/// Restores a backup's saves (all its files with `include_other`), or only
/// its `file`, optionally into the slot file `target`. What's there now is
/// backed up first.
#[tauri::command]
#[specta::specta]
pub async fn restore_backup(
    app: AppHandle,
    backup_id: u32,
    file: Option<String>,
    target: Option<String>,
    include_other: bool,
) -> CommandResult<bool> {
    let profile_id = backups::get(&app.state::<Db>(), backup_id)?.profile_id;
    with_profile_locked(&app, &profile_id, move |paths, db| {
        backups::restore(
            paths,
            db,
            backup_id,
            file.as_deref(),
            target.as_deref(),
            include_other,
        )
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn delete_backup(db: State<'_, Db>, backup_id: u32) -> CommandResult<()> {
    Ok(backups::delete(&db, backup_id)?)
}

#[tauri::command]
#[specta::specta]
pub async fn export_backup(app: AppHandle, backup_id: u32, path: String) -> CommandResult<()> {
    blocking(move || backups::export(&app.state::<Db>(), backup_id, Path::new(&path))).await
}

/// What exporting a game or mod would write, and with `dest` the folder
/// it would go to there and the space free.
#[tauri::command]
#[specta::specta]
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
#[specta::specta]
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

/// Opens a folder an export wrote, known by its manifest.
#[tauri::command]
#[specta::specta]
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
    if !at.join(export::MANIFEST).is_file() {
        return Err(Error::NotFound(format!("export in {path}")).into());
    }
    open_path(&app, at)
}

/// The saves lying in a folder, such as an old copy of the game.
#[tauri::command]
#[specta::specta]
pub async fn folder_saves(
    app: AppHandle,
    profile_id: String,
    path: String,
) -> CommandResult<backups::FolderSaves> {
    blocking(move || backups::folder_saves(&app.state::<Db>(), &profile_id, Path::new(&path))).await
}

/// Restores saves from a folder, as [`restore_backup`] does from a backup;
/// files the folder doesn't place go into the game's folder `part`.
#[tauri::command]
#[specta::specta]
pub async fn restore_folder(
    app: AppHandle,
    profile_id: String,
    path: String,
    part: Option<String>,
    file: Option<String>,
    target: Option<String>,
    include_other: bool,
) -> CommandResult<bool> {
    let id = profile_id.clone();
    with_profile_locked(&app, &id, move |paths, db| {
        backups::restore_folder(
            paths,
            db,
            &profile_id,
            Path::new(&path),
            part.as_deref(),
            file.as_deref(),
            target.as_deref(),
            include_other,
        )
    })
    .await
}

/// Adds a ZIP of saves as a new backup of the profile.
#[tauri::command]
#[specta::specta]
pub async fn import_backup(
    app: AppHandle,
    profile_id: String,
    path: String,
) -> CommandResult<Backup> {
    blocking(move || {
        backups::import(
            &app.state::<AppPaths>(),
            &app.state::<Db>(),
            &profile_id,
            Path::new(&path),
        )
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn backup_settings(db: State<'_, Db>) -> CommandResult<BackupSettings> {
    Ok(backups::get_settings(&db)?)
}

#[tauri::command]
#[specta::specta]
pub fn set_backup_settings(db: State<'_, Db>, settings: BackupSettings) -> CommandResult<()> {
    Ok(backups::set_settings(&db, &settings)?)
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DisplayOptionsView {
    pub options: dosconf::DisplayOptions,
    /// Options the user's own DOSBox settings for all games override.
    pub overridden: Vec<String>,
}

/// The simple display options on the settings page.
#[tauri::command]
#[specta::specta]
pub fn display_options(
    paths: State<'_, AppPaths>,
    db: State<'_, Db>,
) -> CommandResult<DisplayOptionsView> {
    Ok(DisplayOptionsView {
        options: dosconf::options(&db)?,
        overridden: dosconf::overridden_options(&paths)?,
    })
}

#[tauri::command]
#[specta::specta]
pub fn set_display_options(
    db: State<'_, Db>,
    options: dosconf::DisplayOptions,
) -> CommandResult<()> {
    Ok(dosconf::set_options(&db, &options)?)
}

/// Whether BloogBase's window is in fullscreen.
#[tauri::command]
#[specta::specta]
pub fn window_fullscreen(app: AppHandle) -> bool {
    app_window::is_fullscreen(&app)
}

/// Puts BloogBase's window in or out of fullscreen.
#[tauri::command]
#[specta::specta]
pub fn set_window_fullscreen(app: AppHandle, on: bool) -> CommandResult<()> {
    Ok(app_window::set_fullscreen(&app, on)?)
}

/// Colours the window's title bar in the app's theme (Windows only).
#[tauri::command]
#[specta::specta]
pub fn set_title_bar_theme(app: AppHandle, light: bool) {
    app_window::set_title_bar(&app, light);
}

/// Whether BloogBase starts in fullscreen, from the settings page.
#[tauri::command]
#[specta::specta]
pub fn start_fullscreen(db: State<'_, Db>) -> CommandResult<bool> {
    Ok(app_window::start_fullscreen(&db)?)
}

#[tauri::command]
#[specta::specta]
pub fn set_start_fullscreen(db: State<'_, Db>, on: bool) -> CommandResult<()> {
    Ok(app_window::set_start_fullscreen(&db, on)?)
}

/// Whether Keen 1-3 fire with Space, from the settings page.
#[tauri::command]
#[specta::specta]
pub fn one_button_firing(db: State<'_, Db>) -> CommandResult<bool> {
    Ok(firing::enabled(&db)?)
}

#[tauri::command]
#[specta::specta]
pub fn set_one_button_firing(db: State<'_, Db>, on: bool) -> CommandResult<()> {
    Ok(firing::set_enabled(&db, on)?)
}

/// Sound, music, the score box and keys for all games, from the settings page.
#[tauri::command]
#[specta::specta]
pub fn game_settings(db: State<'_, Db>) -> CommandResult<crate::game_settings::GameSettings> {
    Ok(crate::game_settings::get(&db)?)
}

#[tauri::command]
#[specta::specta]
pub fn set_game_settings(
    db: State<'_, Db>,
    settings: crate::game_settings::GameSettings,
) -> CommandResult<()> {
    Ok(crate::game_settings::set(&db, &settings)?)
}

/// Where a profile stands with one-button firing, whether it's on or not;
/// `None` for games without it.
#[tauri::command]
#[specta::specta]
pub fn profile_firing(db: State<'_, Db>, profile_id: String) -> CommandResult<Option<Firing>> {
    let (profile, layers) = profiles::get(&db, &profile_id)?;
    let Some(game) = catalog::game(&profile.game_id) else {
        return Ok(None);
    };
    let recipe = layers.mod_layer.as_ref().map(|m| &m.recipe);
    Ok(firing::profile_status(
        game,
        recipe.unwrap_or(&Recipe::Episode),
        &layers.sources(),
        profile.version_id.as_deref(),
    ))
}

/// Which game controller is connected, for the controls the frontend shows
/// first and their labels: its layout as the player chose it or as found.
/// None where that can't be told.
#[tauri::command]
#[specta::specta]
pub async fn controller_connected(app: AppHandle) -> Option<crate::controller::Controller> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::controller::connected_as_chosen(&app.state::<Db>())
    })
    .await
    .unwrap_or(None)
}

/// The controller layout the player chose in the settings; none to find it.
#[tauri::command]
#[specta::specta]
pub fn controller_layout(
    db: State<'_, Db>,
) -> CommandResult<Option<crate::controller::Controller>> {
    Ok(crate::controller::chosen(&db)?)
}

#[tauri::command]
#[specta::specta]
pub fn set_controller_layout(
    db: State<'_, Db>,
    layout: Option<crate::controller::Controller>,
) -> CommandResult<()> {
    Ok(crate::controller::set_chosen(&db, layout)?)
}

/// The custom patches a profile's page shows: a game's to edit, or how a
/// mod takes those of the game copy it's played on.
#[tauri::command]
#[specta::specta]
pub fn profile_custom_patches(
    db: State<'_, Db>,
    profile_id: String,
) -> CommandResult<Option<custom_patches::ProfilePatches>> {
    Ok(custom_patches::profile_view(&db, &profile_id)?)
}

/// Stores the custom patches of a game profile's copy; refused with the
/// first line the patcher would stop at or BloogBase writes itself.
#[tauri::command]
#[specta::specta]
pub fn set_custom_patches(
    db: State<'_, Db>,
    profile_id: String,
    text: String,
) -> CommandResult<Option<custom_patches::BadLine>> {
    Ok(custom_patches::set_for_profile(&db, &profile_id, &text)?)
}

/// The machine a profile's mod needs instead of the default one, if any.
#[tauri::command]
#[specta::specta]
pub fn profile_machine(db: State<'_, Db>, profile_id: String) -> CommandResult<Option<Machine>> {
    let (_, layers) = profiles::get(&db, &profile_id)?;
    Ok(dosconf::mod_machine(&layers))
}

/// The DOSBox config layers: the global override, and with `profile_id`
/// that profile's layers and the effective result.
#[tauri::command]
#[specta::specta]
pub fn config_view(
    paths: State<'_, AppPaths>,
    db: State<'_, Db>,
    profile_id: Option<String>,
    // The app's, which names the variant in the window title.
    language: String,
) -> CommandResult<ConfigView> {
    Ok(dosconf::view(
        &paths,
        &db,
        profile_id.as_deref(),
        &language,
    )?)
}

/// Saves the global override, or a profile's with `profile_id`.
#[tauri::command]
#[specta::specta]
pub fn save_config(
    paths: State<'_, AppPaths>,
    db: State<'_, Db>,
    profile_id: Option<String>,
    text: String,
) -> CommandResult<Vec<ConfigWarning>> {
    Ok(dosconf::save(&paths, &db, profile_id.as_deref(), &text)?)
}

#[tauri::command]
#[specta::specta]
pub fn reset_config(
    paths: State<'_, AppPaths>,
    db: State<'_, Db>,
    profile_id: Option<String>,
) -> CommandResult<()> {
    Ok(dosconf::reset(&paths, &db, profile_id.as_deref())?)
}

/// Looks at a folder or ZIP and reports the mod found in it, for the user to confirm.
#[tauri::command]
#[specta::specta]
pub async fn inspect_mod(app: AppHandle, path: String) -> CommandResult<ModInfo> {
    blocking(move || {
        let known = files_match(&app, &path);
        let hint = known.as_ref().map(|(e, _)| e.game.as_str());
        let mut info = mods::inspect(Path::new(&path), hint)?;
        index_match(&app, &path, &mut info, known);
        find_base_mods(&app, &mut info);
        find_bundled_game(&app, &path, &mut info);
        Ok(info)
    })
    .await
}

/// The index entry and download whose files are in `path`, a mod the
/// player has on disk.
fn files_match(app: &AppHandle, path: &str) -> Option<(mod_index::IndexEntry, usize)> {
    let source = crate::source::Source::open(Path::new(path)).ok()?;
    app.state::<ModIndex>().entry_for_files(&source)
}

/// Ties `info`, found in `path`, to the index entry whose download it is,
/// else to `known`, the mod whose files it has.
fn index_match(
    app: &AppHandle,
    path: &str,
    info: &mut ModInfo,
    known: Option<(mod_index::IndexEntry, usize)>,
) {
    if let Some(e) = app
        .state::<ModIndex>()
        .entry_for_archive(Path::new(path), &info.game_id)
    {
        info.index_id = Some(e.id);
    } else if let Some((e, i)) = known.filter(|(e, _)| e.game == info.game_id) {
        info.index_version = Curated::new(&e, i).version;
        info.index_id = Some(e.id);
        info.index_files = true;
    }
}

/// For each way to start `info` that lacks files, the mod it's made to be
/// copied over (see [`mods::needed_mod`]); for levels alone, the one their
/// archive names ([`mods::named_mod`]). Among the index's and the library's
/// for the same game; mods played over another one never are.
fn find_base_mods(app: &AppHandle, info: &mut ModInfo) {
    let levels_for =
        |o: &mods::RecipeOption| o.missing_files.is_empty() && o.recipe == Recipe::Episode;
    let named = info
        .made_for
        .clone()
        .filter(|_| info.recipes.iter().any(levels_for));
    if named.is_none() && info.recipes.iter().all(|o| o.missing_files.is_empty()) {
        return;
    }
    let paths = app.state::<AppPaths>();
    let db = app.state::<Db>();
    let index = app.state::<ModIndex>().entries();
    let installed = mods::list(&db).unwrap_or_default();
    let candidates: Vec<mods::BaseCandidate> = index
        .into_iter()
        .filter(|e| e.game == info.game_id && e.extends.is_none())
        .map(|e| mods::BaseCandidate {
            mod_id: mods::find_by_index(&db, &e.id).ok().flatten(),
            name: e.name,
            index_id: Some(e.id),
            files: None,
            provides: e.provides,
            standalone: e.standalone,
        })
        .chain(
            installed
                .into_iter()
                .filter(|m| m.game_id == info.game_id && m.extends.is_none())
                .map(|m| mods::BaseCandidate {
                    files: mods::active_files(&paths, &db, &m.id).ok(),
                    standalone: mods::standalone(&db, &m.id).unwrap_or(false),
                    name: m.name,
                    mod_id: Some(m.id),
                    index_id: m.index_id,
                    provides: Vec::new(),
                }),
        )
        .collect();
    for option in &mut info.recipes {
        option.made_for = named.clone().filter(|_| levels_for(option));
        option.base_mod = match &named {
            Some(name) if levels_for(option) => mods::named_mod(name, &candidates),
            _ => mods::needed_mod(&option.missing_files, &candidates),
        };
    }
}

/// Whether a folder or ZIP dropped on the window holds games or a mod.
#[tauri::command]
#[specta::specta]
pub async fn inspect_dropped(app: AppHandle, path: String) -> CommandResult<Dropped> {
    blocking(move || {
        // Recognised by its manifest before anything else, also in a ZIP.
        let paths = app.state::<AppPaths>();
        let dir = export::unpack(&paths, Path::new(&path))?.unwrap_or_else(|| PathBuf::from(&path));
        if let Some(m) = export::manifest_in(&dir)? {
            let summary = export::summary(&paths, &app.state::<Db>(), &dir, &m)?;
            return Ok(Dropped::Export {
                summary: Box::new(summary),
            });
        }
        let known = files_match(&app, &path);
        let mut dropped = match &known {
            // Its own programs and data, which may not look like a mod.
            Some((e, _)) => Dropped::Mod {
                info: Box::new(mods::inspect(Path::new(&path), Some(&e.game))?),
            },
            None => mods::classify(Path::new(&path))?,
        };
        if let Dropped::Mod { info } = &mut dropped {
            index_match(&app, &path, info, known);
            find_base_mods(&app, info);
            find_bundled_game(&app, &path, info);
        }
        Ok(dropped)
    })
    .await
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
#[specta::specta]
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
    let (a, d, o, mm) = (app.clone(), dir.clone(), origin.to_path_buf(), m.clone());
    let games = blocking(move || {
        export::import_game(
            &a.state::<AppPaths>(),
            &a.state::<Db>(),
            &d,
            &o,
            &mm,
            &options,
        )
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
                let mod_id = profiles::get(&app.state::<Db>(), &profile_id)?.0.mod_id;
                let (a, d, mm) = (app.clone(), dir.clone(), m.clone());
                blocking(move || {
                    let _claim = a.state::<Running>().claim_all(mod_id.clone())?;
                    let paths = a.state::<AppPaths>();
                    let staging = export::stage(&paths, &d, &mm, &[export::Origin::Mod])?;
                    let installed =
                        export::install_mod(&paths, &a.state::<Db>(), &staging, &mm, mod_id);
                    let _ = std::fs::remove_dir_all(&staging);
                    installed
                })
                .await?;
            }
            profile_id
        }
        (Some(_), None) => import_mod(&app, &dir, &m).await?,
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
async fn import_mod(app: &AppHandle, dir: &Path, m: &export::Manifest) -> Result<String> {
    let entry = m
        .mod_details
        .as_ref()
        .and_then(|d| d.index_id.as_deref())
        .and_then(|id| app.state::<ModIndex>().entry(id));
    if let Some(entry) = &entry
        && let Some(installed) = import_from_archive(app, dir, m, entry).await?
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
    let installed = tauri::async_runtime::spawn_blocking(move || {
        let (paths, db) = (a.state::<AppPaths>(), a.state::<Db>());
        match (e, download) {
            (Some(entry), Some(download)) => {
                let curated = Curated::new(&entry, download).without_variants();
                let install_id = export::install_for(&db, &mm)?;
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
            _ => export::install_mod(&paths, &db, &s, &mm, None),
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
    let installed = tauri::async_runtime::spawn_blocking(move || {
        let db = a.state::<Db>();
        let install_id = export::install_for(&db, &mm)?;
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

/// The game lying next to the mod, when the library has no copy of it.
fn find_bundled_game(app: &AppHandle, path: &str, info: &mut ModInfo) {
    let db = app.state::<Db>();
    info.bundled_game =
        library::bundled_game(&db, Path::new(path), &info.game_id).unwrap_or_else(|e| {
            tracing::warn!("could not look for the game next to the mod: {e}");
            None
        });
}

/// Imports the `bundled_game` found next to a mod; empty when the library
/// has that release by now.
#[tauri::command]
#[specta::specta]
pub async fn import_bundled_game(
    app: AppHandle,
    path: String,
    version_id: String,
) -> CommandResult<Vec<Install>> {
    blocking(move || {
        let (paths, db) = (app.state::<AppPaths>(), app.state::<Db>());
        let path = Path::new(&path);
        let install = library::import_bundled(&paths, &db, path, &version_id)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        warn_if_damaged(&app, path, &name);
        Ok(install.into_iter().collect())
    })
    .await
}

/// Installs a mod inspected with `inspect_mod` and creates its play profile.
#[tauri::command]
#[specta::specta]
pub async fn install_mod(app: AppHandle, request: InstallModRequest) -> CommandResult<Mod> {
    blocking(move || {
        let paths = app.state::<AppPaths>();
        // Replacing must not swap files under a running game.
        let claim = app.state::<Running>().claim_all(&request.replace)?;
        let m = mods::install(&paths, &app.state::<Db>(), &request)?;
        drop(claim);
        warn_if_damaged(&app, Path::new(&request.path), &m.name);
        // Installed by hand from an index download.
        link_installed(&app);
        // The mod keeps its own copy of the archive.
        let downloads = keenwiki_downloads(&paths);
        if Path::new(&request.path).starts_with(&downloads) {
            let _ = std::fs::remove_dir_all(&downloads);
        }
        Ok(m)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn list_mods(db: State<'_, Db>) -> CommandResult<Vec<Mod>> {
    Ok(mods::list(&db)?)
}

/// The documents shipped with a mod, the README first; empty
/// when it has none.
#[tauri::command]
#[specta::specta]
pub async fn mod_readmes(app: AppHandle, mod_id: String) -> CommandResult<Vec<Readme>> {
    blocking(move || {
        readme::for_mod(
            &app.state::<AppPaths>(),
            &app.state::<Db>(),
            &part_name(&app),
            &mod_id,
        )
    })
    .await
}

/// The name a further archive of an index entry is kept under, for
/// [`readme::PartName`].
fn part_name(app: &AppHandle) -> impl Fn(&str, &str) -> Option<String> + '_ {
    move |entry, key| {
        let entry = app.state::<ModIndex>().entry(entry)?;
        let url = &entry.downloads.first()?.parts.get(key)?.url;
        Some(crate::downloads::url_file_name(url).to_string())
    }
}

/// The documents of a game in the library, the README first; empty when it
/// has none.
#[tauri::command]
#[specta::specta]
pub async fn game_readmes(app: AppHandle, install_id: String) -> CommandResult<Vec<Readme>> {
    blocking(move || readme::for_game(&app.state::<AppPaths>(), &app.state::<Db>(), &install_id))
        .await
}

/// The installs a mod can be played on.
#[tauri::command]
#[specta::specta]
pub async fn mod_installs(app: AppHandle, mod_id: String) -> CommandResult<Vec<Install>> {
    blocking(move || mods::fitting_installs(&app.state::<Db>(), &mod_id)).await
}

/// Plays a mod on another install it fits.
#[tauri::command]
#[specta::specta]
pub async fn set_mod_install(
    app: AppHandle,
    mod_id: String,
    install_id: String,
) -> CommandResult<()> {
    // The profile id equals the mod id.
    let id = mod_id.clone();
    with_profile_locked(&app, &id, move |_, db| {
        mods::set_install(db, &mod_id, &install_id)
    })
    .await
}

/// Removes a mod and its profile; `keep_saves` archives the saves first.
#[tauri::command]
#[specta::specta]
pub async fn delete_mod(app: AppHandle, mod_id: String, keep_saves: bool) -> CommandResult<()> {
    // Profile ids equal mod ids; claiming them keeps a launch from racing the
    // removal, of the mods played over this one too.
    let mut claimed = vec![mod_id.clone()];
    claimed.extend(mods::extensions(&app.state::<Db>(), &mod_id)?);
    let _claim = app.state::<Running>().claim_all(claimed)?;
    let a = app.clone();
    let id = mod_id.clone();
    blocking(move || mods::delete(&a.state::<AppPaths>(), &a.state::<Db>(), &id, keep_saves)).await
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

/// What a pasted KeenWiki link leads to: the curated index entry for that
/// page if there is one (§9.3 step 2), otherwise what the page says.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KeenwikiLookup {
    pub page_url: String,
    pub index_id: Option<String>,
    pub page: Option<WikiMod>,
}

#[tauri::command]
#[specta::specta]
pub async fn lookup_keenwiki(app: AppHandle, url: String) -> CommandResult<KeenwikiLookup> {
    let page_url = keenwiki::page_url(&url)?;
    let in_index = |page: &str| {
        app.state::<ModIndex>()
            .entries()
            .into_iter()
            .find(|e| {
                e.links
                    .keenwiki
                    .as_deref()
                    .is_some_and(|k| keenwiki::same_page(k, page))
            })
            .map(|e| e.id)
    };
    if let Some(id) = in_index(&page_url) {
        return Ok(KeenwikiLookup {
            page_url,
            index_id: Some(id),
            page: None,
        });
    }
    let cache = app.state::<AppPaths>().cache.join("keenwiki");
    let html = keenwiki::fetch(&cache, &page_url).await?;
    let page = keenwiki::parse(&html, &page_url)?;
    Ok(KeenwikiLookup {
        page_url,
        // The page may have been reached under another name.
        index_id: in_index(&page.page_url),
        page: Some(page),
    })
}

/// Empties the cache of KeenWiki pages, e.g. after a page was fixed.
#[tauri::command]
#[specta::specta]
pub fn clear_keenwiki_cache(paths: State<'_, AppPaths>) -> CommandResult<()> {
    Ok(keenwiki::clear_cache(&paths.cache.join("keenwiki"))?)
}

/// What a mod's KeenWiki page offers compared to the installed version.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModUpdate {
    pub status: UpdateStatus,
    pub page: WikiMod,
    /// What was taken over from the page because it changed there.
    pub refreshed: Vec<mods::PageDetail>,
}

/// Checks a mod's KeenWiki page for a newer download and takes over what the
/// page now says about the mod. The page comes from the cache when it was
/// read today.
#[tauri::command]
#[specta::specta]
pub async fn check_mod_update(app: AppHandle, mod_id: String) -> CommandResult<ModUpdate> {
    let (page_url, url, version) = mods::origin(&app.state::<Db>(), &mod_id)?;
    let page_url = page_url.ok_or_else(|| Error::NotFound(format!("KeenWiki page of {mod_id}")))?;
    let cache = app.state::<AppPaths>().cache.join("keenwiki");
    let html = keenwiki::fetch(&cache, &page_url).await?;
    let page = keenwiki::parse(&html, &page_url)?;
    let refreshed = mods::refresh_details(&app.state::<Db>(), &mod_id, &page)?;
    Ok(ModUpdate {
        status: keenwiki::update_status(&page, &url, version.as_deref()),
        page,
        refreshed,
    })
}

/// A downloaded KeenWiki mod, ready for `install_mod`.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KeenwikiDownload {
    pub path: String,
    pub info: ModInfo,
}

/// Downloads one of a KeenWiki page's links and inspects it. `game_id` is
/// the page's episode, used when the files don't tell.
#[tauri::command]
#[specta::specta]
pub async fn download_keenwiki_mod(
    app: AppHandle,
    url: String,
    game_id: Option<String>,
) -> CommandResult<KeenwikiDownload> {
    let dir = keenwiki_downloads(&app.state::<AppPaths>());
    let path = keenwiki::download(&dir, &url, &|received, total| {
        let _ = keenwiki::KeenwikiProgress {
            url: url.clone(),
            // Downloads stop at 256 MB.
            received: received as u32,
            total: total.min(u64::from(u32::MAX)) as u32,
        }
        .emit(&app);
    })
    .await?;
    let p = path.clone();
    let a = app.clone();
    let info = blocking(move || {
        let path = p.display().to_string();
        let known = files_match(&a, &path);
        let hint = known.as_ref().map(|(e, _)| e.game.clone()).or(game_id);
        let mut info = mods::inspect(&p, hint.as_deref())?;
        // The page may not be the one the index links, the download may be.
        index_match(&a, &path, &mut info, known);
        find_base_mods(&a, &mut info);
        Ok(info)
    })
    .await?;
    Ok(KeenwikiDownload {
        path: path.display().to_string(),
        info,
    })
}

fn keenwiki_downloads(paths: &AppPaths) -> PathBuf {
    paths.cache.join("downloads").join("keenwiki")
}

/// A GitHub link suggesting a KeenWiki mod for the index, with a draft entry.
#[tauri::command]
#[specta::specta]
pub fn index_suggestion_url(db: State<'_, Db>, mod_id: String) -> CommandResult<String> {
    Ok(mods::index_suggestion(&db, &mod_id)?)
}

#[tauri::command]
#[specta::specta]
pub fn index_status(index: State<'_, ModIndex>) -> IndexStatus {
    index.status()
}

/// Checks for a new mod index; `force` even if the last check was recent.
#[tauri::command]
#[specta::specta]
pub async fn refresh_index(app: AppHandle, force: bool) -> IndexStatus {
    let status = app.state::<ModIndex>().refresh(force).await;
    link_installed(&app);
    let _ = IndexUpdated(status.clone()).emit(&app);
    status
}

/// See [`mod_index::link_installed`], [`mod_index::follow_roots`] and
/// [`mod_index::follow_entries`]; a failure only leaves mods untied or as
/// they were.
pub fn link_installed(app: &AppHandle) {
    if let Err(e) = mod_index::link_installed(
        &app.state::<ModIndex>(),
        &app.state::<Db>(),
        &app.state::<AppPaths>(),
    ) {
        tracing::warn!("could not tie installed mods to the index: {e}");
    }
    if let Err(e) = mod_index::follow_roots(
        &app.state::<ModIndex>(),
        &app.state::<Db>(),
        &app.state::<AppPaths>(),
        &app.state::<Running>(),
    ) {
        tracing::warn!("could not move installed mods to their entry's root: {e}");
    }
    if let Err(e) = mod_index::follow_entries(
        &app.state::<ModIndex>(),
        &app.state::<Db>(),
        &app.state::<AppPaths>(),
        &app.state::<Running>(),
    ) {
        tracing::warn!("could not have installed mods follow their entry: {e}");
    }
    convert_variants(app);
}

/// Turns installed mods into ones with their entry's variants, in the
/// background: it may download archives (§9.7). Without a network they
/// stay as they are until the next index check; one run at a time.
fn convert_variants(app: &AppHandle) {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let todo = match mod_index::variants_to_convert(&app.state::<ModIndex>(), &app.state::<Db>()) {
        Ok(t) if !t.is_empty() => t,
        Ok(_) => return,
        Err(e) => {
            tracing::warn!("could not look for mods to get variants: {e}");
            return;
        }
    };
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for t in todo {
            if let Err(e) = convert_one(&app, &t).await {
                tracing::warn!("mod {} keeps its files until the next check: {e}", t.mod_id);
            }
        }
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

/// [`convert_variants`] for one mod.
async fn convert_one(app: &AppHandle, t: &mod_index::ToConvert) -> Result<()> {
    match convert_mod(app, &t.mod_id, &t.entry, &|_, _| {}).await? {
        true => {
            // The UI reads profiles and mods again.
            let _ = mod_index::IndexUpdated(app.state::<ModIndex>().status()).emit(app);
        }
        false => tracing::info!("mod {} runs; it gets its variants later", t.mod_id),
    }
    Ok(())
}

/// Turns `mod_id` into a mod with the variants of `entry`
/// ([`mods::convert_to_variants`]), from its kept archive, or the download,
/// and the parts, downloaded with `progress`. `false` while it runs.
async fn convert_mod(
    app: &AppHandle,
    mod_id: &str,
    entry: &mod_index::IndexEntry,
    progress: &impl Fn(u64, u64),
) -> Result<bool> {
    let paths = app.state::<AppPaths>().inner().clone();
    let mut c = Curated::new(entry, 0);
    let kept = mods::kept_archive(&paths, mod_id, &c.url).filter(|p| {
        std::fs::read(p)
            .is_ok_and(|d| crate::detect::sha256_hex(&d).eq_ignore_ascii_case(&c.sha256))
    });
    let downloaded = match kept {
        Some(_) => None,
        None => Some(mod_index::archive(&paths.cache, entry, None, progress).await?),
    };
    let parts = mod_index::parts(
        &paths.cache,
        entry,
        &std::collections::BTreeMap::new(),
        progress,
    )
    .await?;
    c.part_files = parts.clone();
    // A copy: the kept one's folder gets replaced while it's read.
    let main = paths.cache.join(format!("mod-{mod_id}-variants.zip"));
    let from = kept
        .clone()
        .or_else(|| downloaded.as_ref().map(|a| a.path.clone()))
        .expect("one of them");
    std::fs::copy(&from, &main)?;
    let a = app.clone();
    let (mod_id, archive) = (mod_id.to_string(), main.clone());
    let result = tauri::async_runtime::spawn_blocking(move || {
        mods::convert_to_variants(
            &a.state::<AppPaths>(),
            &a.state::<Db>(),
            &a.state::<Running>(),
            &mod_id,
            &c,
            &archive,
        )
    })
    .await
    .map_err(Error::from)
    .and_then(|r| r);
    let _ = std::fs::remove_file(&main);
    for path in parts.values() {
        let _ = std::fs::remove_file(path);
    }
    drop(downloaded);
    result
}

/// The mods in the index, with what's installed already.
#[tauri::command]
#[specta::specta]
pub fn index_mods(index: State<'_, ModIndex>, db: State<'_, Db>) -> CommandResult<Vec<IndexMod>> {
    Ok(mod_index::list(&index, &db)?)
}

/// The series of the index, with the parts this app shows.
#[tauri::command]
#[specta::specta]
pub fn index_series(index: State<'_, ModIndex>) -> Vec<mod_index::IndexSeries> {
    index.series()
}

/// Downloads a mod from the index and installs it, or updates it when it's
/// installed already. Without `install_id` it goes on the best fitting game,
/// once a free episode for it has finished downloading; with none,
/// `without_game` lets it wait for one. `archive` is a copy of the download
/// the player has already, used instead of downloading it.
#[tauri::command]
#[specta::specta]
pub fn install_index_mod(
    app: AppHandle,
    index_id: String,
    install_id: Option<String>,
    without_game: bool,
    archive: Option<String>,
) -> Job {
    let a = app.clone();
    let id = index_id.clone();
    jobs::start(&app, JobKind::Mod, Some(index_id), |report| async move {
        let index = a.state::<ModIndex>();
        let entry = index
            .entry(&id)
            .ok_or_else(|| Error::NotFound(format!("{id} in the mod index")))?;
        // A mod played over another one needs that one first.
        let base = match &entry.extends {
            Some(base) if mods::find_by_index(&a.state::<Db>(), base)?.is_none() => Some(
                index
                    .entry(base)
                    .ok_or_else(|| Error::NotFound(format!("{base} in the mod index")))?,
            ),
            _ => None,
        };
        if let Some(base) = base {
            install_entry(&a, &report, base, None, install_id.clone(), without_game).await?;
        }
        install_entry(&a, &report, entry, archive, install_id, without_game).await
    })
}

/// How often an update waiting for its mod's game to end looks again.
const UPDATE_WAITS: std::time::Duration = std::time::Duration::from_secs(1);

/// Downloads (unless `own` is the player's copy) and installs one index
/// mod for [`install_index_mod`]. `own` may also be the player's own folder
/// or ZIP of the mod, known by its files: then they are installed as they
/// are, with the entry's recipe for that version.
async fn install_entry(
    a: &AppHandle,
    report: &jobs::Reporter,
    entry: mod_index::IndexEntry,
    own: Option<String>,
    install_id: Option<String>,
    without_game: bool,
) -> Result<()> {
    let players = own
        .as_deref()
        .and_then(|p| mod_index::players_download(&entry, Path::new(p)));
    // Kept until installed: a download goes when it's dropped.
    let (file, _archive) = match (players, own) {
        (Some(_), Some(own)) => {
            report.progress(JobPhase::Installing, 1, 1);
            (PathBuf::from(own), None)
        }
        (_, own) => {
            let cache = &a.state::<AppPaths>().cache;
            let mut archive = mod_index::archive(cache, &entry, own.map(PathBuf::from), &|r, t| {
                report.progress(JobPhase::Downloading, r, t)
            })
            .await?;
            // The variants' further archives (§9.7).
            if !entry.variants.is_empty() {
                archive.parts = mod_index::parts(
                    cache,
                    &entry,
                    &std::collections::BTreeMap::new(),
                    &|r, t| report.progress(JobPhase::Downloading, r, t),
                )
                .await?;
            }
            report.progress(JobPhase::Installing, archive.size, archive.size);
            (archive.path.clone(), Some(archive))
        }
    };
    // Right after the setup wizard the game may still be on its way.
    while !entry.needs_no_game()
        && a.state::<Jobs>().is_running(JobKind::FreeGame, |v| {
            free_games::game_of(v) == Some(entry.game.as_str())
        })
    {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }

    let mut curated = Curated::new(&entry, players.unwrap_or(0));
    match (&players, &_archive) {
        // The player's own files are one variant's: they become variants
        // at the next index check, as an installed mod would.
        (Some(_), _) => curated = curated.without_variants(),
        (None, Some(archive)) => curated.part_files = archive.parts.clone(),
        (None, None) => {}
    }
    // An update must not swap files under a running game: it waits for the
    // game to end, or for BloogBase to finish changing the mod's files.
    let existing = mods::find_by_index(&a.state::<Db>(), &curated.index_id)?;
    let claim = loop {
        match a.state::<Running>().claim_all(existing.clone()) {
            Ok(claim) => break claim,
            Err(Error::AlreadyRunning | Error::ChangingFiles) => {
                report.progress(JobPhase::Waiting, 0, 0);
                tokio::time::sleep(UPDATE_WAITS).await;
            }
            Err(e) => return Err(e),
        }
    };
    report.progress(JobPhase::Installing, 1, 1);
    let b = a.clone();
    let path = file.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let (paths, db) = (b.state::<AppPaths>(), b.state::<Db>());
        let _claim = claim;
        let install = match players {
            Some(_) => mods::install_players_files,
            None => mods::install_curated,
        };
        install(
            &paths,
            &db,
            &path,
            &curated,
            install_id.as_deref(),
            without_game,
        )
    })
    .await
    .map_err(Error::from)
    .and_then(|r| r);
    let m = result?;
    warn_if_damaged(a, &file, &m.name);
    // The player's files, the newest download's, get their variants as part
    // of the install, so the mod is ready once it's done.
    if players == Some(0) && !entry.variants.is_empty() {
        let progress = |r, t| report.progress(JobPhase::Downloading, r, t);
        match convert_mod(a, &m.id, &entry, &progress).await {
            Ok(_) => {}
            // It's installed; the next index check tries again.
            Err(e) => tracing::warn!("mod {} gets its variants later: {e}", m.id),
        }
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn runtime_status(db: State<'_, Db>) -> CommandResult<RuntimeStatus> {
    Ok(runtime::status(&db)?)
}

/// Starts downloading and installing the pinned DOSBox Staging build.
#[tauri::command]
#[specta::specta]
pub fn install_runtime(app: AppHandle) -> Job {
    let a = app.clone();
    jobs::start(&app, JobKind::Runtime, None, |report| async move {
        let paths = a.state::<AppPaths>().inner().clone();
        runtime::install(paths, &a.state::<Db>(), |phase, received, total| {
            report.progress(phase, received, total)
        })
        .await?;
        remove_old_runtimes(&a).await;
        Ok(())
    })
}

/// Removes managed DOSBox versions the pinned one replaced, unless a game
/// runs; then the next check does (`keep_runtime_current`).
async fn remove_old_runtimes(app: &AppHandle) {
    if !app.state::<Playing>().profile_ids().is_empty() {
        return;
    }
    let a = app.clone();
    let removed = tauri::async_runtime::spawn_blocking(move || {
        runtime::remove_old_managed(&a.state::<AppPaths>(), &a.state::<Db>())
    })
    .await;
    if let Ok(Err(e)) = removed {
        tracing::warn!("could not remove old DOSBox versions: {e}");
    }
}

/// Installs the pinned DOSBox Staging build when the managed one in use is
/// older (`runtime::wants_update`), as a job in the Downloads panel, which
/// then removes the old one. Games keep running on the old one; the next
/// start takes the new one, and a later check removes the old one.
pub async fn keep_runtime_current(app: &AppHandle) {
    match runtime::status(&app.state::<Db>()) {
        Ok(s) if runtime::wants_update(&s) => {
            tracing::info!(
                "updating the managed DOSBox Staging from {} to {}",
                s.active.map(|a| a.version).unwrap_or_default(),
                s.pinned_version
            );
            install_runtime(app.clone());
        }
        Ok(_) => remove_old_runtimes(app).await,
        Err(e) => tracing::warn!("could not check the DOSBox version: {e}"),
    }
}

/// Uses the given DOSBox Staging executable instead of the managed one;
/// `None` switches back.
#[tauri::command]
#[specta::specta]
pub async fn set_custom_runtime(
    app: AppHandle,
    path: Option<String>,
) -> CommandResult<RuntimeStatus> {
    blocking(move || runtime::set_custom(&app.state::<Db>(), path.as_deref().map(Path::new))).await
}

#[tauri::command]
#[specta::specta]
pub fn list_jobs(jobs: State<'_, Jobs>) -> Vec<Job> {
    jobs.list()
}

#[tauri::command]
#[specta::specta]
pub fn clear_finished_jobs(jobs: State<'_, Jobs>) {
    jobs.clear_finished();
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

#[tauri::command]
#[specta::specta]
pub fn setup_status(db: State<'_, Db>) -> CommandResult<SetupStatus> {
    Ok(settings::setup_status(&db)?)
}

#[tauri::command]
#[specta::specta]
pub fn complete_setup(db: State<'_, Db>) -> CommandResult<()> {
    settings::set(&db, settings::SETUP_COMPLETED, "1")?;
    Ok(settings::set_setup_step(&db, None)?)
}

/// The wizard step to resume at; `None` once it is finished.
#[tauri::command]
#[specta::specta]
pub fn set_setup_step(db: State<'_, Db>, step: Option<String>) -> CommandResult<()> {
    Ok(settings::set_setup_step(&db, step.as_deref())?)
}

/// What the news dialog on start knows already about the mod list.
#[tauri::command]
#[specta::specta]
pub fn index_news(db: State<'_, Db>) -> CommandResult<IndexNews> {
    Ok(settings::index_news(&db)?)
}

#[tauri::command]
#[specta::specta]
pub fn set_index_news(db: State<'_, Db>, news: IndexNews) -> CommandResult<()> {
    Ok(settings::set_index_news(&db, &news)?)
}

/// Keeps BloogBase's data in (or below) `path` from the next start on;
/// `None` goes back to the default folder. Only while the library is empty,
/// so nothing has to be moved. Returns the new data folder.
#[tauri::command]
#[specta::specta]
pub fn set_data_location(
    location: State<'_, DataLocation>,
    db: State<'_, Db>,
    path: Option<String>,
) -> CommandResult<String> {
    if settings::setup_status(&db)?.has_installs {
        return Err(Error::InvalidLocation("the library already has games".into()).into());
    }
    let root = match path {
        Some(p) => paths::root_in(Path::new(&p))?,
        None => location.default_root.clone(),
    };
    // The wizard goes on there after the restart.
    std::fs::create_dir_all(&root).map_err(Error::from)?;
    let target = Db::open(&AppPaths::new(&root).database)?;
    settings::copy_setup_step(&db, &target)?;
    paths::save_root(&location.config_dir, &location.default_root, &root)?;
    tracing::info!("data folder will be {} after a restart", root.display());
    Ok(root.display().to_string())
}

/// Closes BloogBase's window as its close button does: asks first while
/// games run (see `QuitRequested`), leaves fullscreen before it goes.
#[tauri::command]
#[specta::specta]
pub fn close_app(app: AppHandle) -> CommandResult<()> {
    if let Some(window) = app.get_webview_window("main") {
        window.close().map_err(Error::from)?;
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn restart_app(app: AppHandle) {
    app_window::leave_fullscreen(&app);
    app.restart();
}

/// Quits after [`QuitRequested`](launcher::QuitRequested): with
/// `stop_games` the running games end first, so their play time counts in
/// full; otherwise they run on, and only the time played so far counts.
#[tauri::command]
#[specta::specta]
pub async fn quit_app(app: AppHandle, stop_games: bool) {
    let playing = app.state::<Playing>();
    if stop_games {
        let ids = playing.profile_ids();
        playing.stop_all();
        // Each session is recorded once its DOSBox has exited.
        let running = app.state::<Running>();
        for _ in 0..100 {
            if !ids.iter().any(|id| running.contains(id)) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    } else {
        playing.abandon_all(&app.state::<Db>());
    }
    app_window::leave_fullscreen(&app);
    app.exit(0);
}

/// Runs file system heavy work off the async runtime.
/// Tells the frontend when files imported from `path` failed their checksum.
fn warn_if_damaged(app: &AppHandle, path: &Path, name: &str) {
    match Source::open(path).and_then(|s| s.damaged()) {
        Ok(files) if files.is_empty() => {}
        Ok(files) => {
            tracing::warn!("damaged in {}: {}", path.display(), files.join(", "));
            let _ = ArchiveDamaged {
                name: name.to_string(),
                files,
            }
            .emit(app);
        }
        Err(e) => tracing::warn!("could not check {}: {e}", path.display()),
    }
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> CommandResult<T> {
    match tauri::async_runtime::spawn_blocking(f).await {
        Ok(res) => Ok(res?),
        Err(err) => Err(Error::from(err).into()),
    }
}
