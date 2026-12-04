//! Mod Insight: what an installed mod holds and changes
//! (`.local/plans/mod-insight.md`). So far the file categories, which tell
//! level packs from other mods.

pub mod files;
mod stored;

#[cfg(test)]
pub(crate) use stored::declared_level_pack;
pub use stored::{ContentsUpdated, refresh, refresh_pending, refresh_with_dependents};

/// Whether a mod's stored `contents_json` says it's a level pack; a source
/// mod is one only when declared one.
pub fn level_pack(json: Option<&str>, source_mod: bool) -> bool {
    stored::Stored::parse(json).is_some_and(|s| s.level_pack && (s.declared || !source_mod))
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
