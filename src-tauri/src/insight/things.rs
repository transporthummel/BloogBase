//! The enemies and items in the levels of a game or mod
//! (`.local/plans/mod-insight.md`, phase 3): how many there are where, and
//! what they look like there. Read when asked; nothing is stored.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use keen_graphics::Image;
use keen_graphics::tiles::{TRANSPARENT, Tile, Tiles};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::looks::{ItemTile, lead, looks};
use super::pictures::{data_url, png_in};
use super::report::{LevelKind, Opened, Program, kind_of};
use crate::catalog::{Engine, Game};
use crate::covers::Colors;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::paths::{free_folder_name, safe_name};

/// Empty where they can't be told: most source mods have their own.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Things {
    /// Keen first, where there's a picture of him.
    pub enemies: Vec<Thing>,
    pub items: Vec<Thing>,
    /// Whether the levels can be drawn with their sprites.
    pub sprites: bool,
    /// Whether the names are the mod's own, not the original game's.
    pub own_names: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Thing {
    /// The name in the original game; one starting with a small letter is
    /// a key to translate.
    pub id: String,
    /// Mods may have several that give the same but look different: 0 for
    /// the one there is most of.
    pub look: u8,
    /// A `data:` URL of a PNG, as the mod has it.
    pub image: Option<String>,
    /// What it gives, where the game's list of points is found.
    pub points: Option<u32>,
    /// Where it is, by level number; empty for Keen, who is in all.
    pub levels: Vec<Places>,
}

/// How many there are in a level when playing on easy, normal and hard.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Places {
    pub level: u8,
    pub easy: u32,
    pub normal: u32,
    pub hard: u32,
}

