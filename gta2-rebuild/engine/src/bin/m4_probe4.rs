//! m4_probe4: CARI geometry census — sprite counts per car and
//! the front/rear window offsets (which end of the stored sprite
//! is the front?), plus char remap ranges in the live worlds.
use gta2_engine::district;
use gta2_engine::vm::Vm;
use gta2_engine::world::World;

fn main() {
    let root = district::game_root();
    let d = district::load(&root, "bil").unwrap();
    let mut multi = 0;
    for c in &d.sty.cars {
        if c.sprite > 1 {
            multi += 1;
        }
        println!(
            "car model={} sprite={} w={} h={} wreck={} fw={} rw={} remaps={}",
            c.model, c.sprite, c.w, c.h, c.wreck, c.front_window_offset, c.rear_window_offset,
            c.remaps.len()
        );
    }
    println!("cars with sprite>1: {multi}");
    for name in ["bil", "ste", "wil"] {
        let d = district::load(&root, name).unwrap();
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
        let block = d.script_block().to_vec();
        let mut vm = Vm::new(&d.main, &block);
        let setup = vm.run_sweep(&mut world, 16);
        if let Some(gta2_engine::vm::ThreadEnd::LevelStart) = &setup.end {
            let start = setup.final_pc.unwrap_or(0);
            let _ = vm.run_thread(&mut world, start, 2_000_000, 0);
        }
        for (slot, e) in &world.entities {
            println!(
                "{name} slot={slot} kind={:?} model={} remap={} rot={} z={}",
                e.kind,
                e.model,
                e.remap,
                e.rot,
                e.block().2
            );
        }
        println!("{name} respect={:?}", world.respect);
    }
}
