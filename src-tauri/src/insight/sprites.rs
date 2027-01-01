//! Where the games put their sprites in a level when it starts, to draw them
//! there (`.local/plans/mod-insight.md`): items, which "What's inside" always
//! shows, and Keen, enemies and platforms, which it shows by difficulty.

use std::collections::BTreeMap;

use keen_graphics::Image;
use keen_graphics::graphics::Graphics;
use keen_graphics::tiles::{self, Tile, draw_in_front, draw_sprite, masked};

use super::report::{LevelKind, Opened, Program, Tiles, kind_of};
use super::things::{
    ByValue, Known, Spawns, by_value, first_visible, known, meaning, tile_behaviors,
};
use crate::catalog::{Engine, Game};
use crate::new_levels::LevelDifficulty;

/// How the game puts something in the level.
#[derive(Debug, Clone, Copy)]
struct Place {
    /// The values of the info plane that stand for it.
    values: &'static [u16],
    /// The sprite it starts with, numbered as in `things.rs`.
    sprite: usize,
    /// How far right and down of its tile, in sixteenths of a pixel.
    offset: [i32; 2],
    /// Those with a higher one are drawn over the others, those with
    /// [`IN_FRONT`] over every tile too.
    priority: u8,
    /// The easiest and the hardest difficulty it's there on; its value may
    /// have it there from a later one on.
    from: usize,
    last: usize,
    /// Drawn upside down.
    flipped: bool,
}

const IN_FRONT: u8 = 3;
const HARD: usize = 2;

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

// Measured: what the original programs (v1.31, v1.4 and Keen Dreams v1.13)
// do with each value, run one by one (`.local/scripts/spawns/`). Of those
// that start to either side by chance, the one the list of enemies shows.
// Lasers have no sprite until they fire; they're shown by their shot.
// Not listed is what is built of the level's tiles only: Keen 1's ice
// cannons, Keen 3's guns and the Mangling Machine.

