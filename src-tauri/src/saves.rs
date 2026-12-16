//! The save manager (PLAN.md §11): a profile's saved games as DOS sees them,
//! with what each save says about itself.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::backups::{self, Contents, Reason};
use crate::catalog::{self, Engine, Game, glob_match};
use crate::covers;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::mod_index::SaveDir;
use crate::overlay_view::{self, Layer, OVERLAY_DELETED_FILE_PREFIX};
use crate::patchfile::{self, Target};
use crate::paths::AppPaths;
use crate::profiles::{self, Layers};

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SaveFile {
    /// File name in the drive root, spelled as on disk.
    pub file: String,
    /// The slot as the game numbers it.
    pub slot: Option<u32>,
    /// Unix epoch seconds.
    pub modified_at: Option<u32>,
    pub size: u32,
    /// `None` if the file couldn't be read as a save of this game.
    pub details: Option<keen_saves::SaveInfo>,
    /// Earlier versions of it kept in backups (§11.1); 0 for a save in a backup.
    pub versions: u32,
}

/// Whether `name`, a path from the drive root, is a save: in the root or
/// in one of the folders the game keeps them in ([`Game::save_dirs`]).
pub fn is_save(game: &Game, name: &str) -> bool {
    game.in_save_dir(name)
        .is_some_and(|name| game.saves.iter().any(|p| glob_match(p, name)))
}

/// The saves of `game` in `state`, by path from the drive root, with when
/// each last changed: in the root and in the folders the game keeps its
/// saves in, under the names a mod may have given them.
pub fn written_in(game: &Game, state: &Path) -> HashMap<String, SystemTime> {
    let mut out = HashMap::new();
    let dirs = std::iter::once("").chain(game.save_dirs.iter().map(String::as_str));
    for dir in dirs {
        let Ok(entries) = fs::read_dir(state.join(dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let path = if dir.is_empty() {
                name
            } else {
                format!("{dir}/{name}")
            };
            if !is_save(game, &path) {
                continue;
            }
            if let Some(at) = entry.metadata().ok().and_then(|m| m.modified().ok()) {
                out.insert(path, at);
            }
        }
    }
    out
}

/// The slot number the game shows for a save file name: Keen 1-3 count from
/// the digit in the name, the others number slots from 1 for file 0. Each
/// folder numbers its own.
pub(crate) fn slot(game: &Game, name: &str) -> Option<u32> {
    let name = name.rsplit('/').next().unwrap_or(name);
    let pattern = game.saves.iter().find(|p| glob_match(p, name))?;
    let at = pattern.find('?')?;
    let digit = name
        .as_bytes()
        .get(at)
        .and_then(|b| (*b as char).to_digit(10))?;
    Some(match game.engine {
        Engine::Vorticons => digit,
        Engine::Galaxy | Engine::Dreams => digit + 1,
    })
}

/// Describes one save from its bytes.
pub fn describe(game: &Game, file: &str, data: &[u8], modified_at: Option<u32>) -> SaveFile {
    let details =
        keen_saves::Episode::from_game_id(&game.id).and_then(|ep| {
            match keen_saves::parse(ep, data) {
                Ok(info) => Some(info),
                Err(e) => {
                    tracing::debug!("{file} isn't a readable {} save: {e}", game.id);
                    None
                }
            }
        });
    SaveFile {
        file: file.to_string(),
        slot: slot(game, file),
        modified_at,
        size: data.len() as u32,
        details,
        versions: 0,
    }
}

pub(crate) fn game_of(game_id: &str) -> Result<&'static Game> {
    catalog::game(game_id).ok_or_else(|| Error::NotFound(format!("game {game_id}")))
}

