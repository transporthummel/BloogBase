//! What is known about each game, and about each source mod with things of
//! its own: what the values in its levels' info plane stand for, its sprites,
//! sounds and tiles. One file each, which holds all that is special about it;
//! another source mod is a file here, a line in [`ALL`] and its `things` in
//! `new_levels::source_mods`.

mod atroxian;
mod foray;
mod gold;
mod infiltration;
mod kdreams;
mod keen1;
mod keen2;
mod keen3;
mod keen4;
mod keen5;
mod keen6;
mod shadowlands;

use std::collections::BTreeMap;

use keen_graphics::Image;
use keen_graphics::tiles::TRANSPARENT;

use crate::catalog::Engine;

/// By the game's id, or the name `new_levels::own_things` has for a source
/// mod's.
static ALL: [(&str, Tables); 13] = [
    ("keen1", keen1::TABLES),
    ("keen2", keen2::TABLES),
    ("keen3", keen3::TABLES),
    ("keen4", keen4::TABLES),
    ("keen5", keen5::TABLES),
    ("keen6", keen6::TABLES),
    ("kdreams", kdreams::TABLES),
    ("shadowlands", shadowlands::TABLES),
    ("infiltration", infiltration::TABLES),
    ("atroxian", atroxian::TABLES),
    ("foray", foray::TABLES),
    ("gold", gold::TABLES),
    ("gold-2027", gold::TABLES_2027),
];

/// The tables named `id`; there are some for every game.
pub(super) fn tables(id: &str) -> Option<&'static Tables> {
    ALL.iter().find(|(name, _)| *name == id).map(|(_, t)| t)
}

pub(super) struct Tables {
    /// Whose program it's built on: Keen Dreams Gold Edition is played in
    /// place of Keen 4, but made from Keen Dreams.
    pub engine: Engine,
    /// Those of the game a source mod is built on come first.
    enemies: &'static [&'static [Kind]],
    pub items: &'static [Kind],
    /// Where everything but the items starts, Keen first.
    places: &'static [&'static [Place]],
    /// The values that put Keen in a level: on foot, on the world map (as some
    /// mods have him in all levels) and swimming. Not for Keen 1-3.
    pub keens: &'static [u16],
    /// The items that aren't put where their tile is.
    item_places: &'static [Place],
    /// For the world map of Keen 1-3.
    pub early_map: Option<EarlyMap>,
    /// What each sound is for, by number, as in the app's
    /// `inside.soundNames`; `-` where the source doesn't tell. Empty where
    /// that isn't known, and for Keen 1-3, whose files have names.
    sounds: &'static str,
    /// The music of Keen 4-6 as fans call it
    /// (<https://keenwiki.shikadi.net/wiki/Patch:Music>), by number.
    pub music: &'static [&'static str],
    /// The chunk of the first sprite, which the tables count from.
    pub first_sprite: usize,
    /// The sprite of the game that a source mod built on it lacks: those
    /// after it are one lower than in the tables.
    gone: Option<usize>,
    /// How many sprites there are; the demos have fewer, numbered
    /// otherwise.
    pub sprites: usize,
    pub list: List,
    /// The points of the items the game's list of them starts with.
    pub points: &'static [u16],
    /// The items those points are for, in order.
    pub point_items: &'static [&'static str],
    /// How many background and foreground tiles there are; several where
    /// releases differ.
    pub tiles: &'static [(usize, usize)],
    /// Further items of Keen 1-3 by what their tiles do.
    pub more_tile_items: &'static [(u16, &'static str)],
    /// Tiles that are other items than what they do says.
    pub renamed_tiles: &'static [(u16, &'static str)],
    /// The file a source mod keeps its map header and tile properties in;
    /// `None` where they are in its program.
    pub head_file: Option<&'static str>,
    /// Whether the names are the mod's own, not the original game's.
    pub own_names: bool,
    /// The value the tables list what a value of the info plane stands for
    /// in a level under; `None` where nothing is there when the level starts.
    pub meaning: fn(level: u8, value: u16) -> Option<u16>,
}

