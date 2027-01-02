//! Keen 3.

use super::*;

pub const TABLES: Tables = Tables {
    enemies: &[ENEMIES],
    places: &[PLACES],
    early_map: Some(EarlyMap {
        keen: place(&[255], 0x23, [0, 0], 0),
        messie: Some(place(&[0x2000], 0x82, [0, 0], 0)),
    }),
    list: List {
        at: 0x3BFA,
        first: [0x3ADF, 0x3AE9],
        last: 18,
    },
    tiles: &[(715, 0)],
    more_tile_items: &[(27, "ankh"), (28, "ammo")],
    ..VORTICONS
};

const ENEMIES: &[Kind] = &[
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

const PLACES: &[Place] = &[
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
