//! The mod index: checking for a new one, tying installed mods to it, installing its mods.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;

use crate::db::Db;
use crate::error::{CommandResult, Error, Result};
use crate::free_games;
use crate::jobs::{self, Job, JobKind, JobPhase, Jobs};
use crate::launcher::{Claim, Running};
use crate::mod_index::{self, IndexMod, IndexStatus, IndexUpdated, ModIndex};
use crate::mods::{self, Curated};
use crate::paths::AppPaths;

use super::warn_if_damaged;

#[tauri::command]
#[specta::specta]
pub fn index_status(index: State<'_, ModIndex>) -> IndexStatus {
    index.status()
}

/// Checks for a new mod index; `force` even if the last check was recent.
#[tauri::command]
#[specta::specta]
pub async fn refresh_index(app: AppHandle, force: bool) -> IndexStatus {
    let status = app.state::<ModIndex>().refresh(force).await;
    link_installed(&app);
    let _ = IndexUpdated(status.clone()).emit(&app);
    status
}

/// See [`mod_index::link_installed`], [`mod_index::follow_roots`] and
/// [`mod_index::follow_entries`]; a failure only leaves mods untied or as
/// they were.
pub fn link_installed(app: &AppHandle) {
    if let Err(e) = mod_index::link_installed(
        &app.state::<ModIndex>(),
        &app.state::<Db>(),
        &app.state::<AppPaths>(),
    ) {
        tracing::warn!("could not tie installed mods to the index: {e}");
    }
    if let Err(e) = mod_index::follow_roots(
        &app.state::<ModIndex>(),
        &app.state::<Db>(),
        &app.state::<AppPaths>(),
        &app.state::<Running>(),
    ) {
        tracing::warn!("could not move installed mods to their entry's root: {e}");
    }
    if let Err(e) = mod_index::follow_entries(
        &app.state::<ModIndex>(),
        &app.state::<Db>(),
        &app.state::<AppPaths>(),
        &app.state::<Running>(),
    ) {
        tracing::warn!("could not have installed mods follow their entry: {e}");
    }
    convert_variants(app);
}

