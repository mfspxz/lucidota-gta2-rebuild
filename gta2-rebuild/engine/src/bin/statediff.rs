//! statediff: run one district's passes and diff canonical state
//! between consecutive passes.

use std::collections::BTreeSet;

use gta2_engine::district;
use gta2_engine::vm::Vm;
use gta2_engine::world::World;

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
    let setup = vm.run_sweep(&mut world, 0);
    let start = setup.final_pc.unwrap();
    let mut prev: Option<BTreeSet<String>> = None;
    for pass in 1..=4 {
        let _ = vm.run_thread(&mut world, start, 100_000, 0);
        let cur: BTreeSet<String> = world.canonical().lines().map(|s| s.to_string()).collect();
        if let Some(p) = &prev {
            let added: Vec<_> = cur.difference(p).collect();
            let removed: Vec<_> = p.difference(&cur).collect();
            println!("pass {pass}: +{} -{}", added.len(), removed.len());
            for a in &added {
                println!("  + {a}");
            }
            for r in &removed {
                println!("  - {r}");
            }
        }
        prev = Some(cur);
    }
}
