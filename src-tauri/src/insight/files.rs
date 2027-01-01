//! What a mod changes against the layers below it (the game copy, and the
//! mod it's played over), by category: levels, graphics, sound, texts and
//! program. A mod that changes levels and nothing but texts besides is a
//! level pack (PLAN.md §9.8, decided 2026-12-02).
//!
//! File names and patch directives as ModdingWiki and KeenWiki describe
//! them ("Keen 1-3 file formats", "Galaxy file formats", "CKPatch").

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::catalog::{Engine, Game};
use crate::detect;
use crate::error::Result;
use crate::patchfile;
use crate::recipe::{self, Recipe, has_ext};
use crate::source::{Source, split_dir};

/// Bump when the rules change: every installed mod is classified again.
pub const VERSION: i64 = 23;

/// How many changed files and patch directives there are of each kind.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Contents {
    pub levels: u32,
    pub graphics: u32,
    pub sound: u32,
    pub texts: u32,
    pub program: u32,
}

impl Contents {
    /// Levels changed, and nothing else but texts.
    pub fn level_pack(&self) -> bool {
        self.levels > 0 && self.graphics == 0 && self.sound == 0 && self.program == 0
    }

    /// The larger count of each kind.
    pub fn max(self, other: Contents) -> Contents {
        Contents {
            levels: self.levels.max(other.levels),
            graphics: self.graphics.max(other.graphics),
            sound: self.sound.max(other.sound),
            texts: self.texts.max(other.texts),
            program: self.program.max(other.program),
        }
    }

    fn add(&mut self, category: Category) {
        let count = match category {
            Category::Level => &mut self.levels,
            Category::Graphics => &mut self.graphics,
            Category::Sound => &mut self.sound,
            Category::Text => &mut self.texts,
            Category::Program => &mut self.program,
        };
        *count += 1;
    }
}

/// The names of the files a mod brings or changes, by kind; levels are told
/// apart by what they hold instead.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    pub graphics: Vec<String>,
    pub sound: Vec<String>,
    pub texts: Vec<String>,
    pub program: Vec<String>,
}

