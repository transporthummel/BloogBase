//! A profile's game or mod, opened to read what is in it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use keen_graphics::graphics::Graphics;
use keen_graphics::{Image, tiles};

use super::files::{Changes, Contents};
use super::maps::{AllMaps, LevelKind, Map, change, entrances, is_blank, is_leftover, kind_of};
use super::parts::{any_level_in, parts};
use super::program::Program;
use super::run::{Run, usual_version};
use super::{sounds, stored};
use crate::catalog::{self, Engine, Game};
use crate::covers;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::new_levels;
use crate::patchfile::Files;
use crate::profiles::{self, Layers};
use crate::recipe::Recipe;

/// A level as [`Opened::draw_each`] hands it over, and what it's made of.
pub(super) struct Drawn<'a> {
    pub number: u8,
    pub image: Image,
    pub colors: &'a covers::Colors,
    pub map: &'a Map,
    pub tiles: &'a tiles::Tiles,
}

/// The profile's game or mod, ready to read.
pub(super) struct Opened {
    pub game: &'static Game,
    pub layers: Layers,
    /// The mod plays without the copy's files.
    pub own_files: bool,
    /// What the world played runs, for a mod that generates its levels: they
    /// are in the profile's `state/`.
    world: Option<Recipe>,
    /// The mod generates its levels, whether a world is played or not.
    pub worlds: bool,
    pub version_id: Option<String>,
    /// What patch files call the game copy's version.
    pub version: Option<&'static str>,
    pub mod_id: Option<String>,
    /// The program whose graphics are the mod's, where it runs a menu.
    pub cover_program: Option<String>,
    /// As `Insight::parts`.
    pub parts: Vec<String>,
    /// How a level of the part starts on its own.
    pub start: Option<new_levels::Run>,
    /// What it runs, and what the files below it do; read once asked for.
    run: OnceLock<Run<'static>>,
    below: OnceLock<Run<'static>>,
}

impl Opened {
    /// As `variant` of it, or the one played. Of a mod whose menu starts whole
    /// games in folders of their own, the one in the folder `variant`, or the
    /// first: such mods have no variants.
    pub fn new(db: &Db, profile_id: &str, variant: Option<&str>) -> Result<Opened> {
        let opened = Opened::whole(db, profile_id, None)?;
        let mut parts = parts(opened.game, &opened.layers, &opened.dirs());
        if parts.is_empty() {
            return match variant {
                Some(_) => Opened::whole(db, profile_id, variant),
                None => Ok(opened),
            };
        }
        let names: Vec<String> = parts.iter().map(|(dir, _)| dir.clone()).collect();
        let at = match variant {
            Some(v) => names
                .iter()
                .position(|dir| dir == v)
                .ok_or_else(|| Error::NotFound(format!("part {v}")))?,
            None => 0,
        };
        Ok(Opened {
            start: any_level_in(opened.game, &opened.layers, &names[at]),
            layers: Layers {
                lower: opened.layers.lower,
                ..parts.swap_remove(at).1
            },
            parts: names,
            ..opened
        })
    }

    /// As [`Opened::new`], but such a mod is its root, which holds the menu.
    pub fn whole(db: &Db, profile_id: &str, variant: Option<&str>) -> Result<Opened> {
        let (profile, mut layers) = match variant {
            Some(v) => profiles::get_as_variant(db, profile_id, v)?,
            None => profiles::get(db, profile_id)?,
        };
        let game = catalog::game(&profile.game_id)
            .ok_or_else(|| Error::NotFound(format!("game {}", profile.game_id)))?;
        let (mut own_files, cover_program) = match &profile.mod_id {
            Some(id) => (
                crate::mods::own_files(db, id)?,
                crate::mods::cover_program(db, id)?,
            ),
            None => (false, None),
        };
        let version = game
            .versions
            .iter()
            .find(|v| Some(&v.id) == profile.version_id.as_ref())
            .and_then(|v| v.patch_version.as_deref());
        // A mod that brings the whole game plays on no copy; any of the game's
        // tells what is new in it.
        if profile.mod_id.is_some() && layers.lower.is_none() {
            layers.lower = any_copy(db, game)?;
            own_files = true;
        }
        Ok(Opened {
            worlds: profile.worlds,
            version_id: profile.version_id,
            mod_id: profile.mod_id,
            cover_program,
            ..Opened::from_folders(
                game,
                layers,
                own_files,
                crate::worlds::played(db, profile_id)?,
                version,
            )
        })
    }

    /// From the folders alone.
    pub fn from_folders(
        game: &'static Game,
        layers: Layers,
        own_files: bool,
        world: Option<Recipe>,
        version: Option<&'static str>,
    ) -> Opened {
        Opened {
            game,
            layers,
            own_files,
            world,
            worlds: false,
            version_id: None,
            version,
            mod_id: None,
            cover_program: None,
            parts: Vec::new(),
            start: None,
            run: OnceLock::new(),
            below: OnceLock::new(),
        }
    }

