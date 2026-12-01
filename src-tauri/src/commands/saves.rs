//! Saves and backups.

use std::path::Path;

use tauri::{AppHandle, Manager, State};

use crate::backups::{self, Backup, BackupSettings, Contents, Origin, SaveVersion};
use crate::db::Db;
use crate::error::CommandResult;
use crate::paths::AppPaths;
use crate::saves::{self, SaveFile};

use super::{blocking, with_profile_locked};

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
