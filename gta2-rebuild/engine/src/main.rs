//! gta2-rebuild: headless M1 runner.
//!
//! For each district: load the asset bundle from the operator's
//! own game data, render the overview frame, run the SCR VM over
//! the district's main script (declaration pass, then the main
//! thread), render the spawn region, and write a JSON run report
//! plus PNG frames into the output directory. Deterministic: no
//! randomness, no wall-clock input — the same data and step cap
//! produce byte-identical reports except the PNG hashes' inputs,
//! which are themselves the report.
//!
//! Usage:
//!   gta2-rebuild [--district bil] [--district ste] [--steps N]
//!                [--passes N] [--data DIR] [--out DIR]
//! Defaults: districts bil, ste, wil; 100000 steps per pass; 60
//! main-thread passes (runs stop at the state fixed point, well
//! before the cap); data root from GTA2_GAME_DIR (see
//! district::game_root); out `receipts/run`.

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
    format!(
        "{{\"start\":{},\"steps\":{},\"end\":\"{}\",\"final_pc\":{},\"distinct_opcodes\":{},\"functions_declared\":{},\"threads_run\":{},\"missions_launched\":{},\"histogram\":{},\"unmodelled\":{},\"dormant\":{},\"unevaluated_conditions\":{},\"anomalies\":{},\"trace\":{}}}",
        t.start,
        t.steps,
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

fn run_district(
    root: &std::path::Path,
    name: &str,
    main_steps: usize,
    max_passes: usize,
    out: &std::path::Path,
) -> Result<String, String> {
    let d = district::load(root, name)?;
    let mut world = World::new();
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

    // Declaration pass: sweep the pre-LEVELSTART region (see
    // vm.rs — declarations + dormant function bodies).
    let setup = vm.run_sweep(&mut world, 16);
    // Main thread: the compiled graph reaches LEVELEND in a single
    // pass (the completion-check cascade's back-edge returns to
    // its head, not to a loop entry), so the game loop is modelled
    // as repeated passes with world state persisting between
    // them, until the state reaches a fixed point, the level
    // finishes, a fault occurs, or the pass cap hits. Pass model
    // status: inference from the graph shape — see M1 receipt.
    let (passes_json, converged) = match &setup.end {
        Some(gta2_engine::vm::ThreadEnd::LevelStart) => {
            let start = setup.final_pc.unwrap_or(0);
            let mut passes: Vec<String> = Vec::new();
            let mut prev_hash: Option<String> = None;
            let mut converged = false;
            for pass in 0..max_passes {
                let rep = vm.run_thread(&mut world, start, main_steps, 48);
                let hash = sha256_hex(world.canonical().as_bytes());
                // Convergence projection: the M1 fixed point is
                // judged on all state except the respect map. The
                // district setup region carries one CHANGE_RESPECT
                // delta (bil #1061: gang 48, -5) that the engine
                // executes once at load; the pass fiction
                // re-executes it per pass, so respect accumulates
                // linearly while every other state component is
                // fixed from pass 2 (M2 receipt, statediff proof).
                let projected: String = world
                    .canonical()
                    .lines()
                    .filter(|l| !l.starts_with("respect "))
                    .collect::<Vec<_>>()
                    .join("\n");
                let proj_hash = sha256_hex(projected.as_bytes());
                let end_label = rep.end.as_ref().map(|e| e.label()).unwrap_or_default();
                passes.push(format!(
                    "{{\"pass\":{},\"report\":{},\"state_sha256\":\"{}\"}}",
                    pass + 1,
                    j_thread(&rep, pass == 0),
                    hash
                ));
                if end_label == "finished_level" || end_label.starts_with("fault") {
                    break;
                }
                if prev_hash.as_deref() == Some(proj_hash.as_str()) {
                    converged = true;
                    break;
                }
                prev_hash = Some(proj_hash);
            }
            (format!("[{}]", passes.join(",")), converged)
        }
        _ => ("[]".to_string(), false),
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
        "{{\"district\":\"{name}\",\"commands\":{},\"strings\":{},\"tiles\":{},\"sprites\":{},\"cars\":{},\"zones\":{},\"lights\":{},\"audio_samples\":{},\"audio_raw_bytes\":{},\"gxt_keys\":{},\"overview_rgb_sha256\":\"{}\",\"overview_png_sha256\":\"{}\",\"setup\":{},\"main_passes\":{},\"main_converged\":{},\"spawns_total\":{},\"spawn_kinds\":{},\"player_spawn\":{},\"region_png_sha256\":{},\"score\":{},\"respect\":{},\"nonzero_vars\":{},\"events\":{},\"state_trace_sha256\":\"{}\"}}",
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
        passes_json,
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
/// district: fresh world per mission, declaration sweep, then
/// passes until the mission thread ends or state converges.
/// Written to `missions.json` in the output directory.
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
            let mut vm = Vm::new(&d.main, &block);
            vm.add_mission(m.key.clone(), &m.mission, m.script_block());
            let reports = vm.run_mission_standalone(&mut world, &m.key, steps, 0, 60);
            let mut unmodelled: BTreeMap<String, usize> = BTreeMap::new();
            let mut unevaluated: BTreeMap<String, usize> = BTreeMap::new();
            let mut anomalies: Vec<String> = Vec::new();
            let mut ends: Vec<String> = Vec::new();
            let mut total_steps = 0usize;
            for r in &reports {
                total_steps += r.steps;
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
            entries.push(format!(
                "{{\"district\":\"{name}\",\"mission\":\"{}\",\"commands\":{},\"reports\":{},\"steps\":{},\"ends\":{},\"unmodelled\":{},\"unevaluated_conditions\":{},\"anomalies\":{},\"state_sha256\":\"{}\"}}",
                esc(&m.key),
                m.mission.commands.len(),
                reports.len(),
                total_steps,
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
            let mut prev: Option<String> = None;
            for _ in 0..60 {
                let rep = vm.run_thread(&mut world, start_pc, steps, 0);
                for (k, v) in &rep.unmodelled {
                    *unmodelled.entry(k.clone()).or_insert(0) += v;
                }
                for (k, v) in &rep.unevaluated_conditions {
                    *unevaluated.entry(k.clone()).or_insert(0) += v;
                }
                anomalies.extend(rep.anomalies.iter().cloned());
                let label = rep.end.as_ref().map(|e| e.label()).unwrap_or_default();
                ends.push(label.clone());
                let hash = sha256_hex(world.canonical().as_bytes());
                if label == "finished_level" || label.starts_with("fault") {
                    break;
                }
                if prev.as_deref() == Some(hash.as_str()) {
                    break;
                }
                prev = Some(hash);
            }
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
    let mut steps: usize = 100_000;
    let mut passes: usize = 60;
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
                steps = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(100_000);
            }
            "--passes" => {
                i += 1;
                passes = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(60);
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
        match run_district(&root, name, steps, passes, &out) {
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
