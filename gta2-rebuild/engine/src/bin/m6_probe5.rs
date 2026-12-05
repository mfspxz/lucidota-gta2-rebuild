//! m6_probe5: bil_km1 in the district-world composition.
//! Where does its thread gate, and what does the IS_CHAR_HORN
//! site's flow look like? Stages car entry / car position via
//! the sim API to walk the flow forward gate by gate (probe
//! only — the M6 proof itself separates trace-driven from
//! staged effects).

use std::collections::BTreeSet;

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

fn canon(world: &World) -> BTreeSet<String> {
    world.canonical().lines().map(|s| s.to_string()).collect()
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
    // District sweep: the player and district entities exist.
    let setup = vm.run_sweep(&mut world, 0);
    let start = setup.final_pc.unwrap_or(0);
    let _ = vm.run_thread(&mut world, start, 200_000, 0);
    println!(
        "district at rest: player {:?}",
        world.entity(1).map(|e| (e.x, e.y, e.z))
    );
    let key = "bil_km1.scr";
    let (_, mut run) = vm.mission_run_begin(&mut world, key, 0).expect("km1");
    let rep = vm.mission_run_resume(&mut world, &mut run, 60_000, 0, 1_000_000);
    let mut cars = BTreeSet::new();
    {
        let prog = vm.mission_program(key).unwrap();
        // The horn site and its neighbourhood.
        for (idx, cmd) in &prog.commands {
            if name_of(cmd.type_code) == "IS_CHAR_HORN" {
                let pl = prog.payload(cmd);
                let var = u16::from_le_bytes([pl[0], pl[1]]);
                println!("IS_CHAR_HORN at #{idx} var={var}");
            }
        }
        for &pc in &rep.waiting_at {
            println!("  waiting at #{pc} {}", name_of(prog.commands[&pc].type_code));
        }
        // Which (char, car) pairs does the mission poll
        // IS_CHAR_IN_CAR on?
        for (_, cmd) in &prog.commands {
            if name_of(cmd.type_code) == "IS_CHAR_IN_CAR" {
                let pl = prog.payload(cmd);
                if pl.len() >= 4 {
                    cars.insert((
                        u16::from_le_bytes([pl[0], pl[1]]),
                        u16::from_le_bytes([pl[2], pl[3]]),
                    ));
                }
            }
        }
    }
    println!(
        "km1 at rest (district world): steps={} waiting={:?} horn_evals={} in_car_evals={}",
        rep.steps,
        rep.waiting_at,
        rep.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0),
        rep.histogram.get("IS_CHAR_IN_CAR").copied().unwrap_or(0)
    );
    println!("IS_CHAR_IN_CAR (char, car) operands: {cars:?}");
    for (ch, car) in &cars {
        println!(
            "  char {ch}: {:?}; car {car}: {:?}",
            world.entity(*ch).map(|e| (e.x, e.y, e.in_car)),
            world.entity(*car).map(|e| (e.x, e.y, e.z))
        );
    }
    // Stage: put the player in each polled car in turn, resume,
    // and watch the gate move.
    for (ch, car) in &cars {
        let before = canon(&world);
        world.enter_car(*ch, *car);
        let r = vm.mission_run_resume(&mut world, &mut run, 60_000, 0, 1_000_000);
        let changed = before
            .symmetric_difference(&canon(&world))
            .count();
        println!(
            "after enter_car({ch}, {car}): steps={} waiting={:?} horn_evals={} state lines changed={} events={:?}",
            r.steps,
            r.waiting_at,
            r.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0),
            changed,
            world.events
        );
        for &pc in &r.waiting_at {
            let prog = vm.mission_program(key).unwrap();
            let name = name_of(prog.commands[&pc].type_code);
            let pl = prog.payload(&prog.commands[&pc]);
            if name.starts_with("LOCATE") && pl.len() >= 16 {
                let rd = |o: usize| i32::from_le_bytes([pl[o], pl[o + 1], pl[o + 2], pl[o + 3]]);
                println!(
                    "  waiting at #{pc} {name} var={} rect=({}, {}, {})",
                    u16::from_le_bytes([pl[0], pl[1]]),
                    rd(4),
                    rd(8),
                    rd(12)
                );
            } else {
                println!("  waiting at #{pc} {name}");
            }
        }
    }
    {
        let prog = vm.mission_program(key).unwrap();
        println!("-- km1 commands #1330..1420 --");
        for idx in 1330..1420u16 {
            if let Some(cmd) = prog.commands.get(&idx) {
                println!("  #{idx} {} next={}", name_of(cmd.type_code), cmd.cmd_next);
            }
        }
        println!("-- all LOCATE sites in km1 --");
        for (idx, cmd) in &prog.commands {
            let n = name_of(cmd.type_code);
            if n.starts_with("LOCATE") {
                let pl = prog.payload(cmd);
                let rd = |o: usize| if pl.len() >= o + 4 { i32::from_le_bytes([pl[o], pl[o + 1], pl[o + 2], pl[o + 3]]) } else { 0 };
                println!("  #{idx} {n} var={} rect=({}, {}, {})", u16::from_le_bytes([pl[0], pl[1]]), rd(4), rd(8), rd(12));
            }
        }
    }
    // Walk the flow forward gate by gate: identify the gating
    // condition group just below the waiting IF_JUMP; if it is a
    // LOCATE on the player, stage the player into its rect; if
    // the horn gate is reached, drive it with input quanta.
    for gate in 0..8 {
        let waiting = run.waiting_pcs();
        if waiting.is_empty() {
            println!("gate {gate}: no waiting threads (run ended?)");
            break;
        }
        let pc = waiting[0];
        // The condition group: scan indices below pc for the
        // nearest sim condition / locate.
        let cond_idx = {
            let prog = vm.mission_program(key).unwrap();
            let mut found = None;
            let mut idxs: Vec<u16> = prog
                .commands
                .keys()
                .copied()
                .filter(|i| *i < pc)
                .collect();
            idxs.sort_unstable();
            for i in idxs.iter().rev().take(10) {
                let n = name_of(prog.commands[i].type_code);
                if n.starts_with("LOCATE") || n == "IS_CHAR_HORN" || n == "IS_CHAR_IN_CAR" {
                    let pl = prog.payload(&prog.commands[i]);
                    let rd = |o: usize| {
                        if pl.len() >= o + 4 {
                            i32::from_le_bytes([pl[o], pl[o + 1], pl[o + 2], pl[o + 3]])
                        } else {
                            0
                        }
                    };
                    found = Some((*i, n, (rd(4), rd(8), rd(12))));
                    break;
                }
            }
            found
        };
        let Some((ci, cn, (rx, ry, rz))) = cond_idx else {
            println!("gate {gate}: waiting #{pc}, no locate/horn condition found below");
            break;
        };
        println!("gate {gate}: waiting #{pc}, condition #{ci} {cn} rect=({rx}, {ry}, {rz})");
        if cn == "IS_CHAR_HORN" {
            // Drive the horn gate with input quanta: SPECIAL
            // held while the player is in the car.
            let mut prev = 0;
            let mut progressed = false;
            for t in 0..30u64 {
                world.tick = 10_000 + t;
                let bits = if t >= 2 && t < 12 {
                    gta2_engine::input::SPECIAL
                } else {
                    0
                };
                for line in gta2_engine::input::apply_tick(&mut world, bits, prev) {
                    println!("  t{t} {line}");
                }
                prev = bits;
                let r = vm.mission_run_resume(&mut world, &mut run, 20_000, 0, 0);
                let he = r.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0);
                if he > 0 || r.steps > 0 {
                    println!(
                        "  t{t}: steps={} horn_evals={} waiting={:?} events_tail={:?}",
                        r.steps,
                        he,
                        r.waiting_at,
                        world.events.iter().last()
                    );
                }
                if !r.waiting_at.contains(&pc) && r.steps > 0 {
                    progressed = true;
                }
            }
            println!("horn gate progressed: {progressed}; events: {:?}", world.events);
            break;
        } else if cn.starts_with("LOCATE") {
            world.move_entity(1, rx, ry, rz);
            let r = vm.mission_run_resume(&mut world, &mut run, 60_000, 0, 1_000_000);
            println!(
                "  staged player into rect: steps={} waiting={:?} horn_evals={} events_tail={:?}",
                r.steps,
                r.waiting_at,
                r.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0),
                world.events.iter().last()
            );
        } else {
            println!("  (gate is {cn}; stopping the walk)");
            break;
        }
    }
}
