//! What the "What's inside" page of a game or mod shows
//! (`.local/plans/mod-insight.md`, phase 1): its levels, whether the world
//! map and title screen are its own, and what its patch file says. Read from
//! the installed files when the page opens; nothing is stored.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use keen_graphics::graphics::Graphics;
use keen_graphics::maps::{Level, Maps};
use keen_graphics::{Image, tiles, titlemap};
use serde::Serialize;
use specta::Type;

use super::files::{Changes, Contents};
use super::patches::{self, KnownPatch};
use super::sounds::{self, Sounds};
use super::stored;
use super::things::{Spawns, known};
use crate::catalog::{self, Engine, Game};
use crate::covers;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::new_levels::{self, galaxy};
use crate::patchfile::{Files, Target, apply_writes, number, patch_text, targets, tokens};
use crate::profiles::{self, Layers};
use crate::recipe::{self, Recipe};

/// What a game or mod holds, and for a mod what it changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Insight {
    /// By number, the world map and other special maps among them; empty
    /// where they can't be read.
    pub levels: Vec<LevelInfo>,
    /// Whether the title screen is another than the game's; `None` for a
    /// game and where one of the two can't be read.
    pub new_title: Option<bool>,
    /// How much a mod changes of each kind; `None` for a game.
    pub contents: Option<Contents>,
    /// `None` where they can't be read.
    pub sounds: Option<Sounds>,
    /// The files a mod brings or changes, by kind.
    pub files: Changes,
    /// Texts its patch file writes into the game.
    pub texts: Vec<String>,
    /// How many places in the program its patch file changes.
    pub patches: u32,
    /// Those among them BloogBase knows, and how many it doesn't; texts are
    /// in neither.
    pub known_patches: Vec<KnownPatch>,
    pub other_patches: u32,
    /// The tool that wrote the patch file, "Abiathar 2.11.3".
    pub tool: Option<String>,
    /// The folders of the whole games a mod's own menu starts, those that are
    /// there: this is the first one's, or the one asked for as a variant.
    /// Empty for all other mods.
    pub parts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LevelInfo {
    pub number: u8,
    pub kind: LevelKind,
    /// As the game shows it, else as the level editor has it. Keen 1-3
    /// have none.
    pub name: Option<String>,
    /// What a mod's patch file has the game say on entering it.
    pub entry: Option<String>,
    /// In tiles.
    pub width: u16,
    pub height: u16,
    /// Against the game copy and the mod it's played over; `None` for a
    /// game and where there is nothing to compare with.
    pub change: Option<LevelChange>,
    /// Whether no world map leads to it: a secret, or nothing the player
    /// gets to see. `false` where that can't be told.
    pub off_map: bool,
    /// Whether it can be started on its own (Keen 1-6).
    pub playable: bool,
    /// Who can play it then, where the mod's menu asks.
    pub characters: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LevelKind {
    Level,
    WorldMap,
    /// The map behind the title screen, the high scores or the ending.
    Scene,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LevelChange {
    /// The game has no level of this number, or quite another one.
    New,
    /// The game's, edited.
    Changed,
    Same,
}

/// A map as any of the games has it, to compare.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Tiles {
    pub width: u16,
    pub height: u16,
    pub planes: Vec<Vec<u16>>,
}

/// Maps by number, with their names.
type AllMaps = BTreeMap<u8, (Option<String>, Tiles)>;

impl From<Level> for Tiles {
    fn from(l: Level) -> Self {
        Tiles {
            width: l.width,
            height: l.height,
            planes: l.planes.into(),
        }
    }
}

/// What tells the things in a game's levels.
pub(super) struct Program {
    /// Which tables are for it: its game's, by the game's id, or a source
    /// mod's own.
    pub tables: &'static str,
    /// As patched, and as it was.
    pub image: Option<Vec<u8>>,
    pub original: Option<Vec<u8>>,
    /// Where the map header is in it: of Keen 4-6 if it's a known release,
    /// of Keen Dreams if it's found.
    pub maphead: Option<usize>,
    /// A source mod's map header and tile properties, from its file.
    pub head_file: Option<Vec<u8>>,
    /// By number.
    pub levels: BTreeMap<u8, Tiles>,
}

impl Program {
    /// What has the tile properties, as patched and as it was, and where the
    /// map header is in it.
    pub fn tile_info(&self) -> Option<(&[u8], &[u8], Option<usize>)> {
        match &self.head_file {
            Some(file) => Some((file, file, Some(0))),
            None => Some((
                self.image.as_deref()?,
                self.original.as_deref()?,
                self.maphead,
            )),
        }
    }
}

/// A level as [`Opened::draw_each`] hands it over, and what it's made of.
pub(super) struct Drawn<'a> {
    pub number: u8,
    pub image: Image,
    pub colors: &'a covers::Colors,
    pub map: &'a Tiles,
    pub tiles: &'a tiles::Tiles,
}

/// The profile's game or mod, ready to read.
pub(super) struct Opened {
    pub game: &'static Game,
    layers: Layers,
    /// The mod plays without the copy's files.
    own_files: bool,
    /// What the world played runs, for a mod that generates its levels: they
    /// are in the profile's `state/`.
    world: Option<Recipe>,
    /// The mod generates its levels, whether a world is played or not.
    worlds: bool,
    version_id: Option<String>,
    /// What patch files call the game copy's version.
    version: Option<&'static str>,
    mod_id: Option<String>,
    /// The program whose graphics are the mod's, where it runs a menu.
    cover_program: Option<String>,
    /// As [`Insight::parts`].
    parts: Vec<String>,
    /// How a level of it starts on its own.
    start: Option<new_levels::Run>,
}

impl Opened {
    /// As `variant` of it, or the one played. Of a mod whose menu starts whole
    /// games in folders of their own, the one in the folder `variant`, or the
    /// first: such mods have no variants.
    pub fn new(db: &Db, profile_id: &str, variant: Option<&str>) -> Result<Opened> {
        let mut opened = Opened::whole(db, profile_id, None)?;
        let mut parts = parts(opened.game, &opened.layers, &opened.dirs());
        if parts.is_empty() {
            return match variant {
                Some(_) => Opened::whole(db, profile_id, variant),
                None => Ok(opened),
            };
        }
        opened.parts = parts.iter().map(|(dir, _)| dir.clone()).collect();
        let at = match variant {
            Some(v) => opened
                .parts
                .iter()
                .position(|dir| dir == v)
                .ok_or_else(|| Error::NotFound(format!("part {v}")))?,
            None => 0,
        };
        opened.start = any_level_in(opened.game, &opened.layers, &opened.parts[at]);
        let below = opened.layers.lower.take();
        opened.layers = Layers {
            lower: below,
            ..parts.swap_remove(at).1
        };
        Ok(opened)
    }