impl Changes {
    fn add(&mut self, category: Category, file: &str) {
        let names = match category {
            Category::Level => return,
            Category::Graphics => &mut self.graphics,
            Category::Sound => &mut self.sound,
            Category::Text => &mut self.texts,
            Category::Program => &mut self.program,
        };
        names.push(file.to_ascii_uppercase());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Category {
    Level,
    Graphics,
    Sound,
    Text,
    Program,
}

/// The files right in one folder of a source, as DOS sees them in the
/// drive root: names are case-insensitive. Files in folders below aren't
/// the game's.
pub struct Layer<'a> {
    source: &'a Source,
    /// Upper-case name → path in the source.
    files: BTreeMap<String, String>,
}

impl<'a> Layer<'a> {
    /// The files right in `root` of `source`, `""` for its own root.
    pub fn new(source: &'a Source, root: &str) -> Result<Self> {
        let files = source
            .files()?
            .into_iter()
            .filter(|f| split_dir(f).0.eq_ignore_ascii_case(root))
            .map(|f| (split_dir(&f).1.to_ascii_uppercase(), f))
            .collect();
        Ok(Layer { source, files })
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.files.values().map(|f| split_dir(f).1)
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        let path = self.files.get(&name.to_ascii_uppercase())?;
        self.source.read(path).ok()
    }
}

/// What the mod in `own` changes against `below`, top first, played with
/// `recipe`.
pub fn classify(game: &Game, own: &Layer, below: &[Layer], recipe: &Recipe) -> Contents {
    changes(game, own, below, recipe).0
}

/// [`classify`], with the files that do.
pub fn changes(game: &Game, own: &Layer, below: &[Layer], recipe: &Recipe) -> (Contents, Changes) {
    changes_with(game, own, below, recipe, &|name, data| {
        detect::is_original(&game.id, name, data)
    })
}

/// [`changes`], with `is_original` telling a release's own data files.
fn changes_with(
    game: &Game,
    own: &Layer,
    below: &[Layer],
    recipe: &Recipe,
    is_original: &dyn Fn(&str, &[u8]) -> bool,
) -> (Contents, Changes) {
    let engine = game.engine;
    let lower = |name: &str| below.iter().find_map(|l| l.read(name));
    let unchanged =
        |name: &str, data: &[u8]| lower(name).is_some_and(|b| b == data) || is_original(name, data);
    // A file a patch loads, with what it is by its name and, where that
    // doesn't tell, by what it holds.
    let holds = |(file, category): (String, Category)| {
        let category = match category {
            Category::Program => own
                .read(&file)
                .or_else(|| lower(&file))
                .map_or(category, |data| held(game, &data)),
            known => known,
        };
        (file, category)
    };

    // The patch files below, with what they do already, and the files any
    // patch loads, which are of what it loads them as (`%gamemaps
    // custmaps.ck4`, `%patchfile $184E0 HAMARTIA.CK3`).
    let mut known: HashSet<Directive> = HashSet::new();
    let mut loaded: HashMap<String, Category> = HashMap::new();
    for layer in below {
        for name in layer.names().filter(|n| has_ext(n, "PAT")) {
            let Some(data) = layer.read(name) else {
                continue;
            };
            for d in directives(&String::from_utf8_lossy(&data)) {
                loaded.extend(d.loads(engine).map(holds));
                known.insert(d);
            }
        }
    }

    let image = game
        .executables
        .iter()
        .find_map(|e| own.read(e).or_else(|| lower(e)))
        .and_then(|exe| keen_graphics::lzexe::load_image(&exe).ok());
    let mut contents = Contents::default();
    let mut changes = Changes::default();
    let patches = patch_files(recipe, own, below);
    let started = started(game, recipe, own);
    for name in &patches {
        let Some(data) = own.read(name) else {
            continue;
        };
        let found = directives(&String::from_utf8_lossy(&data));
        for d in &found {
            loaded.extend(d.loads(engine).map(holds));
        }
        if unchanged(name, &data) {
            continue;
        }
        for d in found
            .iter()
            .filter(|d| !known.contains(d) && !is_rule_patch(&game.id, d))
        {
            let category = match d.name.as_str() {
                "patchfile" => d.loads(engine).map(|l| holds(l).1),
                _ => d.category(engine, image.as_deref()),
            };
            if let Some(category) = category {
                contents.add(category);
            }
        }
    }

    for name in own.names() {
        if has_ext(name, "PAT")
            || patches.iter().any(|p| p.eq_ignore_ascii_case(name))
            || IGNORED.iter().any(|e| has_ext(name, e))
            || crate::mods::DOCUMENTS.iter().any(|e| has_ext(name, e))
            || game.is_state_file(name)
        {
            continue;
        }
        let Some(data) = own.read(name) else {
            continue;
        };
        if unchanged(name, &data) {
            continue;
        }
        if has_ext(name, "EXE") || has_ext(name, "COM") {
            // Readme viewers, editors and the like change nothing.
            let game_program = started.iter().any(|s| s.eq_ignore_ascii_case(name))
                && !recipe::is_patcher(name)
                && recipe::patcher_game_of(&data).is_none()
                && !detect::is_original_executable(&game.id, &data);
            if game_program {
                contents.add(Category::Program);
                changes.add(Category::Program, name);
            }
            continue;
        }
        let category =
            by_name(engine, name).or_else(|| loaded.get(&name.to_ascii_uppercase()).copied());
        if let Some(category) = category {
            contents.add(category);
            changes.add(category, name);
        }
    }
    (contents, changes)
}

/// Files no game reads, besides documents.
const IGNORED: &[&str] = &["BAT", "BAK", "PIF", "ICO", "LNK"];

/// The programs among `own`'s that playing may start: the episode's
/// executables, the program `recipe` runs and those it names (a menu),
/// the ones a batch file runs.
fn started(game: &Game, recipe: &Recipe, own: &Layer) -> Vec<String> {
    let programs: Vec<&str> = own
        .names()
        .filter(|n| has_ext(n, "EXE") || has_ext(n, "COM"))
        .collect();
    let mut started: Vec<String> = game.executables.clone();
    match recipe {
        Recipe::Program { program, .. } => {
            started.push(program.clone());
            if let Some(menu) = own.read(program) {
                started.extend(
                    recipe::files_named_in(&menu, programs.iter().copied())
                        .into_iter()
                        .map(str::to_string),
                );
            }
        }
        Recipe::Batch { file } => {
            let text = own.read(file).unwrap_or_default();
            for command in recipe::batch_commands(&String::from_utf8_lossy(&text)) {
                let run = &command[0];
                let shows_document = command[1..]
                    .iter()
                    .any(|a| crate::mods::DOCUMENTS.iter().any(|e| has_ext(a, e)));
                if shows_document {
                    continue;
                }
                started.extend(
                    programs
                        .iter()
                        .filter(|p| {
                            p.eq_ignore_ascii_case(run)
                                || p.rsplit_once('.')
                                    .is_some_and(|(s, _)| s.eq_ignore_ascii_case(run))
                        })
                        .map(|p| p.to_string()),
                );
            }
        }
        Recipe::Patch { .. } | Recipe::Episode => {}
    }
    started
}

/// The patch files `recipe` applies, as names in the root: its own, or
/// those the program or batch file it runs names.
fn patch_files(recipe: &Recipe, own: &Layer, below: &[Layer]) -> Vec<String> {
    let runs = match recipe {
        Recipe::Patch { patch, .. } => return vec![patch.clone()],
        Recipe::Episode => return Vec::new(),
        Recipe::Program { program, .. } => program,
        Recipe::Batch { file } => file,
    };
    let Some(runs) = own
        .read(runs)
        .or_else(|| below.iter().find_map(|l| l.read(runs)))
    else {
        return Vec::new();
    };
    let names: Vec<&str> = own
        .names()
        .chain(below.iter().flat_map(|l| l.names()))
        .collect();
    let mut named: Vec<String> = recipe::patches_named_in(&runs, names)
        .into_iter()
        .map(str::to_string)
        .collect();
    named.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    named
}

/// What a file is by its name, in a game of `engine`.
fn by_name(engine: Engine, name: &str) -> Option<Category> {
    let upper = name.to_ascii_uppercase();
    let (stem, ext) = upper.split_once('.').unwrap_or((&upper, ""));
    match engine {
        Engine::Vorticons => {
            let level = stem
                .strip_prefix("LEVEL")
                .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
            Some(match stem {
                _ if level => Category::Level,
                "EGAHEAD" | "EGALATCH" | "EGASPRIT" | "FINALE" => Category::Graphics,
                s if s.starts_with("PREVIEW") => Category::Graphics,
                "SOUNDS" => Category::Sound,
                "STORYTXT" | "HELPTEXT" | "ENDTEXT" => Category::Text,
                _ => return None,
            })
        }
        Engine::Galaxy | Engine::Dreams => Some(match (stem, ext) {
            ("GAMEMAPS" | "MAPHEAD" | "MAPTEMP" | "MAPTHEAD", _) | ("KDREAMS", "MAP") => {
                Category::Level
            }
            ("EGAGRAPH" | "EGAHEAD" | "EGADICT" | "CGAGRAPH" | "CGAHEAD" | "CGADICT", _)
            | ("KDREAMS", "EGA" | "CGA" | "CMP") => Category::Graphics,
            ("AUDIO" | "AUDIOT" | "AUDIOHED" | "AUDIOHHD" | "AUDIODCT", _) | ("KDREAMS", "AUD") => {
                Category::Sound
            }
            _ => return None,
        }),
    }
}

/// What a file a patch loads is by its name: a tile info file as the
/// graphics it describes, anything else as program until what it holds
/// says otherwise ([`held`]).
fn loaded_as(engine: Engine, name: &str) -> Category {
    let tile_info = has_ext(name, "TLI")
        || name
            .split('.')
            .next()
            .is_some_and(|stem| stem.eq_ignore_ascii_case("TILEINFO"));
    by_name(engine, name).unwrap_or(if tile_info {
        Category::Graphics
    } else {
        Category::Program
    })
}

/// What a file a patch loads holds, where its name doesn't tell: the
/// game's tile info, by its size; text, or a screen of it as text mode
/// shows it (whole lines of 80 characters and their colours, the start-up
/// screen); anything else is program.
fn held(game: &Game, data: &[u8]) -> Category {
    // The size of each game's tile info, as all the mods' `.TLI` files have
    // it.
    let tile_info = match game.id.as_str() {
        "keen1" => 7332,
        "keen2" => 8268,
        "keen3" => 8580,
        "keen4" => 23004,
        "keen5" => 23688,
        "keen6" => 23904,
        "kdreams" => 11322,
        _ => 0,
    };
    const LINE: usize = 160;
    let screen = (LINE..=25 * LINE + 2).contains(&data.len()) && data.len() % LINE <= 2;
    let printable = data
        .iter()
        .filter(|&&b| (0x20..0x7F).contains(&b) || matches!(b, b'\t' | b'\r' | b'\n' | 0x1A))
        .count();
    if data.len() == tile_info {
        Category::Graphics
    } else if screen || printable * 10 >= data.len() * 9 {
        Category::Text
    } else {
        Category::Program
    }
}

/// One directive of a patch file with its words, comments left out, so
/// the same one in two patch files compares equal.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Directive {
    /// Lower case, without `%`: `patch`, `level.name`.
    name: String,
    /// Words, quoted strings whole; a level text's lines as they are.
    words: Vec<String>,
}

