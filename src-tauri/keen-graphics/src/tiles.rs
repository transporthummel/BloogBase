//! The 16x16 tiles levels are built from, and pictures of whole levels and
//! of all tiles. Keen 4-6 and Keen Dreams keep them in EGAGRAPH, background
//! and masked foreground apart; Keen 1-3 in EGALATCH
//! ([`crate::vorticons::tiles`]). See
//! <https://moddingwiki.shikadi.net/wiki/EGAGraph_Format>.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::egagraph::EgaGraph;
use crate::{CGA_COLORS, Error, Image};

/// Width and height of a tile.
pub const TILE: usize = 16;
/// The pixel of [`Image`]s drawn here where nothing is, beside the 16
/// colors.
pub const TRANSPARENT: u8 = 16;
/// The rows and columns around a level the game never shows.
const BORDER: usize = 2;

/// Colors, row by row; [`TRANSPARENT`] in a foreground tile.
pub type Tile = [u8; TILE * TILE];

/// Where a release of a game has its tiles in EGAGRAPH.
#[derive(Debug, Clone, Copy)]
pub struct Layout {
    /// The chunks background tile 0 may be, by release.
    pub starts: &'static [usize],
    /// How many tiles there are of each kind.
    pub background: usize,
    pub foreground: usize,
}

/// All tiles by number; `None` for empty slots and unreadable ones.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Tiles {
    pub background: Vec<Option<Tile>>,
    pub foreground: Vec<Option<Tile>>,
}

impl Tiles {
    /// The tiles of `graph`, laid out as one of `layouts`. They follow the
    /// fonts, pictures and sprites, whose tables say how many there are, and
    /// two chunks of small tiles; mods may shorten a table and leave the
    /// tiles where they were.
    pub fn from_graph(graph: &EgaGraph, layouts: &[Layout]) -> Result<Tiles, Error> {
        let counted = || {
            Ok::<_, Error>(
                graph.first_picture_chunk()?
                    + graph.pictures()?.len()
                    + graph.chunk(1)?.len() / 4
                    + graph.chunk(2)?.len() / 18
                    + 2,
            )
        };
        let counted = counted().ok();
        let cga = graph.is_cga();
        let (len, masked_len) = if cga { (64, 128) } else { (128, 160) };
        // Elsewhere these would be something else's bytes.
        let share = |start: usize, l: &Layout| {
            let masked = start + l.background;
            let fits: Vec<bool> = (start..masked)
                .filter_map(|n| graph.fits(n, len))
                .chain((masked..masked + l.foreground).filter_map(|n| graph.fits(n, masked_len)))
                .collect();
            fits.iter().filter(|&&f| f).count() * 100 / fits.len().max(1)
        };
        let (fit, start, layout) = layouts
            .iter()
            .flat_map(|l| {
                let known = l.starts.iter().copied().filter(|&s| Some(s) != counted);
                known.chain(counted).map(move |start| (start, l))
            })
            .map(|(start, l)| (share(start, l), start, l))
            // Of equals the last, so the counted start goes first.
            .max_by_key(|&(fit, ..)| fit)
            .ok_or(Error::Format("no layout to try"))?;
        if fit < 90 {
            return Err(Error::Format("the tiles aren't where the game has them"));
        }
        let masked = start + layout.background;
        let counts = (layout.background, layout.foreground);
        let background = (start..masked)
            .map(|n| {
                let data = graph.sized_chunk(n, len).ok()?;
                let pixels = stored_pixels(&data, cga)?;
                Some(pixels.map(|p| color(p, cga)))
            })
            .collect();
        let foreground = (masked..masked + counts.1)
            .map(|n| {
                let data = graph.sized_chunk(n, masked_len).ok()?;
                let (mask, over) = data.split_at(if cga { 64 } else { 32 });
                let mut pixels = stored_pixels(over, cga)?;
                for (i, p) in pixels.iter_mut().enumerate() {
                    // Kept: what's behind shows.
                    let kept = if cga {
                        (mask[i / 4] >> (6 - 2 * (i % 4))) & 3 == 3
                    } else {
                        (mask[i / 8] >> (7 - i % 8)) & 1 == 1
                    };
                    *p = if kept { TRANSPARENT } else { color(*p, cga) };
                }
                Some(pixels)
            })
            .collect();
        Ok(Tiles {
            background,
            foreground,
        })
    }

