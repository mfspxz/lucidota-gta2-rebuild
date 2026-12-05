//! m5_probe4: what lives at indices 1155..1165 in bil_rh2.scr?
use gta2_engine::district;
use gta2_engine::vm::Program;
fn main() {
    let root = district::game_root();
    let ms = district::load_missions(&root, "bil").unwrap();
    let m = ms.iter().find(|m| m.key == "bil_rh2.scr").unwrap();
    let blk = m.script_block();
    let p = Program::from_mission(&m.mission, blk);
    for c in m.mission.commands.iter() {
        if (1155..=1165).contains(&c.index) || (1240..=1247).contains(&c.index) {
            println!("#{} type={} :: {}", c.index, c.type_code, p.summary(c));
        }
    }
}
