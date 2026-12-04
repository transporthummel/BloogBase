//! Installed mods following their index entry: tied to it, and taking over
//! its details, recipe, root, worlds, save folders, cover and whether it
//! needs its game, at every index check.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{OptionalExtension, params};

use crate::catalog;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::launcher::Running;
use crate::mod_index::{CoverFrom, SaveDir, Variant};
use crate::paths::AppPaths;
use crate::recipe::Recipe;
use crate::worlds::Worlds;

use super::fit::rehome;
use super::install::{Curated, Stored, check_recipe_names, install_curated, version_recipes_json};

/// Ties an installed mod to the index entry whose download it was
/// installed from, and takes the entry's details over what the mod brought
/// along, as an install from the index would store them, and the download
/// it is, so a newer one shows as an update. How it's played follows at
/// the same index check ([`follow_entry`]), once its files are checked.
pub fn tie_to_index(db: &Db, mod_id: &str, c: &Curated) -> Result<()> {
    // Every field gets a decision, so new ones aren't forgotten here.
    let Stored {
        name,
        authors,
        author_links,
        version,
        description,
        released,
        recipe: _,
        version_recipes: _,
        requires: _,
        source,
        index_id,
        extends: _,
        cover,
        // Follow the entry for tied mods too: `set_standalone`.
        standalone: _,
        own_files: _,
        keenwiki_url,
        homepage,
        pckf,
        keenmodding,
        status: _,
        source_url: _,
        archive_name: _,
        archive_sha256,
        // Its files stay as installed; `follow_root` moves them.
        root: _,
        // Its files become variants at the next index check (`follow_variants`).
        variants: _,
    } = Stored::curated(c, None);
    db.conn().execute(
        "UPDATE mods SET name = ?2, authors = ?3, author_links = ?4,
                         version = COALESCE(?5, version), description = ?6, released = ?7,
                         source = ?8, index_id = ?9, keenwiki_url = ?10, homepage = ?11,
                         pckf = ?12, keenmodding = ?13, cover = ?14, archive_sha256 = ?15
         WHERE id = ?1",
        params![
            mod_id,
            name,
            serde_json::to_string(&authors).expect("strings serialize"),
            serde_json::to_string(&author_links).expect("strings serialize"),
            version,
            description,
            released,
            source.as_str(),
            index_id,
            keenwiki_url,
            homepage,
            pckf,
            keenmodding,
            cover,
            archive_sha256,
        ],
    )?;
    tracing::info!("tied mod {mod_id} to index entry {}", c.index_id);
    Ok(())
}

/// Reinstalls the index mod `mod_id` from the archive it keeps, from the
/// folder its entry now names (`c.root`), as an update to the download `c`
/// would: installed before the entry named it, it holds one folder's files.
/// What the game wrote into its state's root moves into `old_root`, the
/// folder those files came from, where the game now writes it; the
/// overlay's markers stay. Never while the mod runs: then it's `false`, to
/// try again at the next index check. A failure changes nothing.
pub fn follow_root(
    paths: &AppPaths,
    db: &Db,
    running: &Running,
    mod_id: &str,
    c: &Curated,
    old_root: Option<&str>,
) -> Result<bool> {
    let profile_id: String =
        db.conn()
            .query_row("SELECT id FROM profiles WHERE mod_id = ?1", [mod_id], |r| {
                r.get(0)
            })?;
    let Ok(_claim) = running.claim(&profile_id) else {
        return Ok(false);
    };
    let kept = kept_archive(paths, mod_id, &c.url)
        .ok_or_else(|| Error::NotFound(format!("the archive of mod {mod_id}")))?;
    // Variants come once it's in its root (`follow_variants`).
    let c = &c.without_variants();
    // A copy: the folder it's in gets replaced while it's read.
    let archive = paths.cache.join(format!("mod-{mod_id}-root.zip"));
    fs::copy(&kept, &archive)?;
    let result = (|| {
        let state = crate::profiles::get(db, &profile_id)?.1.upper;
        let moved = match old_root {
            Some(dir) => move_state_into(&state, dir)?,
            None => Vec::new(),
        };
        let installed = install_curated(paths, db, &archive, c, None, true);
        Ok::<_, Error>((state, moved, installed))
    })();
    let _ = fs::remove_file(&archive);
    let (state, moved, installed) = result?;
    match installed {
        Ok(_) => {
            tracing::info!(
                "reinstalled mod {mod_id} from {:?}, moved {} files of its state into {old_root:?}",
                c.root,
                moved.len()
            );
            Ok(true)
        }
        Err(e) => {
            for (from, to) in moved.iter().rev() {
                let _ = crate::fs_retry::rename(to, from);
            }
            if let Some(dir) = old_root {
                // Only if it's empty: it was made for the move.
                let _ = fs::remove_dir(state.join(dir));
            }
            Err(e)
        }
    }
}