/// The directives of a patch file up to its `%end`, values over several
/// lines included.
fn directives(text: &str) -> Vec<Directive> {
    let text = text.split('\u{1A}').next().unwrap_or("");
    // Numbers written alike: `0x184E0` is `$184E0`.
    let code = |line: &str| -> Vec<String> {
        patchfile::tokens(line)
            .into_iter()
            .take_while(|w| !w.starts_with('#'))
            .map(|w| match patchfile::number(&w) {
                _ if w.starts_with('"') => w,
                Some(n) => format!("${n:X}"),
                None => w.to_ascii_uppercase(),
            })
            .collect()
    };
    let mut out: Vec<Directive> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('%') {
            let mut words = code(rest).into_iter();
            let name = words.next().unwrap_or_default().to_ascii_lowercase();
            if name == "end" {
                break;
            }
            out.push(Directive {
                name,
                words: words.collect(),
            });
            continue;
        }
        let Some(d) = out.last_mut() else { continue };
        if d.name.starts_with("level.") {
            d.words.push(line.to_string());
        } else {
            d.words.extend(code(line));
        }
    }
    out
}

impl Directive {
    /// The file it loads, and what that file is.
    fn loads(&self, engine: Engine) -> Option<(String, Category)> {
        let (file, category) = match self.name.as_str() {
            "patchfile" => {
                let file = self.words.get(1)?.trim_matches('"');
                (file, loaded_as(engine, file))
            }
            name => (self.words.first()?.trim_matches('"'), loader(name)?),
        };
        Some((file.to_ascii_uppercase(), category))
    }

