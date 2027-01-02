//! What a game or mod runs, and what that says about it: the program as
//! patched, and the patch file.

use std::fs;

use keen_graphics::maps::Maps;
use keen_graphics::titlemap;

use super::maps::{AllMaps, all_maps, dreams_maps, episode, has_world_map, vorticons};
use super::patches::{self, KnownPatch};
use super::sounds;
use super::tables::{Tables, tables};
use crate::catalog::{Engine, Game};
use crate::new_levels::{self, galaxy};
use crate::patchfile::{Files, Target, apply_writes, number, patch_text, targets, tokens};
use crate::recipe::Recipe;

/// What a recipe runs: the program as patched, and the patch file.
#[derive(Clone)]
pub(super) struct Run<'a> {
    pub game: &'a Game,
    /// The load image with the patches in, and as it was.
    pub image: Option<Vec<u8>>,
    pub original: Option<Vec<u8>>,
    pub release: Option<&'static galaxy::Release>,
    pub patch: Option<String>,
    pub directives: Vec<(String, String)>,
    /// It runs a program of the mod's own rather than the episode's.
    pub own_program: bool,
}

impl<'a> Run<'a> {
    pub fn new(game: &'a Game, recipe: &Recipe, files: &Files, version: Option<&str>) -> Run<'a> {
        // Of several, as a launcher names them, the first.
        let target = targets(game, recipe, files).into_iter().next();
        Run::of(game, recipe, target, files, version)
    }

    /// What running `target` of `recipe` runs, the episode without one.
    pub fn of(
        game: &'a Game,
        recipe: &Recipe,
        target: Option<Target>,
        files: &Files,
        version: Option<&str>,
    ) -> Run<'a> {
        let (exe, patch) = match target {
            Some(Target::Exe(exe)) => (Some(exe), None),
            Some(Target::Patch(path)) => {
                (files.episode_exe(game), patch_text(recipe, &path, files))
            }
            None => (files.episode_exe(game), None),
        };
        let episode = exe.is_none() || exe == files.episode_exe(game);
        let original = exe
            .and_then(|e| fs::read(e).ok())
            .and_then(|e| keen_graphics::load_image(&e).ok());
        let release = original
            .as_deref()
            .and_then(|i| galaxy::identify(&game.id, i));
        // Oddpie's `Clones.EXE` is `KEEN1.EXE` to the byte.
        let renamed = !episode
            && original
                .as_deref()
                .is_some_and(|i| new_levels::is_vorticons_release(game, i));
        // Patch files are made for these where the program doesn't tell.
        let version = release
            .and_then(|r| r.patch_version)
            .or(version)
            .unwrap_or(usual_version(game));
        let mut image = original.clone();
        if let (Some(image), Some(text)) = (&mut image, &patch) {
            apply_writes(image, text, files, version);
        }
        let directives = patch
            .as_deref()
            .map(|text| galaxy::directives(text, version))
            .unwrap_or_default();
        if let (Engine::Dreams, Some(image)) = (game.engine, &mut image) {
            write_dreams_tables(image, &directives, files);
        }
        Run {
            game,
            own_program: patch.is_none() && !episode && !renamed,
            image,
            original,
            release,
            patch,
            directives,
        }
    }

    /// The level of Keen 4-6 whose map is the high score screen's.
    pub fn high_scores(&self) -> Option<u8> {
        let original = self.original.as_deref().unwrap_or_default();
        let image = self.image.as_deref().unwrap_or_default();
        (self.game.engine == Engine::Galaxy)
            .then(|| galaxy::high_scores(&self.game.id, original, image) as u8)
    }

    /// Whether its program isn't the game's, patched or not.
    pub fn is_source_mod(&self) -> bool {
        self.own_program && self.release.is_none()
    }

