//! Launching a profile in DOSBox Staging: config layering, the two-layer
//! mount, process spawn and play session tracking (PLAN.md §6).
//!
//! Staging specifics (verified against the 0.83 manual):
//! - `--noprimaryconf` and `--nolocalconf` keep the user's own
//!   `dosbox-staging.conf` and any `dosbox.conf` in the working directory out
//!   of BloogBase launches.
//! - Staging joins `[autoexec]` sections of all config files. Instead of
//!   relying on `autoexec_section = overwrite`, launches pass `--noautoexec`
//!   and send their DOS commands via `-c`, so no `[autoexec]` from any layer
//!   ever runs.
//! - After BloogBase's own mounts, `config -securemode` locks the drives: no
//!   program or batch file of a mod can `mount` a host folder, and
//!   `config -r` (a restart that could leave secure mode) is refused.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use rusqlite::params;
use serde::{Deserialize, Serialize};
use specta::Type;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::ChildStderr;
use tokio::sync::oneshot;

use crate::catalog;
use crate::compose;
use crate::custom_patches;
use crate::db::Db;
use crate::dosconf;
use crate::error::{Error, Result};
use crate::exit_screen;
use crate::firing;
use crate::game_settings;
use crate::launcher_copies;
use crate::library::now;
use crate::new_levels;
use crate::paths::AppPaths;
use crate::profiles;
use crate::quicksave;
use crate::recipe::Recipe;
use crate::runtime::{self, Runtime};
use crate::worlds;

/// Profiles with a running DOSBox process, one instance per profile (§6.2),
/// or whose files BloogBase is changing: either keeps out the other.
#[derive(Default)]
pub struct Running(Arc<Mutex<HashMap<String, Use>>>);

/// What a profile is claimed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    Playing,
    Changing,
}

impl Running {
    /// Whether the profile is playing or its files are being changed.
    pub fn contains(&self, id: &str) -> bool {
        lock(&self.0).contains_key(id)
    }

    /// Marks `id` as playing until the claim is dropped, failing if it
    /// already is or its files are being changed.
    pub fn play(&self, id: &str) -> Result<Claim> {
        self.claim_for(Use::Playing, [id])
    }

    /// Marks `id` as having its files changed until the claim is dropped,
    /// failing if it's playing or being changed already.
    pub fn claim(&self, id: &str) -> Result<Claim> {
        self.claim_all([id])
    }

    /// Marks all of `ids` as having their files changed until the claim is
    /// dropped, or none if one of them is claimed already.
    pub fn claim_all<S: Into<String>>(&self, ids: impl IntoIterator<Item = S>) -> Result<Claim> {
        self.claim_for(Use::Changing, ids)
    }

    fn claim_for<S: Into<String>>(
        &self,
        how: Use,
        ids: impl IntoIterator<Item = S>,
    ) -> Result<Claim> {
        let mut ids: Vec<String> = ids.into_iter().map(Into::into).collect();
        ids.sort();
        ids.dedup();
        let mut set = lock(&self.0);
        let held: Vec<Use> = ids.iter().filter_map(|id| set.get(id).copied()).collect();
        if held.contains(&Use::Playing) {
            return Err(Error::AlreadyRunning);
        }
        if !held.is_empty() {
            return Err(Error::ChangingFiles);
        }
        set.extend(ids.iter().map(|id| (id.clone(), how)));
        Ok(Claim {
            set: Arc::clone(&self.0),
            ids,
        })
    }
}

/// Profiles marked as running; dropping it releases them.
#[must_use = "the profiles are released when the claim is dropped"]
pub struct Claim {
    set: Arc<Mutex<HashMap<String, Use>>>,
    ids: Vec<String>,
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut set = lock(&self.set);
        for id in &self.ids {
            set.remove(id);
        }
    }
}

fn lock(set: &Mutex<HashMap<String, Use>>) -> std::sync::MutexGuard<'_, HashMap<String, Use>> {
    set.lock().unwrap_or_else(|e| e.into_inner())
}

/// The games running right now, each with its session and a way to stop
/// it, so quitting BloogBase can end them or at least their sessions.
#[derive(Default)]
pub struct Playing(Mutex<HashMap<String, (i64, oneshot::Sender<()>)>>);

impl Playing {
    pub fn add(&self, profile_id: &str, session: i64) -> oneshot::Receiver<()> {
        let (stop, stopped) = oneshot::channel();
        self.lock().insert(profile_id.to_string(), (session, stop));
        stopped
    }

    pub fn remove(&self, profile_id: &str) {
        self.lock().remove(profile_id);
    }

