//! SCR mission-script bytecode parser.
//!
//! Sources of knowledge: DMA Design, "GTA2 Scripting Information"
//! (1998/99) for the command set; T.M.'s published SCR documentation
//! (the `SCR_CMD_HEADER` layout and the strings-array format, gtamp.com)
//! for the command record structure; and the lab's own static analysis
//! of the extracted corpus (INV-2026-002 Phase 1), which established the
//! two container layouts below and verified them by exact byte
//! accounting on every file in the corpus:
//!
//! * **Main scripts** (district and multiplayer mains): 6000 u16
//!   pointers (byte offsets into the script block, indexed by command
//!   number), a fixed 65536-byte script block, then the strings region
//!   (u16 array length + entries + padding to the end of file).
//! * **Mission scripts**: an 8-byte header {base command count of the
//!   parent main script, unk1, script byte length, unk2}, 1536 u16
//!   pointers holding *global* byte offsets (the mission's commands
//!   continue the main script's address space), then the script block
//!   of exactly the header's byte length.
//!
//! A command record is an 8-byte header {cmd_this, type, cmd_next,
//! return_value} (u16 each) followed by a type-specific payload. The
//! pointer table defines each command's extent exactly, so the walk
//! needs no per-type length table; payload *decoding* is Phase 2 work.
//! Type codes are named via `opcodes::command_name`; codes outside the
//! table are enumerated in the coverage report, never skipped.

use crate::{err, opcodes, Reader, Result};

pub const MAIN_POINTERS: usize = 6000;
pub const MAIN_SCRIPT_BYTES: usize = 65536;
pub const MISSION_POINTERS: usize = 1536;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// Command number (the `cmd_this` field; equals the pointer index).
    pub index: u16,
    /// Byte offset of the record within its script block.
    pub offset: usize,
    /// Total record length in bytes (header + payload), from the
    /// pointer table (or the block end for the last command).
    pub len: usize,
    pub type_code: u16,
    pub cmd_next: u16,
    pub return_value: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringEntry {
    pub id: u32,
    pub data_type: u32,
    pub value: String,
}

#[derive(Debug, Clone, Default)]
pub struct ScrCoverage {
    pub file_bytes: usize,
    /// Bytes held by the pointer table.
    pub pointer_bytes: usize,
    /// Bytes of the script block occupied by command records.
    pub command_bytes: usize,
    /// Bytes of the script block after the last command (zero fill in
    /// main scripts; enumerated if non-zero anywhere).
    pub trailing_script_bytes: usize,
    pub trailing_script_nonzero: usize,
    /// Bytes held by the strings region (main scripts only).
    pub string_region_bytes: usize,
    pub string_padding_bytes: usize,
    /// Command type codes with no name in the opcode table.
    pub unknown_type_codes: Vec<u16>,
    /// Commands whose cmd_this did not equal their pointer index.
    pub index_mismatches: usize,
    /// Bytes at the start of the script block before the first command
    /// (main scripts: an 8-byte prefix of unknown semantics — slot 0 of
    /// the pointer table is the null pointer, per T.M.'s documentation).
    pub script_prefix_bytes: usize,
    /// Main scripts only: pointer slot 0 held a non-zero value, which
    /// contradicts its documented role as the null pointer.
    pub slot0_nonzero: bool,
    /// Commands whose length could not be bounded by a successor
    /// pointer (should not happen; kept as an honesty counter).
    pub unbounded_commands: usize,
}

#[derive(Debug, Clone)]
pub struct MainScr {
    pub commands: Vec<Command>,
    pub strings: Vec<StringEntry>,
    pub coverage: ScrCoverage,
}

#[derive(Debug, Clone)]
pub struct MissionScr {
    pub base_command_count: u16,
    pub unk1: u16,
    pub unk2: u16,
    pub commands: Vec<Command>,
    pub coverage: ScrCoverage,
}

#[derive(Debug, Clone)]
pub enum Scr {
    Main(MainScr),
    Mission(MissionScr),
}