/// An enemy or item the level editor puts in the info plane.
pub(super) struct Kind {
    pub id: &'static str,
    /// As [`Thing::look`]: another one of a mod's with the same `id`.
    look: u8,
    /// The sprite to show, by its number in the release most mods are for.
    pub sprite: Option<usize>,
    /// The values that stand for it on every difficulty, from normal on and
    /// on hard only.
    values: [&'static [u16]; 3],
    /// For one that is built of the level's tiles, or sits in them: those
    /// to show. The sprite alone is for where a mod has nothing there.
    tiles: Option<Cutout>,
}

/// The tiles of a level around a place in it.
#[derive(Clone, Copy)]
struct Cutout {
    /// How many there are left of the place and above it.
    left: usize,
    above: usize,
    width: usize,
    height: usize,
    /// Whether the sprite is on them from the start.
    with_sprite: bool,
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

// From KeenWiki's "Patch:Sprite spawning", "Patch:Sprite cache" and
// "Patch:Items", whose sprites count from the first chunk of the graphics
// file. Platforms, doors and what's on the world map only are left out.

const KEEN1_ENEMIES: &[Kind] = &[
    one("Yorp", 0x30, &[1]),
    one("Garg", 0x3C, &[2]),
    one("Vorticon", 0x4E, &[3]),
    one("Butler Robot", 0x60, &[4]),
    one("Tank Robot", 0x6A, &[5]),
    // Its only sprite is the ice it shoots.
    built(
        "iceCannon",
        0x70,
        &[6, 7, 8, 9],
        Cutout {
            left: 0,
            above: 0,
            width: 2,
            height: 2,
            with_sprite: false,
        },
    ),
];
const KEEN2_ENEMIES: &[Kind] = &[
    one("Vorticon", 0x52, &[1]),
    one("Vorticon Youth", 0x30, &[2]),
    one("Vorticon Elite", 0x58, &[3]),
    one("Scrub", 0x66, &[4]),
    one("Guard Robot", 0x78, &[5]),
    // The spark in its glass dome.
    built(
        "Tantalus Ray",
        0x80,
        &[7],
        Cutout {
            left: 1,
            above: 1,
            width: 3,
            height: 2,
            with_sprite: true,
        },
    ),
];
const KEEN3_ENEMIES: &[Kind] = &[
    one("Vorticon", 0x47, &[1, 11]),
    one("Vortikid", 0x2F, &[2]),
    one("Vortimom", 0x55, &[3]),
    one("Meep", 0x78, &[4]),
    one("Vortininja", 0x4D, &[5]),
    one("Foob", 0x5D, &[6]),
    one("ball", 0x6D, &[7]),
    one("jack", 0x6E, &[8]),
    // On a panel of the Mangling Machine.
    built(
        "spark",
        0x72,
        &[12],
        Cutout {
            left: 0,
            above: 0,
            width: 1,
            height: 1,
            with_sprite: true,
        },
    ),
    one("heart", 0x92, &[13]),
    // One that shoots to the side; it has no sprite.
    Kind {
        id: "gun",
        look: 0,
        sprite: None,
        values: [&[14, 15], &[], &[]],
        tiles: Some(Cutout {
            left: 1,
            above: 0,
            width: 2,
            height: 1,
            with_sprite: false,
        }),
    },
    Kind {
        id: "Mangling Machine",
        look: 0,
        sprite: None,
        // Its left foot; its hands and the other foot count for it.
        values: [&[17], &[], &[]],
        tiles: None,
    },
];
const KEEN4_ENEMIES: &[Kind] = &[
    kind("Berkeloid", 503, [&[5], &[49], &[50]]),
    kind("Wormouth", 457, [&[7], &[51], &[52]]),
    kind("Skypest", 443, [&[8], &[45], &[46]]),
    one("Thundercloud", 498, &[9]),
    one("Inchworm", 333, &[11]),
    one("Bounder", 491, &[12]),
    kind("Blue Eagle", 367, [&[76], &[77], &[78]]),
    one("egg", 362, &[13]),
    kind("Lick", 469, [&[14], &[47], &[48]]),
    kind("Dopefish", 404, [&[15], &[87], &[88]]),
    one("Schoolfish", 421, &[16]),
    kind("Sprite", 431, [&[17], &[23], &[24]]),
    one("Treasure Eater", 338, &[18]),
    one("Mimrock", 388, &[19]),
    kind("Arachnut", 425, [&[20], &[73], &[74]]),
    one("Mad Mushroom", 325, &[21]),
    kind("Poison Slug", 315, [&[22], &[43], &[44]]),
    one("mine", 440, &[69, 70, 71, 72]),
    kind(
        "dart",
        380,
        [&[53, 54, 55, 56], &[79, 80, 81, 82], &[83, 84, 85, 86]],
    ),
    one("Council Member", 356, &[4]),
    one("Princess Lindsey", 329, &[6]),
];
const KEEN4_ITEMS: &[Kind] = &[
    one("points100", 227, &[61]),
    one("points200", 229, &[62]),
    one("points500", 231, &[63]),
    one("points1000", 233, &[64]),
    one("points2000", 235, &[65]),
    one("points5000", 237, &[66]),
    one("extraLife", 239, &[67]),
    // The second only if Keen has less than five shots, as in Keen 5 and 6.
    one("raygun", 251, &[68, 34]),
    one("redGem", 242, &[57]),
    one("yellowGem", 244, &[58]),
    one("blueGem", 246, &[59]),
    one("greenGem", 248, &[60]),
    one("wetsuit", 430, &[35]),
];
/// What Return to the Shadowlands has besides Keen 4's, numbered as if it had
/// all of its sprites ([`Known::gone`]).
const SHADOWLANDS_ENEMIES: &[Kind] = &[
    kind("Badoing", 527, [&[36], &[37], &[38]]),
    kind("Witch Doctor", 531, [&[39], &[40], &[41]]),
    kind("Stingaru", 541, [&[89], &[106], &[107]]),
    one("Oracle Janitor", 535, &[33]),
];
/// Of Atroxian Realm, which has none of Keen 4's. The names are KeenWiki's;
/// its source calls the Guard Drone "Krile Guardian" and the Krile Sentry
/// "Moxel".
const ATROXIAN_ENEMIES: &[Kind] = &[
    kind("Atroxian", 385, [&[76], &[77], &[78]]),
    kind("Atroxite", 484, [&[14], &[47], &[48]]),
    one("Atroxus", 414, &[15]),
    one("Axoclaw", 508, &[9]),
    kind("Axosis", 435, [&[20], &[73], &[74]]),
    one("Beetlebone", 335, &[21]),
    one("Dartfrog", 501, &[12]),
    kind("Guard Drone", 513, [&[5], &[49], &[50]]),
    kind("Hornet", 469, [&[7], &[51], &[52]]),
    one("Krile Ghost", 290, &[18]),
    kind("Krile Sentry", 441, [&[17], &[23], &[24]]),
    kind("Larvac", 325, [&[22], &[43], &[44]]),
    kind("Larvbat", 453, [&[8], &[45], &[46]]),
    one("Magmine", 343, &[11]),
    one("Splider", 403, &[19]),
    one("Moving Fireball", 450, &[70, 71, 72]),
    kind(
        "dart",
        392,
        [&[53, 54, 55, 56], &[79, 80, 81, 82], &[83, 84, 85, 86]],
    ),
    // As it starts to explode; until then it's built of tiles.
    one("Atroxian Power Grid", 366, &[4]),
    one("Cyraaun Kriuus Llquo", 364, &[38, 40]),
    one("Elder Caraanae-Augustrus Krislen", 363, &[6]),
];
const ATROXIAN_ITEMS: &[Kind] = &[
    one("points100", 237, &[61]),
    one("points200", 239, &[62]),
    one("points500", 241, &[63]),
    one("points1000", 243, &[64]),
    one("points2000", 245, &[65]),
    one("points5000", 247, &[66]),
    one("extraLife", 249, &[67]),
    // Three extra lives.
    one("3-UP Hyper Star", 340, &[69]),
    one("raygun", 261, &[68, 34]),
    one("redGem", 252, &[57]),
    one("yellowGem", 254, &[58]),
    one("blueGem", 256, &[59]),
    one("greenGem", 258, &[60]),
];
/// Named as in Foray in the Forest's "Cast of Characters" and its list of
/// creatures on KeenWiki. Left out are Efree, who comes when Keen has nothing
/// to do, and what the mad machines of the Janitor clone.
const FORAY_ENEMIES: &[Kind] = &[
    one("Blu Bird", 587, &[23]),
    one("Brain Fucl", 316, &[13]),
    one("Chemolain", 459, &[70]),
    one("Corona Plant", 784, &[76, 77, 78]),
    one("Crocodent", 549, &[24]),
    one("Dickie \"Dig\" Diggens", 685, &[20]),
    one("Dung Beetle", 451, &[69]),
    one("Fat Red Cat", 655, &[10]),
    one("Flying Smirky", 381, &[18]),
    one("Froggo", 701, &[47]),
    one("Fungus Amongus", 445, &[16]),
    one("Gelatin Spoop", 569, &[11]),
    one("Gretenta", 735, &[33]),
    one("Lapis Crab", 617, &[45, 80]),
    one("Leavea Trip", 666, &[36]),
    one("Legbery", 508, &[75]),
    one("Lemon Shark", 661, &[117]),
    one("Levar", 515, &[9]),
    one("Mummy", 796, &[116]),
    one("Nipnap", 780, &[79]),
    one("Nisasi", 774, &[42]),
    one("Optiquat", 431, &[14]),
    one("Pat-o-Pat", 411, &[37, 38]),
    // The second has a doughnut on its back.
    one("Poison Slug", 371, &[22, 123]),
    one("Puffpuff", 503, &[12]),
    one("Purple Tentacle", 532, &[5]),
    one("Salamander", 475, &[74]),
    one("Skypest", 396, &[8]),
    one("Sneaky Tree", 702, &[21]),
    one("Thornbush", 695, &[15]),
    one("Waddle", 715, &[17]),
    one("Wormouth", 488, &[7]),
    one("Zibblinx", 752, &[39]),
    // The second can't be seen until the first has been talked to.
    one("Princess Lindsey", 425, &[6, 89]),
    one("Sleepwalking Council Page", 342, &[48, 50]),
    one(
        "The Janitor",
        414,
        &[
            56, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114,
        ],
    ),
];
const SLUG_SODA: &str = "Super Secret Slug Slime Soda";
const FORAY_ITEMS: &[Kind] = &[
    one("points100", 208, &[61]),
    one("points200", 210, &[62]),
    // The second is a lollipop (`sprites::item_place`).
    one("points500", 212, &[63, 4]),
    one("points1000", 214, &[64]),
    one("points2000", 216, &[65]),
    one("points5000", 218, &[66]),
    // 10000 points.
    one("Flying Doughnut", 383, &[90]),
    one("extraLife", 220, &[67]),
    // The second is only there for who has less than five shots.
    one("raygun", 232, &[68, 34]),
    one("redGem", 223, &[57]),
    one("yellowGem", 225, &[58]),
    one("blueGem", 227, &[59]),
    one("greenGem", 229, &[60]),
    one("Yorp Plushie", 235, &[82]),
    one("Bear Plushie", 237, &[83]),
    one("Keen Plushie", 239, &[84]),
    one("Vorticon Plushie", 241, &[85]),
    one("Garg Plushie", 243, &[86]),
    one("Mortimer Plushie", 245, &[87]),
    // Two tiles, which the game counts.
    Kind {
        id: SLUG_SODA,
        look: 0,
        sprite: None,
        values: [&[], &[], &[]],
        tiles: None,
    },
];
const KEEN5_ENEMIES: &[Kind] = &[
    kind("Sparky", 366, [&[4], &[5], &[6]]),
    kind("Shikadi Mine", 380, [&[7], &[8], &[9]]),
    kind(
        "Slicestar",
        385,
        [&[10, 19, 22], &[11, 20, 23], &[12, 21, 24]],
    ),
    kind("Robo Red", 387, [&[13], &[14], &[15]]),
    kind("Spirogrip", 393, [&[16], &[17], &[18]]),
    kind("Little Ampton", 405, [&[42], &[43], &[44]]),
    kind("Volte-Face", 417, [&[71], &[72], &[73]]),
    kind("Shelley", 428, [&[74], &[75], &[76]]),
    kind("Spindred", 424, [&[77], &[78], &[79]]),
    kind("Shikadi Master", 304, [&[88], &[89], &[90]]),
    kind("Shikadi", 320, [&[99], &[100], &[101]]),
    kind("Shockshund", 337, [&[102], &[103], &[104]]),
    kind("Sphereful", 358, [&[105], &[106], &[107]]),
    kind(
        "laser",
        236,
        [&[45, 46, 47, 48], &[49, 50, 51, 52], &[53, 54, 55, 56]],
    ),
    one("Korath", 294, &[124]),
];
const KEEN5_ITEMS: &[Kind] = &[
    one("points100", 210, &[61]),
    one("points200", 212, &[62]),
    one("points500", 214, &[63]),
    one("points1000", 216, &[64]),
    one("points2000", 218, &[65]),
    one("points5000", 220, &[66]),
    one("extraLife", 222, &[67]),
    one("raygun", 233, &[68, 69]),
    one("redGem", 224, &[57]),
    one("yellowGem", 226, &[58]),
    one("blueGem", 228, &[59]),
    one("greenGem", 230, &[60]),
    one("keycard", 207, &[70]),
];
/// What Operation Station Infiltration has besides Keen 5's, named as its
/// sprites are.
const INFILTRATION_ENEMIES: &[Kind] = &[
    kind("Big Ampton", 448, [&[132], &[133], &[134]]),
    kind("Robo Blue", 460, [&[126], &[127], &[128]]),
    kind("Robo Green", 469, [&[129], &[130], &[131]]),
    kind("Robo Yellow", 482, [&[138], &[139], &[140]]),
    kind("Sparky Jr.", 496, [&[141], &[142], &[143]]),
    kind("Sparky II", 508, [&[149], &[150], &[151]]),
    kind("Sparky III", 521, [&[152], &[153], &[154]]),
    kind("Vlorg", 534, [&[135], &[136], &[137]]),
];
const KEEN6_ENEMIES: &[Kind] = &[
    kind("Bloog", 342, [&[4], &[5], &[6]]),
    one("Blooglet", 351, &[7, 8, 9, 10, 11, 12, 13, 14]),
    kind("Fleex", 239, [&[18], &[19], &[20]]),
    kind("Bobba", 402, [&[41], &[42], &[43]]),
    kind("Nospike", 298, [&[47], &[48], &[49]]),
    kind("Gik", 387, [&[50], &[51], &[52]]),
    kind("Orbatrix", 329, [&[70], &[71], &[72]]),
    kind("Bipship", 269, [&[73], &[74], &[75]]),
    kind("Flect", 317, [&[76], &[77], &[78]]),
    kind("Blorb", 399, [&[79], &[80], &[81]]),
    kind("Ceilick", 246, [&[82], &[83], &[84]]),
    kind("Blooguard", 254, [&[85], &[86], &[87]]),
    kind("Babobba", 285, [&[102], &[103], &[104]]),
    one("laser", 176, &[53, 54, 55, 56]),
    one("Molly", 433, &[21, 22, 23, 24]),
];
const KEEN6_ITEMS: &[Kind] = &[
    one("points100", 150, &[61]),
    one("points200", 152, &[62]),
    one("points500", 154, &[63]),
    one("points1000", 156, &[64]),
    one("points2000", 158, &[65]),
    one("points5000", 160, &[66]),
    one("extraLife", 162, &[67]),
    one("raygun", 173, &[68, 69]),
    one("redGem", 164, &[57]),
    one("yellowGem", 166, &[58]),
    one("blueGem", 168, &[59]),
    one("greenGem", 170, &[60]),
    one("sandwich", 182, &[100]),
    one("rope", 183, &[99]),
    one("passcard", 435, &[101]),
];
const DREAMS_ENEMIES: &[Kind] = &[
    one("Broccolash", 241, &[41]),
    one("Tomatooth", 257, &[42]),
    one("Carrot Courier", 261, &[43]),
    one("Asparagusto", 271, &[45]),
    one("Sour Grape", 279, &[46]),
    one("Tater Trooper", 281, &[47]),
    one("Frenchy", 295, &[49]),
    one("Melon Lips", 309, &[50, 51, 52]),
    one("Squasher", 321, &[57]),
    one("Apel", 329, &[58]),
    one("Pea Pod", 341, &[59]),
    one("Pea Brain", 348, &[60]),
    one("Boobus Tuber", 359, &[61]),
];
const DREAMS_ITEMS: &[Kind] = &[
    one("points100", 172, &[21]),
    one("points200", 174, &[22]),
    one("points500", 176, &[23]),
    one("points1000", 178, &[24]),
    one("points2000", 180, &[25]),
    one("points5000", 182, &[26]),
    one("extraLife", 184, &[27]),
    one("flowerPower", 162, &[29]),
    one("flowerPot", 190, &[30]),
    one("boobusBomb", 192, &[31]),
    one("key", 197, &[32]),
];

/// What a value from level 23 on, at night, stands for in Keen Dreams Gold
/// Edition is listed this much higher, where it's something else there.
const NIGHT: u16 = 1000;
/// From the source of Keen Dreams Gold Edition and what its program does
/// with each value; the creatures are named as in its source and its list of
/// changes. See [`meaning`] for the values over 1000.
const GOLD_ENEMIES: &[Kind] = &[
    one("Broccolash", 382, &[41]),
    one("Tomatooth", 401, &[42]),
    one("Carrot Courier", 409, &[43]),
    one("Asparagusto", 420, &[45]),
    one("Sour Grape", 429, &[46]),
    one("Tater Trooper", 433, &[47]),
    one("Frenchy", 465, &[49]),
    one("Melon Lips", 480, &[50, 51, 52, 53]),
    one("Cantaloupe Lips", 496, &[1050, 1051, 1052, 1053]),
    one("Squasher", 512, &[57]),
    at_night("Squasher", 521, &[1057]),
    one("Apel", 530, &[58]),
    one("Pea Pod", 543, &[59]),
    one("Pea Brain", 554, &[60]),
    one("Celery", 619, &[62]),
    one("Mushroom", 625, &[55]),
    one("Brussels Sprout", 627, &[56]),
    one("Turnip", 631, &[38]),
    one("Cauliflower", 633, &[39]),
    one("Rhubarb", 638, &[40]),
    one("Parsnip", 644, &[37]),
    one("Horseradish", 653, &[36]),
    one("Pumpkin", 654, &[44]),
    one("Eggplant", 657, &[34]),
    one("Pear", 662, &[1698]),
    one("Beet", 666, &[1712]),
    one("Bean Seed", 668, &[1036]),
    one("Baberry", 675, &[1037]),
    one("Kumquat", 678, &[1055]),
    one("Colonel Corn", 681, &[1038]),
    one("Mosquito", 699, &[1039]),
    one("Gargoyle", 689, &[1651]),
    one("Guard Robot", 706, &[1054]),
    one("Steel Cart", 724, &[1056]),
    one("Dream Machine", 688, &[54]),
    one("Boobus Tuber", 563, &[61]),
    one("Mortimer McMire", 726, &[35]),
    one("Vorticon", 712, &[68]),
    one("Snake", 718, &[2006]),
    one("Dave", 719, &[2008]),
    one("Rover", 721, &[759, 2026]),
    one("Pink Owl", 709, &[760]),
    one("Kid", 723, &[1062]),
];
const GOLD_ITEMS: &[Kind] = &[
    one("points100", 267, &[21]),
    at_night("points100", 283, &[1021]),
    one("points200", 269, &[22]),
    at_night("points200", 285, &[1022]),
    one("points500", 271, &[23]),
    at_night("points500", 287, &[1023]),
    one("points1000", 273, &[24]),
    at_night("points1000", 289, &[1024]),
    one("points2000", 275, &[25]),
    at_night("points2000", 291, &[1025]),
    one("points5000", 277, &[26]),
    at_night("points5000", 293, &[1026]),
    one("extraLife", 279, &[27]),
    at_night("extraLife", 295, &[1027]),
    one("Magic Eyeball", 299, &[28]),
    one("flowerPower", 239, &[29]),
    one("flowerPot", 308, &[30]),
    one("Vorticon Hyperpistol", 245, &[1029]),
    one("Vorticon Hyperpistol Ammo", 314, &[1030]),
    one("boobusBomb", 318, &[31, 1067]),
    one("key", 327, &[32]),
    one("Tuberian Royal Keycard", 891, &[67]),
];

/// Of a game, what is known about the levels' info plane and tiles.
pub(super) struct Known {
    pub enemies: Vec<&'static Kind>,
    pub items: &'static [Kind],
    /// The chunk of the first sprite, which the tables count from.
    pub first_sprite: usize,
    /// The sprite of the game that a source mod built on it lacks: those
    /// after it are one lower than in the tables.
    gone: Option<usize>,
    /// How many sprites there are; the demos have fewer, numbered
    /// otherwise.
    pub sprites: usize,
    /// Where the list is that says what each value of the info plane
    /// becomes, with its first two words, in the release mods are made for.
    list: (usize, [u16; 2]),
    /// The points of the items the list starts with.
    points: &'static [u16],
    /// The items those points are for, in order.
    point_items: &'static [&'static str],
}

impl Known {
    /// Where sprite `n` of the tables is among those of the graphics file.
    pub fn index(&self, n: usize) -> Option<usize> {
        let gone = self.gone.is_some_and(|gone| n > gone);
        n.checked_sub(self.first_sprite + usize::from(gone))
    }
}

const POINTS: [&str; 6] = [
    "points100",
    "points200",
    "points500",
    "points1000",
    "points2000",
    "points5000",
];
/// Keen 4-6 list the gems first, then the points, the extra life and the
/// raygun.
const GALAXY_POINTS: &[u16] = &[0, 0, 0, 0, 100, 200, 500, 1000, 2000, 5000];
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
const VORTICONS_POINTS: &[u16] = &[500, 100, 200, 1000, 5000];
const VORTICONS_POINT_ITEMS: &[&str] = &[POINTS[2], POINTS[0], POINTS[1], POINTS[3], POINTS[5]];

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

/// `tables`: as [`Program::tables`].
pub(super) fn known(tables: &str) -> Known {
    let vorticons = |enemies: &'static [Kind], list| Known {
        enemies: enemies.iter().collect(),
        items: &[],
        first_sprite: 0,
        gone: None,
        sprites: 0,
        list,
        points: VORTICONS_POINTS,
        point_items: VORTICONS_POINT_ITEMS,
    };
    let galaxy =
        |enemies: &'static [Kind], items, [first_sprite, sprites]: [usize; 2], list| Known {
            enemies: enemies.iter().collect(),
            items,
            first_sprite,
            gone: None,
            sprites,
            list,
            points: GALAXY_POINTS,
            point_items: GALAXY_POINT_ITEMS,
        };
    match tables {
        "keen1" => vorticons(KEEN1_ENEMIES, (0x1709, [0x1656, 0x1661])),
        "keen2" => vorticons(KEEN2_ENEMIES, (0x3BE2, [0x3B5E, 0x3B68])),
        "keen3" => vorticons(KEEN3_ENEMIES, (0x3BFA, [0x3ADF, 0x3AE9])),
        "keen4" => galaxy(
            KEEN4_ENEMIES,
            KEEN4_ITEMS,
            [124, 397],
            (0xEE85, [0x64, 0x90]),
        ),
        "shadowlands" => Known {
            enemies: KEEN4_ENEMIES.iter().chain(SHADOWLANDS_ENEMIES).collect(),
            sprites: 431,
            gone: Some(241),
            ..known("keen4")
        },
        "atroxian" => galaxy(
            ATROXIAN_ENEMIES,
            ATROXIAN_ITEMS,
            [134, 397],
            // Its program isn't patched, so the list isn't looked for.
            known("keen4").list,
        ),
        "keen5" => galaxy(
            KEEN5_ENEMIES,
            KEEN5_ITEMS,
            [102, 346],
            (0xF4C6, [0x146, 0x170]),
        ),
        "foray" => galaxy(FORAY_ENEMIES, FORAY_ITEMS, [103, 706], known("keen4").list),
        "gold" => galaxy(GOLD_ENEMIES, GOLD_ITEMS, [94, 799], known("keen4").list),
        "infiltration" => Known {
            enemies: KEEN5_ENEMIES.iter().chain(INFILTRATION_ENEMIES).collect(),
            sprites: 436,
            ..known("keen5")
        },
        "keen6" => galaxy(
            KEEN6_ENEMIES,
            KEEN6_ITEMS,
            [46, 390],
            (0xE952, [0x68, 0x92]),
        ),
        _ => Known {
            points: &GALAXY_POINTS[4..],
            point_items: &POINTS,
            ..galaxy(
                DREAMS_ENEMIES,
                DREAMS_ITEMS,
                [71, 297],
                (0x49DD, [0x2A6, 0x2BD]),
            )
        },
    }
}