    /// The tables for it: its game's, or a source mod's own; `None` for one
    /// whose numbers aren't known.
    pub fn tables(&self, recipe: &Recipe, files: &Files) -> Option<&'static Tables> {
        tables(match self.is_source_mod() {
            true => new_levels::own_things(self.game, recipe, files)?,
            false => &self.game.id,
        })
    }

    /// The sounds and music it plays; `own`: the files of the mod with them.
    pub fn sounds(&self, files: &Files, own: &[String]) -> Option<sounds::Found> {
        let images = [self.image.as_deref(), self.original.as_deref()];
        sounds::read(self.game, files, images, self.named("audio"), own)
    }

    /// The first word after the directive `name`.
    fn named(&self, name: &str) -> Option<String> {
        named_in(&self.directives, name)
    }

    pub fn count(&self, name: &str) -> u32 {
        self.directives.iter().filter(|(n, _)| n == name).count() as u32
    }

    pub fn known_patches(&self) -> (Vec<KnownPatch>, u32) {
        let writes: Vec<&str> = self
            .directives
            .iter()
            .filter(|(name, _)| name == "patch")
            .map(|(_, rest)| rest.as_str())
            .collect();
        patches::known(
            &self.game.id,
            self.original.as_deref().unwrap_or_default(),
            self.image.as_deref().unwrap_or_default(),
            &writes,
        )
    }

    pub fn maps(&self, recipe: &Recipe, files: &Files) -> AllMaps {
        match self.game.engine {
            Engine::Vorticons => vorticons(self.game, recipe, files),
            Engine::Galaxy => self.galaxy(files).unwrap_or_default(),
            Engine::Dreams => self.dreams(files).unwrap_or_default(),
        }
    }

    fn galaxy(&self, files: &Files) -> Option<AllMaps> {
        let read = |name: &str| fs::read(files.find(name)?).ok();
        let ext = format!("CK{}", episode(self.game));
        let data = self
            .named("gamemaps")
            .and_then(|n| read(&n))
            .or_else(|| read(&format!("GAMEMAPS.{ext}")).filter(|_| !self.own_program));
        let Some(data) = data else {
            return self.own_maps(files);
        };
        let linked = |image: &Option<Vec<u8>>| {
            let at = self.release?.maphead;
            Some(image.as_ref()?.get(at..)?.to_vec())
        };
        let new = |head: Option<Vec<u8>>| Maps::new(&head?, data.clone());
        // Skater Squirrel patches the mark its runs start with into the
        // header after loading it.
        let tag = |image: &Option<Vec<u8>>| Some(linked(image)?.get(..2)?.to_vec());
        let patched_tag = tag(&self.image).filter(|t| Some(t) != tag(&self.original).as_ref());
        let named_head = self
            .named("maphead")
            .and_then(|n| read(&n))
            .map(|mut head| {
                if let (Some(tag), Some(start)) = (&patched_tag, head.get_mut(..2)) {
                    start.copy_from_slice(tag);
                }
                head
            });
        // The one that reads the most maps, the first of those: a header
        // that belongs to other maps leads to a few by chance.
        let mut best: Option<(usize, AllMaps)> = None;
        let candidates = [
            new(named_head),
            // The header as a program part, which holds it whole.
            self.named("ckmhead.obj")
                .and_then(|n| read(&n))
                .and_then(|object| Maps::find(&object, &data)),
            new(linked(&self.image)),
            new(linked(&self.original)),
            self.image.as_deref().and_then(|i| Maps::find(i, &data)),
            new(read(&format!("MAPHEAD.{ext}"))),
        ];
        for maps in candidates.into_iter().flatten() {
            let all = all_maps(&maps);
            if !all.is_empty() && best.as_ref().is_none_or(|(n, _)| all.len() > *n) {
                best = Some((all.len(), all));
            }
        }
        best.map(|(_, all)| all)
    }

    /// The maps a source mod's program opens under names of its own:
    /// `GAMEMAPS.CKS`, `MAPTEMP.CKS` with its `MAPHEAD.CKS`, or `KDGOLD.MAP`.
    fn own_maps(&self, files: &Files) -> Option<AllMaps> {
        let image = self.image.as_deref()?;
        let names = files.names();
        let read = |name: &str| fs::read(files.find(name)?).ok();
        let split = |name: &str| {
            let upper = name.to_ascii_uppercase();
            let (stem, ext) = upper.split_once('.').unwrap_or((&upper, ""));
            (stem.to_string(), ext.to_string())
        };
        // A program started by a menu may be the one that names them.
        names.iter().find_map(|name| {
            let (stem, ext) = split(name);
            let unpacked = stem == "MAPTEMP";
            if ext == "MAP" {
                let data = read(name)?;
                return dreams_maps(image, &data)
                    .or_else(|| Maps::find(image, &data).map(|m| all_maps(&m)));
            }
            if !unpacked && stem != "GAMEMAPS" {
                return None;
            }
            let data = read(name)?;
            let head = read(&format!("MAPHEAD.{ext}")).or_else(|| read(&format!("MAPTHEAD.{ext}")));
            let maps = match head {
                Some(head) if unpacked => Maps::new_unpacked(&head, data),
                Some(head) => Maps::new(&head, data),
                None => Maps::find(image, &data),
            }?;
            Some(all_maps(&maps)).filter(|all| !all.is_empty())
        })
    }

    /// Where the map header of Keen Dreams is in its program.
    pub fn dreams_head(&self, files: &Files) -> Option<usize> {
        titlemap::head_at(self.image.as_deref()?, &dreams_data(files)?)
    }

    fn dreams(&self, files: &Files) -> Option<AllMaps> {
        let data = dreams_data(files)?;
        [&self.image, &self.original]
            .into_iter()
            .flatten()
            .find_map(|image| dreams_maps(image, &data))
    }

    /// The name the game shows for level `n`: the patch file's, else the
    /// program's.
    fn level_name(&self, n: u8) -> Option<String> {
        galaxy::level_name(&self.directives, n.into())
            .or_else(|| galaxy::program_name(self.image.as_deref()?, self.release?.names, n.into()))
    }

    /// [`Self::level_name`], else what the level editor has, `edited`. Where
    /// level 0 is no world map, that goes before the name of the game's own
    /// world map, which the program may still have.
    pub fn name_of(&self, n: u8, edited: Option<String>, world_map: bool) -> Option<String> {
        let name = self.level_name(n);
        let edited = edited.filter(|e| !e.trim().is_empty());
        let left_over = || {
            let old =
                galaxy::program_name(self.original.as_deref()?, self.release?.names, n.into());
            Some(old == name)
        };
        if n == 0 && !world_map && edited.is_some() && left_over() == Some(true) {
            return edited;
        }
        name.or(edited)
    }

    /// [`has_world_map`]; a source mod's program may mark entrances in a way
    /// of its own (Keen Dreams Gold Edition).
    pub fn has_world_map(&self, maps: &AllMaps) -> bool {
        self.is_source_mod() || has_world_map(self.game, maps)
    }

    /// What `%level.entry` has the game say on entering level `n`.
    pub fn entry(&self, n: u8) -> Option<String> {
        self.directives
            .iter()
            .filter(|(name, _)| name == "level.entry")
            .filter_map(|(_, rest)| {
                let (number_, text) = rest.trim_start().split_once(char::is_whitespace)?;
                // Some spell the line breaks out.
                (number(number_)? == u32::from(n))
                    .then(|| galaxy::one_line(&text.replace("\\n", " ")))
            })
            .rfind(|text| !text.is_empty())
    }

    /// The texts `%patch` lines write, each once.
    pub fn texts(&self) -> Vec<String> {
        let mut texts: Vec<String> = Vec::new();
        for (_, rest) in self.directives.iter().filter(|(n, _)| n == "patch") {
            let strings: Vec<String> = tokens(rest)
                .iter()
                .filter_map(|t| t.strip_prefix('"'))
                .map(|t| t.strip_suffix('"').unwrap_or(t).trim().to_string())
                .filter(|t| !t.is_empty())
                .collect();
            let text = strings.join("\n").replace("\\n", "\n");
            // Not a file's name, nor padding or a letter or two.
            let file = text.contains('.') && !text.contains(char::is_whitespace);
            let letters = text.chars().filter(|c| c.is_alphabetic()).count();
            if letters >= 3 && !file && !texts.contains(&text) {
                texts.push(text);
            }
        }
        texts
    }

    /// The tool its patch file says it was written with.
    pub fn tool(&self) -> Option<String> {
        let line = self
            .patch
            .as_deref()?
            .lines()
            .filter(|l| l.trim_start().starts_with('#'))
            .map(str::to_ascii_lowercase)
            .find(|l| l.contains("created with abiathar") || l.contains("abiathar-generated"))?;
        let version = line
            .split_whitespace()
            .filter_map(|w| w.strip_prefix('v'))
            .find(|w| w.starts_with(|c: char| c.is_ascii_digit()));
        Some(match version {
            Some(v) => format!("Abiathar {v}"),
            None => "Abiathar".into(),
        })
    }
}