/// The archive mod `mod_id` keeps of the download at `url`: named after it,
/// else the only one it keeps.
pub fn kept_archive(paths: &AppPaths, mod_id: &str, url: &str) -> Option<PathBuf> {
    let dir = paths.mods.join(mod_id).join("source");
    let named = dir.join(crate::downloads::url_file_name(url));
    if named.is_file() && !crate::downloads::url_file_name(url).is_empty() {
        return Some(named);
    }
    let files: Vec<PathBuf> = fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    match files.as_slice() {
        [only] => Some(only.clone()),
        _ => None,
    }
}

/// Moves the files right in `state` into its folder `dir` (made if need
/// be), but for the overlay's markers and names `dir` has already: from →
/// to.
fn move_state_into(state: &Path, dir: &str) -> Result<Vec<(PathBuf, PathBuf)>> {
    let Ok(entries) = fs::read_dir(state) else {
        return Ok(Vec::new());
    };
    let mut files = Vec::new();
    let mut target = state.join(dir);
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type()?.is_dir() {
            // DOSBox may have spelled the folder otherwise.
            if name.eq_ignore_ascii_case(dir) {
                target = entry.path();
            }
            continue;
        }
        if !crate::overlay_view::is_marker(&name) {
            files.push((name, entry.path()));
        }
    }
    if files.is_empty() {
        return Ok(Vec::new());
    }
    fs::create_dir_all(&target)?;
    let there: Vec<String> = fs::read_dir(&target)?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let mut moved = Vec::new();
    for (name, from) in files {
        if there.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
            continue;
        }
        let to = target.join(&name);
        if let Err(e) = crate::fs_retry::rename(&from, &to) {
            for (from, to) in moved.iter().rev() {
                let _ = crate::fs_retry::rename(to, from);
            }
            return Err(e.into());
        }
        moved.push((from, to));
    }
    Ok(moved)
}