const KEEN1_PLACES: &[Place] = &[
    // Keen
    place(&[255], 0, [0, 128], 0),
    // The chain that holds a block
    place(&[10], 0x72, [0, 0], 0),
    // Yorp
    place(&[1], 0x30, [0, 128], 0),
    // Garg
    place(&[2], 0x3C, [0, 0], 0),
    // Vorticon
    place(&[3], 0x4E, [0, 0], 0),
    // Butler Robot
    place(&[4], 0x60, [0, 0], 0),
    // Tank Robot
    place(&[5], 0x6A, [0, 128], 0),
];
const KEEN2_PLACES: &[Place] = &[
    // Keen
    place(&[255], 0, [0, 128], 0),
    // platform
    place(&[6], 0x7E, [0, -64], 0),
    // Vorticon
    place(&[1], 0x52, [0, 0], 0),
    // Vorticon Youth
    place(&[2], 0x30, [0, 0], 0),
    // Vorticon Elite
    place(&[3], 0x58, [0, 0], 0),
    // Scrub
    place(&[4], 0x66, [0, 0], 0),
    // Guard Robot
    place(&[5], 0x78, [0, 0], 0),
    // Tantalus Ray
    place(&[7], 0x80, [0, 0], 0),
];
const KEEN3_PLACES: &[Place] = &[
    // Keen
    place(&[255], 0, [0, 128], 0),
    // platform
    place(&[9], 0x6B, [0, -64], 0),
    place(&[10], 0x6B, [0, 0], 0),
    // Vorticon
    place(&[1, 11], 0x47, [0, 0], 0),
    // Vortikid
    place(&[2], 0x2F, [0, 0], 0),
    // Vortimom
    place(&[3], 0x55, [0, 0], 0),
    // Meep
    place(&[4], 0x78, [0, 128], 0),
    // Vortininja
    place(&[5], 0x4D, [0, 0], 0),
    // Foob
    place(&[6], 0x5D, [0, 0], 0),
    // ball
    place(&[7], 0x6D, [0, 0], 0),
    // jack
    place(&[8], 0x6E, [0, 0], 0),
    // spark
    place(&[12], 0x72, [0, 0], 0),
    // heart
    place(&[13], 0x92, [0, 0], 0),
];
const KEEN4_PLACES: &[Place] = &[
    // Keen
    place(&[1], 130, [0, -241], 1),
    place(&[2], 138, [0, -241], 1),
    // Keen, swimming
    place(&[42], 311, [0, 0], 1),
    // Keen on the world map
    place(&[3], 256, [0, 0], 1),
    // The Foot
    place(&[10], 337, [0, -768], 0),
    // platform, with its jets
    place(&[27, 28, 29, 30, 32], 484, [0, 0], 0),
    place(&[27], 489, [32, 144], 0),
    place(&[27], 487, [736, 128], 0),
    place(&[28], 485, [-16, 48], 0),
    place(&[30], 485, [768, 80], 1),
    // Berkeloid
    place(&[5, 49, 50], 503, [0, -512], 0),
    // Wormouth
    place(&[7, 51, 52], 457, [0, 143], 0),
    // Skypest
    place(&[8, 45, 46], 443, [0, 0], 0),
    // Thundercloud
    place(&[9], 498, [0, 0], 2),
    // Inchworm
    place(&[11], 333, [0, 0], 2),
    // Bounder
    place(&[12], 495, [0, -128], 0),
    // Blue Eagle
    place(&[76, 77, 78], 371, [0, -241], 2),
    // egg
    place(&[13], 362, [0, -113], 2),
    // Lick
    place(&[14, 47, 48], 471, [0, 0], 2),
    // Dopefish
    place(&[15, 87, 88], 404, [0, -768], 2),
    // Schoolfish
    place(&[16], 423, [0, 0], 0),
    // Sprite
    place(&[17, 23, 24], 431, [0, 0], 0),
    // Treasure Eater
    place(&[18], 338, [0, -384], 3),
    // Mimrock
    place(&[19], 388, [0, -208], 3),
    // Arachnut
    place(&[20, 73, 74], 425, [0, -369], 0),
    // Mad Mushroom
    place(&[21], 327, [0, -241], 0),
    // Poison Slug
    place(&[22, 43, 44], 315, [0, -113], 2),
    // mine
    place(&[69, 70, 71, 72], 440, [0, 0], 0),
    // dart
    place(&[53, 79, 83], 380, [144, -48], 0),
    place(&[54, 80, 84], 384, [128, 80], 0),
    place(&[55, 81, 85], 382, [144, 0], 0),
    place(&[56, 82, 86], 386, [-48, 112], 0),
    // Council Member
    place(&[4], 356, [0, -369], 0),
    // Princess Lindsey
    place(&[6], 329, [0, -256], 0),
];
/// What Return to the Shadowlands v1.8 has besides Keen 4's, measured alike.
const SHADOWLANDS_PLACES: &[Place] = &[
    // Badoing, hidden
    place(&[36, 37, 38], 521, [0, 0], 0),
    // Witch Doctor
    place(&[39, 40, 41], 531, [0, -256], 0),
    // Oracle Janitor
    place(&[33], 535, [0, -369], 0),
    // Stingaru
    place(&[89, 106, 107], 555, [0, -240], 0),
];
/// Of Atroxian Realm v1.4, measured alike; the darts as its `AR_DartGun`
/// shoots them. Its bridge, checkpoints and platforms aren't listed.
/// Left out is what can't be seen: where Atroxus starts to talk (39 and 87),
/// and the Atroxian Power Grid (4), which is built of tiles until it explodes.
const ATROXIAN_PLACES: &[Place] = &[
    // Keen
    place(&[1], 140, [0, -241], 1),
    place(&[2], 148, [0, -241], 1),
    // Keen on the world map
    place(&[3], 276, [0, 0], 1),
    // platform
    place(&[27, 28, 29, 30, 32], 494, [0, 0], 0),
    // bridge
    place(&[35], 440, [0, 0], 0),
    // checkpoint
    place(&[42], 298, [0, 0], 0),
    // Atroxian
    place(&[76, 77, 78], 385, [0, 0], 0),
    // Atroxite
    place(&[14, 47, 48], 484, [0, 0], 0),
    // Atroxus
    place(&[15], 414, [0, 0], 1),
    // Axoclaw
    place(&[9], 508, [0, 0], 0),
    // Axosis
    place(&[20, 73, 74], 435, [0, -384], 0),
    // Beetlebone
    place(&[21], 335, [0, -256], 0),
    // Dartfrog, sitting: it only starts with a jump where there's no floor.
    place(&[12], 501, [0, -128], 0),
    // Guard Drone
    place(&[5, 49, 50], 513, [0, -1280], 0),
    // Hornet
    place(&[7, 51, 52], 469, [0, -256], 0),
    // Krile Ghost, which can't be seen until an Axosis is near Keen.
    place(&[18], 290, [0, -768], 1),
    // Krile Sentry
    place(&[17, 23, 24], 441, [0, 0], 0),
    // Larvac
    place(&[22, 43, 44], 325, [0, -128], 0),
    // Larvbat
    place(&[8, 45, 46], 453, [0, 0], 0),
    // Magmine
    place(&[11], 343, [0, 0], 0),
    // Splider
    place(&[19], 403, [0, -256], 0),
    // Moving Fireball
    place(&[70, 71, 72], 450, [0, 0], 0),
    // dart
    place(&[53, 79, 83], 392, [128, 0], 0),
    place(&[54, 80, 84], 396, [0, 64], 0),
    place(&[55, 81, 85], 390, [128, 0], 0),
    place(&[56, 82, 86], 394, [0, 64], 0),
    // Cyraaun Kriuus Llquo
    place(&[38, 40], 364, [0, 0], 0),
    // Elder Caraanae-Augustrus Krislen
    place(&[6], 363, [0, 0], 0),
];
// What can't be seen from the start: the flying boot (120), smoke (122), Nessi
// and the doughnut cloud on the world map (46, 118) and a fifth one of the
// machines that clone (55).
const FORAY_PLACES: &[Place] = &[
    // Keen
    place(&[1], 109, [0, -241], 1),
    // In the first level 81 is where the game starts, 1 where Keen comes back
    // to the ship.
    place(&[2, 81], 117, [0, -241], 1),
    // Keen on the world map
    place(&[3], 262, [0, 0], 1),
    // platform
    place(&[27, 28, 29, 30, 32], 364, [0, 0], 0),
    // log
    place(&[71, 72, 73], 473, [0, 48], 0),
    // cloud
    place(&[19], 700, [0, 0], 2),
    // block that falls
    place(&[115], 792, [-128, 0], 0),
    place(&[115], 793, [-128, 0], 2),
    // checkpoint
    place(&[35], 678, [0, -704], 0),
    // Bean-with-Bacon Megarocket
    place(&[40], 660, [0, 0], 0),
    place(&[40], 659, [0, 0], IN_FRONT),
    // obelisk
    place(&[88], 714, [0, 0], 0),
    // what the machines clone: Levar, Diggens, Chemolain and Nisasi
    place(&[51], 521, [0, -129], 0),
    place(&[52], 681, [0, -49], 0),
    place(&[53], 459, [0, -353], 0),
    place(&[54], 774, [0, -129], 0),
    // Blu Bird
    place(&[23], 587, [0, 0], 2),
    // Brain Fucl
    place(&[13], 316, [0, 0], 2),
    // Chemolain
    place(&[70], 459, [0, 0], 1),
    // Corona Plant
    place(&[76], 782, [0, 0], 0),
    place(&[77], 784, [0, 0], 0),
    place(&[78], 786, [0, 0], 0),
    // Crocodent
    place(&[24], 549, [0, 32], 1),
    // Dickie "Dig" Diggens
    place(&[20], 685, [0, -64], 0),
    // Dung Beetle
    place(&[69], 451, [0, 80], 0),
    // Fat Red Cat
    place(&[10], 655, [0, -160], 1),
    // Flying Smirky
    place(&[18], 381, [0, 0], 0),
    // Froggo
    place(&[47], 701, [0, 0], 0),
    // Fungus Amongus, looking like a mushroom
    place(&[16], 450, [-256, -400], 0),
    // Gelatin Spoop, which comes and goes
    place(&[11], 569, [0, 0], 1),
    // Gretenta
    place(&[33], 735, [0, 0], 2),
    // Lapis Crab, on the ceiling and on the floor
    flipped(place(&[45], 617, [0, -16], 0)),
    place(&[80], 617, [0, -145], 0),
    // Leavea Trip, still a leaf
    place(&[36], 662, [0, 0], 0),
    // Legbery, looking like a bush
    place(&[75], 506, [0, -176], 0),
    // Lemon Shark
    place(&[117], 661, [0, 0], 0),
    // Levar: in all levels on a pole.
    place(&[9], 515, [-120, 0], 1),
    // Mummy, which rises out of the ground at one of them
    place(&[116], 794, [0, -320], 0),
    // Nipnap, asleep
    place(&[79], 777, [0, 0], 0),
    // Nisasi
    place(&[42], 766, [0, -176], 0),
    // Optiquat
    place(&[14], 431, [0, 0], 2),
    // Pat-o-Pat
    place(&[37], 411, [0, -192], IN_FRONT),
    place(&[38], 408, [0, -64], IN_FRONT),
    // Poison Slug, and the doughnut one carries
    place(&[22, 123], 371, [0, -113], 2),
    place(&[123], 218, [-64, -49], 2),
    // Puffpuff
    place(&[12], 503, [0, -144], 1),
    // Purple Tentacle, curled up
    place(&[5], 528, [0, 0], 1),
    // Salamander
    place(&[74], 475, [0, 0], 0),
    // Skypest
    place(&[8], 396, [0, 0], 0),
    // Sneaky Tree
    place(&[21], 702, [0, -384], 0),
    // Thornbush
    place(&[15], 695, [-64, -336], 0),
    // Waddle
    place(&[17], 715, [0, -432], 1),
    // Wormouth, in the grass
    place(&[7], 487, [0, 143], 0),
    // Zibblinx, in the ground
    place(&[39], 743, [0, -592], 0),
    // Princess Lindsey
    place(&[6, 89], 425, [0, -256], 0),
    // Sleepwalking Council Page
    place(&[48, 50], 342, [128, -240], 0),
    // The Janitor and a bucket
    place(JANITORS, 414, [0, -369], 0),
    place(JANITORS, 424, [0, 0], 0),
];
const JANITORS: &[u16] = &[
    56, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114,
];
const KEEN5_PLACES: &[Place] = &[
    // Keen
    place(&[1], 108, [0, -241], 1),
    place(&[2], 116, [0, -241], 1),
    // Keen on the world map
    place(&[3], 244, [0, 0], 1),
    // platform
    place(
        &[27, 28, 29, 30, 32, 35, 36, 37, 38, 39, 40],
        446,
        [0, 0],
        0,
    ),
    up_to(0, place(&[33], 446, [0, 0], 0)),
    up_to(1, place(&[34], 446, [0, 0], 0)),
    place(&[80, 81, 82, 83, 84, 85, 86, 87], 422, [64, 64], 0),
    // Sparky
    place(&[4, 5, 6], 366, [0, -256], 0),
    // Shikadi Mine
    place(&[7, 8, 9], 378, [0, -497], 0),
    // Its eye, which the game draws on it.
    place(&[7, 8, 9], 379, [256, -497 + 208], 2),
    // Slicestar
    place(&[10, 19, 22, 11, 20, 23, 12, 21, 24], 385, [0, 0], 2),
    // Robo Red
    place(&[13, 14, 15], 387, [0, -1024], 0),
    // Spirogrip
    place(&[16, 17, 18], 393, [0, -256], 0),
    // Little Ampton
    place(&[42, 43, 44], 405, [0, -128], 0),
    // Volte-Face
    place(&[71, 72, 73], 417, [0, 0], 2),
    // Shelley
    place(&[74, 75, 76], 428, [0, 0], 0),
    // Spindred
    place(&[77, 78, 79], 424, [0, -128], 0),
    // Shikadi Master
    place(&[88, 89, 90], 304, [0, -384], 0),
    // Shikadi
    place(&[99, 100, 101], 320, [0, -256], 0),
    // Shockshund
    place(&[102, 103, 104], 339, [0, -128], 0),
    // Sphereful
    place(&[105, 106, 107], 358, [0, -256], 1),
    // The stars around it
    place(&[105, 106, 107], 362, [384, 128], 0),
    place(&[105, 106, 107], 362, [0, 128], 0),
    place(&[105, 106, 107], 362, [0, -256], 2),
    place(&[105, 106, 107], 362, [384, -256], 2),
    // laser
    place(
        &[45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56],
        236,
        [0, 0],
        0,
    ),
    // Korath
    place(&[124], 294, [0, -128], 0),
];
/// What Operation Station Infiltration v1.4 has besides Keen 5's, measured
/// alike.
const INFILTRATION_PLACES: &[Place] = &[
    // Big Ampton
    place(&[132, 133, 134], 448, [0, -640], 0),
    // Robo Blue
    place(&[126, 127, 128], 460, [0, -896], 0),
    // Robo Green
    place(&[129, 130, 131], 469, [0, -1024], 0),
    // Robo Yellow
    place(&[138, 139, 140], 482, [0, -1024], 0),
    // Sparky Jr.
    place(&[141, 142, 143], 496, [0, -288], 0),
    // Sparky II
    place(&[149, 150, 151], 508, [0, -384], 0),
    // Sparky III
    place(&[152, 153, 154], 521, [0, -256], 1),
    // Vlorg
    place(&[135, 136, 137], 534, [0, -512], 3),
    // Its eye, which the game draws on it.
    place(&[135, 136, 137], 533, [176, -512 + 176], 3),
];
const KEEN6_PLACES: &[Place] = &[
    // Keen
    place(&[1], 52, [0, -241], 1),
    place(&[2], 60, [0, -241], 1),
    // Keen on the world map
    place(&[3], 186, [0, 0], 1),
    // platform, and what shows where it goes
    place(
        &[27, 28, 29, 30, 32, 35, 36, 37, 38, 39, 40],
        424,
        [0, 0],
        0,
    ),
    up_to(0, place(&[33], 424, [0, 0], 0)),
    up_to(1, place(&[34], 424, [0, 0], 0)),
    place(&[36], 425, [256, 256], 0),
    place(&[37], 426, [256, 256], 0),
    place(&[38], 427, [256, 256], 0),
    place(&[39], 428, [256, 256], 0),
    // Grabbiter, satellite and rocket on the world map
    place(&[88], 217, [0, 0], 2),
    place(&[89], 213, [0, 0], 2),
    place(&[105], 210, [0, 0], 3),
    // Bloog
    place(&[4, 5, 6], 342, [0, -512], 0),
    // Blooglet
    place(&[7, 11], 351, [0, -128], 0),
    place(&[8, 12], 360, [0, -128], 0),
    place(&[9, 13], 369, [0, -128], 0),
    place(&[10, 14], 378, [0, -128], 0),
    // Fleex
    place(&[18, 19, 20], 239, [0, -640], 0),
    // Bobba
    place(&[41, 42, 43], 406, [0, -512], 0),
    // Nospike
    place(&[47, 48, 49], 298, [0, -384], 0),
    // Gik
    place(&[50, 51, 52], 387, [0, 0], 0),
    // Orbatrix
    place(&[70, 71, 72], 335, [0, -384], 0),
    // Bipship
    place(&[73, 74, 75], 269, [0, -384], 0),
    // Flect
    place(&[76, 77, 78], 319, [0, -256], 0),
    // Blorb
    place(&[79, 80, 81], 399, [0, -128], 0),
    // Ceilick
    place(&[82, 83, 84], 248, [0, 0], 0),
    // Blooguard
    place(&[85, 86, 87], 254, [0, -640], 0),
    // Babobba
    place(&[102, 103, 104], 289, [0, -512], 0),
    // laser
    place(&[53, 54, 55, 56], 176, [0, 0], 0),
    // Molly
    place(&[21, 22, 23, 24], 433, [0, -128], 0),
];
const DREAMS_PLACES: &[Place] = &[
    // Keen
    place(&[1], 72, [0, -256], 1),
    place(&[2], 80, [0, -256], 1),
    // Keen on the world map
    place(&[19], 215, [0, 0], 1),
    // door
    place(&[33], 211, [0, -256], 1),
    // cart
    place(&[48], 293, [0, -48], 0),
    // Broccolash
    place(&[41], 249, [0, -256], 0),
    // Tomatooth
    place(&[42], 259, [0, -128], 0),
    // Carrot Courier
    place(&[43], 266, [0, -256], 0),
    // Asparagusto
    place(&[45], 275, [0, 0], 0),
    // Sour Grape
    place(&[46], 279, [0, 0], 1),
    // Tater Trooper
    place(&[47], 281, [0, -241], 0),
    // Frenchy
    place(&[49], 295, [0, -256], 0),
    // Melon Lips
    place(&[50], 311, [0, 0], 1),
    place(&[51], 309, [0, 0], 1),
    place(&[52], 313, [0, 0], 1),
    // Squasher
    place(&[57], 321, [0, -256], 0),
    // Apel
    place(&[58], 329, [0, -256], 0),
    // Pea Pod
    place(&[59], 341, [0, -256], 0),
    // Pea Brain
    place(&[60], 355, [0, 0], 0),
    // Boobus Tuber
    place(&[61], 359, [0, -1408], 0),
];

