//! GXT text table parser.
//!
//! Source of knowledge: the lab's own static analysis of the extracted
//! corpus (INV-2026-002), consistent with the format's documentation in
//! the GTA2 tooling literature: header `GBLE` + u16 version, then
//! chunks in the GBH container. `TKEY` holds 12-byte entries
//! {u32 offset into TDAT, 8-byte key}; `TDAT` holds the strings as
//! NUL-terminated UTF-16LE at those offsets.

use crate::{chunk_data, err, walk_chunks, Chunk, Reader, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEntry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Default)]
pub struct GxtCoverage {
    pub chunk_bytes: usize,
    pub keys: usize,
    pub resolved: usize,
    /// TKEY offsets that do not land inside TDAT.
    pub dangling_offsets: Vec<u32>,
    pub undecoded_chunks: Vec<(String, usize)>,
}

#[derive(Debug, Clone)]
pub struct Gxt {
    pub version: u16,
    pub chunks: Vec<Chunk>,
    pub entries: Vec<TextEntry>,
    pub coverage: GxtCoverage,
}

fn read_utf16z(data: &[u8], offset: usize) -> Option<String> {
    let mut units = Vec::new();
    let mut i = offset;
    while i + 2 <= data.len() {
        let u = u16::from_le_bytes([data[i], data[i + 1]]);
        if u == 0 {
            return Some(String::from_utf16_lossy(&units));
        }
        units.push(u);
        i += 2;
        if units.len() > 65536 {
            return None;
        }
    }
    None
}

pub fn parse(data: &[u8]) -> Result<Gxt> {
    // Magic is "GBL" + a language byte: GBLE (English), GBLS (Spanish)
    // in the extracted corpus.
    if data.len() < 6 || &data[0..3] != b"GBL" || !data[3].is_ascii_alphabetic() {
        return err("not a GBLx text file");
    }
    let version = u16::from_le_bytes([data[4], data[5]]);
    let chunks = walk_chunks(data, 6)?;
    let mut gxt = Gxt {
        version,
        chunks: chunks.clone(),
        entries: Vec::new(),
        coverage: GxtCoverage {
            chunk_bytes: data.len(),
            ..Default::default()
        },
    };
    let mut tkey: Vec<(u32, String)> = Vec::new();
    let mut tdat: Option<&[u8]> = None;
    for chunk in &chunks {
        let payload = chunk_data(data, chunk);
        match chunk.name.as_str() {
            "TKEY" => {
                if payload.len() % 12 != 0 {
                    return err(format!(
                        "TKEY is {} bytes, not a multiple of the 12-byte entry",
                        payload.len()
                    ));
                }
                let mut r = Reader::new(payload);
                while r.remaining() > 0 {
                    let offset = r.u32()?;
                    let raw = r.take(8)?;
                    let key = String::from_utf8_lossy(raw)
                        .trim_end_matches('\0')
                        .to_string();
                    tkey.push((offset, key));
                }
            }
            "TDAT" => tdat = Some(payload),
            other => gxt
                .coverage
                .undecoded_chunks
                .push((other.to_string(), chunk.size)),
        }
    }
    let tdat = tdat.ok_or_else(|| crate::ParseError("no TDAT chunk".into()))?;
    gxt.coverage.keys = tkey.len();
    for (offset, key) in tkey {
        match read_utf16z(tdat, offset as usize) {
            Some(value) => {
                gxt.coverage.resolved += 1;
                gxt.entries.push(TextEntry { key, value });
            }
            None => gxt.coverage.dangling_offsets.push(offset),
        }
    }
    Ok(gxt)
}
