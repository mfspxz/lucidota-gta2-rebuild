//! scr_probe4: disassembly window for any corpus script.
//! Usage: scr_probe4 <file-substring> <index> [radius]

use gta2::disasm;
use gta2::scr::Scr;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let want = &args[0];
    let idx: u16 = args[1].parse().unwrap();
    let radius: u16 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(8);
    let root = gta2_engine::district::game_root();
    let data = root.join("App_Executables").join("data");
    let mut stack = vec![data];
    let mut found = None;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.to_string_lossy().contains(want.as_str()) {
                found = Some(p);
            }
        }
    }
    let path = found.expect("file not found");
    let bytes = std::fs::read(&path).unwrap();
    let parsed = gta2::scr::parse(&bytes).unwrap();
    let (cmds, block): (Vec<gta2::scr::Command>, &[u8]) = match &parsed {
        Scr::Main(m) => {
            let start = gta2::scr::MAIN_POINTERS * 2;
            (
                m.commands.clone(),
                &bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES],
            )
        }
        Scr::Mission(m) => (
            m.commands.clone(),
            &bytes[8 + gta2::scr::MISSION_POINTERS * 2..],
        ),
    };
    println!("-- {} around #{idx}", path.display());
    for c in &cmds {
        if c.index + radius >= idx && c.index <= idx + radius {
            let mark = if c.index == idx { ">>" } else { "  " };
            let text = disasm::disassemble_command(block, c).unwrap_or_else(|_| "?".into());
            println!("{mark} {text}   [next={}]", c.cmd_next);
        }
    }
}
