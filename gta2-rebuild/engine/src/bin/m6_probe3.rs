//! m6_probe3: bonus-main (mike2m) flow investigation — what the
//! main thread waits on, and what carries it into the
//! CHECK_SCORE -> SET_BONUS_RATING -> FINISH_LEVEL cascade.

use gta2_engine::vm::{name_of, Program, Vm};
use gta2_engine::world::World;

fn vm2_kill(world: &mut World) {
    world.kill_char(1);
}

fn main() {
    let root = gta2_engine::district::game_root();
    let path = root
        .join("App_Executables")
        .join("data")
        .join("mike2m.SCR");
    let bytes = std::fs::read(&path).unwrap();
    let parsed = gta2::scr::parse(&bytes).unwrap();
    let gta2::scr::Scr::Main(main) = parsed else {
        panic!("not a main");
    };
    let start = gta2::scr::MAIN_POINTERS * 2;
    let block = bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES].to_vec();
    let prog = Program::from_main(&main, &block);
    // Structural census: timers, exec blocks, the cascade entry.
    for (idx, cmd) in &prog.commands {
        let n = name_of(cmd.type_code);
        if n.contains("TIMER") || n == "START_EXEC" || n == "WHILE_EXEC" || n == "LEVELSTART" || n == "LEVELEND" {
            println!("struct #{idx} {n} cmd_next={}", cmd.cmd_next);
        }
    }
    let mut vm = Vm::new(&main, &block);
    let mut world = World::new();
    let sweep = vm.run_sweep(&mut world, 0);
    println!("sweep end: {:?}", sweep.end.map(|e| e.label()));
    let start_pc = sweep.final_pc.unwrap_or(0);
    let rep = vm.run_thread(&mut world, start_pc, 200_000, 0);
    println!(
        "run1: end={:?} steps={} ticks={} waiting_at={:?} quiescent={} events={:?}",
        rep.end.map(|e| e.label()),
        rep.steps,
        rep.ticks,
        rep.waiting_at,
        rep.quiescent,
        world.events
    );
    let mut hist: Vec<(String, usize)> = rep.histogram.iter().map(|(k, v)| (k.clone(), *v)).collect();
    hist.sort_by_key(|(_, v)| std::cmp::Reverse(*v));
    for (k, v) in hist.iter().take(12) {
        println!("  hist {k} x{v}");
    }
    for &pc in &rep.waiting_at {
        println!("  waiting at #{pc} {}", name_of(prog.commands[&pc].type_code));
    }
    // Bounded-step quanta (the session-driver rule), then stage
    // the player's death through the sim API and watch for the
    // rating cascade -> FINISH_LEVEL.
    for q in 0..40 {
        world.tick += 1;
        let repq = vm.run_thread(&mut world, start_pc, 3_000, 0);
        let fin = world.events.iter().any(|e| e == "FINISH_LEVEL");
        if q == 9 {
            println!("  staging player death (kill_char(1)) after quantum {q}");
            vm2_kill(&mut world);
        }
        println!(
            "quantum {q}: tick={} steps={} end={:?} waiting={:?} finish_level={}",
            world.tick,
            repq.steps,
            repq.end.map(|e| e.label()),
            repq.waiting_at,
            fin
        );
        if fin {
            println!("events: {:?}", world.events);
            break;
        }
    }
}
