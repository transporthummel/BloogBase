mod app_window;
mod backups;
mod captures;
mod catalog;
mod ckpatch;
mod commands;
mod compose;
mod controller;
mod covers;
mod custom_patches;
mod db;
mod detect;
mod diagnostics;
mod dosconf;
mod downloads;
mod error;
mod exit_screen;
mod export;
mod farewell;
mod firing;
mod free_games;
mod fs_retry;
mod game_settings;
mod insight;
mod jobs;
mod keenwiki;
mod keymap;
mod launcher;
mod launcher_copies;
mod library;
mod mod_index;
mod mods;
mod new_levels;
mod notes;
mod notice;
mod overlay_view;
mod pad_buttons;
mod patchfile;
mod paths;
mod profiles;
mod quicksave;
mod readme;
mod recipe;
mod runtime;
mod save_guard;
mod saves;
mod session;
mod settings;
mod slots;
mod source;
mod storage;
mod stores;
mod variants;
mod worlds;

pub use crate::mods::index_add;

use tauri::Manager;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, log::LevelFilter};
use tauri_plugin_window_state::StateFlags;
use tauri_specta::Event;
use tauri_specta::{collect_commands, collect_events};

use crate::commands::DataLocation;
use crate::db::Db;
use crate::jobs::Jobs;
use crate::launcher::{Playing, QuitRequested, Running, Starts};
use crate::mod_index::{IndexUpdated, ModIndex};
use crate::paths::AppPaths;

/// Where the generated TypeScript bindings for commands and events live.
/// Debug builds write them on start, tests check them; release builds never do.
#[cfg(any(debug_assertions, test))]
const BINDINGS_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/bindings.ts");

fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        // Errors come back as `{ status: "error" }` results, which `unwrap`
        // reads; tauri-specta throws them by default since 2.0.0-rc.28.
        .error_handling(tauri_specta::ErrorHandlingMode::Result)
        // One type per Rust type, as our serde attributes read and write the
        // same shape; phases would split each into `_Serialize` and
        // `_Deserialize`.
        .disable_serde_phases()
        .commands(collect_commands![
            commands::app_info,
            commands::diagnostics,
            commands::mod_report,
            commands::list_games,
            commands::list_installs,
            commands::import_games,
            commands::list_profiles,
            commands::storage_usage,
            commands::launch_profile,
            commands::cancel_launch,
            commands::profile_worlds,
            commands::rename_world,
            commands::set_world_favourite,
            commands::activate_world,
            commands::list_variants,
            commands::set_variant,
            commands::copy_captures,
            commands::delete_world,
            commands::list_saves,
            commands::save_versions,
            commands::delete_save,
            commands::list_screenshots,
            commands::profile_cover,
            commands::profile_insight,
            commands::level_names,
            commands::insight_map,
            commands::insight_thumbnails,
            commands::export_level_pictures,
            commands::insight_tiles,
            commands::insight_graphics,
            commands::insight_things,
            commands::export_things,
            commands::insight_sound,
            commands::export_sounds,
            commands::mods_after_removal,
            commands::delete_screenshot,
            commands::list_videos,
            commands::delete_video,
            commands::video_index,
            commands::open_capture_folder,
            commands::list_backups,
            commands::create_backup,
            commands::backup_saves,
            commands::restore_backup,
            commands::earlier_backup,
            commands::answer_earlier_backup,
            commands::delete_backup,
            commands::export_backup,
            commands::export_preview,
            commands::export_profile,
            commands::open_export_folder,
            commands::import_export,
            commands::import_backup,
            commands::folder_saves,
            commands::restore_folder,
            commands::backup_settings,
            commands::set_backup_settings,
            commands::display_options,
            commands::set_display_options,
            commands::window_fullscreen,
            commands::set_window_fullscreen,
            commands::set_title_bar_theme,
            commands::start_fullscreen,
            commands::set_start_fullscreen,
            commands::one_button_firing,
            commands::set_one_button_firing,
            commands::game_notices,
            commands::set_game_notices,
            commands::game_settings,
            commands::set_game_settings,
            commands::profile_firing,
            commands::profile_quicksave,
            commands::controller_connected,
            commands::controller_layout,
            commands::set_controller_layout,
            commands::pad_sounds,
            commands::set_pad_sounds,
            commands::profile_custom_patches,
            commands::set_custom_patches,
            commands::profile_note,
            commands::set_profile_note,
            commands::profile_machine,
            commands::config_view,
            commands::save_config,
            commands::reset_config,
            commands::reset_settings,
            commands::inspect_mod,
            commands::inspect_dropped,
            commands::import_bundled_game,
            commands::install_mod,
            commands::list_mods,
            commands::mod_readmes,
            commands::game_readmes,
            commands::open_mod_folder,
            commands::open_game_folder,
            commands::open_mod_readme,
            commands::open_game_readme,
            commands::readmes_at,
            commands::open_readme_at,
            commands::mod_installs,
            commands::set_mod_install,
            commands::rename_mod,
            commands::delete_mod,
            commands::remove_game,
            commands::index_status,
            commands::refresh_index,
            commands::index_mods,
            commands::index_series,
            commands::install_index_mod,
            commands::lookup_keenwiki,
            commands::check_mod_update,
            commands::clear_keenwiki_cache,
            commands::download_keenwiki_mod,
            commands::index_suggestion_url,
            commands::runtime_status,
            commands::install_runtime,
            commands::list_jobs,
            commands::clear_finished_jobs,
            commands::free_games,
            commands::install_free_game,
            commands::scan_stores,
            commands::import_store_games,
            commands::setup_status,
            commands::complete_setup,
            commands::set_setup_step,
            commands::index_news,
            commands::set_index_news,
            commands::set_data_location,
            commands::close_app,
            commands::restart_app,
            commands::quit_app,
        ])
        .events(collect_events![
            jobs::JobUpdated,
            keenwiki::KeenwikiProgress,
            launcher::GameLaunch,
            launcher::ControllerTooLate,
            launcher::PlaySessionEnded,
            launcher::QuitRequested,
            mod_index::IndexUpdated,
            insight::ContentsUpdated,
            source::ArchiveDamaged
        ])
}

