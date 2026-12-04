//! Mod Insight: what an installed mod holds and changes
//! (`.local/plans/mod-insight.md`). So far the file categories, which tell
//! level packs from other mods.

pub mod files;
mod stored;

pub use stored::{ContentsUpdated, refresh, refresh_pending, refresh_with_dependents};

/// Whether a mod's stored `contents_json` says it's a level pack.
pub fn stored_level_pack(json: Option<&str>) -> bool {
    stored::Stored::parse(json).is_some_and(|s| s.level_pack)
}
