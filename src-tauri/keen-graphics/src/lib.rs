//! Reads the title screen, levels and tiles of a Commander Keen game from the
//! player's own game files, for its cover (PLAN.md §15) and the "What's
//! inside" page (§9.8). Nothing is shipped: the
//! pictures are made locally from files the player has.
//!
//! Defensive like `keen-saves`: files come from any version or mod, so a
//! file that doesn't match is an error, never a panic.
//!
//! - Keen 1-3: the `TITLE` bitmap over the title level ([`vorticons`]).
//! - Keen 4-6: the most colorful 320x200 picture in EGAGRAPH ([`egagraph`]).
//! - Keen Dreams 1.13: `TITLESCR` in the Softdisk library `KDREAMS.CMP`
//!   ([`slib`], [`ilbm`]).
//! - Keen Dreams 1.0 and 1.05: the title map in `GAMEMAPS.KDR` ([`titlemap`]).
//! - Levels ([`maps`], [`titlemap`], [`vorticons`]) and their tiles ([`tiles`]).
//! - Pictures and sprites ([`graphics`]).
//! - Sounds and music, to compare ([`audio`]).

use std::fmt;

pub mod audio;
pub mod composite;
pub mod egagraph;
pub mod graphics;
pub mod huffman;
pub mod ilbm;
pub mod lzexe;
pub mod maps;
pub mod pklite;
pub mod shrink;
pub mod slib;
pub mod synth;
pub mod tiles;
pub mod titlemap;
pub mod vorticons;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Format(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Format(what) => f.write_str(what),
        }
    }
}

impl std::error::Error for Error {}

/// A 16-color EGA picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    /// One EGA color index (0-15) per pixel, row by row.
    pub pixels: Vec<u8>,
}

/// The default EGA palette.
pub const EGA_PALETTE: [[u8; 3]; 16] = [
    [0x00, 0x00, 0x00],
    [0x00, 0x00, 0xAA],
    [0x00, 0xAA, 0x00],
    [0x00, 0xAA, 0xAA],
    [0xAA, 0x00, 0x00],
    [0xAA, 0x00, 0xAA],
    [0xAA, 0x55, 0x00],
    [0xAA, 0xAA, 0xAA],
    [0x55, 0x55, 0x55],
    [0x55, 0x55, 0xFF],
    [0x55, 0xFF, 0x55],
    [0x55, 0xFF, 0xFF],
    [0xFF, 0x55, 0x55],
    [0xFF, 0x55, 0xFF],
    [0xFF, 0xFF, 0x55],
    [0xFF, 0xFF, 0xFF],
];

/// The EGA colors of the palette the CGA games use: black, light cyan, light
/// magenta, white.
pub(crate) const CGA_COLORS: [u8; 4] = [0, 11, 13, 15];

impl Image {
    /// From EGA planar data: all of plane 0 (blue), then green, red and
    /// intensity, each `width / 8 * height` bytes.
    pub fn from_planar(data: &[u8], width: usize, height: usize) -> Result<Self, Error> {
        let plane = width / 8 * height;
        if data.len() < plane * 4 {
            return Err(Error::Format("picture data too short"));
        }
        let mut pixels = vec![0u8; width * height];
        for (i, px) in pixels.iter_mut().enumerate() {
            let byte = i / 8;
            let shift = 7 - i % 8;
            for p in 0..4 {
                *px |= ((data[p * plane + byte] >> shift) & 1) << p;
            }
        }
        Ok(Image {
            width,
            height,
            pixels,
        })
    }

    /// From CGA data: 4 pixels per byte, leftmost in the top bits, in the
    /// palette the games use.
    pub fn from_cga(data: &[u8], width: usize, height: usize) -> Result<Self, Error> {
        if data.len() < width / 4 * height {
            return Err(Error::Format("picture data too short"));
        }
        let pixels = (0..width * height)
            .map(|i| CGA_COLORS[usize::from((data[i / 4] >> (6 - 2 * (i % 4))) & 3)])
            .collect();
        Ok(Image {
            width,
            height,
            pixels,
        })
    }

    /// How many of the 16 colors the picture uses.
    pub fn color_count(&self) -> usize {
        let mut used = [false; 16];
        for &c in &self.pixels {
            used[usize::from(c & 15)] = true;
        }
        used.iter().filter(|&&u| u).count()
    }

    /// 8-bit RGB, row by row.
    pub fn to_rgb(&self) -> Vec<u8> {
        self.to_rgb_with(&EGA_PALETTE)
    }

    /// 8-bit RGB of a CGA picture as a composite monitor shows it, for
    /// mods that draw in its artifact colors (see [`composite`]).
    pub fn to_composite_rgb(&self) -> Vec<u8> {
        composite::to_rgb(self)
    }

    /// 8-bit RGB in another palette, like one a mod sets.
    pub fn to_rgb_with(&self, palette: &[[u8; 3]; 16]) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|&c| palette[usize::from(c & 15)])
            .collect()
    }
}