/// Measured in the emulator; see [`super::things::meaning`] for the values
/// over 1000.
const GOLD_PLACES: &[Place] = &[
    // Keen
    place(&[70], 102, [0, -256], 1),
    place(&[71], 110, [0, -256], 1),
    // Keen on the world map
    place(&[575], 356, [0, 0], 1),
    // doors
    place(&[33], 348, [0, -256], 0),
    place(&[2061], 350, [0, -256], 0),
    // carts
    place(&[48], 461, [0, -48], 0),
    place(&[66], 463, [0, -48], 0),
    place(&[1056], 724, [0, -512], 0),
    // Broccolash
    place(&[41], 390, [0, -256], 0),
    // Tomatooth, a blue one on easy and hard
    only(0, place(&[42], 406, [0, -128], 0)),
    only(1, place(&[42], 401, [0, -128], 0)),
    only(HARD, place(&[42], 406, [0, -128], 0)),
    // Carrot Courier
    place(&[43], 414, [0, -256], 0),
    // Asparagusto
    place(&[45], 424, [0, 0], 0),
    // Sour Grape, which looks the other way on easy
    only(0, place(&[46], 431, [0, 0], 1)),
    from(1, place(&[46], 429, [0, 0], 1)),
    // Tater Trooper, Trooperina on easy
    only(0, place(&[47], 446, [0, -241], 0)),
    from(1, place(&[47], 433, [0, -241], 0)),
    // Frenchy
    place(&[49], 465, [0, -256], 0),
    // Melon Lips
    place(&[50], 482, [0, 0], 0),
    place(&[51], 480, [0, 0], 0),
    place(&[52], 484, [0, 0], 0),
    place(&[53], 486, [0, 0], 0),
    // Cantaloupe Lips
    place(&[1050], 498, [0, 0], 0),
    place(&[1051], 496, [0, 0], 0),
    place(&[1052], 500, [0, 0], 0),
    place(&[1053], 502, [0, 0], 0),
    // Squasher
    place(&[57], 512, [0, -256], 0),
    place(&[1057], 521, [0, -256], 0),
    // Apel
    place(&[58], 530, [0, -256], 0),
    // Pea Pod
    place(&[59], 543, [0, -256], 0),
    // Pea Brain
    place(&[60], 554, [0, 0], 0),
    // Boobus Tuber: Bustling Tuberina on easy, in teal on hard
    only(0, place(&[61], 605, [0, -1408], 0)),
    only(1, place(&[61], 563, [0, -1408], 0)),
    only(HARD, place(&[61], 577, [0, -1408], 0)),
    // Celery
    place(&[62], 619, [0, -512], 1),
    // Mushroom
    place(&[55], 625, [0, 0], 0),
    // Brussels Sprout
    place(&[56], 627, [0, -128], 0),
    // Turnip
    place(&[38], 631, [0, -288], 0),
    // Cauliflower
    place(&[39], 633, [0, -416], 1),
    // Rhubarb
    place(&[40], 638, [0, -256], 0),
    // Parsnip
    place(&[37], 644, [0, -256], 0),
    // Horseradish, still in the ground
    place(&[36], 650, [0, -256], 1),
    // Pumpkin
    place(&[44], 654, [0, -241], 1),
    // Eggplant
    place(&[34], 657, [0, -256], 0),
    // Pear
    place(&[1698], 662, [0, -256], 0),
    // Beet
    place(&[1712], 666, [0, -256], 1),
    // Bean Seed
    place(&[1036], 668, [0, 0], 0),
    // Baberry, asleep
    place(&[1037], 677, [0, 0], 1),
    // Kumquat
    place(&[1055], 678, [0, 0], 1),
    // Colonel Corn
    place(&[1038], 681, [0, -256], 0),
    // Mosquito
    place(&[1039], 699, [0, 0], 0),
    // Gargoyle
    place(&[1651], 689, [0, -113], 1),
    // Guard Robot
    place(&[1054], 706, [0, 256], 0),
    // Dream Machine
    place(&[54], 688, [0, -768], 1),
    // Mortimer McMire
    place(&[35], 726, [0, -256], 1),
    // Vorticon, another on each difficulty
    only(0, place(&[68], 710, [0, -256], 1)),
    only(1, place(&[68], 712, [0, -256], 1)),
    only(HARD, place(&[68], 714, [0, -256], 1)),
    // Snake
    place(&[2006], 718, [0, -384], 1),
    // Dave
    place(&[2008], 719, [0, -256], 1),
    // Rover
    place(&[2026], 716, [0, -256], 1),
    place(&[759], 721, [0, -256], 1),
    // Pink Owl
    place(&[760], 709, [0, -288], 1),
    // Kid
    place(&[1062], 723, [0, -256], 1),
];