    /// What it changes; `None` for what changes nothing (`%ext`). `image`
    /// is the game's executable, unpacked, to tell what a text replaces.
    fn category(&self, engine: Engine, image: Option<&[u8]>) -> Option<Category> {
        match self.name.as_str() {
            n if n.starts_with("level.") => Some(Category::Text),
            "patchfile" => Some(self.words.get(1).map_or(Category::Program, |f| {
                loaded_as(engine, f.trim_matches('"'))
            })),
            "patch" => self.patch_category(engine, image),
            name => loader(name),
        }
    }

    /// A `%patch` that writes only strings, line breaks and ends is text,
    /// and so are bytes of text beside a string (`$20` for a space). A
    /// string that renames a file the game reads is what the file is
    /// (`"HAMARTIA.CK3"` where the game has `EGALATCH`).
    fn patch_category(&self, engine: Engine, image: Option<&[u8]>) -> Option<Category> {
        let (address, values) = self.words.split_first()?;
        if values.is_empty() {
            return None;
        }
        let mut strings = Vec::new();
        let mut characters = false;
        for value in values {
            match value.strip_prefix('"') {
                Some(s) => strings.push(s.strip_suffix('"').unwrap_or(s)),
                None => match patchfile::value(value).as_deref() {
                    Some([0x00 | 0x0A | 0x0D]) => {}
                    Some([b]) if (0x20..0x7F).contains(b) => characters = true,
                    _ => return Some(Category::Program),
                },
            }
        }
        // Without a string, such bytes may well be code.
        if strings.is_empty() && characters {
            return Some(Category::Program);
        }
        let replaced = |len: usize| {
            let at = patchfile::number(address)? as usize;
            let old = image?.get(at..at + len)?;
            let len = old.iter().take_while(|b| b.is_ascii_graphic()).count();
            (len > 0).then(|| String::from_utf8_lossy(&old[..len]).into_owned())
        };
        let renamed = strings
            .iter()
            .filter(|s| s.contains('.') && !s.contains(' '))
            .find_map(|s| {
                by_name(engine, s)
                    .or_else(|| replaced(s.len()).and_then(|old| by_name(engine, &old)))
            });
        Some(renamed.unwrap_or(Category::Text))
    }
}

