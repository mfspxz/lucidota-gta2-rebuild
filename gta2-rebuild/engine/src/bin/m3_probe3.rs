//! m3_probe3: do T.M.-BOOL commands that M2 classified as
//! recorded-op ever feed an IF_JUMP? (If yes, M2's executor left
//! the thread flag stale at those sites — a silent hole M3 must
//! close by evaluating them as conditions.)

use std::collections::BTreeMap;
use std::path::PathBuf;

use gta2::opcodes;
use gta2::scr::{Command, Scr};

fn name_of(c: &Command) -> String {
    opcodes::command_name(c.type_code)
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("type_{}", c.type_code))
}

fn main() {
    let targets = [
        "CAR_SUNK",
        "CHAR_ARRESTED",
        "CHECK_OBJ_MODEL",
        "PARK_FINISHED",
        "POINT_ONSCREEN",
        "GET_CAR_FROM_CRANE",
        "CAR_WRECK_IN_LOCATION",
        "EMERG_LIGHTS_ON",
        "GET_LAST_PUNCHED",
    ];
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
    let mut total: BTreeMap<String, usize> = BTreeMap::new();
    let mut feeding: BTreeMap<String, Vec<String>> = BTreeMap::new();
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
        let cmds: Vec<Command> = match gta2::scr::parse(&bytes) {
            Ok(Scr::Main(m)) => m.commands,
            Ok(Scr::Mission(m)) => m.commands,
            Err(_) => continue,
        };
        let by_idx: BTreeMap<u16, &Command> = cmds.iter().map(|c| (c.index, c)).collect();
        for c in &cmds {
            let n = name_of(c);
            if !targets.contains(&n.as_str()) {
                continue;
            }
            *total.entry(n.clone()).or_insert(0) += 1;
            let next = by_idx.get(&c.cmd_next).map(|x| name_of(x));
            let feeds = match next.as_deref() {
                Some("IF_JUMP") => true,
                Some("NOT") => by_idx
                    .get(&c.cmd_next)
                    .and_then(|nn| by_idx.get(&nn.cmd_next))
                    .map(|x| name_of(x) == "IF_JUMP")
                    .unwrap_or(false),
                _ => false,
            };
            if feeds {
                feeding
                    .entry(n.clone())
                    .or_default()
                    .push(format!("{fname}#{}", c.index));
            }
        }
    }
    for t in targets {
        println!(
            "{t}: {} sites, {} feeding IF_JUMP {:?}",
            total.get(t).copied().unwrap_or(0),
            feeding.get(t).map(|v| v.len()).unwrap_or(0),
            feeding.get(t).cloned().unwrap_or_default()
        );
    }
}
