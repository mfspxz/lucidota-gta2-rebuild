//! gta2-rebuild: headless M3 runner.
//!
//! For each district: load the asset bundle from the operator's
//! own game data, render the overview frame, run the SCR VM over
//! the district's main script (declaration sweep, then the main
//! thread under the M3 cooperative tick scheduler), render the
//! spawn region, and write a JSON run report plus PNG frames into
//! the output directory. Deterministic: no randomness, no
//! wall-clock input — the same data and step cap produce
//! byte-identical reports except the PNG hashes' inputs, which
//! are themselves the report.
//!
//! Usage:
//!   gta2-rebuild [--district bil] [--district ste] [--steps N]
//!                [--data DIR] [--out DIR]
//! Defaults: districts bil, ste, wil; 200000 steps per run; data
//! root from GTA2_GAME_DIR (see district::game_root); out
//! `receipts/run`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use gta2_engine::district;
use gta2_engine::render_headless;
use gta2_engine::sha256::sha256_hex;
use gta2_engine::vm::{ThreadReport, Vm};
use gta2_engine::world::World;

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn j_map(m: &BTreeMap<String, usize>) -> String {
    let inner: Vec<String> = m
        .iter()
        .map(|(k, v)| format!("\"{}\":{}", esc(k), v))
        .collect();
    format!("{{{}}}", inner.join(","))
}

fn j_strs(v: &[String]) -> String {
    let inner: Vec<String> = v.iter().map(|s| format!("\"{}\"", esc(s))).collect();
    format!("[{}]", inner.join(","))
}

fn j_thread(t: &ThreadReport, with_trace: bool) -> String {
    let waiting: Vec<String> = t.waiting_at.iter().map(|p| p.to_string()).collect();
    format!(
        "{{\"start\":{},\"steps\":{},\"ticks\":{},\"quiescent\":{},\"waiting_at\":[{}],\"end\":\"{}\",\"final_pc\":{},\"distinct_opcodes\":{},\"functions_declared\":{},\"threads_run\":{},\"missions_launched\":{},\"histogram\":{},\"unmodelled\":{},\"dormant\":{},\"unevaluated_conditions\":{},\"anomalies\":{},\"trace\":{}}}",
        t.start,
        t.steps,
        t.ticks,
        t.quiescent,
        waiting.join(","),
        esc(&t.end.as_ref().map(|e| e.label()).unwrap_or_default()),
        t.final_pc.map(|p| p.to_string()).unwrap_or_else(|| "null".into()),
        t.histogram.len(),
        t.functions_declared,
        t.threads_run,
        j_strs(&t.missions_launched),
        j_map(&t.histogram),
        j_map(&t.unmodelled),
        j_map(&t.dormant),
        j_map(&t.unevaluated_conditions),
        j_strs(&t.anomalies),
        if with_trace { j_strs(&t.trace) } else { "[]".to_string() },
    )
}

