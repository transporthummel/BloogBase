//! What the game calls the levels a profile's saves are in.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;

use super::maps::{LevelKind, kind_of};
use super::opened::Opened;
use super::parts::part_recipe;
use super::run::Run;
use crate::catalog::{Engine, Game};
use crate::db::Db;
use crate::error::Result;
use crate::patchfile::{Files, Target, targets};
use crate::recipe::Recipe;

/// What the game calls a level of a profile's saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SaveLevelName {
    /// The folder of the mod's part it belongs to, one of its save folders;
    /// `None` for the drive root.
    pub dir: Option<String>,
    pub number: u8,
    /// `None` only for a level 0 that is no world map and has no name.
    pub name: Option<String>,
    /// Whether it is the world map.
    pub world_map: bool,
}

/// The names of the levels the profile's saves can be in, as it is played
/// now.
pub fn level_names(db: &Db, profile_id: &str) -> Result<Vec<SaveLevelName>> {
    let opened = Opened::whole(db, profile_id, None)?;
    let (game, version) = (opened.game, opened.version);
    if game.engine == Engine::Vorticons {
        return Ok(Vec::new());
    }
    let dirs = opened.dirs();
    let mut out = names_in(game, opened.recipe(), &dirs, version, None);
    let parts = opened.layers.mod_layer.iter().flat_map(|m| &m.save_dirs);
    for part in parts {
        let inside: Vec<PathBuf> = dirs.iter().map(|d| d.join(&part.dir)).collect();
        let inside: Vec<&Path> = inside.iter().map(PathBuf::as_path).collect();
        if let Some(recipe) = part_recipe(game, &Files(&inside)) {
            out.extend(names_in(game, &recipe, &inside, version, Some(&part.dir)));
        }
    }
    Ok(out)
}

/// The names of the levels `recipe` plays from `dirs`. A launcher may name
/// several patch files with levels of their own, and a save doesn't tell
/// which it was made with: only names they agree on count, and level 0 is a
/// level only if it is in all of them.
pub(super) fn names_in(
    game: &Game,
    recipe: &Recipe,
    dirs: &[&Path],
    version: Option<&str>,
    part: Option<&str>,
) -> Vec<SaveLevelName> {
    let files = Files(dirs);
    let (patches, others): (Vec<Target>, Vec<Target>) = targets(game, recipe, &files)
        .into_iter()
        .partition(|t| matches!(t, Target::Patch(_)));
    let mut runs: Vec<Run> = patches
        .into_iter()
        .map(|t| Run::of(game, recipe, Some(t), &files, version))
        .collect();
    if runs.is_empty() {
        let other = others.into_iter().next();
        runs.push(Run::of(game, recipe, other, &files, version));
    }
    let mut world_map = false;
    let mut names = Vec::new();
    for run in &runs {
        let maps = run.maps(recipe, &files);
        let own = run.has_world_map(&maps);
        world_map |= own;
        names.push(
            maps.into_iter()
                .filter_map(|(n, (name, _))| Some((n, run.name_of(n, name, own)?)))
                .filter(|(_, name)| !name.trim().is_empty())
                .collect::<BTreeMap<u8, String>>(),
        );
    }
    let mut names = names.into_iter();
    let mut agreed = names.next().unwrap_or_default();
    for other in names {
        agreed.retain(|n, name| other.get(n) == Some(name));
    }
    let mut agreed: BTreeMap<u8, Option<String>> = agreed
        .into_iter()
        .map(|(n, name)| (n, Some(name.trim().to_string())))
        .collect();
    if !world_map {
        agreed.entry(0).or_default();
    }
    agreed
        .into_iter()
        .map(|(number, name)| SaveLevelName {
            dir: part.map(str::to_string),
            number,
            name,
            world_map: world_map && kind_of(game, number) == LevelKind::WorldMap,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;
    use crate::insight::report::tests::map;
    use crate::new_levels::galaxy::tests::map_files;
    use crate::source::testutil::write_folder;

    #[test]
    fn save_levels_have_the_names_all_patch_files_agree_on() {
        let tmp = tempfile::tempdir().unwrap();
        let (head, maps) = map_files(&[map(1, 1, "Border Village"), map(2, 1, "Slug Village")]);
        let pat = |name: &str| {
            format!("%ext ck4\n%version 1.4\n%maphead MAPHEAD.CK4\n%level.name 1\n{name}\n\n%end\n")
        };
        write_folder(
            tmp.path(),
            &[
                ("MAPHEAD.CK4", &head),
                ("GAMEMAPS.CK4", &maps),
                ("A.PAT", pat("The Attic").as_bytes()),
                ("B.PAT", pat("The Cellar").as_bytes()),
                ("ONE.BAT", b"ck4patch a.pat\r\n"),
                ("TWO.BAT", b"ck4patch a.pat\r\nck4patch b.pat\r\n"),
                ("CK4PATCH.EXE", b"MZ"),
            ],
        );
        let names = |file: &str| {
            let recipe = Recipe::Batch { file: file.into() };
            let game = catalog::game("keen4").unwrap();
            names_in(game, &recipe, &[tmp.path()], None, Some("KEEN"))
                .into_iter()
                .map(|l| (l.dir.unwrap(), l.number, l.name.unwrap()))
                .collect::<Vec<_>>()
        };
        let row = |n, name: &str| ("KEEN".to_string(), n, name.to_string());
        assert_eq!(
            names("ONE.BAT"),
            [row(1, "The Attic"), row(2, "Slug Village")]
        );
        assert_eq!(names("TWO.BAT"), [row(2, "Slug Village")]);
    }

    #[test]
    fn a_launchers_patch_file_goes_on_in_another() {
        let tmp = tempfile::tempdir().unwrap();
        let (head, maps) = map_files(&[map(1, 1, "Border Village"), map(2, 1, "Slug Village")]);
        write_folder(
            tmp.path(),
            &[
                ("MAPHEAD.CK4", &head),
                ("GAMEMAPS.CK4", &maps),
                ("MENU.EXE", b"KEEN.CK4\0RICK.CK4\0BOTH.CK4\0"),
                ("KEEN.CK4", b"%ext ck4\n%version 1.4\n"),
                ("RICK.CK4", b"%ext ck4\n%version 1.4\n"),
                (
                    "BOTH.CK4",
                    b"%maphead MAPHEAD.CK4\n%level.name 1\nThe Attic\n\n%end\n",
                ),
            ],
        );
        let menu = Recipe::Program {
            program: "MENU.EXE".into(),
            args: Vec::new(),
        };
        let game = catalog::game("keen4").unwrap();
        let names: Vec<_> = names_in(game, &menu, &[tmp.path()], None, None)
            .into_iter()
            .map(|l| (l.number, l.name.unwrap()))
            .collect();
        assert_eq!(
            names,
            [(1, "The Attic".to_string()), (2, "Slug Village".into())]
        );
    }
}
