//! Sprite-fidelity region renderer (M4): the format layer's
//! Phase 2 tile render, extended with everything CHARTER S7
//! names — animated tiles substituted at the render tick, the
//! LGHT light model, map objects, and the VM's live entities
//! composited at their positions, plus the HUD/text layer.
//!
//! Conventions and their evidence (full register in the M4
//! receipt):
//! - Tile flip/rotation transform: the format layer's, unchanged
//!   (rotation clockwise per step, stated not verified there).
//! - Lid lighting level (face-word bits 10-11, GBH Map Format
//!   SS3: 0 = normal, 1-3 increasing darkness): the *levels* are
//!   documented, the darkening curve is not. The factors used
//!   here (1.00 / 0.78 / 0.58 / 0.40) are a stated model, not a
//!   measured curve — INFERENCE, named in the receipt.
//! - LGHT contribution: a light that is ON at the render tick
//!   adds its ARGB colour scaled by intensity/255 and a linear
//!   falloff over its radius to the ground beneath it. The
//!   falloff curve and the blend itself are NOT documented —
//!   stated model, INFERENCE. The on/off state machine is
//!   documented (anim.rs).
//! - Entity rotation: DMA's scripting manual SS2.3 angle table
//!   (0 = S, 90 = E, 180 = N, 270 = W, degrees) — PROVEN as the
//!   script layer's convention, and the live-state rot census
//!   (values in [0, 360), clustered at 45-degree multiples) fits
//!   degrees and no Ang scaling. Car sprites are stored with
//!   the front toward the top of the image (the CARI window
//!   offsets put the front window consistently on the
//!   positive-offset side; which image edge that is stays a
//!   stated assumption — a 180-degree error here flips every
//!   car, and the receipt names the deciding evidence).
//! - Peds are drawn upright with the first ped-area sprite:
//!   which sprite a char's occupation selects is UNKNOWN (no
//!   evidence in the style document, the Phase 3 host account,
//!   or the corpus). Position, count and the ped-remap palette
//!   mechanism are the fidelity claim for peds, not the glyph.

use std::collections::BTreeMap;

use gta2::gmp::Gmp;
use gta2::render::StylePixels;

use crate::anim::{anim_frame_at, light_on_at};
use crate::sprites::{SpriteBank, SpriteImage, SET_CAR_REMAP, SET_PED_REMAP, SPR_PED};
use crate::world::{EntKind, World};

pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}

impl Frame {
    pub fn new(w: usize, h: usize) -> Frame {
        Frame {
            w,
            h,
            rgb: vec![0u8; w * h * 3],
        }
    }
    fn set(&mut self, x: usize, y: usize, r: u8, g: u8, b: u8) {
        if x < self.w && y < self.h {
            let o = (y * self.w + x) * 3;
            self.rgb[o] = r;
            self.rgb[o + 1] = g;
            self.rgb[o + 2] = b;
        }
    }
    fn add(&mut self, x: usize, y: usize, r: i32, g: i32, b: i32) {
        if x < self.w && y < self.h {
            let o = (y * self.w + x) * 3;
            for (i, v) in [r, g, b].iter().enumerate() {
                self.rgb[o + i] = (self.rgb[o + i] as i32 + v).clamp(0, 255) as u8;
            }
        }
    }
    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: (u8, u8, u8)) {
        for yy in y..(y + h).min(self.h) {
            for xx in x..(x + w).min(self.w) {
                self.set(xx, yy, c.0, c.1, c.2);
            }
        }
    }
    /// Composite an RGBA sprite at (dx, dy): alpha 0 keeps the
    /// destination, anything else replaces it (palette sprites
    /// are opaque wherever they are not index 0).
    pub fn blit(&mut self, img: &SpriteImage, dx: i32, dy: i32) {
        for sy in 0..img.h as i32 {
            for sx in 0..img.w as i32 {
                let (tx, ty) = (dx + sx, dy + sy);
                if tx < 0 || ty < 0 || tx >= self.w as i32 || ty >= self.h as i32 {
                    continue;
                }
                let o = (sy as usize * img.w + sx as usize) * 4;
                if img.rgba[o + 3] == 0 {
                    continue;
                }
                self.set(
                    tx as usize,
                    ty as usize,
                    img.rgba[o],
                    img.rgba[o + 1],
                    img.rgba[o + 2],
                );
            }
        }
    }
}

