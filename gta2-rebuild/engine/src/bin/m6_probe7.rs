//! M6 probe 7 (diagnostic, not a deliverable): why did the
//! trace-driven horn window in m6_verify V4 not open the
//! bil_re2 gate? Replicates V4's sequence with per-phase
//! reporting: settle -> walk+enter drive -> snapshot -> direct
//! horn set + big resume -> snapshot; then a fresh rig with
//! the horn window held much longer via the trace.
use gta2_engine::district;
use gta2_engine::input::{self, Trace};
use gta2_engine::vm::Vm;
use gta2_engine::world::World;
use std::collections::BTreeSet;

fn rig(district_name: &str) -> (Vm, World) {
    let root = district::game_root();
    let d = district::load(&root, district_name).unwrap();
    let block = d.script_block().to_vec();
    let mut vm = Vm::new(&d.main, &block);
    for m in district::load_missions(&root, district_name).unwrap() {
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
    let start = setup.final_pc.unwrap_or(0);
    let _ = vm.run_thread(&mut world, start, 200_000, 0);
    (vm, world)
}

fn waiting(run: &gta2_engine::vm::MissionRun) -> BTreeSet<u16> {
    run.waiting_pcs().into_iter().collect()
}

fn main() {
    let key = "bil_re2.scr";
    // ---- Part A: V4 replication with phase snapshots ----
    let (mut vm, mut world) = rig("bil");
    let (_, mut run) = vm.mission_run_begin(&mut world, key, 0).unwrap();
    let rep = vm.mission_run_resume(&mut world, &mut run, 40_000, 0, 1_000_000);
    println!(
        "A settle: waiting={:?} horn_evals={} events={}",
        rep.waiting_at,
        rep.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0),
        world.events.len()
    );
    let player = world.entity(1).unwrap().clone();
    let (px, py) = (player.x, player.y);
    // nearest car (same search as input::nearest via public API:
    // scan entities)
    let mut best: Option<(i64, u32, i32, i32)> = None;
    for (slot, e) in world.entities.iter() {
        if e.kind == gta2_engine::world::EntKind::Car {
            let d = (e.x - px).abs() as i64 + (e.y - py).abs() as i64;
            if best.map(|b| d < b.0).unwrap_or(true) {
                best = Some((d, *slot as u32, e.x, e.y));
            }
        }
    }
    let (_, car_slot, cx, cy) = best.unwrap();
    println!("A nearest car {car_slot} at ({cx}, {cy}); player at ({px}, {py})");
    // walk trace (same synthesis as the verifier)
    let mut trace = Trace::new(key);
    {
        let (mut x, mut y, mut t) = (px, py, 0u64);
        let slack = input::INTERACT_RADIUS as i32 / 2;
        while (x - cx).abs() > slack {
            let bit = if cx > x { input::RIGHT } else { input::LEFT };
            trace.set(t, bit);
            x += if cx > x { input::STEP } else { -input::STEP };
            t += 1;
        }
        while (y - cy).abs() > slack {
            let bit = if cy > y { input::BACK } else { input::FORWARD };
            trace.set(t, bit);
            y += if cy > y { input::STEP } else { -input::STEP };
            t += 1;
        }
        trace.set(t, 0);
        trace.set(t + 1, input::ENTER);
        trace.set(t + 2, 0);
        println!("A walk ticks: enter at {}", t + 1);
        // drive walk+enter only
        let mut prev = 0;
        let base = world.tick;
        for tt in 0..(t + 3) {
            world.tick = base + tt;
            let bits = trace.bits_at(tt);
            input::apply_tick(&mut world, bits, prev);
            prev = bits;
            vm.mission_run_resume(&mut world, &mut run, 6_000, 0, 0);
        }
        println!(
            "A after walk+enter: waiting={:?} events={} player_in_car={:?}",
            waiting(&run),
            world.events.len(),
            world.entity(1).map(|e| e.in_car)
        );
    }
    // Direct horn set (probe6 style) + one big resume.
    if let Some(e) = world.entities.get_mut(&1) {
        e.horn = true;
    }
    let rep = vm.mission_run_resume(&mut world, &mut run, 40_000, 0, 0);
    println!(
        "A direct horn + 40k: horn_evals={} events={} waiting={:?}",
        rep.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0),
        world.events.len(),
        rep.waiting_at
    );
    for ev in world.events.iter() {
        println!("   event: {ev:?}");
    }

    // ---- Part B: trace horn held for 60 ticks ----
    let (mut vm, mut world) = rig("bil");
    let (_, mut run) = vm.mission_run_begin(&mut world, key, 0).unwrap();
    vm.mission_run_resume(&mut world, &mut run, 40_000, 0, 1_000_000);
    let player = world.entity(1).unwrap().clone();
    let (px, py) = (player.x, player.y);
    let mut best: Option<(i64, u32, i32, i32)> = None;
    for (slot, e) in world.entities.iter() {
        if e.kind == gta2_engine::world::EntKind::Car {
            let d = (e.x - px).abs() as i64 + (e.y - py).abs() as i64;
            if best.map(|b| d < b.0).unwrap_or(true) {
                best = Some((d, *slot as u32, e.x, e.y));
            }
        }
    }
    let (_, _, cx, cy) = best.unwrap();
    let mut trace = Trace::new(key);
    let (mut x, mut y, mut t) = (px, py, 0u64);
    let slack = input::INTERACT_RADIUS as i32 / 2;
    while (x - cx).abs() > slack {
        let bit = if cx > x { input::RIGHT } else { input::LEFT };
        trace.set(t, bit);
        x += if cx > x { input::STEP } else { -input::STEP };
        t += 1;
    }
    while (y - cy).abs() > slack {
        let bit = if cy > y { input::BACK } else { input::FORWARD };
        trace.set(t, bit);
        y += if cy > y { input::STEP } else { -input::STEP };
        t += 1;
    }
    trace.set(t, 0);
    trace.set(t + 1, input::ENTER);
    trace.set(t + 2, 0);
    let horn_from = t + 4;
    trace.set(horn_from, input::SPECIAL);
    trace.set(horn_from + 60, 0);
    let events_before = world.events.len();
    let mut prev = 0;
    let base = world.tick;
    let mut evals_in_window = 0usize;
    for tt in 0..(horn_from + 70) {
        world.tick = base + tt;
        let bits = trace.bits_at(tt);
        input::apply_tick(&mut world, bits, prev);
        prev = bits;
        let rep = vm.mission_run_resume(&mut world, &mut run, 6_000, 0, 0);
        if tt >= horn_from && tt < horn_from + 60 {
            evals_in_window += rep.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0);
        }
    }
    println!(
        "B trace horn x60 ticks: evals_in_window={evals_in_window} events {} -> {} waiting={:?}",
        events_before,
        world.events.len(),
        waiting(&run)
    );
    for ev in world.events.iter().skip(events_before) {
        println!("   event: {ev:?}");
    }
}
