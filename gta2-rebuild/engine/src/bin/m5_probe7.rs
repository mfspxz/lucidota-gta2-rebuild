//! m5_probe7: disassemble bil_kh2 around the #1299 stall and
//! around the first CREATE_SOUND (#1534).
use gta2_engine::district;
use gta2_engine::vm::Program;

fn main() {
    let root = district::game_root();
    for m in district::load_missions(&root, "bil").unwrap() {
        if m.key == "bil_kh2.scr" {
            let prog = Program::from_mission(&m.mission, m.script_block());
            for (lo, hi) in [(1288u16, 1312u16), (1528, 1542), (1188, 1200)] {
                println!("--- commands {lo}..{hi}");
                for i in lo..hi {
                    if let Some(cmd) = prog.commands.get(&i) {
                        println!("#{} {}", i, prog.summary(cmd));
                    }
                }
            }
        }
    }
}
