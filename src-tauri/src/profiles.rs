//! Play profiles: an install, optionally plus a mod, with its own persistent
//! state directory (PLAN.md §4).

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{OptionalExtension, Row};
use serde::Serialize;
use specta::Type;

use crate::catalog::{self, Game, glob_match};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::mod_index::{SaveDir, Variant};
use crate::mods;
use crate::overlay_view;
use crate::recipe::{self, Recipe, VersionRecipes};

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    /// `None` for a mod waiting for its game.
    pub install_id: Option<String>,
    pub game_id: String,
    pub version_id: Option<String>,
    pub mod_id: Option<String>,
    pub label: String,
    pub session_count: u32,
    /// Total play time of finished sessions.
    pub play_seconds: u32,
    /// Unix epoch seconds.
    pub last_played_at: Option<u32>,
    /// Unix epoch seconds.
    pub added_at: u32,
    /// For a mod with worlds or variants, the saves of all of them.
    pub save_count: u32,
    pub running: bool,
    /// The game a mod waits for, e.g. `Commander Keen 4 (v1.4 EGA)`.
    pub missing_game: Option<String>,
    /// The versions in `missing_game`, as catalog ids; empty when any
    /// version will do.
    pub missing_versions: Vec<String>,
    /// A mod that ships its whole game and plays without a copy of
    /// `game_id`, the game it's built on.
    pub standalone: bool,
    /// From the index, and a source mod there: standalone with programs of
    /// its own, sharing nothing with its game but the engine; shown apart
    /// from the episode. Others, such as a Keen 4 mod with all of the
    /// game's files, are mods of their game. Only set by [`list`].
    pub source_mod: bool,
    /// The mod a mod is played over, e.g. Lego Keen.
    pub played_over: Option<PlayedOver>,
    /// For a mod, the game profile of the copy it's played on, if there's
    /// one.
    pub game_profile_id: Option<String>,
    /// A mod that generates its levels and keeps them as worlds (§9.6).
    pub worlds: bool,
    /// The world played last, which "Play" goes on with.
    pub active_world: Option<u32>,
    /// A mod's status from its KeenWiki page; index mods have it in their
    /// entry instead.
    pub mod_status: Option<crate::mod_index::ModStatus>,
    /// Folders the game keeps saves in besides the root, with the names
    /// the Saves tab groups them under (the index entry's `saveDirs`).
    pub save_dirs: Vec<SaveDir>,
    /// How many ways to play an index mod has (§9.7); 0 for most.
    pub variant_count: u32,
    /// The variant played, whose saves are in its state.
    pub active_variant: Option<Variant>,
    /// The player chose `active_variant`; until then "Play" asks.
    pub variant_chosen: bool,
    /// A mod that changes levels and nothing but texts besides, as its
    /// files tell (`insight`), every variant of it; not a source mod nor
    /// one with worlds. Only [`list`] knows about source mods.
    pub level_pack: bool,
    /// For a Keen 1-3 level pack, what "Only the new levels" keeps open in
    /// the variant played, where it's offered.
    pub new_levels: Option<crate::new_levels::NewLevels>,
}

/// The mod another one is played over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayedOver {
    pub profile_id: String,
    pub name: String,
}

/// Where a profile's files live on disk.
#[derive(Debug, Clone)]
pub struct Layers {
    /// What DOSBox mounts as C: below the overlay. For a mod profile, the
    /// install's base files, which still need the mod composed on top;
    /// `None` while a mod waits for its game, and for standalone mods.
    pub lower: Option<PathBuf>,
    /// The overlay: the profile's persistent `state/` directory.
    pub upper: PathBuf,
    pub mod_layer: Option<ModLayer>,
}

impl Layers {
    /// The lower layer as far as files the game writes are concerned: for
    /// mods, the mod's own files stand in for the composed layer, which may
    /// not exist yet; base files never hold saves (§4.4).
    pub fn view_lower(&self) -> &Path {
        match &self.mod_layer {
            Some(m) => &m.files,
            None => self
                .lower
                .as_deref()
                .expect("game profiles have an install"),
        }
    }