/// What the game does with the info plane's values, as patched.
pub(super) struct Spawns<'a> {
    pub known: &'a Known,
    pub patched: Option<&'a [u8]>,
    pub original: Option<&'a [u8]>,
}

impl Spawns<'_> {
    /// Of each value that stands for something in the original game, or does
    /// now, the original's value for it: mods may have it become something
    /// else. `others`: values that aren't enemies or items.
    pub fn originals(&self, others: impl Iterator<Item = u16>) -> BTreeMap<u16, u16> {
        let kinds = self.known.enemies.iter().copied().chain(self.known.items);
        let mut values: Vec<u16> = kinds.flat_map(|k| k.values.concat()).collect();
        values.extend(others);
        let documented = self.documented();
        let last = self.last();
        let original = |value: u16| {
            let now = self.entry(self.patched, value);
            if !documented || value > last || now == self.entry(self.original, value) {
                return Some(value);
            }
            let mut listed = values.iter().copied().filter(|&n| n <= last);
            listed.find(|&n| self.entry(self.original, n) == now)
        };
        values
            .iter()
            .filter_map(|&v| Some((v, original(v)?)))
            .collect()
    }

    /// Whether `value` may put Keen into a level, as those of `keens` do in
    /// the original game: also one that a mod has become something of its own,
    /// which can be anything (Buried in Oblivion has Keen ride up on a
    /// platform), and any where the list isn't found.
    pub fn may_be_keen(&self, value: u16, keens: &[u16]) -> bool {
        if keens.contains(&value) {
            return true;
        }
        if value == 0 || value > self.last() {
            return false;
        }
        if !self.documented() {
            return true;
        }
        let now = self.entry(self.patched, value);
        if now == self.entry(self.original, value) {
            return false;
        }
        let was = |n: &u16| self.entry(self.original, *n) == now;
        keens.iter().any(was) || !(1..=self.last()).any(|n| was(&n))
    }

    /// Where the program goes for value `n`.
    fn entry(&self, image: Option<&[u8]>, n: u16) -> Option<u16> {
        word(
            image?,
            self.known.list.0 + usize::from(n.checked_sub(1)?) * 2,
        )
    }

    /// Whether the list is where it's known to be.
    fn documented(&self) -> bool {
        [1, 2].map(|n| self.entry(self.original, n)) == self.known.list.1.map(Some)
    }

    /// The last value the list is for; Keen 1 and 2 treat the others apart.
    fn last(&self) -> u16 {
        match self.known.list.0 {
            0x1709 => 5,
            0x3BE2 => 4,
            0x3BFA => 18,
            _ => 254,
        }
    }
}

