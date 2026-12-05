//! m5_probe9: can a staged wil_zm3 run be driven into one of
//! its DISPLAY_MESSAGE 1125 (JobFail) branches by killing the
//! mission's chars (the m3_verify DIED pattern)?
use gta2_engine::district;
use gta2_engine::vm::Vm;
use gta2_engine::world::{EntKind, World};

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
    if let Some(gta2_engine::vm::ThreadEnd::LevelStart) = &setup.end {
        let start = setup.final_pc.unwrap_or(0);
        vm.run_thread(&mut world, start, 2_000_000, 0);
    }
    let (_sweep, mut mr) = vm.mission_run_begin(&mut world, "wil_zm3.scr", 0).unwrap();
    let rep = vm.mission_run_resume(&mut world, &mut mr, 2_000_000, 0, 1_000_000);
    println!(
        "at rest: steps={} end={:?} waiting={:?} vocals={}",
        rep.steps,
        mr.main_end(),
        mr.waiting_pcs(),
        world.audio_log.iter().filter(|l| l.contains(" vocal ")).count()
    );
    // Kill every char except the player, one resume per char is
    // too slow a search; kill in batches by slot order and
    // resume after each batch of 8.
    let chars: Vec<u16> = world
        .entities
        .iter()
        .filter(|(s, e)| **s != 1 && e.kind == EntKind::Char)
        .map(|(s, _)| *s)
        .collect();
    println!("{} mission chars to kill", chars.len());
    for batch in chars.chunks(8) {
        for s in batch {
            world.kill_char(*s);
        }
        let rep = vm.mission_run_resume(&mut world, &mut mr, 2_000_000, 0, 1_000_000);
        let vocals: Vec<&String> = world
            .audio_log
            .iter()
            .filter(|l| l.contains(" vocal "))
            .collect();
        if !vocals.is_empty() {
            println!("VOCAL FIRED after batch {batch:?}: steps={}", rep.steps);
            for v in vocals {
                println!("  {v}");
            }
            break;
        }
        if mr.main_end().is_some() {
            println!("mission ended without vocal: {:?}", mr.main_end());
            break;
        }
    }
    println!(
        "messages shown: {:?}",
        world.messages.iter().take(20).collect::<Vec<_>>()
    );
}