    /// The folders DOS sees in the drive root, top first: the mod's files
    /// over those of the mod it extends and the base game's, as far as there
    /// are any.
    pub fn sources(&self) -> Vec<&Path> {
        let m = self.mod_layer.as_ref();
        m.map(|m| m.files.as_path())
            .into_iter()
            .chain(m.and_then(|m| m.base.as_deref()))
            .chain(self.lower.as_deref())
            .collect()
    }
}

/// The mod of a mod profile.
#[derive(Debug, Clone)]
pub struct ModLayer {
    pub files: PathBuf,
    /// The files of the mod it's played over, below its own.
    pub base: Option<PathBuf>,
    pub recipe: Recipe,
    /// Folders right in its root the game keeps saves and settings in, as
    /// its index entry says (`saveDirs`).
    pub save_dirs: Vec<SaveDir>,
}

/// Read by the columns' names in [`from_row`].
const SELECT: &str = "
    SELECT p.id, p.install_id, COALESCE(i.game_id, m.game_id) AS game_id, i.version_id,
           p.mod_id, COALESCE(m.name, i.label) AS label, s.session_count, s.play_seconds,
           s.last_played_at, p.state_path, i.path AS install_path, m.path AS mod_path,
           m.recipe_json, p.created_at, m.requires_json, m.version_recipes_json, m.extends,
           (SELECT b.path FROM mods b WHERE b.id = m.extends) AS base_path,
           (SELECT b.name FROM mods b WHERE b.id = m.extends) AS base_name,
           (SELECT bp.id FROM profiles bp WHERE bp.mod_id = m.extends) AS base_profile_id,
           COALESCE(m.standalone, 0) AS standalone,
           (SELECT gp.id FROM profiles gp
            WHERE p.mod_id IS NOT NULL AND gp.install_id = p.install_id AND gp.mod_id IS NULL)
             AS game_profile_id,
           m.worlds_json IS NOT NULL AS has_worlds, p.active_world, m.status,
           m.save_dirs_json, m.variants_json, p.active_variant, p.variant_chosen, m.index_id,
           m.contents_json
    FROM profiles p
    LEFT JOIN installs i ON i.id = p.install_id
    LEFT JOIN mods m ON m.id = p.mod_id
    JOIN profile_stats s ON s.profile_id = p.id";

struct ProfileRow {
    profile: Profile,
    layers: Layers,
    /// The mod's index entry, if it has one.
    index_id: Option<String>,
    /// What the mod changes ([`crate::insight`]).
    contents_json: Option<String>,
}

