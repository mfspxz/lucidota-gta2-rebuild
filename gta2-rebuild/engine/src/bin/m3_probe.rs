//! m3_probe: M3 design probe. Scans every script (district mains,
//! all missions, other mains) and reports operand statistics for
//! DELAY / DELAY_HERE and the M2 sim-condition family, plus the
//! field census of the spawn/declaration schemas the simulation
//! will key entity state on.
//!
//! Usage: m3_probe [names...]  (default: the built-in target set)
//! Output: per-name var1/var2 value histograms for TWO_PARAMS
//! records, decoded summaries for a sample of sites, and full
//! decoded field dumps for rect/six-param records.

use std::collections::BTreeMap;
use std::path::PathBuf;

use gta2::disasm;
use gta2::opcodes;
use gta2::payloads;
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

struct Site {
    file: String,
    cmd: Command,
    block: Vec<u8>,
}

fn collect() -> Vec<(String, Vec<Command>, Vec<u8>)> {
    let root = gta2_engine::district::game_root();
    let data = root.join("App_Executables").join("data");
    let mut out: Vec<(String, Vec<Command>, Vec<u8>)> = Vec::new();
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
                let block = bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES].to_vec();
                out.push((fname, m.commands, block));
            }
            Ok(Scr::Mission(m)) => {
                let block = bytes[8 + gta2::scr::MISSION_POINTERS * 2..].to_vec();
                out.push((fname, m.commands, block));
            }
            Err(_) => {}
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let default_targets = [
        "DELAY", "DELAY_HERE",
        "IS_CAR_WRECKED", "IS_CHAR_IN_CAR", "IS_CHAR_IN_MODEL", "IS_CHAR_IN_ANY_CAR",
        "HAS_CHAR_DIED", "CHECK_HEALTH", "CHECK_CAR_DAMAGE", "IS_CHAR_OBJ_PASS",
        "IS_CAR_IN_BLOCK", "CHECK_CAR_MODEL", "CHECK_CAR_REMAP", "IS_ITEM_ONSCREEN",
        "IS_CHAR_FIRE_ONSCREEN", "IS_CHAR_IN_GANG", "CHECK_NUM_ALIVE", "HAS_CAR_WEAPON",
        "IS_CHAR_IN_ZONE", "IS_CHAR_HORN", "CHECK_MAX_PASS", "IS_TRAILER_ATT",
        "IS_CAR_ON_TRAIL", "SPOTTED_PLAYER", "IS_GROUP_IN_CAR", "BEEN_PUNCHED_BY",
        "IS_CAR_CRUSHED", "CHECK_HEADS", "CHECK_DEATH_ARR", "CHECK_BONUS1",
        "CHECK_BONUS2", "CHECK_BONUS3", "MODEL_CHECK", "CARBOMB_ACTIVE",
        "WEAP_HIT_CAR", "ANY_WEAPON_HIT_CAR", "IS_BUS_FULL",
        "LOCATE_CHAR_ANY", "LOCATE_CHAR_ONFOOT", "LOCATE_CHAR_BY_CAR",
        "LOC_SECOND_CHAR", "LOC_SEC_CHAR_CAR", "LOC_SEC_CHAR_ANY", "CAR_IN_AREA",
    ];
    let targets: Vec<&str> = if args.is_empty() {
        default_targets.to_vec()
    } else {
        args.iter().map(|s| s.as_str()).collect()
    };
    let scripts = collect();
    println!("scripts scanned: {}", scripts.len());

    // ---- spawn/declaration schema census (fields available) ----
    let mut schema_seen: BTreeMap<String, String> = BTreeMap::new();
    for code in 0..450u16 {
        let Some(n) = opcodes::command_name(code) else { continue };
        if n.contains("_DEC") || n.starts_with("CREATE_") || n == "PLAYER_PED" {
            if let Some(s) = payloads::payload_schema(code) {
                let fields: Vec<String> = s
                    .fields
                    .iter()
                    .map(|f| format!("{}@{}:{}", f.name, f.offset, f.size))
                    .collect();
                schema_seen
                    .entry(n.to_string())
                    .or_insert_with(|| fields.join(" "));
            }
        }
    }
    println!("\n== spawn schema fields ==");
    for (n, f) in &schema_seen {
        println!("{n}: {f}");
    }

    // ---- per-target operand statistics ----
    for t in &targets {
        let mut sites: Vec<Site> = Vec::new();
        for (fname, cmds, block) in &scripts {
            for c in cmds {
                if name_of(c) == *t {
                    sites.push(Site {
                        file: fname.clone(),
                        cmd: c.clone(),
                        block: block.clone(),
                    });
                }
            }
        }
        if sites.is_empty() {
            println!("\n== {t}: 0 sites ==");
            continue;
        }
        let schema = payloads::payload_schema(sites[0].cmd.type_code);
        let ssize = schema.map(|s| s.size).unwrap_or(0);
        println!(
            "\n== {t}: {} sites, schema size {} ==",
            sites.len(),
            ssize
        );
        if ssize == 4 {
            let mut v1: BTreeMap<u16, usize> = BTreeMap::new();
            let mut v2: BTreeMap<i16, usize> = BTreeMap::new();
            for s in &sites {
                let pl = payload(&s.block, &s.cmd);
                *v1.entry(u16_at(pl, 0)).or_insert(0) += 1;
                *v2.entry(u16_at(pl, 2) as i16).or_insert(0) += 1;
            }
            fn top<K: std::fmt::Display>(m: &BTreeMap<K, usize>, n: usize) -> String {
                let mut v: Vec<_> = m.iter().collect();
                v.sort_by_key(|(_, c)| std::cmp::Reverse(**c));
                v.iter()
                    .take(n)
                    .map(|(k, c)| format!("{k}x{c}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
            println!("  var1 distinct {} top: {}", v1.len(), top(&v1, 8));
            println!("  var2 distinct {} top: {}", v2.len(), top(&v2, 8));
        }
        for s in sites.iter().take(4) {
            let text = disasm::disassemble_command(&s.block, &s.cmd)
                .unwrap_or_else(|_| name_of(&s.cmd));
            println!("  {} #{}: {}", s.file, s.cmd.index, text);
        }
    }
}
