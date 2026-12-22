//! The pictures (menus, title, story) and sprites (Keen, enemies, items) of
//! a game. Keen 4-6 and Keen Dreams keep them in EGAGRAPH, their sizes in
//! its first three chunks (<https://moddingwiki.shikadi.net/wiki/EGAGraph_Format>);
//! Keen 1-3 in EGALATCH and EGASPRIT, listed in EGAHEAD
//! ([`crate::vorticons::graphics`]).

use crate::egagraph::EgaGraph;
use crate::tiles::TRANSPARENT;
use crate::{CGA_COLORS, Error, Image};

/// By number; `None` for empty slots and unreadable ones. What shows
/// through is [`TRANSPARENT`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Graphics {
    /// The masked ones after the others.
    pub pictures: Vec<Option<Image>>,
    pub sprites: Vec<Option<Image>>,
    /// How far right and down of its place in the level the game draws each
    /// sprite, in sixteenths of a pixel; none in Keen 1-3.
    pub origins: Vec<(i32, i32)>,
}

impl Graphics {
    pub fn from_graph(graph: &EgaGraph) -> Result<Graphics, Error> {
        let table = graph.pictures()?;
        // A mod without any has no table.
        let sizes = |chunk: usize, entry: usize| -> Vec<(usize, usize)> {
            let table = graph.chunk(chunk).unwrap_or_default();
            let word = |e: &[u8], at: usize| usize::from(u16::from_le_bytes([e[at], e[at + 1]]));
            table
                .chunks_exact(entry)
                .map(|e| (word(e, 0), word(e, 2)))
                .collect()
        };
        let (masked, sprites) = (sizes(1, 4), sizes(2, 18));
        // The sprites' table goes on with their origins.
        let origins = graph.chunk(2).unwrap_or_default();
        let signed = |e: &[u8], at: usize| i32::from(i16::from_le_bytes([e[at], e[at + 1]]));
        let first_masked = graph.first_picture_chunk()? + table.len();
        let first_sprite = first_masked + masked.len();
        let read = |first: usize, sizes: &[(usize, usize)]| -> Vec<Option<Image>> {
            (first..)
                .zip(sizes)
                .map(|(n, &(w, h))| masked_image(&graph.chunk(n).ok()?, w, h, graph.is_cga()))
                .collect()
        };
        Ok(Graphics {
            pictures: (0..table.len())
                .map(|i| graph.picture(i).ok())
                .chain(read(first_masked, &masked))
                .collect(),
            sprites: read(first_sprite, &sprites),
            origins: origins
                .as_chunks::<18>()
                .0
                .iter()
                .map(|e| (signed(e, 4), signed(e, 6)))
                .collect(),
        })
    }
}

/// The picture `data` holds: a mask, whose set pixels show what's behind,
/// then the picture, `width` bytes by `height` rows each.
pub(crate) fn masked_image(data: &[u8], width: usize, height: usize, cga: bool) -> Option<Image> {
    let plane = width * height;
    if plane == 0 || width > 80 || height > 480 {
        return None;
    }
    let (mask, over) = data.split_at_checked(plane)?;
    if cga {
        let over = over.get(..plane)?;
        let two = |bytes: &[u8], i: usize| (bytes[i / 4] >> (6 - 2 * (i % 4))) & 3;
        return Some(Image {
            width: width * 4,
            height,
            pixels: (0..plane * 4)
                .map(|i| match two(mask, i) {
                    3 => TRANSPARENT,
                    _ => CGA_COLORS[usize::from(two(over, i))],
                })
                .collect(),
        });
    }
    let mut image = Image::from_planar(over, width * 8, height).ok()?;
    for (i, p) in image.pixels.iter_mut().enumerate() {
        if (mask[i / 8] >> (7 - i % 8)) & 1 == 1 {
            *p = TRANSPARENT;
        }
    }
    Some(image)
}

/// Whether there is nothing to see in it: all transparent or all black.
pub fn is_blank(image: &Image) -> bool {
    image.pixels.iter().all(|&p| p == TRANSPARENT) || image.pixels.iter().all(|&p| p == 0)
}

/// Pixels between two pictures on a sheet.
const GAP: usize = 4;

/// All `images` on one sheet, in rows at most `width` wide (more where a
/// single one is wider); `None` without any.
pub fn arrange(images: &[&Image], width: usize) -> Option<Image> {
    let width = images.iter().map(|i| i.width).max()?.max(width);
    let (mut x, mut y, mut row) = (0, 0, 0);
    let mut spots = Vec::with_capacity(images.len());
    for image in images {
        if x > 0 && x + image.width > width {
            (x, y, row) = (0, y + row + GAP, 0);
        }
        spots.push((x, y));
        x += image.width + GAP;
        row = row.max(image.height);
    }
    let height = y + row;
    let mut sheet = Image {
        width,
        height,
        pixels: vec![TRANSPARENT; width * height],
    };
    for (image, (x, y)) in images.iter().zip(spots) {
        for (r, pixels) in image.pixels.chunks(image.width.max(1)).enumerate() {
            let at = (y + r) * width + x;
            sheet.pixels[at..at + pixels.len()].copy_from_slice(pixels);
        }
    }
    Some(sheet)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: usize, height: usize, color: u8) -> Image {
        Image {
            width,
            height,
            pixels: vec![color; width * height],
        }
    }

    #[test]
    fn the_mask_leaves_out_what_shows_through() {
        // One row of 8 pixels: the left half masked, white over it all.
        let ega = masked_image(&[0xF0, 0xFF, 0xFF, 0xFF, 0xFF], 1, 1, false).unwrap();
        assert_eq!(ega.pixels, [[TRANSPARENT; 4], [15; 4]].concat());
        // Four pixels of two bits.
        let cga = masked_image(&[0b1111_0000, 0b0101_0110], 1, 1, true).unwrap();
        assert_eq!(cga.pixels, [TRANSPARENT, TRANSPARENT, 11, 13]);
        assert!(masked_image(&[0; 4], 1, 1, false).is_none());
        assert!(masked_image(&[], 0, 1, false).is_none());
    }

    #[test]
    fn a_sheet_starts_a_new_row_where_one_is_full() {
        let (a, b, c) = (image(8, 2, 1), image(8, 4, 2), image(8, 1, 3));
        let sheet = arrange(&[&a, &b, &c], 20).unwrap();
        assert_eq!((sheet.width, sheet.height), (20, 4 + GAP + 1));
        assert_eq!(sheet.pixels[0], 1);
        assert_eq!(sheet.pixels[8 + GAP], 2);
        assert_eq!(sheet.pixels[(4 + GAP) * 20], 3);
        assert_eq!(sheet.pixels[2 * 20], TRANSPARENT);
        assert_eq!(arrange(&[&image(30, 1, 1)], 20).unwrap().width, 30);
        assert!(arrange(&[], 20).is_none());
    }
}
