//! Opening game and mod folders, and their readmes.

use std::path::Path;

use tauri::{AppHandle, Manager, State};

use crate::db::Db;
use crate::error::{CommandResult, Error};
use crate::library;
use crate::mod_index::ModIndex;
use crate::mods;
use crate::paths::AppPaths;
use crate::readme::{self, Readme};

use super::{blocking, open_path};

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