/// Patches that change only the rules a level pack is played by, or let
/// it have more levels, the game's id with the patch: they change no
/// category.
const RULE_PATCHES: &[(&str, &str)] = &[
    // Items and ammo gone after each level (Keen 1 Level Competition,
    // Lego Levels).
    (
        "keen1",
        "%patch $4F43 $31 $C0 $A3 $9E $AA $A3 $A0 $AA $A3 $A2 $AA $A3 $A4 $AA $A3 $9A $AA          $A3 $C8 $AA $90 $90 $90 $90 $90 $90 $90",
    ),
    // Lives never lost (Lego Levels).
    ("keen1", "%patch $8041 $90 $90 $90 $90"),
    // Ammo gone after each level (Keen 2 Level Competition).
    (
        "keen2",
        "%patch $7C9A $31 $C0 $A3 $9E $AA $A3 $A0 $AA $A3 $A2 $AA $A3 $A4 $AA $A3 $9A $AA          $A3 $DE $9A $90 $90 $90 $90 $90 $90 $90",
    ),
    // No item cheat (C+T+Space), no flying on the pogo in god mode (Keen 2
    // Level Competition).
    ("keen2", "%patch $0DB0 $C3"),
    ("keen2", "%patch $6D94 $90"),
    // 32 levels, done ones kept in the space for 16 (Art Pass Competition).
    ("keen3", "%patch $8AE2 $90 $90 $80 $BF $26 $9D $00"),
    ("keen3", "%patch $8D9A $90 $90 $80 $BF $25 $9D $00"),
    ("keen3", "%patch $9944 $90 $90 $C6 $87 $26 $9D $00 $90"),
    ("keen3", "%patch $994F $20"),
    ("keen3", "%patch $8DE1 $90 $90 $C6 $87 $25 $9D $01 $90"),
    ("keen3", "%patch $8BF9 $20"),
];

/// Whether `d` is one of [`RULE_PATCHES`] for the game `game_id`.
fn is_rule_patch(game_id: &str, d: &Directive) -> bool {
    static PATCHES: LazyLock<Vec<(&str, Directive)>> = LazyLock::new(|| {
        RULE_PATCHES
            .iter()
            .flat_map(|(game, text)| directives(text).into_iter().map(move |d| (*game, d)))
            .collect()
    });
    PATCHES.iter().any(|(game, p)| *game == game_id && p == d)
}

