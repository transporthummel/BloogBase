//! Tauri commands exposed to the frontend, one file per topic, and the
//! Tauri side of what they start: events, jobs, work in the background.
//! The commands themselves stay thin: validate input, call into the core
//! modules, map errors via `CommandError`.

use std::path::Path;

use tauri::{AppHandle, Manager};
use tauri_specta::Event;

use crate::db::Db;
use crate::error::{CommandResult, Error, Result};
use crate::launcher::Running;
use crate::paths::AppPaths;
use crate::source::{ArchiveDamaged, Source};

mod app;
mod captures;
mod export;
mod files;
mod index;
mod keenwiki;
mod library;
mod mods;
mod play;
mod runtime;
mod saves;
mod settings;
mod slots;

pub use app::*;
pub use captures::*;
pub use export::*;
pub use files::*;
pub use index::*;
pub use keenwiki::*;
pub use library::*;
pub use mods::*;
pub use play::*;
pub use runtime::*;
pub use saves::*;
pub use settings::*;
pub use slots::*;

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

/// Shows a folder in the system's file manager, or a file in its app.
fn open_path(app: &AppHandle, path: &Path) -> CommandResult<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_path(path.display().to_string(), None::<&str>)
        .map_err(|e| Error::from(std::io::Error::other(e.to_string())))?;
    Ok(())
}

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

/// Runs file system heavy work off the async runtime.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> CommandResult<T> {
    match tauri::async_runtime::spawn_blocking(f).await {
        Ok(res) => Ok(res?),
        Err(err) => Err(Error::from(err).into()),
    }
}
