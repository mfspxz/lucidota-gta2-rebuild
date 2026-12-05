//! SDT/RAW audio bank parser.
//!
//! Source of knowledge: the lab's own static analysis of the extracted
//! corpus (INV-2026-002 Phase 2). An SDT file is a flat array of
//! 24-byte little-endian records with no header and no trailer; each
//! record describes one sample in the paired RAW file:
//!
//! ```text
//! u32 raw_offset   byte offset of the sample's PCM in the RAW file
//! u32 size         byte length of the sample's PCM
//! u32 sample_rate  playback rate in Hz (4500..=22050 in the corpus)
//! u32 field4       UNKNOWN semantics (corpus: multiples of 100, 0..=3000)
//! u32 field5       UNKNOWN semantics (corpus: 0 in 951/978 records;
//!                  when nonzero, an even byte offset < size —
//!                  consistent with a loop-start offset, not proven)
//! u32 sentinel     0xFFFFFFFF in every record of every bank
//! ```
//!
//! The records tile the RAW file exactly: offsets are cumulative
//! (`offset[n+1] == offset[n] + size[n]`, first offset 0) and the last
//! record's end equals the RAW length. The PCM is mono throughout:
//! 16-bit signed little-endian, except the 5500 Hz records, which are
//! 8-bit unsigned (silence = 0x80) — a corpus-wide empirical rule with
//! no exceptions in 978 records (see `SampleEntry::inferred_bits_per_sample`).

use crate::{err, Reader, Result};

/// Byte length of one SDT record.
pub const RECORD_LEN: usize = 24;

/// The value of the sixth record field in every corpus record.
pub const SENTINEL: u32 = 0xFFFF_FFFF;

/// One sample in a bank: a slice of the paired RAW file plus its
/// playback metadata, exactly as stored in the SDT record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleEntry {
    pub index: usize,
    pub raw_offset: u32,
    pub size: u32,
    pub sample_rate: u32,
    /// Semantics UNKNOWN; preserved verbatim (see module docs).
    pub field4: u32,
    /// Semantics UNKNOWN; preserved verbatim (see module docs).
    pub field5: u32,
    pub sentinel: u32,
}

impl SampleEntry {
    /// Exclusive end offset of this sample within the RAW file.
    pub fn end(&self) -> u64 {
        self.raw_offset as u64 + self.size as u64
    }

    /// Bit depth of this sample's PCM, by the corpus-wide empirical
    /// rule: 5500 Hz records are 8-bit unsigned PCM, all other records
    /// are 16-bit signed little-endian PCM. The SDT carries no explicit
    /// bit-depth field; this rule held for all 978 corpus records,
    /// classified by waveform-continuity statistics (and, for the
    /// silent 8-bit records, by their 0x80 silence byte).
    pub fn inferred_bits_per_sample(&self) -> u16 {
        if self.sample_rate == 5500 {
            8
        } else {
            16
        }
    }

    /// Channel count: mono for every corpus record (no stereo
    /// interleave alternation in the waveform statistics).
    pub fn channels(&self) -> u16 {
        1
    }
}

/// Everything in an SDT file the parser did not decode into a sample
/// entry, plus the accounting checks against the record array itself.
/// A fully-proven bank has `trailing_bytes == 0`, `cumulative == true`,
/// empty `offset_breaks` and empty `sentinel_mismatches`.
#[derive(Debug, Clone, Default)]
pub struct SdtCoverage {
    /// Total SDT bytes presented.
    pub sdt_bytes: usize,
    /// Bytes consumed by the record array (`24 * records`).
    pub record_bytes: usize,
    /// Bytes after the record array. Always 0 on success: a length
    /// that is not a multiple of 24 is a parse error, not coverage.
    pub trailing_bytes: usize,
    /// Number of records.
    pub records: usize,
    /// Sum of all sample sizes: the RAW bytes the records claim.
    pub total_sample_bytes: u64,
    /// End offset of the last record (0 for an empty bank). Equals
    /// the paired RAW length in every corpus bank.
    pub final_end: u64,
    /// True when every offset equals the running sum of prior sizes.
    pub cumulative: bool,
    /// `(index, expected_offset, actual_offset)` for each record whose
    /// offset breaks the cumulative chain.
    pub offset_breaks: Vec<(usize, u64, u32)>,
    /// Indices of records whose sixth field is not `SENTINEL`.
    pub sentinel_mismatches: Vec<usize>,
    /// `(sample_rate, count)` census, sorted by rate.
    pub rate_census: Vec<(u32, usize)>,
    /// `(bits_per_sample, count)` census under the empirical rule of
    /// `SampleEntry::inferred_bits_per_sample`, sorted by depth.
    pub depth_census: Vec<(u16, usize)>,
    /// Distinct `field4` values, sorted.
    pub field4_values: Vec<u32>,
    /// `(index, field5)` for every record with a nonzero `field5`.
    pub field5_nonzero: Vec<(usize, u32)>,
}