    /// As [`Opened::new`], but such a mod is its root, which holds the menu.
    fn whole(db: &Db, profile_id: &str, variant: Option<&str>) -> Result<Opened> {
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
            game,
            layers,
            own_files,
            world: crate::worlds::played(db, profile_id)?,
            worlds: profile.worlds,
            version_id: profile.version_id,
            version,
            mod_id: profile.mod_id,
            cover_program,
            parts: Vec::new(),
            start: None,
        })
    }

    fn recipe(&self) -> &Recipe {
        recipe_of(&self.layers, self.world.as_ref())
    }

    /// The folders whose files it plays with.
    fn dirs(&self) -> Vec<&Path> {
        own_dirs(&self.layers, self.own_files, self.world.is_some())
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
        let below = below_dirs(&self.layers);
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

    fn maps(&self) -> AllMaps {
        let dirs = self.dirs();
        let files = Files(&dirs);
        let run = Run::new(self.game, self.recipe(), &files, self.version);
        run.maps(self.game, self.recipe(), &files, &dirs)
    }

    /// Those without what is left over of what it's played over.
    fn own_maps(&self) -> AllMaps {
        let dirs = self.dirs();
        let run = Run::new(self.game, self.recipe(), &Files(&dirs), self.version);
        self.without_leftovers(&run, self.maps())
    }

    fn without_leftovers(&self, run: &Run, mut maps: AllMaps) -> AllMaps {
        let dirs = below_dirs(&self.layers);
        if !dirs.is_empty() {
            let files = Files(&dirs);
            let episode = Run::new(self.game, &Recipe::Episode, &files, self.version);
            let below = below_maps(self.game, episode, run, &files, &dirs);
            let entrances = entrances(self.game, &maps);
            let scores = run.high_scores(self.game);
            maps.retain(|&n, (_, tiles)| {
                Some(n) == scores
                    || !is_leftover(self.game, &entrances, n, change(&below, n, tiles))
            });
        }
        maps
    }

    /// Its sounds and music.
    pub fn sounds(&self) -> Option<sounds::Found> {
        let dirs = self.dirs();
        let files = Files(&dirs);
        let run = Run::new(self.game, self.recipe(), &files, self.version);
        // The names of its files only help to find them faster or where they
        // have one of their own.
        let changes = stored::changes(self.game, &self.layers).ok();
        let own = match &self.layers.mod_layer {
            Some(_) => changes.map(|(_, c)| c.sound).unwrap_or_default(),
            None => Vec::new(),
        };
        run.sounds(self.game, &files, &own)
    }

    /// Its program and levels, to tell what is in them; `None` where the
    /// program is a source mod's whose numbers aren't known.
    pub fn program(&self) -> Option<Program> {
        let dirs = self.dirs();
        let files = Files(&dirs);
        let run = Run::new(self.game, self.recipe(), &files, self.version);
        let own = run.is_source_mod();
        let tables = run.tables(self.game, self.recipe(), &files)?;
        let head_file = || {
            let ext = match tables {
                "atroxian" => "D",
                "foray" => "S",
                _ => self.game.id.trim_start_matches("keen"),
            };
            fs::read(files.find(&format!("MAPHEAD.CK{ext}"))?).ok()
        };
        let levels = run.maps(self.game, self.recipe(), &files, &dirs);
        let levels = self.without_leftovers(&run, levels);
        let scene = |n| kind_of(self.game, n) == LevelKind::Scene;
        let levels = levels.into_iter().filter(|(n, (name, tiles))| {
            !is_blank(self.game, name.as_deref(), tiles) && !scene(*n)
        });
        Some(Program {
            tables,
            head_file: own.then(head_file).flatten(),
            levels: levels.map(|(n, (_, tiles))| (n, tiles)).collect(),
            maphead: match self.game.engine {
                Engine::Dreams => run.dreams_head(&files),
                // Made from Keen Dreams.
                _ if tables == "gold" => run.dreams_head(&files),
                _ => run.release.map(|r| r.maphead),
            },
            image: run.image,
            original: run.original,
        })
    }

    pub fn level_numbers(&self) -> Vec<u8> {
        self.own_maps().into_keys().collect()
    }

    /// Level `n` as the game draws it, with `more` adding to the picture.
    pub fn draw(
        &self,
        n: u8,
        more: impl FnOnce(&mut Image, &Tiles, &tiles::Tiles),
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
        // Only Keen 1-3 mods may have others for each level.
        let shared = match self.game.engine {
            Engine::Vorticons => None,
            _ => match self.tiles(None) {
                Ok(tiles) => Some(tiles),
                Err(_) => return,
            },
        };
        for (n, (_, map)) in self.own_maps() {
            let own = match shared {
                None => self.tiles(Some(n)).ok(),
                Some(_) => None,
            };
            if let Some((tiles, colors)) = own.as_ref().or(shared.as_ref())
                && let Some(image) = self.draw_map(&map, tiles)
            {
                show(Drawn {
                    number: n,
                    image,
                    colors,
                    map: &map,
                    tiles,
                });
            }
        }
    }

    fn draw_map(&self, map: &Tiles, tiles: &tiles::Tiles) -> Option<Image> {
        let foreground = match self.game.engine {
            // Their second plane is the info plane.
            Engine::Vorticons => &[][..],
            _ => map.planes.get(1)?,
        };
        tiles.draw(map.width.into(), map.planes.first()?, foreground)
    }
}

/// What the profile's game or mod holds, as `variant` of it, or the one
/// played.
pub fn insight(db: &Db, profile_id: &str, variant: Option<&str>) -> Result<Insight> {
    let opened = Opened::new(db, profile_id, variant)?;
    let mut insight = read(
        opened.game,
        &opened.layers,
        opened.own_files,
        opened.world.as_ref(),
        opened.version,
    )?;
    if let Some(id) = &opened.mod_id
        // A launcher's root holds no title screen of its own.
        && (!opened.parts.is_empty() || crate::mods::cover_from(db, id)?.is_none())
    {
        insight.new_title = covers::title_changed(
            opened.game,
            opened.version_id.as_deref(),
            opened.cover_program.as_deref(),
            &opened.layers,
        );
    }
    insight.parts = opened.parts.clone();
    let run = match opened.parts.is_empty() {
        // A mod's generator takes no level to start.
        true if opened.worlds => None,
        true => stored::any_level(opened.game, &opened.layers, opened.own_files),
        false => opened.start.clone(),
    };
    if let Some(run) = run {
        let keens = Keens::new(&opened);
        for level in &mut insight.levels {
            level.playable = run.shown.levels.contains(&level.number)
                && match level.kind {
                    // Also level 0 of a mod without a world map.
                    LevelKind::Level => keens.may_be_in(level.number),
                    LevelKind::Scene => keens.start_in(level.number),
                    // The run would end on going into the first level.
                    LevelKind::WorldMap => false,
                };
            if level.playable {
                level.characters = run.characters(level.number);
            }
        }
    }
    Ok(insight)
}

