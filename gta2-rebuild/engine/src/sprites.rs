//! Sprite access over the STY sprite store (M4).
//!
//! Everything here is DMA's GBH Style Format (gtamp.com revision
//! of DMA's document) as measured against the shipped corpus:
//!
//! - Sprites live in 256-pixel-wide page space inside SPRG: pixel
//!   (x, y) of sprite n is at `SPRG[ptr + y*256 + x]`. Measured on
//!   all 2,089 sprite entries of the shipped style: zero overlaps,
//!   zero out-of-bounds, byte coverage exactly sum(w*h) =
//!   1,779,223. (Tight packing at stride w is DISPROVEN by the
//!   same measurement: 1,037,310 collisions.)
//! - A sprite's default palette is the *virtual* palette
//!   `sprite_base_palette + sprite_number`, where the sprite
//!   palette area starts after the tile palettes (PALB counts are
//!   per-set counts; virtual bases are their cumulative sums).
//!   Proven visually in Phase 2's method: font sprites decoded
//!   through PALX[992 + n] produce the orange GTA2 font.
//! - Palette index 0 is always transparent (style doc SS2).
//! - Car sprites are assigned sequentially at load in CARI order
//!   (style doc SS10): a car's `sprite` field is the number of
//!   sprites it uses; 0 means it shares the preceding car's
//!   graphic. Measured: the fields sum to exactly the SPRB car
//!   count, 77.
//! - Car `remap[]` entries are virtual palette numbers relative
//!   to the car-remap area start; ped remaps likewise over the
//!   ped-remap area.
//! - Font glyphs: sprite number = (char code - first char) +
//!   font sprite base + font base. First char measured = 33
//!   ('!') on font 0 of the shipped style (contact-sheet fit at
//!   offsets 0/1/16/24/32/57 = !,",1,9,A,Z). Space (32) has no
//!   glyph.
//! - Deltas (SS11): per-sprite streams of {u16 offset, u8 size,
//!   size bytes} in DELS; DELX gives each sprite's delta sizes
//!   in order and the DELS cursor advances by the sum of all
//!   preceding delta sizes in DELX order (measured: the sizes
//!   sum to exactly the DELS length, 202,947). The record
//!   offsets are RELATIVE in 256-wide page space: a cursor
//!   starts at 0, each record advances it by `offset`, writes
//!   `size` bytes, and advances it by `size`. Measured on all
//!   819 non-empty delta sets of the shipped style: exact
//!   stream consumption 819/819 and every write inside the
//!   sprite's rectangle under this addressing (absolute-tight
//!   fits 258/819, absolute-page 10/819, relative-tight 90/819
//!   — all DISPROVEN). Which delta set a damage state selects
//!   is NOT documented: the mechanism is implemented, the
//!   selection stays UNKNOWN (see the M4 receipt).

use gta2::sty::Sty;
use gta2::{chunk_data, Chunk};

/// One decoded sprite: RGBA, row-major, index-0 pixels alpha 0.
pub struct SpriteImage {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

/// Palette set order in PALB / virtual-palette space (style SS3).
pub const SET_TILE: usize = 0;
pub const SET_SPRITE: usize = 1;
pub const SET_CAR_REMAP: usize = 2;
pub const SET_PED_REMAP: usize = 3;
pub const SET_CODE_OBJ_REMAP: usize = 4;
pub const SET_MAP_OBJ_REMAP: usize = 5;
pub const SET_USER_REMAP: usize = 6;
pub const SET_FONT_REMAP: usize = 7;

/// Sprite type order in SPRB (style SS5).
pub const SPR_CAR: usize = 0;
pub const SPR_PED: usize = 1;
pub const SPR_CODE_OBJ: usize = 2;
pub const SPR_MAP_OBJ: usize = 3;
pub const SPR_USER: usize = 4;
pub const SPR_FONT: usize = 5;

pub struct SpriteBank<'a> {
    sprg: &'a [u8],
    ppal: &'a [u8],
    palx: &'a [u16],
    dels: &'a [u8],
    sty: &'a Sty,
    /// Cumulative virtual-palette base per set (8).
    pub palette_bases: [usize; 8],
    /// Per-set palette counts (PALB as stored).
    pub palette_counts: [u16; 8],
    /// Cumulative sprite base per type (6).
    pub sprite_bases: [usize; 6],
    /// Per-type sprite counts (SPRB as stored).
    pub sprite_counts: [u16; 6],
    /// Absolute first sprite number per CARI entry, in CARI order;
    /// an entry with sprite count 0 repeats its predecessor's.
    pub car_sprite_start: Vec<usize>,
    /// Absolute first sprite number per OBJI entry, in file order.
    pub object_sprite_start: Vec<usize>,
    /// Absolute first sprite number per font, in FONB order.
    pub font_sprite_start: Vec<usize>,
}