/// The title screen of Keen 1-3 from `EGAHEAD`, `EGALATCH` and `LEVEL90`.
/// Mods with the tileset loader patch name a `tileset` file for the level
/// in `TILEHEAD` (see [`vorticons_tileset_name`]).
pub fn vorticons_title(
    egahead: &[u8],
    egalatch: &[u8],
    level90: &[u8],
    tileset: Option<&[u8]>,
) -> Result<Image, Error> {
    vorticons::title(egahead, egalatch, level90, tileset, (320, 200))
}

/// [`vorticons_title`] on a bigger screen, for mods that switch to another
/// video mode, as Keen 1 640x480 Redux does to VGA mode 12h: the level shows
/// as far as the screen reaches.
pub fn vorticons_title_sized(
    egahead: &[u8],
    egalatch: &[u8],
    level90: &[u8],
    tileset: Option<&[u8]>,
    width: usize,
    height: usize,
) -> Result<Image, Error> {
    vorticons::title(egahead, egalatch, level90, tileset, (width, height))
}

/// Whether a Keen 1-3 `EGALATCH` is shorter than its `EGAHEAD` says, as in
/// Keen Static: the game then shows scrambled graphics.
pub fn vorticons_latch_is_short(egahead: &[u8], egalatch: &[u8]) -> bool {
    vorticons::latch_is_short(egahead, egalatch)
}

/// The tileset file a mod's `TILEHEAD` names for `level`.
pub fn vorticons_tileset_name(tilehead: &[u8], level: usize) -> Option<String> {
    vorticons::tileset_name(tilehead, level)
}

/// The title screen of Keen 4-6 from the game's executable and EGAGRAPH.
/// Mods often bring their own EGAHEAD and EGADICT files; whatever is
/// missing is taken from the executable.
pub fn galaxy_title(
    exe: &[u8],
    egagraph: &[u8],
    egahead: Option<&[u8]>,
    egadict: Option<&[u8]>,
) -> Result<Image, Error> {
    let image = load_image(exe)?;
    galaxy_graph(&image, egagraph, egahead, egadict)?.title(&image)
}

/// EGAGRAPH opened with the unpacked executable `image`, as for
/// [`galaxy_title`].
pub fn galaxy_graph<'a>(
    image: &[u8],
    egagraph: &'a [u8],
    egahead: Option<&[u8]>,
    egadict: Option<&[u8]>,
) -> Result<egagraph::EgaGraph<'a>, Error> {
    match egahead {
        Some(head) => egagraph::EgaGraph::from_files(egagraph, head, 3, egadict, image),
        // The Keen 4 special demo still has 4-byte offsets, like Keen Dreams.
        None => egagraph::EgaGraph::from_exe(egagraph, image, 3)
            .or_else(|_| egagraph::EgaGraph::from_exe(egagraph, image, 4)),
    }
}

/// CGAGRAPH, the graphics of a CGA release of Keen 4-6, opened with the
/// unpacked executable `image` and the header from a mod's own file if it
/// has one.
pub fn galaxy_cga_graph<'a>(
    image: &[u8],
    cgagraph: &'a [u8],
    cgahead: Option<&[u8]>,
) -> Result<egagraph::EgaGraph<'a>, Error> {
    Ok(match cgahead {
        Some(head) => egagraph::EgaGraph::from_files(cgagraph, head, 3, None, image)?,
        None => egagraph::EgaGraph::from_exe(cgagraph, image, 3)?,
    }
    .cga())
}

/// The title screen of Keen Dreams 1.13 from `KDREAMS.CMP`.
pub fn dreams_title(cmp: &[u8]) -> Result<Image, Error> {
    ilbm::decode(&slib::entry(cmp, "TITLESCR.LBM")?)
}

/// The title screen of Keen Dreams 1.0 (`EGAGRAPH.KDR`) or the CGA release
/// 1.05 (`CGAGRAPH.KDR`, with `cga`) from its executable and `GAMEMAPS.KDR`.
pub fn dreams_map_title(
    exe: &[u8],
    graphics: &[u8],
    gamemaps: &[u8],
    cga: bool,
) -> Result<Image, Error> {
    let image = load_image(exe)?;
    let graph = egagraph::EgaGraph::from_exe(graphics, &image, 4)?;
    let graph = if cga { graph.cga() } else { graph };
    titlemap::title(&image, gamemaps, &graph)
}

/// The load image of a DOS executable, unpacked if LZEXE or PKLITE packed it.
pub fn load_image(exe: &[u8]) -> Result<Vec<u8>, Error> {
    if pklite::is_pklite(exe) {
        pklite::load_image(exe)
    } else {
        lzexe::load_image(exe)
    }
}

/// A DOS executable unpacked with its relocations, if LZEXE or PKLITE packed
/// it, so it runs in place of the packed one; otherwise as it is.
pub fn unpack_exe(exe: &[u8]) -> Result<Vec<u8>, Error> {
    if pklite::is_pklite(exe) {
        pklite::unpack_exe(exe)
    } else {
        lzexe::unpack_exe(exe)
    }
}