/// The district's GMP zones as world zone rects (M3: the zone
/// conditions resolve script strings against these).
fn world_zones(d: &district::District) -> Vec<gta2_engine::world::ZoneRect> {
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

fn run_district(
    root: &std::path::Path,
    name: &str,
    main_steps: usize,
    out: &std::path::Path,
) -> Result<String, String> {
    let d = district::load(root, name)?;
    let mut world = World::new();
    world.zones = world_zones(&d);
    let block = d.script_block().to_vec();
    let mut vm = Vm::new(&d.main, &block);
    // Register the district's mission overlays so a LAUNCH_MISSION
    // on a taken path can resolve and run them (M2).
    let missions = district::load_missions(root, name)?;
    for m in &missions {
        vm.add_mission(m.key.clone(), &m.mission, m.script_block());
    }

    // Render the overview before execution (the map as shipped).
    let overview = render_headless::overview(&d.sty_bytes, &d.sty, &d.gmp)?;
    let overview_path = out.join(format!("{name}-overview.png"));
    std::fs::write(&overview_path, &overview.png).map_err(|e| format!("write png: {e}"))?;

    // Declaration sweep: the pre-LEVELSTART region (see vm.rs —
    // declarations + dormant function bodies).
    let setup = vm.run_sweep(&mut world, 16);
    // Main thread under the M3 tick scheduler: the thread runs
    // exactly once from the LEVELSTART successor; threads block
    // on DELAY timers and LOCATE waits and the clock
    // fast-forwards between wakes. The run ends at LEVELEND,
    // quiescence, or the step cap. A second, resume run then
    // proves the fixed point: at quiescence it executes zero
    // steps and the full canonical state hash (no projection —
    // M2's respect exclusion is gone with the pass fiction that
    // caused the drift) is unchanged.
    let (run_json, converged) = match &setup.end {
        Some(gta2_engine::vm::ThreadEnd::LevelStart) => {
            let start = setup.final_pc.unwrap_or(0);
            let rep = vm.run_thread(&mut world, start, main_steps, 48);
            let hash1 = sha256_hex(world.canonical().as_bytes());
            let rep2 = vm.run_thread(&mut world, start, main_steps, 0);
            let hash2 = sha256_hex(world.canonical().as_bytes());
            let converged = rep2.steps == 0 && hash1 == hash2;
            (
                format!(
                    "{{\"run\":{},\"state_sha256\":\"{}\",\"resume\":{},\"resume_state_sha256\":\"{}\"}}",
                    j_thread(&rep, true),
                    hash1,
                    j_thread(&rep2, false),
                    hash2
                ),
                converged,
            )
        }
        _ => ("null".to_string(), false),
    };

    // Spawn-region render at the player spawn (SCR_f raw / 16384 =
    // block coordinates; floats only at this render boundary).
    let (spawn_json, region) = match world.player_spawn() {
        Some(sp) => {
            let bx = sp.x.div_euclid(16384);
            let by = sp.y.div_euclid(16384);
            let r = render_headless::region(&d.sty_bytes, &d.sty, &d.gmp, bx, by, 8, 8)?;
            let path = out.join(format!("{name}-spawn-region.png"));
            std::fs::write(&path, &r.png).map_err(|e| format!("write png: {e}"))?;
            (
                format!(
                    "{{\"command_index\":{},\"x_raw\":{},\"y_raw\":{},\"z_raw\":{},\"rot\":{},\"block_x\":{},\"block_y\":{}}}",
                    sp.command_index, sp.x, sp.y, sp.z, sp.rot, bx, by
                ),
                Some(r),
            )
        }
        None => ("null".to_string(), None),
    };

    let spawn_kinds: BTreeMap<String, usize> = {
        let mut m = BTreeMap::new();
        for s in &world.spawns {
            *m.entry(s.kind.clone()).or_insert(0) += 1;
        }
        m
    };
    let respect_json = {
        let inner: Vec<String> = world
            .respect
            .iter()
            .map(|(k, v)| format!("\"{k}\":{v}"))
            .collect();
        format!("{{{}}}", inner.join(","))
    };
    let state_hash = sha256_hex(world.canonical().as_bytes());
    let nonzero_vars = world.vars.iter().filter(|&&v| v != 0).count();

    Ok(format!(
        "{{\"district\":\"{name}\",\"commands\":{},\"strings\":{},\"tiles\":{},\"sprites\":{},\"cars\":{},\"zones\":{},\"lights\":{},\"audio_samples\":{},\"audio_raw_bytes\":{},\"gxt_keys\":{},\"overview_rgb_sha256\":\"{}\",\"overview_png_sha256\":\"{}\",\"setup\":{},\"main_run\":{},\"main_converged\":{},\"spawns_total\":{},\"spawn_kinds\":{},\"player_spawn\":{},\"region_png_sha256\":{},\"score\":{},\"respect\":{},\"nonzero_vars\":{},\"events\":{},\"state_trace_sha256\":\"{}\"}}",
        d.main.commands.len(),
        d.main.strings.len(),
        d.sty.tile_count.unwrap_or(0),
        d.sty.sprite_entries.len(),
        d.sty.cars.len(),
        d.gmp.zones.len(),
        d.gmp.lights.len(),
        d.audio_samples.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
        d.audio_raw_bytes.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
        d.gxt_keys.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
        overview.rgb_sha256,
        overview.png_sha256,
        j_thread(&setup, true),
        run_json,
        converged,
        world.spawns.len(),
        j_map(&spawn_kinds),
        spawn_json,
        region.map(|r| format!("\"{}\"", r.png_sha256)).unwrap_or_else(|| "null".into()),
        world.score,
        respect_json,
        nonzero_vars,
        j_strs(&world.events),
        state_hash,
    ))
}

/// Standalone verification of every mission script of every
/// district: fresh world per mission (with the district's zones),
/// declaration sweep, then one tick-scheduled run to quiescence,
/// end, or cap. Written to `missions.json` in the output
/// directory.
fn run_missions(
    root: &std::path::Path,
    steps: usize,
    out: &std::path::Path,
) -> Result<String, String> {
    let mut entries: Vec<String> = Vec::new();
    for name in ["bil", "ste", "wil"] {
        let d = district::load(root, name)?;
        let block = d.script_block().to_vec();
        let missions = district::load_missions(root, name)?;
        for m in &missions {
            let mut world = World::new();
            world.zones = world_zones(&d);
            let mut vm = Vm::new(&d.main, &block);
            vm.add_mission(m.key.clone(), &m.mission, m.script_block());
            let reports = vm.run_mission_standalone(&mut world, &m.key, steps, 0, 1_000_000);
            let mut unmodelled: BTreeMap<String, usize> = BTreeMap::new();
            let mut unevaluated: BTreeMap<String, usize> = BTreeMap::new();
            let mut anomalies: Vec<String> = Vec::new();
            let mut ends: Vec<String> = Vec::new();
            let mut total_steps = 0usize;
            let mut total_ticks = 0u64;
            let mut quiescent = false;
            let mut waiting_at: Vec<u16> = Vec::new();
            for r in &reports {
                total_steps += r.steps;
                total_ticks += r.ticks;
                quiescent = r.quiescent;
                waiting_at = r.waiting_at.clone();
                for (k, v) in &r.unmodelled {
                    *unmodelled.entry(k.clone()).or_insert(0) += v;
                }
                for (k, v) in &r.unevaluated_conditions {
                    *unevaluated.entry(k.clone()).or_insert(0) += v;
                }
                anomalies.extend(r.anomalies.iter().cloned());
                ends.push(r.end.as_ref().map(|e| e.label()).unwrap_or_default());
            }
            let hash = sha256_hex(world.canonical().as_bytes());
            let waiting_json: Vec<String> =
                waiting_at.iter().map(|p| p.to_string()).collect();
            entries.push(format!(
                "{{\"district\":\"{name}\",\"mission\":\"{}\",\"commands\":{},\"reports\":{},\"steps\":{},\"ticks\":{},\"quiescent\":{},\"waiting_at\":[{}],\"ends\":{},\"unmodelled\":{},\"unevaluated_conditions\":{},\"anomalies\":{},\"state_sha256\":\"{}\"}}",
                esc(&m.key),
                m.mission.commands.len(),
                reports.len(),
                total_steps,
                total_ticks,
                quiescent,
                waiting_json.join(","),
                j_strs(&ends),
                j_map(&unmodelled),
                j_map(&unevaluated),
                j_strs(&anomalies),
                hash,
            ));
        }
    }
    let json = format!("[{}]", entries.join(","));
    let path = out.join("missions.json");
    std::fs::write(&path, format!("{json}\n")).map_err(|e| format!("write missions: {e}"))?;
    Ok(format!("missions: ok -> {}", path.display()))
}

/// Verification of every other main script shipped in `data/`
/// (multiplayer variants and the lorne/mike test mains): sweep +
/// passes in a fresh world, fault and unmodelled status recorded
/// in `mains.json`. The three district mains are covered in depth
/// by run_district and excluded here.
fn run_other_mains(
    root: &std::path::Path,
    steps: usize,
    out: &std::path::Path,
) -> Result<String, String> {
    let data_dir = root.join("App_Executables").join("data");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&data_dir)
        .map_err(|e| format!("read data dir: {e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .map(|x| x.to_string_lossy().to_lowercase() == "scr")
                .unwrap_or(false)
        })
        .collect();
    paths.sort();
    let mut entries: Vec<String> = Vec::new();
    for path in paths {
        let fname = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if ["bil.scr", "ste.scr", "wil.scr"]
            .contains(&fname.to_lowercase().as_str())
        {
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("read {fname}: {e}"))?;
        let parsed = gta2::scr::parse(&bytes).map_err(|e| format!("parse {fname}: {e}"))?;
        let gta2::scr::Scr::Main(main) = parsed else {
            entries.push(format!(
                "{{\"file\":\"{}\",\"kind\":\"mission-in-data-root\"}}",
                esc(&fname)
            ));
            continue;
        };
        let start = gta2::scr::MAIN_POINTERS * 2;
        let block = bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES].to_vec();
        let mut world = World::new();
        let mut vm = Vm::new(&main, &block);
        let sweep = vm.run_sweep(&mut world, 0);
        let mut unmodelled = sweep.unmodelled.clone();
        let mut unevaluated = sweep.unevaluated_conditions.clone();
        let mut ends: Vec<String> = vec![sweep
            .end
            .as_ref()
            .map(|e| e.label())
            .unwrap_or_default()];
        let mut anomalies = sweep.anomalies.clone();
        if matches!(sweep.end, Some(gta2_engine::vm::ThreadEnd::LevelStart)) {
            let start_pc = sweep.final_pc.unwrap_or(0);
            let rep = vm.run_thread(&mut world, start_pc, steps, 0);
            for (k, v) in &rep.unmodelled {
                *unmodelled.entry(k.clone()).or_insert(0) += v;
            }
            for (k, v) in &rep.unevaluated_conditions {
                *unevaluated.entry(k.clone()).or_insert(0) += v;
            }
            anomalies.extend(rep.anomalies.iter().cloned());
            ends.push(rep.end.as_ref().map(|e| e.label()).unwrap_or_default());
        }
        let hash = sha256_hex(world.canonical().as_bytes());
        entries.push(format!(
            "{{\"file\":\"{}\",\"commands\":{},\"ends\":{},\"unmodelled\":{},\"unevaluated_conditions\":{},\"anomalies\":{},\"state_sha256\":\"{}\"}}",
            esc(&fname),
            main.commands.len(),
            j_strs(&ends),
            j_map(&unmodelled),
            j_map(&unevaluated),
            j_strs(&anomalies),
            hash,
        ));
    }
    let json = format!("[{}]", entries.join(","));
    let path = out.join("mains.json");
    std::fs::write(&path, format!("{json}\n")).map_err(|e| format!("write mains: {e}"))?;
    Ok(format!("mains: ok -> {}", path.display()))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut districts: Vec<String> = Vec::new();
    let mut steps: usize = 200_000;
    let mut out = PathBuf::from("receipts/run");
    let mut data: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--district" => {
                i += 1;
                districts.push(args.get(i).cloned().unwrap_or_default());
            }
            "--steps" => {
                i += 1;
                steps = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(200_000);
            }
            "--passes" => {
                // M2 compatibility: accepted and ignored — the
                // M3 tick scheduler has no passes.
                i += 1;
            }
            "--out" => {
                i += 1;
                out = PathBuf::from(args.get(i).cloned().unwrap_or_default());
            }
            "--data" => {
                i += 1;
                data = args.get(i).map(PathBuf::from);
            }
            other => {
                eprintln!("unknown argument: {other}");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    if districts.is_empty() {
        districts = vec!["bil".into(), "ste".into(), "wil".into()];
    }
    let root = data.unwrap_or_else(district::game_root);
    if let Err(e) = std::fs::create_dir_all(&out) {
        eprintln!("cannot create {}: {e}", out.display());
        return ExitCode::FAILURE;
    }
    let mut failed = false;
    for name in &districts {
        match run_district(&root, name, steps, &out) {
            Ok(json) => {
                let path = out.join(format!("{name}.json"));
                if let Err(e) = std::fs::write(&path, format!("{json}\n")) {
                    eprintln!("{name}: write report: {e}");
                    failed = true;
                    continue;
                }
                println!("{name}: ok -> {}", path.display());
            }
            Err(e) => {
                eprintln!("{name}: FAILED: {e}");
                failed = true;
            }
        }
    }
    match run_missions(&root, steps, &out) {
        Ok(msg) => println!("{msg}"),
        Err(e) => {
            eprintln!("missions: FAILED: {e}");
            failed = true;
        }
    }
    match run_other_mains(&root, steps, &out) {
        Ok(msg) => println!("{msg}"),
        Err(e) => {
            eprintln!("mains: FAILED: {e}");
            failed = true;
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
