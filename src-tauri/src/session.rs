//! One play session from start to end: the backup before it, DOSBox, and
//! what is recorded and told afterwards. The Tauri side (events, the lock
//! on the profile, waiting for DOSBox) stays in `commands/play.rs`.

use std::time::Duration;

use tokio::process::Child;

use crate::backups;
use crate::db::Db;
use crate::error::Result;
use crate::exit_screen;
use crate::game_settings;
use crate::keymap;
use crate::launcher::{self, LaunchSpec};
use crate::paths::AppPaths;
use crate::profiles;
use crate::quicksave::{self, QuickSave};
use crate::runtime::Runtime;
use crate::save_guard::{Guard, Repair};
use crate::saves;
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
    /// Watches its saves; `None` if the game as played can't be told.
    pub guard: Option<Guard>,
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
    // Before the guard, which takes the saves there are as known.
    mend_saves(paths, db, profile_id);
    // Before the backup, which would keep an incomplete save else.
    let guard = check_saves(paths, db, profile_id);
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
        guard,
    })
}

/// Puts right the QuickSaves of Return to the Shadowlands that BloogBase
/// 1.7.0 wrote with a wrong header (`keen_saves::mended_shadowlands`): the
/// game would load them shifted by a byte. What was there goes into a backup
/// first; without one the save stays as it is. Problems are logged and keep
/// no one from playing.
fn mend_saves(paths: &AppPaths, db: &Db, profile_id: &str) {
    let mend = || -> Result<()> {
        let (profile, layers) = profiles::get(db, profile_id)?;
        if profile.game_id != "keen4" {
            return Ok(());
        }
        let game = saves::profile_game(&profile.game_id, &layers)?;
        for (file, modified) in saves::written_in(game, &layers.upper) {
            let path = layers.upper.join(&file);
            let Some(mended) = keen_saves::mended_shadowlands(&std::fs::read(&path)?) else {
                continue;
            };
            backups::create(
                paths,
                db,
                profile_id,
                backups::Contents::Files(std::slice::from_ref(&file)),
                backups::Reason::BeforeOverwrite,
            )?;
            // Written next to `state/` first, so a full disk leaves the old one.
            let new = layers.upper.with_extension("mended");
            std::fs::write(&new, mended)?;
            // The list goes on showing when it was saved.
            std::fs::File::options()
                .write(true)
                .open(&new)?
                .set_modified(modified)?;
            std::fs::rename(&new, &path)?;
            tracing::info!("put the header of {file} of {profile_id} right");
        }
        Ok(())
    };
    if let Err(e) = mend() {
        tracing::warn!("could not put the saves of {profile_id} right: {e}");
    }
}

/// How long an incomplete save has to stay as it is before the start: a game
/// that went on after BloogBase was closed may be writing it.
const STILL_WRITING: Duration = Duration::from_secs(1);

/// A guard for the profile's saves, with the incomplete ones there are taken
/// care of: the game may have gone on after BloogBase was closed. Problems
/// are logged and keep no one from playing.
fn check_saves(paths: &AppPaths, db: &Db, profile_id: &str) -> Option<Guard> {
    let found = profiles::get(db, profile_id).and_then(|(profile, layers)| {
        Ok((saves::profile_game(&profile.game_id, &layers)?, layers))
    });
    let (game, layers) = match found {
        Ok(found) => found,
        Err(e) => {
            tracing::warn!("can't watch the saves of {profile_id}: {e}");
            return None;
        }
    };
    let layout = quicksave::save_layout(game, layers.mod_layer.as_ref(), &layers.sources());
    let incomplete = paths.profile(profile_id).incomplete;
    let mut guard = Guard::new(game, layout, layers.upper, incomplete);
    guard.settle(STILL_WRITING, |file| {
        backups::last_complete(db, profile_id, file, layout?).unwrap_or_else(|e| {
            tracing::warn!("can't look for {file} in the backups of {profile_id}: {e}");
            None
        })
    });
    Some(guard)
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
    /// See `PlaySessionEnded::repaired`.
    pub repaired: Vec<Repair>,
}

/// How a session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The game ended, or DOSBox was closed.
    Exited,
    /// BloogBase ended the game as it quit.
    Quitting,
    /// Its start was called off before DOSBox's window was up: no session
    /// to count and nothing to tell about.
    CalledOff,
}