/// Makes the installed index mod `mod_id` follow its entry `c`, the
/// download it is (decided 2026-11-19): its details (name, authors and
/// their links, description, release date, links, cover), and its recipe
/// and version recipes, if its files have what they run and it isn't
/// running; then its composed layer is made anew. The version and the
/// download stay those installed. Whether anything changed.
pub fn follow_entry(
    paths: &AppPaths,
    db: &Db,
    running: &Running,
    mod_id: &str,
    c: &Curated,
) -> Result<bool> {
    let details = follow_details(db, mod_id, c)?;
    let s = Stored::curated(c, None);
    let recipe = serde_json::to_string(&s.recipe).expect("recipes serialize");
    let by_version = version_recipes_json(&s);
    let (stored, stored_by_version, base, profile_id): (
        String,
        Option<String>,
        Option<String>,
        String,
    ) = db.conn().query_row(
        "SELECT m.recipe_json, m.version_recipes_json, m.extends, p.id
         FROM mods m JOIN profiles p ON p.mod_id = m.id WHERE m.id = ?1",
        [mod_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    if stored == recipe && stored_by_version == by_version {
        return Ok(details);
    }
    let Ok(_claim) = running.claim(&profile_id) else {
        tracing::info!("mod {mod_id} runs; it takes its entry's recipe later");
        return Ok(details);
    };
    // The entry's recipe is the default variant's.
    let default: Option<String> = db.conn().query_row(
        "SELECT variants_json FROM mods WHERE id = ?1",
        [mod_id],
        |r| r.get(0),
    )?;
    let default = default
        .and_then(|j| serde_json::from_str::<Vec<Variant>>(&j).ok())
        .and_then(|vs| vs.into_iter().find(|v| v.default))
        .map(|v| v.id);
    let in_root: Vec<String> = fs::read_dir(paths.mod_files(mod_id, default.as_deref()))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    if let Err(e) = check_recipe_names(paths, in_root, c, base.as_deref()) {
        tracing::warn!("mod {mod_id} keeps its recipe, its entry's doesn't fit: {e}");
        return Ok(details);
    }
    let mut conn = db.conn();
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE mods SET recipe_json = ?2, version_recipes_json = ?3 WHERE id = ?1",
        params![mod_id, recipe, by_version],
    )?;
    tx.execute(
        "UPDATE profiles SET composed_hash = NULL WHERE mod_id = ?1",
        [mod_id],
    )?;
    tx.commit()?;
    drop(conn);
    tracing::info!("mod {mod_id} takes its entry's recipe {:?}", s.recipe);
    // Another patch file may change other things.
    if let Err(e) = crate::insight::refresh(db, mod_id) {
        tracing::warn!("could not classify the files of mod {mod_id}: {e}");
    }
    Ok(true)
}

/// Takes the details of the entry `c` over those stored for `mod_id`, as
/// [`tie_to_index`] does, but for the download and its version. Whether
/// they changed.
fn follow_details(db: &Db, mod_id: &str, c: &Curated) -> Result<bool> {
    // Every field gets a decision, so new ones aren't forgotten here.
    let Stored {
        name,
        authors,
        author_links,
        version: _,
        description,
        released,
        // `follow_entry`, once the files are checked.
        recipe: _,
        version_recipes: _,
        requires: _,
        source: _,
        index_id: _,
        extends: _,
        cover,
        standalone: _,
        own_files: _,
        keenwiki_url,
        homepage,
        pckf,
        keenmodding,
        status: _,
        source_url: _,
        archive_name: _,
        archive_sha256: _,
        root: _,
        variants: _,
    } = Stored::curated(c, None);
    let changed = db.conn().execute(
        "UPDATE mods SET name = ?2, authors = ?3, author_links = ?4, description = ?5,
                         released = ?6, keenwiki_url = ?7, homepage = ?8, pckf = ?9,
                         keenmodding = ?10, cover = ?11
         WHERE id = ?1
           AND NOT (name IS ?2 AND authors IS ?3 AND author_links IS ?4 AND description IS ?5
                    AND released IS ?6 AND keenwiki_url IS ?7 AND homepage IS ?8 AND pckf IS ?9
                    AND keenmodding IS ?10 AND cover IS ?11)",
        params![
            mod_id,
            name,
            serde_json::to_string(&authors).expect("strings serialize"),
            serde_json::to_string(&author_links).expect("strings serialize"),
            description,
            released,
            keenwiki_url,
            homepage,
            pckf,
            keenmodding,
            cover,
        ],
    )? > 0;
    if changed {
        tracing::info!(
            "mod {mod_id} takes the details of index entry {}",
            c.index_id
        );
    }
    Ok(changed)
}

/// Makes the mods installed from the index entry `index_id` keep their
/// worlds as it says (§9.6); the entry may gain or change them later.
pub fn set_worlds(db: &Db, index_id: &str, worlds: Option<&Worlds>) -> Result<()> {
    let json = worlds.map(|w| serde_json::to_string(w).expect("worlds serialize"));
    db.conn().execute(
        "UPDATE mods SET worlds_json = ?2 WHERE index_id = ?1 AND worlds_json IS NOT ?2",
        params![index_id, json],
    )?;
    Ok(())
}

/// Makes the mods installed from the index entry `index_id` keep saves and
/// settings in the folders it lists (`saveDirs`) too.
pub fn set_save_dirs(db: &Db, index_id: &str, dirs: &[SaveDir]) -> Result<()> {
    let json = (!dirs.is_empty()).then(|| serde_json::to_string(dirs).expect("dirs serialize"));
    db.conn().execute(
        "UPDATE mods SET save_dirs_json = ?2 WHERE index_id = ?1 AND save_dirs_json IS NOT ?2",
        params![index_id, json],
    )?;
    Ok(())
}

/// Makes the mods installed from the index entry `index_id` take their
/// cover from the folder it names (`coverFrom`).
pub fn set_cover_from(db: &Db, index_id: &str, cover_from: Option<&CoverFrom>) -> Result<()> {
    let json = cover_from.map(|c| serde_json::to_string(c).expect("cover serializes"));
    db.conn().execute(
        "UPDATE mods SET cover_from_json = ?2 WHERE index_id = ?1 AND cover_from_json IS NOT ?2",
        params![index_id, json],
    )?;
    Ok(())
}

/// Makes the mods installed from the index entry `index_id` follow its
/// `standalone` and `requiresGame`: one that needs no game (`standalone`)
/// leaves its copy of the game, one that does again goes on the copy that
/// fits best, or waits for one; `own_files` says whether it's composed from
/// its own files alone. Mods played over them follow. Saves stay.
pub fn set_standalone(db: &Db, index_id: &str, standalone: bool, own_files: bool) -> Result<()> {
    let mut left = false;
    let mut taken_off = Vec::new();
    for (mod_id, lacking) in installed_of(db, index_id)? {
        // Stays on its copy until an update brings the executable along.
        if lacking && own_files {
            continue;
        }
        db.conn().execute(
            "UPDATE mods SET own_files = ?2 WHERE id = ?1 AND own_files IS NOT ?2",
            params![mod_id, own_files],
        )?;
        // The mods played over it follow, also ones an earlier change left behind.
        let over: Vec<String> = db
            .conn()
            .prepare("SELECT id FROM mods WHERE extends = ?1")?
            .query_map([&mod_id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in std::iter::once(mod_id).chain(over) {
            let changed = db.conn().execute(
                "UPDATE mods SET standalone = ?2 WHERE id = ?1 AND standalone IS NOT ?2",
                params![id, standalone],
            )?;
            if changed == 0 {
                continue;
            }
            tracing::info!("mod {id} (index entry {index_id}) now standalone: {standalone}");
            match standalone {
                true => taken_off.push(id),
                false => left = true,
            }
        }
    }
    for mod_id in taken_off {
        db.conn().execute(
            "UPDATE profiles SET install_id = NULL, composed_hash = NULL WHERE mod_id = ?1",
            [mod_id],
        )?;
    }
    if left {
        rehome(db, None)?;
    }
    Ok(())
}

/// The mods installed from index entry `index_id`, and whether each lacks
/// its executable but has all of the game's other files: apps before 1.3.0
/// left out the game's own executable, unchanged, as the copy below brings
/// it (Bounty Hunting Brouhaha), so it can't play from its own files.
/// Source mods run a program of their own instead.
fn installed_of(db: &Db, index_id: &str) -> Result<Vec<(String, bool)>> {
    let rows: Vec<(String, String, String, String, Option<String>)> = db
        .conn()
        .prepare(
            "SELECT m.id, m.game_id, m.path, m.recipe_json,
                    CASE WHEN m.variants_json IS NOT NULL THEN p.active_variant END
             FROM mods m JOIN profiles p ON p.mod_id = m.id WHERE m.index_id = ?1",
        )?
        .query_map([index_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, game_id, path, recipe, variant)| {
            let own_program = matches!(serde_json::from_str(&recipe), Ok(Recipe::Program { .. }));
            let dir = crate::paths::mod_files_in(&db.resolve(&path), variant.as_deref());
            let names: Vec<String> = fs::read_dir(dir)
                .map(|d| {
                    d.filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().into_owned()))
                        .collect()
                })
                .unwrap_or_default();
            let lacking = !own_program
                && catalog::game(&game_id).is_some_and(|g| {
                    let has = |n: &str| names.iter().any(|m| m.eq_ignore_ascii_case(n));
                    !g.data_files.is_empty()
                        && g.data_files.iter().all(|d| d.split('|').any(has))
                        && !g.executables.iter().any(|e| has(e))
                });
            (id, lacking)
        })
        .collect())
}

/// Whether the installed mod plays without a copy of its game.
pub fn standalone(db: &Db, mod_id: &str) -> Result<bool> {
    Ok(db.conn().query_row(
        "SELECT COALESCE(standalone, 0) FROM mods WHERE id = ?1",
        [mod_id],
        |r| r.get(0),
    )?)
}

/// Whether mod `mod_id` is composed from its own files alone.
pub fn own_files(db: &Db, mod_id: &str) -> Result<bool> {
    Ok(db
        .conn()
        .query_row("SELECT own_files FROM mods WHERE id = ?1", [mod_id], |r| {
            r.get(0)
        })?)
}

/// The installed mod made from an index entry.
pub fn find_by_index(db: &Db, index_id: &str) -> Result<Option<String>> {
    Ok(db
        .conn()
        .query_row(
            "SELECT id FROM mods WHERE index_id = ?1 ORDER BY added_at LIMIT 1",
            [index_id],
            |r| r.get(0),
        )
        .optional()?)
}