#[cfg(any(debug_assertions, test))]
fn export_bindings(builder: &tauri_specta::Builder<tauri::Wry>) {
    builder
        .export(
            specta_typescript::Typescript::default().header("// @ts-nocheck\n/* eslint-disable */"),
            BINDINGS_PATH,
        )
        .expect("failed to export TypeScript bindings");
}

fn log_plugin(paths: &AppPaths) -> tauri::plugin::TauriPlugin<tauri::Wry> {
    let level = if cfg!(debug_assertions) {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    };
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .targets([
            Target::new(TargetKind::Stdout),
            Target::new(TargetKind::Folder {
                path: paths.logs.clone(),
                file_name: Some("bloogbase".into()),
            }),
        ])
        .level(level)
        // The HTML parser for KeenWiki pages logs thousands of lines per page.
        .level_for("html5ever", LevelFilter::Warn)
        .level_for("selectors", LevelFilter::Warn)
        .max_file_size(5 * 1024 * 1024)
        .rotation_strategy(RotationStrategy::KeepSome(5))
        .build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    export_bindings(&builder);

    // Before any thread or webview exists. An explicit setting wins (a
    // second instance for CDP brings its own).
    #[cfg(windows)]
    if let Some(dir) = paths::dev_webview_dir()
        && std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none()
    {
        // SAFETY: nothing else runs yet that could read the environment.
        unsafe { std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", dir) };
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // Restores the last size and position, then shows the window (it
        // starts hidden so it doesn't jump from the default size). Not
        // fullscreen: that follows the settings page, see `app_window`.
        // Not the notices over a game: the plugin would show and focus each
        // as it's made, taking the keyboard from the window while the game
        // starts (Escape, which calls the start off, among it).
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(StateFlags::all() - StateFlags::FULLSCREEN)
                .with_filter(|label| !notice::is_notice_window(label))
                .build(),
        )
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;
            // Dark until the frontend says which theme it shows.
            app_window::set_title_bar(app.handle(), false);
            #[cfg(all(windows, not(debug_assertions)))]
            disable_browser_shortcuts(app);

            let location = data_location(app)?;
            // `BLOOGBASE_DATA_DIR` keeps tests away from the real data.
            let test_dir = std::env::var_os("BLOOGBASE_DATA_DIR").filter(|d| !d.is_empty());
            let paths = data_folder(&location, test_dir.as_deref())?;
            // Registered here rather than on the builder because the log
            // directory lives inside the app data dir, known only at runtime.
            app.handle().plugin(log_plugin(&paths))?;
            saves::keep_names_in(&paths.cache);
            tracing::info!(
                "BloogBase {} starting, data dir {}",
                app.package_info().version,
                paths.root.display()
            );

            if test_dir.is_none() && paths.root != location.default_root {
                remove_unused_default(&location);
            }

            let db = Db::open(&paths.database)?;
            tracing::info!("database ready, schema version {}", db.schema_version()?);
            start_fullscreen_if_set(app.handle(), &db);
            tidy_up(&paths, &db);

            let index = ModIndex::open(&paths, mod_index::configured_url());
            tracing::info!("mod index source: {}", index.status().url);
            // Screenshots and video thumbnails are shown straight from the
            // profile folders.
            app.asset_protocol_scope()
                .allow_directory(&paths.profiles, true)?;
            std::fs::create_dir_all(covers::dir(&paths))?;
            app.asset_protocol_scope()
                .allow_directory(covers::dir(&paths), false)?;
            if let Err(e) = insight::sounds::clear(&paths) {
                tracing::warn!("could not clear the sounds played before: {e}");
            }
            app.asset_protocol_scope()
                .allow_directory(insight::sounds::dir(&paths), false)?;
            app.manage(index);
            app.manage(paths);
            app.manage(db);
            app.manage(Running::default());
            app.manage(Playing::default());
            app.manage(Starts::default());
            app.manage(Jobs::default());
            app.manage(commands::Written::default());
            app.manage(location);

            check_index_regularly(app.handle().clone());
            classify_mods(app.handle().clone());
            Ok(())
        })
        .on_window_event(on_window_event)
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = event
                && ask_before_quitting(app)
            {
                api.prevent_exit();
            }
        });
}