    /// A level `width` tiles wide from its tile planes, without the border
    /// the game never shows. Tiles there are none of stay black; `None` if
    /// that's all.
    pub fn draw(&self, width: usize, background: &[u16], foreground: &[u16]) -> Option<Image> {
        let height = background.len().checked_div(width)?;
        let (columns, rows) = (shown(width), shown(height));
        let mut image = Image {
            width: columns.len() * TILE,
            height: rows.len() * TILE,
            pixels: vec![0; columns.len() * rows.len() * TILE * TILE],
        };
        let mut drawn = false;
        for (y, row) in rows.enumerate() {
            for (x, column) in columns.clone().enumerate() {
                let at = row * width + column;
                let behind = self.background.get(usize::from(background[at]));
                drawn |= put(&mut image, x, y, behind);
                // Foreground tile 0 is none.
                if let Some(&tile) = foreground.get(at).filter(|&&t| t != 0) {
                    drawn |= put(&mut image, x, y, self.foreground.get(usize::from(tile)));
                }
            }
        }
        drawn.then_some(image)
    }
}

/// Of `n` rows or columns of a level, those without the border.
fn shown(n: usize) -> Range<usize> {
    if n > 2 * BORDER {
        BORDER..n - BORDER
    } else {
        0..n
    }
}

/// Puts `sprite` on `image`, a picture [`Tiles::draw`] made of a level of
/// `size` tiles, `x` and `y` pixels from the level's top left, border
/// included. What sticks out is cut off.
pub fn draw_sprite(image: &mut Image, size: (usize, usize), sprite: &Image, x: i32, y: i32) {
    let border = |n: usize| (shown(n).start * TILE) as i32;
    let (left, top) = (x - border(size.0), y - border(size.1));
    for (row, pixels) in (top..).zip(sprite.pixels.chunks(sprite.width.max(1))) {
        for (column, &p) in (left..).zip(pixels) {
            if let (Ok(column), Ok(row)) = (usize::try_from(column), usize::try_from(row))
                && p != TRANSPARENT
                && column < image.width
                && row < image.height
            {
                image.pixels[row * image.width + column] = p;
            }
        }
    }
}

/// Draws the tiles of a level's `plane` again that are in front of its
/// sprites: those `front` has something for.
pub fn draw_in_front(image: &mut Image, width: usize, plane: &[u16], front: &BTreeMap<u16, Tile>) {
    let Some(height) = plane.len().checked_div(width) else {
        return;
    };
    for (y, row) in shown(height).enumerate() {
        for (x, column) in shown(width).enumerate() {
            if let Some(tile) = front.get(&plane[row * width + column]) {
                put(image, x, y, Some(&Some(*tile)));
            }
        }
    }
}

/// `tile` with what `mask` has white left out, as Keen 1-3 draw a tile that
/// is partly in front of sprites.
pub fn masked(tile: &Tile, mask: &Tile) -> Tile {
    std::array::from_fn(|i| if mask[i] == 15 { TRANSPARENT } else { tile[i] })
}

/// `tiles` in rows of `columns`, as level editors show them. Rows without
/// a tile at the end are left out; `None` without any.
pub fn sheet(tiles: &[Option<Tile>], columns: usize) -> Option<Image> {
    let blank = |t: &Option<Tile>| {
        t.is_none_or(|t| t.iter().all(|&p| p == TRANSPARENT) || t.iter().all(|&p| p == 0))
    };
    let last = tiles.iter().rposition(|t| !blank(t))?;
    let rows = last / columns + 1;
    let mut image = Image {
        width: columns * TILE,
        height: rows * TILE,
        pixels: vec![TRANSPARENT; columns * rows * TILE * TILE],
    };
    for (n, tile) in tiles.iter().enumerate().take(rows * columns) {
        put(&mut image, n % columns, n / columns, Some(tile));
    }
    Some(image)
}

