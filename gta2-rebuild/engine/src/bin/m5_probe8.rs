//! m5_probe8: which missions register sound objects at rest
//! (beyond their district main's DECSET set)?
use gta2_engine::district;
use gta2_engine::vm::Vm;
use gta2_engine::world::World;

fn zones_of(d: &district::District) -> Vec<gta2_engine::world::ZoneRect> {
    d.gmp
        .zones
        .iter()
        .map(|z| gta2_engine::world::ZoneRect {
            name: z.name.clone(),
            zone_type: z.zone_type,
            x: z.x as i32,
            y: z.y as i32,
            w: z.w as i32,
            h: z.h as i32,
        })
        .collect()
}

fn main() {
    let root = district::game_root();
    for name in ["bil", "ste", "wil"] {
        let d = district::load(&root, name).unwrap();
        let block = d.script_block().to_vec();
        let mut vm = Vm::new(&d.main, &block);
        for m in district::load_missions(&root, name).unwrap() {
            vm.add_mission(m.key.clone(), &m.mission, m.script_block());
        }
        let mut world = World::new();
        world.zones = zones_of(&d);
        let setup = vm.run_sweep(&mut world, 0);
        if let Some(gta2_engine::vm::ThreadEnd::LevelStart) = &setup.end {
            let start = setup.final_pc.unwrap_or(0);
            vm.run_thread(&mut world, start, 2_000_000, 0);
        }
        println!("{name} main: {} sounds", world.sounds.len());
        let keys = vm.mission_keys();
        for key in &keys {
            let before = world.audio_log.len();
            vm.run_mission_standalone(&mut world, key, 2_000_000, 0, 1_000_000);
            let new: Vec<&String> = world.audio_log[before..]
                .iter()
                .filter(|l| l.contains(" create ") || l.contains(" vocal "))
                .collect();
            if !new.is_empty() {
                println!("{name}/{key}: +{} audio events", new.len());
                for l in new.iter().take(6) {
                    println!("    {l}");
                }
            }
        }
    }
}
