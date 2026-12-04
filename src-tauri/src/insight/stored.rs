//! A mod's [`Contents`], kept with it in the database: found after an
//! install or update, and once after a start for mods that have none yet
//! or were classified by older rules. Listing profiles reads only what's
//! stored.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::files::{self, Contents, Layer, VERSION};
use crate::catalog;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::profiles::{self, Layers};
use crate::source::Source;

/// Sent after mods were classified in the background; their profiles now
/// say whether they're level packs.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct ContentsUpdated(pub u32);

/// What `contents_json` holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Stored {
    /// Of a mod with variants, the most any of them changes.
    #[serde(flatten)]
    pub contents: Contents,
    /// Every variant is one, so switching doesn't change the label.
    pub level_pack: bool,
    /// One of [`DECLARED_LEVEL_PACKS`], whatever its files say.
    #[serde(default)]
    pub declared: bool,
}

impl Stored {
    pub(crate) fn parse(json: Option<&str>) -> Option<Stored> {
        serde_json::from_str(json?).ok()
    }
}

/// Level packs their files don't tell, by their KeenWiki page as its URL
/// has it. Most bring the mod they're played with instead of being played
/// over it (A New Dope, A Christmas Mod, Yorphius II); the last with an
/// ending picture of its own and the tank robots aiming lower. DarkAle's is
/// a source mod that plays like a level pack; Fleex & Markeen's has a
/// title screen of its own and faster Shikadi Mines.
const DECLARED_LEVEL_PACKS: &[&str] = &[
    "A_New_Dope_Levelpack",
    "DarkAle%27s_New_Keen_5_Levelpack",
    "Fleex_%26_Markeen%27s_Keen_5_Level_Pack",
    "Keen_XMas_2010_Levelpack",
    "Yorphius_II_Level_Pack",
];

/// Whether the mod with the KeenWiki page `keenwiki_url` is one of
/// [`DECLARED_LEVEL_PACKS`].
pub(crate) fn declared_level_pack(keenwiki_url: Option<&str>) -> bool {
    keenwiki_url
        .and_then(|url| url.rsplit_once("/wiki/"))
        .is_some_and(|(_, page)| DECLARED_LEVEL_PACKS.contains(&page))
}

/// Classifies the mod `mod_id` and stores what it changes.
pub fn refresh(db: &Db, mod_id: &str) -> Result<()> {
    let profile_id: Option<String> = db
        .conn()
        .query_row("SELECT id FROM profiles WHERE mod_id = ?1", [mod_id], |r| {
            r.get(0)
        })
        .optional()?;
    let Some(profile_id) = profile_id else {
        return Ok(());
    };
    let (profile, layers) = profiles::get(db, &profile_id)?;
    let game = catalog::game(&profile.game_id)
        .ok_or_else(|| Error::NotFound(format!("game {}", profile.game_id)))?;
    let played: Vec<Layers> = if profile.variant_count == 0 {
        vec![layers]
    } else {
        crate::variants::definition(db, &profile_id)?
            .iter()
            .map(|v| profiles::get_as_variant(db, &profile_id, &v.id).map(|(_, l)| l))
            .collect::<Result<_>>()?
    };
    let mut stored: Option<Stored> = None;
    for layers in &played {
        let contents = classify(game, layers)?;
        stored = Some(match stored {
            None => Stored {
                contents,
                level_pack: contents.level_pack(),
                declared: false,
            },
            Some(s) => Stored {
                contents: s.contents.max(contents),
                level_pack: s.level_pack && contents.level_pack(),
                declared: false,
            },
        });
    }
    let keenwiki_url: Option<String> = db.conn().query_row(
        "SELECT keenwiki_url FROM mods WHERE id = ?1",
        [mod_id],
        |r| r.get(0),
    )?;
    if declared_level_pack(keenwiki_url.as_deref())
        && let Some(s) = &mut stored
    {
        s.level_pack = true;
        s.declared = true;
    }
    let json = stored.map(|s| serde_json::to_string(&s).expect("contents serialize"));
    db.conn().execute(
        "UPDATE mods SET contents_json = ?2, contents_version = ?3 WHERE id = ?1",
        params![mod_id, json, VERSION],
    )?;
    if let Some(s) = stored {
        tracing::info!("mod {mod_id} changes {:?}", s.contents);
    }
    Ok(())
}