/// Lid lighting-level darkening factors: stated model (see the
/// module docs — levels documented, curve not).
pub const LID_SHADE: [f32; 4] = [1.0, 0.78, 0.58, 0.40];

/// The topmost lid word of a map cell (the format layer's
/// top_lid walk, returning the whole word so the lighting level
/// survives).
fn top_lid_word(gmp: &Gmp, x: usize, y: usize) -> Option<u16> {
    let map = gmp.dmap.as_ref()?;
    let col = map.column_at(x, y)?;
    for i in (0..col.blocks.len()).rev() {
        let b = &map.blocks[col.blocks[i] as usize];
        if b.left == 0 && b.right == 0 && b.top == 0 && b.bottom == 0 && b.lid == 0
            && b.arrows == 0 && b.slope_type == 0
        {
            continue;
        }
        if (b.lid & 0x3FF) == 1023 {
            continue;
        }
        return Some(b.lid);
    }
    None
}

pub struct RegionOpts {
    pub tick: u64,
    pub anim: bool,
    pub lights: bool,
    pub shade: bool,
    pub entities: bool,
}

/// Render a w x h block region whose top-left block is
/// (x0, y0), at animation/light phase `opts.tick`, with the
/// live world composited when `opts.entities` and a world are
/// given. Returns the frame and a census of what was drawn.
pub fn render_region_m4(
    bank: &SpriteBank,
    px: &StylePixels,
    gmp: &Gmp,
    world: Option<&World>,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    opts: &RegionOpts,
) -> (Frame, BTreeMap<String, usize>) {
    let mut census: BTreeMap<String, usize> = BTreeMap::new();
    let mut frame = Frame::new(w * 64, h * 64);
    let anims: BTreeMap<u16, &gta2::gmp::TileAnimation> =
        gmp.animations.iter().map(|a| (a.base, a)).collect();

    // -- base tiles, with animation substitution + lid shading --
    for by in 0..h {
        for bx in 0..w {
            let Some(word) = top_lid_word(gmp, x0 + bx, y0 + by) else {
                continue;
            };
            let mut tile = (word & 0x3FF) as usize;
            let flip = word & 0x2000 != 0;
            let rot = (word >> 14) & 3;
            let level = ((word >> 10) & 3) as usize;
            if opts.anim {
                if let Some(anim) = anims.get(&(tile as u16)) {
                    let (t, _, _) = anim_frame_at(anim, opts.tick);
                    tile = t as usize;
                    *census.entry("anim_cells".into()).or_default() += 1;
                }
            }
            let shade = if opts.shade { LID_SHADE[level] } else { 1.0 };
            for py in 0..64 {
                for pxx in 0..64 {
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
                        frame.set(
                            bx * 64 + pxx,
                            by * 64 + py,
                            (r as f32 * shade) as u8,
                            (g as f32 * shade) as u8,
                            (b as f32 * shade) as u8,
                        );
                    }
                }
            }
        }
    }

    // -- LGHT illumination over the ground (stated blend model) --
    if opts.lights {
        for (i, light) in gmp.lights.iter().enumerate() {
            if !light_on_at(light, i, opts.tick) {
                continue;
            }
            let cx = light.x as f32 / 128.0;
            let cy = light.y as f32 / 128.0;
            let radius_blocks = light.radius as f32 / 128.0;
            if radius_blocks <= 0.0 {
                continue;
            }
            let (r, g, b) = (
                ((light.argb >> 16) & 0xFF) as i32,
                ((light.argb >> 8) & 0xFF) as i32,
                (light.argb & 0xFF) as i32,
            );
            if r == 0 && g == 0 && b == 0 {
                continue;
            }
            let inten = light.intensity as f32 / 255.0;
            let rad_px = radius_blocks * 64.0;
            let cx_px = cx * 64.0 - (x0 as f32) * 64.0;
            let cy_px = cy * 64.0 - (y0 as f32) * 64.0;
            let x_lo = (cx_px - rad_px).max(0.0) as i32;
            let x_hi = (cx_px + rad_px).min(frame.w as f32) as i32;
            let y_lo = (cy_px - rad_px).max(0.0) as i32;
            let y_hi = (cy_px + rad_px).min(frame.h as f32) as i32;
            let mut touched = false;
            for yy in y_lo..y_hi {
                for xx in x_lo..x_hi {
                    let dx = xx as f32 + 0.5 - cx_px;
                    let dy = yy as f32 + 0.5 - cy_px;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist >= rad_px {
                        continue;
                    }
                    let f = inten * (1.0 - dist / rad_px);
                    frame.add(
                        xx as usize,
                        yy as usize,
                        (r as f32 * f) as i32,
                        (g as f32 * f) as i32,
                        (b as f32 * f) as i32,
                    );
                    touched = true;
                }
            }
            if touched {
                *census.entry("lights_applied".into()).or_default() += 1;
            }
        }
    }

    // -- map objects (GMP MOBJ; only ste has any) --
    for obj in &gmp.objects {
        let bx = obj.x as i32 / 128;
        let by = obj.y as i32 / 128;
        if bx < x0 as i32 || bx >= (x0 + w) as i32 || by < y0 as i32 || by >= (y0 + h) as i32 {
            continue;
        }
        let Some(img) = bank.object_sprite(obj.object_type) else {
            continue;
        };
        let dx = (obj.x as i32 * 64) / 128 - (x0 as i32) * 64 - img.w as i32 / 2;
        let dy = (obj.y as i32 * 64) / 128 - (y0 as i32) * 64 - img.h as i32 / 2;
        frame.blit(&img, dx, dy);
        *census.entry("mobj_drawn".into()).or_default() += 1;
    }

    // -- live entities, ground order: z, then y, then slot --
    if opts.entities {
        if let Some(world) = world {
            let mut ents: Vec<(&u16, &crate::world::Entity)> =
                world.entities.iter().collect();
            ents.sort_by_key(|(slot, e)| {
                let (_, _, z) = e.block();
                let zsort = if z >= 255 { 2 } else { z };
                (zsort, e.y, **slot)
            });
            for (_, e) in ents {
                let (bx, by, _) = e.block();
                if bx < x0 as i32 || bx >= (x0 + w) as i32 || by < y0 as i32
                    || by >= (y0 + h) as i32
                {
                    continue;
                }
                let cx = ((e.x * 64) / 16384) - (x0 as i32) * 64;
                let cy = ((e.y * 64) / 16384) - (y0 as i32) * 64;
                match e.kind {
                    EntKind::Car => {
                        match bank.car_index_of_model(e.model) {
                            Some(cari) => {
                                let start = bank.car_sprite_start[cari];
                                let vpal = bank.remap_palette(SET_CAR_REMAP, start, e.remap);
                                if let Some(img) = bank.car_sprite(cari, vpal) {
                                    let rot = rotate_sprite(&img, car_rotation_cw(e.rot));
                                    frame.blit(
                                        &rot,
                                        cx - rot.w as i32 / 2,
                                        cy - rot.h as i32 / 2,
                                    );
                                    *census.entry("cars_drawn".into()).or_default() += 1;
                                }
                            }
                            None => {
                                // Out-of-CARI car model: fall back
                                // to the code-object area by range
                                // fit, else a marker.
                                if let Some(img) = bank.code_object_sprite(e.model) {
                                    let rot = rotate_sprite(&img, car_rotation_cw(e.rot));
                                    frame.blit(
                                        &rot,
                                        cx - rot.w as i32 / 2,
                                        cy - rot.h as i32 / 2,
                                    );
                                    *census
                                        .entry("cars_drawn_codeobj_fallback".into())
                                        .or_default() += 1;
                                } else {
                                    draw_marker(&mut frame, cx, cy);
                                    *census.entry("cars_unmapped".into()).or_default() += 1;
                                }
                            }
                        }
                    }
                    EntKind::Char => {
                        // Occupation -> sprite identity is
                        // UNKNOWN (module docs): first ped sprite,
                        // ped-remap palette mechanism applied.
                        let n = bank.sprite_bases[SPR_PED];
                        let vpal = bank.remap_palette(SET_PED_REMAP, n, e.remap);
                        if let Some(img) = bank.sprite_rgba(n, vpal) {
                            frame.blit(&img, cx - img.w as i32 / 2, cy - img.h as i32 / 2);
                            *census.entry("chars_drawn".into()).or_default() += 1;
                        }
                    }
                    EntKind::Object => {
                        if let Some(img) = bank.code_object_sprite(e.model) {
                            frame.blit(&img, cx - img.w as i32 / 2, cy - img.h as i32 / 2);
                            *census.entry("objects_drawn".into()).or_default() += 1;
                        } else {
                            draw_marker(&mut frame, cx, cy);
                            *census.entry("objects_unmapped".into()).or_default() += 1;
                        }
                    }
                }
            }
        }
    }
    (frame, census)
}

