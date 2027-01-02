//! Keen 2.

use super::*;

pub const TABLES: Tables = Tables {
    enemies: &[ENEMIES],
    places: &[PLACES],
    list: List {
        at: 0x3BE2,
        first: [0x3B5E, 0x3B68],
        last: 4,
    },
    tiles: &[(689, 0)],
    ..VORTICONS
};

const ENEMIES: &[Kind] = &[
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

const PLACES: &[Place] = &[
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
