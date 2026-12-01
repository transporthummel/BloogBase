//! The index and the library: telling installed mods by their files, tying
//! them to their entry and keeping them in step with it, and the list of
//! index mods with what is installed of them.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, params_from_iter};
use serde::Serialize;
use specta::Type;

use crate::db::Db;
use crate::detect::sha256_hex;
use crate::error::Result;
use crate::launcher::Running;
use crate::library::now;
use crate::mods::{self, Curated};
use crate::paths::AppPaths;
use crate::source::{Source, split_dir};

use super::{Download, IndexEntry, ModIndex, NEW_FOR, fingerprint_sha256};

/// An index entry with what the library knows about it.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IndexMod {
    pub entry: IndexEntry,
    /// The installed mod made from this entry.
    pub mod_id: Option<String>,
    /// Installed, but the index has a different download now.
    pub update_available: bool,
    /// An update of the index brought it in the last [`NEW_FOR`] seconds.
    /// The first download of the index brings nothing new: everything is.
    pub new: bool,
}

/// The download of `entry` whose files the player's own folder or ZIP at
/// `path` has, unless it's the newest download itself, which installs as
/// that.
pub fn players_download(entry: &IndexEntry, path: &Path) -> Option<usize> {
    if path.is_file()
        && let (Some(d), Ok(data)) = (entry.downloads.first(), std::fs::read(path))
        && sha256_hex(&data).eq_ignore_ascii_case(&d.sha256)
    {
        return None;
    }
    let source = Source::open(path).ok()?;
    let files = source.files().ok()?;
    download_for_files(entry, &source, &files, &mut HashMap::new())
}

/// The download of `entry` whose files all sit in one folder of `source`
/// (`files`), byte for byte: those of its `fingerprint`, else its
/// `programs`. Other files beside them don't matter. `hashes` keeps what
/// was read, by path.
pub(super) fn download_for_files(
    entry: &IndexEntry,
    source: &Source,
    files: &[String],
    hashes: &mut HashMap<String, Option<String>>,
) -> Option<usize> {
    let mut hash = |rel: &str| -> Option<String> {
        hashes
            .entry(rel.to_string())
            .or_insert_with(|| source.read(rel).ok().map(|d| sha256_hex(&d)))
            .clone()
    };
    // The SHA-256 of each of `names` in `dir`, if all are there.
    let mut in_dir = |dir: &str, names: &mut dyn Iterator<Item = &String>| {
        names
            .map(|name| {
                let path = files.iter().find(|g| {
                    let (gd, gn) = split_dir(g);
                    gd == dir && gn.eq_ignore_ascii_case(name)
                })?;
                Some((name.clone(), hash(path)?))
            })
            .collect::<Option<Vec<(String, String)>>>()
    };
    let by_download = entry.downloads.iter().position(|d| {
        let first = match &d.fingerprint {
            Some(f) => f.files.first(),
            None => d.programs.keys().next(),
        };
        let Some(first) = first else {
            return false;
        };
        // The folders holding the first file are the candidates.
        files
            .iter()
            .filter(|f| split_dir(f).1.eq_ignore_ascii_case(first))
            .any(|f| {
                let dir = split_dir(f).0;
                match &d.fingerprint {
                    Some(fp) => in_dir(dir, &mut fp.files.iter())
                        .is_some_and(|h| fingerprint_sha256(&h).eq_ignore_ascii_case(&fp.sha256)),
                    None => in_dir(dir, &mut d.programs.keys()).is_some_and(|h| {
                        h.iter()
                            .zip(d.programs.values())
                            .all(|((_, h), sha)| h.eq_ignore_ascii_case(sha))
                    }),
                }
            })
    });
    // Or one variant's files, which are the newest download's (§9.7).
    by_download.or_else(|| {
        entry
            .variants
            .iter()
            .filter_map(|v| v.fingerprint.as_ref())
            .any(|fp| {
                let Some(first) = fp.files.first() else {
                    return false;
                };
                files
                    .iter()
                    .filter(|f| split_dir(f).1.eq_ignore_ascii_case(first))
                    .any(|f| {
                        in_dir(split_dir(f).0, &mut fp.files.iter()).is_some_and(|h| {
                            fingerprint_sha256(&h).eq_ignore_ascii_case(&fp.sha256)
                        })
                    })
            })
            .then_some(0)
    })
}