/// Screen-space clockwise rotation, in degrees, that turns a
/// front-up car sprite to the DMA angle `rot_deg` (0 = S,
/// 90 = E, 180 = N, 270 = W). Front-up + heading south (0) is a
/// half turn; heading north (180) is identity.
pub fn car_rotation_cw(rot_deg: u16) -> i32 {
    (180 - rot_deg as i32).rem_euclid(360)
}

/// Rotate an RGBA sprite by a clockwise angle in degrees
/// (screen space, y down). Exact integer paths for multiples of
/// 90 degrees; nearest-neighbour resampling otherwise.
pub fn rotate_sprite(img: &SpriteImage, cw_deg: i32) -> SpriteImage {
    let deg = cw_deg.rem_euclid(360);
    if deg == 0 {
        return SpriteImage {
            w: img.w,
            h: img.h,
            rgba: img.rgba.clone(),
        };
    }
    if deg % 90 == 0 {
        let mut cur = SpriteImage {
            w: img.w,
            h: img.h,
            rgba: img.rgba.clone(),
        };
        for _ in 0..(deg / 90) {
            let mut out = vec![0u8; cur.w * cur.h * 4];
            for y in 0..cur.h {
                for x in 0..cur.w {
                    // 90 deg clockwise: (x, y) -> (h-1-y, x)
                    let o = (y * cur.w + x) * 4;
                    let no = (x * cur.h + (cur.h - 1 - y)) * 4;
                    out[no..no + 4].copy_from_slice(&cur.rgba[o..o + 4]);
                }
            }
            cur = SpriteImage {
                w: cur.h,
                h: cur.w,
                rgba: out,
            };
        }
        return cur;
    }
    let rad = (deg as f64).to_radians();
    let (sin, cos) = rad.sin_cos();
    let nw = ((img.w as f64 * cos.abs()) + (img.h as f64 * sin.abs())).ceil() as usize;
    let nh = ((img.w as f64 * sin.abs()) + (img.h as f64 * cos.abs())).ceil() as usize;
    let mut out = vec![0u8; nw * nh * 4];
    let (scx, scy) = (img.w as f64 / 2.0, img.h as f64 / 2.0);
    let (dcx, dcy) = (nw as f64 / 2.0, nh as f64 / 2.0);
    for dy in 0..nh {
        for dx in 0..nw {
            // Inverse map: rotate the destination offset by -deg.
            let ox = dx as f64 + 0.5 - dcx;
            let oy = dy as f64 + 0.5 - dcy;
            let sx = ox * cos + oy * sin + scx;
            let sy = -ox * sin + oy * cos + scy;
            let (ix, iy) = (sx.floor() as i32, sy.floor() as i32);
            if ix < 0 || iy < 0 || ix >= img.w as i32 || iy >= img.h as i32 {
                continue;
            }
            let so = (iy as usize * img.w + ix as usize) * 4;
            let doff = (dy * nw + dx) * 4;
            out[doff..doff + 4].copy_from_slice(&img.rgba[so..so + 4]);
        }
    }
    SpriteImage {
        w: nw,
        h: nh,
        rgba: out,
    }
}

