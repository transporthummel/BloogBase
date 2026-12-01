//! Mods from KeenWiki: looking up a page, downloading, checking for updates.

use std::path::PathBuf;

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;

use crate::db::Db;
use crate::error::{CommandResult, Error};
use crate::keenwiki::{self, UpdateStatus, WikiMod};
use crate::mod_index::ModIndex;
use crate::mods::{self, ModInfo};
use crate::paths::AppPaths;

use super::blocking;
use super::mods::files_match;
use super::mods::find_base_mods;
use super::mods::index_match;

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

pub(super) fn keenwiki_downloads(paths: &AppPaths) -> PathBuf {
    paths.cache.join("downloads").join("keenwiki")
}
