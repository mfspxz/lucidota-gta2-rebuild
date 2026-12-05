//! m5_probe10: tick bookkeeping around a kh1 standalone run.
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
    let d = district::load(&root, "bil").unwrap();
    let block = d.script_block().to_vec();
    let mut vm = Vm::new(&d.main, &block);
    for m in district::load_missions(&root, "bil").unwrap() {
        vm.add_mission(m.key.clone(), &m.mission, m.script_block());
    }
    let mut world = World::new();
    world.zones = zones_of(&d);
    let setup = vm.run_sweep(&mut world, 0);
    println!("after sweep: tick={}", world.tick);
    if let Some(gta2_engine::vm::ThreadEnd::LevelStart) = &setup.end {
        let start = setup.final_pc.unwrap_or(0);
        let rep = vm.run_thread(&mut world, start, 2_000_000, 0);
        println!("after main thread: tick={} steps={}", world.tick, rep.steps);
    }
    let before = world.audio_log.len();
    let reps = vm.run_mission_standalone(&mut world, "bil_kh1.scr", 2_000_000, 0, 1_000_000);
    println!(
        "after kh1: tick={} sweep_steps={} run_steps={}",
        world.tick,
        reps[0].steps,
        reps.get(1).map(|r| r.steps).unwrap_or(0)
    );
    for l in &world.audio_log[before..] {
        println!("  {l}");
    }
}