/// `tables`: as [`Program::tables`].
fn places(tables: &str) -> impl Iterator<Item = &'static Place> {
    let places = match tables {
        "keen1" => KEEN1_PLACES,
        "keen2" => KEEN2_PLACES,
        "keen3" => KEEN3_PLACES,
        "keen4" | "shadowlands" => KEEN4_PLACES,
        "keen5" | "infiltration" => KEEN5_PLACES,
        "keen6" => KEEN6_PLACES,
        "atroxian" => ATROXIAN_PLACES,
        "foray" => FORAY_PLACES,
        "gold" => GOLD_PLACES,
        _ => DREAMS_PLACES,
    };
    let more = match tables {
        "shadowlands" => SHADOWLANDS_PLACES,
        "infiltration" => INFILTRATION_PLACES,
        _ => &[],
    };
    places.iter().chain(more)
}

/// The sprite Keen starts the levels with, as `things.rs` numbers them.
pub(super) fn keen(tables: &str) -> usize {
    // The first in each list.
    places(tables).next().map_or(0, |p| p.sprite)
}

/// The values of the info plane that stand for something, items aside.
pub(super) fn values(tables: &str) -> impl Iterator<Item = u16> {
    places(tables).flat_map(|p| p.values).copied()
}

/// How a tile is in front of sprites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Front {
    Whole,
    /// But for what the tile after it has white.
    Masked,
}

