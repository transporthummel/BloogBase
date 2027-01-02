//! Mod Insight: what an installed mod holds and changes
//! (`.local/plans/mod-insight.md`): the file categories, which tell level
//! packs from other mods, and what the "What's inside" page shows.

mod cutout;
pub mod export;
pub mod files;
mod keens;
mod looks;
mod maps;
mod opened;
mod parts;
mod patches;
pub mod pictures;
mod program;
mod report;
mod run;
mod save_names;
pub mod sounds;
mod sprites;
mod stored;
mod tables;
pub mod things;
mod tile_info;

pub use parts::any_level_in;
pub use report::{Insight, insight};
pub use save_names::{SaveLevelName, level_names};
#[cfg(test)]
pub(crate) use stored::declared_level_pack;
pub use stored::{
    ContentsUpdated, any_level, plan, refresh, refresh_pending, refresh_with_dependents,
};

/// Whether a mod's stored `contents_json` says it's a level pack; a source
/// mod is one only when declared one.
pub fn level_pack(json: Option<&str>, source_mod: bool) -> bool {
    stored::Stored::parse(json).is_some_and(|s| s.level_pack && (s.declared || !source_mod))
}

/// What "Only the new levels" keeps open in `variant` of the mod whose
/// stored `contents_json` is `json`, where it's offered for it; whether
/// it's a level pack isn't asked.
pub fn new_levels(
    json: Option<&str>,
    variant: Option<&str>,
) -> Option<crate::new_levels::NewLevels> {
    stored::Stored::parse(json)?.new_levels(variant).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_mod_is_a_level_pack_only_when_declared() {
        let found = r#"{"levels":2,"graphics":0,"sound":0,"texts":0,"program":0,"levelPack":true}"#;
        let declared = r#"{"levels":2,"graphics":3,"sound":0,"texts":0,"program":1,"levelPack":true,"declared":true}"#;
        assert!(level_pack(Some(found), false));
        assert!(!level_pack(Some(found), true));
        assert!(level_pack(Some(declared), true));
        assert!(!level_pack(None, false));
    }
}
