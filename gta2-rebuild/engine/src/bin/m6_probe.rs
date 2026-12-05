//! m6_probe: FINISH_LEVEL site census + input-condition census.
//!
//! For every main script in data/ (districts, MP variants, bonus
//! maps) and every mission: locate FINISH_LEVEL commands and
//! print the preceding commands (the guard structure), and count
//! the input-owned sim-conditions (horn / firing / punches).

use std::path::PathBuf;

use gta2_engine::district;
use gta2_engine::vm::{name_of, Program, Vm};

fn context(prog: &Program, idx: u16, back: usize) -> Vec<String> {
    // Walk the cmd_next chain backwards is not possible; instead
    // list the `back` commands with the largest indices below idx
    // in the same function region (index order approximates the
    // layout the compiler emitted).
    let mut idxs: Vec<u16> = prog.commands.keys().copied().filter(|i| *i < idx).collect();
    idxs.sort_unstable();
    idxs.iter()
        .rev()
        .take(back)
        .rev()
        .map(|i| {
            let c = &prog.commands[i];
            format!("#{i} {}", name_of(c.type_code))
        })
        .collect()
}

fn scan_main(label: &str, prog: &Program) {
    let input_conds = [
        "IS_CHAR_HORN",
        "IS_CHAR_FIRING_AREA",
        "IS_CHAR_FIRE_ONSCREEN",
        "PUNCHED_SOMEONE",
        "BEEN_PUNCHED_BY",
        "GET_LAST_PUNCHED",
    ];
    let mut counts: Vec<(String, usize)> = Vec::new();
    for (idx, cmd) in &prog.commands {
        let n = name_of(cmd.type_code);
        if n == "FINISH_LEVEL" {
            println!("FINISH_LEVEL {label} #{idx}");
            for line in context(prog, *idx, 14) {
                println!("    {line}");
            }
        }
        if input_conds.contains(&n.as_str()) {
            let e = counts.iter_mut().find(|(k, _)| *k == n);
            match e {
                Some((_, v)) => *v += 1,
                None => counts.push((n, 1)),
            }
        }
    }
    for (k, v) in counts {
        println!("INPUTCOND {label} {k} x{v}");
    }
}

fn main() {
    let root = district::game_root();
    let data_dir = root.join("App_Executables").join("data");
    // District mains + missions.
    for name in ["bil", "ste", "wil"] {
        let d = district::load(&root, name).unwrap();
        let block = d.script_block().to_vec();
        let vm = Vm::new(&d.main, &block);
        scan_main(&format!("{name}.scr"), vm.main_program());
        for m in district::load_missions(&root, name).unwrap() {
            let mut vm2 = Vm::new(&d.main, &block);
            vm2.add_mission(m.key.clone(), &m.mission, m.script_block());
            let prog = vm2.mission_program(&m.key).unwrap().clone();
            scan_main(&m.key, &prog);
        }
    }
    // Other mains in data/ (MP variants, bonus, test).
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&data_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .map(|x| x.to_string_lossy().to_lowercase() == "scr")
                .unwrap_or(false)
        })
        .collect();
    paths.sort();
    for path in paths {
        let fname = path.file_name().unwrap().to_string_lossy().to_lowercase();
        if ["bil.scr", "ste.scr", "wil.scr"].contains(&fname.as_str()) {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let parsed = gta2::scr::parse(&bytes).unwrap();
        if let gta2::scr::Scr::Main(main) = parsed {
            let start = gta2::scr::MAIN_POINTERS * 2;
            let block = bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES].to_vec();
            let prog = Program::from_main(&main, &block);
            scan_main(&fname, &prog);
        }
    }
}