/// What patch files call the release mods are usually made for.
pub(super) fn usual_version(game: &Game) -> &'static str {
    match game.engine {
        Engine::Vorticons => "1.31",
        Engine::Galaxy => "1.4",
        Engine::Dreams => "1.13",
    }
}

/// The first word after the directive `name`.
fn named_in(directives: &[(String, String)], name: &str) -> Option<String> {
    let (_, rest) = directives.iter().find(|(n, _)| n == name)?;
    let word = tokens(rest).into_iter().next()?;
    Some(word.trim_matches('"').to_string())
}

/// Writes the files `%maphead` and `%tileinfo` name into Keen Dreams' load
/// image, where the patcher does: the map header table over the game's own,
/// the tile properties after it.
fn write_dreams_tables(image: &mut [u8], directives: &[(String, String)], files: &Files) {
    let read = |name| fs::read(files.find(&named_in(directives, name)?)?).ok();
    let tables = [
        (0, read("maphead")),
        (titlemap::MAP_HEAD_LEN, read("tileinfo")),
    ];
    if tables.iter().all(|(_, table)| table.is_none()) {
        return;
    }
    let Some(head) = dreams_data(files).and_then(|maps| titlemap::head_at(image, &maps)) else {
        return;
    };
    for (after, table) in tables {
        let Some(table) = table else { continue };
        if let Some(to) = image.get_mut(head + after..head + after + table.len()) {
            to.copy_from_slice(&table);
        }
    }
}