    pub fn recipe(&self) -> &Recipe {
        self.world
            .as_ref()
            .or(self.layers.mod_layer.as_ref().map(|m| &m.recipe))
            .unwrap_or(&Recipe::Episode)
    }

    /// The folders whose files it plays with.
    pub fn dirs(&self) -> Vec<&Path> {
        played_dirs(&self.layers, self.own_files, self.world.is_some())
    }

    /// The folders of what a mod is played over; none for a game.
    fn below_dirs(&self) -> Vec<&Path> {
        let Some(m) = &self.layers.mod_layer else {
            return Vec::new();
        };
        let lower = self.layers.lower.as_deref();
        m.base.as_deref().into_iter().chain(lower).collect()
    }

    pub fn run(&self) -> &Run<'static> {
        self.run.get_or_init(|| {
            let dirs = self.dirs();
            Run::new(self.game, self.recipe(), &Files(&dirs), self.version)
        })
    }

    /// The game's program in `dirs`, those below a mod.
    fn below_run(&self, dirs: &[&Path]) -> &Run<'static> {
        self.below
            .get_or_init(|| Run::new(self.game, &Recipe::Episode, &Files(dirs), self.version))
    }

    /// How much a mod changes, and which files do; nothing for a game.
    pub fn changes(&self) -> Result<(Contents, Changes)> {
        stored::changes(self.game, &self.layers)
    }

    /// The tiles its levels are built from, for `level` where they differ.
    pub fn tiles(
        &self,
        level: Option<u8>,
    ) -> std::result::Result<(tiles::Tiles, covers::Colors), String> {
        covers::tiles(
            self.game,
            self.version_id.as_deref(),
            Some(self.recipe()),
            self.cover_program.as_deref(),
            &covers::Files::new(&self.dirs()).map_err(|e| e.to_string())?,
            level,
        )
        .inspect_err(|e| tracing::info!("no tiles: {e}"))
    }

    /// Its pictures and sprites, and those of what it's played over (the
    /// base mod or the game copy); without the latter for a game.
    pub fn graphics(
        &self,
    ) -> std::result::Result<(Graphics, covers::Colors, Option<Graphics>), String> {
        let (own, colors) = self.own_graphics()?;
        let below = self.below_dirs();
        let below = (!below.is_empty())
            .then(|| self.graphics_in(&below, None, None))
            .and_then(std::result::Result::ok);
        Ok((own, colors, below.map(|(g, _)| g)))
    }

    /// Its pictures and sprites alone.
    pub fn own_graphics(&self) -> std::result::Result<(Graphics, covers::Colors), String> {
        self.graphics_in(
            &self.dirs(),
            Some(self.recipe()),
            self.cover_program.as_deref(),
        )
    }

    fn graphics_in(
        &self,
        dirs: &[&Path],
        recipe: Option<&Recipe>,
        program: Option<&str>,
    ) -> std::result::Result<(Graphics, covers::Colors), String> {
        let files = covers::Files::new(dirs).map_err(|e| e.to_string())?;
        let version = self.version_id.as_deref();
        covers::graphics(self.game, version, recipe, program, &files)
    }

    pub fn maps(&self) -> AllMaps {
        self.run().maps(self.recipe(), &Files(&self.dirs()))
    }

    /// The maps of what a mod is played over; none for a game.
    pub fn below_maps(&self) -> AllMaps {
        let dirs = self.below_dirs();
        if dirs.is_empty() {
            return AllMaps::new();
        }
        let files = Files(&dirs);
        let episode = self.below_run(&dirs);
        let old = episode.maps(&Recipe::Episode, &files);
        if !old.is_empty() {
            return old;
        }
        // A base mod's maps go with a header its own patch file names, often
        // under the same name as this one's.
        let run = Run {
            patch: self.run().patch.clone(),
            directives: self.run().directives.clone(),
            ..episode.clone()
        };
        run.maps(&Recipe::Episode, &files)
    }

    /// Those without what is left over of what it's played over.
    fn own_maps(&self) -> AllMaps {
        let mut maps = self.maps();
        let below = self.below_maps();
        if !below.is_empty() {
            let entrances = entrances(self.game, &maps);
            let scores = self.run().high_scores();
            maps.retain(|&n, (_, map)| {
                Some(n) == scores || !is_leftover(self.game, &entrances, n, change(&below, n, map))
            });
        }
        maps
    }

    /// Its sounds and music.
    pub fn sounds(&self) -> Option<sounds::Found> {
        // The names of its files only help to find them faster or where they
        // have one of their own.
        let changes = self.changes().ok();
        self.sounds_in(&changes.map(|(_, c)| c.sound).unwrap_or_default())
    }

    /// [`Self::sounds`], where the mod has some in its files `own`.
    pub fn sounds_in(&self, own: &[String]) -> Option<sounds::Found> {
        self.run().sounds(&Files(&self.dirs()), own)
    }

    /// The sounds and music of what a mod is played over.
    pub fn below_sounds(&self) -> Option<sounds::Found> {
        let dirs = self.below_dirs();
        if dirs.is_empty() {
            return None;
        }
        let image = self.below_run(&dirs).image.as_deref();
        sounds::read(self.game, &Files(&dirs), [image, None], None, &[])
    }

    /// Its program and levels, to tell what is in them; `None` where the
    /// program is a source mod's whose numbers aren't known.
    pub fn program(&self) -> Option<Program> {
        let dirs = self.dirs();
        let files = Files(&dirs);
        let run = self.run();
        let tables = run.tables(self.recipe(), &files)?;
        let levels = self.own_maps().into_iter().filter(|(n, (name, map))| {
            !is_blank(self.game, name.as_deref(), map) && kind_of(self.game, *n) != LevelKind::Scene
        });
        Some(Program {
            tables,
            head_file: tables
                .head_file
                .filter(|_| run.is_source_mod())
                .and_then(|name| fs::read(files.find(name)?).ok()),
            levels: levels.map(|(n, (_, map))| (n, map)).collect(),
            maphead: match tables.engine {
                Engine::Dreams => run.dreams_head(&files),
                _ => run.release.map(|r| r.maphead),
            },
            image: run.image.clone(),
            original: run.original.clone(),
        })
    }

    pub fn level_numbers(&self) -> Vec<u8> {
        self.own_maps().into_keys().collect()
    }

    /// Level `n` as the game draws it, with `more` adding to the picture.
    pub fn draw(
        &self,
        n: u8,
        more: impl FnOnce(&mut Image, &Map, &tiles::Tiles),
    ) -> Option<(Image, covers::Colors)> {
        let (_, map) = self.maps().remove(&n)?;
        let (tiles, colors) = self.tiles(Some(n)).ok()?;
        let mut image = self.draw_map(&map, &tiles)?;
        more(&mut image, &map, &tiles);
        Some((image, colors))
    }

    /// Hands every level that is listed and can be drawn to `show`, one after the other:
    /// together they'd take a lot of memory.
    pub fn draw_each(&self, mut show: impl FnMut(Drawn)) {
        let mut sets = TileSets::new(self);
        for (number, (_, map)) in self.own_maps() {
            if let Some((tiles, colors)) = sets.of(number)
                && let Some(image) = self.draw_map(&map, tiles)
            {
                show(Drawn {
                    number,
                    image,
                    colors,
                    map: &map,
                    tiles,
                });
            }
        }
    }

    fn draw_map(&self, map: &Map, tiles: &tiles::Tiles) -> Option<Image> {
        let foreground = match self.game.engine {
            Engine::Vorticons => &[],
            engine => map.tiles(engine)?,
        };
        tiles.draw(map.width.into(), map.planes.first()?, foreground)
    }
}