/// With `as_variant`, that variant of the mod stands in for the one played.
fn from_row(db: &Db, r: &Row<'_>, as_variant: Option<&str>) -> rusqlite::Result<ProfileRow> {
    let at = |stored: Option<String>| stored.map(|s| db.resolve(&s));
    let install_path = at(r.get("install_path")?);
    let game_id: String = r.get("game_id")?;
    let requires: Option<String> = r.get("requires_json")?;
    let extends: Option<String> = r.get("extends")?;
    let base_path = at(r.get("base_path")?);
    let standalone: bool = r.get("standalone")?;
    let requires = mods::parse_requires(requires.as_deref());
    let waits_for_base = extends.is_some() && base_path.is_none();
    let missing_game = match (&install_path, catalog::game(&game_id)) {
        // Removing a mod removes the ones played over it; just in case.
        _ if waits_for_base => extends,
        (Some(_), _) => None,
        _ if standalone => None,
        (None, Some(game)) => Some(mods::needed_game(game, requires.as_deref())),
        (None, None) => Some(game_id.clone()),
    };
    // Only when it waits for the game, not for the mod it's played over.
    let missing_versions = match &missing_game {
        Some(_) if !waits_for_base => requires.unwrap_or_default(),
        _ => Vec::new(),
    };
    let state_path = db.resolve(&r.get::<_, String>("state_path")?);
    let has_worlds: bool = r.get("has_worlds")?;
    let mod_path = at(r.get("mod_path")?);
    let recipe: Option<String> = r.get("recipe_json")?;
    let version_id: Option<String> = r.get("version_id")?;
    let by_version: VersionRecipes = r
        .get::<_, Option<String>>("version_recipes_json")?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default();
    let save_dirs: Vec<SaveDir> = r
        .get::<_, Option<String>>("save_dirs_json")?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default();
    let profile_dirs = save_dirs.clone();
    let variants: Vec<Variant> = r
        .get::<_, Option<String>>("variants_json")?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default();
    let active_id: Option<String> = match as_variant {
        Some(id) => Some(id.to_string()),
        None => r.get("active_variant")?,
    };
    let variant = active_id.and_then(|id| variants.iter().find(|v| v.id == id).cloned());
    let mod_layer = mod_path.zip(recipe).map(|(path, recipe)| {
        // Written by `mods::install`; an unreadable one falls back to the episode.
        let recipe = serde_json::from_str(&recipe).unwrap_or(Recipe::Episode);
        let recipe = match variant.as_ref().and_then(|v| v.recipe.as_ref()) {
            Some(own) => own.clone(),
            None => {
                recipe::for_version(&recipe, &by_version, &game_id, version_id.as_deref()).clone()
            }
        };
        ModLayer {
            files: crate::paths::mod_files_in(&path, variant.as_ref().map(|v| v.id.as_str())),
            base: base_path.map(|b| b.join("files")),
            recipe,
            save_dirs,
        }
    });
    Ok(ProfileRow {
        profile: Profile {
            id: r.get("id")?,
            install_id: r.get("install_id")?,
            game_id,
            version_id,
            mod_id: r.get("mod_id")?,
            label: r.get("label")?,
            session_count: r.get("session_count")?,
            play_seconds: r.get("play_seconds")?,
            last_played_at: r.get("last_played_at")?,
            added_at: r.get("created_at")?,
            save_count: 0,
            running: false,
            missing_game,
            missing_versions,
            standalone,
            // `list` knows, from the index.
            source_mod: false,
            played_over: r
                .get::<_, Option<String>>("base_name")?
                .zip(r.get::<_, Option<String>>("base_profile_id")?)
                .map(|(name, profile_id)| PlayedOver { profile_id, name }),
            game_profile_id: r.get("game_profile_id")?,
            worlds: has_worlds,
            active_world: r.get("active_world")?,
            mod_status: r
                .get::<_, Option<String>>("status")?
                .and_then(|s| crate::mod_index::ModStatus::stored(Some(&s))),
            save_dirs: profile_dirs,
            variant_count: variants.len() as u32,
            active_variant: variant,
            variant_chosen: r.get("variant_chosen")?,
            // `list` knows whether it's a source mod.
            level_pack: !has_worlds
                && crate::insight::level_pack(
                    r.get::<_, Option<String>>("contents_json")?.as_deref(),
                    false,
                ),
            new_levels: None,
        },
        layers: Layers {
            lower: install_path.map(|p| p.join("base")),
            upper: state_path,
            mod_layer,
        },
        index_id: r.get("index_id")?,
        contents_json: r.get("contents_json")?,
    })
}