/// Turns installed mods into ones with their entry's variants, in the
/// background: it may download archives (§9.7). Without a network they
/// stay as they are until the next index check; one run at a time.
fn convert_variants(app: &AppHandle) {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let todo = match mod_index::variants_to_convert(&app.state::<ModIndex>(), &app.state::<Db>()) {
        Ok(t) if !t.is_empty() => t,
        Ok(_) => return,
        Err(e) => {
            tracing::warn!("could not look for mods to get variants: {e}");
            return;
        }
    };
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for t in todo {
            if let Err(e) = convert_one(&app, &t).await {
                tracing::warn!("mod {} keeps its files until the next check: {e}", t.mod_id);
            }
        }
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

/// [`convert_variants`] for one mod.
async fn convert_one(app: &AppHandle, t: &mod_index::ToConvert) -> Result<()> {
    match convert_mod(app, &t.mod_id, &t.entry, &|_, _| {}).await? {
        true => {
            // The UI reads profiles and mods again.
            let _ = mod_index::IndexUpdated(app.state::<ModIndex>().status()).emit(app);
        }
        false => tracing::info!("mod {} runs; it gets its variants later", t.mod_id),
    }
    Ok(())
}

/// Turns `mod_id` into a mod with the variants of `entry`
/// ([`mods::convert_to_variants`]), from its kept archive, or the download,
/// and the parts, downloaded with `progress`. `false` while it runs.
pub(super) async fn convert_mod(
    app: &AppHandle,
    mod_id: &str,
    entry: &mod_index::IndexEntry,
    progress: &impl Fn(u64, u64),
) -> Result<bool> {
    let paths = app.state::<AppPaths>().inner().clone();
    let mut c = Curated::new(entry, 0);
    let kept = mods::kept_archive(&paths, mod_id, &c.url).filter(|p| {
        std::fs::read(p)
            .is_ok_and(|d| crate::detect::sha256_hex(&d).eq_ignore_ascii_case(&c.sha256))
    });
    let downloaded = match kept {
        Some(_) => None,
        None => Some(mod_index::archive(&paths.cache, entry, None, progress).await?),
    };
    let parts = mod_index::parts(
        &paths.cache,
        entry,
        &std::collections::BTreeMap::new(),
        progress,
    )
    .await?;
    c.part_files = parts.clone();
    // A copy: the kept one's folder gets replaced while it's read.
    let main = paths.cache.join(format!("mod-{mod_id}-variants.zip"));
    let from = kept
        .clone()
        .or_else(|| downloaded.as_ref().map(|a| a.path.clone()))
        .expect("one of them");
    std::fs::copy(&from, &main)?;
    let a = app.clone();
    let (mod_id, archive) = (mod_id.to_string(), main.clone());
    let result = tauri::async_runtime::spawn_blocking(move || {
        mods::convert_to_variants(
            &a.state::<AppPaths>(),
            &a.state::<Db>(),
            &a.state::<Running>(),
            &mod_id,
            &c,
            &archive,
        )
    })
    .await
    .map_err(Error::from)
    .and_then(|r| r);
    let _ = std::fs::remove_file(&main);
    for path in parts.values() {
        let _ = std::fs::remove_file(path);
    }
    drop(downloaded);
    result
}

/// The mods in the index, with what's installed already.
#[tauri::command]
#[specta::specta]
pub fn index_mods(index: State<'_, ModIndex>, db: State<'_, Db>) -> CommandResult<Vec<IndexMod>> {
    Ok(mod_index::list(&index, &db)?)
}

/// The series of the index, with the parts this app shows.
#[tauri::command]
#[specta::specta]
pub fn index_series(index: State<'_, ModIndex>) -> Vec<mod_index::IndexSeries> {
    index.series()
}

/// Downloads a mod from the index and installs it, or updates it when it's
/// installed already. Without `install_id` it goes on the best fitting game,
/// once a free episode for it has finished downloading; with none,
/// `without_game` lets it wait for one. `archive` is a copy of the download
/// the player has already, used instead of downloading it.
#[tauri::command]
#[specta::specta]
pub fn install_index_mod(
    app: AppHandle,
    index_id: String,
    install_id: Option<String>,
    without_game: bool,
    archive: Option<String>,
) -> Job {
    let a = app.clone();
    let id = index_id.clone();
    jobs::start(&app, JobKind::Mod, Some(index_id), |report| async move {
        let index = a.state::<ModIndex>();
        let entry = index
            .entry(&id)
            .ok_or_else(|| Error::NotFound(format!("{id} in the mod index")))?;
        // A mod played over another one needs that one first.
        let base = match &entry.extends {
            Some(base) if mods::find_by_index(&a.state::<Db>(), base)?.is_none() => Some(
                index
                    .entry(base)
                    .ok_or_else(|| Error::NotFound(format!("{base} in the mod index")))?,
            ),
            _ => None,
        };
        if let Some(base) = base {
            install_entry(&a, &report, base, None, install_id.clone(), without_game).await?;
        }
        install_entry(&a, &report, entry, archive, install_id, without_game).await
    })
}

/// How often an update waiting for its mod's game to end looks again.
const UPDATE_WAITS: std::time::Duration = std::time::Duration::from_secs(1);

/// Downloads (unless `own` is the player's copy) and installs one index
/// mod for [`install_index_mod`]. `own` may also be the player's own folder
/// or ZIP of the mod, known by its files: then they are installed as they
/// are, with the entry's recipe for that version.
pub(super) async fn install_entry(
    a: &AppHandle,
    report: &jobs::Reporter,
    entry: mod_index::IndexEntry,
    own: Option<String>,
    install_id: Option<String>,
    without_game: bool,
) -> Result<()> {
    let players = own
        .as_deref()
        .and_then(|p| mod_index::players_download(&entry, Path::new(p)));
    // Kept until installed: a download goes when it's dropped.
    let (file, _archive) = match (players, own) {
        (Some(_), Some(own)) => {
            report.progress(JobPhase::Installing, 1, 1);
            (PathBuf::from(own), None)
        }
        (_, own) => {
            let archive = download(a, report, &entry, own).await?;
            (archive.path.clone(), Some(archive))
        }
    };
    wait_for_free_game(a, &entry).await;

    let mut curated = Curated::new(&entry, players.unwrap_or(0));
    match (&players, &_archive) {
        // The player's own files are one variant's: they become variants
        // at the next index check, as an installed mod would.
        (Some(_), _) => curated = curated.without_variants(),
        (None, Some(archive)) => curated.part_files = archive.parts.clone(),
        (None, None) => {}
    }
    let existing = mods::find_by_index(&a.state::<Db>(), &curated.index_id)?;
    let claim = claim_when_idle(a, report, existing).await?;
    report.progress(JobPhase::Installing, 1, 1);
    let b = a.clone();
    let path = file.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let (paths, db) = (b.state::<AppPaths>(), b.state::<Db>());
        let _claim = claim;
        let install = match players {
            Some(_) => mods::install_players_files,
            None => mods::install_curated,
        };
        install(
            &paths,
            &db,
            &path,
            &curated,
            install_id.as_deref(),
            without_game,
        )
    })
    .await
    .map_err(Error::from)
    .and_then(|r| r);
    let m = result?;
    warn_if_damaged(a, &file, &m.name);
    // The player's files, the newest download's, get their variants as part
    // of the install, so the mod is ready once it's done.
    if players == Some(0) && !entry.variants.is_empty() {
        let progress = |r, t| report.progress(JobPhase::Downloading, r, t);
        match convert_mod(a, &m.id, &entry, &progress).await {
            Ok(_) => {}
            // It's installed; the next index check tries again.
            Err(e) => tracing::warn!("mod {} gets its variants later: {e}", m.id),
        }
    }
    Ok(())
}