#[derive(Debug, Clone)]
pub struct SdtBank {
    pub samples: Vec<SampleEntry>,
    pub coverage: SdtCoverage,
}

/// Parse an SDT audio-bank index. Total: a length that is not a
/// multiple of the 24-byte record is an error; deviations from the
/// corpus regularities (offset chain, sentinel) are enumerated in the
/// coverage rather than silently accepted or rejected.
pub fn parse_sdt(data: &[u8]) -> Result<SdtBank> {
    if data.len() % RECORD_LEN != 0 {
        return err(format!(
            "SDT is {} bytes, not a multiple of the {RECORD_LEN}-byte record",
            data.len()
        ));
    }
    let mut r = Reader::new(data);
    let mut samples = Vec::with_capacity(data.len() / RECORD_LEN);
    while r.remaining() > 0 {
        let index = samples.len();
        samples.push(SampleEntry {
            index,
            raw_offset: r.u32()?,
            size: r.u32()?,
            sample_rate: r.u32()?,
            field4: r.u32()?,
            field5: r.u32()?,
            sentinel: r.u32()?,
        });
    }

    let mut coverage = SdtCoverage {
        sdt_bytes: data.len(),
        record_bytes: data.len(),
        records: samples.len(),
        cumulative: true,
        ..Default::default()
    };
    let mut expected: u64 = 0;
    let mut rates: Vec<(u32, usize)> = Vec::new();
    let mut depths: Vec<(u16, usize)> = Vec::new();
    for s in &samples {
        coverage.total_sample_bytes += s.size as u64;
        if s.raw_offset as u64 != expected {
            coverage.cumulative = false;
            coverage
                .offset_breaks
                .push((s.index, expected, s.raw_offset));
        }
        expected = s.end();
        if s.sentinel != SENTINEL {
            coverage.sentinel_mismatches.push(s.index);
        }
        match rates.iter_mut().find(|(rate, _)| *rate == s.sample_rate) {
            Some((_, n)) => *n += 1,
            None => rates.push((s.sample_rate, 1)),
        }
        let bits = s.inferred_bits_per_sample();
        match depths.iter_mut().find(|(b, _)| *b == bits) {
            Some((_, n)) => *n += 1,
            None => depths.push((bits, 1)),
        }
        if !coverage.field4_values.contains(&s.field4) {
            coverage.field4_values.push(s.field4);
        }
        if s.field5 != 0 {
            coverage.field5_nonzero.push((s.index, s.field5));
        }
    }
    coverage.final_end = samples.last().map(|s| s.end()).unwrap_or(0);
    rates.sort_unstable();
    depths.sort_unstable();
    coverage.rate_census = rates;
    coverage.depth_census = depths;
    coverage.field4_values.sort_unstable();
    Ok(SdtBank { samples, coverage })
}

/// Slice one sample's PCM out of the paired RAW file's bytes.
/// Bounds-checked: an entry that overruns the RAW data is an error,
/// never a panic or a truncated slice.
pub fn sample_pcm<'a>(entry: &SampleEntry, raw: &'a [u8]) -> Result<&'a [u8]> {
    let start = entry.raw_offset as usize;
    let end = entry.end() as usize;
    if end > raw.len() {
        return err(format!(
            "sample {} spans RAW bytes {start}..{end}, RAW is {} bytes",
            entry.index,
            raw.len()
        ));
    }
    Ok(&raw[start..end])
}
