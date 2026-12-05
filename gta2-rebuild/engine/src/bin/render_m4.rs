//! render_m4: the M4 driver. Per district: run the main script
//! to its M3 fixed point, then render at sprite fidelity —
//! the M1 spawn region, a dense downtown region at two ticks,
//! and a camera frame with the HUD — and emit the animation
//! and light state traces plus the censuses the receipt cites.
//! Deterministic: same inputs -> byte-identical frames (the
//! receipt records two runs' hashes).

use std::collections::BTreeMap;
use std::path::PathBuf;

use gta2::render::{write_png, StylePixels};
use gta2_engine::anim::{anim_frame_at, light_on_at, light_transitions};
use gta2_engine::district;
use gta2_engine::render2::{draw_hud, render_region_m4, HudData, RegionOpts};
use gta2_engine::sha256::sha256_hex;
use gta2_engine::sprites::SpriteBank;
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

/// Clean a GXT value for display: drop a leading non-ASCII
/// control char (the values carry one — its semantics are not
/// in the format evidence) and the '#' highlight markers.
fn clean_gxt(v: &str) -> String {
    let mut s = v.to_string();
    if s.chars().next().map(|c| !c.is_ascii()).unwrap_or(false) {
        s = s.chars().skip(1).collect();
    }
    s.replace('#', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn save_frame(out: &PathBuf, name: &str, frame: &gta2_engine::render2::Frame) -> (String, String) {
    let png = write_png(&frame.rgb, frame.w, frame.h);
    std::fs::write(out.join(name), &png).unwrap();
    (sha256_hex(&frame.rgb), sha256_hex(&png))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(
        args.first()
            .cloned()
            .unwrap_or_else(|| "receipts/m4".into()),
    );
    std::fs::create_dir_all(&out).unwrap();
    let root = district::game_root();
    let data_dir = root.join("App_Executables").join("data");
    let gxt_bytes = std::fs::read(data_dir.join("e.gxt")).unwrap();
    let gxt = gta2::gxt::parse(&gxt_bytes).unwrap();
    let gxt_map: BTreeMap<&str, &str> = gxt
        .entries
        .iter()
        .map(|e| (e.key.as_str(), e.value.as_str()))
        .collect();
    println!("e.gxt keys={}", gxt.entries.len());

    let mut summary: Vec<String> = Vec::new();
    for name in ["bil", "ste", "wil"] {
        let d = district::load(&root, name).unwrap();
        let bank = SpriteBank::new(&d.sty_bytes, &d.sty).unwrap();
        let px = StylePixels::new(&d.sty_bytes, &d.sty).unwrap();
        println!("\n===== {name} =====");
        println!(
            "palette_bases={:?} sprite_bases={:?}",
            bank.palette_bases, bank.sprite_bases
        );

        // Delta mechanism proof: first five DELX entries.
        for entry in d.sty.delta_index.iter().take(5) {
            let n = entry.which_sprite as usize;
            if let Some(mut img) = bank.sprite_rgba(n, bank.default_palette(n)) {
                let before = img.rgba.clone();
                match bank.apply_delta(&mut img, entry.which_sprite, 0) {
                    Some(changed) => println!(
                        "delta sprite={} set0 changed_px={} (of {})",
                        n,
                        changed,
                        img.w * img.h
                    ),
                    None => println!("delta sprite={} set0 OUT OF BOUNDS", n),
                }
                let _ = before;
            }
        }

        // Run the main script to its fixed point (M1/M3 pattern).
        let mut world = World::new();
        world.zones = zones_of(&d);
        let block = d.script_block().to_vec();
        let mut vm = Vm::new(&d.main, &block);
        let missions = district::load_missions(&root, name).unwrap();
        for m in &missions {
            vm.add_mission(m.key.clone(), &m.mission, m.script_block());
        }
        let setup = vm.run_sweep(&mut world, 16);
        if let Some(gta2_engine::vm::ThreadEnd::LevelStart) = &setup.end {
            let start = setup.final_pc.unwrap_or(0);
            let _ = vm.run_thread(&mut world, start, 2_000_000, 0);
        }
        let state_hash = sha256_hex(world.canonical().as_bytes());
        println!(
            "world entities={} tick={} state_sha256={}",
            world.entities.len(),
            world.tick,
            &state_hash[..16]
        );

        // Arrow-flow rotation measurement: for each live car on a
        // block with exactly one arrow bit (green or red), does
        // the DMA-table heading (front-up sprite) or its opposite
        // (front-down) match the arrow's flow direction?
        let (mut up_match, mut down_match, mut tested, mut on_single_arrow) = (0, 0, 0, 0);
        if let Some(map) = &d.gmp.dmap {
            for e in world.entities.values() {
                if e.kind != gta2_engine::world::EntKind::Car {
                    continue;
                }
                let (bx, by, bz) = e.block();
                if bx < 0 || by < 0 || bz < 0 || bz >= 255 {
                    continue;
                }
                let Some(col) = map.column_at(bx as usize, by as usize) else {
                    continue;
                };
                let idx = (bz as usize).saturating_sub(col.offset as usize);
                let Some(&bnum) = col.blocks.get(idx.min(col.blocks.len().saturating_sub(1)))
                else {
                    continue;
                };
                let arrows = map.blocks[bnum as usize].arrows;
                if arrows.count_ones() != 1 {
                    continue;
                }
                on_single_arrow += 1;
                // DMA angle table: S=0, E=90, N=180, W=270.
                // Green bits 0-3 and red bits 4-7 are both
                // (left, right, up, down) = (W, E, N, S).
                let heading = match arrows {
                    0b0000_0001 | 0b0001_0000 => 270, // left = west
                    0b0000_0010 | 0b0010_0000 => 90,  // right = east
                    0b0000_0100 | 0b0100_0000 => 180, // up = north
                    0b0000_1000 | 0b1000_0000 => 0,   // down = south
                    _ => continue,
                };
                let rot = e.rot as i32;
                let d_up = (rot - heading).rem_euclid(360);
                let d_up = d_up.min(360 - d_up);
                let d_down = (rot + 180 - heading).rem_euclid(360);
                let d_down = d_down.min(360 - d_down);
                if d_up <= 15 || d_down <= 15 {
                    tested += 1;
                    if d_up <= 15 {
                        up_match += 1;
                    }
                    if d_down <= 15 {
                        down_match += 1;
                    }
                }
            }
        }
        println!(
            "arrow-flow: on_single_arrow_blocks={on_single_arrow} within_15deg={tested} front_up_matches={up_match} front_down_matches={down_match}"
        );

        // Regions.
        let spawn = world.player_spawn().unwrap();
        let (sbx, sby) = (spawn.x.div_euclid(16384), spawn.y.div_euclid(16384));
        let sx0 = (sbx - 4).clamp(0, 248) as usize;
        let sy0 = (sby - 4).clamp(0, 248) as usize;
        // Downtown: the 24x18 window with the densest city
        // fabric — score = lights + 16*live entities over
        // interior candidates (16 blocks from every map edge),
        // ties to the smallest (y0, x0). Street lighting plus
        // live population is the density that actually varies
        // across these maps. (Rejected rules, recorded in the
        // receipt: unrestricted light argmax -> map-edge
        // depots; any score with an animation term -> open
        // water, the big tile animations are lakes and rivers;
        // filled/tall fabric scores saturate — the city is
        // uniformly built and the border is a solid wall.)
        let anim_bases: std::collections::BTreeSet<u16> =
            d.gmp.animations.iter().map(|a| a.base).collect();
        let mut best: (i64, usize, usize) = (i64::MIN, 0, 0);
        let mut best_parts = (0usize, 0usize, 0usize, 0usize, 0usize);
        if let Some(map) = &d.gmp.dmap {
            for y0 in (16..=220).step_by(2) {
                for x0 in (16..=216).step_by(2) {
                    let (mut filled, mut tall, mut anim_cells) = (0usize, 0usize, 0usize);
                    for by in y0..y0 + 18 {
                        for bx in x0..x0 + 24 {
                            let Some(col) = map.column_at(bx, by) else {
                                continue;
                            };
                            if col.offset as usize + col.blocks.len() >= 4 {
                                tall += 1;
                            }
                            // Top lid tile of the column.
                            for i in (0..col.blocks.len()).rev() {
                                let b = &map.blocks[col.blocks[i] as usize];
                                if b.left == 0 && b.right == 0 && b.top == 0
                                    && b.bottom == 0 && b.lid == 0 && b.arrows == 0
                                    && b.slope_type == 0
                                {
                                    continue;
                                }
                                let t = b.lid & 0x3FF;
                                if t == 1023 {
                                    continue;
                                }
                                filled += 1;
                                if anim_bases.contains(&t) {
                                    anim_cells += 1;
                                }
                                break;
                            }
                        }
                    }
                    let nl = d
                        .gmp
                        .lights
                        .iter()
                        .filter(|l| {
                            let (lx, ly) = (l.x as i32 / 128, l.y as i32 / 128);
                            lx >= x0 as i32 && lx < x0 as i32 + 24 && ly >= y0 as i32
                                && ly < y0 as i32 + 18
                        })
                        .count();
                    let ne = world
                        .entities
                        .values()
                        .filter(|e| {
                            let (bx, by, _) = e.block();
                            bx >= x0 as i32 && bx < x0 as i32 + 24 && by >= y0 as i32
                                && by < y0 as i32 + 18
                        })
                        .count();
                    let score = nl as i64 + 16 * ne as i64;
                    if score > best.0 {
                        best = (score, x0, y0);
                        best_parts = (filled, tall, anim_cells, nl, ne);
                    }
                }
            }
        }
        let (dx0, dy0) = (best.1, best.2);
        println!(
            "spawn region 8x8 at ({sx0},{sy0}); downtown 24x18 at ({dx0},{dy0}) score={} filled={} tall={} anim_cells={} lights={} entities={}",
            best.0, best_parts.0, best_parts.1, best_parts.2, best_parts.3, best_parts.4
        );
        // Entity region: the 24x18 window holding the most live
        // entities (step 2; ties -> smallest (y0, x0)).
        let mut ebest: (usize, usize, usize) = (0, 0, 0);
        for y0 in (0..=256 - 18).step_by(2) {
            for x0 in (0..=256 - 24).step_by(2) {
                let ne = world
                    .entities
                    .values()
                    .filter(|e| {
                        let (bx, by, _) = e.block();
                        bx >= x0 as i32 && bx < x0 as i32 + 24 && by >= y0 as i32
                            && by < y0 as i32 + 18
                    })
                    .count();
                if ne > ebest.0 {
                    ebest = (ne, x0, y0);
                }
            }
        }
        println!(
            "entity region 24x18 at ({},{}) entities={}",
            ebest.1, ebest.2, ebest.0
        );

        let opts0 = RegionOpts {
            tick: 0,
            anim: true,
            lights: true,
            shade: true,
            entities: true,
        };
        // Base check: with every M4 layer off, this renderer
        // must reproduce the format layer's Phase 2 region
        // render byte-for-byte over the spawn window.
        {
            let base_opts = RegionOpts {
                tick: 0,
                anim: false,
                lights: false,
                shade: false,
                entities: false,
            };
            let (f, _) =
                render_region_m4(&bank, &px, &d.gmp, None, sx0, sy0, 8, 8, &base_opts);
            let reference = gta2::render::render_region(&d.gmp, &px, sx0, sy0, 8, 8);
            println!(
                "basecheck spawn window: m4={} format={} {}",
                &sha256_hex(&f.rgb)[..16],
                &sha256_hex(&reference)[..16],
                if f.rgb == reference { "MATCH" } else { "MISMATCH" }
            );
        }
        let (f, census) = render_region_m4(&bank, &px, &d.gmp, Some(&world), sx0, sy0, 8, 8, &opts0);
        let (rgb_h, png_h) = save_frame(&out, &format!("{name}-spawn-sprite.png"), &f);
        println!("spawn render census={census:?} rgb={} png={}", &rgb_h[..16], &png_h[..16]);
        summary.push(format!(
            "{{\"district\":\"{name}\",\"kind\":\"spawn\",\"x0\":{sx0},\"y0\":{sy0},\"w\":8,\"h\":8,\"tick\":0,\"rgb_sha256\":\"{rgb_h}\",\"png_sha256\":\"{png_h}\"}}"
        ));

        // Second downtown tick: the first tick in 1..=1200 at
        // which any animation present in the window changes
        // frame or any light centred in the window toggles —
        // the earliest tick at which the frame provably differs
        // from tick 0. Fallback 240 if nothing in the window
        // ever changes.
        let t2 = {
            let mut anims_here: Vec<&gta2::gmp::TileAnimation> = Vec::new();
            if let Some(map) = &d.gmp.dmap {
                for by in dy0..dy0 + 18 {
                    for bx in dx0..dx0 + 24 {
                        let Some(col) = map.column_at(bx, by) else {
                            continue;
                        };
                        for i in (0..col.blocks.len()).rev() {
                            let b = &map.blocks[col.blocks[i] as usize];
                            if b.left == 0 && b.right == 0 && b.top == 0 && b.bottom == 0
                                && b.lid == 0 && b.arrows == 0 && b.slope_type == 0
                            {
                                continue;
                            }
                            let t = b.lid & 0x3FF;
                            if t == 1023 {
                                continue;
                            }
                            if let Some(a) =
                                d.gmp.animations.iter().find(|a| a.base == t)
                            {
                                if !anims_here.iter().any(|x| x.base == a.base) {
                                    anims_here.push(a);
                                }
                            }
                            break;
                        }
                    }
                }
            }
            let lights_here: Vec<usize> = d
                .gmp
                .lights
                .iter()
                .enumerate()
                .filter(|(_, l)| {
                    let (lx, ly) = (l.x as i32 / 128, l.y as i32 / 128);
                    lx >= dx0 as i32 && lx < dx0 as i32 + 24 && ly >= dy0 as i32
                        && ly < dy0 as i32 + 18
                })
                .map(|(i, _)| i)
                .collect();
            let mut found = 240u64;
            for t in 1..=1200u64 {
                let anim_changed = anims_here.iter().any(|a| {
                    anim_frame_at(a, t).1 != anim_frame_at(a, 0).1
                });
                let light_changed = lights_here.iter().any(|&i| {
                    light_on_at(&d.gmp.lights[i], i, t)
                        != light_on_at(&d.gmp.lights[i], i, 0)
                });
                if anim_changed || light_changed {
                    found = t;
                    break;
                }
            }
            found
        };
        println!("downtown second tick: {t2}");
        for tick in [0u64, t2] {
            let opts = RegionOpts {
                tick,
                anim: true,
                lights: true,
                shade: true,
                entities: true,
            };
            let (f, census) =
                render_region_m4(&bank, &px, &d.gmp, Some(&world), dx0, dy0, 24, 18, &opts);
            let (rgb_h, png_h) = save_frame(&out, &format!("{name}-downtown-t{tick}.png"), &f);
            println!(
                "downtown t{tick} census={census:?} rgb={} png={}",
                &rgb_h[..16],
                &png_h[..16]
            );
            summary.push(format!(
                "{{\"district\":\"{name}\",\"kind\":\"downtown\",\"x0\":{dx0},\"y0\":{dy0},\"w\":24,\"h\":18,\"tick\":{tick},\"rgb_sha256\":\"{rgb_h}\",\"png_sha256\":\"{png_h}\"}}"
            ));
        }

        {
            let (f, census) = render_region_m4(
                &bank,
                &px,
                &d.gmp,
                Some(&world),
                ebest.1,
                ebest.2,
                24,
                18,
                &opts0,
            );
            let (rgb_h, png_h) = save_frame(&out, &format!("{name}-entities-t0.png"), &f);
            println!(
                "entity region t0 census={census:?} rgb={} png={}",
                &rgb_h[..16],
                &png_h[..16]
            );
            summary.push(format!(
                "{{\"district\":\"{name}\",\"kind\":\"entities\",\"x0\":{},\"y0\":{},\"w\":24,\"h\":18,\"tick\":0,\"rgb_sha256\":\"{rgb_h}\",\"png_sha256\":\"{png_h}\"}}",
                ebest.1, ebest.2
            ));
        }

        // Car region: a 24x18 window centred on the district's
        // lowest-slot live car, so every district's render set
        // contains at least one car at sprite fidelity even
        // where the entity field is sparse.
        if let Some((slot, car)) = world
            .entities
            .iter()
            .find(|(_, e)| e.kind == gta2_engine::world::EntKind::Car)
        {
            let (cbx, cby, _) = car.block();
            let wx0 = (cbx - 12).clamp(0, 232) as usize;
            let wy0 = (cby - 9).clamp(0, 238) as usize;
            let (f, census) =
                render_region_m4(&bank, &px, &d.gmp, Some(&world), wx0, wy0, 24, 18, &opts0);
            let (rgb_h, png_h) = save_frame(&out, &format!("{name}-car-t0.png"), &f);
            println!(
                "car region (slot {slot} model {}) at ({wx0},{wy0}) census={census:?} rgb={} png={}",
                car.model,
                &rgb_h[..16],
                &png_h[..16]
            );
            summary.push(format!(
                "{{\"district\":\"{name}\",\"kind\":\"car\",\"x0\":{wx0},\"y0\":{wy0},\"w\":24,\"h\":18,\"tick\":0,\"rgb_sha256\":\"{rgb_h}\",\"png_sha256\":\"{png_h}\"}}"
            ));
            let opts240 = RegionOpts {
                tick: 240,
                ..RegionOpts {
                    tick: 0,
                    anim: true,
                    lights: true,
                    shade: true,
                    entities: true,
                }
            };
            let (f, census) =
                render_region_m4(&bank, &px, &d.gmp, Some(&world), wx0, wy0, 24, 18, &opts240);
            let (rgb_h, png_h) = save_frame(&out, &format!("{name}-car-t240.png"), &f);
            println!(
                "car region t240 census={census:?} rgb={} png={}",
                &rgb_h[..16],
                &png_h[..16]
            );
            summary.push(format!(
                "{{\"district\":\"{name}\",\"kind\":\"car\",\"x0\":{wx0},\"y0\":{wy0},\"w\":24,\"h\":18,\"tick\":240,\"rgb_sha256\":\"{rgb_h}\",\"png_sha256\":\"{png_h}\"}}"
            ));
        }

        // MOBJ region (only ste has map objects): a 24x18 window
        // centred on the cluster, so the MOBJ layer is exercised
        // in a render, not just in the census.
        if !d.gmp.objects.is_empty() {
            let (mut minx, mut miny, mut maxx, mut maxy) = (i32::MAX, i32::MAX, 0, 0);
            for o in &d.gmp.objects {
                let (bx, by) = (o.x as i32 / 128, o.y as i32 / 128);
                minx = minx.min(bx);
                maxx = maxx.max(bx);
                miny = miny.min(by);
                maxy = maxy.max(by);
            }
            // Align the window to the cluster's bounding box
            // when the box fits inside it (ste's box is exactly
            // 18 rows tall — a centred window clips a row).
            let wx0 = if maxx - minx < 24 {
                minx.clamp(0, 232)
            } else {
                (minx + maxx) / 2 - 12
            } as usize;
            let wy0 = if maxy - miny < 18 {
                miny.clamp(0, 238)
            } else {
                (miny + maxy) / 2 - 9
            } as usize;
            let (f, census) =
                render_region_m4(&bank, &px, &d.gmp, Some(&world), wx0, wy0, 24, 18, &opts0);
            let (rgb_h, png_h) = save_frame(&out, &format!("{name}-mobj-t0.png"), &f);
            println!(
                "mobj region at ({wx0},{wy0}) census={census:?} rgb={} png={}",
                &rgb_h[..16],
                &png_h[..16]
            );
            summary.push(format!(
                "{{\"district\":\"{name}\",\"kind\":\"mobj\",\"x0\":{wx0},\"y0\":{wy0},\"w\":24,\"h\":18,\"tick\":0,\"rgb_sha256\":\"{rgb_h}\",\"png_sha256\":\"{png_h}\"}}"
            ));
        }

        // Camera frame + HUD: camera centred on the player spawn.
        let cx0 = (sbx - 12).clamp(0, 232);
        let cy0 = (sby - 9).clamp(0, 238);
        world.set_camera(
            cx0 * 16384,
            cy0 * 16384,
            (cx0 + 24) * 16384,
            (cy0 + 18) * 16384,
        );
        println!(
            "camera at ({cx0},{cy0}) onscreen_items={:?}",
            world.onscreen_items
        );
        let (f, census) = render_region_m4(
            &bank,
            &px,
            &d.gmp,
            Some(&world),
            cx0 as usize,
            cy0 as usize,
            24,
            18,
            &opts0,
        );
        let mut f = f;
        let prog = vm.main_program();
        let respect: Vec<(String, i32)> = world
            .respect
            .iter()
            .map(|(gid, v)| {
                (
                    prog.string_value(*gid)
                        .unwrap_or("<gang?>")
                        .to_string(),
                    *v,
                )
            })
            .collect();
        let zone_name = world
            .zones
            .iter()
            .filter(|z| {
                z.zone_type == 1
                    && sbx >= z.x && sbx < z.x + z.w && sby >= z.y && sby < z.y + z.h
            })
            .min_by_key(|z| z.w * z.h)
            .map(|z| {
                // Zone names are GXT keys (measured: "m14" ->
                // "Tedium", "m28" -> "Morton", "m42" ->
                // "Avalon"); fall back to the raw name.
                gxt_map
                    .get(z.name.as_str())
                    .map(|v| clean_gxt(v))
                    .unwrap_or_else(|| z.name.clone())
            });
        let brief = world.briefs.iter().next_back().and_then(|id| {
            gxt_map
                .get(id.to_string().as_str())
                .map(|v| clean_gxt(v))
        });
        println!(
            "hud: score={} mult={} respect={respect:?} zone={zone_name:?} brief={brief:?}",
            world.score, world.multiplier
        );
        draw_hud(
            &mut f,
            &bank,
            &HudData {
                score: world.score,
                multiplier: world.multiplier,
                respect,
                zone_name,
                brief,
            },
        );
        let (rgb_h, png_h) = save_frame(&out, &format!("{name}-camera-hud.png"), &f);
        println!(
            "camera render census={census:?} rgb={} png={}",
            &rgb_h[..16],
            &png_h[..16]
        );
        summary.push(format!(
            "{{\"district\":\"{name}\",\"kind\":\"camera_hud\",\"x0\":{cx0},\"y0\":{cy0},\"w\":24,\"h\":18,\"tick\":0,\"rgb_sha256\":\"{rgb_h}\",\"png_sha256\":\"{png_h}\"}}"
        ));

        // Animation trace: frame index of every animation over
        // ticks [0, 600), plus distinct tiles seen.
        let mut trace = String::new();
        for a in &d.gmp.animations {
            let mut frames = Vec::new();
            let mut distinct: Vec<u16> = Vec::new();
            for t in 0..600u64 {
                let (tile, idx, _) = anim_frame_at(a, t);
                frames.push(idx.to_string());
                if !distinct.contains(&tile) {
                    distinct.push(tile);
                }
            }
            trace.push_str(&format!(
                "ANIM base={} frame_rate={} repeat={} len={} distinct_tiles={:?} frames[0..600]={}\n",
                a.base,
                a.frame_rate,
                a.repeat,
                a.tiles.len(),
                distinct,
                frames.join(",")
            ));
        }
        std::fs::write(out.join(format!("{name}-anim-trace.txt")), &trace).unwrap();
        println!(
            "anim trace: {} anims, sha256={}",
            d.gmp.animations.len(),
            &sha256_hex(trace.as_bytes())[..16]
        );

        // Light trace: class census + transitions of the
        // animated lights over [0, 600).
        let mut ltrace = String::new();
        let mut steady = 0usize;
        let mut animated = 0usize;
        for (i, l) in d.gmp.lights.iter().enumerate() {
            if l.on_time == 0 {
                steady += 1;
                continue;
            }
            animated += 1;
            let tr = light_transitions(l, i, 600);
            ltrace.push_str(&format!(
                "LIGHT idx={} argb={:08x} pos_blocks=({:.2},{:.2}) radius={:.2} intensity={} on={} off={} shape={} transitions[0..600)={:?}\n",
                i,
                l.argb,
                l.x as f32 / 128.0,
                l.y as f32 / 128.0,
                l.radius as f32 / 128.0,
                l.intensity,
                l.on_time,
                l.off_time,
                l.shape,
                &tr[..tr.len().min(16)]
            ));
        }
        let on_counts: Vec<String> = (0..600u64)
            .step_by(20)
            .map(|t| {
                d.gmp
                    .lights
                    .iter()
                    .enumerate()
                    .filter(|(i, l)| light_on_at(l, *i, t))
                    .count()
                    .to_string()
            })
            .collect();
        ltrace.push_str(&format!(
            "steady={} animated={} lights_on_at_ticks_0..600_step20={}\n",
            steady,
            animated,
            on_counts.join(",")
        ));
        std::fs::write(out.join(format!("{name}-light-trace.txt")), &ltrace).unwrap();
        println!(
            "light trace: steady={steady} animated={animated} sha256={}",
            &sha256_hex(ltrace.as_bytes())[..16]
        );
    }

    // POINT_ONSCREEN end-to-end: bil_kh2 polls points
    // (232.5, 61.5) and (239.5, 61.5). Run it standalone with
    // no camera, then with a camera covering both points, and
    // compare the thread outcomes.
    {
        let d = district::load(&root, "bil").unwrap();
        let missions = district::load_missions(&root, "bil").unwrap();
        let m = missions.iter().find(|m| m.key == "bil_kh2.scr").unwrap();
        for (label, camera) in [
            ("no-camera", None),
            ("camera-on-points", Some((220 * 16384, 50 * 16384, 245 * 16384, 75 * 16384))),
        ] {
            let mut world = World::new();
            world.zones = zones_of(&d);
            if let Some((x0, y0, x1, y1)) = camera {
                world.set_camera(x0, y0, x1, y1);
            }
            let block = d.script_block().to_vec();
            let mut vm = Vm::new(&d.main, &block);
            vm.add_mission(m.key.clone(), &m.mission, m.script_block());
            let reports = vm.run_mission_standalone(&mut world, &m.key, 200_000, 0, 1_000_000);
            for (i, r) in reports.iter().enumerate() {
                println!(
                    "kh2 {label} report{i}: steps={} ticks={} end={} quiescent={} waiting={:?} onscreen_items={}",
                    r.steps,
                    r.ticks,
                    r.end.as_ref().map(|e| e.label()).unwrap_or_default(),
                    r.quiescent,
                    r.waiting_at,
                    world.onscreen_items.len()
                );
            }
        }
    }

    std::fs::write(
        out.join("m4-summary.json"),
        format!("[\n{}\n]\n", summary.join(",\n")),
    )
    .unwrap();
    println!("\nwrote {} summary rows", summary.len());
}