/// The game as a profile plays it. A mod's patch may write other names over
/// the ones the executable opens its saves and state files under: Keen Q
/// saves as `SAVED1.CKQ`, Norp the Yorp 2 keeps its settings in
/// `SETTINGS.NY2`. The catalog's patterns then follow.
pub(crate) fn profile_game(game_id: &str, layers: &Layers) -> Result<&'static Game> {
    let game = game_of(game_id)?;
    let Some(m) = &layers.mod_layer else {
        return Ok(game);
    };
    // A mod waiting for its game has no executable to read.
    let Ok(files) = covers::Files::new(&layers.sources()) else {
        return Ok(with_dirs(game, &m.save_dirs));
    };
    // Reading the executable takes unpacking it, so the answer is kept for
    // as long as the files stay the same, also over restarts.
    let key = files.fingerprint(Some(&m.recipe));
    let mut known = known_lock();
    if let Some(names) = known.names.get(&key) {
        let names = names.clone();
        let played = known.game(&key, game, names);
        drop(known);
        return Ok(with_dirs(played, &m.save_dirs));
    }
    drop(known);
    let texts = covers::patch_texts(game, &m.recipe, &files);
    let renamed = covers::renamer(game, &files, &texts);
    // Names written whole, by any of the patch files a launcher names: The
    // Prisoner's Dilemma writes `SAVEGAMx.RU6` over the game's for Rick.
    let written = patchfile::targets(game, &m.recipe, &patchfile::Files(&layers.sources()))
        .into_iter()
        .filter_map(|t| match t {
            Target::Patch(path) => fs::read(path).ok(),
            Target::Exe(_) => None,
        })
        .flat_map(|text| covers::texts_written(game, &String::from_utf8_lossy(&text)))
        .map(|(_, text)| text.to_ascii_uppercase().into_bytes());
    let mut images = own_programs(&m.files);
    images.extend(written);
    let rename = |patterns: &[String]| {
        let mut out = rename_patterns(patterns, &renamed);
        for p in images.iter().flat_map(|i| other_extensions(i, patterns)) {
            if !out.contains(&p) {
                out.push(p);
            }
        }
        out
    };
    let mut saves = rename(&game.saves);
    for p in images.iter().flat_map(|i| pieced_save_names(i)) {
        if !saves.contains(&p) {
            saves.push(p);
        }
    }
    let names = SaveNames {
        game_id: game_id.to_string(),
        saves,
        state_files: rename(&game.state_files),
    };
    if names.saves != game.saves || names.state_files != game.state_files {
        tracing::info!(
            "{game_id} mod saves as {:?}, state {:?}",
            names.saves,
            names.state_files
        );
    }
    let mut known = known_lock();
    known.names.insert(key.clone(), names.clone());
    known.dirty = true;
    let played = known.game(&key, game, names);
    if known.batch == 0 {
        known.store();
    }
    Ok(with_dirs(played, &m.save_dirs))
}

/// `game` keeping saves and state files in the folders `dirs` too, as a
/// mod's index entry says (`saveDirs`).
fn with_dirs(game: &'static Game, dirs: &[SaveDir]) -> &'static Game {
    if dirs.is_empty() {
        return game;
    }
    type Key = (usize, Vec<String>, Option<String>);
    static GAMES: OnceLock<Mutex<HashMap<Key, &'static Game>>> = OnceLock::new();
    let names: Vec<String> = dirs.iter().map(|d| d.dir.clone()).collect();
    let old_root = dirs.iter().find(|d| d.old_root).map(|d| d.dir.clone());
    let key = (game as *const Game as usize, names, old_root);
    let mut games = GAMES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    games.entry(key.clone()).or_insert_with(|| {
        // One per mod and change of its entry while BloogBase runs.
        Box::leak(Box::new(Game {
            save_dirs: key.1,
            old_root: key.2,
            ..game.clone()
        }))
    })
}

/// The save and state file patterns `profile_game` found for one mod's
/// files, as kept in the cache.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveNames {
    game_id: String,
    saves: Vec<String>,
    state_files: Vec<String>,
}

/// Raise when `profile_game` finds names differently, so a start doesn't
/// keep what the old code found.
const NAMES_VERSION: u32 = 3;

#[derive(Serialize, Deserialize)]
struct StoredNames {
    version: u32,
    names: HashMap<String, SaveNames>,
}

#[derive(Default)]
struct Known {
    /// `cache/save-names.json`, once the data folder is known.
    file: Option<PathBuf>,
    /// By the fingerprint of a mod's files.
    names: HashMap<String, SaveNames>,
    games: HashMap<String, &'static Game>,
    dirty: bool,
    /// How many `for_all_profiles` run: they store once at the end, and only
    /// what they looked up.
    batch: u32,
    used: HashSet<String>,
}

