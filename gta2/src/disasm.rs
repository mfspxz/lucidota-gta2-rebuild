//! SCR payload decoding, disassembly, and re-assembly.
//!
//! A command record is an 8-byte header (parsed by `scr`) plus a
//! payload whose layout is given by `payloads::PAYLOAD_SCHEMAS`.
//! Decoding reads every field of the schema; encoding writes the
//! decoded values back. Because the schema fields cover the payload
//! exactly (see `payloads`), decode → encode is byte-exact — the
//! corpus test proves it for all 43,769 records in the 109 shipped
//! scripts, and block-level re-assembly reproduces every script
//! block byte-for-byte.
//!
//! The disassembly text format is this crate's own (one line per
//! command: index, name, then `field=value` pairs); the re-assembler
//! consumes the decoded representation, not the text.

use crate::payloads::{payload_schema, FieldKind, PayloadSchema};
use crate::scr::{Command, MainScr, MissionScr};

/// One decoded field value, aligned with `PayloadSchema::fields`.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    U8(u8),
    I8(i8),
    U16(u16),
    I16(i16),
    U32(u32),
    I32(i32),
    /// SCR_f fixed-point, raw units of 1/16384.
    Fixed(i32),
    /// IEEE-754 single precision as raw bits.
    F32(u32),
    Bytes(Vec<u8>),
    /// Extracted bitfield value (the storage unit is also carried by
    /// its covering `Bytes` field).
    Bits(u32),
}

fn err<T>(msg: String) -> Result<T, String> {
    Err(msg)
}

/// Decode one command payload per its schema.
pub fn decode_payload(schema: &PayloadSchema, payload: &[u8]) -> Result<Vec<FieldValue>, String> {
    if payload.len() != schema.size as usize {
        return err(format!(
            "{} payload is {} bytes, schema says {}",
            schema.name,
            payload.len(),
            schema.size
        ));
    }
    let mut values = Vec::with_capacity(schema.fields.len());
    for f in schema.fields {
        let off = f.offset as usize;
        let v = match f.kind {
            FieldKind::U8 => FieldValue::U8(payload[off]),
            FieldKind::I8 => FieldValue::I8(payload[off] as i8),
            FieldKind::U16 => FieldValue::U16(u16::from_le_bytes([payload[off], payload[off + 1]])),
            FieldKind::I16 => {
                FieldValue::I16(i16::from_le_bytes([payload[off], payload[off + 1]]))
            }
            FieldKind::U32 => FieldValue::U32(u32::from_le_bytes([
                payload[off],
                payload[off + 1],
                payload[off + 2],
                payload[off + 3],
            ])),
            FieldKind::I32 => FieldValue::I32(i32::from_le_bytes([
                payload[off],
                payload[off + 1],
                payload[off + 2],
                payload[off + 3],
            ])),
            FieldKind::Fixed => FieldValue::Fixed(i32::from_le_bytes([
                payload[off],
                payload[off + 1],
                payload[off + 2],
                payload[off + 3],
            ])),
            FieldKind::F32 => FieldValue::F32(u32::from_le_bytes([
                payload[off],
                payload[off + 1],
                payload[off + 2],
                payload[off + 3],
            ])),
            FieldKind::Bytes => FieldValue::Bytes(payload[off..off + f.size as usize].to_vec()),
            FieldKind::Bits { bit_offset, bits } => {
                let width = unit_width(schema, f.offset).unwrap_or(2);
                let mut unit: u32 = 0;
                for i in 0..width {
                    unit |= (payload[off + i] as u32) << (8 * i);
                }
                let mask = if bits >= 32 { u32::MAX } else { (1u32 << bits) - 1 };
                FieldValue::Bits((unit >> bit_offset) & mask)
            }
        };
        values.push(v);
    }
    Ok(values)
}

/// Width in bytes of the storage unit holding the bitfield at
/// `offset` — the size of the covering Bytes field at that offset.
fn unit_width(schema: &PayloadSchema, offset: u16) -> Option<usize> {
    schema
        .fields
        .iter()
        .find(|f| f.kind == FieldKind::Bytes && f.offset == offset)
        .map(|f| f.size as usize)
}

