//! One play session from start to end: the backup before it, DOSBox, and
//! what is recorded and told afterwards. The Tauri side (events, the lock
//! on the profile, waiting for DOSBox) stays in `commands/play.rs`.

use tokio::process::Child;

use crate::backups;
use crate::db::Db;
use crate::error::Result;
use crate::exit_screen;
use crate::game_settings;
use crate::keymap;
use crate::launcher::{self, LaunchSpec};
use crate::paths::AppPaths;
use crate::quicksave::QuickSave;
use crate::runtime::Runtime;
use crate::variants;
use crate::worlds::{self, NewWorld, WorldStart};

/// A game that has started.
pub struct Started {
    pub child: Child,
    pub session: i64,
    /// The backup made before it, to compare the saves with afterwards.
    pub backup: Option<u32>,
    /// The world it generates, recorded at its end.
    pub new_world: Option<NewWorld>,
    /// Where it stands with QuickSave; `None` for games without it.
    pub quicksave: Option<QuickSave>,
}

/// Backs up the saves, prepares the profile and starts DOSBox; `on_log`
/// hears what its log tells. `world`: which world a mod with worlds plays
/// (§9.6); without, the one played last goes on.
#[allow(clippy::too_many_arguments)]
pub fn start(
    paths: &AppPaths,
    db: &Db,
    runtime: &Runtime,
    profile_id: &str,
    world: Option<WorldStart>,
    variant: Option<&str>,
    new_levels: Option<crate::new_levels::Start>,
    fullscreen: bool,
    letters: &[(char, u16)],
    language: &str,
    on_log: impl FnMut(launcher::LogEvent) + Send + 'static,
) -> Result<Started> {
    // Left by a session that ended without us, e.g. in a crash.
    merge_settings(paths, db, profile_id);
    // The variant the player chose; its saves come into `state/` first.
    match variant {
        Some(id) => {
            variants::switch(paths, db, profile_id, id)?;
            variants::set_chosen(db, profile_id)?;
        }
        None => variants::recover(paths, db, profile_id)?,
    }
    // First, so the backup sees the saves of the world played.
    let run = worlds::prepare(paths, db, profile_id, world)?;
    let backup = backups::before_launch(paths, db, profile_id);
    let spec = launcher::prepare(
        paths,
        db,
        profile_id,
        fullscreen,
        run.as_ref(),
        new_levels,
        language,
    )?;
    if let Err(e) = game_settings::apply(paths, db, profile_id) {
        tracing::warn!("could not apply global settings to {profile_id}: {e}");
    }
    if let Err(e) = write_mapper(paths, db, profile_id, &spec, letters) {
        merge_settings(paths, db, profile_id);
        return Err(e);
    }
    let (child, session) = match launcher::spawn(runtime, &spec, db, profile_id, on_log) {
        Ok(started) => started,
        Err(e) => {
            merge_settings(paths, db, profile_id);
            return Err(e);
        }
    };
    Ok(Started {
        child,
        session,
        backup,
        new_world: run.and_then(|r| r.new),
        quicksave: spec.quicksave,
    })
}

/// Puts the controller on the keys the game plays with this session: those
/// in its settings file, with the global ones just written, and the letters
/// where the keyboard layout has them (`keymap::host_letters`).
fn write_mapper(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    spec: &LaunchSpec,
    letters: &[(char, u16)],
) -> Result<()> {
    let keys = game_settings::effective_keys(db, profile_id).unwrap_or_else(|e| {
        tracing::warn!(
            "could not read the keys of {profile_id}, the controller gets the defaults: {e}"
        );
        game_settings::ActionKeys::defaults(spec.engine)
    });
    let quicksave = spec.quicksave.is_some_and(|q| q.available());
    let controls = keymap::controls(spec.engine, &keys, spec.one_button, quicksave);
    let pad = crate::controller::for_game(db);
    keymap::ensure(paths, profile_id, spec.engine, &controls, pad, letters)
}

/// Puts the player's values back; the next start tries again if this fails.
fn merge_settings(paths: &AppPaths, db: &Db, profile_id: &str) {
    if let Err(e) = game_settings::merge_pending(paths, db, profile_id) {
        tracing::warn!("could not take global settings out of {profile_id}: {e}");
    }
}

/// How a session ended.
#[derive(Debug)]
pub struct Ended {
    pub seconds: u32,
    /// What the game printed before it ended, e.g. an error.
    pub message: Option<String>,
    /// See `PlaySessionEnded::start_problem`.
    pub start_problem: bool,
    /// A new world was to begin, but the mod generated none.
    pub no_world: bool,
}

