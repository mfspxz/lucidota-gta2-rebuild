//! Headless rendering for receipts: the format layer's Phase 2
//! renderer, consumed unchanged. Two products per district — the
//! 256×256 one-pixel-per-block overview of the whole map, and a
//! full-resolution region around a block position (the player
//! spawn at M1). Hashes are over the RGB buffers; the PNGs are
//! written beside the receipt so anyone can re-hash the files.

use gta2::gmp::Gmp;
use gta2::render::{render_overview, render_region, write_png, StylePixels};
use gta2::sty::Sty;

use crate::sha256::sha256_hex;

pub struct Rendered {
    pub rgb_sha256: String,
    pub png: Vec<u8>,
    pub png_sha256: String,
}

fn finish(rgb: Vec<u8>, width: usize, height: usize) -> Rendered {
    let rgb_sha256 = sha256_hex(&rgb);
    let png = write_png(&rgb, width, height);
    let png_sha256 = sha256_hex(&png);
    Rendered {
        rgb_sha256,
        png,
        png_sha256,
    }
}

pub fn overview(sty_bytes: &[u8], sty: &Sty, gmp: &Gmp) -> Result<Rendered, String> {
    let px = StylePixels::new(sty_bytes, sty).map_err(|e| e.0)?;
    let rgb = render_overview(gmp, &px);
    Ok(finish(rgb, 256, 256))
}

/// Full-resolution w×h-block region centred on block (bx, by),
/// clamped to the map.
pub fn region(
    sty_bytes: &[u8],
    sty: &Sty,
    gmp: &Gmp,
    bx: i32,
    by: i32,
    w: usize,
    h: usize,
) -> Result<Rendered, String> {
    let px = StylePixels::new(sty_bytes, sty).map_err(|e| e.0)?;
    let x0 = (bx - (w as i32) / 2).clamp(0, 256 - w as i32) as usize;
    let y0 = (by - (h as i32) / 2).clamp(0, 256 - h as i32) as usize;
    let rgb = render_region(gmp, &px, x0, y0, w, h);
    Ok(finish(rgb, w * 64, h * 64))
}
