//! m5_probe6: what does a staged bil_kh2 run register, at rest
//! and after unblocking its POINT_ONSCREEN stall with a camera?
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
    if let Some(gta2_engine::vm::ThreadEnd::LevelStart) = &setup.end {
        let start = setup.final_pc.unwrap_or(0);
        vm.run_thread(&mut world, start, 2_000_000, 0);
    }
    println!(
        "after main: sounds={} audio_log={}",
        world.sounds.len(),
        world.audio_log.len()
    );
    let (sweep, mut mr) = vm.mission_run_begin(&mut world, "bil_kh2.scr", 0).unwrap();
    println!(
        "sweep: sounds={} log={} end={:?}",
        world.sounds.len(),
        world.audio_log.len(),
        sweep.end
    );
    let rep = vm.mission_run_resume(&mut world, &mut mr, 2_000_000, 0, 1_000_000);
    println!(
        "at rest: sounds={} log={} steps={} end={:?} waiting={:?}",
        world.sounds.len(),
        world.audio_log.len(),
        rep.steps,
        mr.main_end(),
        mr.waiting_pcs()
    );
    for l in &world.audio_log {
        println!("  {l}");
    }
    // Unblock: camera over the POINT_ONSCREEN rect (232.5,61.5)
    // with a generous half-extent, player moved into it.
    let cx = 2325 * 16384 / 10;
    let cy = 615 * 16384 / 10;
    world.set_camera(cx - 16 * 16384, cy - 16 * 16384, cx + 16 * 16384, cy + 16 * 16384);
    world.move_entity(1, cx, cy, 3 * 16384);
    let rep2 = vm.mission_run_resume(&mut world, &mut mr, 2_000_000, 0, 1_000_000);
    println!(
        "after camera+move: sounds={} log={} steps={} end={:?} waiting={:?}",
        world.sounds.len(),
        world.audio_log.len(),
        rep2.steps,
        mr.main_end(),
        mr.waiting_pcs()
    );
    for (slot, def) in &world.sounds {
        println!(
            "  sound slot={} type={} pt={} pos=({},{},{})",
            slot, def.sound_id, def.play_type, def.x, def.y, def.z
        );
    }
    for l in &world.audio_log {
        println!("  log {l}");
    }
}