/// Where the data folder pointer lives, and the default data folder: in
/// debug builds `.local/dev-data` for both.
fn data_location(app: &tauri::App) -> tauri::Result<DataLocation> {
    Ok(match paths::dev_root() {
        Some(dev) => DataLocation {
            config_dir: dev.clone(),
            default_root: dev,
        },
        None => DataLocation {
            config_dir: app.path().app_config_dir()?,
            default_root: app.path().app_data_dir()?,
        },
    })
}

/// The data folder: `test_dir`, else the one chosen, else the default one.
/// One that can't be used (on a removed USB drive) gives way to the
/// default: better to start with it than not at all.
fn data_folder(
    location: &DataLocation,
    test_dir: Option<&std::ffi::OsStr>,
) -> error::Result<AppPaths> {
    let root = match test_dir {
        Some(dir) => std::path::PathBuf::from(dir),
        None => paths::resolve_root(&location.config_dir, location.default_root.clone()),
    };
    let paths = AppPaths::new(root);
    match paths.ensure() {
        Ok(()) => Ok(paths),
        Err(err) => {
            // Logging isn't up yet.
            eprintln!("data folder {} unusable: {err}", paths.root.display());
            let paths = AppPaths::new(location.default_root.clone());
            paths.ensure()?;
            Ok(paths)
        }
    }
}

/// Removes the default data folder the first start made, once the wizard
/// has chosen another.
fn remove_unused_default(location: &DataLocation) {
    let default = AppPaths::new(location.default_root.clone());
    match default.remove_if_unused() {
        Ok(true) => tracing::info!(
            "removed the unused default data folder {}",
            default.root.display()
        ),
        Ok(false) => {}
        Err(e) => tracing::warn!("could not tidy up the default data folder: {e}"),
    }
}

fn start_fullscreen_if_set(app: &tauri::AppHandle, db: &Db) {
    match app_window::start_fullscreen(db) {
        Ok(true) => {
            if let Err(e) = app_window::set_fullscreen(app, true) {
                tracing::warn!("could not start in fullscreen: {e}");
            }
        }
        Ok(false) => {}
        Err(e) => tracing::warn!("could not read the fullscreen setting: {e}"),
    }
}