/// [`refresh`], and the mods played over it, whose layers below changed
/// with it. A failure only costs the label, so it's logged, and the next
/// start tries again.
pub fn refresh_with_dependents(db: &Db, mod_id: &str) {
    let over = db
        .conn()
        .prepare("SELECT id FROM mods WHERE extends = ?1")
        .and_then(|mut s| {
            s.query_map([mod_id], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .unwrap_or_else(|e| {
            tracing::warn!("could not find the mods played over {mod_id}: {e}");
            Vec::new()
        });
    for id in std::iter::once(mod_id.to_string()).chain(over) {
        if let Err(e) = refresh(db, &id) {
            tracing::warn!("could not classify the files of mod {id}: {e}");
            let _ = db.conn().execute(
                "UPDATE mods SET contents_version = NULL WHERE id = ?1",
                [&id],
            );
        }
    }
}

/// Classifies the mods that weren't yet, or by older rules; how many.
/// One that fails is logged and tried again on the next start.
pub fn refresh_pending(db: &Db) -> Result<u32> {
    let pending: Vec<String> = db
        .conn()
        .prepare("SELECT id FROM mods WHERE contents_version IS NULL OR contents_version < ?1")?
        .query_map([VERSION], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut done = 0;
    for id in pending {
        match refresh(db, &id) {
            Ok(()) => done += 1,
            Err(e) => tracing::warn!("could not classify the files of mod {id}: {e}"),
        }
    }
    Ok(done)
}

/// What the mod of `layers` changes against the layers below it.
fn classify(game: &catalog::Game, layers: &Layers) -> Result<Contents> {
    let Some(m) = &layers.mod_layer else {
        return Ok(Contents::default());
    };
    let own = Source::open(&m.files)?;
    let below: Vec<Source> = m
        .base
        .iter()
        .chain(&layers.lower)
        .filter(|dir| dir.is_dir())
        .map(|dir| Source::open(dir))
        .collect::<Result<_>>()?;
    let below: Vec<Layer> = below
        .iter()
        .map(|s| Layer::new(s, ""))
        .collect::<Result<_>>()?;
    Ok(files::classify(
        game,
        &Layer::new(&own, "")?,
        &below,
        &m.recipe,
    ))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn some_level_packs_are_known_by_their_page() {
        for url in [
            "https://keenwiki.shikadi.net/wiki/A_New_Dope_Levelpack",
            "https://keenwiki.shikadi.net/wiki/DarkAle%27s_New_Keen_5_Levelpack",
            "https://keenwiki.shikadi.net/wiki/Fleex_%26_Markeen%27s_Keen_5_Level_Pack",
            "https://keenwiki.shikadi.net/wiki/Keen_XMas_2010_Levelpack",
            "https://keenwiki.shikadi.net/wiki/Yorphius_II_Level_Pack",
        ] {
            assert!(declared_level_pack(Some(url)), "{url}");
        }
        assert!(!declared_level_pack(Some(
            "https://keenwiki.shikadi.net/wiki/A_New_Dope"
        )));
        assert!(!declared_level_pack(None));
    }

    /// Classifies every mod installed in the data folder of debug builds,
    /// `.local/dev-data` (or `BLOOGBASE_DATA_DIR`), from a copy of its
    /// database, so nothing changes there. No mod may fail; prints what
    /// each changes, level packs first.
    ///
    /// `cargo test --lib insight::stored::tests::installed_mods -- --ignored --nocapture`
    #[test]
    #[ignore = "needs installed mods"]
    fn installed_mods() {
        let root = std::env::var_os("BLOOGBASE_DATA_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.local/dev-data"));
        let tmp = tempfile::tempdir().unwrap();
        for file in ["bloogbase.db", "bloogbase.db-wal", "bloogbase.db-shm"] {
            if root.join(file).is_file() {
                std::fs::copy(root.join(file), tmp.path().join(file)).unwrap();
            }
        }
        let db = Db::open_copy(&tmp.path().join("bloogbase.db"), &root).unwrap();
        let mods: Vec<(String, String)> = db
            .conn()
            .prepare("SELECT id, name FROM mods ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let mut failed = Vec::new();
        let mut lines = Vec::new();
        let started = std::time::Instant::now();
        for (id, name) in &mods {
            if let Err(e) = refresh(&db, id) {
                failed.push(format!("{id}: {e}"));
                continue;
            }
            let json: Option<String> = db
                .conn()
                .query_row("SELECT contents_json FROM mods WHERE id = ?1", [id], |r| {
                    r.get(0)
                })
                .unwrap();
            let Some(s) = Stored::parse(json.as_deref()) else {
                continue;
            };
            let c = s.contents;
            lines.push((
                !s.level_pack,
                format!(
                    "{:<5} {id} ({name}): levels {} graphics {} sound {} texts {} program {}",
                    if s.level_pack { "PACK" } else { "mod" },
                    c.levels,
                    c.graphics,
                    c.sound,
                    c.texts,
                    c.program
                ),
            ));
        }
        lines.sort();
        for (_, line) in &lines {
            eprintln!("{line}");
        }
        eprintln!(
            "{} mods, {} level packs, in {:?}",
            mods.len(),
            lines.iter().filter(|(mod_, _)| !mod_).count(),
            started.elapsed()
        );
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