/// Records the end of a session, checks the backup made before it and reads
/// what the game printed last; records the world it generated. `quitting`:
/// BloogBase ended the game as it quit. Problems are logged, not returned:
/// the session is over either way.
#[allow(clippy::too_many_arguments)]
pub fn end(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    session: i64,
    backup: Option<u32>,
    new_world: Option<&NewWorld>,
    exit_code: Option<i32>,
    quitting: bool,
) -> Ended {
    let seconds = launcher::finish(db, session, exit_code).unwrap_or_else(|e| {
        tracing::error!("could not record end of session {session}: {e}");
        0
    });
    merge_settings(paths, db, profile_id);
    let no_world = match new_world.map(|w| worlds::after_session(paths, db, profile_id, w)) {
        None => false,
        Some(Ok(id)) => id.is_none(),
        Some(Err(e)) => {
            tracing::error!("could not record the new world of {profile_id}: {e}");
            true
        }
    };
    if let Some(backup) = backup
        && let Err(e) = backups::after_session(db, profile_id, backup)
    {
        tracing::warn!("could not check backup {backup} after the session: {e}");
    }
    tracing::info!("{profile_id} exited with {exit_code:?} after {seconds}s");
    let message = exit_screen::message(&paths.profile(profile_id).exit_screen);
    if let Some(m) = &message {
        tracing::info!("{profile_id} ended with: {m}");
    }
    let start_problem = !quitting
        && (message.is_some() || seconds < launcher::SHORT_SESSION)
        && launcher::first_with_setup(db, session).unwrap_or_else(|e| {
            tracing::warn!("could not tell if session {session} was the first: {e}");
            false
        });
    Ended {
        seconds,
        message,
        start_problem,
        no_world,
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::params;

    use super::*;
    use crate::library::{self, now};
    use crate::source::testutil::*;

    fn setup() -> (tempfile::TempDir, AppPaths, Db) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(tmp.path().join("data"));
        paths.ensure().unwrap();
        let db = Db::open_in_memory().unwrap();
        let src = tmp.path().join("k4");
        write_folder(&src, KEEN4);
        library::import(&paths, &db, &src).unwrap();
        (tmp, paths, db)
    }

    /// A session of `keen4-1` that started `ago` seconds ago.
    fn session(db: &Db, setup: Option<&str>, ago: i64) -> i64 {
        let conn = db.conn();
        conn.execute(
            "INSERT INTO play_sessions (profile_id, started_at, setup) VALUES ('keen4-1', ?1, ?2)",
            params![now() - ago, setup],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn short_first_sessions_with_a_setup_are_start_problems() {
        let (_tmp, paths, db) = setup();
        let end = |session, quitting| {
            end(
                &paths,
                &db,
                "keen4-1",
                session,
                None,
                None,
                Some(0),
                quitting,
            )
        };

        let game = end(session(&db, None, 5), false);
        // The clock ticks on meanwhile, more so on a busy machine.
        assert!((5..launcher::SHORT_SESSION).contains(&game.seconds));
        assert_eq!((game.message, game.start_problem), (None, false));
        assert!(!end(session(&db, Some("b"), 5), true).start_problem);
        assert!(end(session(&db, Some("a"), 5), false).start_problem);
        assert!(!end(session(&db, Some("a"), 5), false).start_problem);
        let long = launcher::SHORT_SESSION as i64 + 10;
        assert!(!end(session(&db, Some("c"), long), false).start_problem);
    }

    #[test]
    fn a_failed_start_takes_the_settings_out_again() {
        use crate::game_settings::GameSettings;

        let (_tmp, paths, db) = setup();
        let file = crate::profiles::get(&db, "keen4-1")
            .unwrap()
            .1
            .upper
            .join("config.ck4");
        let original = crate::game_settings::format::tests::file(
            crate::game_settings::format::Format::GalaxyNew,
        );
        std::fs::write(&file, &original).unwrap();
        let off = GameSettings {
            sound: Some(false),
            ..GameSettings::default()
        };
        crate::game_settings::set(&db, &off).unwrap();
        let runtime = Runtime {
            id: "none".into(),
            version: "0".into(),
            path: "does-not-exist.exe".into(),
        };

        assert!(
            start(
                &paths,
                &db,
                &runtime,
                "keen4-1",
                None,
                None,
                None,
                false,
                &[],
                "en",
                |_| {}
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&file).unwrap(), original);
    }
}