/// Records the end of a session, checks the backup made before it and reads
/// what the game printed last; records the world it generated. Problems are
/// logged, not returned: the session is over either way.
#[allow(clippy::too_many_arguments)]
pub fn end(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    session: i64,
    backup: Option<u32>,
    new_world: Option<&NewWorld>,
    guard: Option<Guard>,
    exit_code: Option<i32>,
    ending: Ending,
) -> Ended {
    let called_off = ending == Ending::CalledOff;
    let seconds = if called_off {
        if let Err(e) = launcher::discard(db, session) {
            tracing::error!("could not forget session {session}: {e}");
        }
        0
    } else {
        launcher::finish(db, session, exit_code).unwrap_or_else(|e| {
            tracing::error!("could not record end of session {session}: {e}");
            0
        })
    };
    // Before the saves are compared with the backup.
    let repaired = guard.map_or_else(Vec::new, |mut guard| {
        guard.settle(Duration::ZERO, |_| None);
        guard.repaired().to_vec()
    });
    merge_settings(paths, db, profile_id);
    let no_world = match new_world.map(|w| worlds::after_session(paths, db, profile_id, w)) {
        None => false,
        Some(Ok(id)) => id.is_none() && !called_off,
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
    let start_problem = ending == Ending::Exited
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
        repaired,
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::params;

    use super::*;
    use crate::library::{self, now};
    use crate::save_guard::Outcome;
    use crate::save_guard::tests::whole_at;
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
        let end = |session, ending| {
            end(
                &paths,
                &db,
                "keen4-1",
                session,
                None,
                None,
                None,
                Some(0),
                ending,
            )
        };

        let game = end(session(&db, None, 5), Ending::Exited);
        // The clock ticks on meanwhile, more so on a busy machine.
        assert!((5..launcher::SHORT_SESSION).contains(&game.seconds));
        assert_eq!((game.message, game.start_problem), (None, false));
        assert!(!end(session(&db, Some("b"), 5), Ending::Quitting).start_problem);
        assert!(end(session(&db, Some("a"), 5), Ending::Exited).start_problem);
        assert!(!end(session(&db, Some("a"), 5), Ending::Exited).start_problem);
        let long = launcher::SHORT_SESSION as i64 + 10;
        assert!(!end(session(&db, Some("c"), long), Ending::Exited).start_problem);
    }

    #[test]
    fn a_start_called_off_is_no_session() {
        let (_tmp, paths, db) = setup();
        let end = |session| {
            end(
                &paths,
                &db,
                "keen4-1",
                session,
                None,
                None,
                None,
                None,
                Ending::CalledOff,
            )
        };
        let ended = end(session(&db, Some("a"), 5));
        assert_eq!((ended.seconds, ended.start_problem), (0, false));
        let p = &crate::profiles::list(&db, |_| false, |_| false).unwrap()[0];
        assert_eq!((p.session_count, p.last_played_at), (0, None));
        // The next start is still the first with that setup.
        assert!(end_first(&paths, &db, session(&db, Some("a"), 5)));
    }

    /// Whether a session that ends on its own is a start problem.
    fn end_first(paths: &AppPaths, db: &Db, session: i64) -> bool {
        end(
            paths,
            db,
            "keen4-1",
            session,
            None,
            None,
            None,
            Some(0),
            Ending::Exited,
        )
        .start_problem
    }

    const SLOT: &str = "SAVEGAM5.CK4";

    /// Gives `keen4-1` an executable whose saves can be judged; its `state/`.
    fn known_exe(paths: &AppPaths) -> std::path::PathBuf {
        let base = paths.library.join("keen4-1/base");
        std::fs::write(base.join("KEEN4E.EXE"), crate::quicksave::tests::exe()).unwrap();
        let state = paths.profiles.join("keen4-1/state");
        // The imported game's save is only a stand-in.
        let _ = std::fs::remove_file(state.join("SAVEGAM0.CK4"));
        state
    }

    fn back(file: &str, slot: u32, outcome: Outcome) -> Repair {
        let file = file.into();
        Repair {
            file,
            slot: Some(slot),
            outcome,
        }
    }

    #[test]
    fn a_quicksave_with_a_wrong_header_is_put_right_after_a_backup() {
        let (_tmp, paths, db) = setup();
        let state = known_exe(&paths);
        let file = state.join(SLOT);
        let broken = include_bytes!("../keen-saves/tests/fixtures/rtts/QUICK170.CK4");
        std::fs::write(&file, broken).unwrap();
        let at = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let open = std::fs::File::options().write(true).open(&file).unwrap();
        open.set_modified(at).unwrap();
        drop(open);

        mend_saves(&paths, &db, "keen4-1");
        let mended = std::fs::read(&file).unwrap();
        assert_eq!(
            Some(&mended),
            keen_saves::mended_shadowlands(broken).as_ref()
        );
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), at);
        let kept = backups::list(&db, "keen4-1").unwrap();
        assert_eq!(kept.len(), 1);
        // The next start has nothing to do.
        mend_saves(&paths, &db, "keen4-1");
        assert_eq!(std::fs::read(&file).unwrap(), mended);
        assert_eq!(backups::list(&db, "keen4-1").unwrap().len(), 1);
        // The backup holds what was there; restored, it's put right again.
        backups::restore(&paths, &db, kept[0].id, Some(SLOT), None, false).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), broken);
        mend_saves(&paths, &db, "keen4-1");
        assert_eq!(std::fs::read(&file).unwrap(), mended);
    }

    #[test]
    fn the_backup_before_a_start_has_no_partial_save() {
        let (_tmp, paths, db) = setup();
        let state = known_exe(&paths);
        let whole = whole_at(128, 1);
        std::fs::write(state.join(SLOT), &whole).unwrap();
        backups::before_launch(&paths, &db, "keen4-1").unwrap();
        // Written on after BloogBase was closed.
        std::fs::write(state.join(SLOT), &whole[..200]).unwrap();
        std::fs::write(state.join("SAVEGAM0.CK4"), &whole[..90]).unwrap();

        let guard = check_saves(&paths, &db, "keen4-1").unwrap();
        assert_eq!(
            guard.repaired(),
            [
                back("SAVEGAM0.CK4", 1, Outcome::Removed),
                back(SLOT, 6, Outcome::Restored)
            ]
        );
        assert_eq!(std::fs::read(state.join(SLOT)).unwrap(), whole);
        assert!(!state.join("SAVEGAM0.CK4").exists());
        let incomplete = paths.profile("keen4-1").incomplete;
        assert!(incomplete.join("SAVEGAM0.CK4").is_file());
        let backup = backups::create(
            &paths,
            &db,
            "keen4-1",
            backups::Contents::State,
            backups::Origin::User(None),
        )
        .unwrap()
        .unwrap();
        let saved = backups::saves_in(&db, backup.id).unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].size as usize, whole.len());
    }

    #[test]
    fn saves_of_an_unknown_exe_stay() {
        let (_tmp, paths, db) = setup();
        let state = paths.profiles.join("keen4-1/state");
        std::fs::write(state.join(SLOT), b"cut").unwrap();
        let guard = check_saves(&paths, &db, "keen4-1").unwrap();
        assert_eq!(guard.repaired(), []);
        assert_eq!(std::fs::read(state.join(SLOT)).unwrap(), b"cut");
    }

    #[test]
    fn a_save_repaired_at_the_end_keeps_no_backup() {
        let (_tmp, paths, db) = setup();
        let state = known_exe(&paths);
        let whole = whole_at(128, 1);
        std::fs::write(state.join(SLOT), &whole).unwrap();
        let guard = check_saves(&paths, &db, "keen4-1");
        let backup = backups::before_launch(&paths, &db, "keen4-1");
        assert!(backup.is_some());
        std::fs::write(state.join(SLOT), &whole[..200]).unwrap();
        // BloogBase ends the game as it quits: checked all the same.
        let ended = end(
            &paths,
            &db,
            "keen4-1",
            session(&db, None, 60),
            backup,
            None,
            guard,
            Some(0),
            Ending::Quitting,
        );
        assert_eq!(ended.repaired, [back(SLOT, 6, Outcome::Restored)]);
        assert_eq!(std::fs::read(state.join(SLOT)).unwrap(), whole);
        assert!(backups::list(&db, "keen4-1").unwrap().is_empty());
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