/// The entry's newest download, or `own`, a copy of it the player has, and
/// the further archives its variants are installed from (§9.7).
async fn download(
    a: &AppHandle,
    report: &jobs::Reporter,
    entry: &mod_index::IndexEntry,
    own: Option<String>,
) -> Result<mod_index::Archive> {
    let cache = &a.state::<AppPaths>().cache;
    let progress = |r, t| report.progress(JobPhase::Downloading, r, t);
    let mut archive = mod_index::archive(cache, entry, own.map(PathBuf::from), &progress).await?;
    if !entry.variants.is_empty() {
        archive.parts =
            mod_index::parts(cache, entry, &std::collections::BTreeMap::new(), &progress).await?;
    }
    report.progress(JobPhase::Installing, archive.size, archive.size);
    Ok(archive)
}

/// Right after the setup wizard the entry's game may still be on its way.
async fn wait_for_free_game(a: &AppHandle, entry: &mod_index::IndexEntry) {
    while !entry.needs_no_game()
        && a.state::<Jobs>().is_running(JobKind::FreeGame, |v| {
            free_games::game_of(v) == Some(entry.game.as_str())
        })
    {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
}

/// An update must not swap files under a running game: it waits for the
/// game to end, or for BloogBase to finish changing the mod's files.
async fn claim_when_idle(
    a: &AppHandle,
    report: &jobs::Reporter,
    existing: Option<String>,
) -> Result<Claim> {
    loop {
        match a.state::<Running>().claim_all(existing.clone()) {
            Ok(claim) => return Ok(claim),
            Err(Error::AlreadyRunning | Error::ChangingFiles) => {
                report.progress(JobPhase::Waiting, 0, 0);
                tokio::time::sleep(UPDATE_WAITS).await;
            }
            Err(e) => return Err(e),
        }
    }
}
