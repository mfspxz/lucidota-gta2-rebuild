//! m5_probe2: disassembly window around SOUND records in bil_kh2
//! + header fields, to understand what a SOUND record really is.
use gta2_engine::district;
use gta2_engine::vm::Program;

fn main() {
    let root = district::game_root();
    let ms = district::load_missions(&root, "bil").unwrap();
    let m = ms.iter().find(|m| m.key == "bil_kh2.scr").unwrap();
    let blk = m.script_block();
    let p = Program::from_mission(&m.mission, blk);
    for c in m.mission.commands.iter() {
        if (1188..=1200).contains(&c.index) {
            println!(
                "#{} type={} len={} next={} ret={} :: {}",
                c.index,
                c.type_code,
                c.len,
                c.cmd_next,
                c.return_value,
                p.summary(c)
            );
        }
    }
    // Also: how many DECSET/CREATE_SOUND in this mission, and do
    // their payloads parse sanely?
    for c in m.mission.commands.iter() {
        if c.type_code == 327 || c.type_code == 328 {
            println!("decl #{} {}", c.index, p.summary(c));
        }
    }
}
