//! Worlds and variants of a profile.

use tauri::{AppHandle, Manager};

use crate::covers;
use crate::db::Db;
use crate::error::CommandResult;
use crate::paths::AppPaths;

use super::{blocking, with_profile_locked};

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
