//! m3_trace: print the execution trace of one mission's
//! standalone run (debug tool for M3 flow analysis).

use gta2_engine::district;
use gta2_engine::vm::Vm;
use gta2_engine::world::World;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let district_name = args.first().cloned().unwrap_or_else(|| "ste".into());
    let mission_key = args.get(1).cloned().unwrap_or_else(|| "ste_sm3.scr".into());
    let trace_limit: usize = args
        .get(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(400);
    let root = district::game_root();
    let d = district::load(&root, &district_name).unwrap();
    let block = d.script_block().to_vec();
    let missions = district::load_missions(&root, &district_name).unwrap();
    let m = missions.iter().find(|m| m.key == mission_key).unwrap();
    if let Some(range) = args.get(4).and_then(|s| s.strip_prefix("list:")) {
        // Listing mode: print command summaries in [lo, hi].
        let mut it = range.split('-');
        let lo: u16 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let hi: u16 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let mut vm0 = Vm::new(&d.main, &block);
        vm0.add_mission(m.key.clone(), &m.mission, m.script_block());
        let prog = vm0.mission_program(&m.key).unwrap();
        for idx in lo..=hi {
            if let Some(c) = prog.commands.get(&idx) {
                println!("{} {}", idx, prog.summary(c));
            }
        }
        return;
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
    let mut vm = Vm::new(&d.main, &block);
    vm.add_mission(m.key.clone(), &m.mission, m.script_block());
    let steps: usize = args
        .get(3)
        .and_then(|s| s.parse().ok())
        .unwrap_or(200_000);
    let reports = vm.run_mission_standalone(&mut world, &m.key, steps, trace_limit, 1_000_000);
    for (i, r) in reports.iter().enumerate() {
        println!(
            "== report {i}: steps={} ticks={} end={} quiescent={} waiting={:?}",
            r.steps,
            r.ticks,
            r.end.as_ref().map(|e| e.label()).unwrap_or_default(),
            r.quiescent,
            r.waiting_at
        );
        for line in &r.trace {
            println!("  {line}");
        }
    }
}
