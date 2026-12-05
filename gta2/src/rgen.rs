//! RGEN (junction list) parser — GMP spec §10, the routefinder data.
//!
//! Source of knowledge: DMA Design, "GBH Map Format" v8.2 (18 Aug 1999),
//! rev. 8.3 notes (gtamp.com), §10 — plus the lab's own static analysis
//! of the extracted corpus (INV-2026-002 Phase 2), which corrected the
//! spec/opengta2 record layout against the released files. The DMA text
//! describes a junction as four 4-byte `link`s, a `search_type` and four
//! UInt8 coordinates, and opengta2's MIT `Junction` struct follows it
//! (21 bytes, with its own TODO questioning the type byte). The released
//! files do not match that layout: empirically (all 17 shipped `.gmp`
//! files, exact byte accounting) a junction record is 16 bytes — four
//! **2-byte** links, a 4-byte `junc_type` (only the low byte is ever
//! nonzero in the corpus) and the four coordinates — and each of the
//! three arrays is padded to a capacity of 545 records:
//!
//! ```text
//! offset 0     junction[545]   545 * 16 = 8720 bytes
//! offset 8720  h_segment[545]  545 *  8 = 4360 bytes
//! offset 13080 v_segment[545]  545 *  8 = 4360 bytes
//! offset 17440 UInt16 num_junctions, num_h_segments, num_v_segments
//! ```
//!
//! Total payload: 17,446 bytes in every shipped file. The used region
//! of each array is dense from its base and the padding is all zero in
//! all 17 files (verified). Junction 0 is an all-zero sentinel in every
//! file and is included in `num_junctions` (the `mike2*` maps have
//! `num_junctions == 1` and no other content).
//!
//! A link is a 16-bit value. Zero means no link. A nonzero link encodes
//! a directed routefinder edge to another junction (segment records are
//! stored once per directed edge — a two-way road appears as two
//! identical segment records — and the number of nonzero links equals
//! the number of segment records in every shipped file):
//!
//! - bits 0..=8 — target junction index (9 bits; max index in the
//!   corpus is 329),
//! - bits 9..=14 — travel distance: the Manhattan distance, in blocks,
//!   between the two junctions' `(min_x, min_y)` corners, modulo 64
//!   (verified exactly for all 3,986 links in the corpus; three links
//!   have a true distance of 64 or more and wrap),
//! - bit 15 — set on every nonzero link in the corpus.
//!
//! The slot order is north, south, east, west, per the spec's field
//! order. Every nonzero link's target is a junction connected to the
//! source by a segment lying in that slot's cardinal direction
//! (verified for all 3,986 links). `junc_type` (the spec's
//! `search_type`, "what arrows are involved with this junction") takes
//! only the values 1, 2 and 3 on real junctions in the corpus; which
//! arrow sets those values name is not established — see the Phase 2
//! receipt.

use crate::{err, Reader, Result};

/// Total RGEN payload size in every shipped file.
pub const RGEN_CHUNK_SIZE: usize = 17_446;
/// Records per array (junctions, horizontal segments, vertical
/// segments each pad to this capacity).
pub const RGEN_CAPACITY: usize = 545;
/// Byte offset of the horizontal-segment array within the payload.
pub const H_SEGMENTS_OFFSET: usize = 8_720;
/// Byte offset of the vertical-segment array within the payload.
pub const V_SEGMENTS_OFFSET: usize = 13_080;
/// Byte offset of the three trailing `u16` counts.
pub const COUNTS_OFFSET: usize = 17_440;

/// One directed routefinder link from a junction (raw 16-bit value;
/// see the module docs for the proven bit layout).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct JunctionLink(pub u16);

impl JunctionLink {
    /// No link in this direction.
    pub fn is_none(&self) -> bool {
        self.0 == 0
    }
    /// Target junction index (bits 0..=8).
    pub fn target(&self) -> u16 {
        self.0 & 0x1FF
    }
    /// Travel distance in blocks (bits 9..=14): the Manhattan distance
    /// between the two junctions' `(min_x, min_y)` corners, modulo 64.
    pub fn distance(&self) -> u16 {
        (self.0 >> 9) & 0x3F
    }
}

/// A junction record (16 bytes on disk).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Junction {
    pub north: JunctionLink,
    pub south: JunctionLink,
    pub east: JunctionLink,
    pub west: JunctionLink,
    /// The spec's `search_type`. Only the low byte is ever nonzero in
    /// the shipped files; real junctions carry 1, 2 or 3.
    pub junc_type: u32,
    pub min_x: u8,
    pub min_y: u8,
    pub max_x: u8,
    pub max_y: u8,
}

/// A horizontal or vertical segment record (8 bytes on disk): the road
/// strip between two junctions. Stored once per directed edge, so a
/// two-way road appears as two identical records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct JunctionSegment {
    pub junction_num1: u16,
    pub junction_num2: u16,
    pub min_x: u8,
    pub min_y: u8,
    pub max_x: u8,
    pub max_y: u8,
}

