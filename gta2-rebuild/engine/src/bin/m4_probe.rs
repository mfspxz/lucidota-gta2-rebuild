//! m4_probe: M4 research measurements (read-only over the corpus).
//!  - car sprite census: sequential CARI sprite consumption vs the
//!    SPRB car count (DMA GBH Style Format SS8/SS10).
//!  - ANIM / LGHT / MOBJ census per district (GBH Map Format SS6/SS8/SS9).
//!  - entity census + rotation histogram at the main run's fixed
//!    point (the Ang-convention discriminator).
//!  - POINT_ONSCREEN payload dump (operand form).
//!  - DISPLAY_BRIEF string-id -> string-table -> GXT resolution.
//!  - densest 24x18 entity window per district (downtown choice).

use std::collections::BTreeMap;

use gta2_engine::district;
use gta2_engine::vm::Vm;
use gta2_engine::world::World;

fn p1(p: &[u8]) -> u16 {
    u16::from_le_bytes([*p.first().unwrap_or(&0), *p.get(1).unwrap_or(&0)])
}

fn main() {
    let root = district::game_root();
    // Full GXT table (the district loader keeps only the key count).
    let data_dir = root.join("App_Executables").join("data");
    let mut gxt_paths: Vec<_> = std::fs::read_dir(&data_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .map(|e| e.to_string_lossy().to_lowercase() == "gxt")
                .unwrap_or(false)
        })
        .collect();
    gxt_paths.sort();
    let gxt_bytes = std::fs::read(&gxt_paths[0]).unwrap();
    let gxt = gta2::gxt::parse(&gxt_bytes).unwrap();
    let gxt_map: BTreeMap<&str, &str> = gxt
        .entries
        .iter()
        .map(|e| (e.key.as_str(), e.value.as_str()))
        .collect();
    println!(
        "GXT file={} keys={}",
        gxt_paths[0].file_name().unwrap().to_string_lossy(),
        gxt.entries.len()
    );

    for name in ["bil", "ste", "wil"] {
        let d = district::load(&root, name).unwrap();
        println!("\n===== {name} =====");
        // --- style censuses ---
        let counts = d.sty.sprite_base_counts.unwrap();
        let mut cum = 0u32;
        let mut zero_sprite_cars = 0usize;
        for car in &d.sty.cars {
            if car.sprite == 0 {
                zero_sprite_cars += 1;
            }
            cum += car.sprite as u32;
        }
        println!(
            "cars={} cum_sprite_fields={} sprb_car_count={} zero_sprite_cars={} remap_slots_total={}",
            d.sty.cars.len(),
            cum,
            counts[0],
            zero_sprite_cars,
            d.sty.cars.iter().map(|c| c.remaps.len()).sum::<usize>()
        );
        println!(
            "sprb={:?} palb={:?} sprites={} deltas={} objs_info={:?}",
            counts,
            d.sty.palette_base.unwrap(),
            d.sty.sprite_entries.len(),
            d.sty.delta_index.len(),
            d.sty.objects
        );
        // --- map censuses ---
        println!(
            "anims={} lights={} mobj={}",
            d.gmp.animations.len(),
            d.gmp.lights.len(),
            d.gmp.objects.len()
        );
        for a in &d.gmp.animations {
            println!(
                "  ANIM base={} frame_rate={} repeat={} len={} tiles={:?}",
                a.base, a.frame_rate, a.repeat, a.tiles.len(), a.tiles
            );
        }
        let mut light_classes: BTreeMap<(u8, u8, u8), usize> = BTreeMap::new();
        for l in &d.gmp.lights {
            *light_classes
                .entry((l.on_time, l.off_time, l.shape))
                .or_default() += 1;
        }
        println!("  light (on,off,shape) classes: {light_classes:?}");
        for o in &d.gmp.objects {
            println!(
                "  MOBJ x={} y={} rot={} type={}",
                o.x, o.y, o.rotation, o.object_type
            );
        }

        // --- run the main script to its fixed point (M1/M3 pattern) ---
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
        let missions = district::load_missions(&root, name).unwrap();
        for m in &missions {
            vm.add_mission(m.key.clone(), &m.mission, m.script_block());
        }
        let setup = vm.run_sweep(&mut world, 16);
        if let Some(gta2_engine::vm::ThreadEnd::LevelStart) = &setup.end {
            let start = setup.final_pc.unwrap_or(0);
            let _rep = vm.run_thread(&mut world, start, 2_000_000, 0);
        }
        println!(
            "world: tick={} entities={} score={} mult={} wanted={}",
            world.tick,
            world.entities.len(),
            world.score,
            world.multiplier,
            world.wanted_level
        );
        if let Some(sp) = world.player_spawn() {
            println!(
                "player_spawn block=({},{}) rot={}",
                sp.x.div_euclid(16384),
                sp.y.div_euclid(16384),
                sp.rot
            );
        }
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        let mut rots: BTreeMap<u16, usize> = BTreeMap::new();
        let mut car_models: BTreeMap<i32, usize> = BTreeMap::new();
        let mut occupations: BTreeMap<i32, usize> = BTreeMap::new();
        let mut grid: BTreeMap<(i32, i32), usize> = BTreeMap::new();
        for e in world.entities.values() {
            *kinds.entry(format!("{:?}", e.kind)).or_default() += 1;
            *rots.entry(e.rot).or_default() += 1;
            let (bx, by, _) = e.block();
            *grid.entry((bx, by)).or_default() += 1;
            match e.kind {
                gta2_engine::world::EntKind::Car => {
                    *car_models.entry(e.model).or_default() += 1;
                }
                gta2_engine::world::EntKind::Char => {
                    *occupations.entry(e.model).or_default() += 1;
                }
                _ => {}
            }
        }
        println!("kinds={kinds:?}");
        println!("car_models={car_models:?}");
        println!("occupations={occupations:?}");
        println!("rot histogram (value:count)={rots:?}");
        // Densest 24x18 window, step 2, ties -> smallest (x0,y0).
        let mut best: (usize, i32, i32) = (0, 0, 0);
        for y0 in (0..=256 - 18).step_by(2) {
            for x0 in (0..=256 - 24).step_by(2) {
                let mut n = 0usize;
                for ((bx, by), c) in &grid {
                    if *bx >= x0 && *bx < x0 + 24 && *by >= y0 && *by < y0 + 18 {
                        n += c;
                    }
                }
                if n > best.0 {
                    best = (n, x0, y0);
                }
            }
        }
        println!(
            "densest 24x18 window: count={} x0={} y0={}",
            best.0, best.1, best.2
        );
        // Briefs -> strings -> GXT.
        let main_prog_strings: BTreeMap<u32, &str> = d
            .main
            .strings
            .iter()
            .map(|s| (s.id, s.value.as_str()))
            .collect();
        println!("main strings={}", main_prog_strings.len());
        for b in &world.briefs {
            let key = main_prog_strings.get(&(*b as u32)).copied();
            let hit = key.and_then(|k| gxt_map.get(k));
            println!("  brief id={b} key={key:?} gxt={hit:?}");
        }
        for ev in &world.events {
            println!("  event: {ev}");
        }
        // POINT_ONSCREEN payloads across main + missions.
        let mut dump = |label: &str, vm: &Vm, key: Option<&str>| {
            let prog = match key {
                Some(k) => vm.mission_program(k),
                None => Some(vm.main_program()),
            };
            if let Some(prog) = prog {
                for (idx, cmd) in &prog.commands {
                    let summary = prog.summary(cmd);
                    if summary.contains("POINT_ONSCREEN") {
                        let payload = prog.payload(cmd);
                        println!(
                            "  POINT_ONSCREEN {label} #{idx} payload={:02x?} p1={} summary={}",
                            payload,
                            p1(payload),
                            summary
                        );
                    }
                }
            }
        };
        dump("main", &vm, None);
        for m in &missions {
            dump(&m.key, &vm, Some(&m.key));
        }
    }
}
