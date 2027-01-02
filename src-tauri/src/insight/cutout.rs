//! Things that are built of the level's tiles, or sit in them, cut out of
//! the levels.

use std::collections::BTreeMap;

use keen_graphics::Image;
use keen_graphics::tiles::{TRANSPARENT, Tile};

use super::tables::Cutout;

/// The tiles of a cutout, row by row; `None` past the level's edge.
pub(super) type Around = Vec<Option<u16>>;

/// The tiles around the place `at` in a level's `plane`.
pub(super) fn tiles_around(cutout: Cutout, plane: &[u16], level_width: usize, at: usize) -> Around {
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
pub(super) fn usual(places: Vec<(u8, Around)>) -> Option<(u8, Around)> {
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
pub(super) fn cut_out(
    cutout: Cutout,
    tiles: &[Option<Tile>],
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