/// The three counts stored in the final 6 bytes of the chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RgenCounts {
    pub num_junctions: u16,
    pub num_h_segments: u16,
    pub num_v_segments: u16,
}

#[derive(Debug, Clone, Default)]
pub struct RgenCoverage {
    /// Payload bytes presented to the parser.
    pub chunk_bytes: usize,
    /// Payload bytes accounted for by the decoded layout (always
    /// `RGEN_CHUNK_SIZE` on success).
    pub accounted_bytes: usize,
    /// Nonzero bytes found in the three padding regions (0 in every
    /// shipped file; reported, not fatal, so an editor variant that
    /// leaves garbage in the padding still parses).
    pub padding_nonzero_bytes: usize,
}

/// A decoded RGEN chunk: only the used records are returned; the
/// padded capacity is `RGEN_CAPACITY` per array.
#[derive(Debug, Clone)]
pub struct Rgen {
    pub junctions: Vec<Junction>,
    pub h_segments: Vec<JunctionSegment>,
    pub v_segments: Vec<JunctionSegment>,
    pub counts: RgenCounts,
    pub coverage: RgenCoverage,
}

fn read_junction(r: &mut Reader) -> Result<Junction> {
    Ok(Junction {
        north: JunctionLink(r.u16()?),
        south: JunctionLink(r.u16()?),
        east: JunctionLink(r.u16()?),
        west: JunctionLink(r.u16()?),
        junc_type: r.u32()?,
        min_x: r.u8()?,
        min_y: r.u8()?,
        max_x: r.u8()?,
        max_y: r.u8()?,
    })
}

fn read_segment(r: &mut Reader) -> Result<JunctionSegment> {
    Ok(JunctionSegment {
        junction_num1: r.u16()?,
        junction_num2: r.u16()?,
        min_x: r.u8()?,
        min_y: r.u8()?,
        max_x: r.u8()?,
        max_y: r.u8()?,
    })
}

/// Parse an RGEN chunk payload (17,446 bytes). Total: any other size,
/// or a count above the 545-record capacity, is an error.
pub fn parse(payload: &[u8]) -> Result<Rgen> {
    if payload.len() != RGEN_CHUNK_SIZE {
        return err(format!(
            "RGEN payload is {} bytes, expected {RGEN_CHUNK_SIZE}",
            payload.len()
        ));
    }
    let mut cr = Reader::new(&payload[COUNTS_OFFSET..]);
    let counts = RgenCounts {
        num_junctions: cr.u16()?,
        num_h_segments: cr.u16()?,
        num_v_segments: cr.u16()?,
    };
    for (name, n) in [
        ("junctions", counts.num_junctions),
        ("horizontal segments", counts.num_h_segments),
        ("vertical segments", counts.num_v_segments),
    ] {
        if n as usize > RGEN_CAPACITY {
            return err(format!(
                "RGEN {name} count {n} exceeds capacity {RGEN_CAPACITY}"
            ));
        }
    }

    let mut junctions = Vec::with_capacity(counts.num_junctions as usize);
    let mut r = Reader::new(&payload[..H_SEGMENTS_OFFSET]);
    for _ in 0..counts.num_junctions {
        junctions.push(read_junction(&mut r)?);
    }
    let mut h_segments = Vec::with_capacity(counts.num_h_segments as usize);
    let mut r = Reader::new(&payload[H_SEGMENTS_OFFSET..V_SEGMENTS_OFFSET]);
    for _ in 0..counts.num_h_segments {
        h_segments.push(read_segment(&mut r)?);
    }
    let mut v_segments = Vec::with_capacity(counts.num_v_segments as usize);
    let mut r = Reader::new(&payload[V_SEGMENTS_OFFSET..COUNTS_OFFSET]);
    for _ in 0..counts.num_v_segments {
        v_segments.push(read_segment(&mut r)?);
    }

    let padding_nonzero_bytes = payload[counts.num_junctions as usize * 16..H_SEGMENTS_OFFSET]
        .iter()
        .chain(
            payload[H_SEGMENTS_OFFSET + counts.num_h_segments as usize * 8..V_SEGMENTS_OFFSET]
                .iter(),
        )
        .chain(payload[V_SEGMENTS_OFFSET + counts.num_v_segments as usize * 8..COUNTS_OFFSET].iter())
        .filter(|&&b| b != 0)
        .count();

    Ok(Rgen {
        junctions,
        h_segments,
        v_segments,
        counts,
        coverage: RgenCoverage {
            chunk_bytes: payload.len(),
            accounted_bytes: RGEN_CHUNK_SIZE,
            padding_nonzero_bytes,
        },
    })
}
