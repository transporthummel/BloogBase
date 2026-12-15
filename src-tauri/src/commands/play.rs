//! Starting a profile in DOSBox and following it until it exits.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use tokio::sync::mpsc::UnboundedSender;

use crate::app_window;
use crate::db::Db;
use crate::error::CommandResult;
use crate::keymap;
use crate::launcher::{
    Claim, ControllerTooLate, GameLaunch, LaunchPhase, LogEvent, PlaySessionEnded, Playing, Running,
};
use crate::notice;
use crate::paths::AppPaths;
use crate::runtime;
use crate::saves;
use crate::session::{self, Started};

use super::blocking;

/// Starts a profile in DOSBox. Returns once the process is running; emits
/// `GameLaunch` as it gets going and `PlaySessionEnded` when it exits.
#[tauri::command]
#[specta::specta]
pub async fn launch_profile(
    app: AppHandle,
    profile_id: String,
    world: Option<crate::worlds::WorldStart>,
    variant: Option<String>,
    // A level pack's new levels alone: Keen 1-3 with the levels it
    // doesn't change done, Keen 4-6 the `level` picked.
    only_new_levels: bool,
    level: Option<crate::new_levels::LevelStart>,
    // The app's, which names the variant in DOSBox's window.
    language: String,
) -> CommandResult<()> {
    let runtime = runtime::active(&app.state::<Db>())?;
    let claim = app.state::<Running>().play(&profile_id)?;
    emit_launch(&app, &profile_id, &variant, LaunchPhase::Starting);
    let fullscreen = app_window::is_fullscreen(&app);
    let letters = keymap::host_letters(&app).await;
    let (a, id, asked) = (app.clone(), profile_id.clone(), variant.clone());
    let lang = language.clone();
    // What the notice over the game is told while it runs (`notice.rs`).
    let (tell, notices) = tokio::sync::mpsc::unbounded_channel();
    let new_levels = only_new_levels.then(|| {
        level.map_or(
            crate::new_levels::Start::World,
            crate::new_levels::Start::Level,
        )
    });
    let started = blocking(move || {
        session::start(
            &a.state::<AppPaths>(),
            &a.state::<Db>(),
            &runtime,
            &id,
            world,
            asked.as_deref(),
            new_levels,
            fullscreen,
            &letters,
            &lang,
            on_log(a.clone(), id.clone(), asked.clone(), tell),
        )
    })
    .await;
    match started {
        Ok(started) => {
            let done = Arc::new(AtomicBool::new(false));
            let notices_on = notice::enabled(&app.state::<Db>()).unwrap_or_else(|e| {
                tracing::warn!("can't tell whether notices are on: {e}");
                true
            });
            if let Some(pid) = started.child.id().filter(|_| notices_on) {
                // The game as the profile plays it: a mod may name its saves
                // otherwise or keep them in a folder.
                let game = crate::profiles::get(&app.state::<Db>(), &profile_id).and_then(
                    |(profile, layers)| {
                        let game = saves::profile_game(&profile.game_id, &layers)?;
                        Ok((game, profile.mod_id.is_some()))
                    },
                );
                match game {
                    Ok((game, profile_is_mod)) => {
                        let paths = app.state::<AppPaths>();
                        let watch = notice::Watch {
                            pid,
                            state: paths.profiles.join(&profile_id).join("state"),
                            capture: paths.profile(&profile_id).capture,
                            game,
                            language,
                            mod_profile: profile_is_mod,
                            quicksave: started.quicksave,
                        };
                        notice::follow(app.clone(), watch, notices, done.clone());
                    }
                    Err(e) => tracing::warn!("no notices for {profile_id}: {e}"),
                }
            }
            follow(app, profile_id, started, claim, done);
            Ok(())
        }
        Err(e) => {
            emit_launch(&app, &profile_id, &variant, LaunchPhase::Failed);
            Err(e)
        }
    }
}

fn emit_launch(app: &AppHandle, profile_id: &str, variant: &Option<String>, phase: LaunchPhase) {
    let _ = GameLaunch {
        profile_id: profile_id.to_string(),
        phase,
        variant: variant.clone(),
    }
    .emit(app);
}

/// What DOSBox's log tells while the game starts and runs.
fn on_log(
    app: AppHandle,
    profile_id: String,
    variant: Option<String>,
    tell: UnboundedSender<notice::Notice>,
) -> impl FnMut(LogEvent) + Send + 'static {
    move |event| match event {
        LogEvent::Shown => emit_launch(&app, &profile_id, &variant, LaunchPhase::Shown),
        LogEvent::NoController => {
            watch_for_late_controller(app.clone(), profile_id.clone(), tell.clone())
        }
    }
}

/// Waits for DOSBox to exit, or stops it when BloogBase quits with the
/// games, then ends the session while the profile is still `claim`ed, so
/// nothing changes the saves while they're compared. Sets `done` once
/// DOSBox is gone.
fn follow(
    app: AppHandle,
    profile_id: String,
    started: Started,
    claim: Claim,
    done: Arc<AtomicBool>,
) {
    let Started {
        mut child,
        session,
        backup,
        new_world,
        ..
    } = started;
    let mut stop = app.state::<Playing>().add(&profile_id, session);
    tauri::async_runtime::spawn(async move {
        let (status, quitting) = tokio::select! {
            status = child.wait() => (status, false),
            // Quitting BloogBase with the games: the session ends as usual.
            Ok(()) = &mut stop => {
                tracing::info!("stopping {profile_id} as BloogBase quits");
                let _ = child.start_kill();
                (child.wait().await, true)
            }
        };
        let exit_code = match status {
            Ok(status) => status.code(),
            Err(e) => {
                tracing::error!("lost track of DOSBox for {profile_id}: {e}");
                None
            }
        };
        done.store(true, Ordering::Relaxed);
        app.state::<Playing>().remove(&profile_id);
        let ended = session::end(
            &app.state::<AppPaths>(),
            &app.state::<Db>(),
            &profile_id,
            session,
            backup,
            new_world.as_ref(),
            exit_code,
            quitting,
        );
        drop(claim);
        let _ = PlaySessionEnded {
            profile_id,
            exit_code,
            seconds: ended.seconds,
            message: ended.message,
            start_problem: ended.start_problem,
            no_world: ended.no_world,
        }
        .emit(&app);
    });
}

/// How often to look for a controller while a game runs without one.
const LATE_CONTROLLER_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// While the game runs, looks for a controller now and then; at the first,
/// tells the frontend and the notice over the game that DOSBox only finds
/// it after a restart. Only where a controller can be found (Windows and
/// Linux).
fn watch_for_late_controller(
    app: AppHandle,
    profile_id: String,
    tell: UnboundedSender<notice::Notice>,
) {
    if !cfg!(any(windows, target_os = "linux")) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(LATE_CONTROLLER_EVERY).await;
            if !app.state::<Running>().contains(&profile_id) {
                return;
            }
            let found = tauri::async_runtime::spawn_blocking(crate::controller::connected)
                .await
                .ok()
                .flatten();
            if found.is_some() {
                tracing::info!("controller connected after {profile_id} started");
                let _ = tell.send(notice::Notice::ControllerTooLate);
                let _ = ControllerTooLate { profile_id }.emit(&app);
                return;
            }
        }
    });
}
