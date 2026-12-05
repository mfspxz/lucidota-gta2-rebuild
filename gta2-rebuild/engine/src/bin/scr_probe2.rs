//! scr_probe2: LAUNCH_MISSION / phone-template operand census
//! across all 109 corpus scripts.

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

fn field(cmd: &Command, block: &[u8], want: &str) -> Option<String> {
    let schema = payloads::payload_schema(cmd.type_code)?;
    let payload = &block[cmd.offset + 8..cmd.offset + cmd.len];
    let values = disasm::decode_payload(schema, payload).ok()?;
    for (f, v) in schema.fields.iter().zip(values.iter()) {
        if f.name == want {
            return Some(format!("{v:?}"));
        }
    }
    None
}

fn walk(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p
            .extension()
            .map(|x| x.to_string_lossy().to_lowercase() == "scr")
            .unwrap_or(false)
        {
            out.push(p);
        }
    }
}

fn main() {
    let root = gta2_engine::district::game_root();
    let data = root.join("App_Executables").join("data");
    let mut files = Vec::new();
    walk(&data, &mut files);
    files.sort();
    for f in files {
        let bytes = std::fs::read(&f).unwrap();
        let parsed = gta2::scr::parse(&bytes).unwrap();
        let (cmds, block, strings): (Vec<Command>, Vec<u8>, BTreeMap<u32, String>) = match &parsed {
            Scr::Main(m) => {
                let start = gta2::scr::MAIN_POINTERS * 2;
                (
                    m.commands.clone(),
                    bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES].to_vec(),
                    m.strings.iter().map(|s| (s.id, s.value.clone())).collect(),
                )
            }
            Scr::Mission(m) => (
                m.commands.clone(),
                bytes[8 + gta2::scr::MISSION_POINTERS * 2..].to_vec(),
                BTreeMap::new(),
            ),
        };
        let rel = f
            .strip_prefix(&data)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        for c in &cmds {
            let n = name_of(c);
            if n == "LAUNCH_MISSION" {
                let v1 = field(c, &block, "var1").unwrap_or_default();
                let resolved = v1
                    .parse::<u32>()
                    .ok()
                    .and_then(|id| strings.get(&id))
                    .cloned()
                    .unwrap_or_default();
                println!("{rel} #{} LAUNCH_MISSION var1={v1} string={resolved:?}", c.index);
            } else if n == "DO_EASY_PHONE" || n == "PHONE_TEMPLATE" {
                let m1 = field(c, &block, "mission1").unwrap_or_default();
                let m2 = field(c, &block, "mission2").unwrap_or_default();
                println!("{rel} #{} {n} mission1={m1} mission2={m2}", c.index);
            }
        }
    }
}