/// The tiles of the levels, read when asked for.
pub(super) struct TileSets<'a> {
    opened: &'a Opened,
    /// By level, or for all of them under `None`.
    sets: BTreeMap<Option<u8>, Option<(tiles::Tiles, covers::Colors)>>,
}

impl TileSets<'_> {
    pub fn new(opened: &Opened) -> TileSets<'_> {
        TileSets {
            opened,
            sets: BTreeMap::new(),
        }
    }

    pub fn of(&mut self, level: u8) -> Option<&(tiles::Tiles, covers::Colors)> {
        // Only Keen 1-3 mods may have others for each level.
        let level = (self.opened.game.engine == Engine::Vorticons).then_some(level);
        let read = || self.opened.tiles(level).ok();
        self.sets.entry(level).or_insert_with(read).as_ref()
    }
}

/// The folders whose files the game or mod in `layers` plays with, without
/// the copy's if it brings its `own_files`; with a `world`, what its
/// generator wrote on top.
pub(super) fn played_dirs(layers: &Layers, own_files: bool, world: bool) -> Vec<&Path> {
    let mut dirs = layers.sources();
    if own_files && layers.lower.is_some() {
        dirs.pop();
    }
    if world {
        dirs.insert(0, &layers.upper);
    }
    dirs
}

/// The files of a copy of `game` in the library, if there is one: of the
/// release mods are usually made for, else of any.
fn any_copy(db: &Db, game: &Game) -> Result<Option<PathBuf>> {
    let copies: Vec<(String, Option<String>)> = db
        .conn()
        .prepare(
            "SELECT p.id, i.version_id FROM profiles p JOIN installs i ON i.id = p.install_id
             WHERE p.mod_id IS NULL AND i.game_id = ?1 ORDER BY p.id",
        )?
        .query_map([&game.id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let usual = |version_id: &Option<String>| {
        game.versions.iter().any(|v| {
            Some(&v.id) == version_id.as_ref()
                && v.patch_version.as_deref() == Some(usual_version(game))
        })
    };
    let copy = copies.iter().find(|(_, v)| usual(v)).or(copies.first());
    Ok(match copy {
        Some((id, _)) => profiles::get(db, id)?.1.lower,
        None => None,
    })
}