/// The tiles in front of sprites, by what they do.
fn fronts(engine: Engine, behaviors: Vec<(u16, u16)>) -> BTreeMap<u16, Front> {
    let front = |behavior: u16| match (engine, behavior as i16) {
        (Engine::Vorticons, -1) => Some(Front::Whole),
        (Engine::Vorticons, -2) => Some(Front::Masked),
        (Engine::Vorticons, _) => None,
        _ => (behavior & 0x80 != 0).then_some(Front::Whole),
    };
    behaviors
        .into_iter()
        .filter_map(|(n, b)| Some((n, front(b)?)))
        .collect()
}

/// Keen on the world map of Keen 1-3, which has numbers of its own.
const KEEN1_ON_MAP: Place = place(&[255], 0x24, [0, 0], 0);
const KEEN3_ON_MAP: Place = place(&[255], 0x23, [0, 0], 0);
/// Keen 3's Messie, and what its way over the water is marked with.
const MESSIE: Place = place(&[0x2000], 0x82, [0, 0], 0);

/// How an item is put in the level: where its tile is, but for a few.
fn item_place(tables: &str, value: u16, sprite: usize) -> Place {
    match (tables, value) {
        // wetsuit
        ("keen4" | "shadowlands", 35) => place(&[], sprite, [0, -256], 0),
        // flower pot
        ("kdreams", 30) | ("gold", 30 | 1030) => place(&[], sprite, [0, -128], 2),
        // lollipop, which gives the same as the candy with the other value
        ("foray", 4) => place(&[], 213, [0, 0], 2),
        // plushie
        ("foray", 82) => place(&[], sprite, [0, -160], 0),
        _ => place(&[], sprite, [0, 0], 2),
    }
}

