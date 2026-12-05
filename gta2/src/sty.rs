//! STY (GBST) style file parser.
//!
//! Source of knowledge: DMA Design, "GBH Style Format" v4.6 (16 Nov 1999),
//! rev. 4.7 notes (gtamp.com) — header `GBST` + u16 version (700 in the
//! released files), then chunks. Chunk payloads decoded per the spec's
//! structures: palette_index (§3), palette_base (§3), sprite_entry (§5),
//! sprite_base (§5), delta_entry (§6), font_base (§7), car_info (§8),
//! object_info (§9), recycling list (§10), SPEC surface lists (rev. 4.7).

use crate::{chunk_data, err, walk_chunks, Chunk, Reader, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpriteEntry {
    pub ptr: u32,
    pub w: u8,
    pub h: u8,
    pub pad: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaEntry {
    pub which_sprite: u16,
    pub delta_sizes: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarInfo {
    pub model: u8,
    pub sprite: u8,
    pub w: u8,
    pub h: u8,
    pub passengers: u8,
    pub wreck: u8,
    pub rating: u8,
    pub front_wheel_offset: i8,
    pub rear_wheel_offset: i8,
    pub front_window_offset: i8,
    pub rear_window_offset: i8,
    pub info_flags: u8,
    pub info_flags_2: u8,
    pub remaps: Vec<u8>,
    pub doors: Vec<(i8, i8)>,
}

#[derive(Debug, Clone, Default)]
pub struct StyCoverage {
    /// Bytes accounted for by the chunk walk (== file size on success).
    pub chunk_bytes: usize,
    /// Chunk names this parser has no typed decoder for, with sizes.
    /// Enumerated, never silently skipped.
    pub undecoded_chunks: Vec<(String, usize)>,
    /// Typed chunks whose internal walk did not consume the chunk
    /// exactly: (chunk name, declared size, bytes consumed).
    pub chunk_discrepancies: Vec<(String, usize, usize)>,
}

#[derive(Debug, Clone)]
pub struct Sty {
    pub version: u16,
    pub chunks: Vec<Chunk>,
    pub palette_index: Option<Vec<u16>>,
    pub physical_palette_pages: Option<usize>,
    pub palette_base: Option<[u16; 8]>,
    pub tile_count: Option<usize>,
    pub sprite_graphics_bytes: Option<usize>,
    pub sprite_entries: Vec<SpriteEntry>,
    pub sprite_base_counts: Option<[u16; 6]>,
    pub delta_store_bytes: Option<usize>,
    pub delta_index: Vec<DeltaEntry>,
    pub font_char_counts: Vec<u16>,
    pub cars: Vec<CarInfo>,
    pub objects: Vec<(u8, u8)>,
    pub recycling: Vec<u8>,
    pub spec_lists: Vec<Vec<u16>>,
    pub coverage: StyCoverage,
}

pub fn parse(data: &[u8]) -> Result<Sty> {
    if data.len() < 6 || &data[0..4] != b"GBST" {
        return err("not a GBST style file");
    }
    let version = u16::from_le_bytes([data[4], data[5]]);
    let chunks = walk_chunks(data, 6)?;
    let mut sty = Sty {
        version,
        chunks: chunks.clone(),
        palette_index: None,
        physical_palette_pages: None,
        palette_base: None,
        tile_count: None,
        sprite_graphics_bytes: None,
        sprite_entries: Vec::new(),
        sprite_base_counts: None,
        delta_store_bytes: None,
        delta_index: Vec::new(),
        font_char_counts: Vec::new(),
        cars: Vec::new(),
        objects: Vec::new(),
        recycling: Vec::new(),
        spec_lists: Vec::new(),
        coverage: StyCoverage {
            chunk_bytes: data.len(),
            ..Default::default()
        },
    };
    for chunk in &chunks {
        let payload = chunk_data(data, chunk);
        match chunk.name.as_str() {
            "PALX" => {
                if payload.len() % 2 != 0 {
                    sty.coverage.chunk_discrepancies.push((
                        "PALX".into(),
                        payload.len(),
                        payload.len() - 1,
                    ));
                }
                let mut r = Reader::new(payload);
                let mut idx = Vec::with_capacity(payload.len() / 2);
                while r.remaining() >= 2 {
                    idx.push(r.u16()?);
                }
                sty.palette_index = Some(idx);
            }
            "PPAL" => {
                if payload.len() % 65536 != 0 {
                    sty.coverage.chunk_discrepancies.push((
                        "PPAL".into(),
                        payload.len(),
                        payload.len(),
                    ));
                }
                sty.physical_palette_pages = Some(payload.len() / 65536);
            }
            "PALB" => {
                if payload.len() != 16 {
                    return err(format!("PALB is {} bytes, spec says 16", payload.len()));
                }
                let mut r = Reader::new(payload);
                let mut base = [0u16; 8];
                for b in base.iter_mut() {
                    *b = r.u16()?;
                }
                sty.palette_base = Some(base);
            }
            "TILE" => {
                if payload.len() % 4096 != 0 {
                    sty.coverage.chunk_discrepancies.push((
                        "TILE".into(),
                        payload.len(),
                        payload.len(),
                    ));
                }
                sty.tile_count = Some(payload.len() / 4096);
            }
            "SPRG" => sty.sprite_graphics_bytes = Some(payload.len()),
            "SPRX" => {
                if payload.len() % 8 != 0 {
                    return err(format!(
                        "SPRX is {} bytes, not a multiple of the 8-byte sprite_entry",
                        payload.len()
                    ));
                }
                let mut r = Reader::new(payload);
                while r.remaining() > 0 {
                    sty.sprite_entries.push(SpriteEntry {
                        ptr: r.u32()?,
                        w: r.u8()?,
                        h: r.u8()?,
                        pad: r.u16()?,
                    });
                }
            }
            "SPRB" => {
                if payload.len() != 12 {
                    return err(format!("SPRB is {} bytes, spec says 12", payload.len()));
                }
                let mut r = Reader::new(payload);
                let mut counts = [0u16; 6];
                for c in counts.iter_mut() {
                    *c = r.u16()?;
                }
                sty.sprite_base_counts = Some(counts);
            }
            "DELS" => sty.delta_store_bytes = Some(payload.len()),
            "DELX" => {
                let mut r = Reader::new(payload);
                while r.remaining() > 0 {
                    if r.remaining() < 4 {
                        sty.coverage.chunk_discrepancies.push((
                            "DELX".into(),
                            payload.len(),
                            r.pos,
                        ));
                        break;
                    }
                    let which_sprite = r.u16()?;
                    let count = r.u8()?;
                    let _pad = r.u8()?;
                    let mut sizes = Vec::with_capacity(count as usize);
                    for _ in 0..count {
                        sizes.push(r.u16()?);
                    }
                    sty.delta_index.push(DeltaEntry {
                        which_sprite,
                        delta_sizes: sizes,
                    });
                }
            }
            "FONB" => {
                let mut r = Reader::new(payload);
                if r.remaining() < 2 {
                    return err("FONB too small for font_count");
                }
                let count = r.u16()? as usize;
                if payload.len() != 2 + 2 * count {
                    sty.coverage
                        .chunk_discrepancies
                        .push(("FONB".into(), payload.len(), r.pos));
                }
                for _ in 0..count {
                    if r.remaining() < 2 {
                        break;
                    }
                    sty.font_char_counts.push(r.u16()?);
                }
            }
            "CARI" => {
                let mut r = Reader::new(payload);
                while r.remaining() > 0 {
                    if r.remaining() < 15 {
                        sty.coverage.chunk_discrepancies.push((
                            "CARI".into(),
                            payload.len(),
                            r.pos,
                        ));
                        break;
                    }
                    let model = r.u8()?;
                    let sprite = r.u8()?;
                    let w = r.u8()?;
                    let h = r.u8()?;
                    let num_remaps = r.u8()?;
                    let passengers = r.u8()?;
                    let wreck = r.u8()?;
                    let rating = r.u8()?;
                    let front_wheel_offset = r.i8()?;
                    let rear_wheel_offset = r.i8()?;
                    let front_window_offset = r.i8()?;
                    let rear_window_offset = r.i8()?;
                    let info_flags = r.u8()?;
                    let info_flags_2 = r.u8()?;
                    let mut remaps = Vec::with_capacity(num_remaps as usize);
                    for _ in 0..num_remaps {
                        remaps.push(r.u8()?);
                    }
                    let num_doors = r.u8()?;
                    let mut doors = Vec::with_capacity(num_doors as usize);
                    for _ in 0..num_doors {
                        doors.push((r.i8()?, r.i8()?));
                    }
                    sty.cars.push(CarInfo {
                        model,
                        sprite,
                        w,
                        h,
                        passengers,
                        wreck,
                        rating,
                        front_wheel_offset,
                        rear_wheel_offset,
                        front_window_offset,
                        rear_window_offset,
                        info_flags,
                        info_flags_2,
                        remaps,
                        doors,
                    });
                }
            }
            "OBJI" => {
                if payload.len() % 2 != 0 {
                    return err(format!("OBJI is {} bytes, not even", payload.len()));
                }
                let mut r = Reader::new(payload);
                while r.remaining() > 0 {
                    sty.objects.push((r.u8()?, r.u8()?));
                }
            }
            "RECY" => {
                let mut bytes = payload.iter().copied();
                let mut list = Vec::new();
                let mut terminated = false;
                for b in bytes.by_ref() {
                    if b == 255 {
                        terminated = true;
                        break;
                    }
                    list.push(b);
                }
                if !terminated {
                    sty.coverage.chunk_discrepancies.push((
                        "RECY".into(),
                        payload.len(),
                        payload.len(),
                    ));
                }
                sty.recycling = list;
            }
            "SPEC" => {
                // Rev. 4.7: nine u16 lists, each terminated by 0.
                let mut r = Reader::new(payload);
                let mut lists = Vec::new();
                while r.remaining() >= 2 {
                    let mut list = Vec::new();
                    loop {
                        if r.remaining() < 2 {
                            sty.coverage.chunk_discrepancies.push((
                                "SPEC".into(),
                                payload.len(),
                                r.pos,
                            ));
                            break;
                        }
                        let v = r.u16()?;
                        if v == 0 {
                            break;
                        }
                        list.push(v);
                    }
                    lists.push(list);
                }
                sty.spec_lists = lists;
            }
            other => {
                sty.coverage
                    .undecoded_chunks
                    .push((other.to_string(), chunk.size));
            }
        }
    }
    Ok(sty)
}