/// Where the program's list is that says what each value of the info plane
/// becomes, in the release mods are made for.
#[derive(Clone, Copy)]
pub(super) struct List {
    pub at: usize,
    /// Its first two words.
    pub first: [u16; 2],
    /// The last value it's for; Keen 1 and 2 treat the others apart.
    pub last: u16,
}

/// What is on the world map of Keen 1-3, where Keen has sprites of his own.
pub(super) struct EarlyMap {
    pub keen: Place,
    /// Keen 3's Messie, and what its way over the water is marked with.
    pub messie: Option<Place>,
}

const VORTICONS: Tables = Tables {
    engine: Engine::Vorticons,
    early_map: Some(EarlyMap {
        keen: place(&[255], 0x24, [0, 0], 0),
        messie: None,
    }),
    points: VORTICONS_POINTS,
    point_items: VORTICONS_POINT_ITEMS,
    ..GALAXY
};

/// What the games from Keen 4 on have in common.
const GALAXY: Tables = Tables {
    engine: Engine::Galaxy,
    enemies: &[],
    items: &[],
    places: &[],
    keens: &[1, 2, 3],
    item_places: &[],
    early_map: None,
    sounds: "",
    music: &[],
    first_sprite: 0,
    gone: None,
    sprites: 0,
    list: List {
        at: 0,
        first: [0; 2],
        last: 0,
    },
    points: GALAXY_POINTS,
    point_items: GALAXY_POINT_ITEMS,
    tiles: &[],
    more_tile_items: &[],
    renamed_tiles: &[],
    head_file: None,
    own_names: false,
    meaning: |_, value| Some(value),
};

const DREAMS: Tables = Tables {
    engine: Engine::Dreams,
    tiles: &[(1440, 1206)],
    ..GALAXY
};

/// A source mod that has nothing of the game it's played in place of.
const SOURCE_MOD: Tables = Tables {
    // Its program isn't patched, so the list isn't looked for.
    list: keen4::TABLES.list,
    ..GALAXY
};

impl Tables {
    pub fn enemies(&self) -> impl Iterator<Item = &'static Kind> + Clone + use<> {
        self.enemies.iter().copied().flatten()
    }

    /// The enemies, then the items.
    pub fn kinds(&self) -> impl Iterator<Item = &'static Kind> + Clone + use<> {
        self.enemies().chain(self.items)
    }

    pub fn places(&self) -> impl Iterator<Item = &'static Place> + use<> {
        self.places.iter().copied().flatten()
    }

    /// The values of the info plane that stand for something, items aside.
    pub fn placed_values(&self) -> impl Iterator<Item = u16> + use<> {
        self.places().flat_map(|p| p.values).copied()
    }

    /// How the item `value` stands for is put in the level, where `sprite` is
    /// its usual one.
    pub fn item_place(&self, value: u16, sprite: usize) -> Place {
        let own = self.item_places.iter().find(|p| p.values.contains(&value));
        own.copied().unwrap_or(place(&[], sprite, [0, 0], 2))
    }

    /// The sprite Keen starts the levels with.
    pub fn keen(&self) -> usize {
        self.places().next().map_or(0, |p| p.sprite)
    }

    /// Where sprite `n` of the tables is among those of the graphics file.
    fn index(&self, n: usize) -> Option<usize> {
        let gone = self.gone.is_some_and(|gone| n > gone);
        n.checked_sub(self.first_sprite + usize::from(gone))
    }

    /// Where the picture to show for sprite `n` of the tables is among
    /// `sprites`.
    pub fn shown_sprite(&self, sprites: &[Option<Image>], n: usize) -> Option<usize> {
        first_visible(sprites, self.index(n)?)
    }

    /// The ids of all `count` sounds; none where there are more or fewer than
    /// known, as their numbers may stand for others then.
    pub fn sound_ids(&self, count: usize) -> Vec<Option<&'static str>> {
        let ids: Vec<_> = self.sounds.split_whitespace().collect();
        if ids.len() != count {
            return Vec::new();
        }
        ids.into_iter()
            .map(|id| (id != "-").then_some(id))
            .collect()
    }
}