fn upside_down(image: &Image) -> Image {
    let rows = image.pixels.chunks(image.width.max(1)).rev();
    Image {
        width: image.width,
        height: image.height,
        pixels: rows.flatten().copied().collect(),
    }
}

/// Something in a level.
struct There {
    /// The tile it's at.
    at: usize,
    place: Place,
    /// From which difficulty on it's there.
    from: usize,
    item: bool,
}

/// The sprites of a game or mod, ready to put in its levels.
pub(super) struct LevelSprites {
    game: &'static Game,
    known: Known,
    enemies: ByValue,
    items: ByValue,
    program: Program,
    graphics: Graphics,
    fronts: BTreeMap<u16, Front>,
}

impl LevelSprites {
    /// `None` where it can't be told what is in the levels or there are no
    /// known sprites: most source mods have their own, the demos number them
    /// otherwise.
    pub fn new(opened: &Opened) -> Option<LevelSprites> {
        let game = opened.game;
        let program = opened.program()?;
        let known = known(program.tables);
        let (graphics, _) = opened
            .own_graphics()
            .inspect_err(|e| tracing::info!("no sprites: {e}"))
            .ok()?;
        if graphics.sprites.len() < known.sprites {
            return None;
        }
        let behaviors = program
            .tile_info()
            .map(|(p, o, maphead)| tile_behaviors(program.tables, game.engine, p, o, maphead))
            .unwrap_or_default();
        Some(LevelSprites {
            game,
            enemies: by_value(known.enemies.iter().copied()),
            items: by_value(known.items.iter()),
            known,
            program,
            graphics,
            fronts: fronts(game.engine, behaviors),
        })
    }

