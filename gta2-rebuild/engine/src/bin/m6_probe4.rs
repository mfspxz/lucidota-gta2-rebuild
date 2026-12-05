//! m6_probe4: bil_km1 horn-gate investigation. Stage the
//! mission, run at rest, then drive it with input quanta
//! (ENTER the taxi, hold SPECIAL for the horn) and watch the
//! IS_CHAR_HORN gate.

use gta2_engine::district;
use gta2_engine::input;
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
    let key = "bil_km1.scr";
    let (_, mut run) = vm.mission_run_begin(&mut world, key, 0).expect("km1");
    let rep = vm.mission_run_resume(&mut world, &mut run, 60_000, 0, 1_000_000);
    println!(
        "at rest: steps={} ticks={} waiting={:?} end={:?} horn_evals={} in_car_evals={}",
        rep.steps,
        rep.ticks,
        rep.waiting_at,
        rep.end.map(|e| e.label()),
        rep.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0),
        rep.histogram.get("IS_CHAR_IN_CAR").copied().unwrap_or(0),
    );
    println!(
        "player: {:?}",
        world.entity(1).map(|e| (e.x, e.y, e.z, e.in_car))
    );
    for (slot, e) in &world.entities {
        if e.kind == gta2_engine::world::EntKind::Car {
            println!("  car slot {slot} at ({}, {}, {})", e.x, e.y, e.z);
        }
    }
    // Drive: tick 0 ENTER edge, ticks 1.. hold nothing, then
    // SPECIAL held from tick 5. Per-tick quanta with max_ticks=0.
    let mut trace = input::Trace::new(key);
    trace.set(0, input::ENTER);
    trace.set(1, 0);
    trace.set(5, input::SPECIAL);
    trace.set(30, 0);
    let before = world.canonical();
    let mut prev = 0;
    for t in 0..40u64 {
        world.tick = t;
        let bits = trace.bits_at(t);
        for line in input::apply_tick(&mut world, bits, prev) {
            println!("  t{t} {line}");
        }
        prev = bits;
        let r = vm.mission_run_resume(&mut world, &mut run, 20_000, 0, 0);
        if r.steps > 0 || t % 10 == 0 {
            println!(
                "  t{t}: steps={} waiting={:?} end={:?} horn_evals_total={}",
                r.steps,
                r.waiting_at,
                r.end.map(|e| e.label()),
                r.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0)
            );
        }
        if world.events.iter().any(|e| !e.is_empty()) && t > 30 {
            println!("  events: {:?}", world.events);
            break;
        }
    }
    let after = world.canonical();
    let diff = before
        .lines()
        .collect::<std::collections::BTreeSet<_>>()
        .symmetric_difference(&after.lines().collect())
        .count();
    println!("canonical lines changed across the driven run: {diff}");
    println!("events: {:?}", world.events);
    println!(
        "player final: {:?}",
        world.entity(1).map(|e| (e.x, e.y, e.in_car, e.horn))
    );
}