/// The number of sprite `n`, or of one of the next few where there is next to
/// nothing on it: mods have creatures come out of nowhere.
fn first_visible(sprites: &[Option<Image>], n: usize) -> Option<usize> {
    let visible = |n: &usize| {
        let image = sprites.get(*n).and_then(Option::as_ref);
        image.is_some_and(|i| {
            let drawn = i.pixels.iter().filter(|&&p| p != TRANSPARENT).count();
            drawn * 20 >= i.pixels.len()
        })
    };
    let there = sprites.get(n)?.is_some();
    (n..n + 4).find(visible).or(there.then_some(n))
}

// The enemies and items are from KeenWiki's "Patch:Sprite spawning",
// "Patch:Sprite cache" and "Patch:Items", whose sprites count from the first
// chunk of the graphics file. Platforms, doors and what's on the world map
// only are left out.

/// An enemy or item the level editor puts in the info plane.
pub(super) struct Kind {
    /// The name in the original game; one starting with a small letter is
    /// a key to translate.
    pub id: &'static str,
    /// As `Thing::look`: another one of a mod's with the same `id`.
    pub look: u8,
    /// The sprite to show, by its number in the release most mods are for.
    pub sprite: Option<usize>,
    /// The values that stand for it on every difficulty, from normal on and
    /// on hard only.
    pub values: [&'static [u16]; 3],
    /// For one that is built of the level's tiles, or sits in them: those
    /// to show. The sprite alone is for where a mod has nothing there.
    pub tiles: Option<Cutout>,
}

/// The tiles of a level around a place in it.
#[derive(Clone, Copy)]
pub(super) struct Cutout {
    /// How many there are left of the place and above it.
    pub left: usize,
    pub above: usize,
    pub width: usize,
    pub height: usize,
    /// Whether the sprite is on them from the start.
    pub with_sprite: bool,
}

const fn kind(id: &'static str, sprite: usize, values: [&'static [u16]; 3]) -> Kind {
    Kind {
        id,
        look: 0,
        sprite: Some(sprite),
        values,
        tiles: None,
    }
}

/// One that is the same on every difficulty, as all in Keen 1-3.
const fn one(id: &'static str, sprite: usize, values: &'static [u16]) -> Kind {
    kind(id, sprite, [values, &[], &[]])
}

/// What another one of the same `id` looks like in the levels at night of
/// Keen Dreams Gold Edition.
const fn at_night(id: &'static str, sprite: usize, values: &'static [u16]) -> Kind {
    Kind {
        look: 1,
        ..one(id, sprite, values)
    }
}

/// One in Keen 1-3 that is shown with the tiles around it.
const fn built(id: &'static str, sprite: usize, values: &'static [u16], tiles: Cutout) -> Kind {
    Kind {
        tiles: Some(tiles),
        ..one(id, sprite, values)
    }
}

/// Of each value of the info plane, what it is and from which difficulty on.
pub(super) type ByValue = BTreeMap<u16, (&'static Kind, usize)>;

pub(super) fn by_value(kinds: impl Iterator<Item = &'static Kind>) -> ByValue {
    let mut by_value = ByValue::new();
    for kind in kinds {
        for (from, values) in kind.values.iter().enumerate() {
            by_value.extend(values.iter().map(|&v| (v, (kind, from))));
        }
    }
    by_value
}

// Where things are put is measured: what the original programs (v1.31, v1.4
// and Keen Dreams v1.13) do with each value, run one by one
// (`.local/scripts/spawns/`). Of those that start to either side by chance,
// the one the list of enemies shows. Lasers have no sprite until they fire;
// they're shown by their shot. Not listed is what is built of the level's
// tiles only: Keen 1's ice cannons, Keen 3's guns and the Mangling Machine.

/// How the game puts something in the level.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    /// The values of the info plane that stand for it.
    pub values: &'static [u16],
    /// The sprite it starts with, numbered as [`Kind::sprite`].
    pub sprite: usize,
    /// How far right and down of its tile, in sixteenths of a pixel.
    pub offset: [i32; 2],
    /// Those with a higher one are drawn over the others, those with
    /// [`IN_FRONT`] over every tile too.
    pub priority: u8,
    /// The easiest and the hardest difficulty it's there on; its value may
    /// have it there from a later one on.
    pub from: usize,
    pub last: usize,
    /// Drawn upside down.
    pub flipped: bool,
}

