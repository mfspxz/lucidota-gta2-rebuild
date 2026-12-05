//! Pixel-level rendering from the decoded STY + GMP formats.
//!
//! Tile pixels live in the STY `TILE` chunk as 256x256 pages of
//! palette indices, 16 tiles per page in a 4x4 arrangement; a tile's
//! colours come from the physical palette selected by `PALX[tile]`
//! inside the `PPAL` pages (64 palettes of 256 BGRA colours per
//! page, stored entry-major). That layout is DMA's GBH Style Format
//! §3 as implemented by opengta2 (MIT; see PROVENANCE.md) and is
//! cross-validated here by internal consistency (see the corpus
//! test): every face tile id used by any map exists, rendered road
//! blocks form a connected network, and sprite extents stay inside
//! the sprite graphics store.
//!
//! A block face word carries: tile id bits 0..=9, lighting 10..=11,
//! flat 12, flip 13, rotation 14..=15 (the same bit layout the SCR
//! CHANGE_BLOCK payloads mirror). The overview render is one pixel
//! per block (tile average colour — invariant under flip/rotation);
//! the region render is full 64x64-per-block resolution with flip
//! and rotation applied. The rotation direction convention is
//! clockwise per step; without reference captures the absolute
//! orientation is stated, not verified (see PHASE2-RENDER receipt).

use crate::gmp::Gmp;
use crate::sty::Sty;
use crate::{chunk_data, Result};

/// Pixel access over one parsed style's raw chunks.
pub struct StylePixels<'a> {
    tiles: &'a [u8],
    ppal: &'a [u8],
    palx: &'a [u16],
    pub tile_count: usize,
}

impl<'a> StylePixels<'a> {
    pub fn new(sty_data: &'a [u8], sty: &'a Sty) -> Result<StylePixels<'a>> {
        let mut tiles = None;
        let mut ppal = None;
        for chunk in &sty.chunks {
            match chunk.name.as_str() {
                "TILE" => tiles = Some(chunk_data(sty_data, chunk)),
                "PPAL" => ppal = Some(chunk_data(sty_data, chunk)),
                _ => {}
            }
        }
        let tiles = tiles.ok_or_else(|| crate::ParseError("style has no TILE chunk".into()))?;
        let ppal = ppal.ok_or_else(|| crate::ParseError("style has no PPAL chunk".into()))?;
        let palx = sty
            .palette_index
            .as_deref()
            .ok_or_else(|| crate::ParseError("style has no PALX palette index".into()))?;
        Ok(StylePixels {
            tiles,
            ppal,
            palx,
            tile_count: tiles.len() / 4096,
        })
    }

    /// Palette index of pixel (x, y) of a tile (both < 64).
    pub fn tile_index(&self, tile: usize, x: usize, y: usize) -> Option<u8> {
        if tile >= self.tile_count || x >= 64 || y >= 64 {
            return None;
        }
        let page = tile / 16;
        let on_page = tile % 16;
        let px = (on_page % 4) * 64 + x;
        let py = (on_page / 4) * 64 + y;
        self.tiles.get(page * 65536 + py * 256 + px).copied()
    }

    /// RGB colour of pixel (x, y) of a tile through its palette.
    pub fn tile_pixel(&self, tile: usize, x: usize, y: usize) -> Option<(u8, u8, u8)> {
        let idx = self.tile_index(tile, x, y)? as usize;
        let phys = *self.palx.get(tile)? as usize;
        let page = phys / 64;
        let pal_no = phys % 64;
        let off = (page * 16384 + idx * 64 + pal_no) * 4;
        let b = *self.ppal.get(off)?;
        let g = *self.ppal.get(off + 1)?;
        let r = *self.ppal.get(off + 2)?;
        Some((r, g, b))
    }

    /// Average colour of a tile over a 4x4 sample grid.
    pub fn tile_average(&self, tile: usize) -> Option<(u8, u8, u8)> {
        let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
        for sy in 0..4 {
            for sx in 0..4 {
                let (pr, pg, pb) = self.tile_pixel(tile, 8 + sx * 16, 8 + sy * 16)?;
                r += pr as u32;
                g += pg as u32;
                b += pb as u32;
            }
        }
        Some(((r / 16) as u8, (g / 16) as u8, (b / 16) as u8))
    }
}

/// Decode a block face word.
pub fn face_tile(word: u16) -> usize {
    (word & 0x3FF) as usize
}