    /// What there is in level `n`, the ones to draw first before the others.
    fn there(&self, n: u8, map: &Tiles) -> Vec<There> {
        let kind = kind_of(self.game, n);
        if kind == LevelKind::Scene {
            return Vec::new();
        }
        let vorticons = self.game.engine == Engine::Vorticons;
        let info = map.planes.get(if vorticons { 1 } else { 2 });
        let info = info.map(Vec::as_slice).unwrap_or_default();
        if vorticons && kind == LevelKind::WorldMap {
            return self.on_early_world_map(info, map.width.into());
        }
        let spawns = Spawns {
            known: &self.known,
            patched: self.program.image.as_deref(),
            original: self.program.original.as_deref(),
        };
        let originals = spawns.originals(values(self.program.tables));
        let mut there = Vec::new();
        for (at, value) in info.iter().enumerate() {
            let value = meaning(self.program.tables, n, *value);
            let Some(&value) = value.and_then(|v| originals.get(&v)) else {
                continue;
            };
            if let Some(&(kind, from)) = self.items.get(&value)
                && let Some(sprite) = kind.sprite
            {
                there.push(There {
                    at,
                    place: item_place(self.program.tables, value, sprite),
                    from,
                    item: true,
                });
            }
            let from = self.enemies.get(&value).map_or(0, |&(_, from)| from);
            let here = places(self.program.tables).filter(|p| p.values.contains(&value));
            there.extend(here.map(|&place| There {
                at,
                place,
                from: from.max(place.from),
                item: false,
            }));
        }
        there.sort_by_key(|t| t.place.priority);
        there
    }

    /// Keen, and Messie in the middle of the first row that has it swim
    /// there.
    fn on_early_world_map(&self, info: &[u16], width: usize) -> Vec<There> {
        let keen3 = self.game.id == "keen3";
        let there = |at, place| There {
            at,
            place,
            from: 0,
            item: false,
        };
        let messie = (width / 2..info.len())
            .step_by(width.max(1))
            .find(|&at| keen3 && MESSIE.values.contains(&info[at]));
        let keen = if keen3 { KEEN3_ON_MAP } else { KEEN1_ON_MAP };
        let start = info.iter().position(|v| keen.values.contains(v));
        let messie = messie.map(|at| there(at, MESSIE));
        messie
            .into_iter()
            .chain(start.map(|at| there(at, keen)))
            .collect()
    }