fn word(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*data.get(at)?, *data.get(at + 1)?]))
}

/// The points of each item, by its id: the list is where the original
/// program has it, read from the patched one.
fn points(known: &Known, original: &[u8], patched: &[u8]) -> BTreeMap<&'static str, u32> {
    let Some(at) = find_points(known.points, original) else {
        return BTreeMap::new();
    };
    known
        .point_items
        .iter()
        .enumerate()
        .filter_map(|(n, id)| Some((*id, word(patched, at + n * 2)?.into())))
        .collect()
}

/// What Keen 1-3 do when Keen touches a tile, by the tile's number: 6 and
/// up are items (<https://moddingwiki.shikadi.net/wiki/Keen_1-3_Tileinfo_format>).
fn vorticons_item(game: &str, behavior: u16) -> Option<&'static str> {
    Some(match behavior {
        6..=10 => VORTICONS_POINT_ITEMS[usize::from(behavior) - 6],
        11 => "joystick",
        12 => "battery",
        13 => "vacuum",
        14 => "whiskey",
        15 => "raygun",
        16 => "pogo",
        18 => "yellowCard",
        19 => "redCard",
        20 => "greenCard",
        21 => "blueCard",
        27 if game == "keen3" => "ankh",
        28 if game == "keen3" => "ammo",
        _ => return None,
    })
}

/// Where Keen 1-3 have what their tiles do, and how many tiles there are:
/// six lists of a word per tile, the length of its animation, what it does
/// and how it blocks from each side. Every release has them elsewhere, but
/// 8 to 10 KB before the points, after six words small enough to pass for
/// a part of them.
fn vorticons_tile_info(game: &str, original: &[u8]) -> Option<(usize, usize)> {
    let tiles = match game {
        "keen1" => 611,
        "keen2" => 689,
        _ => 715,
    };
    let points = find_points(VORTICONS_POINTS, original)?;
    let there = |at: &usize| {
        let value = |n: usize| word(original, at + n * 2);
        let all = |from: usize, to: usize, ok: fn(i16) -> bool| {
            (from * tiles..to * tiles).all(|n| value(n).is_some_and(|v| ok(v as i16)))
        };
        all(0, 1, |v| matches!(v, 0 | 1 | 2 | 4))
            && all(1, 2, |v| (-2..=28).contains(&v))
            && all(2, 6, |v| (0..=4).contains(&v))
    };
    // Even addresses only; the points are at an odd one in Keen 3.
    let from = points.saturating_sub(10_400) & !1;
    let at = (from..points).step_by(2).find(there)?;
    Some((at + 12, tiles))
}

fn find_points(points: &[u16], image: &[u8]) -> Option<usize> {
    let pattern: Vec<u8> = points.iter().flat_map(|p| p.to_le_bytes()).collect();
    image.windows(pattern.len()).position(|w| w == pattern)
}

/// Where the tile properties of Keen 4-6 and Dreams are, after the map header
/// at `maphead`, and how many background and foreground tiles there are: two
/// lists of a byte per background tile, then seven per foreground tile.
/// `tables`: as [`Program::tables`].
fn galaxy_tile_info(tables: &str, image: &[u8], maphead: usize) -> (usize, usize, usize) {
    let (head, counts): (_, &[_]) = match tables {
        "keen4" | "shadowlands" => (402, &[(1296, 2916)]),
        "atroxian" => (402, &[(1386, 3204)]),
        "foray" => (402, &[(3168, 3780)]),
        "keen5" | "infiltration" => (402, &[(1512, 2952)]),
        // The demos have fewer.
        "keen6" => (402, &[(2376, 2736), (1296, 2736)]),
        _ => (keen_graphics::titlemap::MAP_HEAD_LEN, &[(1440, 1206)]),
    };
    let at = maphead + head;
    // A tile has a next one (the fifth list) if it has a speed (the last).
    let fits = |&&(background, foreground): &&(usize, usize)| {
        let list = |n: usize| image.get(at + 2 * background + n * foreground..);
        let (next, speed) = (list(4).unwrap_or_default(), list(6).unwrap_or_default());
        let both = next.iter().zip(speed).take(foreground);
        both.filter(|(n, s)| (**n != 0) == (**s != 0)).count()
    };
    let &(background, foreground) = match counts {
        [only] => only,
        // Of equals the first.
        _ => counts.iter().rev().max_by_key(fits).unwrap_or(&counts[0]),
    };
    (at, background, foreground)
}

/// What each tile does by its number: of Keen 1-3 the background tiles, of
/// the others the foreground ones. `maphead`: where the map header is, which
/// the tile properties follow from Keen 4 on. `tables`: as
/// [`Program::tables`].
pub(super) fn tile_behaviors(
    tables: &str,
    engine: Engine,
    image: &[u8],
    original: &[u8],
    maphead: Option<usize>,
) -> Vec<(u16, u16)> {
    if engine == Engine::Vorticons {
        let Some((at, tiles)) = vorticons_tile_info(tables, original) else {
            return Vec::new();
        };
        return (0..tiles)
            .filter_map(|n| Some((n as u16, word(image, at + (tiles + n) * 2)?)))
            .collect();
    }
    let Some(maphead) = maphead else {
        return Vec::new();
    };
    let (at, background, foreground) = galaxy_tile_info(tables, image, maphead);
    // The sixth list: what it is.
    let at = at + 2 * background + 5 * foreground;
    (1..foreground)
        .filter_map(|n| Some((n as u16, u16::from(*image.get(at + n)?))))
        .collect()
}

