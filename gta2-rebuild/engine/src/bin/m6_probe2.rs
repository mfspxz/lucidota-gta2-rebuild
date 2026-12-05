//! m6_probe2: wil main finish-sequence staging investigation.
//!
//! Sweep wil, run the main thread, then stage the score to the
//! declared FINISH_SCORE through the world field and resume,
//! watching for the level-end sequence (DISPLAY_BRIEF_NOW /
//! LEVEL_END_ARROW2 / a LOCATE wait / FINISH_LEVEL).

use gta2_engine::district;
use gta2_engine::vm::{name_of, Vm};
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
    let d = district::load(&root, "wil").unwrap();
    let block = d.script_block().to_vec();
    let mut vm = Vm::new(&d.main, &block);
    for m in district::load_missions(&root, "wil").unwrap() {
        vm.add_mission(m.key.clone(), &m.mission, m.script_block());
    }
    let mut world = World::new();
    world.zones = zones_of(&d);
    let setup = vm.run_sweep(&mut world, 0);
    println!("sweep end: {:?}", setup.end.map(|e| e.label()));
    println!("level_meta: {:?}", world.level_meta);
    let start = setup.final_pc.unwrap_or(0);
    let rep = vm.run_thread(&mut world, start, 200_000, 0);
    println!(
        "run1: end={:?} steps={} ticks={} waiting_at={:?} quiescent={}",
        rep.end.map(|e| e.label()),
        rep.steps,
        rep.ticks,
        rep.waiting_at,
        rep.quiescent
    );
    println!("events after run1: {:?}", world.events);
    let prog0 = vm.main_program().clone();
    for &pc in &rep.waiting_at {
        println!("  waiting at #{pc} {}", name_of(prog0.commands[&pc].type_code));
    }
    // Stage the score at the declared finish threshold.
    let target = world.level_meta.get("FINISH_SCORE").copied().unwrap_or(0);
    println!("FINISH_SCORE target: {target}; current score {}", world.score);
    world.score = target;
    let rep2 = vm.run_thread(&mut world, start, 200_000, 0);
    println!(
        "run2 (score staged): end={:?} steps={} ticks={} waiting_at={:?}",
        rep2.end.map(|e| e.label()),
        rep2.steps,
        rep2.ticks,
        rep2.waiting_at
    );
    println!("events after run2: {:?}", world.events);
    let mut stage: Option<(u16, i32, i32, i32)> = None;
    {
        let prog = vm.main_program();
        for &pc in &rep2.waiting_at {
            let name = name_of(prog.commands[&pc].type_code);
            let pl = prog.payload(&prog.commands[&pc]);
            let rd16 = |o: usize| u16::from_le_bytes([pl[o], pl[o + 1]]);
            let rd32 = |o: usize| i32::from_le_bytes([pl[o], pl[o + 1], pl[o + 2], pl[o + 3]]);
            println!(
                "  waiting at #{pc} {name} var={} rect=({}, {}, {}) payload_len={}",
                rd16(0),
                rd32(4),
                rd32(8),
                rd32(12),
                pl.len()
            );
            if name.starts_with("LOCATE") {
                stage = Some((rd16(0), rd32(4), rd32(8), rd32(12)));
            }
        }
    }
    if let Some((var, rx, ry, rz)) = stage {
        println!("  player entity: {:?}", world.entity(1).map(|e| (e.x, e.y, e.z)));
        world.move_entity(var, rx, ry, rz);
        let rep3 = vm.run_thread(&mut world, start, 200_000, 0);
        println!(
            "run3 (player moved into rect): end={:?} steps={} waiting_at={:?}",
            rep3.end.map(|e| e.label()),
            rep3.steps,
            rep3.waiting_at
        );
        println!("events after run3: {:?}", world.events);
    }
}