fn dreams_data(files: &Files) -> Option<Vec<u8>> {
    ["KDREAMS.MAP", "GAMEMAPS.KDR", "KDGOLD.MAP"]
        .iter()
        .find_map(|n| fs::read(files.find(n)?).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::testutil::write_folder;

    /// As Keen Meets the Meats: the patcher loads the map header table and
    /// the tile properties from files, over those of the game.
    #[test]
    fn tables_a_keen_dreams_patch_loads() {
        let tmp = tempfile::tempdir().unwrap();
        // The game's table has a map at 8, the mod's at 20.
        let head = |at: i32| {
            let mut head = vec![0u8; titlemap::MAP_HEAD_LEN];
            head[..2].copy_from_slice(&[0xCD, 0xAB]);
            head[2..6].copy_from_slice(&at.to_le_bytes());
            head
        };
        write_folder(
            tmp.path(),
            &[
                ("KDREAMS.MAP", &[0; 64]),
                ("MAPHEAD.KDR", &head(20)),
                ("NEW.TLI", &[7; 10]),
            ],
        );
        let dirs = [tmp.path()];
        let files = Files(&dirs);
        let game = [vec![0x55; 16], head(8), vec![1; 20]].concat();
        let patched = |patch: &str| {
            let mut image = game.clone();
            write_dreams_tables(&mut image, &galaxy::directives(patch, "1.13"), &files);
            image
        };
        assert_eq!(
            patched("%ext kdr\n%version 1.13\n%maphead MAPHEAD.KDR\n%tileinfo NEW.TLI # own\n"),
            [vec![0x55; 16], head(20), vec![7; 10], vec![1; 10]].concat()
        );
        assert_eq!(patched("%ext kdr\n%maphead GONE.KDR\n"), game);
    }
}