fn read_header(script: &[u8], offset: usize) -> Result<(u16, u16, u16, u16)> {
    if offset + 8 > script.len() {
        return err(format!("command header at {offset} overruns script block"));
    }
    let mut r = Reader::new(&script[offset..offset + 8]);
    Ok((r.u16()?, r.u16()?, r.u16()?, r.u16()?))
}

/// Walk commands given (index, offset) pairs sorted by index; offsets
/// are into `script`, and `block_end` bounds the last command.
fn walk_commands(
    script: &[u8],
    slots: &[(u16, usize)],
    block_end: usize,
    coverage: &mut ScrCoverage,
) -> Vec<Command> {
    let mut commands = Vec::with_capacity(slots.len());
    let mut unknown: Vec<u16> = Vec::new();
    for (i, &(index, offset)) in slots.iter().enumerate() {
        let end = if i + 1 < slots.len() {
            slots[i + 1].1
        } else {
            block_end
        };
        if end < offset + 8 {
            coverage.unbounded_commands += 1;
            continue;
        }
        let (this, type_code, cmd_next, return_value) = match read_header(script, offset) {
            Ok(h) => h,
            Err(_) => {
                coverage.unbounded_commands += 1;
                continue;
            }
        };
        if this != index {
            coverage.index_mismatches += 1;
        }
        if opcodes::command_name(type_code).is_none() && !unknown.contains(&type_code) {
            unknown.push(type_code);
        }
        commands.push(Command {
            index,
            offset,
            len: end - offset,
            type_code,
            cmd_next,
            return_value,
        });
    }
    unknown.sort_unstable();
    coverage.unknown_type_codes = unknown;
    commands
}

pub fn parse_main(data: &[u8]) -> Result<MainScr> {
    let header_bytes = MAIN_POINTERS * 2 + MAIN_SCRIPT_BYTES;
    if data.len() < header_bytes + 2 {
        return err(format!(
            "main script needs at least {} bytes, file has {}",
            header_bytes + 2,
            data.len()
        ));
    }
    let mut r = Reader::new(data);
    let mut pointers = Vec::with_capacity(MAIN_POINTERS);
    for _ in 0..MAIN_POINTERS {
        pointers.push(r.u16()?);
    }
    let script = &data[MAIN_POINTERS * 2..header_bytes];
    // Command slots: slot 0 is the null pointer (its value is 0 and no
    // command lives at script offset 0 — an 8-byte prefix of unknown
    // semantics sits there, and the first command, index 1, begins
    // right after it). Every index >= 1 with a non-zero pointer is a
    // command. Offsets must be strictly increasing by index for the
    // walk to be well-defined; a non-monotonic table is rejected.
    let mut slots: Vec<(u16, usize)> = Vec::new();
    for (i, &p) in pointers.iter().enumerate().skip(1) {
        if p != 0 {
            slots.push((i as u16, p as usize));
        }
    }
    for w in slots.windows(2) {
        if w[1].1 <= w[0].1 {
            return err(format!(
                "main script pointer table not monotonic at command {}",
                w[1].0
            ));
        }
    }
    let mut coverage = ScrCoverage {
        file_bytes: data.len(),
        pointer_bytes: MAIN_POINTERS * 2,
        script_prefix_bytes: slots.first().map(|s| s.1).unwrap_or(0),
        slot0_nonzero: pointers[0] != 0,
        ..Default::default()
    };
    // The used extent of the script block: just past the last non-zero
    // byte, but at least one full header past the last command.
    let last_off = slots.last().map(|s| s.1).unwrap_or(0);
    let mut used = script
        .iter()
        .rposition(|&b| b != 0)
        .map(|i| i + 1)
        .unwrap_or(0);
    if used < last_off + 8 {
        used = last_off + 8;
    }
    let commands = walk_commands(script, &slots, used, &mut coverage);
    coverage.command_bytes = used;
    coverage.trailing_script_bytes = MAIN_SCRIPT_BYTES - used;
    coverage.trailing_script_nonzero = script[used..].iter().filter(|&&b| b != 0).count();
    // Strings region: u16 array length, then entries of
    // {u32 id, u32 type, u8 len, len bytes}; the rest is padding.
    let region = &data[header_bytes..];
    let mut sr = Reader::new(region);
    let array_len = sr.u16()? as usize;
    if array_len > region.len() - 2 {
        return err("strings array length overruns file");
    }
    let mut strings = Vec::new();
    let array_end = 2 + array_len;
    while sr.pos < array_end {
        if array_end - sr.pos < 9 {
            return err("strings array entry header straddles array end");
        }
        let id = sr.u32()?;
        let data_type = sr.u32()?;
        let len = sr.u8()? as usize;
        if sr.pos + len > array_end {
            return err("strings array entry overruns array");
        }
        let bytes = sr.take(len)?;
        strings.push(StringEntry {
            id,
            data_type,
            value: String::from_utf8_lossy(bytes)
                .trim_end_matches('\0')
                .to_string(),
        });
    }
    coverage.string_region_bytes = region.len();
    coverage.string_padding_bytes = region.len() - array_end;
    Ok(MainScr {
        commands,
        strings,
        coverage,
    })
}

