//! Key/value settings stored in the database.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::db::Db;
use crate::error::Result;

/// Set once the user finished or skipped the setup wizard.
pub const SETUP_COMPLETED: &str = "setup.completed";
/// The wizard step to resume at after an interruption or restart.
const SETUP_STEP: &str = "setup.step";

pub fn get(db: &Db, key: &str) -> Result<Option<String>> {
    Ok(db
        .conn()
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()?)
}

pub fn delete(db: &Db, key: &str) -> Result<()> {
    db.conn()
        .execute("DELETE FROM settings WHERE key = ?1", [key])?;
    Ok(())
}

pub fn set(db: &Db, key: &str, value: &str) -> Result<()> {
    db.conn().execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// The choices on the settings page. Deleting them puts back their defaults.
/// What the app only remembers (the wizard, the news, offers answered, a mod's
/// last world options) isn't among them.
const PREFERENCES: &[&str] = &[
    crate::app_window::START_FULLSCREEN,
    crate::backups::AUTO_KEY,
    crate::controller::CHOSEN,
    crate::controller::SOUNDS,
    crate::dosconf::FULLSCREEN_KEY,
    crate::dosconf::CRT_KEY,
    crate::dosconf::VSYNC_KEY,
    crate::dosconf::INACTIVE_KEY,
    crate::dosconf::LEGACY_PC_KEY,
    crate::dosconf::ROOM_SOUND_KEY,
    crate::firing::SETTING_KEY,
    crate::game_settings::SETTING_KEY,
    crate::notice::SETTING_KEY,
];

/// Puts every choice on the settings page back to its default, except how many
/// backups to keep: a lower number would delete backups at the next one.
pub fn reset_preferences(db: &Db) -> Result<()> {
    for key in PREFERENCES {
        delete(db, key)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    /// The user finished or skipped the setup wizard.
    pub completed: bool,
    /// Games were imported (e.g. before the wizard existed, or by it).
    pub has_installs: bool,
    /// The wizard step to resume at; `None` when it isn't running.
    pub step: Option<String>,
}

pub fn setup_status(db: &Db) -> Result<SetupStatus> {
    let installs: i64 = db
        .conn()
        .query_row("SELECT COUNT(*) FROM installs", [], |r| r.get(0))?;
    Ok(SetupStatus {
        completed: get(db, SETUP_COMPLETED)?.is_some(),
        has_installs: installs > 0,
        step: get(db, SETUP_STEP)?,
    })
}

pub fn set_setup_step(db: &Db, step: Option<&str>) -> Result<()> {
    match step {
        Some(step) => set(db, SETUP_STEP, step),
        None => delete(db, SETUP_STEP),
    }
}

/// Takes the wizard's step along to the library in another data folder, so
/// the wizard goes on there after the restart.
pub fn copy_setup_step(from: &Db, to: &Db) -> Result<()> {
    set_setup_step(to, get(from, SETUP_STEP)?.as_deref())
}

const SEEN_INDEX_MODS: &str = "news.seenIndexMods";
const OFFERED_MOD_UPDATES: &str = "news.offeredModUpdates";

/// What the news dialog on start knows already about the mod list. Kept with
/// the library, so a new data folder starts afresh.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IndexNews {
    /// The entries known already; `None` before the list first loaded.
    pub seen: Option<Vec<String>>,
    /// Updates of installed mods offered already, as `<entry id>@<download url>`.
    pub offered: Vec<String>,
}

fn list(db: &Db, key: &str) -> Result<Option<Vec<String>>> {
    // A damaged value just means starting over.
    Ok(get(db, key)?.map(|v| serde_json::from_str(&v).unwrap_or_default()))
}

pub fn index_news(db: &Db) -> Result<IndexNews> {
    Ok(IndexNews {
        seen: list(db, SEEN_INDEX_MODS)?,
        offered: list(db, OFFERED_MOD_UPDATES)?.unwrap_or_default(),
    })
}

pub fn set_index_news(db: &Db, news: &IndexNews) -> Result<()> {
    if let Some(seen) = &news.seen {
        set(
            db,
            SEEN_INDEX_MODS,
            &serde_json::to_string(seen).expect("strings serialize"),
        )?;
    }
    set(
        db,
        OFFERED_MOD_UPDATES,
        &serde_json::to_string(&news.offered).expect("strings serialize"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_set_overwrite() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(get(&db, "k").unwrap(), None);
        set(&db, "k", "a").unwrap();
        set(&db, "k", "b").unwrap();
        assert_eq!(get(&db, "k").unwrap().as_deref(), Some("b"));
    }

    #[test]
    fn setup_status_reflects_completion_and_library() {
        let db = Db::open_in_memory().unwrap();
        let st = setup_status(&db).unwrap();
        assert!(!st.completed && !st.has_installs);
        db.conn()
            .execute(
                "INSERT INTO installs (id, game_id, label, source, path, added_at)
                 VALUES ('keen4-1', 'keen4', 'x', 'folder', '/x', 0)",
                [],
            )
            .unwrap();
        set(&db, SETUP_COMPLETED, "1").unwrap();
        let st = setup_status(&db).unwrap();
        assert!(st.completed && st.has_installs);
    }

    #[test]
    fn index_news_round_trip() {
        let db = Db::open_in_memory().unwrap();
        let empty = index_news(&db).unwrap();
        assert_eq!(
            empty,
            IndexNews {
                seen: None,
                offered: vec![]
            }
        );
        let news = IndexNews {
            seen: Some(vec!["a".into(), "b".into()]),
            offered: vec!["a@https://example.org/a.zip".into()],
        };
        set_index_news(&db, &news).unwrap();
        assert_eq!(index_news(&db).unwrap(), news);
    }

    #[test]
    fn reset_puts_back_the_defaults_and_keeps_what_is_remembered() {
        let db = Db::open_in_memory().unwrap();
        crate::app_window::set_start_fullscreen(&db, true).unwrap();
        crate::firing::set_enabled(&db, false).unwrap();
        crate::notice::set_enabled(&db, false).unwrap();
        crate::controller::set_chosen(&db, Some(crate::controller::Controller::Xbox)).unwrap();
        crate::controller::set_sounds(&db, crate::controller::PadSounds::Off).unwrap();
        let mut options = crate::dosconf::options(&db).unwrap();
        options.crt = !options.crt;
        crate::dosconf::set_options(&db, &options).unwrap();
        crate::backups::set_settings(
            &db,
            &crate::backups::BackupSettings {
                auto: false,
                keep: 30,
            },
        )
        .unwrap();
        let game = crate::game_settings::GameSettings {
            music: Some(false),
            ..Default::default()
        };
        crate::game_settings::set(&db, &game).unwrap();
        set(&db, SETUP_COMPLETED, "1").unwrap();
        set_setup_step(&db, Some("storage")).unwrap();

        reset_preferences(&db).unwrap();

        assert!(!crate::app_window::start_fullscreen(&db).unwrap());
        assert!(crate::firing::enabled(&db).unwrap());
        assert!(crate::notice::enabled(&db).unwrap());
        assert_eq!(crate::controller::chosen(&db).unwrap(), None);
        assert_eq!(
            crate::controller::sounds(&db).unwrap(),
            crate::controller::PadSounds::Medium
        );
        assert_eq!(
            crate::dosconf::options(&db).unwrap(),
            crate::dosconf::DisplayOptions::default()
        );
        let backups = crate::backups::get_settings(&db).unwrap();
        assert!(backups.auto);
        // A lower number would cost the player backups.
        assert_eq!(backups.keep, 30);
        assert_eq!(
            crate::game_settings::get(&db).unwrap(),
            crate::game_settings::GameSettings::default()
        );
        let st = setup_status(&db).unwrap();
        assert!(st.completed);
        assert_eq!(st.step.as_deref(), Some("storage"));
    }

    #[test]
    fn setup_step_is_kept_and_taken_along() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(setup_status(&db).unwrap().step, None);
        set_setup_step(&db, Some("storage")).unwrap();
        let other = Db::open_in_memory().unwrap();
        copy_setup_step(&db, &other).unwrap();
        assert_eq!(
            setup_status(&other).unwrap().step.as_deref(),
            Some("storage")
        );
        set_setup_step(&db, None).unwrap();
        assert_eq!(setup_status(&db).unwrap().step, None);
    }
}
