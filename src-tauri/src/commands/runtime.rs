//! DOSBox Staging: its status, installing it and keeping it current.

use std::path::Path;

use tauri::{AppHandle, Manager, State};

use crate::db::Db;
use crate::error::CommandResult;
use crate::jobs::{self, Job, JobKind};
use crate::launcher::Playing;
use crate::paths::AppPaths;
use crate::runtime::{self, RuntimeStatus};

use super::blocking;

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