/// The tile that follows each animated one: of Keen 1-3 the background tiles,
/// of the others the foreground ones.
fn next_tiles(
    tables: &str,
    engine: Engine,
    image: &[u8],
    original: &[u8],
    maphead: Option<usize>,
) -> BTreeMap<u16, u16> {
    let mut next = BTreeMap::new();
    if engine == Engine::Vorticons {
        let Some((at, tiles)) = vorticons_tile_info(tables, original) else {
            return next;
        };
        // The first of 2 or 4 starts a loop of as many, whatever follows.
        let mut n = 0;
        while n < tiles {
            let frames = word(image, at + n * 2);
            let frames = frames.filter(|f| matches!(f, 2 | 4)).unwrap_or(1);
            for i in (0..frames).filter(|_| frames > 1) {
                next.insert(n as u16 + i, n as u16 + (i + 1) % frames);
            }
            n += usize::from(frames);
        }
        return next;
    }
    let Some(maphead) = maphead else { return next };
    let (at, background, foreground) = galaxy_tile_info(tables, image, maphead);
    // The fifth list: how many tiles further on.
    let at = at + 2 * background + 4 * foreground;
    let step = |n: usize| Some(*image.get(at + n)? as i8);
    next.extend((1..foreground).filter_map(|n| {
        let step = step(n).filter(|&s| s != 0)?;
        Some((n as u16, (n as u16).checked_add_signed(step.into())?))
    }));
    next
}

/// What each tile is as an item.
fn tile_items(
    tables: &str,
    engine: Engine,
    image: &[u8],
    original: &[u8],
    maphead: Option<usize>,
) -> BTreeMap<u16, &'static str> {
    let galaxy_item = |behavior: u16| {
        Some(match behavior & 0x7F {
            4 => "drop",
            p @ 21..=26 => POINTS[usize::from(p) - 21],
            27 => "extraLife",
            28 => "raygun",
            _ => return None,
        })
    };
    tile_behaviors(tables, engine, image, original, maphead)
        .into_iter()
        .filter_map(|(n, behavior)| {
            let item = match engine {
                Engine::Vorticons => vorticons_item(tables, behavior),
                _ => galaxy_item(behavior),
            };
            let soda = tables == "foray" && matches!(n, 0x5C | 0x6E);
            let item = item.map(|item| if soda { SLUG_SODA } else { item });
            Some((n, item?))
        })
        .collect()
}

/// Whether a level can have enemies and items. The world map of Keen 1-3
/// can't: its info plane holds the numbers of the levels it leads to, and
/// tiles that are items elsewhere are only decoration.
pub(super) fn has_things(game: &Game, level: u8) -> bool {
    game.engine != Engine::Vorticons || kind_of(game, level) != LevelKind::WorldMap
}

/// The value the tables list what `value` of the info plane stands for in
/// level `n` under; `None` where nothing is there when the level starts.
/// Foray in the Forest's first level shows the plushies that were found in
/// the others. Keen Dreams Gold Edition has other things in the levels at
/// night, and some of the values depend on the level.
pub(super) fn meaning(tables: &str, n: u8, value: u16) -> Option<u16> {
    let night = (23..=46).contains(&n);
    match (tables, value) {
        ("foray", 82..=87) if n == 1 => None,
        ("gold", 35) if n != 21 => None,
        // a metal door
        ("gold", 61) if n == 18 => Some(2061),
        // guests from other games
        ("gold", 65) => matches!(n, 6 | 8 | 26).then_some(2000 + u16::from(n)),
        ("gold", 760) if !matches!(n, 22 | 46) => None,
        ("gold", 651 | 698 | 712) => night.then_some(value + NIGHT),
        ("gold", 21..=27 | 29 | 30 | 36..=39 | 50..=57 | 62 | 67) if night => Some(value + NIGHT),
        _ => Some(value),
    }
}

/// The enemies and items of the profile's game or mod.
pub fn things(db: &Db, profile_id: &str, variant: Option<&str>) -> Result<Things> {
    let opened = Opened::new(db, profile_id, variant)?;
    let Some(program) = opened.program() else {
        return Ok(Things::default());
    };
    let game = opened.game;
    let known = known(program.tables);
    let (patched, original) = (program.image.as_deref(), program.original.as_deref());
    let spawns = Spawns {
        known: &known,
        patched,
        original,
    };
    let (tile_items, next_tiles) = match (program.tile_info(), game.engine) {
        // Keen Dreams has no tiles that are items.
        (None, _) | (_, Engine::Dreams) => Default::default(),
        _ if program.tables == "gold" => Default::default(),
        (Some((p, o, maphead)), engine) => (
            tile_items(program.tables, engine, p, o, maphead),
            next_tiles(program.tables, engine, p, o, maphead),
        ),
    };
    let points = match (patched, original) {
        (Some(p), Some(o)) => points(&known, o, p),
        _ => BTreeMap::new(),
    };
    let (tile_plane, info_plane) = match game.engine {
        Engine::Vorticons => (0, 1),
        _ => (1, 2),
    };

    let by_value = by_value(known.enemies.iter().copied().chain(known.items));
    let originals = spawns.originals(super::sprites::values(program.tables));
    // Keen 1-3 mods may have others for each level.
    let mut tiles: BTreeMap<u8, Option<(Tiles, Colors)>> = BTreeMap::new();
    // How many tiles the set has in a row.
    let row = match game.engine {
        Engine::Vorticons => 13,
        _ => 18,
    };
    let in_levels = items_in_levels(&opened, &program, tile_plane, row, &tile_items, &mut tiles);
    let mut looks = looks(&in_levels, &next_tiles, row);
    let graphics = opened.graphics().ok();
    let sprite_of = |n: usize| {
        let (own, colors, _) = graphics.as_ref()?;
        let n = known.index(n)?;
        if own.sprites.len() < known.sprites {
            return None;
        }
        let n = first_visible(&own.sprites, n)?;
        Some((own.sprites[n].as_ref()?, colors))
    };
    for item in known.items.iter().filter(|k| k.look == 0) {
        let sprite = item.sprite.and_then(sprite_of);
        if let Some(tile) = sprite.and_then(|(image, _)| image.pixels.as_slice().try_into().ok()) {
            lead(&mut looks, &in_levels, item.id, tile);
        }
    }
    let mut found: BTreeMap<(&'static str, u8), Vec<Places>> = BTreeMap::new();
    // The first level with it and its tile there.
    let mut tile_of: BTreeMap<(&'static str, u8), (u8, u16)> = BTreeMap::new();
    // For those shown with their tiles: these, everywhere one is, by level.
    let mut around: BTreeMap<&'static str, Vec<(u8, Around)>> = BTreeMap::new();
    let levels = program.levels.iter().map(|(&n, map)| (n, map));
    for (level, map) in levels.filter(|(n, _)| has_things(game, *n)) {
        let planes = &map.planes;
        let mut here: BTreeMap<(&'static str, u8), Places> = BTreeMap::new();
        let mut add = |id, from: usize| {
            let p = here.entry(id).or_insert(Places {
                level,
                ..Places::default()
            });
            p.easy += u32::from(from == 0);
            p.normal += u32::from(from <= 1);
            p.hard += 1;
        };
        for (at, &value) in planes.get(info_plane).into_iter().flatten().enumerate() {
            let value = meaning(program.tables, level, value);
            let original = value.and_then(|v| originals.get(&v));
            if let Some(&(kind, from)) = original.and_then(|v| by_value.get(v)) {
                if let (Some(cutout), Some(plane)) = (kind.tiles, planes.get(tile_plane)) {
                    let tiles = tiles_around(cutout, plane, map.width.into(), at);
                    around.entry(kind.id).or_default().push((level, tiles));
                }
                add((kind.id, kind.look), from);
            }
        }
        for tile in planes.get(tile_plane).into_iter().flatten() {
            if let Some(&id) = tile_items.get(tile) {
                let look = (id, looks.get(tile).copied().unwrap_or_default());
                tile_of.entry(look).or_insert((level, *tile));
                add(look, 0);
            }
        }
        for (id, places) in here {
            found.entry(id).or_default().push(places);
        }
    }

    let around: BTreeMap<_, _> = around
        .into_iter()
        .filter_map(|(id, places)| Some((id, usual(places)?)))
        .collect();
    let shown = tile_of.values().map(|&(level, _)| level);
    for level in shown.chain(around.values().map(|&(level, _)| level)) {
        tiles
            .entry(level)
            .or_insert_with(|| opened.tiles(Some(level)).ok());
    }
    let thing = |(id, look): (&'static str, u8), sprite: Option<usize>, cutout: Option<Cutout>| {
        let levels = found.get(&(id, look))?.clone();
        let sprite = || sprite_of(sprite?);
        let in_level = || {
            let cutout = cutout?;
            let (level, around) = around.get(id)?;
            let (tiles, colors) = tiles.get(level)?.as_ref()?;
            let sprite = sprite()
                .filter(|_| cutout.with_sprite)
                .map(|(image, _)| image);
            let image = cut_out(cutout, &tiles.background, around, sprite);
            data_url(&image, colors)
        };
        let tile = || {
            let &(level, tile) = tile_of.get(&(id, look))?;
            let (tiles, colors) = tiles.get(&level)?.as_ref()?;
            let set = match game.engine {
                Engine::Vorticons => &tiles.background,
                _ => &tiles.foreground,
            };
            let pixels = set.get(usize::from(tile))?.as_ref()?;
            let image = Image {
                width: 16,
                height: 16,
                pixels: pixels.to_vec(),
            };
            data_url(&image, colors)
        };
        Some(Thing {
            id: id.into(),
            look,
            image: in_level()
                .or_else(|| sprite().and_then(|(image, colors)| data_url(image, colors)))
                .or_else(tile),
            points: points.get(id).copied().filter(|&p| p > 0),
            levels,
        })
    };
    let other_looks = |id: &'static str| found.range((id, 1)..=(id, u8::MAX)).map(|(&l, _)| l);
    let of = |kinds: &mut dyn Iterator<Item = &'static Kind>| -> Vec<Thing> {
        kinds
            .flat_map(|k| {
                let listed = |&(_, look): &(&str, u8)| {
                    let kinds = known.enemies.iter().copied().chain(known.items);
                    k.look > 0 || kinds.filter(|o| o.id == k.id).any(|o| o.look == look)
                };
                let others = other_looks(k.id).filter(|l| !listed(l));
                let others = others.filter_map(|l| thing(l, None, None));
                let first = thing((k.id, k.look), k.sprite, k.tiles);
                first.into_iter().chain(others).collect::<Vec<_>>()
            })
            .collect()
    };
    let mut items = of(&mut known.items.iter());
    let more = POINTS.iter().chain(&TILE_ITEMS);
    let more = more.filter(|id| known.items.iter().all(|k| k.id != **id));
    items.extend(
        more.flat_map(|&id| std::iter::once((id, 0)).chain(other_looks(id)))
            .filter_map(|look| thing(look, None, None)),
    );
    let sprites = graphics.as_ref().map(|(own, _, _)| own.sprites.len());
    let keen = sprite_of(super::sprites::keen(program.tables));
    let keen = keen.and_then(|(image, colors)| data_url(image, colors));
    let keen = keen.map(|image| Thing {
        id: "Commander Keen".into(),
        look: 0,
        image: Some(image),
        points: None,
        levels: Vec::new(),
    });
    Ok(Things {
        enemies: keen
            .into_iter()
            .chain(of(&mut known.enemies.iter().copied()))
            .collect(),
        items,
        sprites: sprites.is_some_and(|n| n >= known.sprites),
        own_names: matches!(program.tables, "atroxian" | "foray" | "gold"),
    })
}

/// An enemy or item to export, by its English name.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ThingName {
    pub id: String,
    pub look: u8,
    pub name: String,
    /// The folder within the exported one it goes into, with others of its
    /// kind.
    pub folder: String,
}

/// What [`export`] wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportedThings {
    pub folder: String,
    pub files: u32,
}

