//! The player's notes: one text per game, shared by all its versions, and
//! one per mod, shared by its variants and worlds. They stay when the game
//! or mod is removed, and are there again when it's added again.

use rusqlite::{OptionalExtension, params};

use crate::db::Db;
use crate::error::Result;
use crate::library::now;
use crate::profiles::{self, Profile};

/// What the notes of a profile are filed under.
fn subject(profile: &Profile) -> String {
    match &profile.mod_id {
        Some(id) => format!("mod:{id}"),
        None => format!("game:{}", profile.game_id),
    }
}

/// The notes on a profile's game or mod; empty without any.
pub fn get(db: &Db, profile_id: &str) -> Result<String> {
    let (profile, _) = profiles::get(db, profile_id)?;
    Ok(db
        .conn()
        .query_row(
            "SELECT text FROM notes WHERE subject = ?1",
            [subject(&profile)],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_default())
}

/// Stores the notes on a profile's game or mod; blank ones are forgotten.
pub fn set(db: &Db, profile_id: &str, text: &str) -> Result<()> {
    let (profile, _) = profiles::get(db, profile_id)?;
    let subject = subject(&profile);
    if text.trim().is_empty() {
        db.conn()
            .execute("DELETE FROM notes WHERE subject = ?1", [subject])?;
    } else {
        db.conn().execute(
            "INSERT INTO notes (subject, text, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (subject) DO UPDATE
                 SET text = excluded.text, updated_at = excluded.updated_at",
            params![subject, text, now()],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two versions of Keen 4, a mod on one of them, and Keen 5.
    fn db() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.conn()
            .execute_batch(
                "INSERT INTO installs (id, game_id, label, source, path, added_at)
                     VALUES ('keen4-1', 'keen4', 'Keen 4', 'folder', '/a', 0),
                            ('keen4-2', 'keen4', 'Keen 4', 'folder', '/b', 0),
                            ('keen5-1', 'keen5', 'Keen 5', 'folder', '/c', 0);
                 INSERT INTO mods (id, game_id, name, authors, recipe_json, path, source, added_at)
                     VALUES ('mura', 'keen4', 'Mura', '[]', '\"episode\"', '/m', 'index', 0);
                 INSERT INTO profiles (id, install_id, mod_id, state_path, created_at)
                     VALUES ('keen4-1', 'keen4-1', NULL, '/a/state', 0),
                            ('keen4-2', 'keen4-2', NULL, '/b/state', 0),
                            ('keen5-1', 'keen5-1', NULL, '/c/state', 0),
                            ('mura', 'keen4-1', 'mura', '/m/state', 0);",
            )
            .unwrap();
        db
    }

    #[test]
    fn a_games_versions_share_their_notes_but_not_with_mods_or_other_games() {
        let db = db();
        assert_eq!(get(&db, "keen4-1").unwrap(), "");
        set(&db, "keen4-1", "Secret: Pyramid of the Forbidden\n").unwrap();
        set(&db, "mura", "Stuck in level 3").unwrap();
        assert_eq!(
            get(&db, "keen4-2").unwrap(),
            "Secret: Pyramid of the Forbidden\n"
        );
        assert_eq!(get(&db, "mura").unwrap(), "Stuck in level 3");
        assert_eq!(get(&db, "keen5-1").unwrap(), "");
        // The last text counts, whichever version it was written on.
        set(&db, "keen4-2", "Done").unwrap();
        assert_eq!(get(&db, "keen4-1").unwrap(), "Done");
    }

    #[test]
    fn blank_notes_are_forgotten() {
        let db = db();
        set(&db, "mura", "x").unwrap();
        set(&db, "mura", " \n").unwrap();
        assert_eq!(get(&db, "mura").unwrap(), "");
        let left: i64 = db
            .conn()
            .query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn a_mod_added_again_has_its_notes_back() {
        let db = db();
        set(&db, "mura", "Stuck in level 3").unwrap();
        db.conn()
            .execute_batch(
                "DELETE FROM profiles WHERE id = 'mura';
                 INSERT INTO profiles (id, install_id, mod_id, state_path, created_at)
                     VALUES ('mura-2', 'keen4-2', 'mura', '/m2/state', 1);",
            )
            .unwrap();
        assert_eq!(get(&db, "mura-2").unwrap(), "Stuck in level 3");
    }
}