    pub fn profile_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.lock().keys().cloned().collect();
        ids.sort();
        ids
    }

    /// Asks every game to stop; each one's session ends as usual.
    pub fn stop_all(&self) {
        for (_, (_, stop)) in self.lock().drain() {
            let _ = stop.send(());
        }
    }

    /// Lets the games run on without BloogBase, ending their sessions now:
    /// the time played so far counts, whatever comes after doesn't.
    pub fn abandon_all(&self, db: &Db) {
        for (profile_id, (session, _)) in self.lock().drain() {
            if let Err(e) = finish(db, session, None) {
                tracing::error!("could not end session {session} of {profile_id}: {e}");
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, (i64, oneshot::Sender<()>)>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The starts under way until DOSBox's window is up, each with a flag that
/// calls it off: the game is stopped as soon as it runs.
#[derive(Default)]
pub struct Starts(Mutex<HashMap<String, Arc<AtomicBool>>>);

impl Starts {
    /// The flag the start of `profile_id` watches.
    pub fn add(&self, profile_id: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        self.lock().insert(profile_id.to_string(), flag.clone());
        flag
    }

    /// DOSBox's window is up, or the start is over: no calling it off now.
    pub fn remove(&self, profile_id: &str) {
        self.lock().remove(profile_id);
    }

    /// Calls off the start of `profile_id`; false once it's no longer one.
    pub fn cancel(&self, profile_id: &str) -> bool {
        match self.lock().remove(profile_id) {
            Some(flag) => {
                flag.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<AtomicBool>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Quitting was asked for while these games run; the frontend asks what to do.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct QuitRequested {
    pub games: Vec<String>,
}

/// How far a launch has got, so the frontend can cover the seconds until
/// DOSBox shows its window. [`PlaySessionEnded`] follows when it closes.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct GameLaunch {
    pub profile_id: String,
    pub phase: LaunchPhase,
    /// The variant asked for (§9.7); `None` plays the one chosen. Sent as
    /// it starts, before the switch, so the overlay shows its cover.
    pub variant: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LaunchPhase {
    Starting,
    /// DOSBox's window is up.
    Shown,
    /// It didn't start; the command returns the error.
    Failed,
}

/// A controller was connected while a game runs whose DOSBox found none at
/// its start: it only plays with one after a restart.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct ControllerTooLate {
    pub profile_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct PlaySessionEnded {
    pub profile_id: String,
    pub exit_code: Option<i32>,
    pub seconds: u32,
    /// What the game printed before it ended, e.g. an error.
    pub message: Option<String>,
    /// A mod's first session with its setup ended with a message or after
    /// less than 30 seconds (`SHORT_SESSION`): it may not have started properly.
    pub start_problem: bool,
    /// A new world was to begin, but the mod generated none (§9.6).
    pub no_world: bool,
    /// Saves the game couldn't write completely, found before, during or
    /// after it.
    pub repaired: Vec<crate::save_guard::Repair>,
}

/// A first session shorter than this (seconds) looks like the mod didn't start.
pub const SHORT_SESSION: u32 = 30;

/// Everything needed to start DOSBox for one profile.
#[derive(Debug)]
pub struct LaunchSpec {
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub log: PathBuf,
    /// What a mod runs with, see [`mod_setup`]; `None` for games.
    pub setup: Option<String>,
    pub engine: catalog::Engine,
    /// Keen 1-3's fire key where one-button firing is on and fits, or is
    /// built in; for the controller, see [`one_button_key`].
    pub one_button: Option<u8>,
    /// Where what runs stands with QuickSave, as composed: `None` for games
    /// without it. Its own patches may still be in the way.
    pub quicksave: Option<quicksave::QuickSave>,
}

/// Ensures all directories and config layers exist and builds the command line.
/// `world`: what a mod with worlds runs instead of its recipe (§9.6).
/// `new_levels`: a Keen 1-3 level pack plays only its new levels, the
/// others done; a game or mod starts with the level picked
/// (`new_levels`).
pub fn prepare(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    fullscreen: bool,
    world: Option<&worlds::Run>,
    new_levels: Option<new_levels::Start>,
    language: &str,
) -> Result<LaunchSpec> {
    let (profile, layers) = profiles::get(db, profile_id)?;
    let game = catalog::game(&profile.game_id)
        .ok_or_else(|| Error::NotFound(format!("game {}", profile.game_id)))?;
    let setup = match &layers.mod_layer {
        Some(m) => Some(mod_setup(db, &profile, &m.recipe)?),
        None => None,
    };
    let dirs = paths.profile(profile_id);
    for dir in [
        &layers.upper,
        &dirs.config,
        &dirs.capture,
        &dirs.exit_screen,
    ] {
        fs::create_dir_all(dir)?;
    }
    exit_screen::prepare(&dirs.exit_screen)?;
    // Standalone mods have no copy of their game below them. Source mods
    // that need theirs anyway (`requiresGame`) only check it's there.
    let base =
        match &layers.lower {
            None if profile.standalone && layers.mod_layer.is_some() => None,
            lower => Some(lower.as_ref().ok_or_else(|| {
                Error::MissingGame(profile.missing_game.clone().unwrap_or_default())
            })?),
        };
    let own_files = match &profile.mod_id {
        Some(m) => crate::mods::own_files(db, m)?,
        None => false,
    };
    let base = base.filter(|_| !own_files);
    let settings = game_settings::get(db)?;
    let firing = (firing::supports(&game.id) && firing::enabled(db)?)
        .then(|| settings.keys.fire.unwrap_or(firing::SPACE));
    let quicksave = quicksave::supports(&game.id);
    // A game alone runs from its install unless something changes it.
    let quicksave_fits = |base: &Path| {
        quicksave::status(game, &Recipe::Episode, &[base]) == Some(quicksave::QuickSave::Patchable)
    };
    let custom = match (&profile.install_id, base) {
        (Some(install), Some(_)) => {
            custom_patches::for_install(db, game, install, profile.version_id.as_deref())?
        }
        _ => None,
    };
    let (new_levels, mut level_args) = match new_levels {
        // Any level, of a game, a level pack or another mod.
        Some(new_levels::Start::Level(level)) => {
            // A mod's generator takes no level to start.
            let run = match &level.part {
                _ if profile.worlds => None,
                Some(part) => crate::insight::any_level_in(game, &layers, part),
                None => crate::insight::any_level(game, &layers, own_files),
            }
            .ok_or(Error::LevelNotPlayable)?;
            let start = new_levels::Start::Level(level);
            let args = run.args(start.clone()).ok_or(Error::LevelNotPlayable)?;
            (Some(run.picked(start)), args)
        }
        Some(start @ new_levels::Start::World) if profile.level_pack => {
            let run = crate::insight::plan(game, &layers, own_files).ok_or(Error::NoNewLevels)?;
            let args = run.args(start.clone()).ok_or(Error::NoNewLevels)?;
            (Some(run), args)
        }
        Some(new_levels::Start::World) => return Err(Error::NoNewLevels),
        None => (None, Vec::new()),
    };
    // Keen 1 starts seconds earlier with its graphics unpacked beforehand.
    let packed = match (&layers.mod_layer, base) {
        (None, Some(base)) => compose::compressed_graphics(game, &Recipe::Episode, &[base])?,
        _ => None,
    };
    let (lower, command) = match (&layers.mod_layer, base) {
        (None, Some(base))
            if firing.is_none()
                && custom.is_none()
                && packed.is_none()
                && new_levels.is_none()
                && !(quicksave && quicksave_fits(base)) =>
        {
            (base.clone(), None)
        }
        (m, base) => {
            let composed = compose::ensure(
                paths,
                db,
                profile_id,
                base.map(PathBuf::as_path),
                m.as_ref(),
                game,
                firing,
                quicksave,
                custom.as_ref(),
                new_levels.as_ref(),
            )?;
            if let (true, Some(m)) = (composed.changed, m) {
                launcher_copies::drop(
                    paths,
                    db,
                    profile_id,
                    crate::saves::profile_game(&profile.game_id, &layers)?,
                    &m.recipe,
                    &composed.dir,
                    &layers.upper,
                )?;
            }
            // The level picked goes before a patch recipe's own arguments:
            // the game stops looking for `/TEDLEVEL` at `-nowait`
            // (`US_TextScreen`).
            let recipe = m.as_ref().map(|m| &m.recipe);
            let own = recipe.and_then(|r| new_levels.as_ref()?.recipe(r));
            let recipe = match own.as_ref().or(recipe) {
                Some(Recipe::Patch {
                    patcher,
                    patch,
                    args,
                }) if !level_args.is_empty() => Some(Recipe::Patch {
                    patcher: patcher.clone(),
                    patch: patch.clone(),
                    args: level_args.drain(..).chain(args.iter().cloned()).collect(),
                }),
                recipe => recipe.cloned(),
            };
            (composed.dir, recipe.and_then(|r| r.command()))
        }
    };
    let (command, args) = match (world, command) {
        // The setup stays the recipe's: generating and playing a world
        // belong to it.
        (Some(w), _) if layers.mod_layer.is_some() => (w.command.clone(), w.args.as_slice()),
        // The Keen 4-6 level picked follows it; the others' is in the program.
        (_, Some(c)) => (c, level_args.as_slice()),
        (_, None) => {
            let version = profile.version_id.as_deref();
            let version =
                version.filter(|_| !new_levels.as_ref().is_some_and(|r| r.runs_episode()));
            (
                profiles::find_executable(game, version, &lower)?,
                level_args.as_slice(),
            )
        }
    };
    let command = match new_levels.as_ref().and_then(|r| r.part.as_ref()) {
        Some((part, _)) => runnable_in(part, command, args, &dirs.exit_screen)?,
        None => runnable(command, args, &lower, &dirs.exit_screen)?,
    };
    let one_button = one_button_key(game, &layers, base.is_some(), firing);
    let quicksave = quicksave::profile_status(game, layers.mod_layer.as_ref(), &[&lower]);

    let confs = dosconf::ensure(
        paths,
        game.engine,
        dosconf::mod_defaults(&layers),
        &dosconf::options(db)?,
        profile_id,
        &dosconf::window_title(
            &profile,
            game,
            Some(language),
            crate::library::copies(db, &profile.game_id)?,
        ),
        fullscreen,
        language,
    )?;

    // DOSBox Staging 0.83 crashes on mount paths with non-ASCII characters
    // (e.g. an umlaut in the Windows user name), so DOSBox runs from the data
    // root and only ever sees paths relative to it.
    let rel = |p: &Path| relative(&paths.root, p);
    Ok(LaunchSpec {
        args: dosbox_args(
            &[
                rel(&confs.defaults),
                rel(&confs.options),
                rel(&confs.global),
                rel(&confs.profile),
                rel(&confs.launch),
            ],
            &rel(&lower),
            &rel(&layers.upper),
            &rel(&dirs.exit_screen),
            &command,
            // Their own sound is the PC Speaker's: what the OPL channel plays
            // in these games is a mod's music, through TSRMUSIC.COM.
            game.engine == catalog::Engine::Vorticons && settings.music == Some(false),
        ),
        cwd: paths.root.clone(),
        log: paths.logs.join(format!("dosbox-{profile_id}.log")),
        setup,
        engine: game.engine,
        one_button,
        quicksave,
    })
}

/// The key Keen 1-3 fire with in a profile, if one-button firing is on
/// (`firing`, its key) and fits what the profile runs, or is built in.
/// `with_base`: the profile runs over its game's files.
fn one_button_key(
    game: &catalog::Game,
    layers: &profiles::Layers,
    with_base: bool,
    firing: Option<u8>,
) -> Option<u8> {
    let recipe = layers
        .mod_layer
        .as_ref()
        .map_or(&Recipe::Episode, |m| &m.recipe);
    let mut dirs = layers.sources();
    if !with_base && let Some(lower) = layers.lower.as_deref() {
        dirs.retain(|d| *d != lower);
    }
    match firing::status(game, recipe, &dirs)? {
        firing::Firing::BuiltIn => Some(firing.unwrap_or(firing::SPACE)),
        firing::Firing::Patchable => firing,
        firing::Firing::Unavailable | firing::Firing::OtherVersion => None,
    }
}

/// What a mod profile runs with: the copy of the game, the mod's files (and
/// those of the mod it's played over) and the recipe. A new one, after
/// changing the recipe, the copy or the mod, starts over as a first session.
fn mod_setup(db: &Db, profile: &profiles::Profile, recipe: &Recipe) -> Result<String> {
    let (archive, base): (Option<String>, Option<String>) = db.conn().query_row(
        "SELECT m.archive_sha256, (SELECT b.archive_sha256 FROM mods b WHERE b.id = m.extends)
         FROM mods m WHERE m.id = ?1",
        [&profile.mod_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    // A variant's first session is a first session too (§9.7).
    let variant = profile
        .active_variant
        .as_ref()
        .map(|v| crate::variants::setup_suffix(&v.id))
        .unwrap_or_default();
    Ok(format!(
        "install={};mod={};base={};recipe={}{variant}",
        profile.install_id.as_deref().unwrap_or_default(),
        archive.unwrap_or_default(),
        base.unwrap_or_default(),
        serde_json::to_string(recipe).unwrap_or_default()
    ))
}

/// `path` relative to `root` if it's inside, else unchanged.
pub fn relative(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    if !rel.is_relative() && !rel.to_string_lossy().is_ascii() {
        tracing::warn!("DOSBox may not cope with this path: {}", rel.display());
    }
    rel.display().to_string()
}

/// `command` as DOSBox can run it from `-c`, with `lower` the C: drive.
/// DOSBox Staging 0.83 can't start a batch file with a space in its name,
/// quoted or not (DasBrot's First Mod's `DasBrots First Mod.bat`); its
/// short name (`DASBRO~1.BAT`) depends on the other files. And it turns
/// every `'` in a `-c` command into `"` (Billy Can't's
/// `CK5PATCH.EXE Can't.pat` became `Can"t.pat`), but not in batch files.
/// So such a batch file is copied to drive X, and such a command runs from
/// a batch file there. `args` follow the command, e.g. a world's seed.
fn runnable(command: String, args: &[String], lower: &Path, exit_screen: &Path) -> Result<String> {
    let start = exit_screen.join(START);
    let batch = lower.join(&command);
    let with_args = |c: String| {
        std::iter::once(c)
            .chain(args.iter().cloned())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let copy = format!("{}:\\{START}", exit_screen::DRIVE);
    if command.contains(' ') && is_batch(&command) && batch.is_file() {
        dosconf::write_if_changed(&start, fs::read(batch)?)?;
        Ok(with_args(copy))
    } else if command.contains('\'') {
        let line = run_line(&with_args(command));
        dosconf::write_if_changed(&start, format!("{line}\r\n"))?;
        Ok(copy)
    } else {
        Ok(with_args(command))
    }
}

/// `command` as DOSBox can run it from `-c` in the folder `part` of the C:
/// drive: from a batch file, as [`runnable`]'s.
fn runnable_in(part: &str, command: String, args: &[String], exit_screen: &Path) -> Result<String> {
    let command = std::iter::once(command)
        .chain(args.iter().cloned())
        .collect::<Vec<_>>()
        .join(" ");
    let batch = format!("@cd \\{part}\r\n{}\r\n", run_line(&command));
    dosconf::write_if_changed(&exit_screen.join(START), batch)?;
    Ok(format!("{}:\\{START}", exit_screen::DRIVE))
}

/// The batch file [`runnable`] and [`runnable_in`] write.
const START: &str = "START.BAT";

pub(crate) fn is_batch(file: &str) -> bool {
    file.to_ascii_uppercase().ends_with(".BAT")
}

/// `command` without its echo. A batch file started without CALL never
/// returns, so `exit` would not run.
pub(crate) fn run_line(command: &str) -> String {
    if command.split_whitespace().next().is_some_and(is_batch) {
        format!("@call {command}")
    } else {
        format!("@{command}")
    }
}

fn dosbox_args(
    confs: &[String],
    lower: &str,
    upper: &str,
    exit_screen: &str,
    command: &str,
    mute_opl: bool,
) -> Vec<String> {
    let mut args: Vec<String> = vec!["--noprimaryconf".into(), "--nolocalconf".into()];
    for conf in confs {
        args.push("--conf".into());
        args.push(conf.clone());
    }
    args.push("--noautoexec".into());
    // `@` and `> NUL` keep our commands and their messages off the screen,
    // so the game's output comes first. Batch files still echo, as in DOS.
    // The screen saver stays visible: it marks the end of the game's output.
    let mute = mute_opl.then(|| "@mixer opl 0 > NUL".to_string());
    let mounts = [
        format!("@mount C \"{lower}\" > NUL"),
        format!("@mount C \"{upper}\" -t overlay > NUL"),
        format!("@mount {} \"{exit_screen}\" > NUL", exit_screen::DRIVE),
    ];
    let run = [
        "@config -securemode > NUL".into(),
        "@C:".into(),
        run_line(command),
        exit_screen::command(),
        "exit".into(),
    ];
    for cmd in mounts.into_iter().chain(mute).chain(run) {
        args.push("-c".into());
        args.push(cmd);
    }
    args
}

/// What DOSBox's log tells while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogEvent {
    /// Its window is up.
    Shown,
    /// It found no controller at its start, and won't look again.
    NoController,
}

/// Starts DOSBox and records the session start; `on_log` hears what its
/// log tells. Returns the running child and the session id to pass to
/// [`finish`].
pub fn spawn(
    runtime: &Runtime,
    spec: &LaunchSpec,
    db: &Db,
    profile_id: &str,
    on_log: impl FnMut(LogEvent) + Send + 'static,
) -> Result<(tokio::process::Child, i64)> {
    let log = File::create(&spec.log)?;
    let mut cmd = Command::new(&runtime.path);
    cmd.args(&spec.args)
        .current_dir(&spec.cwd)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(Stdio::piped());
    runtime::hide_console(&mut cmd);
    tracing::info!("launching {profile_id}: {} {:?}", runtime.path, spec.args);
    let mut child = tokio::process::Command::from(cmd).spawn()?;
    if let Some(stderr) = child.stderr.take() {
        let pid = child.id().unwrap_or_default();
        tokio::spawn(watch(stderr, log, pid, on_log));
    }
    let session = start_session(db, profile_id, spec.setup.as_deref(), now())?;
    Ok((child, session))
}

/// Copies DOSBox's log output to `log`. At the first video mode it
/// presents, gives its window our icon and tells [`LogEvent::Shown`]; tells
/// [`LogEvent::NoController`] when it finds none. Reads to the end, so
/// DOSBox never blocks on a full pipe.
async fn watch(stderr: ChildStderr, mut log: File, pid: u32, mut on_log: impl FnMut(LogEvent)) {
    let mut reader = BufReader::new(stderr);
    let mut shown = false;
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let _ = log.write_all(&line);
        if !shown && shows_window(&line) {
            shown = true;
            set_icon(pid);
            on_log(LogEvent::Shown);
        }
        if finds_no_controller(&line) {
            on_log(LogEvent::NoController);
        }
    }
}

/// The icon of game windows: a terminal rather than the app's own, so the
/// taskbar tells the two apart.
#[cfg_attr(not(windows), allow(dead_code))]
const GAME_ICON: &[u8] = include_bytes!("../icons/dosbox.ico");

/// The image in the .ico file `ico` best suited for `size` pixels: the
/// smallest one at least that big, else the biggest. PNG or DIB data, as
/// `CreateIconFromResourceEx` takes it.
#[cfg_attr(not(windows), allow(dead_code))]
fn icon_image(ico: &[u8], size: u32) -> Option<&[u8]> {
    let count = u16::from_le_bytes(ico.get(4..6)?.try_into().ok()?);
    let mut images = Vec::new();
    for i in 0..usize::from(count) {
        let entry = ico.get(6 + i * 16..6 + (i + 1) * 16)?;
        // 0 means 256.
        let width = if entry[0] == 0 {
            256
        } else {
            u32::from(entry[0])
        };
        let len = u32::from_le_bytes(entry[8..12].try_into().ok()?) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
        images.push((width, ico.get(offset..offset.checked_add(len)?)?));
    }
    images.sort_by_key(|(width, _)| *width);
    let fits = images.iter().find(|(width, _)| *width >= size);
    fits.or(images.last()).map(|(_, data)| *data)
}

/// [`GAME_ICON`] at `size` pixels as an `HICON`, 0 if Windows can't read it.
#[cfg(windows)]
fn game_icon(size: i32) -> isize {
    use windows_sys::Win32::Foundation::TRUE;
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconFromResourceEx, LR_DEFAULTCOLOR};

    let Some(image) = icon_image(GAME_ICON, size as u32) else {
        return 0;
    };
    // SAFETY: `image` stays valid during the call.
    unsafe {
        CreateIconFromResourceEx(
            image.as_ptr(),
            image.len() as u32,
            TRUE,
            0x0003_0000,
            size,
            size,
            LR_DEFAULTCOLOR,
        ) as isize
    }
}

/// Puts [`GAME_ICON`] on the windows of process `pid` in place of DOSBox's
/// own. Windows keeps the icon across processes as long as BloogBase runs,
/// which it does while games do.
#[cfg(windows)]
fn set_icon(pid: u32) {
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, TRUE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetSystemMetrics, GetWindowThreadProcessId, ICON_BIG, ICON_SMALL, SM_CXICON,
        SM_CXSMICON, SendMessageW, WM_SETICON,
    };

    /// Made once and kept for the app's lifetime, shared by all game windows.
    static ICONS: OnceLock<(isize, isize)> = OnceLock::new();

    struct Icons {
        pid: u32,
        small: isize,
        big: isize,
    }
    unsafe extern "system" fn each(window: HWND, icons: LPARAM) -> i32 {
        // SAFETY: `icons` is the `Icons` passed to `EnumWindows` below.
        let icons = unsafe { &*(icons as *const Icons) };
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(window, &mut pid) };
        if pid == icons.pid {
            unsafe {
                SendMessageW(window, WM_SETICON, ICON_SMALL as usize, icons.small);
                SendMessageW(window, WM_SETICON, ICON_BIG as usize, icons.big);
            }
        }
        TRUE
    }

    // SAFETY: plain Win32 call.
    let load = |metric| game_icon(unsafe { GetSystemMetrics(metric) });
    let &(small, big) = ICONS.get_or_init(|| (load(SM_CXSMICON), load(SM_CXICON)));
    if small == 0 || big == 0 {
        tracing::warn!("no icon for the DOSBox window");
        return;
    }
    let icons = Icons { pid, small, big };
    // SAFETY: `icons` outlives `EnumWindows`.
    unsafe { EnumWindows(Some(each), &icons as *const Icons as LPARAM) };
}

#[cfg(not(windows))]
fn set_icon(_pid: u32) {}

/// E.g. `DISPLAY: VGA 720x400 16-colour text mode 03h at 70.087 Hz, scaled
/// to 1067x800 pixels …`, logged once the window shows that mode; earlier
/// `DISPLAY:` lines only plan the window.
fn shows_window(line: &[u8]) -> bool {
    let line = String::from_utf8_lossy(line);
    line.contains("DISPLAY: ") && line.contains(" mode ") && line.contains(" scaled to ")
}

/// `MAPPER: No joysticks found`, logged at the start.
fn finds_no_controller(line: &[u8]) -> bool {
    String::from_utf8_lossy(line).contains("MAPPER: No joysticks found")
}

fn start_session(db: &Db, profile_id: &str, setup: Option<&str>, at: i64) -> Result<i64> {
    let conn = db.conn();
    conn.execute(
        "INSERT INTO play_sessions (profile_id, started_at, setup) VALUES (?1, ?2, ?3)",
        params![profile_id, at, setup],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Whether `session` is its profile's first with a mod's setup.
pub fn first_with_setup(db: &Db, session: i64) -> Result<bool> {
    Ok(db.conn().query_row(
        "SELECT s.setup IS NOT NULL AND NOT EXISTS (
             SELECT 1 FROM play_sessions e
             WHERE e.profile_id = s.profile_id AND e.setup = s.setup AND e.id < s.id)
         FROM play_sessions s WHERE s.id = ?1",
        [session],
        |r| r.get(0),
    )?)
}

/// Forgets a session that never got going, as a start called off: it
/// counts neither as played nor as a first start with a mod's setup.
pub fn discard(db: &Db, session: i64) -> Result<()> {
    db.conn()
        .execute("DELETE FROM play_sessions WHERE id = ?1", [session])?;
    Ok(())
}

/// Records the end of a session and returns its length in seconds.
pub fn finish(db: &Db, session: i64, exit_code: Option<i32>) -> Result<u32> {
    end_session(db, session, now(), exit_code)
}

fn end_session(db: &Db, session: i64, at: i64, exit_code: Option<i32>) -> Result<u32> {
    let conn = db.conn();
    conn.execute(
        "UPDATE play_sessions SET ended_at = ?2, exit_code = ?3 WHERE id = ?1",
        params![session, at, exit_code],
    )?;
    let started: i64 = conn.query_row(
        "SELECT started_at FROM play_sessions WHERE id = ?1",
        [session],
        |r| r.get(0),
    )?;
    Ok((at - started).max(0) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;
    use crate::source::testutil::*;

    fn setup() -> (tempfile::TempDir, AppPaths, Db) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(tmp.path().join("data dir"));
        paths.ensure().unwrap();
        let db = Db::open_in_memory().unwrap();
        let src = tmp.path().join("k4");
        write_folder(&src, KEEN4);
        library::import(&paths, &db, &src).unwrap();
        (tmp, paths, db)
    }

    #[test]
    fn batch_files_are_called_so_dosbox_exits() {
        let cmd = |c: &str| dosbox_args(&[], "l", "u", "x", c, false)[14].clone();
        assert_eq!(cmd("cool1.bat"), "@call cool1.bat");
        assert_eq!(cmd("PLAY.BAT -x"), "@call PLAY.BAT -x");
        assert_eq!(cmd("KEEN1.EXE"), "@KEEN1.EXE");
    }

    #[test]
    fn commands_with_apostrophes_run_from_a_batch_file() {
        let tmp = tempfile::tempdir().unwrap();
        let x = tmp.path();
        assert_eq!(
            runnable("KEEN1.EXE".into(), &[], x, x).unwrap(),
            "KEEN1.EXE"
        );
        assert!(!x.join(START).exists());
        let cmd = runnable("CK5PATCH.EXE Can't.pat".into(), &[], x, x).unwrap();
        assert_eq!(cmd, r"X:\START.BAT");
        assert_eq!(
            fs::read_to_string(x.join(START)).unwrap(),
            "@CK5PATCH.EXE Can't.pat\r\n"
        );
        assert_eq!(
            dosbox_args(&[], "l", "u", "x", &cmd, false)[14],
            r"@call X:\START.BAT"
        );
    }

    #[test]
    fn a_level_of_a_part_runs_in_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let x = tmp.path();
        let args = ["/TEDLEVEL".to_string(), "3".to_string()];
        assert_eq!(
            runnable_in("CRAIG", "CKPATCH.EXE A.PAT".into(), &args, x).unwrap(),
            r"X:\START.BAT"
        );
        assert_eq!(
            fs::read_to_string(x.join(START)).unwrap(),
            "@cd \\CRAIG\r\n@CKPATCH.EXE A.PAT /TEDLEVEL 3\r\n"
        );
    }

    #[test]
    fn batch_files_with_spaces_run_from_a_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let (c, x) = (tmp.path().join("c"), tmp.path().join("x"));
        fs::create_dir_all(&c).unwrap();
        fs::create_dir_all(&x).unwrap();
        let batch = "@echo off\r\nck4patch patch4.pat -nowait\r\n";
        fs::write(c.join("DasBrots First Mod.bat"), batch).unwrap();
        let cmd = runnable("DasBrots First Mod.bat".into(), &[], &c, &x).unwrap();
        assert_eq!(cmd, r"X:\START.BAT");
        assert_eq!(fs::read_to_string(x.join(START)).unwrap(), batch);
        assert_eq!(
            runnable("PLAY.BAT".into(), &[], &c, &x).unwrap(),
            "PLAY.BAT"
        );
        // A world's seed and options follow the command (§9.6).
        let args = ["/SEED".to_string(), "12".to_string()];
        assert_eq!(
            runnable("PLAY.BAT".into(), &args, &c, &x).unwrap(),
            "PLAY.BAT /SEED 12"
        );
        assert_eq!(
            runnable("DasBrots First Mod.bat".into(), &args, &c, &x).unwrap(),
            r"X:\START.BAT /SEED 12"
        );
    }

    #[test]
    fn prepare_writes_layers_and_builds_command_line() {
        let (_tmp, paths, db) = setup();
        let spec = prepare(&paths, &db, "keen4-1", false, None, None, "en").unwrap();
        let dirs = paths.profile("keen4-1");
        // Only mods tell first sessions apart.
        assert_eq!(spec.setup, None);

        // Everything relative to the data root, which DOSBox runs in.
        let p = |parts: &[&str]| parts.iter().collect::<PathBuf>().display().to_string();
        let expected: Vec<String> = [
            "--noprimaryconf",
            "--nolocalconf",
            "--conf",
            &p(&["configs", "defaults", "galaxy.conf"]),
            "--conf",
            &p(&["configs", "options.conf"]),
            "--conf",
            &p(&["configs", "global-override.conf"]),
            "--conf",
            &p(&["profiles", "keen4-1", "config", "override.conf"]),
            "--conf",
            &p(&["profiles", "keen4-1", "generated", "launch.conf"]),
            "--noautoexec",
            "-c",
            &format!("@mount C \"{}\" > NUL", p(&["library", "keen4-1", "base"])),
            "-c",
            &format!(
                "@mount C \"{}\" -t overlay > NUL",
                p(&["profiles", "keen4-1", "state"])
            ),
            "-c",
            &format!(
                "@mount X \"{}\" > NUL",
                p(&["profiles", "keen4-1", "generated", "exit"])
            ),
            "-c",
            "@config -securemode > NUL",
            "-c",
            "@C:",
            "-c",
            "@KEEN4E.EXE",
            "-c",
            r"X:\SCREEN.COM X:\SCREEN.BIN",
            "-c",
            "exit",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(spec.args, expected);
        assert_eq!(spec.cwd, paths.root);
        for conf in spec.args.iter().skip(3).step_by(2).take(5) {
            assert!(paths.root.join(conf).is_file(), "{conf}");
        }

        assert!(
            fs::read_to_string(paths.default_conf("galaxy"))
                .unwrap()
                .contains("[cpu]")
        );
        let launch = fs::read_to_string(&dirs.launch_conf).unwrap();
        assert!(launch.contains(&format!("capture_dir = {}", p(&["..", "capture"]))));
        assert!(!launch.contains("[autoexec]"));
        assert!(launch.contains("program=\"Commander Keen 4: Secret of the Oracle – BloogBase\""));
        assert!(dirs.capture.is_dir());
    }

    #[test]
    fn user_overrides_are_kept_and_defaults_refreshed() {
        let (_tmp, paths, db) = setup();
        prepare(&paths, &db, "keen4-1", false, None, None, "en").unwrap();
        let dirs = paths.profile("keen4-1");
        fs::write(&dirs.override_conf, "[cpu]\ncpu_cycles = 1\n").unwrap();
        fs::write(paths.global_override_conf(), "[sdl]\nfullscreen = on\n").unwrap();
        fs::write(paths.default_conf("galaxy"), "stale").unwrap();

        prepare(&paths, &db, "keen4-1", false, None, None, "en").unwrap();
        assert_eq!(
            fs::read_to_string(&dirs.override_conf).unwrap(),
            "[cpu]\ncpu_cycles = 1\n"
        );
        assert_eq!(
            fs::read_to_string(paths.global_override_conf()).unwrap(),
            "[sdl]\nfullscreen = on\n"
        );
        assert_eq!(
            fs::read_to_string(paths.default_conf("galaxy")).unwrap(),
            include_str!("../configs/galaxy.conf")
        );
    }

    #[test]
    fn resetting_all_user_layers_puts_back_the_templates() {
        let (_tmp, paths, db) = setup();
        prepare(&paths, &db, "keen4-1", false, None, None, "en").unwrap();
        let dirs = paths.profile("keen4-1");
        fs::write(&dirs.override_conf, "[cpu]\ncpu_cycles = 1\n").unwrap();
        fs::write(paths.global_override_conf(), "[sdl]\nfullscreen = on\n").unwrap();

        dosconf::reset_all(&paths, &db).unwrap();
        assert_eq!(
            fs::read_to_string(&dirs.override_conf).unwrap(),
            dosconf::PROFILE_TEMPLATE
        );
        assert_eq!(
            fs::read_to_string(paths.global_override_conf()).unwrap(),
            dosconf::GLOBAL_TEMPLATE
        );
    }

    #[test]
    fn one_button_firing_patches_a_copy_of_keen_1_3() {
        let (tmp, paths, db) = setup();
        let src = tmp.path().join("k1");
        let exe = firing::tests::exe();
        write_folder(
            &src,
            &[
                ("KEEN1.EXE", &exe),
                ("EGAHEAD.CK1", b"h"),
                ("EGALATCH.CK1", b"l"),
                ("EGASPRIT.CK1", b"s"),
                ("LEVEL01.CK1", b"1"),
                ("SOUNDS.CK1", b"a"),
            ],
        );
        library::import(&paths, &db, &src).unwrap();
        assert!(firing::enabled(&db).unwrap(), "on by default");

        let mount = |id: &str| {
            prepare(&paths, &db, id, false, None, None, "en")
                .unwrap()
                .args[14]
                .clone()
        };
        // Keen 4 has no such patch: it still runs from the install.
        assert!(mount("keen4-1").contains(&relative(&paths.root, &paths.library)));
        assert!(mount("keen1-1").contains(&relative(&paths.root, &paths.composed("keen1-1"))));
        let patched = fs::read(paths.composed("keen1-1").join("KEEN1.EXE")).unwrap();
        assert_ne!(patched, exe);
        assert_eq!(
            fs::read(paths.library.join("keen1-1/base/KEEN1.EXE")).unwrap(),
            exe
        );

        firing::set_enabled(&db, false).unwrap();
        assert!(mount("keen1-1").contains(&relative(&paths.root, &paths.library)));

        // Keen 1's compressed graphics are unpacked in a copy, too.
        let mut head = vec![0u8; 48];
        head[8] = 48;
        head[46] = 3;
        fs::write(paths.library.join("keen1-1/base/EGAHEAD.CK1"), head).unwrap();
        assert!(mount("keen1-1").contains(&relative(&paths.root, &paths.composed("keen1-1"))));
    }

    #[test]
    fn the_controller_fires_with_the_one_button_key() {
        let (tmp, paths, db) = setup();
        let id = keen1(tmp.path(), &paths, &db);
        let one_button = |db: &Db| {
            prepare(&paths, db, &id, false, None, None, "en")
                .unwrap()
                .one_button
        };
        assert_eq!(one_button(&db), Some(firing::SPACE));
        let settings = game_settings::GameSettings {
            keys: game_settings::GameKeys {
                fire: Some(0x2D),
                ..Default::default()
            },
            ..Default::default()
        };
        game_settings::set(&db, &settings).unwrap();
        assert_eq!(one_button(&db), Some(0x2D));
        firing::set_enabled(&db, false).unwrap();
        assert_eq!(one_button(&db), None, "fires with Jump and Pogo");
        assert_eq!(
            prepare(&paths, &db, "keen4-1", false, None, None, "en")
                .unwrap()
                .one_button,
            None
        );
    }

    #[test]
    fn quicksave_patches_a_copy_of_keen_4() {
        let (_tmp, paths, db) = setup();
        let exe = quicksave::tests::exe();
        let base = paths.library.join("keen4-1/base");
        fs::write(base.join("KEEN4E.EXE"), &exe).unwrap();
        let args = prepare(&paths, &db, "keen4-1", false, None, None, "en")
            .unwrap()
            .args;
        assert!(args[14].contains(&relative(&paths.root, &paths.composed("keen4-1"))));
        let patched = fs::read(paths.composed("keen4-1").join("KEEN4E.EXE")).unwrap();
        assert_ne!(patched, exe);
        assert_eq!(fs::read(base.join("KEEN4E.EXE")).unwrap(), exe);
    }

    #[test]
    fn custom_patches_patch_a_copy_of_the_game() {
        let (_tmp, paths, db) = setup();
        let mut exe = vec![0u8; 0x30];
        exe[..2].copy_from_slice(b"MZ");
        exe[8] = 2;
        let base = paths.library.join("keen4-1/base");
        fs::write(base.join("KEEN4E.EXE"), &exe).unwrap();
        // The fake files aren't a version the catalog knows.
        db.conn()
            .execute("UPDATE installs SET version_id = 'keen4-1.4-ega'", [])
            .unwrap();
        let mount = || {
            prepare(&paths, &db, "keen4-1", false, None, None, "en")
                .unwrap()
                .args[14]
                .clone()
        };
        assert!(mount().contains(&relative(&paths.root, &paths.library)));

        custom_patches::set(&db, "keen4-1", "%patch $1 $AB").unwrap();
        assert!(mount().contains(&relative(&paths.root, &paths.composed("keen4-1"))));
        let patched = || fs::read(paths.composed("keen4-1").join("KEEN4E.EXE")).unwrap();
        assert_eq!(patched()[0x21], 0xAB);
        assert_eq!(fs::read(base.join("KEEN4E.EXE")).unwrap(), exe);

        custom_patches::set(&db, "keen4-1", "%patch $1 $CD").unwrap();
        mount();
        assert_eq!(patched()[0x21], 0xCD, "a changed text recomposes");

        custom_patches::set(&db, "keen4-1", "").unwrap();
        assert!(mount().contains(&relative(&paths.root, &paths.library)));
    }

    #[test]
    fn only_new_levels_needs_a_level_pack_that_offers_them() {
        let (_tmp, paths, db) = setup();
        assert!(matches!(
            prepare(
                &paths,
                &db,
                "keen4-1",
                false,
                None,
                Some(new_levels::Start::World),
                "en"
            ),
            Err(Error::NoNewLevels)
        ));
    }

    /// Keen Dreams' START.EXE would show its menus first, and the usual start
    /// keeps them.
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn a_keen_dreams_level_starts_without_its_menus() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(tmp.path().join("data dir"));
        paths.ensure().unwrap();
        let db = Db::open_in_memory().unwrap();
        let game = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../.local/games/versions/Keen Dreams v1.13 Shareware");
        library::import(&paths, &db, &game).unwrap();
        let level = new_levels::Start::Level(new_levels::LevelStart {
            level: 3,
            difficulty: None,
            pogo: false,
            part: None,
            character: None,
        });
        for (start, command) in [(None, "@START.EXE"), (Some(level), "@KDREAMS.EXE")] {
            let spec = prepare(&paths, &db, "kdreams-1", false, None, start, "en").unwrap();
            assert!(spec.args.iter().any(|a| a == command), "{:?}", spec.args);
        }
    }

    /// Packed with LZEXE or PKLITE, the copy a level starts from has it.
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn every_vorticons_release_starts_in_a_level() {
        for (folder, exe) in [
            ("Commander Keen 1 v1.31", "KEEN1.EXE"),
            ("Commander Keen 1 v1.32", "KEEN1.EXE"),
            ("Commander Keen 1 v1.34", "KEEN1.EXE"),
            ("Commander Keen 2 v.1.31", "KEEN2.EXE"),
            ("Commander Keen 2 v1.32", "KEEN2.EXE"),
            ("Commander Keen 3 v1.31", "KEEN3.EXE"),
            ("Commander Keen 3 v1.32", "KEEN3.EXE"),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let paths = AppPaths::new(tmp.path().join("data dir"));
            paths.ensure().unwrap();
            let db = Db::open_in_memory().unwrap();
            let game = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../.local/games/versions")
                .join(folder);
            library::import(&paths, &db, &game).unwrap();
            let id = format!("{}-1", exe[..5].to_lowercase());
            let program = |start| {
                let spec = prepare(&paths, &db, &id, false, None, start, "en")
                    .unwrap_or_else(|e| panic!("{folder}: {e}"));
                let run = format!("@{exe}");
                assert!(spec.args.contains(&run), "{folder}: {:?}", spec.args);
                fs::read(paths.composed(&id).join(exe)).unwrap()
            };
            let level = new_levels::Start::Level(new_levels::LevelStart {
                level: 5,
                difficulty: None,
                pogo: false,
                part: None,
                character: None,
            });
            let usual = program(None);
            assert_ne!(program(Some(level)), usual, "{folder}");
            assert_eq!(program(None), usual, "{folder}");
        }
    }

    /// The Prisoner's Dilemma, as installed from its archive, starts a level
    /// past its menu as the character picked.
    ///
    /// `cargo test --lib a_character_starts_a_level -- --ignored`
    #[test]
    #[ignore = "needs the index's cached downloads and the games"]
    fn a_character_starts_a_level() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(tmp.path().join("data dir"));
        paths.ensure().unwrap();
        let db = Db::open_in_memory().unwrap();
        let local = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.local");
        let game = local.join("games/versions/Commander Keen 6 v1.4");
        library::import(&paths, &db, &game).unwrap();
        let archive = "8e250a1bd43df6101124f9a0138fb0d38e44aa3a660041bf3667ccc41e8f887e";
        let archive = local.join(format!("mods/index-cache/{archive}.zip"));
        let m = crate::mods::install(
            &paths,
            &db,
            &crate::mods::InstallModRequest {
                path: archive.display().to_string(),
                name: "The Prisoner's Dilemma".into(),
                recipe: crate::recipe::Recipe::Program {
                    program: "DILEMMA.EXE".into(),
                    args: Vec::new(),
                },
                install_id: Some("keen6-1".into()),
                keenwiki: None,
                extends: None,
                replace: None,
            },
        )
        .unwrap();
        let start = |level, character: &str| {
            let level = new_levels::Start::Level(new_levels::LevelStart {
                level,
                difficulty: Some(new_levels::LevelDifficulty::Hard),
                pogo: false,
                part: None,
                character: Some(character.into()),
            });
            prepare(&paths, &db, &m.profile_id, false, None, Some(level), "en")
        };
        for (level, character, saves) in [(9, "Rick", true), (8, "Keen", false)] {
            let spec = start(level, character).unwrap();
            let run = format!("@CK6PATCH.EXE ONELEVEL.CK6 /TEDLEVEL {level} hard");
            assert!(spec.args.contains(&run), "{:?}", spec.args);
            let patch = paths.composed(&m.profile_id).join("ONELEVEL.CK6");
            let patch = fs::read_to_string(patch).unwrap();
            assert_eq!(patch.contains("SAVEGAMx.RU6"), saves, "{character}");
        }
        assert!(matches!(start(9, "Keen"), Err(Error::LevelNotPlayable)));
        // The menu again.
        let spec = prepare(&paths, &db, &m.profile_id, false, None, None, "en").unwrap();
        assert!(spec.args.iter().any(|a| a.contains("DILEMMA.EXE")));
        assert!(!paths.composed(&m.profile_id).join("ONELEVEL.CK6").exists());

        let insight = crate::insight::insight(&db, &m.profile_id, None).unwrap();
        let who = |n: u8| {
            let level = insight.levels.iter().find(|l| l.number == n).unwrap();
            (level.playable, level.characters.join(" "))
        };
        assert_eq!(who(0), (false, String::new()));
        assert_eq!(who(1), (true, "Keen Rick".into()));
        assert_eq!(who(8), (true, "Keen".into()));
        assert_eq!(who(15), (true, "Rick".into()));
        assert_eq!(who(18), (true, "Keen Rick".into()));
    }

    #[test]
    fn a_level_on_its_own_needs_a_known_program() {
        let (_tmp, paths, db) = setup();
        let level = new_levels::Start::Level(new_levels::LevelStart {
            level: 1,
            difficulty: None,
            pogo: false,
            part: None,
            character: None,
        });
        assert!(matches!(
            prepare(&paths, &db, "keen4-1", false, None, Some(level), "en"),
            Err(Error::LevelNotPlayable)
        ));
    }

    #[test]
    fn launcher_copies_go_when_the_mod_changes() {
        let (tmp, paths, db) = setup();
        let src = tmp.path().join("mod");
        write_folder(
            &src,
            &[
                ("GO.COM", b"\0/C RENAME A.PAT B.PAT\0CK4PATCH B.PAT\0"),
                ("A.PAT", b"%ext ck4\n%end\n"),
            ],
        );
        let m = crate::mods::install(
            &paths,
            &db,
            &crate::mods::InstallModRequest {
                path: src.display().to_string(),
                name: "Swapper".into(),
                recipe: crate::recipe::Recipe::Program {
                    program: "GO.COM".into(),
                    args: Vec::new(),
                },
                install_id: Some("keen4-1".into()),
                keenwiki: None,
                extends: None,
                replace: None,
            },
        )
        .unwrap();

        // What a run leaves: the renamed patch, the marker hiding the old
        // name, and the game's own files.
        let (_, layers) = profiles::get(&db, &m.profile_id).unwrap();
        let state = &layers.upper;
        let run = |save: &[u8]| {
            fs::create_dir_all(state).unwrap();
            for (name, data) in [
                ("B.PAT", &b"%ext ck4\n%end\n"[..]),
                ("DBOVERLAY_DEL_A.PAT", b"empty"),
                ("SAVEGAM0.CK4", save),
                ("CONFIG.CK4", b"config"),
            ] {
                fs::write(state.join(name), data).unwrap();
            }
        };
        let files = |dir: &Path| -> Vec<String> {
            let mut n: Vec<String> = fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            n.sort();
            n
        };

        // Brought along by an earlier backup restored into the new profile:
        // cleared on its first launch.
        run(b"save");
        prepare(&paths, &db, &m.profile_id, false, None, None, "en").unwrap();
        assert_eq!(files(state), ["CONFIG.CK4", "SAVEGAM0.CK4"]);

        // Unchanged: everything stays.
        run(b"save 2");
        prepare(&paths, &db, &m.profile_id, false, None, None, "en").unwrap();
        assert_eq!(files(state).len(), 4);

        // A mod update: the copies go, after a backup of all of state/.
        fs::write(
            paths.mods.join("swapper/files/A.PAT"),
            b"%ext ck4\n%patch $1 $2\n%end\n",
        )
        .unwrap();
        // As a launch does it: the backup before playing comes first and
        // goes after a session that lost no save; the one before clearing
        // the copies has the same content but stays.
        let before = crate::backups::before_launch(&paths, &db, &m.profile_id).unwrap();
        prepare(&paths, &db, &m.profile_id, false, None, None, "en").unwrap();
        assert_eq!(files(state), ["CONFIG.CK4", "SAVEGAM0.CK4"]);
        assert!(!crate::backups::after_session(&db, &m.profile_id, before).unwrap());
        let backups = crate::backups::list(&db, &m.profile_id).unwrap();
        assert_eq!(backups.len(), 2);
        assert_eq!(
            backups[0].reason,
            Some(crate::backups::Reason::LauncherReset)
        );
        assert_eq!(backups[0].files.len(), 4);

        // Restoring everything brings the copies back; the next launch
        // clears them again. Restoring saves only rebuilds nothing.
        crate::backups::restore(&paths, &db, backups[0].id, None, None, true).unwrap();
        assert_eq!(files(state).len(), 4);
        prepare(&paths, &db, &m.profile_id, false, None, None, "en").unwrap();
        assert_eq!(files(state), ["CONFIG.CK4", "SAVEGAM0.CK4"]);
        crate::backups::restore(&paths, &db, backups[0].id, None, None, false).unwrap();
        let hash = || -> Option<String> {
            db.conn()
                .query_row(
                    "SELECT composed_hash FROM profiles WHERE id = ?1",
                    [&m.profile_id],
                    |r| r.get(0),
                )
                .unwrap()
        };
        assert!(hash().is_some());
    }

    #[test]
    fn mod_profile_runs_recipe_on_composed_layer() {
        let (tmp, paths, db) = setup();
        let src = tmp.path().join("mod");
        write_folder(
            &src,
            &[
                ("PLAY.BAT", b"ck4patch mod.pat"),
                ("CK4PATCH.EXE", b"p"),
                ("MOD.PAT", b"%ext ck4"),
                ("gamemaps.ck4", b"new"),
            ],
        );
        let info = crate::mods::inspect(&src, None).unwrap();
        let m = crate::mods::install(
            &paths,
            &db,
            &crate::mods::InstallModRequest {
                path: src.display().to_string(),
                name: "My Mod".into(),
                recipe: info.recipes[0].recipe.clone(),
                install_id: Some("keen4-1".into()),
                keenwiki: None,
                extends: None,
                replace: None,
            },
        )
        .unwrap();
        assert_eq!(
            profiles::list(&db, |_| false, |_| false).unwrap()[1].label,
            "My Mod"
        );

        let spec = prepare(&paths, &db, &m.profile_id, false, None, None, "en").unwrap();
        let setup = spec.setup.as_deref().unwrap();
        assert!(setup.contains("CK4PATCH.EXE"), "{setup}");
        let composed = paths.composed("my-mod");
        let tail: Vec<&str> = spec
            .args
            .iter()
            .rev()
            .take(16)
            .rev()
            .map(String::as_str)
            .collect();
        let lower = format!(
            "@mount C \"{}\" > NUL",
            composed.strip_prefix(&paths.root).unwrap().display()
        );
        assert_eq!(tail[1], lower);
        assert_eq!(tail[11], "@CK4PATCH.EXE MOD.PAT");
        assert_eq!(fs::read(composed.join("gamemaps.ck4")).unwrap(), b"new");
        assert!(composed.join("KEEN4E.EXE").is_file());
        let names: Vec<String> = fs::read_dir(&composed)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(!names.contains(&"GAMEMAPS.CK4".to_string()));
        // Engine defaults only: the mod needs nothing more.
        assert!(spec.args.iter().any(|a| a.ends_with("galaxy.conf")));
        let launch = fs::read_to_string(paths.profile(&m.profile_id).launch_conf).unwrap();
        assert!(launch.contains("program=\"My Mod – BloogBase\""));

        // A patch that switches on composite colors gets a CGA machine.
        fs::write(
            paths.mods.join("my-mod/files/MOD.PAT"),
            "%ext ck4
%patch $11FDD $B8 $06 $00 $CD $10 $BA $D8 $03 $B0 $1A $EE $CB
",
        )
        .unwrap();
        let spec = prepare(&paths, &db, &m.profile_id, false, None, None, "en").unwrap();
        let defaults = paths.profile(&m.profile_id).defaults_conf;
        assert!(spec.args.contains(&relative(&paths.root, &defaults)));
        let text = fs::read_to_string(&defaults).unwrap();
        assert!(text.starts_with(crate::dosconf::defaults(crate::catalog::Engine::Galaxy).1));
        assert!(text.contains(
            "[dosbox]
machine = cga
"
        ));

        // One that maps 128K of video memory gets a Paradise SVGA.
        fs::write(
            paths.mods.join("my-mod/files/MOD.PAT"),
            "%ext ck4
%patch $6E51 $BA $CE $03 $B0 $06 $EE $42 $EC $24 $F3 $EE
",
        )
        .unwrap();
        prepare(&paths, &db, &m.profile_id, false, None, None, "en").unwrap();
        assert!(fs::read_to_string(&defaults).unwrap().contains(
            "[dosbox]
machine = svga_paradise
"
        ));

        // One that requires its game starts on its own files alone, but
        // only with the game there.
        db.conn()
            .execute("UPDATE mods SET index_id = 'my-mod'", [])
            .unwrap();
        crate::mods::set_standalone(&db, "my-mod", false, true).unwrap();
        prepare(&paths, &db, &m.profile_id, false, None, None, "en").unwrap();
        assert_eq!(fs::read(composed.join("gamemaps.ck4")).unwrap(), b"new");
        assert!(!composed.join("KEEN4E.EXE").exists());
        crate::mods::set_standalone(&db, "my-mod", false, false).unwrap();

        // Without its game the mod can't start.
        crate::library::remove(&paths, &db, "keen4-1", false, false).unwrap();
        for own_files in [false, true] {
            crate::mods::set_standalone(&db, "my-mod", false, own_files).unwrap();
            match prepare(&paths, &db, &m.profile_id, false, None, None, "en") {
                Err(Error::MissingGame(game)) => assert!(game.starts_with("Commander Keen 4")),
                other => panic!("{other:?}"),
            }
        }
        // A standalone one starts on its own files alone.
        crate::mods::set_standalone(&db, "my-mod", true, true).unwrap();
        let spec = prepare(&paths, &db, &m.profile_id, false, None, None, "en").unwrap();
        assert!(spec.args.iter().any(|a| a == "@CK4PATCH.EXE MOD.PAT"));
        assert_eq!(fs::read(composed.join("gamemaps.ck4")).unwrap(), b"new");
        assert!(!composed.join("KEEN4E.EXE").exists());
    }

    #[test]
    fn dosbox_says_when_it_found_no_controller() {
        assert!(finds_no_controller(
            b"2026-11-12 09:41:16.617 | MAPPER: No joysticks found\n"
        ));
        assert!(!finds_no_controller(
            b"2026-11-12 09:41:16.617 | MAPPER: Found one joystick\n"
        ));
    }

    #[test]
    fn the_first_presented_mode_means_the_window_is_up() {
        let shows = |l: &str| shows_window(l.as_bytes());
        assert!(!shows(
            "16:54:38.921 | DISPLAY: Using 948x711 window size in windowed mode on display-0\n"
        ));
        assert!(shows(
            "16:54:42.962 | DISPLAY: VGA 720x400 16-colour text mode 03h at 70.087 Hz, \
             scaled to 1067x800 pixels with 1:1.35 (20:27) pixel aspect ratio\n"
        ));
        assert!(!shows(
            "16:54:42.962 | DISPLAY: Presenting at DOS rate without vsync\n"
        ));
    }

    #[test]
    fn game_icon_has_an_image_for_every_size() {
        // PNG images; the 256 one is stored with width 0.
        for size in [16, 20, 24, 32, 40, 48, 64, 96, 256, 512] {
            let image = icon_image(GAME_ICON, size).unwrap();
            assert_eq!(&image[1..4], b"PNG");
            let width = u32::from_be_bytes(image[16..20].try_into().unwrap());
            assert_eq!(
                width,
                if size == 96 || size == 512 {
                    256
                } else {
                    size.min(256)
                }
            );
        }
        assert_eq!(icon_image(b"", 32), None);
    }

    #[cfg(windows)]
    #[test]
    fn windows_reads_the_game_icon() {
        for size in [16, 24, 32, 48, 64] {
            assert_ne!(game_icon(size), 0, "{size}");
        }
    }

    #[test]
    fn sessions_are_tracked() {
        let (_tmp, _paths, db) = setup();
        let id = start_session(&db, "keen4-1", None, 100).unwrap();
        assert_eq!(end_session(&db, id, 160, Some(0)).unwrap(), 60);
        let p = &profiles::list(&db, |_| false, |_| false).unwrap()[0];
        assert_eq!(
            (p.session_count, p.play_seconds, p.last_played_at),
            (1, 60, Some(100))
        );
    }

    #[test]
    fn first_sessions_are_those_with_a_new_setup() {
        let (_tmp, _paths, db) = setup();
        let game = start_session(&db, "keen4-1", None, 100).unwrap();
        assert!(!first_with_setup(&db, game).unwrap());
        let first = start_session(&db, "keen4-1", Some("a"), 200).unwrap();
        let again = start_session(&db, "keen4-1", Some("a"), 300).unwrap();
        let changed = start_session(&db, "keen4-1", Some("b"), 400).unwrap();
        let back = start_session(&db, "keen4-1", Some("a"), 500).unwrap();
        assert!(first_with_setup(&db, first).unwrap());
        assert!(!first_with_setup(&db, again).unwrap());
        assert!(first_with_setup(&db, changed).unwrap());
        assert!(!first_with_setup(&db, back).unwrap());
    }

    #[test]
    fn one_instance_per_profile() {
        let running = Running::default();
        let a = running.play("a").unwrap();
        assert!(matches!(running.play("a"), Err(Error::AlreadyRunning)));
        assert!(matches!(running.claim("a"), Err(Error::AlreadyRunning)));
        let _b = running.play("b").unwrap();
        assert!(running.contains("a"));
        drop(a);
        assert!(!running.contains("a"));
        let _a = running.play("a").unwrap();
    }

    #[test]
    fn changing_files_keeps_the_game_from_starting() {
        let running = Running::default();
        let changing = running.claim("a").unwrap();
        assert!(running.contains("a"));
        assert!(matches!(running.play("a"), Err(Error::ChangingFiles)));
        assert!(matches!(running.claim("a"), Err(Error::ChangingFiles)));
        drop(changing);
        let _a = running.play("a").unwrap();
    }

    #[test]
    fn claims_all_or_none() {
        let running = Running::default();
        let b = running.play("b").unwrap();
        assert!(matches!(
            running.claim_all(["a", "b", "c"]),
            Err(Error::AlreadyRunning)
        ));
        assert!(!running.contains("a") && !running.contains("c"));
        drop(b);
        let all = running.claim_all(["a", "b", "b"]).unwrap();
        assert!(running.contains("a") && running.contains("b"));
        drop(all);
        assert!(!running.contains("a") && !running.contains("b"));
        let _none = running.claim_all(None::<String>).unwrap();
    }

    #[test]
    fn quitting_stops_games_or_ends_their_sessions() {
        let (_tmp, _paths, db) = setup();
        let playing = Playing::default();
        let mut stopped = playing.add("a", 1);
        let mut left = playing.add("keen4-1", start_session(&db, "keen4-1", None, 100).unwrap());
        assert_eq!(playing.profile_ids(), ["a", "keen4-1"]);

        playing.remove("a");
        // A game that ended on its own isn't asked to stop.
        assert!(stopped.try_recv().is_err());
        playing.abandon_all(&db);
        assert!(playing.profile_ids().is_empty());
        assert!(left.try_recv().is_err());
        let p = &profiles::list(&db, |_| false, |_| false).unwrap()[0];
        assert_eq!(p.session_count, 1);

        let mut stopped = playing.add("b", 2);
        playing.stop_all();
        assert_eq!(stopped.try_recv(), Ok(()));
        assert!(playing.profile_ids().is_empty());
    }

    #[test]
    fn a_start_can_be_called_off_until_the_window_is_up() {
        let starts = Starts::default();
        let a = starts.add("a");
        let b = starts.add("b");
        assert!(starts.cancel("a"));
        assert!(a.load(Ordering::Relaxed));
        // Only once, and only the start asked for.
        assert!(!starts.cancel("a"));
        assert!(!b.load(Ordering::Relaxed));

        starts.remove("b");
        assert!(!starts.cancel("b"));
        assert!(!b.load(Ordering::Relaxed));
    }

    /// Imports a Keen 1 with the given settings.
    fn keen1(tmp: &Path, paths: &AppPaths, db: &Db) -> String {
        let src = tmp.join("k1");
        let exe = firing::tests::exe();
        write_folder(
            &src,
            &[
                ("KEEN1.EXE", &exe),
                ("EGAHEAD.CK1", b"h"),
                ("EGALATCH.CK1", b"l"),
                ("EGASPRIT.CK1", b"s"),
                ("LEVEL01.CK1", b"1"),
                ("SOUNDS.CK1", b"a"),
            ],
        );
        library::import(paths, db, &src).unwrap()[0].id.clone()
    }

    fn music(db: &Db, on: Option<bool>) {
        let settings = crate::game_settings::GameSettings {
            music: on,
            ..Default::default()
        };
        crate::game_settings::set(db, &settings).unwrap();
    }

    const MUTE: &str = "@mixer opl 0 > NUL";

    #[test]
    fn music_off_mutes_opl_in_keen_1_3() {
        let (tmp, paths, db) = setup();
        let id = keen1(tmp.path(), &paths, &db);
        music(&db, Some(false));
        let args = prepare(&paths, &db, &id, false, None, None, "en")
            .unwrap()
            .args;
        let at = |line: &str| args.iter().position(|a| a == line);
        assert!(at(MUTE).unwrap() < at("@config -securemode > NUL").unwrap());
    }

    #[test]
    fn music_off_leaves_keen_4_to_its_file() {
        let (_tmp, paths, db) = setup();
        music(&db, Some(false));
        let args = prepare(&paths, &db, "keen4-1", false, None, None, "en")
            .unwrap()
            .args;
        assert!(!args.iter().any(|a| a == MUTE));
    }

    #[test]
    fn music_unset_or_on_changes_nothing() {
        let (tmp, paths, db) = setup();
        let id = keen1(tmp.path(), &paths, &db);
        for on in [None, Some(true)] {
            music(&db, on);
            let args = prepare(&paths, &db, &id, false, None, None, "en")
                .unwrap()
                .args;
            assert!(!args.iter().any(|a| a == MUTE), "{on:?}");
        }
    }

    #[test]
    fn the_fire_key_reaches_the_composed_copy() {
        let (tmp, paths, db) = setup();
        let id = keen1(tmp.path(), &paths, &db);
        let settings = crate::game_settings::GameSettings {
            keys: crate::game_settings::GameKeys {
                fire: Some(0x1E),
                ..Default::default()
            },
            ..Default::default()
        };
        crate::game_settings::set(&db, &settings).unwrap();
        prepare(&paths, &db, &id, false, None, None, "en").unwrap();
        let exe = fs::read(paths.composed(&id).join("KEEN1.EXE")).unwrap();
        let at = 0x20 + 0x3B23 + 9;
        assert_eq!(&exe[at..at + 2], &0x504Au16.to_le_bytes());
    }
}

/// Manual end-to-end check against the real DOSBox Staging download:
/// `BLOOGBASE_E2E_GAME=<folder with a Keen game> cargo test e2e -- --ignored --nocapture`
/// Opens the game for a few seconds, then closes it.
#[cfg(test)]
mod e2e {
    use std::time::Duration;

    use super::*;
    use crate::library;

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "downloads DOSBox and opens a window"]
    async fn download_import_and_launch() {
        let game = std::env::var("BLOOGBASE_E2E_GAME").expect("set BLOOGBASE_E2E_GAME");
        // Non-ASCII on purpose, like many Windows user names.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/e2e/Jürgen");
        let _ = fs::remove_dir_all(&root);
        let paths = AppPaths::new(&root);
        paths.ensure().unwrap();
        let db = Db::open(&paths.database).unwrap();
        dosconf::set_options(
            &db,
            &dosconf::DisplayOptions {
                fullscreen: false,
                ..Default::default()
            },
        )
        .unwrap();

        let status = runtime::install(paths.clone(), &db, |phase, received, total| {
            eprintln!("{phase:?} {received}/{total}")
        })
        .await
        .unwrap();
        let rt = status.active.unwrap();
        eprintln!("runtime: {rt:?}");

        let installs = library::import(&paths, &db, Path::new(&game)).unwrap();
        let id = &installs[0].id;
        let spec = prepare(&paths, &db, id, false, None, None, "en").unwrap();
        let (mut child, session) = spawn(&rt, &spec, &db, id, |_| {}).unwrap();
        tokio::time::sleep(Duration::from_secs(8)).await;
        assert!(
            child.try_wait().unwrap().is_none(),
            "DOSBox exited early, see {}",
            spec.log.display()
        );
        child.kill().await.unwrap();
        let secs = finish(&db, session, None).unwrap();
        assert!(secs >= 8);
        eprintln!("log: {}", spec.log.display());
    }
}

/// Manual check that real mods start: imports the game folders in
/// `.local/games` (`platforms`, `disks`, `test`, `versions`), installs every mod in `.local/mods` on each install it
/// fits, runs it in DOSBox for a few seconds and saves a screenshot to
/// `target/e2e-mods/shots/`.
/// `BLOOGBASE_E2E_DOSBOX=<dosbox.exe> cargo test e2e_mods -- --ignored --nocapture --test-threads=1`
/// (`BLOOGBASE_E2E_ONLY=<part of an archive name>` for some mods only)
#[cfg(all(test, windows))]
mod e2e_mods {
    use std::time::Duration;

    use super::*;
    use crate::{library, mods};

    /// Captures only the DOSBox window (via `PrintWindow`, so nothing else on
    /// the desktop ends up in the image).
    fn screenshot(pid: u32, path: &Path) {
        const SCRIPT: &str = r#"
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Win {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
  public struct RECT { public int L, T, R, B; }
}
'@
[Win]::SetProcessDPIAware() | Out-Null
$h = (Get-Process -Id $env:SHOT_PID).MainWindowHandle
if ($h -eq 0) { exit 1 }
$r = New-Object Win+RECT
[Win]::GetWindowRect($h, [ref]$r) | Out-Null
$bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$dc = $g.GetHdc(); [Win]::PrintWindow($h, $dc, 2) | Out-Null; $g.ReleaseHdc($dc)
$bmp.Save($env:SHOT_PATH)
"#;
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-Command", SCRIPT])
            .env("SHOT_PID", pid.to_string())
            .env("SHOT_PATH", path)
            .status();
    }

    fn sorted_entries(dir: &Path) -> Vec<PathBuf> {
        let mut v: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        v.sort();
        v
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "opens DOSBox windows"]
    async fn e2e_mods_start() {
        let local = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.local");
        let dosbox = std::env::var("BLOOGBASE_E2E_DOSBOX").expect("set BLOOGBASE_E2E_DOSBOX");
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/e2e-mods");
        let _ = fs::remove_dir_all(&root);
        let paths = AppPaths::new(&root);
        paths.ensure().unwrap();
        let shots = root.join("shots");
        fs::create_dir_all(&shots).unwrap();
        let db = Db::open(&paths.database).unwrap();
        dosconf::set_options(
            &db,
            &dosconf::DisplayOptions {
                fullscreen: false,
                ..Default::default()
            },
        )
        .unwrap();
        let rt = Runtime {
            id: "e2e".into(),
            version: runtime::pinned_version().into(),
            path: dosbox,
        };

        let games = local.join("games");
        let folders = sorted_entries(&games.join("platforms"))
            .into_iter()
            .chain([games.join("disks")])
            .chain(sorted_entries(&games.join("test")))
            .chain([games.join("versions")]);
        for game in folders {
            match library::import(&paths, &db, &game) {
                Ok(found) => {
                    for i in found {
                        eprintln!("game {}: {} {:?}", game.display(), i.id, i.version_id);
                    }
                }
                Err(e) => eprintln!("game {}: {e}", game.display()),
            }
        }
        let installs = library::list(&db).unwrap();
        // Part of the archive name, to launch only those.
        let only = std::env::var("BLOOGBASE_E2E_ONLY").ok();

        for zip in sorted_entries(&local.join("mods")) {
            let name = zip.file_stem().unwrap().to_string_lossy().into_owned();
            if only.as_deref().is_some_and(|o| !name.contains(o)) {
                continue;
            }
            let info = match mods::inspect(&zip, None) {
                Ok(i) => i,
                Err(e) => {
                    eprintln!("{name}: inspect failed: {e}");
                    continue;
                }
            };
            let mut tried = false;
            for install in installs.iter().filter(|i| i.game_id == info.game_id) {
                let request = mods::InstallModRequest {
                    path: zip.display().to_string(),
                    name: String::new(),
                    recipe: info.recipes[0].recipe.clone(),
                    install_id: Some(install.id.clone()),
                    keenwiki: None,
                    extends: None,
                    replace: None,
                };
                let m = match mods::install(&paths, &db, &request) {
                    Ok(m) => m,
                    Err(e) => {
                        eprintln!("{name} on {}: refused: {e}", install.id);
                        continue;
                    }
                };
                tried = true;
                let spec = prepare(&paths, &db, &m.profile_id, false, None, None, "en").unwrap();
                let (mut child, session) = spawn(&rt, &spec, &db, &m.profile_id, |_| {}).unwrap();
                tokio::time::sleep(Duration::from_secs(7)).await;
                let exited = child.try_wait().unwrap();
                if let (None, Some(pid)) = (exited, child.id()) {
                    screenshot(pid, &shots.join(format!("{}.png", m.profile_id)));
                }
                let _ = child.kill().await;
                finish(&db, session, None).unwrap();
                let outcome = match exited {
                    None => "running".to_string(),
                    Some(s) => format!("EXITED EARLY ({s})"),
                };
                eprintln!(
                    "{name} on {} ({:?}): {outcome} -> shots/{}.png",
                    install.id, install.version_id, m.profile_id
                );
                // One that needs no game goes on none, whichever was picked.
                if info.standalone {
                    break;
                }
            }
            if !tried {
                eprintln!("{name}: no fitting install");
            }
        }
    }
}
