//! Screenshots and videos.

use tauri::{AppHandle, Manager, State};

use crate::captures::{self, Kind, Screenshot, Video, VideoIndex};
use crate::db::Db;
use crate::error::{CommandResult, Error};
use crate::paths::AppPaths;
use crate::profiles;

use super::{blocking, open_path};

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