/// What each start puts in order; a failure is only logged.
fn tidy_up(paths: &AppPaths, db: &Db) {
    if let Err(e) = backups::record_older(db) {
        tracing::warn!("could not note the files of older backups: {e}");
    }
    if let Err(e) = backups::forget_orphans(db) {
        tracing::warn!("could not remove backups of removed profiles: {e}");
    }
    if let Err(e) = library::identify_unknown(paths, db) {
        tracing::warn!("could not check unknown game versions: {e}");
    }
    if let Err(e) = mods::identify_requirements(paths, db) {
        tracing::warn!("could not check the versions mods need: {e}");
    }
}

/// Checks the mod index on start and every few hours (§10.2); usually a
/// 304. Once online, an older managed DOSBox is brought up to the pinned
/// build (offline starts don't fail a download every time), and versions it
/// replaced are removed.
fn check_index_regularly(handle: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let status = handle.state::<ModIndex>().refresh(false).await;
            commands::link_installed(&handle);
            if status.error.is_none() {
                commands::keep_runtime_current(&handle).await;
            }
            let _ = IndexUpdated(status).emit(&handle);
            tokio::time::sleep(mod_index::REFRESH_EVERY).await;
        }
    });
}

/// Classifies installed mods that weren't yet, or by older rules, in the
/// background (`insight`); the library then shows which are level packs.
fn classify_mods(handle: tauri::AppHandle) {
    tauri::async_runtime::spawn_blocking(move || {
        match insight::refresh_pending(&handle.state::<Db>()) {
            Ok(0) => {}
            Ok(n) => {
                tracing::info!("classified the files of {n} mods");
                let _ = insight::ContentsUpdated(n).emit(&handle);
            }
            Err(e) => tracing::warn!("could not classify the files of mods: {e}"),
        }
    });
}

/// Closing the window or quitting (Cmd+Q) while games run asks first;
/// `quit_app` then exits with a code, which passes.
fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    if let tauri::WindowEvent::Focused(focused) = event {
        app_window::title_bar_focus(window, *focused);
    }
    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
        if ask_before_quitting(window.app_handle()) {
            api.prevent_close();
        } else if window.is_fullscreen().unwrap_or(false) {
            // Closes again out of fullscreen, so the window state
            // plugin notes the window's own size, not the screen's.
            api.prevent_close();
            let _ = window.set_fullscreen(false);
            let _ = window.close();
        }
    }
}

/// Turns off WebView2's browser shortcuts (reload, find, print, save, caret
/// browsing, Alt+arrow navigation); editing keys like Ctrl+C keep working.
/// Release only, so F12 and reload stay available while developing.
#[cfg(all(windows, not(debug_assertions)))]
fn disable_browser_shortcuts(app: &tauri::App) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
    use windows_core::Interface;

    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.with_webview(|webview| {
        // SAFETY: plain COM calls on the live controller, on the main thread.
        let result = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.Settings())
                .and_then(|settings| settings.cast::<ICoreWebView2Settings3>())
                .and_then(|settings| settings.SetAreBrowserAcceleratorKeysEnabled(false))
        };
        if let Err(e) = result {
            tracing::warn!("could not turn off the browser shortcuts: {e}");
        }
    });
}

/// Whether games are running; if so, tells the frontend to ask what to do.
fn ask_before_quitting(app: &tauri::AppHandle) -> bool {
    let Some(playing) = app.try_state::<Playing>() else {
        return false;
    };
    let ids = playing.profile_ids();
    if ids.is_empty() {
        return false;
    }
    let db = app.state::<Db>();
    let games = ids
        .iter()
        .map(|id| profiles::get(&db, id).map_or_else(|_| id.clone(), |(p, _)| p.label))
        .collect();
    let _ = QuitRequested { games }.emit(app);
    true
}

#[cfg(test)]
mod tests {
    /// Regenerates `src/bindings.ts`; CI fails if the committed file is stale.
    #[test]
    fn export_bindings() {
        super::export_bindings(&super::specta_builder());
    }
}