pub(super) const IN_FRONT: u8 = 3;
pub(super) const HARD: usize = 2;

const fn place(values: &'static [u16], sprite: usize, offset: [i32; 2], priority: u8) -> Place {
    Place {
        values,
        sprite,
        offset,
        priority,
        from: 0,
        last: HARD,
        flipped: false,
    }
}

/// One that is there up to difficulty `last` only.
const fn up_to(last: usize, place: Place) -> Place {
    Place { last, ..place }
}

/// One that is there from `difficulty` on.
const fn from(difficulty: usize, place: Place) -> Place {
    Place {
        from: difficulty,
        ..place
    }
}

/// One that is there on `difficulty` only.
const fn only(difficulty: usize, place: Place) -> Place {
    from(difficulty, up_to(difficulty, place))
}

/// One that is drawn upside down, without the sprite's own way down.
const fn flipped(place: Place) -> Place {
    Place {
        flipped: true,
        ..place
    }
}

pub(super) const POINTS: [&str; 6] = [
    "points100",
    "points200",
    "points500",
    "points1000",
    "points2000",
    "points5000",
];
/// Keen 4-6 list the gems first, then the points, the extra life and the
/// raygun.
pub(super) const GALAXY_POINTS: &[u16] = &[0, 0, 0, 0, 100, 200, 500, 1000, 2000, 5000];
const GALAXY_POINT_ITEMS: &[&str] = &[
    "redGem",
    "yellowGem",
    "blueGem",
    "greenGem",
    POINTS[0],
    POINTS[1],
    POINTS[2],
    POINTS[3],
    POINTS[4],
    POINTS[5],
    "extraLife",
    "raygun",
];
/// Keen 1-3 by what their tiles do, from 6 on.
pub(super) const VORTICONS_POINTS: &[u16] = &[500, 100, 200, 1000, 5000];
pub(super) const VORTICONS_POINT_ITEMS: &[&str] =
    &[POINTS[2], POINTS[0], POINTS[1], POINTS[3], POINTS[5]];

#[cfg(test)]
mod tests {
    use super::*;