impl Known {
    fn game(&mut self, key: &str, game: &'static Game, names: SaveNames) -> &'static Game {
        if self.batch > 0 {
            self.used.insert(key.to_string());
        }
        if let Some(g) = self.games.get(key) {
            return g;
        }
        let played = if names.saves == game.saves && names.state_files == game.state_files {
            game
        } else {
            // One per mod and change of its files while BloogBase runs.
            Box::leak(Box::new(Game {
                saves: names.saves,
                state_files: names.state_files,
                ..game.clone()
            }))
        };
        self.games.insert(key.to_string(), played);
        played
    }

    fn store(&mut self) {
        let Some(file) = &self.file else { return };
        if !self.dirty {
            return;
        }
        if let Err(e) = store_names(file, &self.names) {
            tracing::warn!("could not keep the save names in {}: {e}", file.display());
        }
        self.dirty = false;
    }
}

fn known_lock() -> std::sync::MutexGuard<'static, Known> {
    static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
    KNOWN
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Keeps what `profile_game` finds in the data folder's cache from now on,
/// and takes what an earlier start found there.
pub fn keep_names_in(cache: &Path) {
    let file = cache.join("save-names.json");
    let mut known = known_lock();
    for (key, names) in load_names(&file) {
        known.names.entry(key).or_insert(names);
    }
    known.file = Some(file);
}

/// Runs `f`, which looks up every profile, and stores what it found once
/// at the end, forgetting mods whose files are gone or changed.
pub(crate) fn for_all_profiles<T>(f: impl FnOnce() -> T) -> T {
    {
        let mut known = known_lock();
        if known.batch == 0 {
            known.used.clear();
        }
        known.batch += 1;
    }
    let out = f();
    let mut known = known_lock();
    known.batch -= 1;
    if known.batch > 0 {
        return out;
    }
    let used = std::mem::take(&mut known.used);
    let before = known.names.len();
    known.names.retain(|key, _| used.contains(key));
    known.dirty |= known.names.len() != before;
    known.store();
    out
}

fn load_names(file: &Path) -> HashMap<String, SaveNames> {
    fs::read(file)
        .ok()
        .and_then(|data| serde_json::from_slice::<StoredNames>(&data).ok())
        .filter(|s| s.version == NAMES_VERSION)
        .map(|s| s.names)
        .unwrap_or_default()
}

fn store_names(file: &Path, names: &HashMap<String, SaveNames>) -> Result<()> {
    let stored = StoredNames {
        version: NAMES_VERSION,
        names: names.clone(),
    };
    let json = serde_json::to_vec(&stored).expect("save names serialize");
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("tmp");
    fs::write(&tmp, json)?;
    crate::fs_retry::rename(&tmp, file)?;
    Ok(())
}

/// The load images of the programs in a mod's own root, in capitals: a
/// source mod's executables open their files under names of their own.
fn own_programs(dir: &Path) -> Vec<Vec<u8>> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
        .collect();
    paths.sort();
    paths
        .iter()
        .filter_map(|p| fs::read(p).ok())
        .map(|exe| {
            let mut image = keen_graphics::load_image(&exe).unwrap_or(exe);
            image.make_ascii_uppercase();
            image
        })
        .collect()
}

/// `patterns` with another extension, where a program names them so: Foray
/// in the Forest's FITF-X.EXE saves as `SAVEGAMx.CKS` and keeps its settings
/// in `CONFIG.CKS`, its FITF-C.EXE uses `.CKC`. The `?` matches any one
/// character, as the game puts the slot there. `image` is in capitals.
fn other_extensions(image: &[u8], patterns: &[String]) -> Vec<String> {
    let in_name = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut out = Vec::new();
    for pattern in patterns {
        let Some((name, ext)) = pattern.rsplit_once('.') else {
            continue;
        };
        let (stem, rest) = name.split_at(name.find('?').unwrap_or(name.len()));
        if stem.is_empty() {
            continue;
        }
        let stem = stem.to_ascii_uppercase();
        let len = stem.len() + rest.len() + 4;
        // Only where the stem is: scanning every byte took seconds in debug
        // builds for a few hundred mods.
        for at in memchr::memmem::find_iter(image, stem.as_bytes()) {
            let Some(found) = image.get(at..at + len) else {
                break;
            };
            let new_ext = &found[len - 3..];
            if found[stem.len()..len - 4].iter().all(|&b| in_name(b))
                && found[len - 4] == b'.'
                && new_ext.iter().all(|&b| in_name(b))
                && !image.get(at + len).is_some_and(|&b| in_name(b))
                && !(at > 0 && in_name(image[at - 1]))
                && !new_ext.eq_ignore_ascii_case(ext.as_bytes())
            {
                let new = format!("{stem}{rest}.{}", String::from_utf8_lossy(new_ext));
                if !out.contains(&new) {
                    out.push(new);
                }
            }
        }
    }
    out
}