/// Ties installed mods that aren't tied to an entry to the one whose
/// download they were installed from: added from KeenWiki or a file, maybe
/// before the entry joined the index. Known by the archive's SHA-256, or by
/// the download's files among the mod's (in `paths.mods`), unless the
/// entry is installed already. An older download counts too, so the entry
/// offers the update. The entry's details replace what the mod brought
/// along ([`mods::tie_to_index`]). Mods tied already follow their entry's
/// `standalone`, so an entry can drop its game.
pub fn link_installed(index: &ModIndex, db: &Db, paths: &AppPaths) -> Result<()> {
    let entries = index.entries();
    for e in &entries {
        for (i, d) in e.downloads.iter().enumerate() {
            let found: Vec<String> = db
                .conn()
                .prepare(
                    "SELECT id FROM mods WHERE index_id IS NULL AND game_id = ?1
                     AND lower(archive_sha256) = lower(?2)",
                )?
                .query_map(params![e.game, d.sha256], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for mod_id in found {
                mods::tie_to_index(db, &mod_id, &Curated::new(e, i))?;
            }
        }
    }
    let untied: Vec<(String, String)> = db
        .conn()
        .prepare("SELECT id, game_id FROM mods WHERE index_id IS NULL ORDER BY added_at")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (mod_id, game_id) in untied {
        let candidates: Vec<&IndexEntry> = entries
            .iter()
            .filter(|e| {
                e.game == game_id
                    && (e.downloads.iter().any(Download::known_by_files)
                        || e.variants.iter().any(|v| v.fingerprint.is_some()))
            })
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let Ok(source) = Source::open(&paths.mods.join(&mod_id).join("files")) else {
            continue;
        };
        let Ok(files) = source.files() else {
            continue;
        };
        let mut hashes = HashMap::new();
        let found = candidates
            .into_iter()
            .find_map(|e| Some((e, download_for_files(e, &source, &files, &mut hashes)?)));
        if let Some((e, i)) = found
            && mods::find_by_index(db, &e.id)?.is_none()
        {
            mods::tie_to_index(db, &mod_id, &Curated::new(e, i))?;
        }
    }
    for e in &entries {
        mods::set_standalone(db, &e.id, e.needs_no_game(), e.standalone)?;
        mods::set_worlds(db, &e.id, e.worlds.as_ref())?;
        mods::set_save_dirs(db, &e.id, &e.save_dirs)?;
        mods::set_cover_from(db, &e.id, e.cover_from.as_ref())?;
    }
    Ok(())
}

/// Reinstalls the index mods whose entry names a `root` other than the one
/// they were installed from, from the archive they keep, with the entry's
/// download they are ([`mods::follow_root`]): copies installed before the
/// entry named it (decided 2026-11-19). A mod that runs, or whose
/// reinstall fails, stays as it is until the next check.
pub fn follow_roots(index: &ModIndex, db: &Db, paths: &AppPaths, running: &Running) -> Result<()> {
    for e in index.entries() {
        let Some(root) = &e.root else { continue };
        let found: Vec<(String, Option<String>)> = db
            .conn()
            .prepare("SELECT id, archive_sha256 FROM mods WHERE index_id = ?1 AND root IS NOT ?2")?
            .query_map(params![e.id, root], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let old_root = e
            .save_dirs
            .iter()
            .find(|d| d.old_root)
            .map(|d| d.dir.as_str());
        for (mod_id, sha) in found {
            let download = e.downloads.iter().position(|d| {
                sha.as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case(&d.sha256))
            });
            let Some(i) = download else {
                tracing::warn!(
                    "mod {mod_id} is no download of {}; left in its folder",
                    e.id
                );
                continue;
            };
            match mods::follow_root(paths, db, running, &mod_id, &Curated::new(&e, i), old_root) {
                Ok(true) => {}
                Ok(false) => tracing::info!("mod {mod_id} runs; it moves to its root later"),
                Err(err) => tracing::warn!("could not move mod {mod_id} to its root: {err}"),
            }
        }
    }
    Ok(())
}

/// An installed mod whose entry has variants it hasn't, or other ones:
/// its id, and the entry.
pub struct ToConvert {
    pub mod_id: String,
    pub entry: IndexEntry,
}

/// The installed index mods to turn into ones with their entry's variants
/// (§9.7, [`mods::convert_to_variants`]): those of the newest download, as
/// variants describe it; older ones get them with their update. Mods still
/// waiting to move to their entry's `root` wait for that.
pub fn variants_to_convert(index: &ModIndex, db: &Db) -> Result<Vec<ToConvert>> {
    let mut out = Vec::new();
    for e in index.entries() {
        if e.variants.is_empty() {
            continue;
        }
        let want = serde_json::to_string(&e.variants).expect("variants serialize");
        // Id, download, root, variants as installed.
        type Row = (String, Option<String>, Option<String>, Option<String>);
        let found: Vec<Row> = db
            .conn()
            .prepare(
                "SELECT id, archive_sha256, root, variants_json FROM mods WHERE index_id = ?1",
            )?
            .query_map([&e.id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (mod_id, sha, root, have) in found {
            let newest = sha
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case(&e.downloads[0].sha256));
            if !newest || (e.root.is_some() && root != e.root) || have.as_deref() == Some(&want) {
                continue;
            }
            out.push(ToConvert {
                mod_id,
                entry: e.clone(),
            });
        }
    }
    Ok(out)
}

/// Makes the installed index mods follow their entry's recipe and details,
/// for the download they are ([`mods::follow_entry`]). Mods still waiting
/// to move to their entry's `root` wait for that ([`follow_roots`]), and
/// those waiting for their entry's variants for those
/// ([`variants_to_convert`]): its recipe is the default's, not theirs.
pub fn follow_entries(
    index: &ModIndex,
    db: &Db,
    paths: &AppPaths,
    running: &Running,
) -> Result<()> {
    for e in index.entries() {
        let found: Vec<(String, Option<String>, Option<String>, bool)> = db
            .conn()
            .prepare(
                "SELECT id, archive_sha256, root, variants_json IS NOT NULL
                 FROM mods WHERE index_id = ?1",
            )?
            .query_map([&e.id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (mod_id, sha, root, has_variants) in found {
            if (e.root.is_some() && root != e.root) || (!e.variants.is_empty() && !has_variants) {
                continue;
            }
            let download = e.downloads.iter().position(|d| {
                sha.as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case(&d.sha256))
            });
            let Some(i) = download else { continue };
            if let Err(err) = mods::follow_entry(paths, db, running, &mod_id, &Curated::new(&e, i))
            {
                tracing::warn!("mod {mod_id} could not follow its entry: {err}");
            }
        }
    }
    Ok(())
}

/// The index entries with their install state.
pub fn list(index: &ModIndex, db: &Db) -> Result<Vec<IndexMod>> {
    let entries = index.entries();
    let appeared = index.lock().meta.appeared.clone();
    let t = now();
    let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
    let installed: Vec<(String, String, Option<String>)> = {
        let conn = db.conn();
        let marks = vec!["?"; ids.len()].join(",");
        let mut stmt = conn.prepare(&format!(
            "SELECT index_id, id, archive_sha256 FROM mods WHERE index_id IN ({marks})
             ORDER BY added_at"
        ))?;
        stmt.query_map(params_from_iter(&ids), |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<rusqlite::Result<_>>()?
    };
    Ok(entries
        .into_iter()
        .map(|entry| {
            let found = installed.iter().find(|(id, ..)| *id == entry.id);
            IndexMod {
                new: appeared.get(&entry.id).is_some_and(|at| t - at < NEW_FOR),
                mod_id: found.map(|(_, m, _)| m.clone()),
                update_available: found.is_some_and(|(.., sha)| {
                    sha.as_deref()
                        .is_none_or(|s| !s.eq_ignore_ascii_case(&entry.downloads[0].sha256))
                }),
                entry,
            }
        })
        .collect())
}