    fn of(id: &str) -> &'static Tables {
        tables(id).unwrap()
    }

    #[test]
    fn every_game_has_tables() {
        for game in crate::catalog::games() {
            assert!(tables(&game.id).is_some(), "{}", game.id);
        }
    }

    /// Every value of the info plane is one thing only.
    #[test]
    fn values_stand_for_one_thing() {
        for (id, tables) in &ALL {
            let mut values: Vec<u16> = tables.kinds().flat_map(|k| k.values.concat()).collect();
            let count = values.len();
            values.sort();
            values.dedup();
            assert_eq!(values.len(), count, "{id}");
        }
    }

    /// Only what is built of tiles has no place.
    #[test]
    fn every_enemy_has_a_place() {
        for (id, tables) in &ALL {
            let placed: Vec<u16> = tables.placed_values().collect();
            let without: Vec<&str> = by_value(tables.enemies())
                .iter()
                .filter(|(v, _)| !placed.contains(v))
                .map(|(_, (kind, _))| kind.id)
                .collect();
            let expected: &[&str] = match *id {
                "keen1" => &["iceCannon"; 4],
                "keen3" => &["gun", "gun", "Mangling Machine"],
                "atroxian" => &["Atroxian Power Grid"],
                _ => &[],
            };
            assert_eq!(without, expected, "{id}");
        }
    }

    #[test]
    fn keen_stands_first() {
        let first = [
            "keen1", "keen2", "keen3", "keen4", "keen5", "keen6", "kdreams",
        ]
        .map(|id| of(id).keen());
        assert_eq!(first, [0, 0, 0, 130, 108, 52, 72]);
    }

    #[test]
    fn sprites_after_the_one_a_source_mod_lacks_are_one_lower() {
        let index = |id| [130, 240, 242, 520].map(|n| of(id).index(n));
        assert_eq!(index("keen4"), [6, 116, 118, 396].map(Some));
        assert_eq!(index("shadowlands"), [6, 116, 117, 395].map(Some));
        assert_eq!(of("keen4").index(5), None);
    }

    #[test]
    fn a_creature_is_shown_where_it_can_be_seen() {
        let image = |drawn: usize| {
            let mut pixels = vec![TRANSPARENT; 100];
            pixels[..drawn].fill(2);
            Some(Image {
                width: 10,
                height: 10,
                pixels,
            })
        };
        let sprites = [image(1), None, image(50), image(60)];
        assert_eq!(first_visible(&sprites, 0), Some(2));
        assert_eq!(first_visible(&sprites[..2], 0), Some(0));
        assert_eq!(first_visible(&sprites, 3), Some(3));
        assert_eq!(first_visible(&sprites, 4), None);
    }

    #[test]
    fn foray_in_the_forest_shows_found_plushies_in_its_first_level() {
        let meaning = |id, level, value| (of(id).meaning)(level, value);
        assert_eq!(meaning("foray", 1, 82), None);
        assert_eq!(meaning("foray", 12, 82), Some(82));
        assert_eq!(meaning("foray", 1, 81), Some(81));
        assert_eq!(meaning("keen5", 1, 82), Some(82));
    }

    #[test]
    fn keen_dreams_gold_has_other_things_at_night() {
        let gold = of("gold");
        let by_value = by_value(gold.kinds());
        let there = |n, value| {
            let (kind, _) = by_value.get(&(gold.meaning)(n, value)?)?;
            Some((kind.id, kind.look))
        };
        assert_eq!(there(22, 36), Some(("Horseradish", 0)));
        assert_eq!(there(23, 36), Some(("Bean Seed", 0)));
        assert_eq!(there(22, 21), Some(("points100", 0)));
        assert_eq!(there(46, 21), Some(("points100", 1)));
        assert_eq!(there(46, 41), Some(("Broccolash", 0)));
        assert_eq!(there(21, 35), Some(("Mortimer McMire", 0)));
        assert_eq!(there(20, 35), None);
        // A door there.
        assert_eq!(there(18, 61), None);
        assert_eq!(there(26, 65), Some(("Rover", 0)));
        assert_eq!(there(7, 65), None);
    }

    #[test]
    fn keen_dreams_gold_has_a_note_in_place_of_the_kid() {
        let kid = |id| by_value(of(id).kinds()).contains_key(&1062);
        assert!(kid("gold"));
        assert!(!kid("gold-2027"));
        assert_eq!(
            of("gold").kinds().count(),
            of("gold-2027").kinds().count() + 1
        );
    }

    #[test]
    fn names_the_sounds_by_number() {
        let at = |id, count, n: usize| of(id).sound_ids(count)[n];
        assert_eq!(at("keen4", 52, 42), Some("burp"));
        assert_eq!(at("keen5", 64, 63), Some("elevatorDoor"));
        assert_eq!(at("keen6", 60, 51), Some("ceilickAttack"));
        assert_eq!(at("kdreams", 28, 24), Some("grapeScreams"));
        assert_eq!(at("shadowlands", 54, 53), Some("stingaruJumps"));
        assert_eq!(at("atroxian", 52, 27), Some("checkpoint"));
        assert_eq!(at("foray", 69, 68), Some("fungus"));
        assert_eq!(at("gold", 30, 28), Some("keenwalksnd"));
        // The source has only a number for it.
        assert_eq!(at("keen4", 52, 6), None);
        assert!(of("keen5").sound_ids(77).is_empty());
        assert!(of("keen1").sound_ids(50).is_empty());
    }

    #[test]
    fn the_app_has_a_name_for_each_sound() {
        let names_of = |json: &str| -> serde_json::Value {
            serde_json::from_str::<serde_json::Value>(json).unwrap()["inside"]["soundNames"].take()
        };
        let locales = [
            names_of(include_str!("../../../src/locales/en.json")),
            names_of(include_str!("../../../src/locales/de.json")),
        ];
        for id in ALL.iter().flat_map(|(_, t)| t.sounds.split_whitespace()) {
            assert!(
                id == "-" || locales.iter().all(|l| l[id].is_string()),
                "{id}"
            );
        }
    }
}
