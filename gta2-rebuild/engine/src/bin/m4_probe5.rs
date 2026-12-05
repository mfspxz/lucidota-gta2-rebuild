//! m4_probe5: DELS raw bytes + DELX entries; zone-name GXT
//! resolution; car-block arrows under two block choices.
use std::collections::BTreeMap;

use gta2::render::StylePixels;
use gta2_engine::district;
use gta2_engine::vm::Vm;
use gta2_engine::world::World;

fn main() {
    let root = district::game_root();
    let data_dir = root.join("App_Executables").join("data");
    let gxt_bytes = std::fs::read(data_dir.join("e.gxt")).unwrap();
    let gxt = gta2::gxt::parse(&gxt_bytes).unwrap();
    let gxt_map: BTreeMap<&str, &str> = gxt
        .entries
        .iter()
        .map(|e| (e.key.as_str(), e.value.as_str()))
        .collect();
    for k in ["m14", "m28", "m42", "cityinfo"] {
        println!("gxt[{k}] = {:?}", gxt_map.get(k));
    }

    let d = district::load(&root, "bil").unwrap();
    println!("DELX entries (first 8):");
    for e in d.sty.delta_index.iter().take(8) {
        println!("  sprite={} sizes={:?}", e.which_sprite, e.delta_sizes);
    }
    let dels = gta2::chunk_data(
        &d.sty_bytes,
        d.sty.chunks.iter().find(|c| c.name == "DELS").unwrap(),
    );
    println!("DELS len={} first 96 bytes: {:02x?}", dels.len(), &dels[..96]);
    let total: usize = d
        .sty
        .delta_index
        .iter()
        .flat_map(|e| e.delta_sizes.iter().map(|s| *s as usize))
        .sum();
    println!("sum(delta_sizes)={} vs DELS len={}", total, dels.len());
    let _ = StylePixels::new(&d.sty_bytes, &d.sty).unwrap();

    // Car block arrows: dump per car the arrows byte of (a) the
    // z-indexed block, (b) the top block of the column.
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
    let map = d.gmp.dmap.as_ref().unwrap();
    for e in world.entities.values() {
        if e.kind != gta2_engine::world::EntKind::Car {
            continue;
        }
        let (bx, by, bz) = e.block();
        let Some(col) = map.column_at(bx as usize, by as usize) else {
            continue;
        };
        let arrows_col: Vec<String> = col
            .blocks
            .iter()
            .map(|b| format!("{:02x}", map.blocks[*b as usize].arrows))
            .collect();
        println!(
            "car model={} block=({bx},{by}) z={bz} col_offset={} col_blocks={} arrows={arrows_col:?}",
            e.model, col.offset, col.blocks.len()
        );
    }
}
