//! Display, controller and DOSBox settings, global and per profile.

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};

use crate::app_window;
use crate::catalog;
use crate::custom_patches;
use crate::db::Db;
use crate::dosconf::{self, ConfigView, ConfigWarning, Machine};
use crate::error::CommandResult;
use crate::firing::{self, Firing};
use crate::notice;
use crate::paths::AppPaths;
use crate::profiles;
use crate::quicksave::{self, QuickSave};
use crate::recipe::Recipe;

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

/// Whether notices show over the running game (Windows only), from the
/// settings page.
#[tauri::command]
#[specta::specta]
pub fn game_notices(db: State<'_, Db>) -> CommandResult<bool> {
    Ok(notice::enabled(&db)?)
}

#[tauri::command]
#[specta::specta]
pub fn set_game_notices(db: State<'_, Db>, on: bool) -> CommandResult<()> {
    Ok(notice::set_enabled(&db, on)?)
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

/// Where a profile stands with QuickSave and QuickLoad, and why they don't
/// work where they don't; `None` for games without them and mods waiting
/// for their game.
#[tauri::command]
#[specta::specta]
pub fn profile_quicksave(
    db: State<'_, Db>,
    profile_id: String,
) -> CommandResult<Option<QuickSave>> {
    let (profile, layers) = profiles::get(&db, &profile_id)?;
    let Some(game) = catalog::game(&profile.game_id) else {
        return Ok(None);
    };
    if profile.missing_game.is_some() {
        return Ok(None);
    }
    Ok(quicksave::profile_status(
        game,
        layers.mod_layer.as_ref(),
        &layers.sources(),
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

/// How loud the app's navigation sounds are for controller input.
#[tauri::command]
#[specta::specta]
pub fn pad_sounds(db: State<'_, Db>) -> CommandResult<crate::controller::PadSounds> {
    Ok(crate::controller::sounds(&db)?)
}

#[tauri::command]
#[specta::specta]
pub fn set_pad_sounds(
    db: State<'_, Db>,
    sounds: crate::controller::PadSounds,
) -> CommandResult<()> {
    Ok(crate::controller::set_sounds(&db, sounds)?)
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

/// Puts the settings page's choices back to their defaults; with
/// `dosbox_config` also the DOSBox settings for all games and each game, with
/// `custom_patches` also the custom patches of every game copy.
#[tauri::command]
#[specta::specta]
pub fn reset_settings(
    paths: State<'_, AppPaths>,
    db: State<'_, Db>,
    dosbox_config: bool,
    custom_patches: bool,
) -> CommandResult<()> {
    crate::settings::reset_preferences(&db)?;
    if dosbox_config {
        dosconf::reset_all(&paths, &db)?;
    }
    if custom_patches {
        custom_patches::clear_all(&db)?;
    }
    Ok(())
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
