//! Keen Dreams.

use super::*;

pub const TABLES: Tables = Tables {
    enemies: &[ENEMIES],
    items: ITEMS,
    places: &[PLACES],
    // flower pot
    item_places: &[place(&[30], 190, [0, -128], 2)],
    sounds: SOUNDS,
    first_sprite: 71,
    sprites: 297,
    list: List {
        at: 0x49DD,
        first: [0x2A6, 0x2BD],
        last: 254,
    },
    points: &[100, 200, 500, 1000, 2000, 5000],
    point_items: &POINTS,
    ..DREAMS
};

const ENEMIES: &[Kind] = &[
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

const ITEMS: &[Kind] = &[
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

const PLACES: &[Place] = &[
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

const SOUNDS: &str = "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd throw - flowerPower gotbonussnd \
     boobusBomb flowered unflowered wldentersnd wakeUp lvldonesnd wldblocksnd \
     bumpheadsnd taterSwings bounce extramansnd dooropensnd bombThrown bombExplodes \
     boobusGone key grapeScreams plummetsnd clicksnd tick";
