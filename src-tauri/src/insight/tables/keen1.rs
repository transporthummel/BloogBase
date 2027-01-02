//! Keen 1.

use super::*;

pub const TABLES: Tables = Tables {
    enemies: &[ENEMIES],
    places: &[PLACES],
    list: List {
        at: 0x1709,
        first: [0x1656, 0x1661],
        last: 5,
    },
    tiles: &[(611, 0)],
    ..VORTICONS
};

const ENEMIES: &[Kind] = &[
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

const PLACES: &[Place] = &[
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