    /// The difficulties level `n` looks different on: all or just one,
    /// none where there is nothing but items in it.
    pub fn difficulties(&self, n: u8, map: &Tiles) -> &'static [LevelDifficulty] {
        let there = self.there(n, map);
        let mut there = there.iter().filter(|t| !t.item).peekable();
        if there.peek().is_none() {
            &[]
        } else if there.all(|t| t.from == 0 && t.place.last == HARD) {
            &[LevelDifficulty::Normal]
        } else {
            &[
                LevelDifficulty::Easy,
                LevelDifficulty::Normal,
                LevelDifficulty::Hard,
            ]
        }
    }

    /// Draws the items of level `n` on its picture, and what else there is on
    /// a `difficulty`, behind the tiles that are in front of them.
    pub fn draw(
        &self,
        image: &mut Image,
        n: u8,
        map: &Tiles,
        tiles: &tiles::Tiles,
        difficulty: Option<LevelDifficulty>,
    ) {
        let difficulty = difficulty.map(|d| match d {
            LevelDifficulty::Easy => 0,
            LevelDifficulty::Normal => 1,
            LevelDifficulty::Hard => HARD,
        });
        let mut there = self.there(n, map);
        there
            .retain(|t| t.item || difficulty.is_some_and(|d| (t.from..=t.place.last).contains(&d)));
        if there.is_empty() {
            return;
        }
        let (width, height) = (usize::from(map.width), usize::from(map.height));
        let draw = |image: &mut Image, there: &[There]| {
            for There { at, place, .. } in there {
                let sprite = self.known.index(place.sprite);
                let Some(sprite) = sprite.and_then(|s| first_visible(&self.graphics.sprites, s))
                else {
                    continue;
                };
                let Some(picture) = &self.graphics.sprites[sprite] else {
                    continue;
                };
                let origin = self.graphics.origins.get(sprite).copied();
                let (right, mut down) = origin.unwrap_or_default();
                let mut turned = None;
                if place.flipped {
                    down = 0;
                    turned = Some(upside_down(picture));
                }
                let picture = turned.as_ref().unwrap_or(picture);
                let [x, y] = place.offset;
                let pixel = |tile: usize, offset: i32| tile as i32 * 16 + offset.div_euclid(16);
                let (x, y) = (pixel(at % width, x + right), pixel(at / width, y + down));
                draw_sprite(image, (width, height), picture, x, y);
            }
        };
        let (behind, before) =
            there.split_at(there.partition_point(|t| t.place.priority < IN_FRONT));
        draw(image, behind);
        let (plane, set) = match self.game.engine {
            Engine::Vorticons => (0, &tiles.background),
            _ => (1, &tiles.foreground),
        };
        if let Some(plane) = map.planes.get(plane) {
            draw_in_front(image, width, plane, &self.in_front(set));
        }
        draw(image, before);
    }

    /// Of a level's `tiles`, those in front of sprites, as they're drawn
    /// there.
    fn in_front(&self, tiles: &[Option<Tile>]) -> BTreeMap<u16, Tile> {
        let tile = |n: usize| tiles.get(n).copied().flatten();
        self.fronts
            .iter()
            .filter_map(|(&n, front)| {
                let own = tile(n.into())?;
                Some(match front {
                    Front::Whole => (n, own),
                    Front::Masked => (n, masked(&own, &tile(usize::from(n) + 1)?)),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::game;

    /// Only what is built of tiles has no place.
    #[test]
    fn every_enemy_has_a_place() {
        for id in [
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
            let enemies = by_value(known(id).enemies.iter().copied());
            let placed: Vec<u16> = places(id).flat_map(|p| p.values).copied().collect();
            let without: Vec<&str> = enemies
                .iter()
                .filter(|(v, _)| !placed.contains(v))
                .map(|(_, (kind, _))| kind.id)
                .collect();
            let expected: &[&str] = match id {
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
        .map(keen);
        assert_eq!(first, [0, 0, 0, 130, 108, 52, 72]);
    }

    #[test]
    fn turns_a_sprite_upside_down() {
        let image = Image {
            width: 2,
            height: 3,
            pixels: vec![1, 2, 3, 4, 5, 6],
        };
        assert_eq!(upside_down(&image).pixels, [5, 6, 3, 4, 1, 2]);
    }

    #[test]
    fn tiles_in_front_of_sprites() {
        let of = |engine, behaviors: &[(u16, i16)]| {
            fronts(
                engine,
                behaviors.iter().map(|&(n, b)| (n, b as u16)).collect(),
            )
        };
        let keen1 = of(Engine::Vorticons, &[(1, 0), (2, -1), (3, -2), (4, 0x80)]);
        assert_eq!(
            keen1,
            BTreeMap::from([(2, Front::Whole), (3, Front::Masked)])
        );
        let keen4 = of(Engine::Galaxy, &[(1, 4), (2, 0x80), (3, 0x83)]);
        assert_eq!(
            keen4,
            BTreeMap::from([(2, Front::Whole), (3, Front::Whole)])
        );
    }

    #[test]
    fn sprites_by_difficulty_behind_tiles_and_at_their_place() {
        let sprite = |color| {
            Some(Image {
                width: 8,
                height: 24,
                pixels: vec![color; 8 * 24],
            })
        };
        let known = known("keen4");
        let mut sprites = vec![sprite(1); known.sprites];
        sprites[315 - known.first_sprite] = sprite(9);
        sprites[227 - known.first_sprite] = sprite(12);
        let mut origins = vec![(0, 0); known.sprites];
        origins[315 - known.first_sprite] = (32, 0);
        let found = LevelSprites {
            game: game("keen4").unwrap(),
            enemies: by_value(known.enemies.iter().copied()),
            items: by_value(known.items.iter()),
            known,
            program: Program {
                tables: "keen4",
                head_file: None,
                image: None,
                original: None,
                maphead: None,
                levels: BTreeMap::new(),
            },
            graphics: Graphics {
                pictures: Vec::new(),
                sprites,
                origins,
            },
            fronts: BTreeMap::from([(1, Front::Whole)]),
        };
        // Two by three tiles; slugs in the last row, the second from normal
        // on, a tile in front of the first one's feet, and 100 points at the
        // top.
        let map = Tiles {
            width: 2,
            height: 3,
            planes: vec![
                vec![0; 6],
                vec![0, 0, 0, 0, 1, 0],
                vec![0, 61, 0, 0, 22, 43],
            ],
        };
        let tiles = tiles::Tiles {
            background: vec![Some([2; 256])],
            foreground: vec![None, Some([3; 256])],
        };
        let drawn = |difficulty| {
            let mut image = tiles.draw(2, &map.planes[0], &map.planes[1]).unwrap();
            found.draw(&mut image, 1, &map, &tiles, difficulty);
            move |x: usize, y: usize| image.pixels[y * 32 + x]
        };
        let easy = drawn(Some(LevelDifficulty::Easy));
        // 113 sixteenths up is 8 pixels, the origin 2 to the right.
        assert_eq!([easy(1, 24), easy(2, 23), easy(2, 24)], [2, 2, 9]);
        assert_eq!([easy(9, 31), easy(10, 31), easy(2, 32)], [9, 2, 3]);
        assert_eq!(easy(18, 40), 2);
        assert_eq!(drawn(Some(LevelDifficulty::Normal))(18, 40), 9);
        // Items are there without the others too.
        let empty = drawn(None);
        assert_eq!([empty(16, 0), easy(16, 0), empty(2, 24)], [12, 12, 2]);
        assert_eq!(found.difficulties(1, &map).len(), 3);
        // On the high scores too.
        assert_eq!(found.difficulties(19, &map).len(), 3);
        // One picture is enough where all are the same.
        let same = |info: Vec<u16>| {
            let map = Tiles {
                planes: vec![vec![0; 6], vec![0; 6], info],
                ..map
            };
            found.difficulties(1, &map)
        };
        assert_eq!(same(vec![0, 0, 0, 0, 1, 27]), [LevelDifficulty::Normal]);
        assert!(same(vec![0, 0, 61, 0, 0, 0]).is_empty());
    }
}