/// Save names a program puts together from a stem, the slot digit and an
/// extension, as id's `USL_GiveSaveName` does in Keen Dreams with `"SAVEGM"`
/// and `"."EXTENSION`: the two strings sit next to each other in its data,
/// `\0SAVEGM\0.KDR\0`. Keen Dreams Gold Edition saves as `KDGOLD0.SAV`.
/// The C library's `PATH` and `.COM` look alike; programs aren't saves.
/// `image` is in capitals.
fn pieced_save_names(image: &[u8]) -> Vec<String> {
    let in_name = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
    let mut out = Vec::new();
    for at in memchr::memmem::find_iter(image, b"\0.") {
        let Some(ext) = image.get(at + 2..at + 5) else {
            break;
        };
        if !ext.iter().all(in_name)
            || image.get(at + 5) != Some(&0)
            || [b"COM", b"EXE", b"BAT"].iter().any(|e| ext == *e)
        {
            continue;
        }
        let start = image[..at]
            .iter()
            .rposition(|b| !in_name(b))
            .map_or(0, |i| i + 1);
        if !(1..=7).contains(&(at - start)) || start == 0 || image[start - 1] != 0 {
            continue;
        }
        let stem = String::from_utf8_lossy(&image[start..at]);
        let name = format!("{stem}?.{}", String::from_utf8_lossy(ext));
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Each pattern under its new name, once: Version 1.21 Revision 2 names
/// `KDREAMS.CFG` like the `CONFIG.KDR` of later releases.
fn rename_patterns(patterns: &[String], renamed: impl Fn(&str) -> String) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(patterns.len());
    for p in patterns {
        let new = rename_pattern(p, &renamed);
        if !out.contains(&new) {
            out.push(new);
        }
    }
    out
}

/// `SAVED?.CK2` under the names `renamed` gives its parts: the whole name
/// (Keen Dreams' `CONFIG.KDR`), else the stem before the `?` and the
/// extension, each written over the executable on its own. Only what can be
/// a DOS name counts; a patch may start a sentence where a name was.
fn rename_pattern(pattern: &str, renamed: impl Fn(&str) -> String) -> String {
    let dos = |s: &str, max: usize| {
        !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    let part = |s: &str, max: usize| {
        let new = renamed(s).trim_end().to_ascii_uppercase();
        if dos(&new, max) { new } else { s.to_string() }
    };
    let Some((name, ext)) = pattern.rsplit_once('.') else {
        return pattern.to_string();
    };
    let whole = renamed(pattern);
    if whole != pattern
        && let Some((n, e)) = whole.trim_end().rsplit_once('.')
        && dos(n, 8)
        && dos(e, 3)
    {
        return whole.trim_end().to_ascii_uppercase();
    }
    let (stem, rest) = name.split_at(name.find('?').unwrap_or(name.len()));
    if stem.is_empty() {
        return pattern.to_string();
    }
    format!("{}{rest}.{}", part(stem, 8 - rest.len()), part(ext, 3))
}

/// Where a file seen through the overlay actually lives.
pub(crate) fn host_path(layers: &Layers, entry: &overlay_view::Entry) -> std::path::PathBuf {
    match entry.layer {
        Layer::Upper => layers.upper.join(&entry.path),
        Layer::Lower => layers.view_lower().join(&entry.path),
    }
}

/// A profile's saves, by slot.
pub fn list(db: &Db, profile_id: &str) -> Result<Vec<SaveFile>> {
    let (profile, layers) = profiles::get(db, profile_id)?;
    let game = profile_game(&profile.game_id, &layers)?;
    let mut out = Vec::new();
    for entry in overlay_view::list(layers.view_lower(), &layers.upper)? {
        if !is_save(game, &entry.path) {
            continue;
        }
        let path = host_path(&layers, &entry);
        let data = fs::read(&path)?;
        let mut save = describe(game, &entry.path, &data, modified(&path));
        save.versions = backups::version_count(db, profile_id, &entry.path, &data)?;
        out.push(save);
    }
    out.sort_by(|a, b| (a.slot, &a.file).cmp(&(b.slot, &b.file)));
    Ok(out)
}

pub(crate) fn modified(path: &Path) -> Option<u32> {
    let time = fs::metadata(path).ok()?.modified().ok()?;
    let secs = time.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    u32::try_from(secs).ok()
}

/// Deletes a save after backing it up. A save that comes with a mod is
/// hidden with a deletion marker, like DOSBox does it. Returns the backup
/// that holds it, to undo the deletion from.
pub fn delete(paths: &AppPaths, db: &Db, profile_id: &str, file: &str) -> Result<u32> {
    let (profile, layers) = profiles::get(db, profile_id)?;
    let game = profile_game(&profile.game_id, &layers)?;
    let entries = overlay_view::list(layers.view_lower(), &layers.upper)?;
    let Some(entry) = entries
        .iter()
        .find(|e| e.path == file && is_save(game, &e.path))
    else {
        return Err(Error::NotFound(format!("save {file}")));
    };
    let made = backups::create(
        paths,
        db,
        profile_id,
        Contents::Files(std::slice::from_ref(&entry.path)),
        Reason::BeforeDelete,
    )?;
    // Skipped because the newest backup holds exactly this save already.
    let backup = match made {
        Some(b) => b.id,
        None => backups::list(db, profile_id)?
            .first()
            .map(|b| b.id)
            .ok_or_else(|| Error::NotFound(format!("backup of {file}")))?,
    };
    let upper = layers.upper.join(&entry.path);
    if upper.exists() {
        fs::remove_file(&upper)?;
    }
    // Is a file of that name left below, now showing through?
    let below = overlay_view::list(layers.view_lower(), &layers.upper)?
        .into_iter()
        .find(|e| e.path.eq_ignore_ascii_case(&entry.path));
    if let Some(lower) = below {
        // The marker goes next to the file, in its folder.
        let (dir, name) = lower.path.rsplit_once('/').unwrap_or(("", &lower.path));
        let dir = layers.upper.join(dir);
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join(format!(
                "{OVERLAY_DELETED_FILE_PREFIX}{}",
                name.to_ascii_uppercase()
            )),
            b"empty",
        )?;
    }
    tracing::info!("deleted save {file} of {profile_id}");
    Ok(backup)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::library;
    use crate::source::testutil::*;

    pub fn setup() -> (tempfile::TempDir, AppPaths, Db) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(tmp.path().join("data"));
        paths.ensure().unwrap();
        let db = Db::open_in_memory().unwrap();
        let src = tmp.path().join("k4");
        write_folder(&src, KEEN4);
        library::import(&paths, &db, &src).unwrap();
        (tmp, paths, db)
    }

    /// A Keen 4 save with the given name, as the game writes its header.
    pub fn keen4_save(name: &str) -> Vec<u8> {
        let mut data = vec![0u8; 0x100];
        data[..4].copy_from_slice(b"CK4\0");
        data[8..8 + name.len()].copy_from_slice(name.as_bytes());
        data[0x60..0x64].copy_from_slice(&500i32.to_le_bytes());
        data
    }

    pub fn state(paths: &AppPaths) -> std::path::PathBuf {
        paths.profiles.join("keen4-1/state")
    }

    #[test]
    fn lists_saves_by_slot_with_details() {
        let (_tmp, paths, db) = setup();
        // KEEN4 fixture brings SAVEGAM0.CK4 along, moved into state/ on import.
        fs::write(state(&paths).join("SAVEGAM0.CK4"), keen4_save("first")).unwrap();
        fs::write(state(&paths).join("savegam3.ck4"), keen4_save("fourth")).unwrap();
        fs::write(state(&paths).join("SAVEGAM5.CK4"), b"garbage").unwrap();
        fs::write(state(&paths).join("CONFIG.CK4"), b"c").unwrap();

        let saves = list(&db, "keen4-1").unwrap();
        let got: Vec<(&str, Option<u32>, Option<&str>)> = saves
            .iter()
            .map(|s| {
                (
                    s.file.as_str(),
                    s.slot,
                    s.details.as_ref().and_then(|d| d.name.as_deref()),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("SAVEGAM0.CK4", Some(1), Some("first")),
                ("savegam3.ck4", Some(4), Some("fourth")),
                ("SAVEGAM5.CK4", Some(6), None),
            ]
        );
        assert_eq!(saves[0].details.as_ref().unwrap().score, Some(500));
        assert!(saves[0].modified_at.is_some());
    }

    #[test]
    fn vorticons_slots_use_the_digit() {
        let k1 = catalog::game("keen1").unwrap();
        assert_eq!(slot(k1, "SAVED3.CK1"), Some(3));
        let kd = catalog::game("kdreams").unwrap();
        assert_eq!(slot(kd, "SAVEGM0.KDR"), Some(1));
        assert_eq!(slot(kd, "SAVEGAMx.KDR"), None);
    }

    #[test]
    fn delete_backs_up_and_hides_lower_saves() {
        let (_tmp, paths, db) = setup();
        let st = state(&paths);
        fs::write(st.join("SAVEGAM1.CK4"), keen4_save("mine")).unwrap();
        let id = delete(&paths, &db, "keen4-1", "SAVEGAM1.CK4").unwrap();
        assert!(!st.join("SAVEGAM1.CK4").exists());
        assert!(
            !fs::read_dir(&st)
                .unwrap()
                .any(|e| overlay_view::is_marker(&e.unwrap().file_name().to_string_lossy()))
        );
        let b = backups::list(&db, "keen4-1").unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].files, ["SAVEGAM1.CK4"]);
        assert_eq!(b[0].reason, Some(Reason::BeforeDelete));
        assert_eq!(b[0].id, id);

        // Just backed up by hand: that backup is the one to undo from.
        fs::write(st.join("SAVEGAM3.CK4"), keen4_save("kept")).unwrap();
        let own = backups::create(
            &paths,
            &db,
            "keen4-1",
            Contents::Files(&["SAVEGAM3.CK4".into()]),
            backups::Origin::User(None),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            delete(&paths, &db, "keen4-1", "SAVEGAM3.CK4").unwrap(),
            own.id
        );
        assert_eq!(backups::list(&db, "keen4-1").unwrap().len(), 2);

        // A save in the lower layer only gets a marker.
        let lower = paths.library.join("keen4-1/base");
        fs::write(lower.join("SAVEGAM2.CK4"), keen4_save("base")).unwrap();
        delete(&paths, &db, "keen4-1", "SAVEGAM2.CK4").unwrap();
        assert!(lower.join("SAVEGAM2.CK4").exists());
        assert!(st.join("DBOVERLAY_DEL_SAVEGAM2.CK4").exists());
        assert!(
            list(&db, "keen4-1")
                .unwrap()
                .iter()
                .all(|s| s.file != "SAVEGAM2.CK4")
        );

        assert!(matches!(
            delete(&paths, &db, "keen4-1", "CONFIG.CK4"),
            Err(Error::NotFound(_))
        ));
        assert!(matches!(
            delete(&paths, &db, "keen4-1", "../x"),
            Err(Error::NotFound(_))
        ));
    }

    #[test]
    fn patterns_follow_names_written_over_the_executable() {
        let names = |pairs: &'static [(&'static str, &'static str)]| {
            move |s: &str| {
                pairs
                    .iter()
                    .find(|(from, _)| *from == s)
                    .map_or(s.to_string(), |(_, to)| to.to_string())
            }
        };
        // Stem and extension each on their own, as Norp the Yorp 2.
        let norp = names(&[("SAVED", "NSAVE"), ("CK2", "NY2"), ("CTLPANEL", "SETTINGS")]);
        assert_eq!(rename_pattern("SAVED?.CK2", norp), "NSAVE?.NY2");
        assert_eq!(rename_pattern("CTLPANEL.CK2", norp), "SETTINGS.NY2");
        // The whole name, as Another Helping of Veggies.
        let veggies = names(&[("KDREAMS.CFG", "CONFIG.KD2")]);
        assert_eq!(rename_pattern("KDREAMS.CFG", veggies), "CONFIG.KD2");
        // A new name another pattern already has counts once.
        let revision_2 = names(&[("KDREAMS.CFG", "CONFIG.KDR")]);
        let state = ["CONFIG.KDR".to_string(), "KDREAMS.CFG".to_string()];
        assert_eq!(rename_patterns(&state, revision_2), ["CONFIG.KDR"]);
        // Text that can't be a name leaves it.
        let text = names(&[("SAVED", "Saved games"), ("CK2", "CKQ ")]);
        assert_eq!(rename_pattern("SAVED?.CK2", text), "SAVED?.CKQ");
    }

    #[test]
    fn found_save_names_are_kept_for_the_next_start() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("cache/save-names.json");
        let names = HashMap::from([(
            "abc".to_string(),
            SaveNames {
                game_id: "keen2".into(),
                saves: vec!["SAVED?.CKQ".into()],
                state_files: vec!["CTLPANEL.CKQ".into()],
            },
        )]);
        store_names(&file, &names).unwrap();
        assert_eq!(load_names(&file), names);

        // What older code found is found again.
        let old = std::fs::read_to_string(&file)
            .unwrap()
            .replace(&format!("\"version\":{NAMES_VERSION}"), "\"version\":0");
        std::fs::write(&file, old).unwrap();
        assert!(load_names(&file).is_empty());
        std::fs::write(&file, "not json").unwrap();
        assert!(load_names(&file).is_empty());
    }

    #[test]
    fn a_mod_that_keeps_the_games_names_plays_as_the_game() {
        let game = game_of("keen2").unwrap();
        let mut known = Known::default();
        let same = SaveNames {
            game_id: "keen2".into(),
            saves: game.saves.clone(),
            state_files: game.state_files.clone(),
        };
        assert!(std::ptr::eq(known.game("a", game, same), game));
        let other = SaveNames {
            game_id: "keen2".into(),
            saves: vec!["SAVED?.CKQ".into()],
            state_files: game.state_files.clone(),
        };
        let played = known.game("b", game, other);
        assert_eq!(played.saves, ["SAVED?.CKQ"]);
        assert!(std::ptr::eq(
            known.game(
                "b",
                game,
                SaveNames {
                    game_id: "keen2".into(),
                    saves: vec![],
                    state_files: vec![]
                }
            ),
            played
        ));
    }

    #[test]
    fn a_source_mods_programs_name_their_saves() {
        // As Foray in the Forest: two builds with extensions of their own.
        let saves = ["SAVEGAM?.CK4".to_string()];
        let state = ["CONFIG.CK4".to_string()];
        let x = b"CHKPOINT.CKS\0EGAHEAD.CKS\0SAVEGAMx.CKS\0CONFIG.CKS\0";
        assert_eq!(other_extensions(x, &saves), ["SAVEGAM?.CKS"]);
        assert_eq!(other_extensions(x, &state), ["CONFIG.CKS"]);
        // The game's own names, and longer names, don't count.
        let k4 = b"SAVEGAMx.CK4\0MYCONFIG.CKS\0CONFIG.CKSX\0SAVEGAM.CKS\0";
        assert!(other_extensions(k4, &saves).is_empty());
        assert!(other_extensions(k4, &state).is_empty());

        use crate::recipe::Recipe;
        let tmp = tempfile::tempdir().unwrap();
        let files = tmp.path().join("mod");
        let exe = |image: &[u8]| [b"MZ".as_slice(), &[0; 6], &[2, 0], &[0; 0x16], image].concat();
        write_folder(
            &files,
            &[
                ("FITF.EXE", &exe(b"FITF-X.EXE\0FITF-C.EXE\0")),
                ("FITF-X.EXE", &exe(x)),
                ("FITF-C.EXE", &exe(b"SAVEGAMx.CKC\0CONFIG.CKS\0")),
            ],
        );
        let layers = Layers {
            lower: None,
            upper: tmp.path().join("state"),
            mod_layer: Some(profiles::ModLayer {
                save_dirs: Vec::new(),
                files: files.clone(),
                base: None,
                recipe: Recipe::Program {
                    program: "FITF.EXE".into(),
                    args: Vec::new(),
                },
            }),
        };
        let game = profile_game("keen4", &layers).unwrap();
        assert_eq!(game.saves, ["SAVEGAM?.CK4", "SAVEGAM?.CKC", "SAVEGAM?.CKS"]);
        assert_eq!(game.state_files, ["CONFIG.CK4", "CONFIG.CKS"]);
        assert_eq!(slot(game, "SAVEGAM0.CKC"), Some(1));

        // Its saves are read with its own layout.
        let real = include_bytes!("../keen-saves/tests/fixtures/SAVEGAM0.CKS");
        let d = describe(game, "SAVEGAM0.CKS", real, None).details.unwrap();
        assert_eq!(d.name.as_deref(), Some("test"));
        assert_eq!(
            (d.lives, d.difficulty),
            (Some(3), Some(keen_saves::Difficulty::Expert))
        );
    }

    #[test]
    fn a_source_mods_programs_piece_their_save_names_together() {
        let kdg = b"BOOT...\n\0KDGOLD\0.SAV\0KDGOLD.CFG\0KDG\0";
        assert_eq!(pieced_save_names(kdg), ["KDGOLD?.SAV"]);
        assert_eq!(pieced_save_names(b"x\0SAVEGM\0.KDR\0"), ["SAVEGM?.KDR"]);
        // Programs, stems too long or not a string of their own don't count.
        let not = b"\0PATH\0.COM\0.EXE\0\0SAVEGAME\0.SAV\0A.B\0.SAV\0X\0.SAVE\0";
        assert!(pieced_save_names(not).is_empty());

        use crate::recipe::Recipe;
        let tmp = tempfile::tempdir().unwrap();
        let files = tmp.path().join("mod");
        let exe = [b"MZ".as_slice(), &[0; 6], &[2, 0], &[0; 0x16], kdg].concat();
        write_folder(&files, &[("KDGOLD.EXE", &exe)]);
        let layers = Layers {
            lower: None,
            upper: tmp.path().join("state"),
            mod_layer: Some(profiles::ModLayer {
                save_dirs: Vec::new(),
                files,
                base: None,
                recipe: Recipe::Program {
                    program: "KDGOLD.EXE".into(),
                    args: Vec::new(),
                },
            }),
        };
        let game = profile_game("keen4", &layers).unwrap();
        assert_eq!(game.saves, ["SAVEGAM?.CK4", "KDGOLD?.SAV"]);
        assert_eq!(slot(game, "KDGOLD0.SAV"), Some(1));
    }

    #[test]
    fn a_mods_patch_renames_its_saves() {
        use crate::recipe::Recipe;
        let tmp = tempfile::tempdir().unwrap();
        let (base, files) = (tmp.path().join("base"), tmp.path().join("mod"));
        // A header of two paragraphs; the load image starts after it.
        let image = b"SAVED\0CTLPANEL\0CK2\0";
        let exe = [b"MZ".as_slice(), &[0; 6], &[2, 0], &[0; 0x16], image].concat();
        write_folder(&base, &[("KEEN2.EXE", &exe)]);
        write_folder(
            &files,
            &[(
                "Q.PAT",
                b"%ext ck2\n%patch $F \"CKQ\"\n%patch $0 \"NSAVE\"\n%end\n",
            )],
        );
        let layers = |patch: &str| Layers {
            lower: Some(base.clone()),
            upper: tmp.path().join("state"),
            mod_layer: Some(profiles::ModLayer {
                save_dirs: Vec::new(),
                files: files.clone(),
                base: None,
                recipe: Recipe::Patch {
                    patcher: "CK2PATCH.EXE".into(),
                    patch: patch.into(),
                    args: Vec::new(),
                },
            }),
        };
        let game = profile_game("keen2", &layers("Q.PAT")).unwrap();
        assert_eq!(game.saves, ["NSAVE?.CKQ"]);
        assert_eq!(game.state_files, ["CTLPANEL.CKQ", "SCORES.CKQ"]);
        assert!(is_save(game, "nsave1.ckq") && !is_save(game, "SAVED1.CK2"));
        // Without the patch, the catalog's.
        let plain = profile_game("keen2", &layers("NONE.PAT")).unwrap();
        assert_eq!(plain.saves, ["SAVED?.CK2"]);
    }

    #[test]
    fn each_patch_file_a_launcher_names_may_rename_the_saves() {
        use crate::recipe::Recipe;
        // The Prisoner's Dilemma: Keen saves as the game does, Rick apart.
        let tmp = tempfile::tempdir().unwrap();
        let files = tmp.path().join("mod");
        write_folder(
            &files,
            &[
                ("MENU.EXE", b"patch1.ck6\0patch3.ck6\0patch2.ck6\0"),
                ("patch1.ck6", b"%ext ck6\n%patch $10 \"Keen saved.\"\n"),
                (
                    "patch2.ck6",
                    b"%ext ck6\n%patch $34CF4 \"SAVEGAMx.RU6\" $00\n",
                ),
                ("patch3.ck6", b"%end\n"),
            ],
        );
        let layers = Layers {
            lower: None,
            upper: tmp.path().join("state"),
            mod_layer: Some(profiles::ModLayer {
                save_dirs: Vec::new(),
                files,
                base: None,
                recipe: Recipe::Program {
                    program: "MENU.EXE".into(),
                    args: Vec::new(),
                },
            }),
        };
        let game = profile_game("keen6", &layers).unwrap();
        assert_eq!(game.saves, ["SAVEGAM?.CK6", "SAVEGAM?.RU6"]);
        assert_eq!(game.state_files, ["CONFIG.CK6"]);
        assert_eq!(slot(game, "SAVEGAM5.RU6"), Some(6));
    }
}