/// Which levels of Keen 4-6 have a Keen: without one the game shows a black
/// screen and hangs. Keen 1-3 always have one, whom the level only moves to
/// his place.
struct Keens<'a> {
    opened: &'a Opened,
    /// Of Keen 4-6 alone.
    maps: Option<AllMaps>,
    /// `None` for a source mod, which has values of its own.
    program: OnceCell<Option<Program>>,
}

impl<'a> Keens<'a> {
    fn new(opened: &'a Opened) -> Keens<'a> {
        Keens {
            opened,
            maps: (opened.game.engine == Engine::Galaxy).then(|| opened.maps()),
            program: OnceCell::new(),
        }
    }

    /// The info plane of level `n`.
    fn info(&self, n: u8) -> Option<&[u16]> {
        let (_, map) = self.maps.as_ref()?.get(&n)?;
        map.planes.get(2).map(Vec::as_slice)
    }

    /// Whether he starts in level `n` as in the games' levels.
    fn start_in(&self, n: u8) -> bool {
        self.info(n)
            .is_some_and(|info| info.iter().any(|v| matches!(v, 1 | 2)))
    }

    /// Whether level `n` has him in some way, or that can't be told.
    fn may_be_in(&self, n: u8) -> bool {
        // On foot, on the world map (as some mods have him in all levels) and
        // swimming.
        let keens: &[u16] = match self.opened.game.id.as_str() {
            "keen4" => &[1, 2, 3, 42],
            _ => &[1, 2, 3],
        };
        let Some(info) = self.info(n) else {
            return true;
        };
        if info.iter().any(|v| keens.contains(v)) {
            return true;
        }
        let Some(program) = self.program.get_or_init(|| self.opened.program()) else {
            return true;
        };
        let spawns = Spawns {
            known: &known(program.tables),
            patched: program.image.as_deref(),
            original: program.original.as_deref(),
        };
        info.iter().any(|&v| spawns.may_be_keen(v, keens))
    }
}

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

/// How a level of the mod's part in the folder `part` starts on its own, past
/// the mod's menu. `None` where its files are in the profile's `state/`, over
/// those a launch can change.
pub fn any_level_in(game: &Game, layers: &Layers, part: &str) -> Option<new_levels::Run> {
    let dirs = own_dirs(layers, true, false);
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

/// What the whole game in `files`, the folder of a mod's part, runs with: the
/// one patch file there, if there is any; `None` for several.
fn part_recipe(game: &Game, files: &Files) -> Option<Recipe> {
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

/// The parts of a mod whose own menu starts whole games in folders of their
/// own, the index entry's `saveDirs`, each by its folder and as a mod by
/// itself. Empty for a mod whose recipe tells what it runs from `dirs`, its
/// files. A part without a program is left out: Revival of Bliss's epilogue
/// is only written by its menu, into the profile's `state/`, once the
/// password is entered.
fn parts(game: &Game, layers: &Layers, dirs: &[&Path]) -> Vec<(String, Layers)> {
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

/// The names of the levels `recipe` plays from `dirs`. A launcher may name
/// several patch files with levels of their own, and a save doesn't tell
/// which it was made with: only names they agree on count, and level 0 is a
/// level only if it is in all of them.
fn names_in(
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
        let maps = run.maps(game, recipe, &files, dirs);
        let own = run.has_world_map(game, &maps);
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

/// The folders whose files the game or mod in `layers` plays with, without
/// the copy's if it brings its `own_files`; with a `world`, what its
/// generator wrote on top.
fn own_dirs(layers: &Layers, own_files: bool, world: bool) -> Vec<&Path> {
    let mut dirs = layers.sources();
    if own_files && layers.lower.is_some() {
        dirs.pop();
    }
    if world {
        dirs.insert(0, &layers.upper);
    }
    dirs
}

/// The folders of what a mod is played over; none for a game.
fn below_dirs(layers: &Layers) -> Vec<&Path> {
    let Some(m) = &layers.mod_layer else {
        return Vec::new();
    };
    m.base
        .as_deref()
        .into_iter()
        .chain(layers.lower.as_deref())
        .collect()
}

fn recipe_of<'a>(layers: &'a Layers, world: Option<&'a Recipe>) -> &'a Recipe {
    world
        .or(layers.mod_layer.as_ref().map(|m| &m.recipe))
        .unwrap_or(&Recipe::Episode)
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

/// What patch files call the release mods are usually made for.
fn usual_version(game: &Game) -> &'static str {
    match game.engine {
        Engine::Vorticons => "1.31",
        Engine::Galaxy => "1.4",
        Engine::Dreams => "1.13",
    }
}

/// [`insight`] from the folders alone, without the title screen.
/// `own_files`: the mod plays without the copy's; `world`: what the world
/// played runs; `version`: what patch files call the game copy's.
fn read(
    game: &Game,
    layers: &Layers,
    own_files: bool,
    world: Option<&Recipe>,
    version: Option<&str>,
) -> Result<Insight> {
    let m = layers.mod_layer.as_ref();
    let dirs = own_dirs(layers, own_files, world.is_some());
    let files = Files(&dirs);
    let recipe = recipe_of(layers, world);
    let run = Run::new(game, recipe, &files, version);
    let maps = run.maps(game, recipe, &files, &dirs);

    let below_dirs = below_dirs(layers);
    let (contents, changes) = match m {
        Some(_) => {
            let (contents, changes) = stored::changes(game, layers)?;
            (Some(contents), changes)
        }
        None => (None, Changes::default()),
    };
    let sounds = run.sounds(game, &files, &changes.sound);
    let mut below_sounds = None;
    let below = (!below_dirs.is_empty()).then(|| {
        let files = Files(&below_dirs);
        let episode = Run::new(game, &Recipe::Episode, &files, version);
        below_sounds = sounds::read(game, &files, [episode.image.as_deref(), None], None, &[]);
        below_maps(game, episode, &run, &files, &below_dirs)
    });
    let below = below.filter(|b| !b.is_empty());

    let entrances = entrances(game, &maps);
    let world_map = run.has_world_map(game, &maps);
    let own_scenes = match run.own_program {
        true => new_levels::own_scenes(game, recipe, &files),
        false => None,
    };
    let scores = run.high_scores(game);
    let levels = maps
        .into_iter()
        .filter(|(_, (name, tiles))| !is_blank(game, name.as_deref(), tiles))
        .map(|(n, (name, tiles))| LevelInfo {
            off_map: Some(n) != scores && is_off_map(game, &entrances, n),
            number: n,
            kind: match (kind_of(game, n), own_scenes) {
                (LevelKind::WorldMap, _) if !world_map => LevelKind::Level,
                (LevelKind::Level | LevelKind::Scene, Some(scenes)) => match scenes.contains(&n) {
                    true => LevelKind::Scene,
                    false => LevelKind::Level,
                },
                (LevelKind::Level, None) if Some(n) == scores => LevelKind::Scene,
                (LevelKind::Level, _) if is_more_scenes(game, &entrances, n) => LevelKind::Scene,
                (kind, _) => kind,
            },
            name: run.name_of(n, name, world_map),
            entry: run.entry(n),
            width: tiles.width,
            height: tiles.height,
            change: below.as_ref().map(|b| change(b, n, &tiles)),
            playable: false,
            characters: Vec::new(),
        })
        .filter(|l| {
            Some(l.number) == scores
                || !l
                    .change
                    .is_some_and(|c| is_leftover(game, &entrances, l.number, c))
        })
        .collect();
    let (known_patches, other_patches) = run.known_patches(game);
    Ok(Insight {
        levels,
        new_title: None,
        contents,
        sounds: sounds.map(|s| {
            let list = sounds::list(game, &s, below_sounds.as_ref());
            match run.tables(game, recipe, &files) {
                Some(tables) => list.identify(tables, &s),
                None => list,
            }
        }),
        files: changes,
        texts: run.texts(),
        patches: run.count("patch"),
        known_patches,
        other_patches,
        tool: run.patch.as_deref().and_then(tool),
        parts: Vec::new(),
    })
}

/// The maps of what a mod is played over, in `dirs`, which runs `episode`;
/// `run`: what the mod runs.
fn below_maps(game: &Game, episode: Run, run: &Run, files: &Files, dirs: &[&Path]) -> AllMaps {
    let old = episode.maps(game, &Recipe::Episode, files, dirs);
    if !old.is_empty() {
        return old;
    }
    // A base mod's maps go with a header its own patch file names, often
    // under the same name as this one's.
    let run = Run {
        patch: run.patch.clone(),
        directives: run.directives.clone(),
        ..episode
    };
    run.maps(game, &Recipe::Episode, files, dirs)
}

/// Level `n` against what the mod is played over. Most mods put levels of
/// their own in the place of the game's. Of the installed ones those edited
/// keep more than 90 % of the game's tiles, new ones hardly ever 40 %.
fn change(below: &AllMaps, n: u8, tiles: &Tiles) -> LevelChange {
    match below.get(&n) {
        None => LevelChange::New,
        Some((_, old)) if old == tiles => LevelChange::Same,
        Some((_, old)) if kept(old, tiles) < 0.6 => LevelChange::New,
        Some(_) => LevelChange::Changed,
    }
}

/// How much of `old`'s walls and platforms is still in place in `tiles`, 0-1.
fn kept(old: &Tiles, tiles: &Tiles) -> f64 {
    let (width, height) = (old.width.min(tiles.width), old.height.min(tiles.height));
    let at = |t: &Tiles, plane: usize, x: u16, y: u16| {
        let n = usize::from(y) * usize::from(t.width) + usize::from(x);
        t.planes.get(plane).and_then(|p| p.get(n)).copied()
    };
    let (mut same, mut all) = (0u32, 0u32);
    for plane in 0..2 {
        let mut counts = BTreeMap::new();
        for tile in old.planes.get(plane).into_iter().flatten() {
            *counts.entry(*tile).or_insert(0u32) += 1;
        }
        // What fills the level says nothing.
        let fill = counts.iter().max_by_key(|(_, n)| **n).map(|(t, _)| *t);
        for (x, y) in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
            let was = at(old, plane, x, y);
            if was != fill {
                all += 1;
                same += u32::from(was == at(tiles, plane, x, y));
            }
        }
    }
    f64::from(same) / f64::from(all.max(1))
}

/// Whether none of the `entrances` leads to level `n`.
fn is_off_map(game: &Game, entrances: &BTreeSet<u8>, n: u8) -> bool {
    !entrances.is_empty()
        && kind_of(game, n) == LevelKind::Level
        && !entrances.contains(&n)
        // From 80 on Keen 1-3 have maps for other things.
        && !(game.engine == Engine::Vorticons && n >= 80)
}

/// Whether level `n` of a Keen 1-3 mod is a further scene after the ending
/// (81), as Keen Q has: from 80 on they're maps for other things, unless the
/// world map leads there.
fn is_more_scenes(game: &Game, entrances: &BTreeSet<u8>, n: u8) -> bool {
    game.engine == Engine::Vorticons
        && (82..90).contains(&n)
        && !entrances.is_empty()
        && !entrances.contains(&n)
}

/// Whether a mod only has level `n` because the game does: nothing leads
/// there, and its tiles may be others by now.
fn is_leftover(game: &Game, entrances: &BTreeSet<u8>, n: u8, change: LevelChange) -> bool {
    change == LevelChange::Same && is_off_map(game, entrances, n)
}

/// What a recipe runs: the program as patched, and the patch file.
struct Run {
    /// The load image with the patches in, and as it was.
    image: Option<Vec<u8>>,
    original: Option<Vec<u8>>,
    release: Option<&'static galaxy::Release>,
    patch: Option<String>,
    directives: Vec<(String, String)>,
    /// It runs a program of the mod's own rather than the episode's.
    own_program: bool,
}

impl Run {
    fn new(game: &Game, recipe: &Recipe, files: &Files, version: Option<&str>) -> Run {
        // Of several, as a launcher names them, the first.
        let target = targets(game, recipe, files).into_iter().next();
        Run::of(game, recipe, target, files, version)
    }

    /// What running `target` of `recipe` runs, the episode without one.
    fn of(
        game: &Game,
        recipe: &Recipe,
        target: Option<Target>,
        files: &Files,
        version: Option<&str>,
    ) -> Run {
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
            own_program: patch.is_none() && !episode && !renamed,
            image,
            original,
            release,
            patch,
            directives,
        }
    }

    /// The level of Keen 4-6 whose map is the high score screen's.
    fn high_scores(&self, game: &Game) -> Option<u8> {
        let original = self.original.as_deref().unwrap_or_default();
        let image = self.image.as_deref().unwrap_or_default();
        (game.engine == Engine::Galaxy)
            .then(|| galaxy::high_scores(&game.id, original, image) as u8)
    }

    /// Whether its program isn't the game's, patched or not.
    fn is_source_mod(&self) -> bool {
        self.own_program && self.release.is_none()
    }

    /// As [`Program::tables`]; `None` for a source mod whose numbers aren't
    /// known.
    fn tables<'g>(&self, game: &'g Game, recipe: &Recipe, files: &Files) -> Option<&'g str> {
        match self.is_source_mod() {
            true => new_levels::own_things(game, recipe, files),
            false => Some(&game.id),
        }
    }

    /// The sounds and music it plays; `own`: the files of the mod with them.
    fn sounds(&self, game: &Game, files: &Files, own: &[String]) -> Option<sounds::Found> {
        let images = [self.image.as_deref(), self.original.as_deref()];
        sounds::read(game, files, images, self.named("audio"), own)
    }

    /// The first word after the directive `name`.
    fn named(&self, name: &str) -> Option<String> {
        named_in(&self.directives, name)
    }

    fn count(&self, name: &str) -> u32 {
        self.directives.iter().filter(|(n, _)| n == name).count() as u32
    }

    fn known_patches(&self, game: &Game) -> (Vec<KnownPatch>, u32) {
        let writes: Vec<&str> = self
            .directives
            .iter()
            .filter(|(name, _)| name == "patch")
            .map(|(_, rest)| rest.as_str())
            .collect();
        patches::known(
            &game.id,
            self.original.as_deref().unwrap_or_default(),
            self.image.as_deref().unwrap_or_default(),
            &writes,
        )
    }

    fn maps(&self, game: &Game, recipe: &Recipe, files: &Files, dirs: &[&Path]) -> AllMaps {
        match game.engine {
            Engine::Vorticons => vorticons(game, recipe, dirs),
            Engine::Galaxy => self.galaxy(game, files).unwrap_or_default(),
            Engine::Dreams => self.dreams(files).unwrap_or_default(),
        }
    }

    fn galaxy(&self, game: &Game, files: &Files) -> Option<AllMaps> {
        let read = |name: &str| files.find(name).and_then(|p| fs::read(p).ok());
        let ext = format!("CK{}", game.id.trim_start_matches("keen"));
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
        let read = |name: &str| files.find(name).and_then(|p| fs::read(p).ok());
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

    fn dreams_head(&self, files: &Files) -> Option<usize> {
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
    fn name_of(&self, n: u8, edited: Option<String>, world_map: bool) -> Option<String> {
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
    fn has_world_map(&self, game: &Game, maps: &AllMaps) -> bool {
        (self.own_program && self.release.is_none()) || has_world_map(game, maps)
    }

    /// What `%level.entry` has the game say on entering level `n`.
    fn entry(&self, n: u8) -> Option<String> {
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
    fn texts(&self) -> Vec<String> {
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
}

fn all_maps(maps: &Maps) -> AllMaps {
    maps.numbers()
        .filter_map(|n| Some((n as u8, (maps.name(n), maps.level(n)?.into()))))
        .collect()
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

fn dreams_maps(image: &[u8], data: &[u8]) -> Option<AllMaps> {
    let maps = titlemap::maps(image, data).ok()?;
    Some(
        maps.into_iter()
            .map(|(n, m)| {
                let tiles = Tiles {
                    width: m.width as u16,
                    height: m.height as u16,
                    planes: vec![m.background, m.foreground, m.info],
                };
                (n as u8, (Some(m.name).filter(|n| !n.is_empty()), tiles))
            })
            .collect(),
    )
}

/// The `LEVELnn` files of Keen 1-3, under the names the patched game opens.
fn vorticons(game: &Game, recipe: &Recipe, dirs: &[&Path]) -> AllMaps {
    let Ok(files) = covers::Files::new(dirs) else {
        return AllMaps::new();
    };
    let names = covers::vorticons_files(
        game,
        recipe,
        &files,
        (0..100).map(|n| format!("LEVEL{n:02}")),
    );
    let found: Vec<(u8, String)> = (0..)
        .zip(names)
        .filter(|(_, name)| files.has(name))
        .collect();
    // Under an extension of the mod's own, the game's levels aren't opened.
    let ext = format!("CK{}", game.id.trim_start_matches("keen"));
    let renamed = found.iter().any(|(_, n)| !recipe::has_ext(n, &ext));
    found
        .into_iter()
        .filter(|(_, name)| !renamed || !recipe::has_ext(name, &ext))
        .filter_map(|(n, name)| {
            let map = crate::new_levels::map::Map::read(&files.read(&name)?)?;
            let tiles = Tiles {
                width: map.width as u16,
                height: map.height as u16,
                planes: vec![
                    map.tiles().collect(),
                    map.spots().map(|(x, y)| map.info(x, y)).collect(),
                ],
            };
            Some((n, (None, tiles)))
        })
        .collect()
}

/// What level `n` is in the game itself; in a mod, see [`has_world_map`] too.
/// The high scores of Keen 4-6 are a level the game plays as a demo; which
/// one is in the program ([`Run::high_scores`]).
pub fn kind_of(game: &Game, n: u8) -> LevelKind {
    match (game.engine, n) {
        (Engine::Vorticons, 80) | (Engine::Galaxy | Engine::Dreams, 0) => LevelKind::WorldMap,
        (Engine::Vorticons, 81 | 90) | (Engine::Dreams, 20) => LevelKind::Scene,
        _ => LevelKind::Level,
    }
}

/// Whether level 0 of Keen 4-6 is a world map. Some mods have none, and
/// their levels follow each other (Skater Squirrel) or lead nowhere: then no
/// level has an entrance to another. Taken to be one where that can't be
/// told.
fn has_world_map(game: &Game, maps: &AllMaps) -> bool {
    let info = |(_, tiles): &(Option<String>, Tiles)| tiles.planes.get(2).map(Vec::len);
    game.engine != Engine::Galaxy
        || maps.get(&0).and_then(info).is_none_or(|len| len == 0)
        || !entrances(game, maps).is_empty()
}

/// The levels the world map leads to; none for Keen Dreams, which isn't
/// documented, and without a world map.
fn entrances(game: &Game, maps: &AllMaps) -> BTreeSet<u8> {
    let info =
        |tiles: &'_ Tiles, plane: usize| tiles.planes.get(plane).cloned().unwrap_or_default();
    match game.engine {
        Engine::Vorticons => maps
            .get(&80)
            .map(|(_, tiles)| info(tiles, 1))
            .unwrap_or_default()
            .into_iter()
            // The top bit blocks the way.
            .filter_map(|v| u8::try_from(v & 0x7FFF).ok())
            .filter(|&n| n > 0)
            .collect(),
        // Mods may have further maps with entrances, and more of them than
        // the game's 18.
        Engine::Galaxy => maps
            .values()
            .flat_map(|(_, tiles)| info(tiles, 2))
            .filter(|v| (0xC001..=0xC0FF).contains(v))
            .map(|v| v as u8)
            .collect(),
        Engine::Dreams => BTreeSet::new(),
    }
}

/// Keen Dreams' empty rooms in place of levels that were never made
/// ("TEMP1", "TEMP13").
fn is_blank(game: &Game, name: Option<&str>, tiles: &Tiles) -> bool {
    let number = name.and_then(|n| n.strip_prefix("TEMP"));
    game.engine == Engine::Dreams
        && number.is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        && tiles.width == 26
        && matches!(tiles.height, 28 | 30)
}

/// The tool a patch file says it was written with.
fn tool(patch: &str) -> Option<String> {
    let line = patch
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::new_levels::galaxy::tests::{TestMap, map_files};
    use crate::new_levels::map::tests::map_file;
    use crate::profiles::ModLayer;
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

    #[test]
    fn levels_the_world_map_leads_to() {
        let map = |planes: usize, info: Vec<u16>| {
            let mut all = vec![vec![0; info.len()]; planes];
            all.push(info);
            let tiles = Tiles {
                width: 4,
                height: 1,
                planes: all,
            };
            (None, tiles)
        };
        let of = |id: &str, maps| entrances(catalog::game(id).unwrap(), &maps);
        // Level 2 is blocked; what levels hold are enemies.
        let keen1 = AllMaps::from([
            (80, map(1, vec![0, 1, 0x8002, 0])),
            (1, map(1, vec![3, 4, 0, 0])),
        ]);
        assert_eq!(of("keen1", keen1), BTreeSet::from([1, 2]));
        // A second world map leads to more.
        let keen4 = AllMaps::from([
            (0, map(2, vec![0xC001, 3, 0, 0])),
            (5, map(2, vec![0xC013, 0, 0, 0])),
        ]);
        assert_eq!(of("keen4", keen4), BTreeSet::from([1, 19]));
    }

    /// A mod's files over a game copy's.
    fn layers(root: &Path, own: &[(&str, &[u8])], game: &[(&str, &[u8])], patch: &str) -> Layers {
        write_folder(&root.join("own"), own);
        write_folder(&root.join("game"), game);
        Layers {
            lower: Some(root.join("game")),
            upper: PathBuf::new(),
            mod_layer: Some(ModLayer {
                files: root.join("own"),
                base: None,
                recipe: Recipe::Patch {
                    patcher: "PATCH.EXE".into(),
                    patch: patch.into(),
                    args: Vec::new(),
                },
                save_dirs: Vec::new(),
            }),
        }
    }

    fn map(n: u16, tile: u16, name: &'static str) -> TestMap {
        TestMap {
            n,
            width: 2,
            height: 1,
            planes: [vec![tile, 2], vec![0, 0], vec![0, 0]],
            name,
        }
    }

    /// Number, kind, name and change of each level.
    type Row<'a> = (u8, LevelKind, Option<&'a str>, Option<LevelChange>);
    fn rows(insight: &Insight) -> Vec<Row<'_>> {
        let row = |l: &'_ LevelInfo| (l.number, l.kind, l.change);
        insight
            .levels
            .iter()
            .map(|l| (row(l).0, row(l).1, l.name.as_deref(), row(l).2))
            .collect()
    }

    #[test]
    fn galaxy_levels_by_name_and_what_changed() {
        let tmp = tempfile::tempdir().unwrap();
        let world = || TestMap {
            planes: [vec![1, 2], vec![0, 0], vec![0xC001, 0xC002]],
            ..map(0, 1, "ShadowLands")
        };
        let (old_head, old) = map_files(&[world(), map(1, 1, "Border Village")]);
        let (head, new) = map_files(&[
            world(),
            map(1, 9, "Border Village"),
            map(2, 1, "Slug Village"),
            map(19, 1, "HighScores"),
        ]);
        let pat = "%ext ck4\n%version 1.4\n%maphead MAPHEAD.CK4\n\
                   # Created with Abiathar v2.11.3 by Fleexy\n\
                   %level.name 1\nThe Attic\n\n%level.entry 1\nKeen climbs\\n\nup the ladder\n\n\
                   %patch $10 \"Press a key\" $00\n%patch $20 \"STORY.CK4\"\n%patch $30 $90\n%end\n";
        let layers = layers(
            tmp.path(),
            &[
                ("MAPHEAD.CK4", &head),
                ("GAMEMAPS.CK4", &new),
                ("MOD.PAT", pat.as_bytes()),
            ],
            &[("MAPHEAD.CK4", &old_head), ("GAMEMAPS.CK4", &old)],
            "MOD.PAT",
        );
        let insight = read(catalog::game("keen4").unwrap(), &layers, false, None, None).unwrap();
        use {LevelChange::*, LevelKind::*};
        assert_eq!(
            rows(&insight),
            [
                (0, WorldMap, Some("ShadowLands"), Some(Same)),
                (1, Level, Some("The Attic"), Some(New)),
                (2, Level, Some("Slug Village"), Some(New)),
                (19, Scene, Some("HighScores"), Some(New)),
            ]
        );
        assert_eq!(
            insight.levels[1].entry.as_deref(),
            Some("Keen climbs up the ladder")
        );
        assert_eq!(insight.texts, ["Press a key"]);
        assert_eq!(insight.patches, 3);
        assert_eq!((insight.known_patches.len(), insight.other_patches), (0, 1));
        assert_eq!(insight.tool.as_deref(), Some("Abiathar 2.11.3"));
    }

    /// As Skater Squirrel, whose levels follow each other.
    #[test]
    fn level_0_without_a_world_map_is_a_level() {
        let tmp = tempfile::tempdir().unwrap();
        let (head, maps) = map_files(&[map(0, 1, "Meadow"), map(1, 1, "Garden")]);
        let layers = layers(
            tmp.path(),
            &[("MAPHEAD.CK4", &head), ("GAMEMAPS.CK4", &maps)],
            &[],
            "MISSING.PAT",
        );
        let game = catalog::game("keen4").unwrap();
        let insight = read(game, &layers, false, None, None).unwrap();
        let kinds: Vec<_> = insight.levels.iter().map(|l| (l.number, l.kind)).collect();
        assert_eq!(kinds, [(0, LevelKind::Level), (1, LevelKind::Level)]);

        let own = tmp.path().join("own");
        let names = |id: &str| {
            let game = catalog::game(id).unwrap();
            names_in(game, &Recipe::Episode, &[&own], None, None)
                .into_iter()
                .map(|l| (l.number, l.name, l.world_map))
                .collect::<Vec<_>>()
        };
        let row = |n, name: &str| (n, Some(name.to_string()), false);
        assert_eq!(names("keen4"), [row(0, "Meadow"), row(1, "Garden")]);
        // Nothing to read: a world map, as in the game.
        assert_eq!(names("keen5"), []);
    }

    #[test]
    fn level_0_is_the_world_map_unless_the_maps_show_otherwise() {
        let of = |id: &str, planes: Vec<Vec<u16>>| {
            let tiles = Tiles {
                width: 2,
                height: 1,
                planes,
            };
            has_world_map(
                catalog::game(id).unwrap(),
                &AllMaps::from([(0, (None, tiles))]),
            )
        };
        let info = |info: Vec<u16>| vec![vec![0, 0], vec![0, 0], info];
        assert!(of("keen4", info(vec![3, 0xC001])));
        assert!(!of("keen4", info(vec![1, 0])));
        assert!(of("keen4", vec![vec![0, 0], vec![0, 0]]));
        assert!(of("kdreams", info(vec![1, 0])));
        assert!(has_world_map(
            catalog::game("keen4").unwrap(),
            &AllMaps::new()
        ));
    }

    /// The mods of the development build whose level 0 is no world map.
    ///
    /// `cargo test --lib insight::report::tests::installed_without -- --ignored --nocapture`
    #[test]
    #[ignore = "needs installed mods"]
    fn installed_without_a_world_map() {
        let (_tmp, db) = stored::tests::dev_data();
        let ids: Vec<String> = db
            .conn()
            .prepare("SELECT id FROM profiles ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        for id in &ids {
            let opened = Opened::new(&db, id, None).unwrap();
            if opened.game.engine != Engine::Galaxy {
                continue;
            }
            let maps = opened.maps();
            let Some((_, zero)) = maps.get(&0) else {
                eprintln!("{id}: no level 0 among {} levels", maps.len());
                continue;
            };
            let info = zero.planes.get(2).map(Vec::as_slice).unwrap_or_default();
            let keen: Vec<_> = (1..=3).filter(|v| info.contains(v)).collect();
            let names: Vec<_> = level_names(&db, id)
                .unwrap()
                .into_iter()
                .filter(|l| l.number == 0 && !l.world_map)
                .map(|l| (l.dir, l.name))
                .collect();
            let world_map = has_world_map(opened.game, &maps);
            if !world_map || !names.is_empty() {
                let starts = insight(&db, id, None)
                    .unwrap()
                    .levels
                    .iter()
                    .any(|l| l.number == 0 && l.playable);
                eprintln!(
                    "{id}: entrances {world_map}, Keen {keen:?}, starts {starts}, \
                     level 0 in saves {names:?}"
                );
                assert!(!(world_map && starts), "{id}: starts the world map");
            }
        }
        eprintln!("{} profiles", ids.len());
    }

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

    /// The level each save of the development build's profiles is in.
    ///
    /// `cargo test --lib insight::report::tests::installed_saves -- --ignored --nocapture`
    #[test]
    #[ignore = "needs installed mods"]
    fn installed_saves() {
        let (_tmp, db) = stored::tests::dev_data();
        let ids: Vec<String> = db
            .conn()
            .prepare("SELECT id FROM profiles ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        for id in ids {
            let saves = crate::saves::list(&db, &id).unwrap();
            if saves.is_empty() {
                continue;
            }
            let at = std::time::Instant::now();
            let names = level_names(&db, &id).unwrap();
            eprintln!("{id}: {} names in {:?}", names.len(), at.elapsed());
            for s in saves {
                let level = s.details.and_then(|d| d.level);
                let dir = s.file.rsplit_once('/').map(|(d, _)| d);
                let name = names
                    .iter()
                    .find(|l| Some(u16::from(l.number)) == level && l.dir.as_deref() == dir);
                eprintln!(
                    "  {} {level:?} {:?}",
                    s.file,
                    name.map(|l| (&l.name, l.world_map))
                );
            }
        }
    }

    #[test]
    fn a_level_edited_is_changed_and_one_built_anew_is_new() {
        let tiles = |walls: &[u16]| Tiles {
            width: 5,
            height: 2,
            planes: vec![[walls, &[1; 5]].concat(), vec![0; 10]],
        };
        let game = tiles(&[7, 8, 9, 7, 8]);
        let below: AllMaps = [(3, (None, tiles(&[7, 8, 9, 7, 8])))].into();
        assert_eq!(change(&below, 3, &game), LevelChange::Same);
        assert_eq!(
            change(&below, 3, &tiles(&[7, 8, 9, 7, 9])),
            LevelChange::Changed
        );
        assert_eq!(
            change(&below, 3, &tiles(&[9, 9, 8, 8, 7])),
            LevelChange::New
        );
        assert_eq!(change(&below, 4, &game), LevelChange::New);
    }

    #[test]
    fn vorticons_maps_after_the_ending_are_scenes_unless_the_world_map_leads_there() {
        let game = catalog::game("keen2").unwrap();
        let entrances = BTreeSet::from([1, 2, 83]);
        let scenes = (80..=90).filter(|&n| is_more_scenes(game, &entrances, n));
        assert!(scenes.eq([82, 84, 85, 86, 87, 88, 89]));
        // Where nothing says what they are.
        assert!(!is_more_scenes(game, &BTreeSet::new(), 82));
    }

    #[test]
    fn vorticons_levels_have_numbers_only() {
        let tmp = tempfile::tempdir().unwrap();
        let a = map_file(2, 1, &[1, 2], &[0, 0]);
        let b = map_file(2, 1, &[3, 2], &[0, 0]);
        let layers = layers(
            tmp.path(),
            &[
                ("LEVEL01.CK1", &b),
                ("LEVEL17.CK1", &a),
                ("LEVEL80.CK1", &a),
            ],
            &[
                ("LEVEL01.CK1", &a),
                ("LEVEL02.CK1", &a),
                ("LEVEL80.CK1", &a),
            ],
            "MISSING.PAT",
        );
        let insight = read(catalog::game("keen1").unwrap(), &layers, false, None, None).unwrap();
        use {LevelChange::*, LevelKind::*};
        assert_eq!(
            rows(&insight),
            [
                (1, Level, None, Some(New)),
                (2, Level, None, Some(Same)),
                (17, Level, None, Some(New)),
                (80, WorldMap, None, Some(Same)),
            ]
        );
    }

    #[test]
    fn levels_left_over_of_the_game_are_not_the_mods() {
        let tmp = tempfile::tempdir().unwrap();
        let a = map_file(2, 1, &[1, 2], &[0, 0]);
        let b = map_file(2, 1, &[3, 2], &[0, 0]);
        // Leads to level 6 and, blocked, to 7.
        let world = map_file(2, 1, &[1, 2], &[6, 0x8007]);
        let old = map_file(2, 1, &[1, 2], &[1, 6]);
        let layers = layers(
            tmp.path(),
            // Level 9 may be a secret.
            &[
                ("LEVEL06.CK1", &b),
                ("LEVEL09.CK1", &b),
                ("LEVEL80.CK1", &world),
            ],
            &[
                ("LEVEL01.CK1", &a),
                ("LEVEL06.CK1", &a),
                ("LEVEL07.CK1", &a),
                ("LEVEL80.CK1", &old),
                ("LEVEL81.CK1", &a),
            ],
            "MISSING.PAT",
        );
        let game = catalog::game("keen1").unwrap();
        let insight = read(game, &layers, false, None, None).unwrap();
        let listed: Vec<u8> = insight.levels.iter().map(|l| l.number).collect();
        assert_eq!(listed, [6, 7, 9, 80, 81]);
        // Nor drawn or counted.
        let opened = Opened {
            game,
            layers,
            own_files: false,
            world: None,
            worlds: false,
            version_id: None,
            version: None,
            mod_id: Some("mod".into()),
            cover_program: None,
            parts: Vec::new(),
            start: None,
        };
        assert_eq!(opened.level_numbers(), listed);
        let counted: Vec<u8> = opened.program().unwrap().levels.into_keys().collect();
        assert_eq!(counted, [6, 7, 9, 80]);
    }

    #[test]
    fn a_game_has_nothing_to_compare_with() {
        let tmp = tempfile::tempdir().unwrap();
        write_folder(
            tmp.path(),
            &[("LEVEL01.CK1", &map_file(2, 1, &[1, 2], &[0, 0]))],
        );
        let layers = Layers {
            lower: Some(tmp.path().to_path_buf()),
            upper: PathBuf::new(),
            mod_layer: None,
        };
        let insight = read(catalog::game("keen1").unwrap(), &layers, false, None, None).unwrap();
        assert_eq!(rows(&insight), [(1, LevelKind::Level, None, None)]);
        assert_eq!(insight.contents, None);
    }

    #[test]
    fn a_generated_world_has_its_own_levels() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, files) = (tmp.path().join("game"), tmp.path().join("mod"));
        let state = tmp.path().join("state");
        let (a, b) = (
            map_file(2, 1, &[1, 2], &[0, 0]),
            map_file(3, 1, &[1, 2, 3], &[0, 0, 0]),
        );
        write_folder(&game, &[("LEVEL01.CK3", &a), ("LEVEL80.CK3", &a)]);
        write_folder(&files, &[("PLAY.BAT", b"GEN\r\n")]);
        write_folder(&state, &[("LEVEL01.CK3", &b), ("PATCH.PAT", b"%end\n")]);
        let layers = Layers {
            lower: Some(game),
            upper: state,
            mod_layer: Some(ModLayer {
                files,
                base: None,
                recipe: Recipe::Batch {
                    file: "PLAY.BAT".into(),
                },
                save_dirs: Vec::new(),
            }),
        };
        let play = Recipe::Patch {
            patcher: "CK3PATCH.EXE".into(),
            patch: "PATCH.PAT".into(),
            args: Default::default(),
        };
        let widths = |world| {
            let game = catalog::game("keen3").unwrap();
            let insight = read(game, &layers, false, world, None).unwrap();
            let widths = insight.levels.iter().map(|l| (l.number, l.width));
            widths.collect::<Vec<_>>()
        };
        assert_eq!(widths(Some(&play)), [(1, 3), (80, 2)]);
        // Without a world played, only what the mod is played over.
        assert_eq!(widths(None), [(1, 2), (80, 2)]);
    }

    /// Reads every game and mod installed in the data folder of debug
    /// builds. None may fail; prints what each holds, those without levels
    /// first.
    ///
    /// `cargo test --lib insight::report -- --ignored --nocapture`
    #[test]
    #[ignore = "needs installed mods"]
    fn installed() {
        let (_tmp, db) = stored::tests::dev_data();
        let ids: Vec<(String, String)> = db
            .conn()
            .prepare(
                "SELECT p.id, COALESCE(i.game_id, m.game_id) || ' ' || COALESCE(m.name, i.label)
                 FROM profiles p LEFT JOIN installs i ON i.id = p.install_id
                 LEFT JOIN mods m ON m.id = p.mod_id",
            )
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let started = std::time::Instant::now();
        // Every level drawn, and how many tiles in them there are none of.
        let pictures = |id: &str| {
            let opened = Opened::new(&db, id, None).unwrap();
            let maps = opened.maps();
            if maps.is_empty() {
                return "no maps".into();
            }
            // Keen 1-3 mods may have others for each level.
            let (tiles, _) = match opened.tiles(maps.keys().next().copied()) {
                Ok(tiles) => tiles,
                Err(e) => return format!("NO TILES: {e}"),
            };
            let used = |plane: usize| -> std::collections::BTreeSet<u16> {
                maps.values()
                    .filter_map(|(_, m)| m.planes.get(plane))
                    .flatten()
                    .copied()
                    .collect()
            };
            let missing = |plane, tiles: &[Option<_>]| {
                let used = used(plane);
                let none = |t: &&u16| tiles.get(usize::from(**t)).is_none_or(Option::is_none);
                used.iter().filter(none).count() * 100 / used.len().max(1)
            };
            let behind = missing(0, &tiles.background);
            let over = match opened.game.engine {
                Engine::Vorticons => 0,
                _ => missing(1, &tiles.foreground),
            };
            let undrawn = maps
                .keys()
                .filter(|&&n| n < 3 && opened.draw(n, |_, _, _| ()).is_none());
            format!(
                "{behind}% and {over}% of its tiles missing, {} undrawn, {}",
                undrawn.count(),
                match crate::insight::pictures::graphics(&db, id, None).unwrap() {
                    g if g.sprites.is_none() => "NO SPRITES".into(),
                    g => {
                        let count = |s: Option<crate::insight::pictures::Sheet>| {
                            s.map(|s| format!("{}/{}", s.shown, s.total))
                                .unwrap_or_default()
                        };
                        format!(
                            "pictures {} sprites {}",
                            count(g.pictures),
                            count(g.sprites)
                        )
                    }
                }
            )
        };
        let describe = |id: &str, label: &str| {
            let at = std::time::Instant::now();
            let i = match insight(&db, id, None) {
                Ok(i) => i,
                Err(e) => return Err(format!("{label}: {e}")),
            };
            let count = |c| i.levels.iter().filter(|l| l.change == Some(c)).count();
            Ok((
                i.levels.len(),
                format!(
                    "{label} [{id}]: {:?} {} off the map {:?} {} levels, {} playable {} new {} changed {} same, title {:?}, \
                     {} texts, {} patches ({} others) {:?}, {:?}, {}, {:?}",
                    i.sounds
                        .map(|s| (s.sounds.own, s.sounds.total, s.music.own, s.music.total)),
                    {
                        let t = crate::insight::things::things(&db, id, None).unwrap();
                        let count = |list: &[crate::insight::things::Thing]| {
                            // Without Keen, who is in no list of levels.
                            let list = list.iter().filter(|t| !t.levels.is_empty());
                            let without = list.clone().filter(|t| t.image.is_none()).count();
                            format!("{} ({without} without a picture)", list.count())
                        };
                        format!("enemies {} items {}", count(&t.enemies), count(&t.items))
                    },
                    i.levels
                        .iter()
                        .filter(|l| l.off_map)
                        .map(|l| l.number)
                        .collect::<Vec<_>>(),
                    i.levels.len(),
                    i.levels.iter().filter(|l| l.playable).count(),
                    count(LevelChange::New),
                    count(LevelChange::Changed),
                    count(LevelChange::Same),
                    i.new_title,
                    i.texts.len(),
                    i.patches,
                    i.other_patches,
                    i.known_patches
                        .iter()
                        .map(|k| k.name.en.as_str())
                        .collect::<Vec<_>>(),
                    i.tool,
                    pictures(id),
                    at.elapsed()
                ),
            ))
        };
        // Half the processors, so the computer stays usable.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results: Vec<_> = std::thread::scope(|s| {
            let work = || {
                let mut done = Vec::new();
                while let Some((id, label)) =
                    ids.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    done.push(describe(id, label));
                }
                done
            };
            let running: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
            running
                .into_iter()
                .flat_map(|t| t.join().unwrap())
                .collect()
        });
        let (lines, failed): (Vec<_>, Vec<_>) = results.into_iter().partition(Result::is_ok);
        let mut lines: Vec<(usize, String)> = lines.into_iter().flatten().collect();
        lines.sort();
        for (_, line) in &lines {
            eprintln!("{line}");
        }
        eprintln!("{} in {:?}", lines.len(), started.elapsed());
        let failed: Vec<String> = failed.into_iter().filter_map(Result::err).collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