/// All profiles, most recently played first. `is_running` marks the ones that
/// have a DOSBox process right now, `is_source_mod` the index entries that
/// are source mods ([`crate::mod_index::IndexEntry::is_source_mod`]).
pub fn list(
    db: &Db,
    is_running: impl Fn(&str) -> bool,
    is_source_mod: impl Fn(&str) -> bool,
) -> Result<Vec<Profile>> {
    let rows: Vec<ProfileRow> = {
        let conn = db.conn();
        let mut stmt = conn.prepare(&format!(
            "{SELECT} ORDER BY s.last_played_at IS NULL, s.last_played_at DESC, p.created_at, p.id"
        ))?;
        stmt.query_map([], |r| from_row(db, r, None))?
            .collect::<rusqlite::Result<_>>()?
    };
    crate::saves::for_all_profiles(|| {
        rows.into_iter()
            .map(|row| {
                let mut p = row.profile;
                p.running = is_running(&p.id);
                p.source_mod = row.index_id.as_deref().is_some_and(&is_source_mod);
                p.level_pack = !p.worlds
                    && crate::insight::level_pack(row.contents_json.as_deref(), p.source_mod);
                p.new_levels = p
                    .level_pack
                    .then(|| {
                        let variant = p.active_variant.as_ref().map(|v| v.id.as_str());
                        crate::insight::new_levels(row.contents_json.as_deref(), variant)
                    })
                    .flatten();
                if let Ok(game) = crate::saves::profile_game(&p.game_id, &row.layers) {
                    p.save_count = count_saves(game, &row.layers)
                        .and_then(|n| {
                            let parked = match (p.worlds, p.variant_count > 0) {
                                (true, _) => parked_saves(game, &row.layers, "worlds")?,
                                (_, true) => match &p.active_variant {
                                    // Those they came with count too.
                                    Some(v) => crate::variants::others_save_count(
                                        db,
                                        &p.id,
                                        &row.layers,
                                        &v.id,
                                    )?,
                                    None => parked_saves(game, &row.layers, "variants")?,
                                },
                                _ => 0,
                            };
                            Ok(n + parked)
                        })
                        .unwrap_or_else(|e| {
                            tracing::warn!("could not scan saves of {}: {e}", p.id);
                            0
                        });
                }
                Ok(p)
            })
            .collect()
    })
}

pub fn get(db: &Db, id: &str) -> Result<(Profile, Layers)> {
    get_row(db, id, None)
}

/// A profile of a mod with variants as it plays variant `variant`: its
/// files and recipe stand in for those of the variant played.
pub(crate) fn get_as_variant(db: &Db, id: &str, variant: &str) -> Result<(Profile, Layers)> {
    get_row(db, id, Some(variant))
}

fn get_row(db: &Db, id: &str, as_variant: Option<&str>) -> Result<(Profile, Layers)> {
    let row = db
        .conn()
        .query_row(&format!("{SELECT} WHERE p.id = ?1"), [id], |r| {
            from_row(db, r, as_variant)
        })
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("profile {id}")))?;
    Ok((row.profile, row.layers))
}

/// Saves as DOS sees them: through the overlay, in the drive root and the
/// folders the game keeps them in.
fn count_saves(game: &Game, layers: &Layers) -> Result<u32> {
    let files = if game.save_dirs.is_empty() {
        overlay_view::list_root(layers.view_lower(), &layers.upper)?
    } else {
        overlay_view::list(layers.view_lower(), &layers.upper)?
    };
    Ok(files
        .iter()
        .filter(|e| crate::saves::is_save(game, &e.path))
        .count() as u32)
}

/// The saves of the worlds (§9.6) or variants (§9.7) not played, waiting
/// next to `state/` in `folder`.
fn parked_saves(game: &Game, layers: &Layers, folder: &str) -> Result<u32> {
    let Some(dir) = layers.upper.parent().map(|p| p.join(folder)) else {
        return Ok(0);
    };
    let worlds = match fs::read_dir(&dir) {
        Ok(d) => d,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e.into()),
    };
    let mut count = 0;
    for world in worlds {
        let world = world?;
        if world.file_type()?.is_dir() {
            // Unreadable, it holds none.
            count += crate::slots::file_names(&world.path())
                .unwrap_or_default()
                .iter()
                .filter(|n| game.saves.iter().any(|p| glob_match(p, n)))
                .count() as u32;
        }
    }
    Ok(count)
}

