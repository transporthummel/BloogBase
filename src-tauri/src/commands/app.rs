//! App info, diagnostics, the setup wizard's progress, the data folder, jobs and quitting.

use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};

use crate::app_window;
use crate::db::Db;
use crate::diagnostics;
use crate::error::{CommandResult, Error};
use crate::jobs::{Job, Jobs};
use crate::launcher::{Playing, Running};
use crate::paths::{self, AppPaths};
use crate::settings::{self, IndexNews, SetupStatus};
use crate::storage::{self, StorageUsage};

use super::blocking;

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

/// Disk space per area of the data folder; walks it, so it takes a moment.
#[tauri::command]
#[specta::specta]
pub async fn storage_usage(app: AppHandle) -> CommandResult<StorageUsage> {
    blocking(move || Ok(storage::usage(&app.state::<AppPaths>()))).await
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