/// Writes the pictures of `names` in original size into a new folder `folder`
/// in `dest`, each as "Items/Name.png"; of several with the same name the
/// others get a number. A folder of that name that is there already stays as
/// it is; the new one gets a number.
pub fn export(
    db: &Db,
    profile_id: &str,
    variant: Option<&str>,
    names: &[ThingName],
    dest: &Path,
    folder: &str,
) -> Result<ExportedThings> {
    let found = things(db, profile_id, variant)?;
    write_things(&found, names, dest, &safe_name(folder, profile_id))
}

fn write_things(
    found: &Things,
    names: &[ThingName],
    dest: &Path,
    folder: &str,
) -> Result<ExportedThings> {
    let picture = |name: &ThingName| {
        let mut all = found.enemies.iter().chain(&found.items);
        let thing = all.find(|t| t.id == name.id && t.look == name.look)?;
        png_in(thing.image.as_ref()?)
    };
    let pictures: Vec<(&ThingName, Vec<u8>)> = names
        .iter()
        .filter_map(|n| Some((n, picture(n)?)))
        .collect();
    if pictures.is_empty() {
        return Err(Error::NotFound("pictures to export".into()));
    }
    let dir = dest.join(free_folder_name(folder, |n| dest.join(n).exists()));
    fs::create_dir(&dir)?;
    let write = |(name, png): &(&ThingName, Vec<u8>)| {
        let dir = dir.join(safe_name(&name.folder, "Items"));
        fs::create_dir_all(&dir)?;
        let path = |file: &str| dir.join(format!("{file}.png"));
        let file = free_folder_name(&safe_name(&name.name, "Item"), |n| path(n).exists());
        fs::write(path(&file), png)
    };
    let written: std::io::Result<()> = pictures.iter().try_for_each(write);
    if let Err(e) = written {
        // Half an export is of no use, e.g. on a full disk.
        let _ = fs::remove_dir_all(&dir);
        return Err(e.into());
    }
    tracing::info!("exported {} things to {}", pictures.len(), dir.display());
    Ok(ExportedThings {
        folder: dir.display().to_string(),
        files: pictures.len() as u32,
    })
}

/// The tiles in the levels that are items, with their pictures from the
/// first level that has them; `tiles` keeps what is read for them.
fn items_in_levels(
    opened: &Opened,
    program: &Program,
    plane: usize,
    row: u16,
    tile_items: &BTreeMap<u16, &'static str>,
    tiles: &mut BTreeMap<u8, Option<(Tiles, Colors)>>,
) -> BTreeMap<u16, ItemTile> {
    let vorticons = opened.game.engine == Engine::Vorticons;
    // With the first level, and how often each other tile is next to it.
    let mut items: BTreeMap<u16, (u8, ItemTile, BTreeMap<u16, u32>)> = BTreeMap::new();
    let levels = program.levels.iter().map(|(&n, map)| (n, map));
    for (level, map) in levels.filter(|(n, _)| has_things(opened.game, *n)) {
        let width = usize::from(map.width);
        let plane = map.planes.get(plane).map(Vec::as_slice).unwrap_or_default();
        for (at, tile) in plane.iter().enumerate() {
            let Some(&id) = tile_items.get(tile) else {
                continue;
            };
            let (_, item, around) = items.entry(*tile).or_insert_with(|| {
                let item = ItemTile {
                    id,
                    ..ItemTile::default()
                };
                (level, item, BTreeMap::new())
            });
            item.count += 1;
            let there = |at: Option<usize>| at.and_then(|at| plane.get(at)).copied();
            let (right, below) = (there(Some(at + 1)), there(Some(at + width)));
            item.continued[0] += u32::from(right == Some(tile + 1));
            item.continued[1] += u32::from(below == Some(tile + row));
            let (left, above) = (there(at.checked_sub(1)), there(at.checked_sub(width)));
            for other in [left, right, above].into_iter().flatten() {
                if !tile_items.contains_key(&other) {
                    *around.entry(other).or_default() += 1;
                }
            }
        }
    }
    items
        .into_iter()
        .map(|(n, (level, mut item, around))| {
            let read = || opened.tiles(Some(level)).ok();
            if let Some((tiles, _)) = tiles.entry(level).or_insert_with(read) {
                let set = if vorticons {
                    &tiles.background
                } else {
                    &tiles.foreground
                };
                let picture = |n: u16| set.get(usize::from(n)).copied().flatten();
                item.pixels = set.get(usize::from(n)).copied().flatten();
                if let Some(pixels) = item.pixels.filter(|_| vorticons) {
                    item.background = background_of(&pixels, &around, picture);
                }
            }
            (n, item)
        })
        .collect()
}

/// What is behind an item: of the tiles often found `around` it, by how
/// often, the one it has most in common with.
fn background_of(
    item: &Tile,
    around: &BTreeMap<u16, u32>,
    picture: impl Fn(u16) -> Option<Tile>,
) -> Option<Tile> {
    let all: u32 = around.values().sum();
    let often = around.iter().filter(|&(_, count)| count * 20 >= all);
    let same = |tile: &Tile| item.iter().zip(tile).filter(|(a, b)| a == b).count();
    often.filter_map(|(&n, _)| picture(n)).max_by_key(same)
}

