//! Clean-room GTA2 format layer.
//!
//! Parsers for the four data formats of Grand Theft Auto 2 (PC):
//! STY (style), GMP (map), SCR (mission script bytecode) and GXT (text).
//! Every parser is written from DMA Design's published format documents
//! and the lab's own static analysis of the operator's copy of the game
//! (see PROVENANCE.md). Parsers never guess: any byte range they cannot
//! account for is reported in the returned coverage data, and any value
//! outside the documented set is enumerated, never silently skipped.

pub mod disasm;
pub mod edit;
pub mod gmp;
pub mod gxt;
pub mod opcodes;
pub mod payloads;
pub mod render;
pub mod rgen;
pub mod scr;
pub mod sdt;
pub mod sty;

use std::fmt;

/// A parse failure. Parsers are total: malformed input produces one of
/// these, never a panic and never a partial silent success.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "parse error: {}", self.0)
    }
}

impl std::error::Error for ParseError {}

pub type Result<T> = std::result::Result<T, ParseError>;

fn err<T>(msg: impl Into<String>) -> Result<T> {
    Err(ParseError(msg.into()))
}

/// Bounds-checked little-endian cursor over a byte slice.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    pub data: &'a [u8],
    pub pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Reader { data, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.remaining() < n {
            return err(format!(
                "need {n} bytes at offset {}, only {} remain",
                self.pos,
                self.remaining()
            ));
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn i8(&mut self) -> Result<i8> {
        Ok(self.u8()? as i8)
    }

    pub fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn tag(&mut self) -> Result<String> {
        let b = self.take(4)?;
        Ok(String::from_utf8_lossy(b).into_owned())
    }
}

/// A named chunk in a GBH chunked file (STY and GMP share the container:
/// 4-byte type + u32 size + payload, per DMA's format documents §"File
/// Format" in both specs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub name: String,
    pub offset: usize,
    pub size: usize,
}

/// Walk the chunk sequence that follows a 6-byte GBH file header
/// (`magic` + u16 version). The walk must end exactly at EOF; a short or
/// overrunning chunk is an error, and every chunk — known or not — is
/// returned so callers can enumerate what they did not decode.
pub fn walk_chunks(data: &[u8], header_len: usize) -> Result<Vec<Chunk>> {
    let mut r = Reader::new(data);
    r.take(header_len)?;
    let mut chunks = Vec::new();
    while r.remaining() > 0 {
        if r.remaining() < 8 {
            return err(format!(
                "{} trailing bytes after last chunk at offset {}",
                r.remaining(),
                r.pos
            ));
        }
        let offset = r.pos;
        let name = r.tag()?;
        let size = r.u32()? as usize;
        if r.remaining() < size {
            return err(format!(
                "chunk {name} at {offset} declares {size} bytes, only {} remain",
                r.remaining()
            ));
        }
        r.take(size)?;
        chunks.push(Chunk { name, offset, size });
    }
    Ok(chunks)
}

/// Payload slice of a chunk within its file.
pub fn chunk_data<'a>(data: &'a [u8], chunk: &Chunk) -> &'a [u8] {
    &data[chunk.offset + 8..chunk.offset + 8 + chunk.size]
}
