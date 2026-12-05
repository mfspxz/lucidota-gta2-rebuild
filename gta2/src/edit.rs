//! GMP `EDIT` chunk: the map editor's persisted workspace state.
//!
//! The DMA GBH Map Format spec (rev 8.3, §11) lists EDIT as editor
//! data of unknown format. The layout below is this lab's recovery
//! from the 17 shipped samples (see receipts/PHASE2-EDIT.md):
//!
//! - bytes 0..4: u32 code in {8400, 8500, 8700} (per-map constant;
//!   semantics unknown — editor build or save counter are the
//!   candidates the evidence cannot separate).
//! - bytes 4..14: the editor's last selection rectangle, stored
//!   twice: u16 x1, u16 y1, u16 n, then u8 x2, u8 y2, u8 n again,
//!   and a constant 1. In 14 of 17 maps the rectangle is a single
//!   cell; `n` (1..=5) is plausibly the working z-level — stated,
//!   not proven.
//! - bytes 14..1038: a fixed 1,024-byte editor body whose internal
//!   encoding is NOT identified (per-map byte distributions are
//!   highly structured — e.g. mike2e's body bytes are 3 mod 8 in
//!   1,023 of 1,024 positions — but no grid/bitfield reading
//!   survived testing). Carried verbatim, with its byte histogram
//!   reported in coverage. Verdict: UNKNOWN, honestly labelled.
//! - bytes 1038..1046: two u32 Unix timestamps: A (0 in the five
//!   district/multiplayer maps whose lineage differs, else
//!   1999-05-31..1999-09-17) and B (1999-09-24..1999-10-08), with
//!   A <= B in all 17 maps — the editor's first/last save stamps,
//!   landing in the weeks before the game's October 1999 release.
//! - optional tail (11 of 17 maps): the ASCII magic `THSR`, a u32
//!   byte count, and that many bytes of 4-byte records
//!   {x, y, z, w} — a list of editor-flagged cells. The flagged
//!   cells are not lights, zones, or route junctions; at the wil
//!   cells the blocks share lid tile 64 at z=1, at the bil cells
//!   lid 527 at z=2. What the flag means is UNKNOWN.

use crate::{err, Reader, Result};

/// The fixed part of every EDIT chunk: 14 header + 1,024 body +
/// 8 timestamp bytes.
pub const EDIT_FIXED_LEN: usize = 14 + 1024 + 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditChunk {
    pub code: u32,
    pub x1: u16,
    pub y1: u16,
    pub n: u16,
    pub x2: u8,
    pub y2: u8,
    /// The 1,024-byte editor body, encoding unidentified.
    pub body: Vec<u8>,
    /// First save stamp (Unix seconds), 0 when unset.
    pub stamp_a: u32,
    /// Last save stamp (Unix seconds).
    pub stamp_b: u32,
    /// Editor-flagged cells from the THSR tail, when present.
    pub flagged: Option<Vec<(u8, u8, u8, u8)>>,
    /// Distinct byte values in the body (encoding evidence).
    pub body_distinct_bytes: usize,
    /// Most common body byte and its count (encoding evidence).
    pub body_mode: (u8, usize),
}

pub fn parse_edit(payload: &[u8]) -> Result<EditChunk> {
    if payload.len() < EDIT_FIXED_LEN {
        return err(format!(
            "EDIT chunk is {} bytes, fixed part needs {EDIT_FIXED_LEN}",
            payload.len()
        ));
    }
    let mut r = Reader::new(payload);
    let code = r.u32()?;
    let x1 = r.u16()?;
    let y1 = r.u16()?;
    let n = r.u16()?;
    let x2 = r.u8()?;
    let y2 = r.u8()?;
    let n2 = r.u8()?;
    let one = r.u8()?;
    if n2 as u16 != n {
        return err(format!("EDIT header n mismatch: u16 {n} vs u8 {n2}"));
    }
    if one != 1 {
        return err(format!("EDIT header trailing byte is {one}, expected 1"));
    }
    let body = r.take(1024)?.to_vec();
    let stamp_a = r.u32()?;
    let stamp_b = r.u32()?;
    if stamp_a > stamp_b {
        return err(format!("EDIT stamps out of order: {stamp_a} > {stamp_b}"));
    }
    let mut flagged = None;
    if r.remaining() > 0 {
        let magic = r.take(4)?;
        if magic != b"THSR" {
            return err("EDIT tail does not start with THSR magic".to_string());
        }
        let byte_count = r.u32()? as usize;
        if byte_count % 4 != 0 {
            return err(format!("THSR byte count {byte_count} not a multiple of 4"));
        }
        if r.remaining() != byte_count {
            return err(format!(
                "THSR declares {byte_count} record bytes, {} remain",
                r.remaining()
            ));
        }
        let mut recs = Vec::with_capacity(byte_count / 4);
        for _ in 0..byte_count / 4 {
            recs.push((r.u8()?, r.u8()?, r.u8()?, r.u8()?));
        }
        flagged = Some(recs);
    }
    let mut counts = [0usize; 256];
    for &b in &body {
        counts[b as usize] += 1;
    }
    let body_distinct_bytes = counts.iter().filter(|&&c| c > 0).count();
    let (mode_byte, mode_count) = counts
        .iter()
        .enumerate()
        .max_by_key(|(_, &c)| c)
        .map(|(b, &c)| (b as u8, c))
        .unwrap_or((0, 0));
    Ok(EditChunk {
        code,
        x1,
        y1,
        n,
        x2,
        y2,
        body,
        stamp_a,
        stamp_b,
        flagged,
        body_distinct_bytes,
        body_mode: (mode_byte, mode_count),
    })
}