/// Topmost block face (lid) colour source for one map cell: walk
/// the column from the top down to the first block that has a lid
/// face. All-zero blocks are empty; lid tile 1023 (0x3FF) is the
/// documented "no tile" sentinel for an absent face — over the
/// three district maps it is the only out-of-range tile id that
/// occurs (133/39/82 faces), every real id is < 992.
fn top_lid(gmp: &Gmp, x: usize, y: usize) -> Option<(usize, bool, u16)> {
    let map = gmp.dmap.as_ref()?;
    let col = map.column_at(x, y)?;
    for i in (0..col.blocks.len()).rev() {
        let b = &map.blocks[col.blocks[i] as usize];
        if b.left == 0 && b.right == 0 && b.top == 0 && b.bottom == 0 && b.lid == 0
            && b.arrows == 0 && b.slope_type == 0
        {
            continue; // empty block
        }
        let tile = face_tile(b.lid);
        if tile == 1023 {
            continue; // no lid face on this block
        }
        return Some((tile, b.lid & 0x2000 != 0, (b.lid >> 14) & 3));
    }
    None
}

/// One pixel per block, 256x256 RGB, tile-average colours.
pub fn render_overview(gmp: &Gmp, px: &StylePixels) -> Vec<u8> {
    let mut out = vec![0u8; 256 * 256 * 3];
    for y in 0..256 {
        for x in 0..256 {
            if let Some((tile, _, _)) = top_lid(gmp, x, y) {
                if let Some((r, g, b)) = px.tile_average(tile) {
                    let o = (y * 256 + x) * 3;
                    out[o] = r;
                    out[o + 1] = g;
                    out[o + 2] = b;
                }
            }
        }
    }
    out
}

/// Full-resolution render of a w x h block region whose top-left
/// block is (x0, y0): w*64 by h*64 RGB, flip and rotation applied.
pub fn render_region(gmp: &Gmp, px: &StylePixels, x0: usize, y0: usize, w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * 64 * h * 64 * 3];
    for by in 0..h {
        for bx in 0..w {
            let Some((tile, flip, rot)) = top_lid(gmp, x0 + bx, y0 + by) else {
                continue;
            };
            for py in 0..64 {
                for pxx in 0..64 {
                    // undo flip, then rotation (clockwise steps)
                    let (mut sx, mut sy) = (pxx, py);
                    if flip {
                        sx = 63 - sx;
                    }
                    for _ in 0..rot {
                        let (nx, ny) = (63 - sy, sx);
                        sx = nx;
                        sy = ny;
                    }
                    if let Some((r, g, b)) = px.tile_pixel(tile, sx, sy) {
                        let o = ((by * 64 + py) * (w * 64) + bx * 64 + pxx) * 3;
                        out[o] = r;
                        out[o + 1] = g;
                        out[o + 2] = b;
                    }
                }
            }
        }
    }
    out
}

/// Minimal PNG encoder (zlib with stored DEFLATE blocks) — enough
/// to write renders to disk with std only.
pub fn write_png(rgb: &[u8], width: usize, height: usize) -> Vec<u8> {
    assert_eq!(rgb.len(), width * height * 3);
    // filtered scanlines: filter byte 0 per row
    let mut raw = Vec::with_capacity((width * 3 + 1) * height);
    for y in 0..height {
        raw.push(0u8);
        raw.extend_from_slice(&rgb[y * width * 3..(y + 1) * width * 3]);
    }
    let mut z = Vec::with_capacity(raw.len() + raw.len() / 65535 * 5 + 6);
    z.extend_from_slice(&[0x78, 0x01]);
    let mut chunks = raw.chunks(65535).peekable();
    while let Some(c) = chunks.next() {
        let last = chunks.peek().is_none();
        z.push(if last { 1 } else { 0 });
        z.extend_from_slice(&(c.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
        z.extend_from_slice(c);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut png = Vec::new();
    png.extend_from_slice(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit RGB
    png_chunk(&mut png, b"IHDR", &ihdr);
    png_chunk(&mut png, b"IDAT", &z);
    png_chunk(&mut png, b"IEND", &[]);
    png
}

fn png_chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(data);
    let mut crc_data = Vec::with_capacity(4 + data.len());
    crc_data.extend_from_slice(name);
    crc_data.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_data).to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}
