//! m6_probe6: scan every IS_CHAR_HORN mission in its district
//! world — is the horn condition evaluated in the at-rest poll
//! loop anywhere, and does setting the flag move the thread?

use std::collections::BTreeSet;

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

fn canon(world: &World) -> BTreeSet<String> {
    world.canonical().lines().map(|s| s.to_string()).collect()
}

fn main() {
    let targets: [(&str, &str); 11] = [
        ("bil", "bil_km1.scr"),
        ("bil", "bil_re2.scr"),
        ("ste", "ste_se1.scr"),
        ("ste", "ste_se2.scr"),
        ("ste", "ste_sm2.scr"),
        ("wil", "wil_ye1.scr"),
        ("wil", "wil_ym1.scr"),
        ("wil", "wil_ze1.scr"),
        ("wil", "wil_zm1.scr"),
        ("wil", "wil_zm2.scr"),
        ("wil", "wil_zm3.scr"),
    ];
    for (dist, key) in targets {
        let root = district::game_root();
        let d = district::load(&root, dist).unwrap();
        let block = d.script_block().to_vec();
        let mut vm = Vm::new(&d.main, &block);
        for m in district::load_missions(&root, dist).unwrap() {
            vm.add_mission(m.key.clone(), &m.mission, m.script_block());
        }
        let mut world = World::new();
        world.zones = zones_of(&d);
        let setup = vm.run_sweep(&mut world, 0);
        let start = setup.final_pc.unwrap_or(0);
        let _ = vm.run_thread(&mut world, start, 200_000, 0);
        let Some((_, mut run)) = vm.mission_run_begin(&mut world, key, 0) else {
            println!("{key}: NOT LOADED");
            continue;
        };
        let rep = vm.mission_run_resume(&mut world, &mut run, 40_000, 0, 1_000_000);
        let he = rep.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0);
        println!(
            "{key}: at-rest horn_evals={he} steps={} waiting={:?} end={:?}",
            rep.steps,
            rep.waiting_at,
            rep.end.map(|e| e.label())
        );
        if he > 0 {
            // The horn gate is live in the at-rest loop. Stage
            // the flag (the trace does this via SPECIAL in a
            // car; here the flag itself is the subject) and
            // measure progression beyond the flag's own line.
            if let Some(e) = world.entities.get_mut(&1) {
                e.horn = true;
            }
            let before = canon(&world);
            let r2 = vm.mission_run_resume(&mut world, &mut run, 40_000, 0, 1_000_000);
            let changed = before.symmetric_difference(&canon(&world)).count();
            println!(
                "  with horn=true: steps={} waiting={:?} end={:?} state lines changed={} events_tail={:?}",
                r2.steps,
                r2.waiting_at,
                r2.end.map(|e| e.label()),
                changed,
                world.events.iter().last()
            );
        }
    }
}
