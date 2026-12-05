//! m3_probe2: second M3 design probe — context questions the first
//! probe left open:
//!  * DELAY / DELAY_HERE linkage: does the record feed an IF_JUMP
//!    (condition shape) or sit in open thread flow (block shape)?
//!  * Group commands (ADD_GROUP / ADD_CHAR_TO_GROUP / MAKE_LEADER /
//!    REMOVE_CHAR) operand samples in context.
//!  * SETUP_MODEL_CHECK / MODEL_CHECK context in bil_rm1.
//!  * CAR_DEC / CREATE_CAR trailer_id value distribution.
//!  * BONUS_DECLARE / START_BONUS1 operand samples.

use std::collections::BTreeMap;
use std::path::PathBuf;

use gta2::disasm;
use gta2::opcodes;
use gta2::scr::{Command, Scr};

fn name_of(c: &Command) -> String {
    opcodes::command_name(c.type_code)
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("type_{}", c.type_code))
}

fn payload<'a>(block: &'a [u8], cmd: &Command) -> &'a [u8] {
    let start = cmd.offset + 8;
    let end = cmd.offset + cmd.len;
    if start > end || end > block.len() {
        return &[];
    }
    &block[start..end]
}

fn u16_at(b: &[u8], off: usize) -> u16 {
    if b.len() >= off + 2 {
        u16::from_le_bytes([b[off], b[off + 1]])
    } else {
        0
    }
}

fn main() {
    let root = gta2_engine::district::game_root();
    let data = root.join("App_Executables").join("data");
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&data) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if let Ok(rd2) = std::fs::read_dir(&p) {
                    for e2 in rd2.flatten() {
                        paths.push(e2.path());
                    }
                }
            } else {
                paths.push(p);
            }
        }
    }
    paths.sort();
    let mut scripts: Vec<(String, Vec<Command>, Vec<u8>)> = Vec::new();
    for p in paths {
        if p.extension()
            .map(|x| x.to_string_lossy().to_lowercase() != "scr")
            .unwrap_or(true)
        {
            continue;
        }
        let Ok(bytes) = std::fs::read(&p) else { continue };
        let fname = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        match gta2::scr::parse(&bytes) {
            Ok(Scr::Main(m)) => {
                let start = gta2::scr::MAIN_POINTERS * 2;
                scripts.push((
                    fname,
                    m.commands,
                    bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES].to_vec(),
                ));
            }
            Ok(Scr::Mission(m)) => {
                scripts.push((
                    fname,
                    m.commands,
                    bytes[8 + gta2::scr::MISSION_POINTERS * 2..].to_vec(),
                ));
            }
            Err(_) => {}
        }
    }

    // DELAY linkage census.
    for t in ["DELAY", "DELAY_HERE"] {
        let mut next_names: BTreeMap<String, usize> = BTreeMap::new();
        let mut total = 0;
        for (_, cmds, _) in &scripts {
            let by_idx: BTreeMap<u16, &Command> = cmds.iter().map(|c| (c.index, c)).collect();
            for c in cmds {
                if name_of(c) == t {
                    total += 1;
                    let nn = by_idx
                        .get(&c.cmd_next)
                        .map(|n| name_of(n))
                        .unwrap_or_else(|| "?".into());
                    *next_names.entry(nn).or_insert(0) += 1;
                }
            }
        }
        println!("{t}: {total} sites, cmd_next targets: {next_names:?}");
    }

    // Group + model-check + bonus contexts.
    let ctx_targets = [
        "ADD_GROUP",
        "ADD_CHAR_TO_GROUP",
        "MAKE_LEADER",
        "REMOVE_CHAR",
        "SETUP_MODEL_CHECK",
        "PUT_CAR_ON_TRAILER",
    ];
    for (fname, cmds, block) in &scripts {
        let by_idx: BTreeMap<u16, &Command> = cmds.iter().map(|c| (c.index, c)).collect();
        for c in cmds {
            let n = name_of(c);
            if ctx_targets.contains(&n.as_str()) {
                let pl = payload(block, c);
                println!(
                    "{fname} #{} {n} var1={} var2={} (next {})",
                    c.index,
                    u16_at(pl, 0),
                    u16_at(pl, 2) as i16,
                    by_idx
                        .get(&c.cmd_next)
                        .map(|x| name_of(x))
                        .unwrap_or_default()
                );
            }
        }
    }

    // MODEL_CHECK context in bil_rm1: print the window around each.
    for (fname, cmds, block) in &scripts {
        if fname != "bil_rm1.scr" {
            continue;
        }
        let by_idx: BTreeMap<u16, &Command> = cmds.iter().map(|c| (c.index, c)).collect();
        for c in cmds {
            if name_of(c) == "MODEL_CHECK" {
                println!("--- MODEL_CHECK window at #{} ---", c.index);
                for i in -6i32..=6 {
                    let idx = (c.index as i32 + i) as u16;
                    if let Some(cc) = by_idx.get(&idx) {
                        let text = disasm::disassemble_command(block, cc)
                            .unwrap_or_else(|_| name_of(cc));
                        println!("  {}{}", if i == 0 { ">> " } else { "   " }, text);
                    }
                }
            }
        }
    }

    // trailer_id distribution on car declarations.
    let mut tids: BTreeMap<u16, usize> = BTreeMap::new();
    let mut total_cars = 0usize;
    for (_, cmds, block) in &scripts {
        for c in cmds {
            let n = name_of(c);
            if n.contains("CAR_DEC") || n.starts_with("CREATE_CAR") || n.starts_with("CREATE_GANG_CAR") || n.contains("PARKED_CAR") {
                if let Some(schema) = gta2::payloads::payload_schema(c.type_code) {
                    if let Ok(values) = disasm::decode_payload(schema, payload(block, c)) {
                        for (f, v) in schema.fields.iter().zip(values.iter()) {
                            if f.name == "trailer_id" {
                                if let disasm::FieldValue::U16(t) = v {
                                    *tids.entry(*t).or_insert(0) += 1;
                                    total_cars += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!("car declarations with trailer_id field: {total_cars}; trailer_id values: {tids:?}");
}
