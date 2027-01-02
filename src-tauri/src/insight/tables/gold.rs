//! Keen Dreams Gold Edition of 2026-05-31 and 2027-01-02, a source mod made
//! from Keen Dreams that is played in place of Keen 4.

use super::*;

/// The version of 2026-05-31.
pub const TABLES: Tables = Tables {
    engine: Engine::Dreams,
    enemies: &[ENEMIES, KID],
    items: ITEMS,
    places: &[PLACES, KID_PLACE],
    item_places: &[
        // flower pot, and what is in its place at night
        place(&[30], 308, [0, -128], 2),
        place(&[1030], 314, [0, -128], 2),
    ],
    sounds: SOUNDS,
    first_sprite: 94,
    sprites: 799,
    tiles: DREAMS.tiles,
    own_names: true,
    meaning,
    ..SOURCE_MOD
};

/// The version of 2027-01-02, which has a note with a message in place of the
/// kid. Nothing else the levels hold has changed.
pub const TABLES_2027: Tables = Tables {
    enemies: &[ENEMIES],
    places: &[PLACES, NOTE_PLACE],
    ..TABLES
};

/// It has other things in the levels at night, and some of the values depend
/// on the level.
fn meaning(level: u8, value: u16) -> Option<u16> {
    let night = (23..=46).contains(&level);
    match value {
        35 if level != 21 => None,
        // a metal door
        61 if level == 18 => Some(2061),
        // guests from other games
        65 => matches!(level, 6 | 8 | 26).then_some(2000 + u16::from(level)),
        760 if !matches!(level, 22 | 46) => None,
        651 | 698 | 712 => night.then_some(value + NIGHT),
        21..=27 | 29 | 30 | 36..=39 | 50..=57 | 62 | 67 if night => Some(value + NIGHT),
        _ => Some(value),
    }
}

/// What a value from level 23 on, at night, stands for in Keen Dreams Gold
/// Edition is listed this much higher, where it's something else there.
const NIGHT: u16 = 1000;

/// From the source of Keen Dreams Gold Edition and what its program does
/// with each value; the creatures are named as in its source and its list of
/// changes. See [`meaning`] for the values over 1000.
const ENEMIES: &[Kind] = &[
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
];

const KID: &[Kind] = &[one("Kid", 723, &[1062])];

const ITEMS: &[Kind] = &[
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

/// Measured in the emulator; see [`meaning`] for the values
/// over 1000.
const PLACES: &[Place] = &[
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
];

const KID_PLACE: &[Place] = &[place(&[1062], 723, [0, -256], 1)];
const NOTE_PLACE: &[Place] = &[place(&[1062], 723, [0, 0], 1)];

const SOUNDS: &str = "- keenScreams keenjumpsnd keenlandsnd throw pogojumpsnd flowerPower gotbonussnd \
     boobusBomb flowered unflowered wldentersnd wakeUp lvldonesnd wldblocksnd \
     bumpheadsnd taterSwings bounce extramansnd dooropensnd bombThrown bombExplodes \
     boobusGone key grapeScreams plummetsnd statusShow statusHide keenwalksnd \
     wldblocksnd";