/// Whether there was a tile to put there.
fn put(image: &mut Image, x: usize, y: usize, tile: Option<&Option<Tile>>) -> bool {
    let Some(Some(tile)) = tile else { return false };
    for (row, pixels) in tile.as_chunks::<TILE>().0.iter().enumerate() {
        let at = (y * TILE + row) * image.width + x * TILE;
        for (to, &p) in image.pixels[at..at + TILE].iter_mut().zip(pixels) {
            if p != TRANSPARENT {
                *to = p;
            }
        }
    }
    true
}

/// A tile's pixels as stored: EGA colors or two-bit CGA values.
fn stored_pixels(data: &[u8], cga: bool) -> Option<Tile> {
    if cga {
        let data = data.get(..64)?;
        Some(std::array::from_fn(|i| {
            (data[i / 4] >> (6 - 2 * (i % 4))) & 3
        }))
    } else {
        let image = Image::from_planar(data, TILE, TILE).ok()?;
        image.pixels.try_into().ok()
    }
}

fn color(pixel: u8, cga: bool) -> u8 {
    if cga {
        CGA_COLORS[usize::from(pixel & 3)]
    } else {
        pixel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiles() -> Tiles {
        let mut over = [TRANSPARENT; TILE * TILE];
        over[0] = 4;
        Tiles {
            background: vec![Some([1; TILE * TILE]), None, Some([2; TILE * TILE])],
            foreground: vec![Some([9; TILE * TILE]), Some(over)],
        }
    }

    #[test]
    fn draws_the_foreground_over_the_background() {
        let image = tiles().draw(2, &[0, 2], &[0, 1]).unwrap();
        assert_eq!((image.width, image.height), (32, 16));
        assert_eq!(image.pixels[0], 1);
        assert_eq!(image.pixels[16..18], [4, 2]);
        // A tile there is none of.
        let image = tiles().draw(2, &[1, 0], &[77, 0]).unwrap();
        assert_eq!((image.pixels[0], image.pixels[16]), (0, 1));
        assert!(tiles().draw(1, &[1], &[77]).is_none());
        assert!(tiles().draw(0, &[], &[]).is_none());
    }

    #[test]
    fn leaves_out_the_border() {
        let mut map = [0; 36];
        map[2 * 6 + 2] = 2;
        let image = tiles().draw(6, &map, &[]).unwrap();
        assert_eq!((image.width, image.height), (32, 32));
        assert_eq!((image.pixels[0], image.pixels[16]), (2, 1));
    }

    #[test]
    fn sprites_go_behind_tiles_in_front() {
        let map = [0; 36];
        let mut image = tiles().draw(6, &map, &[]).unwrap();
        let sprite = Image {
            width: 16,
            height: 1,
            pixels: [vec![7; 15], vec![TRANSPARENT]].concat(),
        };
        // One in the level, one halfway in the border, one outside.
        draw_sprite(&mut image, (6, 6), &sprite, 40, 33);
        draw_sprite(&mut image, (6, 6), &sprite, 24, 32);
        draw_sprite(&mut image, (6, 6), &sprite, 0, -5);
        assert_eq!(image.pixels[..9], [7, 7, 7, 7, 7, 7, 7, 1, 1]);
        assert_eq!(
            image.pixels[32 + 7..32 + 24],
            [[1].as_slice(), &[7; 15], &[1]].concat()
        );

        let mut mask = [0; TILE * TILE];
        mask[0] = 15;
        let mut plane = map;
        plane[2 * 6 + 2] = 5;
        let front = BTreeMap::from([(5, masked(&[3; TILE * TILE], &mask))]);
        draw_in_front(&mut image, 6, &plane, &front);
        assert_eq!(image.pixels[..2], [7, 3]);
        assert_eq!(image.pixels[32 + 15..32 + 17], [3, 7]);
    }

    #[test]
    fn sheets_end_with_the_last_tile() {
        let mut all = tiles().background;
        all.extend([None, None]);
        let image = sheet(&all, 2).unwrap();
        assert_eq!((image.width, image.height), (32, 32));
        assert_eq!((image.pixels[0], image.pixels[16]), (1, TRANSPARENT));
        assert!(sheet(&[None], 2).is_none());
    }
}
