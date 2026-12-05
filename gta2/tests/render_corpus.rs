//! Phase 2 rendering validation: internal-consistency checks only
//! (no reference captures exist for this build; see PHASE2-RENDER
//! receipt for the honest method statement). Prints measured stats.

use std::path::PathBuf;

fn game_dir() -> PathBuf {
    std::env::var("GTA2_GAME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(
                "/home/hatch/workspace/rea-lab/sandbox/targets/INV-2026-002/extracted/game",
            )
        })
}

fn data_dir() -> PathBuf {
    game_dir().join("App_Executables/data")
}

#[test]
fn render_validation_stats() {
    for name in ["bil", "ste", "wil"] {
        let gmp_data = std::fs::read(data_dir().join(format!("{name}.gmp"))).unwrap();
        let sty_data = std::fs::read(data_dir().join(format!("{name}.sty"))).unwrap();
        let gmp = gta2::gmp::parse(&gmp_data).unwrap();
        let sty = gta2::sty::parse(&sty_data).unwrap();
        let px = gta2::render::StylePixels::new(&sty_data, &sty).unwrap();
        let map = gmp.dmap.as_ref().unwrap();

        // face tile census over the whole block table: every real
        // tile id must exist in the style; 1023 is the no-tile
        // sentinel and the only other value allowed.
        let mut max_tile = 0usize;
        let mut nonzero_faces = 0usize;
        let mut sentinel_faces = 0usize;
        for b in &map.blocks {
            for w in [b.left, b.right, b.top, b.bottom, b.lid] {
                let t = gta2::render::face_tile(w);
                if t == 1023 {
                    sentinel_faces += 1;
                } else if t != 0 {
                    nonzero_faces += 1;
                    max_tile = max_tile.max(t);
                }
            }
        }
        println!(
            "{name}: blocks={} nonzero_faces={} sentinel_faces={} max_tile={} tile_count={}",
            map.blocks.len(),
            nonzero_faces,
            sentinel_faces,
            max_tile,
            px.tile_count
        );
        assert!(max_tile < px.tile_count, "face tile id out of style range");

        // overview render + non-black fraction
        let img = gta2::render::render_overview(&gmp, &px);
        let nonblack = img.chunks(3).filter(|p| p.iter().any(|&v| v != 0)).count();
        println!("{name}: overview nonblack = {nonblack}/65536");

        // road connectivity: top block ground_type == 1 (road)
        let mut road = vec![false; 256 * 256];
        let mut road_cells = 0usize;
        for y in 0..256 {
            for x in 0..256 {
                if let Some(b) = map.top_block_at(x, y) {
                    if b.ground_type() == 1 {
                        road[y * 256 + x] = true;
                        road_cells += 1;
                    }
                }
            }
        }
        let mut with_neighbor = 0usize;
        for y in 0..256 {
            for x in 0..256 {
                if !road[y * 256 + x] {
                    continue;
                }
                let n = (x > 0 && road[y * 256 + x - 1])
                    || (x < 255 && road[y * 256 + x + 1])
                    || (y > 0 && road[(y - 1) * 256 + x])
                    || (y < 255 && road[(y + 1) * 256 + x]);
                if n {
                    with_neighbor += 1;
                }
            }
        }
        println!(
            "{name}: road cells={road_cells} with road neighbour={with_neighbor} ({:.1}%)",
            100.0 * with_neighbor as f64 / road_cells.max(1) as f64
        );

        // sprite extents vs SPRG store
        let sprg = sty.sprite_graphics_bytes.unwrap_or(0);
        let mut out_of_bounds = 0usize;
        for s in &sty.sprite_entries {
            let need = s.ptr as usize + s.w as usize * s.h as usize;
            if need > sprg {
                out_of_bounds += 1;
            }
        }
        println!(
            "{name}: sprites={} sprg_bytes={sprg} out_of_bounds={out_of_bounds}",
            sty.sprite_entries.len()
        );

        // write the overview PNG as a lab evidence artifact
        let png = gta2::render::write_png(&img, 256, 256);
        let out_path = PathBuf::from(
            "/home/hatch/workspace/rea-lab/results/INV-2026-002-evidence/phase2-render",
        )
        .join(format!("{name}-overview.png"));
        std::fs::create_dir_all(out_path.parent().unwrap()).unwrap();
        std::fs::write(&out_path, &png).unwrap();
        println!("{name}: wrote {} ({} bytes)", out_path.display(), png.len());

        // full-resolution detail render for the first district
        if name == "bil" {
            let region = gta2::render::render_region(&gmp, &px, 96, 96, 24, 24);
            let rpng = gta2::render::write_png(&region, 24 * 64, 24 * 64);
            let rpath = PathBuf::from(
                "/home/hatch/workspace/rea-lab/results/INV-2026-002-evidence/phase2-render",
            )
            .join("bil-region-96-96.png");
            std::fs::write(&rpath, &rpng).unwrap();
            println!("bil: wrote {} ({} bytes)", rpath.display(), rpng.len());
        }
    }
}