/// Magenta outline marker for an entity whose sprite the
/// evidence does not identify. Deliberately visible: an
/// unmapped entity must never silently vanish or be faked.
fn draw_marker(frame: &mut Frame, cx: i32, cy: i32) {
    let half = 12;
    for t in -half..=half {
        for (x, y) in [
            (cx + t, cy - half),
            (cx + t, cy + half),
            (cx - half, cy + t),
            (cx + half, cy + t),
        ] {
            if x >= 0 && y >= 0 {
                frame.set(x as usize, y as usize, 255, 0, 255);
            }
        }
    }
}

// ----------------------------------------------------------------
// HUD / text layer
// ----------------------------------------------------------------

/// Draw text with font `font` glyphs at (x, y); returns the
/// pen's final x. Glyphs composite by their alpha (index 0 is
/// transparent); chars with no glyph advance a blank.
pub fn draw_text(frame: &mut Frame, bank: &SpriteBank, font: usize, x: i32, y: i32, text: &str) -> i32 {
    let mut pen = x;
    for ch in text.chars() {
        match bank.glyph(font, ch) {
            Some(g) => {
                frame.blit(&g, pen, y);
                pen += g.w as i32 + 2;
            }
            None => pen += 8,
        }
    }
    pen
}

/// Word-wrap text to a pixel width (font metrics via the bank).
pub fn wrap_text(bank: &SpriteBank, font: usize, text: &str, max_width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let trial = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if bank.text_width(font, &trial) > max_width && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        } else {
            cur = trial;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

pub struct HudData {
    pub score: i32,
    pub multiplier: i32,
    /// (gang name, respect) in key order.
    pub respect: Vec<(String, i32)>,
    pub zone_name: Option<String>,
    /// Brief display text, already resolved through the GXT and
    /// cleaned (leading control char and '#' highlight markers
    /// removed — see the M4 receipt).
    pub brief: Option<String>,
}

/// Draw the HUD over a camera frame: score and multiplier at
/// the top left, gang respect under them, zone name and brief
/// text on a dark strip at the bottom. Element *content* is
/// live engine state; element *placement* is a presentation
/// choice (the original's HUD layout is not in the format
/// evidence).
pub fn draw_hud(frame: &mut Frame, bank: &SpriteBank, hud: &HudData) {
    let font = 0;
    draw_text(frame, bank, font, 12, 10, &hud.score.to_string());
    let mult = format!("X{}", hud.multiplier);
    draw_text(frame, bank, font, 12, 40, &mult);
    let mut y = 72;
    for (name, value) in &hud.respect {
        let line = format!("{} {:+}", name.to_uppercase(), value);
        draw_text(frame, bank, font, 12, y, &line);
        y += 26;
    }
    // Bottom strip: zone name + brief.
    let brief_lines = hud
        .brief
        .as_deref()
        .map(|b| wrap_text(bank, font, b, frame.w - 24))
        .unwrap_or_default();
    let line_h = 26usize;
    let strip_h = 12 + line_h * (brief_lines.len() + usize::from(hud.zone_name.is_some()));
    let strip_y = frame.h - strip_h;
    frame.fill_rect(0, strip_y, frame.w, strip_h, (12, 12, 16));
    let mut ty = strip_y as i32 + 6;
    if let Some(zone) = &hud.zone_name {
        let label = zone.to_uppercase();
        let wpx = bank.text_width(font, &label) as i32;
        draw_text(frame, bank, font, (frame.w as i32 - wpx) / 2, ty, &label);
        ty += line_h as i32;
    }
    for line in &brief_lines {
        draw_text(frame, bank, font, 12, ty, line);
        ty += line_h as i32;
    }
}
