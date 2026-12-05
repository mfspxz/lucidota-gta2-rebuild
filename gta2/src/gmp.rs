//! GMP (GBMP) map file parser.
//!
//! Source of knowledge: DMA Design, "GBH Map Format" v8.2 (18 Aug 1999),
//! rev. 8.3 notes (gtamp.com) — header `GBMP` + u16 version (500 in the
//! released files), then chunks in the same container as STY. The map is
//! a 256x256x8 array of 12-byte `block_info` records, stored compressed:
//! CMAP (16-bit) and DMAP (32-bit) hold a base grid of column offsets, a
//! column array (per-column height/offset/block-index runs), and a table
//! of distinct blocks (spec §3-§4). Zones (§5), map objects (§6), the
//! PSX mapping table (§7), tile animations (§8) and lights (§9) are
//! decoded typed; RGEN (§10) and EDIT are carried as opaque chunks and
//! enumerated in the coverage report.

use crate::{chunk_data, err, walk_chunks, Chunk, Reader, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BlockInfo {
    pub left: u16,
    pub right: u16,
    pub top: u16,
    pub bottom: u16,
    pub lid: u16,
    pub arrows: u8,
    pub slope_type: u8,
}

impl BlockInfo {
    pub fn ground_type(&self) -> u8 {
        self.slope_type & 0x03
    }
    pub fn slope(&self) -> u8 {
        self.slope_type >> 2
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    pub height: u8,
    pub offset: u8,
    pub blocks: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct CompressedMap {
    /// The 256x256 base grid: column-array offset for each (x, y),
    /// indexed `y * 256 + x`. Retained so callers can resolve any
    /// column (Phase 2 rendering / route checks need it).
    pub base: Vec<u32>,
    /// Distinct columns referenced by the base grid, keyed by their
    /// word/dword offset in the column array.
    pub columns: Vec<(u32, Column)>,
    pub blocks: Vec<BlockInfo>,
    /// Column-array words/dwords accounted for by referenced columns.
    pub column_words_accounted: usize,
    pub column_words_total: usize,
    /// Base-grid entries pointing at each distinct column.
    pub base_entries: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    pub zone_type: u8,
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapObject {
    pub x: u16,
    pub y: u16,
    pub rotation: u8,
    pub object_type: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileAnimation {
    pub base: u16,
    pub frame_rate: u8,
    pub repeat: u8,
    pub tiles: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapLight {
    pub argb: u32,
    pub x: u16,
    pub y: u16,
    pub z: u16,
    pub radius: u16,
    pub intensity: u8,
    pub shape: u8,
    pub on_time: u8,
    pub off_time: u8,
}

#[derive(Debug, Clone, Default)]
pub struct GmpCoverage {
    pub chunk_bytes: usize,
    pub undecoded_chunks: Vec<(String, usize)>,
    pub chunk_discrepancies: Vec<(String, usize, usize)>,
}

#[derive(Debug, Clone)]
pub struct Gmp {
    pub version: u16,
    pub chunks: Vec<Chunk>,
    pub dmap: Option<CompressedMap>,
    pub cmap: Option<CompressedMap>,
    pub zones: Vec<Zone>,
    pub objects: Vec<MapObject>,
    pub psx_map: Vec<u32>,
    pub animations: Vec<TileAnimation>,
    pub lights: Vec<MapLight>,
    pub coverage: GmpCoverage,
}

impl CompressedMap {
    /// The column at map cell (x, y), if the base grid resolves and
    /// the column was parsed. `columns` is built in ascending offset
    /// order, so the lookup is a binary search.
    pub fn column_at(&self, x: usize, y: usize) -> Option<&Column> {
        if x >= 256 || y >= 256 {
            return None;
        }
        let off = self.base[y * 256 + x];
        match self.columns.binary_search_by_key(&off, |c| c.0) {
            Ok(i) => Some(&self.columns[i].1),
            Err(_) => None,
        }
    }

    /// The block at (x, y, z), if the column spans that height.
    pub fn block_at(&self, x: usize, y: usize, z: usize) -> Option<&BlockInfo> {
        let col = self.column_at(x, y)?;
        if z < col.offset as usize || z >= col.height as usize {
            return None;
        }
        let idx = col.blocks[z - col.offset as usize] as usize;
        self.blocks.get(idx)
    }

    /// The topmost block of the column at (x, y) (highest z), if any.
    pub fn top_block_at(&self, x: usize, y: usize) -> Option<&BlockInfo> {
        let col = self.column_at(x, y)?;
        if col.height == 0 {
            return None;
        }
        let idx = *col.blocks.last()? as usize;
        self.blocks.get(idx)
    }
}

fn read_block(r: &mut Reader) -> Result<BlockInfo> {
    Ok(BlockInfo {
        left: r.u16()?,
        right: r.u16()?,
        top: r.u16()?,
        bottom: r.u16()?,
        lid: r.u16()?,
        arrows: r.u8()?,
        slope_type: r.u8()?,
    })
}

/// Decode a CMAP (wide=false) or DMAP (wide=true) chunk per spec §4.
fn parse_compressed(payload: &[u8], wide: bool) -> Result<CompressedMap> {
    let word = if wide { 4 } else { 2 };
    let grid_words = 256 * 256;
    let mut r = Reader::new(payload);
    let mut base = Vec::with_capacity(grid_words);
    for _ in 0..grid_words {
        base.push(if wide { r.u32()? } else { r.u16()? as u32 });
    }
    let column_words_total = if wide {
        r.u32()? as usize
    } else {
        r.u16()? as usize
    };
    let col_start = r.pos;
    let col_bytes = column_words_total * word;
    if r.remaining() < col_bytes {
        return err("compressed map: column array overruns chunk");
    }
    let column_data = &payload[col_start..col_start + col_bytes];
    r.take(col_bytes)?;
    let num_blocks = if wide {
        r.u32()? as usize
    } else {
        r.u16()? as usize
    };
    let mut blocks = Vec::with_capacity(num_blocks);
    for _ in 0..num_blocks {
        blocks.push(read_block(&mut r)?);
    }
    if r.remaining() != 0 {
        return err(format!(
            "compressed map: {} unaccounted bytes after block table",
            r.remaining()
        ));
    }
    // Parse each distinct referenced column.
    let mut distinct: Vec<u32> = base.clone();
    distinct.sort_unstable();
    distinct.dedup();
    let mut columns = Vec::with_capacity(distinct.len());
    let mut accounted_words = 0usize;
    for off in distinct {
        let byte_off = off as usize * word;
        if byte_off >= column_data.len() {
            return err(format!("column offset {off} outside column array"));
        }
        let mut cr = Reader::new(&column_data[byte_off..]);
        let height = cr.u8()?;
        let offset = cr.u8()?;
        if wide {
            let _pad = cr.u16()?;
        }
        // Entries run from z=offset up to z=height-1 (spec §4 prose:
        // "blockd[0] storing the block at z=offset"), so the count is
        // height - offset, not height.
        if offset > height {
            return err(format!(
                "column at {off}: offset {offset} exceeds height {height}"
            ));
        }
        let count = (height - offset) as usize;
        let mut idx = Vec::with_capacity(count);
        for _ in 0..count {
            let b = if wide { cr.u32()? } else { cr.u16()? as u32 };
            if b as usize >= num_blocks {
                return err(format!(
                    "column at {off} references block {b}, only {num_blocks} blocks exist"
                ));
            }
            idx.push(b);
        }
        accounted_words += cr.pos / word;
        columns.push((
            off,
            Column {
                height,
                offset,
                blocks: idx,
            },
        ));
    }
    Ok(CompressedMap {
        base,
        columns,
        blocks,
        column_words_accounted: accounted_words,
        column_words_total,
        base_entries: grid_words,
    })
}

pub fn parse(data: &[u8]) -> Result<Gmp> {
    if data.len() < 6 || &data[0..4] != b"GBMP" {
        return err("not a GBMP map file");
    }
    let version = u16::from_le_bytes([data[4], data[5]]);
    let chunks = walk_chunks(data, 6)?;
    let mut gmp = Gmp {
        version,
        chunks: chunks.clone(),
        dmap: None,
        cmap: None,
        zones: Vec::new(),
        objects: Vec::new(),
        psx_map: Vec::new(),
        animations: Vec::new(),
        lights: Vec::new(),
        coverage: GmpCoverage {
            chunk_bytes: data.len(),
            ..Default::default()
        },
    };
    for chunk in &chunks {
        let payload = chunk_data(data, chunk);
        match chunk.name.as_str() {
            "DMAP" => gmp.dmap = Some(parse_compressed(payload, true)?),
            "CMAP" => gmp.cmap = Some(parse_compressed(payload, false)?),
            "UMAP" => {
                if payload.len() != 256 * 256 * 8 * 12 {
                    gmp.coverage.chunk_discrepancies.push((
                        "UMAP".into(),
                        payload.len(),
                        payload.len(),
                    ));
                }
            }
            "ZONE" => {
                let mut r = Reader::new(payload);
                while r.remaining() > 0 {
                    if r.remaining() < 6 {
                        gmp.coverage.chunk_discrepancies.push((
                            "ZONE".into(),
                            payload.len(),
                            r.pos,
                        ));
                        break;
                    }
                    let zone_type = r.u8()?;
                    let x = r.u8()?;
                    let y = r.u8()?;
                    let w = r.u8()?;
                    let h = r.u8()?;
                    let name_len = r.u8()? as usize;
                    let name_bytes = r.take(name_len)?;
                    gmp.zones.push(Zone {
                        zone_type,
                        x,
                        y,
                        w,
                        h,
                        name: String::from_utf8_lossy(name_bytes).into_owned(),
                    });
                }
            }
            "MOBJ" => {
                if payload.len() % 6 != 0 {
                    return err(format!(
                        "MOBJ is {} bytes, not a multiple of the 6-byte map_object",
                        payload.len()
                    ));
                }
                let mut r = Reader::new(payload);
                while r.remaining() > 0 {
                    gmp.objects.push(MapObject {
                        x: r.u16()?,
                        y: r.u16()?,
                        rotation: r.u8()?,
                        object_type: r.u8()?,
                    });
                }
            }
            "PSXM" => {
                if payload.len() % 4 != 0 {
                    gmp.coverage.chunk_discrepancies.push((
                        "PSXM".into(),
                        payload.len(),
                        payload.len(),
                    ));
                }
                let mut r = Reader::new(payload);
                while r.remaining() >= 4 {
                    gmp.psx_map.push(r.u32()?);
                }
            }
            "ANIM" => {
                let mut r = Reader::new(payload);
                while r.remaining() > 0 {
                    if r.remaining() < 6 {
                        gmp.coverage.chunk_discrepancies.push((
                            "ANIM".into(),
                            payload.len(),
                            r.pos,
                        ));
                        break;
                    }
                    let base = r.u16()?;
                    let frame_rate = r.u8()?;
                    let repeat = r.u8()?;
                    let anim_length = r.u8()?;
                    let _unused = r.u8()?;
                    let mut tiles = Vec::with_capacity(anim_length as usize);
                    for _ in 0..anim_length {
                        tiles.push(r.u16()?);
                    }
                    gmp.animations.push(TileAnimation {
                        base,
                        frame_rate,
                        repeat,
                        tiles,
                    });
                }
            }
            "LGHT" => {
                if payload.len() % 16 != 0 {
                    return err(format!(
                        "LGHT is {} bytes, not a multiple of the 16-byte map_light",
                        payload.len()
                    ));
                }
                let mut r = Reader::new(payload);
                while r.remaining() > 0 {
                    gmp.lights.push(MapLight {
                        argb: r.u32()?,
                        x: r.u16()?,
                        y: r.u16()?,
                        z: r.u16()?,
                        radius: r.u16()?,
                        intensity: r.u8()?,
                        shape: r.u8()?,
                        on_time: r.u8()?,
                        off_time: r.u8()?,
                    });
                }
            }
            other => {
                gmp.coverage
                    .undecoded_chunks
                    .push((other.to_string(), chunk.size));
            }
        }
    }
    Ok(gmp)
}
