//! Mods whose own menu starts whole games in folders of their own, as Revival
//! of Bliss.

use std::collections::BTreeSet;
use std::path::Path;

use super::opened::played_dirs;
use super::stored;
use crate::catalog::Game;
use crate::new_levels;
use crate::patchfile::{Files, targets};
use crate::profiles::{self, Layers};
use crate::recipe::{self, Recipe};

/// The parts of a mod whose own menu starts whole games in folders of their
/// own, the index entry's `saveDirs`, each by its folder and as a mod by
/// itself. Empty for a mod whose recipe tells what it runs from `dirs`, its
/// files. A part without a program is left out: Revival of Bliss's epilogue
/// is only written by its menu, into the profile's `state/`, once the
/// password is entered.
pub(super) fn parts(game: &Game, layers: &Layers, dirs: &[&Path]) -> Vec<(String, Layers)> {
    let Some(m) = &layers.mod_layer else {
        return Vec::new();
    };
    if m.save_dirs.is_empty() || !targets(game, &m.recipe, &Files(dirs)).is_empty() {
        return Vec::new();
    }
    let part = |dir: &str| {
        let upper = layers.upper.join(dir);
        [m.files.join(dir), upper.clone()]
            .into_iter()
            .find_map(|files| {
                let own = [files.as_path()];
                let own = Files(&own);
                own.episode_exe(game)?;
                Some(Layers {
                    lower: None,
                    upper: upper.clone(),
                    mod_layer: Some(profiles::ModLayer {
                        recipe: part_recipe(game, &own)?,
                        files,
                        base: None,
                        save_dirs: Vec::new(),
                    }),
                })
            })
    };
    m.save_dirs
        .iter()
        .filter_map(|d| Some((d.dir.clone(), part(&d.dir)?)))
        .collect()
}

/// What the whole game in `files`, the folder of a mod's part, runs with: the
/// one patch file there, if there is any; `None` for several.
pub(super) fn part_recipe(game: &Game, files: &Files) -> Option<Recipe> {
    let names = files.names();
    let patches: BTreeSet<String> = names
        .iter()
        .filter(|n| recipe::has_ext(n, "PAT"))
        .map(|n| n.to_ascii_uppercase())
        .collect();
    let patcher = names
        .into_iter()
        .find(|n| recipe::patcher_game(n) == Some(game.id.as_str()));
    match patches.first() {
        Some(patch) if patches.len() == 1 => Some(Recipe::Patch {
            patcher: patcher.unwrap_or_default(),
            patch: patch.clone(),
            args: Vec::new(),
        }),
        Some(_) => None,
        None => Some(Recipe::Episode),
    }
}

/// How a level of the mod's part in the folder `part` starts on its own, past
/// the mod's menu. `None` where its files are in the profile's `state/`, over
/// those a launch can change.
pub fn any_level_in(game: &Game, layers: &Layers, part: &str) -> Option<new_levels::Run> {
    let dirs = played_dirs(layers, true, false);
    let (dir, inside) = parts(game, layers, &dirs)
        .into_iter()
        .find(|(dir, _)| dir == part)?;
    let m = inside.mod_layer.as_ref()?;
    let written = [inside.upper.as_path()];
    let written = Files(&written);
    let changed = match &m.recipe {
        Recipe::Patch { patch, .. } => written.find(patch).is_some(),
        _ => written.episode_exe(game).is_some(),
    };
    if changed || m.files == inside.upper {
        return None;
    }
    let recipe = m.recipe.clone();
    let mut run = stored::any_level(game, &inside, true)?;
    run.part = Some((dir, recipe));
    Some(run)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use super::*;
    use crate::catalog;
    use crate::insight::report::tests::layers;
    use crate::source::testutil::write_folder;

    /// As Revival of Bliss: a menu in the root starts whole games in folders,
    /// one of which it only writes into `state/` once it's unlocked.
    #[test]
    fn whole_games_in_folders_are_parts() {
        let tmp = tempfile::tempdir().unwrap();
        let own: [(&str, &[u8]); 6] = [
            ("PLAY.BAT", b"MKLAUNCH.EXE"),
            ("MKLAUNCH.EXE", b"MZ"),
            ("KEEN/KEEN4E.EXE", b"MZ"),
            ("KEEN/CK4PATCH.EXE", b"MZ"),
            ("KEEN/A.PAT", b"%ext ck4"),
            ("CRAIG/KEEN4E.EXE", b"MZ"),
        ];
        let mut layers = layers(tmp.path(), &own, &[], "");
        layers.lower = None;
        layers.upper = tmp.path().join("state");
        let m = layers.mod_layer.as_mut().unwrap();
        m.recipe = Recipe::Batch {
            file: "PLAY.BAT".into(),
        };
        m.save_dirs = ["KEEN", "CRAIG", "FUTURE"]
            .map(|dir| crate::mod_index::SaveDir {
                dir: dir.into(),
                name: dir.into(),
                old_root: false,
                translations: BTreeMap::new(),
            })
            .into();
        let game = catalog::game("keen4").unwrap();
        let root = tmp.path().join("own");
        let found = |layers: &Layers| -> Vec<(String, PathBuf, Recipe)> {
            parts(game, layers, &[&root])
                .into_iter()
                .map(|(dir, l)| (dir, l.mod_layer.unwrap()))
                .map(|(dir, m)| (dir, m.files, m.recipe))
                .collect()
        };
        let patched = Recipe::Patch {
            patcher: "CK4PATCH.EXE".into(),
            patch: "A.PAT".into(),
            args: Vec::new(),
        };
        let mut expected = vec![
            ("KEEN".to_string(), root.join("KEEN"), patched),
            ("CRAIG".to_string(), root.join("CRAIG"), Recipe::Episode),
        ];
        assert_eq!(found(&layers), expected);
        let epilogue = layers.upper.join("FUTURE");
        write_folder(&epilogue, &[("KEEN4E.EXE", b"MZ")]);
        expected.push(("FUTURE".into(), epilogue, Recipe::Episode));
        assert_eq!(found(&layers), expected);
        // Its files are the player's, over those a start could change.
        assert!(any_level_in(game, &layers, "FUTURE").is_none());
        // A mod that says what it runs has none.
        layers.mod_layer.as_mut().unwrap().recipe = Recipe::Episode;
        write_folder(&root, &[("KEEN4E.EXE", b"MZ")]);
        assert_eq!(found(&layers), []);
    }
}