/// The program to start inside `dir`, spelled as on disk: the version's own
/// start program if it has one, else the episode executable. Catalog order
/// decides when several exist (e.g. EGA before CGA).
pub fn find_executable(game: &Game, version_id: Option<&str>, dir: &Path) -> Result<String> {
    let names: Vec<String> = fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let start = version_id
        .and_then(|id| game.versions.iter().find(|v| v.id == id))
        .and_then(|v| v.start.as_ref());
    start
        .into_iter()
        .chain(&game.executables)
        .find_map(|exe| names.iter().find(|n| n.eq_ignore_ascii_case(exe)))
        .cloned()
        .ok_or_else(|| Error::NotFound(format!("{} executable in {}", game.id, dir.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;
    use crate::paths::AppPaths;
    use crate::source::testutil::*;

    #[test]
    fn lists_imported_profile_with_stats_and_saves() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(tmp.path().join("data"));
        paths.ensure().unwrap();
        let db = Db::open_in_memory().unwrap();
        let src = tmp.path().join("k4");
        write_folder(&src, KEEN4);
        library::import(&paths, &db, &src).unwrap();

        db.conn()
            .execute(
                "INSERT INTO play_sessions (profile_id, started_at, ended_at) VALUES ('keen4-1', 10, 70)",
                [],
            )
            .unwrap();
        // A second save, and a deleted one that must not count.
        let state = paths.profiles.join("keen4-1/state");
        fs::write(state.join("SAVEGAM1.CK4"), b"s").unwrap();
        fs::write(state.join("DBOVERLAY_DEL_SAVEGAM1.CK4"), b"empty").unwrap();
        fs::write(state.join("savegam2.ck4"), b"s").unwrap();

        let list = list(&db, |id| id == "keen4-1", |_| false).unwrap();
        assert_eq!(list.len(), 1);
        let p = &list[0];
        assert_eq!(
            (
                p.id.as_str(),
                p.game_id.as_str(),
                p.play_seconds,
                p.last_played_at
            ),
            ("keen4-1", "keen4", 60, Some(10))
        );
        assert_eq!(p.save_count, 3);
        assert!(p.running);

        let (_, layers) = get(&db, "keen4-1").unwrap();
        assert_eq!(layers.lower, Some(paths.library.join("keen4-1/base")));
        assert_eq!(layers.upper, state);
        assert!(matches!(get(&db, "nope"), Err(Error::NotFound(_))));
    }

    #[test]
    fn finds_executable_case_insensitively_in_catalog_order() {
        let tmp = tempfile::tempdir().unwrap();
        let k4 = catalog::game("keen4").unwrap();
        write_folder(tmp.path(), &[("keen4c.exe", b""), ("KEEN4E.EXE", b"")]);
        assert_eq!(find_executable(k4, None, tmp.path()).unwrap(), "KEEN4E.EXE");
        fs::remove_file(tmp.path().join("KEEN4E.EXE")).unwrap();
        assert_eq!(find_executable(k4, None, tmp.path()).unwrap(), "keen4c.exe");
        fs::remove_file(tmp.path().join("keen4c.exe")).unwrap();
        assert!(find_executable(k4, None, tmp.path()).is_err());
    }

    #[test]
    fn prefers_the_versions_start_program() {
        let tmp = tempfile::tempdir().unwrap();
        let kd = catalog::game("kdreams").unwrap();
        write_folder(tmp.path(), &[("KDREAMS.EXE", b""), ("start.exe", b"")]);
        assert_eq!(
            find_executable(kd, Some("kdreams-1.13"), tmp.path()).unwrap(),
            "start.exe"
        );
        assert_eq!(
            find_executable(kd, None, tmp.path()).unwrap(),
            "KDREAMS.EXE"
        );
        write_folder(tmp.path(), &[("START.BAT", b"")]);
        assert_eq!(
            find_executable(kd, Some("kdreams-1.20"), tmp.path()).unwrap(),
            "START.BAT"
        );
        fs::remove_file(tmp.path().join("START.BAT")).unwrap();
        fs::remove_file(tmp.path().join("start.exe")).unwrap();
        assert_eq!(
            find_executable(kd, Some("kdreams-1.13"), tmp.path()).unwrap(),
            "KDREAMS.EXE"
        );
    }
}