fn chunk_bytes<'a>(sty_bytes: &'a [u8], sty: &Sty, name: &str) -> Option<&'a [u8]> {
    let chunk: &Chunk = sty.chunks.iter().find(|c| c.name == name)?;
    Some(chunk_data(sty_bytes, chunk))
}

impl<'a> SpriteBank<'a> {
    pub fn new(sty_bytes: &'a [u8], sty: &'a Sty) -> Result<SpriteBank<'a>, String> {
        let sprg = chunk_bytes(sty_bytes, sty, "SPRG").ok_or("no SPRG chunk")?;
        let ppal = chunk_bytes(sty_bytes, sty, "PPAL").ok_or("no PPAL chunk")?;
        let dels = chunk_bytes(sty_bytes, sty, "DELS").unwrap_or(&[]);
        let palx = sty
            .palette_index
            .as_deref()
            .ok_or("no PALX palette index")?;
        let palette_counts = sty.palette_base.ok_or("no PALB")?;
        let sprite_counts = sty.sprite_base_counts.ok_or("no SPRB")?;
        let mut palette_bases = [0usize; 8];
        let mut acc = 0usize;
        for i in 0..8 {
            palette_bases[i] = acc;
            acc += palette_counts[i] as usize;
        }
        let mut sprite_bases = [0usize; 6];
        let mut acc = 0usize;
        for i in 0..6 {
            sprite_bases[i] = acc;
            acc += sprite_counts[i] as usize;
        }
        // Sequential car assignment (style SS10 note): walk CARI in
        // order, consuming `sprite` sprites per car; a car with 0
        // shares the preceding car's start.
        let mut car_sprite_start = Vec::with_capacity(sty.cars.len());
        let mut cursor = sprite_bases[SPR_CAR];
        let mut prev = cursor;
        for car in &sty.cars {
            if car.sprite == 0 {
                car_sprite_start.push(prev);
            } else {
                car_sprite_start.push(cursor);
                prev = cursor;
                cursor += car.sprite as usize;
            }
        }
        // Map objects: cumulative over OBJI in file order.
        let mut object_sprite_start = Vec::with_capacity(sty.objects.len());
        let mut cursor = sprite_bases[SPR_MAP_OBJ];
        for (_, count) in &sty.objects {
            object_sprite_start.push(cursor);
            cursor += *count as usize;
        }
        // Fonts: cumulative over FONB counts.
        let mut font_sprite_start = Vec::with_capacity(sty.font_char_counts.len());
        let mut cursor = sprite_bases[SPR_FONT];
        for count in &sty.font_char_counts {
            font_sprite_start.push(cursor);
            cursor += *count as usize;
        }
        Ok(SpriteBank {
            sprg,
            ppal,
            palx,
            dels,
            sty,
            palette_bases,
            palette_counts,
            sprite_bases,
            sprite_counts,
            car_sprite_start,
            object_sprite_start,
            font_sprite_start,
        })
    }

    /// RGBA of one palette entry: virtual palette -> PALX ->
    /// physical (page, row) -> PPAL, BGRA storage. Index 0 is
    /// transparent regardless of the stored bytes.
    pub fn palette_rgba(&self, virtual_palette: usize, index: u8) -> [u8; 4] {
        if index == 0 {
            return [0, 0, 0, 0];
        }
        let Some(&phys) = self.palx.get(virtual_palette) else {
            return [255, 0, 255, 255];
        };
        let phys = phys as usize;
        let page = phys / 64;
        let pal_no = phys % 64;
        let off = (page * 16384 + index as usize * 64 + pal_no) * 4;
        match (
            self.ppal.get(off),
            self.ppal.get(off + 1),
            self.ppal.get(off + 2),
        ) {
            (Some(&b), Some(&g), Some(&r)) => [r, g, b, 255],
            _ => [255, 0, 255, 255],
        }
    }

    /// Palette indices of sprite `n`, page-space rows (w per row).
    pub fn sprite_indices(&self, n: usize) -> Option<Vec<u8>> {
        let e = self.sty.sprite_entries.get(n)?;
        let mut out = Vec::with_capacity(e.w as usize * e.h as usize);
        for y in 0..e.h as usize {
            let row = e.ptr as usize + y * 256;
            out.extend_from_slice(self.sprg.get(row..row + e.w as usize)?);
        }
        Some(out)
    }

    /// Decode sprite `n` through a virtual palette.
    pub fn sprite_rgba(&self, n: usize, virtual_palette: usize) -> Option<SpriteImage> {
        let e = self.sty.sprite_entries.get(n)?;
        let idx = self.sprite_indices(n)?;
        let mut rgba = Vec::with_capacity(idx.len() * 4);
        for &i in &idx {
            rgba.extend_from_slice(&self.palette_rgba(virtual_palette, i));
        }
        Some(SpriteImage {
            w: e.w as usize,
            h: e.h as usize,
            rgba,
        })
    }

    /// The default virtual palette for a sprite: sprite palette
    /// area base + sprite number (style SS2).
    pub fn default_palette(&self, sprite_number: usize) -> usize {
        self.palette_bases[SET_SPRITE] + sprite_number
    }

    /// CARI index of the car with this model number, if any.
    pub fn car_index_of_model(&self, model: i32) -> Option<usize> {
        self.sty.cars.iter().position(|c| c.model as i32 == model)
    }

    /// Decode a car's sprite through an already-resolved virtual
    /// palette (see `car_palette`).
    pub fn car_sprite(&self, cari_index: usize, vpal: usize) -> Option<SpriteImage> {
        let start = *self.car_sprite_start.get(cari_index)?;
        self.sprite_rgba(start, vpal)
    }

    /// Resolve a car's palette from an entity remap word.
    ///
    /// Measured (M4 census): the script remap word is NOT an
    /// index into the car's CARI remap list — 8 of the 23 live
    /// cars carry remap words (25, 28, 29) beyond their car's
    /// list length (max 20). Read as a direct remap-area number,
    /// every live remap word lands inside its area (car area =
    /// 37 palettes, words 0..=29; ped area = 53, words 0..=25),
    /// and -1 (no remap) also occurs. So: remap < 0 or >= the
    /// area count -> the sprite's default palette; otherwise
    /// area base + remap. The CARI lists then read as the set of
    /// remap numbers a car may take (the game picks from them
    /// for gang/random cars). This is an inference from the
    /// numeric fit, labelled as such in the M4 receipt.
    pub fn remap_palette(&self, set: usize, sprite_number: usize, remap: i32) -> usize {
        if remap >= 0 && (remap as usize) < self.palette_counts[set] as usize {
            self.palette_bases[set] + remap as usize
        } else {
            self.default_palette(sprite_number)
        }
    }

    /// Decode a code-object sprite: script objects address the
    /// code-object sprite area directly by model number (every
    /// live object model, 25..=294, is < the area's 552 sprites —
    /// a range fit, labelled inference in the M4 receipt).
    pub fn code_object_sprite(&self, model: i32) -> Option<SpriteImage> {
        if model < 0 || model as usize >= self.sprite_counts[SPR_CODE_OBJ] as usize {
            return None;
        }
        let n = self.sprite_bases[SPR_CODE_OBJ] + model as usize;
        self.sprite_rgba(n, self.default_palette(n))
    }

    /// Decode the map-object sprite for an OBJI model number
    /// (first sprite of the model's run; view selection by
    /// rotation is not documented — the corpus's objects are all
    /// rotation 0, and view 0 is the stated choice).
    pub fn object_sprite(&self, model: u8) -> Option<SpriteImage> {
        let i = self.sty.objects.iter().position(|(m, _)| *m == model)?;
        let start = *self.object_sprite_start.get(i)?;
        self.sprite_rgba(start, self.default_palette(start))
    }

    /// First character code of the font character set, measured
    /// on the shipped style (font 0 contact sheet: offsets
    /// 0/1/16/24/32/57 = !,",1,9,A,Z).
    pub const FONT_FIRST_CHAR: u32 = 33;

    /// Decode one glyph of font `font` for char `ch`. Space and
    /// chars outside the font's measured set return None (the
    /// caller advances a blank).
    pub fn glyph(&self, font: usize, ch: char) -> Option<SpriteImage> {
        let code = ch as u32;
        if code < Self::FONT_FIRST_CHAR {
            return None;
        }
        let offset = (code - Self::FONT_FIRST_CHAR) as usize;
        let count = *self.sty.font_char_counts.get(font)? as usize;
        if offset >= count {
            return None;
        }
        let start = *self.font_sprite_start.get(font)?;
        let n = start + offset;
        self.sprite_rgba(n, self.default_palette(n))
    }

    /// Pixel width of a text line in font `font` (glyph widths +
    /// 2px tracking; space = 8px). The tracking/space widths are
    /// presentation choices — the original's text metrics are not
    /// in the format evidence.
    pub fn text_width(&self, font: usize, text: &str) -> usize {
        let mut w = 0usize;
        for ch in text.chars() {
            match self.glyph(font, ch) {
                Some(g) => w += g.w + 2,
                None => w += 8,
            }
        }
        w.saturating_sub(2)
    }

    /// Apply delta set `set` of sprite `which` to a decoded
    /// image, in place. Returns the number of pixels changed, or
    /// None if the delta addressing runs out of bounds (which
    /// would disprove the DELS cursor layout above).
    pub fn apply_delta(&self, img: &mut SpriteImage, which: u16, set: usize) -> Option<usize> {
        // DELS cursor: sum of every delta size of every DELX entry
        // before this (entry, set), in DELX order.
        let mut cursor = 0usize;
        let mut target: Option<(usize, u16)> = None;
        for entry in &self.sty.delta_index {
            for (i, &size) in entry.delta_sizes.iter().enumerate() {
                if entry.which_sprite == which && i == set {
                    target = Some((cursor, size));
                }
                cursor += size as usize;
            }
        }
        let (start, size) = target?;
        let data = self.dels.get(start..start + size as usize)?;
        let entry = self.sty.sprite_entries.get(which as usize)?;
        let mut pos = 0usize;
        let mut changed = 0usize;
        // Relative offsets in 256-wide page space (see the
        // module docs for the exhaustive fit).
        let mut cursor = 0usize;
        while pos + 3 <= data.len() {
            let offset = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
            let len = data[pos + 2] as usize;
            pos += 3;
            let bytes = data.get(pos..pos + len)?;
            pos += len;
            cursor += offset;
            for &b in bytes {
                let (x, y) = (cursor % 256, cursor / 256);
                if x >= img.w || y >= img.h || x >= entry.w as usize {
                    return None;
                }
                let o = (y * img.w + x) * 4;
                // Delta bytes are palette indices in the sprite's
                // own (default) palette space; the caller decodes
                // with the default palette when applying deltas.
                let c = self.palette_rgba(self.default_palette(which as usize), b);
                if img.rgba[o..o + 4] != c {
                    img.rgba[o..o + 4].copy_from_slice(&c);
                    changed += 1;
                }
                cursor += 1;
            }
        }
        Some(changed)
    }
}
