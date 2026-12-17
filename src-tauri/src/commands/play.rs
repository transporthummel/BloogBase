//! Starting a profile in DOSBox and following it until it exits.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use tokio::sync::mpsc::UnboundedSender;

use crate::app_window;
use crate::db::Db;
use crate::error::CommandResult;
use crate::keymap;
use crate::launcher::{
    Claim, ControllerTooLate, GameLaunch, LaunchPhase, LogEvent, PlaySessionEnded, Playing,
    Running, Starts,
};
use crate::notice;
use crate::paths::AppPaths;
use crate::runtime;
use crate::save_guard::{Guard, Seen};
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
    let cancelled = app.state::<Starts>().add(&profile_id);
    emit_launch(&app, &profile_id, &variant, LaunchPhase::Starting);
    let fullscreen = app_window::is_fullscreen(&app);
    let letters = keymap::host_letters(&app).await;
    let (a, id, asked) = (app.clone(), profile_id.clone(), variant.clone());
    let lang = language.clone();
    // What the notice over the game is told while it runs (`notice.rs`).
    let (tell, notices) = tokio::sync::mpsc::unbounded_channel();
    let tell_saves = tell.clone();
    // Whether DOSBox's window is up, for a notice about the start.
    let shown = Arc::new(AtomicBool::new(false));
    let is_shown = shown.clone();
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
            on_log(a.clone(), id.clone(), asked.clone(), tell, is_shown),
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
            follow(
                app, profile_id, started, claim, done, tell_saves, shown, cancelled,
            );
            Ok(())
        }
        Err(e) => {
            app.state::<Starts>().remove(&profile_id);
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
    shown: Arc<AtomicBool>,
) -> impl FnMut(LogEvent) + Send + 'static {
    move |event| match event {
        LogEvent::Shown => {
            shown.store(true, Ordering::Relaxed);
            app.state::<Starts>().remove(&profile_id);
            emit_launch(&app, &profile_id, &variant, LaunchPhase::Shown);
        }
        LogEvent::NoController => {
            watch_for_late_controller(app.clone(), profile_id.clone(), tell.clone())
        }
    }
}

/// Calls off the start of a profile until DOSBox's window is up: DOSBox is
/// stopped as soon as it runs, and the session ends as usual. Does nothing
/// once the window is up or the game has ended.
#[tauri::command]
#[specta::specta]
pub fn cancel_launch(app: AppHandle, profile_id: String) {
    if app.state::<Starts>().cancel(&profile_id) {
        tracing::info!("start of {profile_id} called off");
    }
}

/// Waits until the game is to be stopped: forever if BloogBase quits without
/// it, as nobody asks then. Can be waited for again and again.
async fn asked_to_stop(stop: tokio::sync::oneshot::Receiver<()>) {
    if stop.await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// How often to look at the saves while a game runs.
const LOOK_AT_SAVES: Duration = Duration::from_millis(250);

/// Waits for DOSBox to exit, or stops it when BloogBase quits with the
/// games or its start is `cancelled`, then ends the session while the
/// profile is still `claim`ed, so nothing changes the saves while they're
/// compared. Sets `done` once DOSBox is gone. Until then it looks at the
/// saves and `tell`s the notices about them, about those repaired at the
/// start once the window is `shown`.
#[allow(clippy::too_many_arguments)]
fn follow(
    app: AppHandle,
    profile_id: String,
    started: Started,
    claim: Claim,
    done: Arc<AtomicBool>,
    tell: UnboundedSender<notice::Notice>,
    shown: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
) {
    let Started {
        mut child,
        session,
        backup,
        new_world,
        mut guard,
        ..
    } = started;
    let stop = app.state::<Playing>().add(&profile_id, session);
    tauri::async_runtime::spawn(async move {
        let stop = asked_to_stop(stop);
        tokio::pin!(stop);
        let mut repaired_before = guard
            .as_ref()
            .and_then(|g| notice::Notice::of_repairs(g.repaired()));
        let mut look = tokio::time::interval(LOOK_AT_SAVES);
        look.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        // Stopped by BloogBase, so no start problem to tell about.
        let (status, stopped) = loop {
            if cancelled.load(Ordering::Relaxed) {
                tracing::info!("stopping {profile_id} as its start was called off");
                let _ = child.start_kill();
                break (child.wait().await, true);
            }
            tokio::select! {
                status = child.wait() => break (status, false),
                // Quitting BloogBase with the games: the session ends as usual.
                () = &mut stop => {
                    tracing::info!("stopping {profile_id} as BloogBase quits");
                    let _ = child.start_kill();
                    break (child.wait().await, true);
                }
                _ = look.tick() => {}
            }
            // No one listens where the notices are off.
            if shown.load(Ordering::Relaxed)
                && let Some(notice) = repaired_before.take()
            {
                let _ = tell.send(notice);
            }
            for seen in guard.as_mut().map(Guard::look).unwrap_or_default() {
                let _ = tell.send(match seen {
                    Seen::Saved => notice::Notice::Saved,
                    Seen::Failed(_) => notice::Notice::SaveFailed,
                });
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
        app.state::<Starts>().remove(&profile_id);
        let ended = session::end(
            &app.state::<AppPaths>(),
            &app.state::<Db>(),
            &profile_id,
            session,
            backup,
            new_world.as_ref(),
            guard,
            exit_code,
            stopped,
        );
        drop(claim);
        let _ = PlaySessionEnded {
            profile_id,
            exit_code,
            seconds: ended.seconds,
            message: ended.message,
            start_problem: ended.start_problem,
            no_world: ended.no_world,
            repaired: ended.repaired,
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Waiting goes on between looks at the saves, also after BloogBase let
    /// go of the game.
    #[tokio::test]
    async fn a_game_let_go_is_not_stopped() {
        let waits_on = |stop| async move {
            let stop = asked_to_stop(stop);
            tokio::pin!(stop);
            for _ in 0..3 {
                let wait = tokio::time::timeout(Duration::from_millis(5), &mut stop);
                if wait.await.is_ok() {
                    return false;
                }
            }
            true
        };
        let (asks, stop) = tokio::sync::oneshot::channel();
        drop(asks);
        assert!(waits_on(stop).await);
        let (asks, stop) = tokio::sync::oneshot::channel();
        asks.send(()).unwrap();
        assert!(!waits_on(stop).await);
    }
}