/// What the files a directive like `%maphead` loads are.
fn loader(name: &str) -> Option<Category> {
    Some(match name {
        "maphead" | "gamemaps" | "ckmhead.obj" => Category::Level,
        "egahead" | "egadict" | "egagraph" | "tileinfo" => Category::Graphics,
        n if n.starts_with("audio") => Category::Sound,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;
    use crate::source::testutil::write_folder;

    fn patch(file: &str) -> Recipe {
        Recipe::Patch {
            patcher: "CK1PATCH.EXE".into(),
            patch: file.into(),
            args: Vec::new(),
        }
    }

    /// The mod's files over a mod below and a game copy, and what it
    /// changes; files whose content is `original` count as a release's.
    fn contents(
        game: &str,
        own: &[(&str, &[u8])],
        base: &[(&str, &[u8])],
        recipe: &Recipe,
    ) -> Contents {
        let tmp = tempfile::tempdir().unwrap();
        let game_files: &[(&str, &[u8])] = &[("KEEN1.EXE", b"MZ"), ("LEVEL01.CK1", b"orig")];
        write_folder(&tmp.path().join("game"), game_files);
        write_folder(&tmp.path().join("own"), own);
        std::fs::create_dir_all(tmp.path().join("base")).unwrap();
        write_folder(&tmp.path().join("base"), base);
        let sources: Vec<Source> = ["own", "base", "game"]
            .iter()
            .map(|d| Source::open(&tmp.path().join(d)).unwrap())
            .collect();
        let layers: Vec<Layer> = sources.iter().map(|s| Layer::new(s, "").unwrap()).collect();
        changes_with(
            catalog::game(game).unwrap(),
            &layers[0],
            &layers[1..],
            recipe,
            &|_, data| data == b"original",
        )
        .0
    }

    #[test]
    fn levels_alone_are_a_level_pack() {
        let c = contents(
            "keen1",
            &[
                ("LEVEL01.CK1", b"new"),
                ("level02.ck1", b"new"),
                ("README.TXT", b"x"),
                ("SAVED1.CK1", b"save"),
                ("Notes/LEVEL03.CK1", b"not in the root"),
            ],
            &[],
            &Recipe::Episode,
        );
        assert_eq!(
            c,
            Contents {
                levels: 2,
                ..Default::default()
            }
        );
        assert!(c.level_pack());
    }

    #[test]
    fn files_the_game_has_already_change_nothing() {
        let c = contents(
            "keen1",
            &[
                ("LEVEL01.CK1", b"orig"),
                ("EGALATCH.CK1", b"original"),
                ("LEVEL02.CK1", b"new"),
            ],
            &[],
            &Recipe::Episode,
        );
        assert_eq!((c.levels, c.graphics), (1, 0));
        // Nothing changed at all is no level pack.
        let c = contents("keen1", &[("LEVEL01.CK1", b"orig")], &[], &Recipe::Episode);
        assert!(!c.level_pack());
    }

    #[test]
    fn graphics_sound_and_programs_make_a_mod() {
        for (file, data) in [
            ("EGALATCH.CK1", &b"new"[..]),
            ("SOUNDS.CK1", b"new"),
            ("KEEN1.EXE", b"MZ changed"),
        ] {
            let c = contents(
                "keen1",
                &[("LEVEL01.CK1", b"new"), (file, data)],
                &[],
                &Recipe::Episode,
            );
            assert!(!c.level_pack(), "{file}");
        }
        // A program of its own that the mod starts, or one its menu starts.
        let own: &[(&str, &[u8])] = &[
            ("LEVEL01.CK1", b"new"),
            ("MENU.EXE", b"MZ menu: RUN.COM"),
            ("RUN.COM", b"run"),
        ];
        let run = |program: &str| Recipe::Program {
            program: program.into(),
            args: Vec::new(),
        };
        assert_eq!(contents("keen1", own, &[], &run("MENU.EXE")).program, 2);
        assert_eq!(contents("keen1", own, &[], &run("RUN.COM")).program, 1);
        // Patchers, unpackers and readme viewers aren't the game's program.
        let c = contents(
            "keen1",
            &[
                ("LEVEL01.CK1", b"new"),
                ("CK1PATCH.EXE", b"MZ patcher"),
                ("UNLZEXE.EXE", b"MZ unpacker"),
                ("LIST.COM", b"viewer"),
            ],
            &[],
            &patch("LEVELS.PAT"),
        );
        assert!(c.level_pack(), "{c:?}");
        // A batch file starts the game's, and shows a readme with another.
        let c = contents(
            "keen1",
            &[
                ("LEVEL01.CK1", b"new"),
                ("LIST.COM", b"viewer"),
                ("MYKEEN.EXE", b"MZ own"),
                ("PLAY.BAT", b"@LIST README.TXT\r\nMYKEEN\r\n"),
            ],
            &[],
            &Recipe::Batch {
                file: "PLAY.BAT".into(),
            },
        );
        assert_eq!(c.program, 1);
    }

    #[test]
    fn texts_dont_make_a_mod() {
        let pat = b"%ext ck1\n%version 1.31\n%level.hint 2\nA hint\n\n\
            %patch $1C801 \"I am dead\" $0A $00\n%patch $1C870 $0A $00\n\
            %patch $15F02 $A $0 $20 $20 \"Story\" $A $0\n%end\n%patch $10 $90\n";
        let c = contents(
            "keen1",
            &[
                ("LEVEL01.CK1", b"new"),
                ("STORYTXT.CK1", b"story"),
                ("levels.pat", pat),
            ],
            &[],
            &patch("levels.pat"),
        );
        assert_eq!(
            c,
            Contents {
                levels: 1,
                texts: 5,
                ..Default::default()
            }
        );
        assert!(c.level_pack());
    }

    #[test]
    fn code_patches_make_a_mod() {
        for line in [
            "%patch $4F43 $31 $C0 $A3",
            "%patch $4F43 $74 $42",
            "%patch $2F206 $0002W\n $0005W",
            "%patchfile $130F8 TILES.TLI",
            "%egahead EGAHEAD.CK1",
        ] {
            let pat = format!("%ext ck1\n{line}\n");
            let c = contents(
                "keen1",
                &[("LEVEL01.CK1", b"new"), ("levels.pat", pat.as_bytes())],
                &[],
                &patch("levels.pat"),
            );
            assert!(!c.level_pack(), "{line}");
        }
    }

    #[test]
    fn files_a_patch_loads_are_what_they_hold() {
        let tile_info = vec![0u8; 23688];
        let screen: Vec<u8> = [0xB0, 0x01].repeat(2000);
        let banner: Vec<u8> = [0x20, 0x1F].repeat(480);
        let code: Vec<u8> = [0x55, 0x8B, 0xEC, 0x90].repeat(100);
        let pat = b"%ext ck5\n\
            %patchfile $25B22 tileinfo.ck5\n%patchfile $25B22 \"THING.TXT\"\n\
            %patchfile $1FDE0 story.ck5\n\
            %patchfile $20CD8 startup.ck5\n%patchfile $20CD7 CK5LOAD.BIN\n\
            %patchfile $1234 HACK.BIN\n%end\n";
        let c = contents(
            "keen5",
            &[
                ("GAMEMAPS.CK5", b"new"),
                ("tileinfo.ck5", &tile_info),
                ("THING.TXT", &tile_info),
                ("story.ck5", b"Keen was\r\nbored again.\r\n\x1a"),
                ("startup.ck5", &screen),
                ("CK5LOAD.BIN", &banner),
                ("HACK.BIN", &code),
                ("ck55.pat", pat),
            ],
            &[],
            &patch("ck55.pat"),
        );
        // Tile info is graphics, text and text screens text; each counts as
        // the file and as the directive loading it (THING.TXT, a document by
        // its name, only as the directive).
        assert_eq!(
            c,
            Contents {
                levels: 1,
                graphics: 3,
                texts: 6,
                program: 2,
                ..Default::default()
            }
        );
    }

    #[test]
    fn known_rule_patches_dont_make_a_mod() {
        // The Keen 1 Level Competition's and Lego Levels': items and ammo
        // gone after each level, lives never lost.
        let pat = b"%ext ck1\n\
            %patch $4F43 $31 $C0 $A3 $9E $AA $A3 $A0 $AA $A3 $A2 $AA $A3 $A4 $AA $A3 $9A $AA $A3 $C8 $AA $90 $90 $90 $90 $90 $90 $90\n\
            %patch $8041 $90 $90 $90 $90 # lives\n%end\n";
        let c = contents(
            "keen1",
            &[("LEVEL01.CK1", b"new"), ("stuff.pat", pat)],
            &[],
            &patch("stuff.pat"),
        );
        assert!(c.level_pack(), "{c:?}");
        // The Keen 2 one's, over several lines, cheats off too.
        let pat = b"%patch $7C9A $31 $C0 $A3 $9E $AA $A3 $A0 $AA $A3\n\
            $A2 $AA $A3 $A4 $AA $A3 $9A $AA $A3\n\
            $DE $9A $90 $90 $90 $90 $90 $90 $90\n\
            %patch $0DB0 $C3\n%patch $6D94 $90\n%end\n";
        let c = contents(
            "keen2",
            &[("LEVEL01.CK2", b"new"), ("patches.PAT", pat)],
            &[],
            &patch("patches.PAT"),
        );
        assert!(c.level_pack(), "{c:?}");
        // The Art Pass Competition's: 32 levels in Keen 3.
        let pat = b"%ext ck3\n%patch $8AE2  $90 $90 $80 $BF $26 $9D $00\n\
            %patch $8D9A  $90 $90 $80 $BF $25 $9D $00\n\
            %patch $9944  $90 $90 $C6 $87 $26 $9D $00 $90\n%patch $994F  $20\n\
            %patch $8DE1  $90 $90 $C6 $87 $25 $9D $01 $90\n%patch $8BF9  $20\n%end";
        let c = contents(
            "keen3",
            &[("LEVEL01.CK3", b"new"), ("xkyk3ld.pat", pat)],
            &[],
            &patch("xkyk3ld.pat"),
        );
        assert!(c.level_pack(), "{c:?}");
        // Only in the game it was made for.
        let pat = b"%ext ck2\n%patch $8041 $90 $90 $90 $90\n";
        let c = contents(
            "keen2",
            &[("LEVEL01.CK2", b"new"), ("stuff.pat", pat)],
            &[],
            &patch("stuff.pat"),
        );
        assert!(!c.level_pack());
    }

    #[test]
    fn a_pack_over_a_mod_is_judged_by_what_it_adds() {
        let base_pat = b"%ext ck3\n%patchfile $184E0 HAMARTIA.CK3\n%patch $A08C $00 $01\n";
        let base: &[(&str, &[u8])] = &[
            ("stuff.pat", base_pat),
            ("HAMARTIA.CK3", b"\x55\x8B\xEC"),
            ("EGALATCH.CK3", b"mod graphics"),
        ];
        // The whole mod below along, its patch with level names added.
        let own_pat = b"%ext ck3\r\n%patchfile 0x184E0  HAMARTIA.CK3 # same\r\n\
            %patch $A08C $00 $01\r\n%level.name 1\r\nNew\r\n";
        let c = contents(
            "keen3",
            &[
                ("stuff.pat", own_pat),
                ("HAMARTIA.CK3", b"\x55\x8B\xEC"),
                ("EGALATCH.CK3", b"mod graphics"),
                ("LEVEL01.CK3", b"new"),
            ],
            base,
            &patch("stuff.pat"),
        );
        assert_eq!(
            c,
            Contents {
                levels: 1,
                texts: 1,
                ..Default::default()
            }
        );
        // A file the patch below loads is what it loads it as: code here.
        let c = contents(
            "keen3",
            &[("HAMARTIA.CK3", b"\x55\x8B\xED"), ("LEVEL01.CK3", b"new")],
            base,
            &Recipe::Episode,
        );
        assert_eq!(c.program, 1);
    }

    #[test]
    fn galaxy_levels_and_their_header() {
        let pat = b"%ext ck4\n%version 1.4\n%maphead MAPHEAD.CK4\n%gamemaps custmaps.ck4\n\
            %level.name 1\nBorder Village\n%level.entry 1\nKeen enters\nthe village\n%end\n";
        let c = contents(
            "keen4",
            &[
                ("custmaps.ck4", b"maps"),
                ("MAPHEAD.CK4", b"head"),
                ("TILEINFO.TED", b"editor"),
                ("keen4.pat", pat),
            ],
            &[],
            &patch("keen4.pat"),
        );
        assert_eq!(
            c,
            Contents {
                levels: 4,
                texts: 2,
                ..Default::default()
            }
        );
        assert!(c.level_pack());
        let c = contents(
            "keen4",
            &[("GAMEMAPS.CK4", b"maps"), ("EGAGRAPH.CK4", b"graphics")],
            &[],
            &Recipe::Episode,
        );
        assert_eq!((c.levels, c.graphics), (1, 1));
    }

    #[test]
    fn a_batch_files_patches_count() {
        let c = contents(
            "keen1",
            &[
                ("LEVEL01.CK1", b"new"),
                ("PLAY.BAT", b"@echo off\r\nCK1PATCH EASY.PAT\r\n"),
                ("EASY.PAT", b"%ext ck1\n%patch $10 $90\n"),
                ("unused.pat", b"%ext ck1\n%patch $10 $90\n"),
            ],
            &[],
            &Recipe::Batch {
                file: "PLAY.BAT".into(),
            },
        );
        assert_eq!((c.levels, c.program), (1, 1));
    }

    #[test]
    fn renamed_files_are_what_they_replace() {
        let mut image = vec![0u8; 0x40];
        image[0x20..0x28].copy_from_slice(b"EGALATCH");
        let d = |line: &str| directives(line).remove(0);
        let vorticons = Engine::Vorticons;
        assert_eq!(
            d("%patch $20 \"NEW_LTCH.CK1\"").category(vorticons, Some(&image)),
            Some(Category::Graphics)
        );
        assert_eq!(
            d("%patch $20 \"LEVEL\"").category(vorticons, Some(&image)),
            Some(Category::Text)
        );
        assert_eq!(
            d("%patch $20 \"LEVEL01.NEW\"").category(vorticons, None),
            Some(Category::Level)
        );
        // Text that only looks like a file name (Xky Tuned's "N.STUN").
        assert_eq!(
            d("%patch $30 \"N.STUN\"").category(vorticons, Some(&image)),
            Some(Category::Text)
        );
    }

    #[test]
    fn directives_compare_without_comments_and_spacing() {
        let a = directives("%patch $10 $01   # first\n  $02\n%end\n%patch $20 $00");
        let b = directives("# header\n%PATCH  $10 $01 $02\n");
        assert_eq!(a, b);
        assert_eq!(a[0].words, ["$10", "$1", "$2"]);
    }
}
