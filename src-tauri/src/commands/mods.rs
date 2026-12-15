//! Looking into, installing, listing and removing mods.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager, State};

use crate::db::Db;
use crate::error::CommandResult;
use crate::export;
use crate::launcher::Running;
use crate::library::{self, Install};
use crate::mod_index::{self, ModIndex};
use crate::mods::{self, Curated, Dropped, InstallModRequest, Mod, ModInfo};
use crate::paths::AppPaths;
use crate::recipe::Recipe;

use super::index::link_installed;
use super::keenwiki::keenwiki_downloads;
use super::{blocking, warn_if_damaged, with_profile_locked};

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
pub(super) fn files_match(app: &AppHandle, path: &str) -> Option<(mod_index::IndexEntry, usize)> {
    let source = crate::source::Source::open(Path::new(path)).ok()?;
    app.state::<ModIndex>().entry_for_files(&source)
}

/// Ties `info`, found in `path`, to the index entry whose download it is,
/// else to `known`, the mod whose files it has.
pub(super) fn index_match(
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
pub(super) fn find_base_mods(app: &AppHandle, info: &mut ModInfo) {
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

/// The game lying next to the mod, when the library has no copy of it.
pub(super) fn find_bundled_game(app: &AppHandle, path: &str, info: &mut ModInfo) {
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

/// Gives a mod that isn't from the index another name.
#[tauri::command]
#[specta::specta]
pub fn rename_mod(db: State<'_, Db>, mod_id: String, name: String) -> CommandResult<()> {
    Ok(mods::rename(&db, &mod_id, &name)?)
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

/// A GitHub link suggesting a KeenWiki mod for the index, with a draft entry.
#[tauri::command]
#[specta::specta]
pub fn index_suggestion_url(db: State<'_, Db>, mod_id: String) -> CommandResult<String> {
    Ok(mods::index_suggestion(&db, &mod_id)?)
}
