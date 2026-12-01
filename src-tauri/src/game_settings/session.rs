//! A session with global settings: they go into the game's settings file
//! before it, and come out again after it.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::ActionKeys;
use super::format::{self, Edit, Format};
use super::template;
use crate::catalog::Game;
use crate::db::Db;
use crate::error::Result;
use crate::firing;
use crate::overlay_view::{self, Layer};
use crate::paths::AppPaths;
use crate::profiles;
use crate::recipe::Recipe;
use crate::saves;

/// What a session changed in one settings file, kept beside it so a crash
/// can't lose the player's values.
#[derive(Debug, Serialize, Deserialize)]
struct Pending {
    /// As it's spelled in `state/`, with its folder if it's in one.
    file: String,
    origin: Origin,
    fields: Vec<Field>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Origin {
    /// In `state/` before the session.
    State,
    /// Only below it, in the game's or the mod's files.
    Lower,
    /// Nowhere: made for this session.
    Created,
}

#[derive(Debug, Serialize, Deserialize)]
struct Field {
    offset: usize,
    wide: bool,
    original: u16,
    written: u16,
}

/// Writes the global settings into the profile's settings file. Does nothing
/// if none are set, or the file is in a format we don't know.
pub fn apply(paths: &AppPaths, db: &Db, profile_id: &str) -> Result<()> {
    // The merge before this start failed: the file still holds the last
    // session's values, and the record is all that knows the player's.
    if sidecar(paths, profile_id).exists() {
        tracing::warn!("global settings: {profile_id} still has a session to merge, not applying");
        return Ok(());
    }
    let settings = super::get(db)?;
    if settings == super::GameSettings::default() {
        return Ok(());
    }
    let (profile, layers) = profiles::get(db, profile_id)?;
    let game = saves::profile_game(&profile.game_id, &layers)?;
    let Some(name) = game.state_files.first() else {
        return Ok(());
    };
    let names = settings_names(
        &profile.game_id,
        profile.version_id.as_deref(),
        &game.state_files,
    );
    // Each folder the game keeps its settings in has a file of its own.
    let mut changed: Vec<(Pending, Vec<u8>)> = Vec::new();
    for dir in settings_dirs(game) {
        let (file, origin, mut data) = match find_file(&layers, dir, &names)? {
            Some((entry, source)) => {
                let origin = match entry.layer {
                    Layer::Upper => Origin::State,
                    Layer::Lower => Origin::Lower,
                };
                let data = fs::read(source)?;
                (entry.path, origin, data)
            }
            // A folder's file comes once the game wrote one: there's no
            // telling which program it runs there.
            None if !dir.is_empty() => continue,
            None => {
                let Some(data) = new_file(&profile, &layers, game) else {
                    tracing::info!("global settings: no {name} yet for {profile_id}, first start");
                    continue;
                };
                (name.clone(), Origin::Created, data)
            }
        };
        let Some(file_format) = format::recognize(&profile.game_id, &data) else {
            tracing::info!("global settings: leaving {file} of {profile_id} alone, unknown format");
            continue;
        };
        let edits = format::edits(file_format, &settings, &data);
        if edits.is_empty() {
            continue;
        }
        let fields = fields(&data, &edits);
        for edit in &edits {
            format::write(&mut data, edit);
        }
        changed.push((
            Pending {
                file,
                origin,
                fields,
            },
            data,
        ));
    }
    if changed.is_empty() {
        return Ok(());
    }
    let (pending, data): (Vec<Pending>, Vec<Vec<u8>>) = changed.into_iter().unzip();
    let record = sidecar(paths, profile_id);
    write_pending(&record, &pending)?;
    for (written, (p, data)) in pending.iter().zip(&data).enumerate() {
        let result = (|| {
            // A folder's file from below goes into a folder of `state/`.
            if let Some(dir) = layers.upper.join(&p.file).parent() {
                fs::create_dir_all(dir)?;
            }
            if p.origin == Origin::Created {
                // A file deleted in the game stays hidden from below by a marker.
                overlay_view::prepare_write(&layers.upper, &p.file)?;
            }
            write_whole(&record, &layers.upper.join(&p.file), data)
        })();
        if let Err(e) = result {
            // Only the files written so far need their values back.
            match written {
                0 => {
                    let _ = fs::remove_file(&record);
                }
                n => {
                    let _ = write_pending(&record, &pending[..n]);
                }
            }
            return Err(e);
        }
    }
    Ok(())
}

/// The folders the game keeps a settings file in, from the drive root:
/// the root (`""`) and those of [`Game::save_dirs`].
fn settings_dirs(game: &Game) -> Vec<&str> {
    std::iter::once("")
        .chain(game.save_dirs.iter().map(String::as_str))
        .collect()
}

/// The keys the profile's game will play with: those in its settings file,
/// with the global settings [`apply`] wrote; the game's defaults if it has
/// none yet or one we don't know. With settings in folders, the one of
/// the folder played from before the mod's entry named its root, else the
/// first.
pub fn effective_keys(db: &Db, profile_id: &str) -> Result<ActionKeys> {
    let (profile, layers) = profiles::get(db, profile_id)?;
    let game = saves::profile_game(&profile.game_id, &layers)?;
    let defaults = ActionKeys::defaults(game.engine);
    let names = settings_names(
        &profile.game_id,
        profile.version_id.as_deref(),
        &game.state_files,
    );
    let dir = game
        .old_root
        .as_deref()
        .or(game.save_dirs.first().map(String::as_str))
        .unwrap_or("");
    let Some((_, path)) = find_file(&layers, dir, &names)? else {
        return Ok(defaults);
    };
    let data = fs::read(path)?;
    Ok(format::recognize(&profile.game_id, &data)
        .and_then(|f| format::keys(f, &data))
        .unwrap_or(defaults))
}

/// Takes the global settings out of the file again, if a session left any:
/// a value still as written gets its original back, anything else in the file
/// is the game's or the player's and stays.
pub fn merge_pending(paths: &AppPaths, db: &Db, profile_id: &str) -> Result<()> {
    let path = sidecar(paths, profile_id);
    let text = match fs::read(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    let pending: Vec<Pending> = match serde_json::from_slice::<Record>(&text) {
        Ok(Record::Files(pending)) => pending,
        Ok(Record::File(pending)) => vec![pending],
        Err(e) => {
            tracing::warn!("dropping the unreadable global settings record of {profile_id}: {e}");
            fs::remove_file(&path)?;
            return Ok(());
        }
    };
    let (_, layers) = profiles::get(db, profile_id)?;
    for pending in &pending {
        let file = layers.upper.join(&pending.file);
        match fs::read(&file) {
            Ok(data) => restore(&path, &file, data, pending, &below_state(&layers))?,
            // Deleted meanwhile, e.g. with the profile's saves.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    fs::remove_file(&path)?;
    Ok(())
}

/// The record beside a session: one [`Pending`] per settings file. Apps
/// before 1.4.0 kept one alone, which a crash may have left.
#[derive(Deserialize)]
#[serde(untagged)]
enum Record {
    Files(Vec<Pending>),
    File(Pending),
}

fn restore(
    record: &Path,
    file: &Path,
    mut data: Vec<u8>,
    pending: &Pending,
    below: &[&Path],
) -> Result<()> {
    let before = data.clone();
    for field in &pending.fields {
        if format::read(&data, field.offset, field.wide) == Some(field.written) {
            format::write(
                &mut data,
                &Edit {
                    offset: field.offset,
                    wide: field.wide,
                    value: field.original,
                },
            );
        }
    }
    // Nothing of the session is left: the file below does again.
    let lower = below
        .iter()
        .find_map(|dir| fs::read(dir.join(&pending.file)).ok());
    if pending.origin == Origin::Lower && lower.is_some_and(|below| below == data) {
        fs::remove_file(file)?;
    } else if data != before {
        write_whole(record, file, &data)?;
    }
    Ok(())
}

/// What the settings file of a game can be called, likeliest first. It's the
/// first of its state files; the others are high scores or a source mod's own.
/// Keen Dreams has two names for it, depending on the version.
fn settings_names(game_id: &str, version_id: Option<&str>, state_files: &[String]) -> Vec<String> {
    if game_id != "kdreams" {
        return state_files.iter().take(1).cloned().collect();
    }
    let mut names = state_files.to_vec();
    if !matches!(version_id, Some("kdreams-1.0" | "kdreams-1.05")) {
        names.reverse();
    }
    names
}

/// Where a settings file can come from below `state/`, top first: the game, or
/// the mod and the mod it's played over.
fn below_state(layers: &profiles::Layers) -> Vec<&Path> {
    let below = layers.mod_layer.as_ref().and_then(|m| m.base.as_deref());
    std::iter::once(layers.view_lower()).chain(below).collect()
}

/// The first of `names` that DOS sees in its folder `folder` (`""` for the
/// drive root), and where it is. The entry's path has the folder.
fn find_file(
    layers: &profiles::Layers,
    folder: &str,
    names: &[String],
) -> Result<Option<(overlay_view::Entry, PathBuf)>> {
    let upper = layers.upper.join(folder);
    for name in names {
        for dir in below_state(layers) {
            let lower = dir.join(folder);
            let entries = overlay_view::list_root(&lower, &upper)?;
            if let Some(mut entry) = entries
                .into_iter()
                .find(|e| e.path.eq_ignore_ascii_case(name))
            {
                let root = match entry.layer {
                    Layer::Upper => &upper,
                    Layer::Lower => &lower,
                };
                let path = root.join(&entry.path);
                if !folder.is_empty() {
                    entry.path = format!("{folder}/{}", entry.path);
                }
                return Ok(Some((entry, path)));
            }
        }
    }
    Ok(None)
}

/// A new settings file for a profile without one; `None` where we can't tell
/// what it would hold. Then the game writes its own after the first session.
fn new_file(
    profile: &profiles::Profile,
    layers: &profiles::Layers,
    game: &Game,
) -> Option<Vec<u8>> {
    let file_format =
        template::format_for_version(&profile.game_id, profile.version_id.as_deref())?;
    if file_format == Format::Vorticons {
        return template::new_file(file_format, &profile.game_id, None);
    }
    // A source mod may keep its settings in a file of its own.
    if file_format != Format::Dreams && game.state_files.len() > 1 {
        return None;
    }
    let recipe = layers
        .mod_layer
        .as_ref()
        .map_or(&Recipe::Episode, |m| &m.recipe);
    let image = firing::image_as_dos_runs(game, recipe, &layers.sources())?;
    let scores = template::find_score_table(&image, template::table_records(file_format))?;
    template::new_file(file_format, &profile.game_id, Some(scores))
}

/// The fields `edits` change in `data`, with their values before.
fn fields(data: &[u8], edits: &[Edit]) -> Vec<Field> {
    edits
        .iter()
        .filter_map(|edit| {
            Some(Field {
                offset: edit.offset,
                wide: edit.wide,
                original: format::read(data, edit.offset, edit.wide)?,
                written: edit.value,
            })
        })
        .collect()
}

fn sidecar(paths: &AppPaths, profile_id: &str) -> PathBuf {
    paths.profile(profile_id).settings_session
}

/// Writes `file` in one step, so a crash can't cost its high scores. The
/// temporary file goes beside the `record`, where DOS doesn't see it.
fn write_whole(record: &Path, file: &Path, data: &[u8]) -> Result<()> {
    // Only Windows refuses to rename over a read-only file.
    if fs::metadata(file).is_ok_and(|m| m.permissions().readonly()) {
        return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied).into());
    }
    let tmp = record.with_extension("file");
    fs::write(&tmp, data)?;
    crate::fs_retry::rename(&tmp, file)?;
    Ok(())
}

/// In one step, so a crash leaves it whole or not at all.
fn write_pending(path: &Path, pending: &[Pending]) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let json = serde_json::to_vec(pending)
        .map_err(|e| crate::error::Error::InvalidSetting(e.to_string()))?;
    fs::write(&tmp, json)?;
    crate::fs_retry::rename(tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_settings::format::tests::file as sample;
    use crate::game_settings::{self, GameSettings};
    use crate::library;
    use crate::source::testutil::*;

    const SOUND: usize = 0x206;
    const MUSIC: usize = 0x208;
    const SCORE: usize = 0x10;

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

    fn sound_off(db: &Db) {
        let settings = GameSettings {
            sound: Some(false),
            ..GameSettings::default()
        };
        game_settings::set(db, &settings).unwrap();
    }

    fn upper(db: &Db, profile: &str) -> PathBuf {
        profiles::get(db, profile).unwrap().1.upper
    }

    /// The import's `config.ck4`, now a real one.
    fn config(db: &Db) -> (PathBuf, Vec<u8>) {
        let path = upper(db, "keen4-1").join("config.ck4");
        let data = sample(Format::GalaxyNew);
        fs::write(&path, &data).unwrap();
        (path, data)
    }

    fn pending(paths: &AppPaths) -> PathBuf {
        sidecar(paths, "keen4-1")
    }

    #[test]
    fn applies_and_restores_a_file_in_state() {
        let (_tmp, paths, db) = setup();
        let (file, original) = config(&db);
        sound_off(&db);

        apply(&paths, &db, "keen4-1").unwrap();
        assert_eq!(fs::read(&file).unwrap()[SOUND], 0);
        assert!(pending(&paths).is_file());

        merge_pending(&paths, &db, "keen4-1").unwrap();
        assert_eq!(fs::read(&file).unwrap(), original);
        assert!(!pending(&paths).exists());
    }

    #[test]
    fn keeps_high_scores_and_in_game_changes() {
        let (_tmp, paths, db) = setup();
        let (file, original) = config(&db);
        let settings = GameSettings {
            sound: Some(false),
            music: Some(false),
            ..GameSettings::default()
        };
        game_settings::set(&db, &settings).unwrap();
        apply(&paths, &db, "keen4-1").unwrap();

        // The game wrote a new score, and the player put sound on PC Speaker.
        let mut played = fs::read(&file).unwrap();
        played[SCORE] = 0x77;
        played[SOUND] = 1;
        fs::write(&file, &played).unwrap();

        merge_pending(&paths, &db, "keen4-1").unwrap();
        let merged = fs::read(&file).unwrap();
        assert_eq!(merged[SCORE], 0x77);
        assert_eq!(merged[SOUND], 1);
        assert_eq!(merged[MUSIC], original[MUSIC], "as written: restored");
    }

    #[test]
    fn file_from_the_mod_goes_back_to_the_mod() {
        let (tmp, paths, db) = setup();
        let src = tmp.path().join("mod");
        let data = sample(Format::GalaxyNew);
        write_folder(
            &src,
            &[
                ("PLAY.BAT", b"ck4patch mod.pat"),
                ("CK4PATCH.EXE", b"p"),
                ("MOD.PAT", b"%ext ck4"),
                ("CONFIG.CK4", &data),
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
        sound_off(&db);
        let copy = upper(&db, &m.profile_id).join("CONFIG.CK4");

        apply(&paths, &db, &m.profile_id).unwrap();
        assert_eq!(fs::read(&copy).unwrap()[SOUND], 0);
        merge_pending(&paths, &db, &m.profile_id).unwrap();
        assert!(!copy.exists(), "unchanged: the mod's file shows again");

        apply(&paths, &db, &m.profile_id).unwrap();
        let mut played = fs::read(&copy).unwrap();
        played[SCORE] = 0x77;
        fs::write(&copy, &played).unwrap();
        merge_pending(&paths, &db, &m.profile_id).unwrap();
        let kept = fs::read(&copy).unwrap();
        assert_eq!((kept[SCORE], kept[SOUND]), (0x77, data[SOUND]));
    }

    #[test]
    fn recovers_on_next_start() {
        let (_tmp, paths, db) = setup();
        let (file, original) = config(&db);
        sound_off(&db);
        apply(&paths, &db, "keen4-1").unwrap();

        // DOSBox died; the next start merges first, so the record holds the
        // player's value and not the one written last time.
        merge_pending(&paths, &db, "keen4-1").unwrap();
        apply(&paths, &db, "keen4-1").unwrap();
        merge_pending(&paths, &db, "keen4-1").unwrap();
        assert_eq!(fs::read(&file).unwrap(), original);
    }

    const JUMP: usize = 0x20C;

    #[test]
    fn settings_go_into_every_folder_the_game_keeps_them_in() {
        let (tmp, paths, db) = setup();
        let src = tmp.path().join("mod");
        let data = sample(Format::GalaxyNew);
        let mut craig = data.clone();
        craig[JUMP] = 0x1D;
        write_folder(
            &src,
            &[
                ("PLAY.BAT", b"ck4patch mod.pat"),
                ("CK4PATCH.EXE", b"p"),
                ("MOD.PAT", b"%ext ck4"),
                ("CRAIG/CONFIG.CK4", &craig),
                ("KEEN/KEEN4E.EXE", b"k"),
                ("FUTURE/KEEN4E.EXE", b"k"),
            ],
        );
        let info = crate::mods::inspect(&src, None).unwrap();
        let m = crate::mods::install(
            &paths,
            &db,
            &crate::mods::InstallModRequest {
                path: src.display().to_string(),
                name: "Launcher".into(),
                recipe: info.recipes[0].recipe.clone(),
                install_id: Some("keen4-1".into()),
                keenwiki: None,
                extends: None,
                replace: None,
            },
        )
        .unwrap();
        db.conn()
            .execute(
                "UPDATE mods SET save_dirs_json = ?2 WHERE id = ?1",
                rusqlite::params![
                    m.id,
                    r#"[{"dir": "KEEN", "name": "Keen"},
                        {"dir": "CRAIG", "name": "Craig", "oldRoot": true},
                        {"dir": "FUTURE", "name": "Epilogue"}]"#
                ],
            )
            .unwrap();
        let state = upper(&db, &m.profile_id);
        for dir in ["KEEN", "FUTURE"] {
            fs::create_dir_all(state.join(dir)).unwrap();
            fs::write(state.join(dir).join("CONFIG.CK4"), &data).unwrap();
        }
        sound_off(&db);

        apply(&paths, &db, &m.profile_id).unwrap();
        for file in ["KEEN/CONFIG.CK4", "CRAIG/CONFIG.CK4", "FUTURE/CONFIG.CK4"] {
            assert_eq!(fs::read(state.join(file)).unwrap()[SOUND], 0, "{file}");
        }
        // The root has none, and gets none.
        assert!(!state.join("CONFIG.CK4").exists());
        // The keys are Craig's, the folder played from before.
        let keys = effective_keys(&db, &m.profile_id).unwrap();
        assert_eq!(keys.jump, 0x1D);

        // The game changed the epilogue's file.
        let mut played = fs::read(state.join("FUTURE/CONFIG.CK4")).unwrap();
        played[SCORE] = 0x77;
        fs::write(state.join("FUTURE/CONFIG.CK4"), &played).unwrap();
        merge_pending(&paths, &db, &m.profile_id).unwrap();
        assert_eq!(fs::read(state.join("KEEN/CONFIG.CK4")).unwrap(), data);
        assert!(
            !state.join("CRAIG/CONFIG.CK4").exists(),
            "the mod's shows again"
        );
        let future = fs::read(state.join("FUTURE/CONFIG.CK4")).unwrap();
        assert_eq!((future[SCORE], future[SOUND]), (0x77, data[SOUND]));
        assert!(!sidecar(&paths, &m.profile_id).exists());
    }

    #[test]
    fn a_record_of_one_file_from_before_is_merged() {
        let (_tmp, paths, db) = setup();
        let (file, original) = config(&db);
        sound_off(&db);
        apply(&paths, &db, "keen4-1").unwrap();
        // As apps before 1.4.0 wrote it.
        let list: serde_json::Value =
            serde_json::from_slice(&fs::read(pending(&paths)).unwrap()).unwrap();
        fs::write(pending(&paths), serde_json::to_vec(&list[0]).unwrap()).unwrap();

        merge_pending(&paths, &db, "keen4-1").unwrap();
        assert_eq!(fs::read(&file).unwrap(), original);
        assert!(!pending(&paths).exists());
    }

    #[test]
    fn broken_sidecar_is_dropped() {
        let (_tmp, paths, db) = setup();
        let (file, original) = config(&db);
        fs::create_dir_all(pending(&paths).parent().unwrap()).unwrap();
        fs::write(pending(&paths), "{").unwrap();

        merge_pending(&paths, &db, "keen4-1").unwrap();
        assert!(!pending(&paths).exists());
        assert_eq!(fs::read(&file).unwrap(), original);
    }

    #[test]
    fn settings_changed_during_session_dont_matter() {
        let (_tmp, paths, db) = setup();
        let (file, original) = config(&db);
        sound_off(&db);
        apply(&paths, &db, "keen4-1").unwrap();
        game_settings::set(&db, &GameSettings::default()).unwrap();

        merge_pending(&paths, &db, "keen4-1").unwrap();
        assert_eq!(fs::read(&file).unwrap(), original);
    }

    #[test]
    fn restored_backup_wins() {
        let (_tmp, paths, db) = setup();
        let (file, _) = config(&db);
        sound_off(&db);
        apply(&paths, &db, "keen4-1").unwrap();

        let mut restored = sample(Format::GalaxyNew);
        restored[SOUND] = 1;
        restored[SCORE] = 0x55;
        fs::write(&file, &restored).unwrap();

        merge_pending(&paths, &db, "keen4-1").unwrap();
        assert_eq!(fs::read(&file).unwrap(), restored);
    }

    #[test]
    fn file_gone_or_changed_format() {
        let (_tmp, paths, db) = setup();
        let (file, _) = config(&db);
        sound_off(&db);

        apply(&paths, &db, "keen4-1").unwrap();
        fs::remove_file(&file).unwrap();
        merge_pending(&paths, &db, "keen4-1").unwrap();
        assert!(!pending(&paths).exists());
        assert!(!file.exists());

        config(&db);
        apply(&paths, &db, "keen4-1").unwrap();
        fs::write(&file, [1; 10]).unwrap();
        merge_pending(&paths, &db, "keen4-1").unwrap();
        assert!(!pending(&paths).exists());
        assert_eq!(fs::read(&file).unwrap(), [1; 10]);
    }

    #[test]
    fn unknown_format_is_left_alone() {
        let (_tmp, paths, db) = setup();
        let file = upper(&db, "keen4-1").join("config.ck4");
        sound_off(&db);

        apply(&paths, &db, "keen4-1").unwrap();
        assert!(!pending(&paths).exists());
        assert_eq!(fs::read(&file).unwrap(), b"cfg");
    }

    #[test]
    fn nothing_set_touches_nothing() {
        let (_tmp, paths, db) = setup();
        let (file, original) = config(&db);

        apply(&paths, &db, "keen4-1").unwrap();
        assert!(!pending(&paths).exists());
        assert_eq!(fs::read(&file).unwrap(), original);
    }

    #[test]
    fn unwritable_file_is_an_error_and_leaves_no_record() {
        let (_tmp, paths, db) = setup();
        let (file, original) = config(&db);
        sound_off(&db);
        let mut permissions = fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions.clone()).unwrap();

        assert!(apply(&paths, &db, "keen4-1").is_err());
        assert!(!pending(&paths).exists());
        assert_eq!(fs::read(&file).unwrap(), original);

        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&file, permissions).unwrap();
    }

    #[test]
    fn missing_file_is_created_and_stays() {
        let (tmp, paths, db) = setup();
        let src = tmp.path().join("k1");
        write_folder(
            &src,
            &[
                ("KEEN1.EXE", b"exe"),
                ("EGAHEAD.CK1", b"h"),
                ("EGALATCH.CK1", b"l"),
                ("EGASPRIT.CK1", b"s"),
                ("LEVEL01.CK1", b"1"),
                ("SOUNDS.CK1", b"a"),
            ],
        );
        let profile = library::import(&paths, &db, &src).unwrap()[0].id.clone();
        let file = upper(&db, &profile).join("CTLPANEL.CK1");
        sound_off(&db);

        apply(&paths, &db, &profile).unwrap();
        assert_eq!(fs::read(&file).unwrap()[0], 0);
        merge_pending(&paths, &db, &profile).unwrap();
        assert!(!sidecar(&paths, &profile).exists());
        let merged = fs::read(&file).unwrap();
        assert_eq!(merged[0], 1, "the default again");
        assert_eq!(merged[0x2A], 0x1D);
    }

    #[test]
    fn keen_dreams_later_name_is_used() {
        let (tmp, paths, db) = setup();
        let src = tmp.path().join("kd");
        write_folder(
            &src,
            &[
                ("KDREAMS.EXE", b"exe"),
                ("KDREAMS.MAP", b"m"),
                ("KDREAMS.AUD", b"a"),
                ("KDREAMS.CFG", &sample(Format::Dreams)),
            ],
        );
        let profile = library::import(&paths, &db, &src).unwrap()[0].id.clone();
        sound_off(&db);

        apply(&paths, &db, &profile).unwrap();
        let file = upper(&db, &profile).join("KDREAMS.CFG");
        assert_eq!(fs::read(&file).unwrap()[0x280], 0);
        assert!(!upper(&db, &profile).join("CONFIG.KDR").exists());
    }

    #[test]
    fn no_table_no_file() {
        let (_tmp, paths, db) = setup();
        let file = upper(&db, "keen4-1").join("config.ck4");
        fs::remove_file(&file).unwrap();
        sound_off(&db);

        // The test game's program holds no high scores.
        apply(&paths, &db, "keen4-1").unwrap();
        assert!(!pending(&paths).exists());
        assert!(!file.exists());
        assert!(!upper(&db, "keen4-1").join("CONFIG.CK4").exists());
    }

    #[test]
    fn an_unmerged_record_is_never_replaced() {
        let (_tmp, paths, db) = setup();
        let (file, original) = config(&db);
        sound_off(&db);
        apply(&paths, &db, "keen4-1").unwrap();

        // The merge failed; the player changes a setting and starts again.
        let settings = GameSettings {
            music: Some(false),
            ..GameSettings::default()
        };
        game_settings::set(&db, &settings).unwrap();
        apply(&paths, &db, "keen4-1").unwrap();

        merge_pending(&paths, &db, "keen4-1").unwrap();
        assert_eq!(fs::read(&file).unwrap(), original);
    }

    #[test]
    fn a_file_from_the_mod_below_is_found() {
        let (tmp, paths, db) = setup();
        let install = |folder: &str, name: &str, files: &[(&str, &[u8])], extends| {
            let src = tmp.path().join(folder);
            write_folder(&src, files);
            let info = crate::mods::inspect(&src, None).unwrap();
            crate::mods::install(
                &paths,
                &db,
                &crate::mods::InstallModRequest {
                    path: src.display().to_string(),
                    name: name.into(),
                    recipe: info.recipes[0].recipe.clone(),
                    install_id: Some("keen4-1".into()),
                    keenwiki: None,
                    extends,
                    replace: None,
                },
            )
            .unwrap()
        };
        let mut below = sample(Format::GalaxyNew);
        below[SCORE] = 0x42;
        let patch: &[(&str, &[u8])] = &[
            ("PLAY.BAT", b"ck4patch mod.pat"),
            ("CK4PATCH.EXE", b"p"),
            ("MOD.PAT", b"%ext ck4"),
        ];
        let mut with_config = patch.to_vec();
        with_config.push(("CONFIG.CK4", &below));
        let base = install("below", "Below", &with_config, None);
        let over = install("over", "Over", patch, Some(base.id.clone()));
        sound_off(&db);
        let copy = upper(&db, &over.profile_id).join("CONFIG.CK4");

        apply(&paths, &db, &over.profile_id).unwrap();
        let during = fs::read(&copy).unwrap();
        assert_eq!((during[SCORE], during[SOUND]), (0x42, 0));

        merge_pending(&paths, &db, &over.profile_id).unwrap();
        assert!(!copy.exists(), "unchanged: the file below shows again");
    }

    #[test]
    fn other_state_files_are_not_the_settings_file() {
        let (tmp, paths, db) = setup();
        let src = tmp.path().join("k1");
        write_folder(
            &src,
            &[
                ("KEEN1.EXE", b"exe"),
                ("EGAHEAD.CK1", b"h"),
                ("EGALATCH.CK1", b"l"),
                ("EGASPRIT.CK1", b"s"),
                ("LEVEL01.CK1", b"1"),
                ("SOUNDS.CK1", b"a"),
                ("SCORES.CK1", b"scores"),
            ],
        );
        let profile = library::import(&paths, &db, &src).unwrap()[0].id.clone();
        sound_off(&db);

        apply(&paths, &db, &profile).unwrap();
        let state = upper(&db, &profile);
        assert_eq!(fs::read(state.join("CTLPANEL.CK1")).unwrap()[0], 0);
        assert_eq!(fs::read(state.join("SCORES.CK1")).unwrap(), b"scores");
    }

    #[test]
    fn keen_dreams_versions_read_their_own_name() {
        let state = ["CONFIG.KDR".to_string(), "KDREAMS.CFG".to_string()];
        let names = |version| settings_names("kdreams", version, &state);
        for version in ["kdreams-1.0", "kdreams-1.05"] {
            assert_eq!(names(Some(version))[0], "CONFIG.KDR", "{version}");
        }
        for version in [Some("kdreams-1.13"), Some("kdreams-1.93"), None] {
            assert_eq!(names(version)[0], "KDREAMS.CFG", "{version:?}");
        }
        assert_eq!(names(None).len(), 2);
    }

    #[test]
    fn other_games_have_one_settings_file() {
        let state = ["CTLPANEL.CK1".to_string(), "SCORES.CK1".to_string()];
        assert_eq!(settings_names("keen1", None, &state), ["CTLPANEL.CK1"]);
        let state = ["CONFIG.CK4".to_string(), "CONFIG.CKS".to_string()];
        assert_eq!(settings_names("keen4", None, &state), ["CONFIG.CK4"]);
    }

    #[test]
    fn the_file_is_written_through_a_temporary_one() {
        let (_tmp, paths, db) = setup();
        let (file, original) = config(&db);
        sound_off(&db);
        // Writing the temporary file fails: the real one must be untouched.
        let tmp = pending(&paths).with_extension("file");
        fs::create_dir_all(&tmp).unwrap();

        assert!(apply(&paths, &db, "keen4-1").is_err());
        assert_eq!(fs::read(&file).unwrap(), original);
        assert!(!pending(&paths).exists());

        fs::remove_dir(&tmp).unwrap();
        apply(&paths, &db, "keen4-1").unwrap();
        merge_pending(&paths, &db, "keen4-1").unwrap();
        assert_eq!(fs::read(&file).unwrap(), original);
        assert!(!tmp.exists());
    }

    #[test]
    fn effective_keys_include_the_global_ones() {
        let (_tmp, paths, db) = setup();
        config(&db);
        let settings = GameSettings {
            keys: game_settings::GameKeys {
                jump: Some(0x1E),
                ..Default::default()
            },
            ..GameSettings::default()
        };
        game_settings::set(&db, &settings).unwrap();
        apply(&paths, &db, "keen4-1").unwrap();

        let keys = effective_keys(&db, "keen4-1").unwrap();
        assert_eq!(keys.jump, 0x1E);
        assert_eq!(keys.pogo, Some(0x38));
        assert_eq!(keys.fire, Some(0x39));
    }

    #[test]
    fn keys_changed_in_the_game_count() {
        let (_tmp, _paths, db) = setup();
        let (file, mut data) = config(&db);
        data[0x222] = 0x2D;
        fs::write(&file, &data).unwrap();
        assert_eq!(effective_keys(&db, "keen4-1").unwrap().fire, Some(0x2D));
    }

    #[test]
    fn unknown_or_missing_file_gives_the_defaults() {
        let (_tmp, _paths, db) = setup();
        // The import's own config.ck4 is no real one.
        let defaults = ActionKeys::defaults(crate::catalog::Engine::Galaxy);
        assert_eq!(effective_keys(&db, "keen4-1").unwrap(), defaults);
        let file = upper(&db, "keen4-1").join("config.ck4");
        let _ = fs::remove_file(file);
        assert_eq!(effective_keys(&db, "keen4-1").unwrap(), defaults);
    }
}