/// The tiles of a cutout, row by row; `None` past the level's edge.
type Around = Vec<Option<u16>>;

/// The tiles around the place `at` in a level's `plane`.
fn tiles_around(cutout: Cutout, plane: &[u16], level_width: usize, at: usize) -> Around {
    let (x, y) = (at % level_width, at / level_width);
    let tile = |row: usize, column: usize| {
        let line = (y + row).checked_sub(cutout.above)?;
        let column = (x + column).checked_sub(cutout.left)?;
        (column < level_width).then_some(())?;
        plane.get(line * level_width + column).copied()
    };
    (0..cutout.height)
        .flat_map(|row| (0..cutout.width).map(move |column| (row, column)))
        .map(|(row, column)| tile(row, column))
        .collect()
}

/// What most of them look like, with the first level where they do: the odd
/// one is hidden behind something else. Not where the tiles are all the
/// same, as nothing is built there: some mods have ice come out of a wall or
/// thin air.
fn usual(places: Vec<(u8, Around)>) -> Option<(u8, Around)> {
    let mut count: BTreeMap<&Around, usize> = BTreeMap::new();
    let built = |tiles: &Around| tiles.len() == 1 || tiles.iter().any(|t| *t != tiles[0]);
    for (_, tiles) in places.iter().filter(|(_, tiles)| built(tiles)) {
        *count.entry(tiles).or_default() += 1;
    }
    let most = *count.values().max()?;
    let first = places
        .iter()
        .find(|(_, tiles)| count.get(tiles) == Some(&most));
    first.cloned()
}

/// A picture of the tiles `around` a place, with `sprite` on that place.
fn cut_out(
    cutout: Cutout,
    tiles: &[Option<[u8; 256]>],
    around: &Around,
    sprite: Option<&Image>,
) -> Image {
    let (width, height) = (cutout.width * 16, cutout.height * 16);
    let mut pixels = vec![TRANSPARENT; width * height];
    for (n, row) in pixels.chunks_exact_mut(width).enumerate() {
        for (m, pixel) in row.iter_mut().enumerate() {
            let tile = around[n / 16 * cutout.width + m / 16];
            if let Some(Some(tile)) = tile.and_then(|t| tiles.get(usize::from(t))) {
                *pixel = tile[n % 16 * 16 + m % 16];
            }
        }
    }
    if let Some(sprite) = sprite.filter(|s| s.width > 0) {
        for (n, row) in sprite.pixels.chunks_exact(sprite.width).enumerate() {
            for (m, &pixel) in row.iter().enumerate() {
                let (left, top) = (cutout.left * 16 + m, cutout.above * 16 + n);
                if pixel != TRANSPARENT && left < width && top < height {
                    pixels[top * width + left] = pixel;
                }
            }
        }
    }
    Image {
        width,
        height,
        pixels,
    }
}