/// Encode decoded values back into a payload. Fields are written in
/// schema order; overlapping union views and bitfield units hold the
/// same source bytes by construction, so writes agree.
pub fn encode_payload(schema: &PayloadSchema, values: &[FieldValue]) -> Result<Vec<u8>, String> {
    if values.len() != schema.fields.len() {
        return err(format!(
            "{}: {} values for {} fields",
            schema.name,
            values.len(),
            schema.fields.len()
        ));
    }
    let mut out = vec![0u8; schema.size as usize];
    for (f, v) in schema.fields.iter().zip(values.iter()) {
        let off = f.offset as usize;
        match (f.kind, v) {
            (FieldKind::U8, FieldValue::U8(x)) => out[off] = *x,
            (FieldKind::I8, FieldValue::I8(x)) => out[off] = *x as u8,
            (FieldKind::U16, FieldValue::U16(x)) => {
                out[off..off + 2].copy_from_slice(&x.to_le_bytes())
            }
            (FieldKind::I16, FieldValue::I16(x)) => {
                out[off..off + 2].copy_from_slice(&x.to_le_bytes())
            }
            (FieldKind::U32, FieldValue::U32(x)) => {
                out[off..off + 4].copy_from_slice(&x.to_le_bytes())
            }
            (FieldKind::I32, FieldValue::I32(x)) => {
                out[off..off + 4].copy_from_slice(&x.to_le_bytes())
            }
            (FieldKind::Fixed, FieldValue::Fixed(x)) => {
                out[off..off + 4].copy_from_slice(&x.to_le_bytes())
            }
            (FieldKind::F32, FieldValue::F32(x)) => {
                out[off..off + 4].copy_from_slice(&x.to_le_bytes())
            }
            (FieldKind::Bytes, FieldValue::Bytes(b)) => {
                if b.len() != f.size as usize {
                    return err(format!("field {} byte length mismatch", f.name));
                }
                out[off..off + b.len()].copy_from_slice(b);
            }
            (FieldKind::Bits { bit_offset, bits }, FieldValue::Bits(x)) => {
                let width = unit_width(schema, f.offset).unwrap_or(2);
                let mut unit: u32 = 0;
                for i in 0..width {
                    unit |= (out[off + i] as u32) << (8 * i);
                }
                let mask = if bits >= 32 { u32::MAX } else { (1u32 << bits) - 1 };
                unit = (unit & !(mask << bit_offset)) | ((x & mask) << bit_offset);
                for i in 0..width {
                    out[off + i] = (unit >> (8 * i)) as u8;
                }
            }
            _ => return err(format!("field {} kind/value mismatch", f.name)),
        }
    }
    Ok(out)
}

/// Human-readable form of one value.
pub fn format_value(v: &FieldValue) -> String {
    match v {
        FieldValue::U8(x) => x.to_string(),
        FieldValue::I8(x) => x.to_string(),
        FieldValue::U16(x) => x.to_string(),
        FieldValue::I16(x) => x.to_string(),
        FieldValue::U32(x) => x.to_string(),
        FieldValue::I32(x) => x.to_string(),
        FieldValue::Fixed(raw) => {
            let f = *raw as f64 / 16384.0;
            if f == f.trunc() {
                format!("{f:.1}")
            } else {
                format!("{f}")
            }
        }
        FieldValue::F32(bits) => format!("{}", f32::from_bits(*bits)),
        FieldValue::Bytes(b) => {
            let mut s = String::from("[");
            for (i, x) in b.iter().enumerate() {
                if i > 0 {
                    s.push(' ');
                }
                s.push_str(&format!("{x:02x}"));
            }
            s.push(']');
            s
        }
        FieldValue::Bits(x) => x.to_string(),
    }
}

/// Disassemble one command against its script block.
pub fn disassemble_command(block: &[u8], cmd: &Command) -> Result<String, String> {
    let schema = payload_schema(cmd.type_code)
        .ok_or_else(|| format!("no payload schema for type code {}", cmd.type_code))?;
    let payload = block
        .get(cmd.offset + 8..cmd.offset + cmd.len)
        .ok_or_else(|| "command payload overruns block".to_string())?;
    let values = decode_payload(schema, payload)?;
    let mut line = format!("{:04} {}", cmd.index, schema.name);
    for (f, v) in schema.fields.iter().zip(values.iter()) {
        line.push_str(&format!(" {}={}", f.name, format_value(v)));
    }
    Ok(line)
}

/// Disassemble a main script (block = the 65,536-byte script region).
pub fn disassemble_main(data: &[u8], m: &MainScr) -> Result<String, String> {
    let block = data
        .get(12000..12000 + 65536)
        .ok_or_else(|| "main script block overruns file".to_string())?;
    let mut out = format!("; main script — {} commands\n", m.commands.len());
    for cmd in &m.commands {
        out.push_str(&disassemble_command(block, cmd)?);
        out.push('\n');
    }
    Ok(out)
}

/// Disassemble a mission script (block follows the 8-byte header and
/// the 1,536-entry pointer table).
pub fn disassemble_mission(data: &[u8], m: &MissionScr) -> Result<String, String> {
    let block = data
        .get(3080..)
        .ok_or_else(|| "mission script block overruns file".to_string())?;
    let mut out = format!(
        "; mission script (base {}) — {} commands\n",
        m.base_command_count,
        m.commands.len()
    );
    for cmd in &m.commands {
        out.push_str(&disassemble_command(block, cmd)?);
        out.push('\n');
    }
    Ok(out)
}

/// Re-assemble a script block: copy the block, then re-encode every
/// command's payload from its decoded values. Container bytes
/// (pointer tables, prefixes, padding) are outside the block or
/// carried verbatim; equality with the original block is the
/// round-trip proof.
pub fn reassemble_block(block: &[u8], commands: &[Command]) -> Result<Vec<u8>, String> {
    let mut out = block.to_vec();
    for cmd in commands {
        let schema = payload_schema(cmd.type_code)
            .ok_or_else(|| format!("no payload schema for type code {}", cmd.type_code))?;
        let payload = block
            .get(cmd.offset + 8..cmd.offset + cmd.len)
            .ok_or_else(|| "command payload overruns block".to_string())?;
        let values = decode_payload(schema, payload)?;
        let encoded = encode_payload(schema, &values)?;
        out[cmd.offset + 8..cmd.offset + cmd.len].copy_from_slice(&encoded);
    }
    Ok(out)
}