pub fn parse_mission(data: &[u8]) -> Result<MissionScr> {
    let table_bytes = 8 + MISSION_POINTERS * 2;
    if data.len() < table_bytes {
        return err(format!(
            "mission script needs at least {} bytes, file has {}",
            table_bytes,
            data.len()
        ));
    }
    let mut r = Reader::new(data);
    let base = r.u16()?;
    let unk1 = r.u16()?;
    let script_len = r.u16()? as usize;
    let unk2 = r.u16()?;
    if table_bytes + script_len != data.len() {
        return err(format!(
            "mission byte accounting fails: header {} + table {} + script {} != file {}",
            8,
            MISSION_POINTERS * 2,
            script_len,
            data.len()
        ));
    }
    let mut pointers = Vec::with_capacity(MISSION_POINTERS);
    for _ in 0..MISSION_POINTERS {
        pointers.push(r.u16()?);
    }
    let script = &data[table_bytes..];
    // Pointer values are global byte offsets (continuing the parent
    // main script's address space); local offsets are relative to the
    // smallest non-zero pointer.
    let global_base = pointers
        .iter()
        .copied()
        .filter(|&p| p != 0)
        .min()
        .unwrap_or(0) as usize;
    let mut slots: Vec<(u16, usize)> = Vec::new();
    for (j, &p) in pointers.iter().enumerate() {
        if p != 0 {
            slots.push((base + j as u16, p as usize - global_base));
        }
    }
    for w in slots.windows(2) {
        if w[1].1 <= w[0].1 {
            return err(format!(
                "mission pointer table not monotonic at command {}",
                w[1].0
            ));
        }
    }
    let mut coverage = ScrCoverage {
        file_bytes: data.len(),
        pointer_bytes: MISSION_POINTERS * 2 + 8,
        ..Default::default()
    };
    let commands = walk_commands(script, &slots, script_len, &mut coverage);
    coverage.command_bytes = script_len;
    Ok(MissionScr {
        base_command_count: base,
        unk1,
        unk2,
        commands,
        coverage,
    })
}

/// Parse either container layout. The main layout is tried first (it is
/// the larger, fixed-size one); a file matching neither is an error
/// with both failures named — never a forced fit.
pub fn parse(data: &[u8]) -> Result<Scr> {
    match parse_main(data) {
        Ok(m) => Ok(Scr::Main(m)),
        Err(main_err) => match parse_mission(data) {
            Ok(m) => Ok(Scr::Mission(m)),
            Err(mission_err) => err(format!(
                "neither SCR layout fits: main ({}) / mission ({})",
                main_err.0, mission_err.0
            )),
        },
    }
}
