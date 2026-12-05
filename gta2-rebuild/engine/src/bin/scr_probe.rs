//! scr_probe: M2 design probe (temporary tooling, kept for the
//! receipt trail). Prints execution-context disassembly around
//! thread/mission commands in the district mains, the mains'
//! string tables, and a per-mission-file summary.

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

fn block_of_main(bytes: &[u8]) -> &[u8] {
    let start = gta2::scr::MAIN_POINTERS * 2;
    &bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES]
}

fn mission_block(bytes: &[u8]) -> &[u8] {
    &bytes[8 + gta2::scr::MISSION_POINTERS * 2..]
}

fn show_window(cmds: &BTreeMap<u16, &Command>, block: &[u8], at: u16, lo: i32, hi: i32) {
    for i in lo..=hi {
        let idx = (at as i32 + i) as u16;
        if let Some(c) = cmds.get(&idx) {
            let text = disasm::disassemble_command(block, c)
                .unwrap_or_else(|_| format!("#{} {}", c.index, name_of(c)));
            println!("    {}{}", if i == 0 { ">> " } else { "   " }, text);
        }
    }
}

fn main() {
    let root = gta2_engine::district::game_root();
    let data = root.join("App_Executables").join("data");
    let targets = [
        "START_EXEC",
        "WHILE_EXEC",
        "CREATE_THREAD",
        "LAUNCH_MISSION",
        "DECLARE_MISSION",
        "DELAY",
        "DELAY_HERE",
        "STOP_EXEC",
        "ENABLE_THREAD",
        "DISABLE_THREAD",
        "LEVELSTART",
        "FUNCTION",
        "WHILE",
        "DO_WHILE",
        "FOR_LOOP",
    ];
    for district in ["ste", "wil"] {
        let path = std::fs::read_dir(&data)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .map(|n| n.to_string_lossy().to_lowercase() == format!("{district}.scr"))
                    .unwrap_or(false)
            })
            .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let Scr::Main(main) = gta2::scr::parse(&bytes).unwrap() else {
            panic!("not main");
        };
        let block = block_of_main(&bytes);
        let cmds: BTreeMap<u16, &Command> = main.commands.iter().map(|c| (c.index, c)).collect();
        println!("=== {district}: {} commands, {} strings", main.commands.len(), main.strings.len());
        for s in &main.strings {
            println!("  string id={} type={} {:?}", s.id, s.data_type, s.value);
        }
        for c in &main.commands {
            let n = name_of(c);
            if targets.contains(&n.as_str()) {
                println!("  -- {n} at #{} (cmd_next {})", c.index, c.cmd_next);
                show_window(&cmds, block, c.index, -4, 6);
            }
        }
        // Mission files for this district.
        let mdir = data.join(district);
        let mut files: Vec<PathBuf> = std::fs::read_dir(&mdir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .map(|e| e.to_string_lossy().to_lowercase() == "scr")
                    .unwrap_or(false)
            })
            .collect();
        files.sort();
        for f in files {
            let mb = std::fs::read(&f).unwrap();
            match gta2::scr::parse(&mb) {
                Ok(Scr::Mission(m)) => {
                    let mblock = mission_block(&mb);
                    let mut hist: BTreeMap<String, usize> = BTreeMap::new();
                    for c in &m.commands {
                        *hist.entry(name_of(c)).or_insert(0) += 1;
                    }
                    let first: Vec<String> = m
                        .commands
                        .iter()
                        .take(3)
                        .map(|c| {
                            disasm::disassemble_command(mblock, c)
                                .unwrap_or_else(|_| name_of(c))
                        })
                        .collect();
                    println!(
                        "  mission {}: base={} unk1={} cmds={} first=[{}]",
                        f.file_name().unwrap().to_string_lossy(),
                        m.base_command_count,
                        m.unk1,
                        m.commands.len(),
                        first.join(" | ")
                    );
                    let interesting: Vec<String> = hist
                        .iter()
                        .filter(|(k, _)| {
                            matches!(
                                k.as_str(),
                                "MISSIONSTART"
                                    | "MISSIONEND"
                                    | "FINISH_MISSION"
                                    | "LAUNCH_MISSION"
                                    | "WHILE_EXEC"
                                    | "CREATE_THREAD"
                                    | "START_EXEC"
                            )
                        })
                        .map(|(k, v)| format!("{k}x{v}"))
                        .collect();
                    println!("    interesting: {}", interesting.join(", "));
                }
                Ok(Scr::Main(_)) => println!("  mission {}: PARSED AS MAIN", f.display()),
                Err(e) => println!("  mission {}: ERR {}", f.display(), e.0),
            }
        }
    }
}