/// The number of sprite `n`, or of one of the next few where there is next to
/// nothing on it: mods have creatures come out of nowhere.
pub(super) fn first_visible(sprites: &[Option<Image>], n: usize) -> Option<usize> {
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

/// Items that are tiles, besides the points, in the order to show them.
const TILE_ITEMS: [&str; 14] = [
    "drop",
    "extraLife",
    "raygun",
    "ammo",
    "ankh",
    "pogo",
    "joystick",
    "battery",
    "vacuum",
    "whiskey",
    "yellowCard",
    "redCard",
    "greenCard",
    "blueCard",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn words(words: &[u16]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn a_value_a_mod_gives_to_another_creature_is_that_one() {
        let known = known("keen2");
        let (at, _) = known.list;
        let image = |list: [u16; 5]| [vec![0; at], words(&list)].concat();
        let original = image([0x3B5E, 0x3B68, 0x3B72, 0x3B7C, 1]);
        // The youths become scrubs, the elites something of the mod's own;
        // what follows the list is something else.
        let patched = image([0x3B5E, 0x3B7C, 0x9999, 0x3B7C, 2]);
        let spawns = |original| Spawns {
            known: &known,
            patched: Some(&patched),
            original: Some(original),
        };
        let values = |s: Spawns| {
            let originals = s.originals(std::iter::empty());
            [1, 2, 3, 4, 5].map(|v| originals.get(&v).copied())
        };
        let found = values(spawns(&original));
        assert_eq!(found, [Some(1), Some(4), None, Some(4), Some(5)]);
        // Another release has its list elsewhere: as in the original game.
        let found = values(spawns(&[]));
        assert_eq!(found, [1, 2, 3, 4, 5].map(Some));
    }

    #[test]
    fn a_value_puts_keen_in_a_level_or_something_of_the_mods_own() {
        let known = known("keen4");
        let (at, _) = known.list;
        let image = |list: [u16; 6]| {
            let mut list = list.to_vec();
            list.resize(254, 0x50D);
            [vec![0; at], words(&list)].concat()
        };
        let original = image([0x64, 0x90, 0xBC, 0xE8, 0x10D, 0x122]);
        // 4 becomes Keen, 5 the councilman and 6 something new.
        let patched = image([0x64, 0x90, 0xBC, 0x64, 0xE8, 0xA9]);
        let keen = |patched: &[u8], original: &[u8]| {
            let spawns = Spawns {
                known: &known,
                patched: Some(patched),
                original: Some(original),
            };
            [0, 1, 3, 4, 5, 6, 7, 0xC001].map(|v| spawns.may_be_keen(v, &[1, 2, 3]))
        };
        assert_eq!(
            keen(&original, &original),
            [false, true, true, false, false, false, false, false]
        );
        assert_eq!(
            keen(&patched, &original),
            [false, true, true, true, false, true, false, false]
        );
        // Another release has its list elsewhere, so that can't be told.
        assert_eq!(
            keen(&[], &[]),
            [false, true, true, true, true, true, true, false]
        );
    }

    #[test]
    fn nothing_is_counted_on_the_world_map_of_keen_1_to_3() {
        let has = |id, level| has_things(crate::catalog::game(id).unwrap(), level);
        assert!(["keen1", "keen2", "keen3"].iter().all(|id| !has(id, 80)));
        assert!(has("keen1", 1));
        // From Keen 4 on, entrances have values of their own.
        assert!(has("keen4", 0));
    }

    #[test]
    fn points_as_patched_where_the_program_lists_them() {
        let known = known("keen4");
        let original = [vec![7; 3], words(GALAXY_POINTS), words(&[0, 0])].concat();
        let mut patched = original.clone();
        // 100 points become 300, and a raygun gives 50.
        patched[3 + 4 * 2..][..2].copy_from_slice(&300u16.to_le_bytes());
        patched[3 + 11 * 2] = 50;
        let points = points(&known, &original, &patched);
        assert_eq!(points["points100"], 300);
        assert_eq!(points["points200"], 200);
        assert_eq!(points["raygun"], 50);
        assert!(super::points(&known, &[0; 9], &patched).is_empty());
    }

    #[test]
    fn keen_1_items_by_what_the_patched_tiles_do() {
        // Code, six words, the lists, more data and the points.
        let at = 5000;
        let mut original = vec![0xFF; at + 8000];
        original[at - 12..at + 611 * 12].fill(0);
        original.extend(words(VORTICONS_POINTS));
        let mut patched = original.clone();
        for (tile, behavior) in [(200, 7), (201, 15), (202, 1), (203, 27)] {
            patched[at + (611 + tile) * 2] = behavior;
        }
        let items = tile_items("keen1", Engine::Vorticons, &patched, &original, None);
        assert_eq!(items, BTreeMap::from([(200, "points100"), (201, "raygun")]));
    }

    #[test]
    fn keen_4_items_by_the_tile_properties() {
        let mut image = vec![0; 402 + 2 * 1296 + 6 * 2916];
        let property = 402 + 2 * 1296 + 5 * 2916;
        // In front of Keen or not.
        image[property + 9] = 4;
        image[property + 10] = 0x80 | 25;
        let items = tile_items("keen4", Engine::Galaxy, &image, &image, Some(0));
        assert_eq!(items, BTreeMap::from([(9, "drop"), (10, "points2000")]));
    }

    #[test]
    fn atroxian_realm_has_more_tiles_than_keen_4() {
        let mut image = vec![0; 402 + 2 * 1386 + 7 * 3204];
        let property = 402 + 2 * 1386 + 5 * 3204;
        image[property + 9] = 4;
        image[property + 3203] = 0x80 | 27;
        let items = |tables| tile_items(tables, Engine::Galaxy, &image, &image, Some(0));
        let expected = BTreeMap::from([(9, "drop"), (3203, "extraLife")]);
        assert_eq!(items("atroxian"), expected);
        assert_ne!(items("keen4"), expected);
    }

    #[test]
    fn foray_in_the_forest_has_slug_soda_and_plushies() {
        let mut image = vec![0; 402 + 2 * 3168 + 7 * 3780];
        let property = 402 + 2 * 3168 + 5 * 3780;
        image[property + 9] = 4;
        image[property + 0x5B] = 21;
        image[property + 0x5C] = 21;
        let items = tile_items("foray", Engine::Galaxy, &image, &image, Some(0));
        let expected = [(9, "drop"), (0x5B, "points100"), (0x5C, SLUG_SODA)];
        assert_eq!(items, BTreeMap::from(expected));

        assert_eq!(meaning("foray", 1, 82), None);
        assert_eq!(meaning("foray", 12, 82), Some(82));
        assert_eq!(meaning("foray", 1, 81), Some(81));
        assert_eq!(meaning("keen5", 1, 82), Some(82));
    }

    #[test]
    fn keen_dreams_gold_has_other_things_at_night() {
        let known = known("gold");
        let by_value = by_value(known.enemies.iter().copied().chain(known.items));
        let there = |n, value| {
            let (kind, _) = by_value.get(&meaning("gold", n, value)?)?;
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
    fn the_keen_6_demos_have_fewer_tiles() {
        let mut image = vec![0; 402 + 2 * 1296 + 7 * 2736];
        let list = |n: usize| 402 + 2 * 1296 + n * 2736;
        // Two pictures by turns.
        for (tile, step) in [(1039, 1), (1040, 0xFF)] {
            image[list(4) + tile] = step;
            image[list(5) + tile] = 4;
            image[list(6) + tile] = 8;
        }
        let items = tile_items("keen6", Engine::Galaxy, &image, &image, Some(0));
        assert_eq!(items, BTreeMap::from([(1039, "drop"), (1040, "drop")]));
        let next = next_tiles("keen6", Engine::Galaxy, &image, &image, Some(0));
        assert_eq!(next, BTreeMap::from([(1039, 1040), (1040, 1039)]));
    }

    #[test]
    fn a_loop_of_tiles_starts_with_the_first_animated_one() {
        let at = 5000;
        let mut image = vec![0xFF; at + 8000];
        image[at - 12..at + 611 * 12].fill(0);
        image.extend(words(VORTICONS_POINTS));
        for tile in [95, 96, 97, 98, 120] {
            image[at + tile * 2] = if tile == 120 { 2 } else { 4 };
        }
        let next = next_tiles("keen1", Engine::Vorticons, &image, &image, None);
        let loops = [
            (95, 96),
            (96, 97),
            (97, 98),
            (98, 95),
            (120, 121),
            (121, 120),
        ];
        assert_eq!(next, BTreeMap::from(loops));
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
    fn a_thing_built_of_tiles_is_cut_out_of_the_level() {
        let tiles: Vec<_> = (0..6).map(|n| Some([n; 256])).collect();
        // Two rows of three.
        let plane = [0, 1, 2, 3, 4, 5];
        let mut sprite = Image {
            width: 16,
            height: 16,
            pixels: vec![TRANSPARENT; 256],
        };
        sprite.pixels[0] = 9;
        let cutout = Cutout {
            left: 1,
            above: 1,
            width: 3,
            height: 2,
            with_sprite: true,
        };
        let cut = |at| {
            let around = tiles_around(cutout, &plane, 3, at);
            cut_out(cutout, &tiles, &around, Some(&sprite))
        };
        // The second pixel of each tile, besides the sprite's.
        let shown =
            |i: &Image| [0, 1].map(|y| [0, 1, 2].map(|x| i.pixels[y * 16 * i.width + x * 16 + 1]));
        let image = cut(4);
        assert_eq!((image.width, image.height), (48, 32));
        assert_eq!(shown(&image), [[0, 1, 2], [3, 4, 5]]);
        assert_eq!(image.pixels[16 * 48 + 16], 9);
        // At the level's edges.
        const T: u8 = TRANSPARENT;
        assert_eq!(shown(&cut(0)), [[T, T, T], [T, 0, 1]]);
        assert_eq!(shown(&cut(5)), [[1, 2, T], [4, 5, T]]);
    }

    #[test]
    fn a_thing_built_of_tiles_is_shown_as_most_of_them_look() {
        let place = |level, tiles: &[u16]| (level, tiles.iter().copied().map(Some).collect());
        let hidden = place(4, &[262, 203]);
        let gun = |level| place(level, &[384, 385]);
        let wall = |level| place(level, &[7, 7]);
        let places = vec![wall(1), wall(2), wall(3), hidden.clone(), gun(9), gun(10)];
        assert_eq!(usual(places), Some(gun(9)));
        assert_eq!(usual(vec![wall(1), hidden.clone(), gun(9)]), Some(hidden));
        assert_eq!(usual(vec![wall(1)]), None);
        // A single tile always counts.
        assert_eq!(usual(vec![place(1, &[7])]), Some(place(1, &[7])));
    }

    #[test]
    fn exports_into_a_folder_for_each_kind() {
        let tmp = tempfile::tempdir().unwrap();
        let thing = |id: &str, look, color: Option<u8>| Thing {
            id: id.into(),
            look,
            image: color.and_then(|color| {
                let image = Image {
                    width: 8,
                    height: 16,
                    pixels: vec![color; 8 * 16],
                };
                data_url(&image, &Colors::Palette(keen_graphics::EGA_PALETTE))
            }),
            points: None,
            levels: Vec::new(),
        };
        let found = Things {
            enemies: vec![thing("Yorp", 0, Some(2)), thing("heart", 0, None)],
            items: vec![
                thing("points500", 0, Some(4)),
                thing("points500", 1, Some(5)),
            ],
            sprites: true,
            own_names: false,
        };
        let name = |id: &str, look, name: &str, folder: &str| ThingName {
            id: id.into(),
            look,
            name: name.into(),
            folder: folder.into(),
        };
        let names = [
            name("Yorp", 0, "Yorp?", "Enemies"),
            name("points500", 0, "500 points", "Items"),
            name("points500", 1, "500 points", "Items"),
            // Without a picture.
            name("heart", 0, "Heart", "Enemies"),
        ];
        let export = |names| write_things(&found, names, tmp.path(), "Keen 1");
        let done = export(&names).unwrap();
        let dir = tmp.path().join("Keen 1");
        assert_eq!(done.folder, dir.display().to_string());
        assert_eq!(done.files, 3);
        assert_eq!(fs::read_dir(dir.join("Enemies")).unwrap().count(), 1);
        assert!(dir.join("Enemies/Yorp_.png").is_file());
        for (file, color) in [("500 points.png", 4), ("500 points (2).png", 5)] {
            let file = fs::File::open(dir.join("Items").join(file)).unwrap();
            let mut reader = png::Decoder::new(std::io::BufReader::new(file))
                .read_info()
                .unwrap();
            assert_eq!((reader.info().width, reader.info().height), (8, 16));
            let mut pixels = [0; 8 * 16];
            reader.next_frame(&mut pixels).unwrap();
            assert_eq!(pixels, [color; 8 * 16]);
        }

        // The next goes beside it, and no picture leaves no folder.
        let again = export(&names[..1]).unwrap();
        assert!(again.folder.ends_with("Keen 1 (2)"));
        assert!(matches!(export(&names[3..]), Err(Error::NotFound(_))));
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
    }

    #[test]
    fn sprites_after_the_one_a_source_mod_lacks_are_one_lower() {
        let index = |tables| [130, 240, 242, 520].map(|n| known(tables).index(n));
        assert_eq!(index("keen4"), [6, 116, 118, 396].map(Some));
        assert_eq!(index("shadowlands"), [6, 116, 117, 395].map(Some));
        assert_eq!(known("keen4").index(5), None);
    }

    /// Every value of the info plane is one thing only.
    #[test]
    fn values_stand_for_one_thing() {
        for game in [
            "keen1",
            "keen2",
            "keen3",
            "keen4",
            "keen5",
            "keen6",
            "kdreams",
            "shadowlands",
            "infiltration",
            "atroxian",
            "foray",
            "gold",
        ] {
            let known = known(game);
            let kinds = known.enemies.iter().copied().chain(known.items);
            let mut values: Vec<u16> = kinds.flat_map(|k| k.values.concat()).collect();
            let count = values.len();
            values.sort();
            values.dedup();
            assert_eq!(values.len(), count, "{game}");
        }
    }
}
