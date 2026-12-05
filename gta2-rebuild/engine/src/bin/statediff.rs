//! statediff (M3): run one district under the tick scheduler
//! and diff canonical state between the sweep, the main run,
//! and a resume run. The resume diff is the fixed-point proof:
//! at quiescence a resume executes zero steps and changes no
//! state line (M2's pass-over-pass diff, including the respect
//! drift lines, is the historical comparison).

use std::collections::BTreeSet;

use gta2_engine::district;
use gta2_engine::vm::Vm;
use gta2_engine::world::World;

fn snap(world: &World) -> BTreeSet<String> {
    world.canonical().lines().map(|s| s.to_string()).collect()
}

fn diff(label: &str, prev: &BTreeSet<String>, cur: &BTreeSet<String>) {
    let added: Vec<_> = cur.difference(prev).collect();
    let removed: Vec<_> = prev.difference(cur).collect();
    println!("{label}: +{} -{}", added.len(), removed.len());
    for a in &added {
        println!("  + {a}");
    }
    for r in &removed {
        println!("  - {r}");
    }
}

fn main() {
    let name = std::env::args().nth(1).unwrap_or_else(|| "bil".into());
    let root = district::game_root();
    let d = district::load(&root, &name).unwrap();
    let block = d.script_block().to_vec();
    let mut vm = Vm::new(&d.main, &block);
    for m in district::load_missions(&root, &name).unwrap() {
        vm.add_mission(m.key.clone(), &m.mission, m.script_block());
    }
    let mut world = World::new();
    world.zones = d
        .gmp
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
        .collect();
    let setup = vm.run_sweep(&mut world, 0);
    let start = setup.final_pc.unwrap();
    let after_sweep = snap(&world);
    let rep = vm.run_thread(&mut world, start, 200_000, 0);
    let after_run = snap(&world);
    println!(
        "run: steps={} ticks={} end={} quiescent={}",
        rep.steps,
        rep.ticks,
        rep.end.as_ref().map(|e| e.label()).unwrap_or_default(),
        rep.quiescent
    );
    diff("sweep->run", &after_sweep, &after_run);
    let rep2 = vm.run_thread(&mut world, start, 200_000, 0);
    let after_resume = snap(&world);
    println!("resume: steps={} ticks={}", rep2.steps, rep2.ticks);
    diff("run->resume", &after_run, &after_resume);
}
