//! M6 probe 8 (diagnostic): dump bil_re2's poll-loop region —
//! which varnames its IS_CHAR_HORN sites read, and what other
//! conditions share the loop. Also ste_se1's horn sites.
use gta2_engine::district;
use gta2_engine::vm::{name_of, Vm};

fn main() {
    let root = district::game_root();
    for (dist, key) in [("bil", "bil_re2.scr"), ("ste", "ste_se1.scr"), ("bil", "bil_km1.scr")] {
        let d = district::load(&root, dist).unwrap();
        let block = d.script_block().to_vec();
        let mut vm = Vm::new(&d.main, &block);
        for m in district::load_missions(&root, dist).unwrap() {
            vm.add_mission(m.key.clone(), &m.mission, m.script_block());
        }
        let prog = vm.mission_program(key).unwrap();
        println!("=== {key} ({} commands) ===", prog.commands.len());
        // All IS_CHAR_HORN sites with varname.
        for (pc, cmd) in &prog.commands {
            if name_of(cmd.type_code) == "IS_CHAR_HORN" {
                let pl = prog.payload(cmd);
                let var = u16::from_le_bytes([pl[0], pl[1]]);
                println!("  IS_CHAR_HORN at #{pc} varname={var}");
            }
        }
    }
    // re2 loop region dump.
    let d = district::load(&root, "bil").unwrap();
    let block = d.script_block().to_vec();
    let mut vm = Vm::new(&d.main, &block);
    for m in district::load_missions(&root, "bil").unwrap() {
        vm.add_mission(m.key.clone(), &m.mission, m.script_block());
    }
    let prog = vm.mission_program("bil_re2.scr").unwrap();
    println!("=== bil_re2 commands 1150..1450 ===");
    for pc in 1150..1450u16 {
        if let Some(cmd) = prog.commands.get(&pc) {
            let pl = prog.payload(cmd);
            let v0 = if pl.len() >= 2 {
                u16::from_le_bytes([pl[0], pl[1]]).to_string()
            } else {
                "-".to_string()
            };
            println!("  #{pc} {} var0={v0} payload={pl:02x?}", name_of(cmd.type_code));
        }
    }
}
