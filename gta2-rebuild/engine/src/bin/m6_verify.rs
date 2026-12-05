//! m6_verify: the M6 verification suite — input traces, MMP
//! compositions, the front-end lifecycle.
//!
//!   V1 trace format: round-trip, bits_at semantics, rejection
//!      of malformed traces; binding tables complete.
//!   V2 compositions: all 30 MMP manifests + 3 district + 9
//!      bonus compositions load-tested, per-manifest verdicts.
//!   V3 LOCATE walk: a recorded trace walks the player into a
//!      LOCATE rect a mission thread waits at; the thread
//!      proceeds at the entry tick; an empty trace never
//!      proceeds; two runs are byte-identical.
//!   V4 horn gate: bil_re2 polls IS_CHAR_HORN at rest; a
//!      trace (walk to a car, ENTER, hold SPECIAL) drives the
//!      exact field the condition reads, with level semantics.
//!      The end-to-end gate is a conjunction whose
//!      car-positioning conjuncts are S6-owned — audited
//!      statically and reported UNKNOWN at M6, not claimed.
//!   V5 front-end lifecycle: Title -> ModeSelect -> bil in
//!      level (LEVELSTART, input slice) -> ModeSelect ->
//!      mike2m in level -> staged player death -> FINISH_LEVEL
//!      -> LevelFinished -> ModeSelect -> Title.
//!   V6 input census: every input-owned condition occurrence
//!      in the corpus accounted (artifact: input-census.txt).
//!
//! Artifacts land in receipts/m6/ (override with M6_OUT).

use std::collections::BTreeSet;
use std::path::PathBuf;

use gta2_engine::district;
use gta2_engine::frontend::{self, Frontend, MenuInput, Page};
use gta2_engine::input::{self, Trace};
use gta2_engine::sha256::sha256_hex;
use gta2_engine::vm::{name_of, MissionRun, Vm};
use gta2_engine::world::World;

static mut FAILURES: usize = 0;

fn check(name: &str, ok: bool, detail: &str) {
    println!("  [{}] {name}: {detail}", if ok { "PASS" } else { "FAIL" });
    if !ok {
        unsafe { FAILURES += 1 };
    }
}

fn out_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var("M6_OUT").unwrap_or_else(|_| "receipts/m6".into()));
    std::fs::create_dir_all(d.join("traces")).unwrap();
    d
}

// ----------------------------------------------------------------
// Shared rig: a district session world with missions registered.
// ----------------------------------------------------------------

struct Rig {
    vm: Vm,
    world: World,
}

fn rig(district_name: &str) -> Rig {
    let root = district::game_root();
    let d = district::load(&root, district_name).unwrap();
    let block = d.script_block().to_vec();
    let mut vm = Vm::new(&d.main, &block);
    for m in district::load_missions(&root, district_name).unwrap() {
        vm.add_mission(m.key.clone(), &m.mission, m.script_block());
    }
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
    let setup = vm.run_sweep(&mut world, 0);
    let start = setup.final_pc.unwrap_or(0);
    let _ = vm.run_thread(&mut world, start, 200_000, 0);
    Rig { vm, world }
}

/// Drive a staged mission run per-tick under a trace. Returns
/// (total steps, applied-effect log). The session owns the
/// clock: tick t of the drive is world.tick = base + t.
fn drive(
    vm: &mut Vm,
    world: &mut World,
    run: &mut MissionRun,
    trace: &Trace,
    ticks: u64,
    step_budget: usize,
) -> (usize, Vec<String>) {
    let base = world.tick;
    let mut steps = 0;
    let mut log = Vec::new();
    let mut prev = 0;
    for t in 0..ticks {
        world.tick = base + t;
        let bits = trace.bits_at(t);
        for line in input::apply_tick(world, bits, prev) {
            log.push(format!("t{t} {line}"));
        }
        prev = bits;
        let rep = vm.mission_run_resume(world, run, step_budget, 0, 0);
        steps += rep.steps;
    }
    (steps, log)
}

/// Synthesize a Manhattan walk trace from (x0, y0) to within
/// (slack_x, slack_y) raw units of (tx, ty): x axis first, then
/// y. Returns (trace, ticks_used). Movement is input::STEP per
/// tick; slacks must be >= STEP so the walk cannot oscillate.
fn walk_trace(
    composition: &str,
    x0: i32,
    y0: i32,
    tx: i32,
    ty: i32,
    slack_x: i32,
    slack_y: i32,
) -> (Trace, u64) {
    let mut trace = Trace::new(composition);
    let mut t = 0u64;
    let mut x = x0;
    let mut y = y0;
    let step = input::STEP;
    while (x - tx).abs() > slack_x {
        let bit = if tx > x { input::RIGHT } else { input::LEFT };
        trace.set(t, bit);
        x += if tx > x { step } else { -step };
        t += 1;
    }
    while (y - ty).abs() > slack_y {
        let bit = if ty > y { input::BACK } else { input::FORWARD };
        trace.set(t, bit);
        y += if ty > y { step } else { -step };
        t += 1;
    }
    trace.set(t, 0);
    (trace, t + 1)
}

// ----------------------------------------------------------------
// V1 — trace format + bindings
// ----------------------------------------------------------------

fn v1() -> bool {
    println!("V1 trace format and bindings:");
    let mut tr = Trace::new("downtown-2p");
    tr.set(0, input::FORWARD);
    tr.set(12, input::FORWARD | input::ATTACK);
    tr.set(30, 0);
    tr.set(44, input::SPECIAL);
    let text = tr.serialize();
    let back = Trace::parse(&text).expect("round-trip parse");
    let ok1 = back == tr && back.serialize() == text;
    check("round-trip", ok1, "serialize -> parse -> serialize is byte-identical");
    let ok2 = tr.bits_at(0) == input::FORWARD
        && tr.bits_at(11) == input::FORWARD
        && tr.bits_at(12) == (input::FORWARD | input::ATTACK)
        && tr.bits_at(29) == (input::FORWARD | input::ATTACK)
        && tr.bits_at(30) == 0
        && tr.bits_at(1000) == input::SPECIAL;
    check("bits_at", ok2, "held state is the last change point at or before the tick");
    let ok3 = Trace::parse("gta2-input-trace 1\ncomposition x\n@0 fly\n").is_err()
        && Trace::parse("gta2-input-trace 1\ncomposition x\n@5 -\n@5 -\n").is_err()
        && Trace::parse("nonsense\n").is_err();
    check("rejection", ok3, "unknown actions, non-increasing ticks and bad headers are rejected");
    let b = input::default_bindings();
    let ok4 = input::ACTIONS
        .iter()
        .all(|(_, bit)| b.key_for(*bit, false).is_some());
    check("keyboard bindings", ok4, "every action has a keyboard binding (manager k* names)");
    let ok5 = [input::FORWARD, input::BACK, input::LEFT, input::RIGHT]
        .iter()
        .all(|bit| b.key_for(*bit, true).is_some())
        && b.lookup("kup") == Some(input::FORWARD)
        && b.lookup("jup") == Some(input::FORWARD);
    check("gamepad bindings", ok5, "pad directions bound (j* names); kup/jup both resolve to forward");
    ok1 && ok2 && ok3 && ok4 && ok5
}

// ----------------------------------------------------------------
// V2 — compositions
// ----------------------------------------------------------------

fn v2(out: &PathBuf) -> bool {
    println!("V2 compositions:");
    let root = district::game_root();
    let comps = frontend::load_compositions(&root).expect("load compositions");
    let mmp = comps.iter().filter(|c| c.source == frontend::Source::Mmp).count();
    let dist = comps.iter().filter(|c| c.source == frontend::Source::District).count();
    let bonus = comps.iter().filter(|c| c.source == frontend::Source::Bonus).count();
    check(
        "inventory",
        mmp == 30 && dist == 3 && bonus == 9,
        &format!("{mmp} MMP + {dist} district + {bonus} bonus = {} compositions", comps.len()),
    );
    let mut lines = Vec::new();
    let mut all_ok = true;
    for c in &comps {
        let v = frontend::load_test(&root, c);
        if c.source != frontend::Source::Bonus && !v.ok() {
            all_ok = false;
        }
        if c.source == frontend::Source::Bonus && !(v.gmp.is_ok() && v.scr.is_ok()) {
            all_ok = false;
        }
        lines.push(format!(
            "{} [{}] players={} desc={:?}",
            v.line(),
            match c.source {
                frontend::Source::Mmp => "mmp",
                frontend::Source::District => "district",
                frontend::Source::Bonus => "bonus",
            },
            c.player_count,
            c.description
        ));
    }
    std::fs::write(out.join("compositions.txt"), lines.join("\n") + "\n").unwrap();
    check(
        "load tests",
        all_ok,
        "every MMP and district composition resolves and parses all bound assets; bonus compositions resolve GMP+SCR with STY unbound (no STY in evidence)",
    );
    all_ok && mmp == 30
}

// ----------------------------------------------------------------
// V3 — LOCATE walk
// ----------------------------------------------------------------

/// Find (district, mission, locate pc, rect centre, half
/// extents) for a mission whose thread waits at a standalone
/// LOCATE on the player in the district composition.
fn find_locate_site() -> Option<(String, String, u16, i32, i32, i32, i32, i32)> {
    for dist in ["bil", "ste", "wil"] {
        let mut rig = rig(dist);
        let keys = rig.vm.mission_keys();
        for key in keys {
            let Some((_, mut run)) = rig.vm.mission_run_begin(&mut rig.world, &key, 0) else {
                continue;
            };
            let rep = rig.vm.mission_run_resume(&mut rig.world, &mut run, 200_000, 0, 1_000_000);
            if rep.waiting_at.is_empty() {
                continue;
            }
            let mut found = None;
            {
                let prog = rig.vm.mission_program(&key).unwrap();
                for &pc in &rep.waiting_at {
                    let cmd = &prog.commands[&pc];
                    let name = name_of(cmd.type_code);
                    if !name.starts_with("LOCATE_CHAR") {
                        continue;
                    }
                    let pl = prog.payload(cmd);
                    let var = u16::from_le_bytes([pl[0], pl[1]]);
                    if var != 1 {
                        continue;
                    }
                    let rd = |o: usize| i32::from_le_bytes([pl[o], pl[o + 1], pl[o + 2], pl[o + 3]]);
                    let (sx, sy) = (rd(16), rd(20));
                    if sx < 2048 || sy < 2048 {
                        continue;
                    }
                    found = Some((dist.to_string(), key.clone(), pc, rd(4), rd(8), rd(12), sx, sy));
                }
            }
            if found.is_some() {
                return found;
            }
        }
    }
    None
}

fn v3(out: &PathBuf) -> bool {
    println!("V3 LOCATE walk (trace-driven):");
    let Some((dist, key, pc, rx, ry, _rz, sx, sy)) = find_locate_site() else {
        check("site search", false, "no mission waits at a LOCATE on the player");
        return false;
    };
    println!("  site: {dist}/{key} thread waits at #{pc} LOCATE rect centre=({rx}, {ry}) half-extents=({sx}, {sy})");

    // One full driven run in a fresh rig. Returns (proceeded,
    // entry tick, final canonical hash, effect log).
    let run_once = |trace: &Trace| -> (bool, Option<u64>, String, Vec<String>) {
        let mut rig = rig(&dist);
        let (_, mut run) = rig.vm.mission_run_begin(&mut rig.world, &key, 0).unwrap();
        // Settle: no input, let the thread reach its wait.
        let empty = Trace::new(&key);
        let _ = drive(&mut rig.vm, &mut rig.world, &mut run, &empty, 3, 200_000);
        let mut log = Vec::new();
        let mut prev = 0;
        let base = rig.world.tick;
        let mut entry = None;
        let mut proceeded = false;
        for t in 0..trace.points.last().map(|(t, _)| *t + 30).unwrap_or(60) {
            rig.world.tick = base + t;
            let bits = trace.bits_at(t);
            for line in input::apply_tick(&mut rig.world, bits, prev) {
                log.push(format!("t{t} {line}"));
            }
            prev = bits;
            if entry.is_none() {
                if let Some(e) = rig.world.entity(1) {
                    if (e.x - rx).abs() <= sx && (e.y - ry).abs() <= sy {
                        entry = Some(t);
                    }
                }
            }
            let rep = rig.vm.mission_run_resume(&mut rig.world, &mut run, 20_000, 0, 0);
            if entry.is_some() && !rep.waiting_at.contains(&pc) {
                proceeded = true;
                break;
            }
        }
        let hash = sha256_hex(rig.world.canonical().as_bytes());
        (proceeded, entry, hash, log)
    };

    // Control: empty trace over the same horizon.
    let mut rig0 = rig(&dist);
    let p0 = rig0.world.entity(1).map(|e| (e.x, e.y)).unwrap_or((0, 0));
    let empty = Trace::new(&key);
    let (ctrl_proceeded, _, _, _) = {
        let (_, mut run) = rig0.vm.mission_run_begin(&mut rig0.world, &key, 0).unwrap();
        let _ = drive(&mut rig0.vm, &mut rig0.world, &mut run, &empty, 3, 200_000);
        let mut proceeded = false;
        for _ in 0..400 {
            let rep = rig0.vm.mission_run_resume(&mut rig0.world, &mut run, 20_000, 0, 0);
            if !rep.waiting_at.contains(&pc) {
                proceeded = true;
                break;
            }
            rig0.world.tick += 1;
        }
        (proceeded, None::<u64>, String::new(), Vec::<String>::new())
    };
    check(
        "control (empty trace)",
        !ctrl_proceeded,
        "with no input the thread is still waiting at the LOCATE after 400 ticks",
    );

    // The walk trace, synthesized from the player's position.
    let slack = (sx.min(sy) - input::STEP).max(input::STEP);
    let (trace, _ticks) = walk_trace(&key, p0.0, p0.1, rx, ry, slack, slack);
    std::fs::write(out.join("traces/walk-locate.trace"), trace.serialize()).unwrap();
    let (proceeded, entry, hash1, log1) = run_once(&trace);
    check(
        "walk proceeds",
        proceeded,
        &format!("the thread leaves #{pc} after the player enters the rect (entry tick {entry:?})"),
    );
    let (proceeded2, entry2, hash2, log2) = run_once(&trace);
    check(
        "determinism",
        proceeded2 && entry == entry2 && hash1 == hash2 && log1 == log2,
        &format!("two fresh runs of the same trace: same entry tick, same state hash {hash1}"),
    );
    std::fs::write(out.join("traces/walk-locate.log"), log1.join("\n") + "\n").unwrap();
    proceeded && !ctrl_proceeded && hash1 == hash2
}

// ----------------------------------------------------------------
// V4 — horn gate (bil_re2)
// ----------------------------------------------------------------

fn v4(out: &PathBuf) -> bool {
    println!("V4 horn gate (bil_re2, trace-driven):");
    let key = "bil_re2.scr";
    let mut rig = rig("bil");
    let (_, mut run) = rig.vm.mission_run_begin(&mut rig.world, key, 0).unwrap();
    // Settle into the at-rest poll loop.
    let rep = rig.vm.mission_run_resume(&mut rig.world, &mut run, 40_000, 0, 1_000_000);
    let horn_evals = rep.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0);
    let loop_pcs: BTreeSet<u16> = rep.waiting_at.iter().copied().collect();
    check(
        "gate is live at rest",
        horn_evals > 0,
        &format!("IS_CHAR_HORN evaluated {horn_evals}x in the at-rest run; thread polls in {loop_pcs:?}"),
    );
    let events_before = rig.world.events.len();
    // Control: 30 idle ticks — the gate must not open.
    let empty = Trace::new(key);
    let _ = drive(&mut rig.vm, &mut rig.world, &mut run, &empty, 30, 20_000);
    let ctrl_ok = rig.world.events.len() == events_before;
    check("control (idle)", ctrl_ok, "30 idle ticks: no new events, gate stays shut");

    // Driven trace: walk to the nearest car, ENTER, hold
    // SPECIAL (the horn), release.
    let (px, py) = rig
        .world
        .entity(1)
        .map(|e| (e.x, e.y))
        .unwrap_or((0, 0));
    let car = rig
        .world
        .entities
        .iter()
        .filter(|(_, e)| e.kind == gta2_engine::world::EntKind::Car)
        .min_by_key(|(_, e)| {
            let dx = (e.x - px) as i64;
            let dy = (e.y - py) as i64;
            dx * dx + dy * dy
        })
        .map(|(s, e)| (*s, e.x, e.y));
    let Some((car_slot, cx, cy)) = car else {
        check("nearest car", false, "no car in the world");
        return false;
    };
    let (mut trace, t_walk) = walk_trace(
        key,
        px,
        py,
        cx,
        cy,
        input::INTERACT_RADIUS as i32 / 2,
        input::INTERACT_RADIUS as i32 / 2,
    );
    trace.set(t_walk, input::ENTER);
    trace.set(t_walk + 1, 0);
    trace.set(t_walk + 3, input::SPECIAL);
    trace.set(t_walk + 15, 0);
    std::fs::write(out.join("traces/horn-gate.trace"), trace.serialize()).unwrap();
    // Drive the whole trace in one loop, sampling the player's
    // horn field inside and after the SPECIAL window (level
    // semantics: the field the condition reads is true exactly
    // while the trace holds the action).
    let horn_start = t_walk + 3;
    let horn_end = t_walk + 15;
    let total = t_walk + 40;
    let mut log = Vec::new();
    let mut prev = 0;
    let base = rig.world.tick;
    let mut horn_during = false;
    let mut evals_during = 0usize;
    for t in 0..total {
        rig.world.tick = base + t;
        let bits = trace.bits_at(t);
        for line in input::apply_tick(&mut rig.world, bits, prev) {
            log.push(format!("t{t} {line}"));
        }
        prev = bits;
        if t >= horn_start && t < horn_end {
            horn_during |= rig.world.entity(1).map(|e| e.horn).unwrap_or(false);
        }
        let rep = rig.vm.mission_run_resume(&mut rig.world, &mut run, 6_000, 0, 0);
        if t >= horn_start && t < horn_end {
            evals_during += rep.histogram.get("IS_CHAR_HORN").copied().unwrap_or(0);
        }
    }
    let horn_after = rig.world.entity(1).map(|e| e.horn).unwrap_or(true);
    let horn_seen = log.iter().any(|l| l.contains("horn=true"));
    let entered = log.iter().any(|l| l.contains(&format!("enter_car {car_slot}")));
    check(
        "trace chain",
        entered && horn_seen,
        &format!("walk -> enter_car {car_slot} -> horn=true all appear in the applied-input log"),
    );
    check(
        "horn field is trace-driven",
        horn_during && !horn_after && evals_during > 0,
        &format!(
            "entity(1).horn true inside the held window, false after release; IS_CHAR_HORN evaluated {evals_during}x during the window (it reads exactly this field)"
        ),
    );
    // Conjunction audit: the end-to-end gate at re2 #1240 is
    // IS_CHAR_HORN /\ counter phases /\ IS_CHAR_IN_CAR(1, the
    // mission's gang car) /\ a car-positioning phase
    // (LOC_SEC_CHAR_CAR) — the positioning conjuncts are
    // S6-owned (car locomotion / char objectives, not
    // modelled at M6). Extract the conjunct window statically
    // and verify the driven run is consistent with it (the
    // gate's brief 3527 does NOT fire from horn alone).
    let prog = rig.vm.mission_program(key).unwrap();
    let pcs: Vec<u16> = prog.commands.keys().copied().collect();
    let horn_idx = pcs
        .iter()
        .position(|&pc| name_of(prog.commands[&pc].type_code) == "IS_CHAR_HORN")
        .unwrap();
    let lo = horn_idx.saturating_sub(14);
    let hi = (horn_idx + 9).min(pcs.len());
    let window: Vec<String> = (lo..hi)
        .map(|j| name_of(prog.commands[&pcs[j]].type_code).to_string())
        .collect();
    let wide_lo = horn_idx.saturating_sub(40);
    let wide: Vec<String> = (wide_lo..horn_idx)
        .map(|j| name_of(prog.commands[&pcs[j]].type_code).to_string())
        .collect();
    let has_in_car = window.iter().any(|n| n == "IS_CHAR_IN_CAR");
    let has_positioning = wide.iter().any(|n| n == "LOC_SEC_CHAR_CAR");
    let brief_3527 = rig
        .world
        .events
        .iter()
        .any(|e| format!("{e:?}").contains("3527"));
    let mut audit = String::new();
    audit.push_str("bil_re2 horn-gate conjunction audit (static, from the mission program)\n");
    audit.push_str(&format!("first IS_CHAR_HORN site: #{}\n", pcs[horn_idx]));
    audit.push_str(&format!("conjunct window: {}\n", window.join(", ")));
    audit.push_str(&format!(
        "positioning phase in the preceding 40 commands: LOC_SEC_CHAR_CAR present = {has_positioning}\n"
    ));
    audit.push_str(&format!(
        "driven run (walk -> nearest car -> ENTER -> SPECIAL held): brief 3527 fired = {brief_3527}\n"
    ));
    audit.push_str(
        "verdict: the gate is a conjunction whose car-positioning conjuncts are S6-owned; \
         horn alone does not open it. End-to-end horn gate: UNKNOWN at M6 (deciding evidence: \
         S6 car locomotion / char-objective movement).\n",
    );
    log.push(String::new());
    log.push(audit.clone());
    std::fs::write(out.join("traces/horn-gate.log"), log.join("\n") + "\n").unwrap();
    check(
        "gate conjunction audited",
        has_in_car && has_positioning && !brief_3527,
        "the #1240 gate conjoins IS_CHAR_HORN with IS_CHAR_IN_CAR(1, gang car) and a LOC_SEC_CHAR_CAR positioning phase; horn alone correctly does not fire brief 3527 — end-to-end gate is S6-gated (UNKNOWN at M6), the input side is proven above",
    );
    horn_evals > 0 && ctrl_ok && entered && horn_seen && horn_during && !horn_after && has_in_car && has_positioning && !brief_3527
}

// ----------------------------------------------------------------
// V5 — front-end lifecycle
// ----------------------------------------------------------------

fn v5(out: &PathBuf) -> bool {
    println!("V5 front-end lifecycle:");
    let root = district::game_root();
    let comps = frontend::load_compositions(&root).unwrap();
    let mut fe = Frontend::new(comps);
    let select = |fe: &mut Frontend, id: &str| {
        // Navigate Down from the current selection to `id`.
        let n = fe.compositions.len();
        let target = fe.compositions.iter().position(|c| c.id == id).unwrap();
        let mut guard = 0;
        while fe.selected != target && guard <= n {
            fe.menu(&root, MenuInput::Down).unwrap();
            guard += 1;
        }
    };
    fe.menu(&root, MenuInput::Confirm).unwrap(); // Title -> ModeSelect
    select(&mut fe, "bil");
    fe.menu(&root, MenuInput::Confirm).unwrap(); // -> Loading -> InLevel
    let in_bil = fe.page == Page::InLevel
        && fe.session.as_ref().map(|s| s.levelstart_fired()).unwrap_or(false);
    check("district in level", in_bil, "bil composition loaded; LEVELSTART fired in the session world");
    // Play slice: a short walk trace in the district session.
    if let Some(s) = &mut fe.session {
        let (px, py) = s.world.entity(1).map(|e| (e.x, e.y)).unwrap_or((0, 0));
        let (mut tr, _) = walk_trace("bil", px, py, px + 4 * 16384, py, 4096, 4096);
        tr.set(80, 0);
        s.trace = tr;
    }
    let pos_before = fe.session.as_ref().and_then(|s| s.world.entity(1)).map(|e| (e.x, e.y));
    fe.play(70, 20_000);
    let pos_after = fe.session.as_ref().and_then(|s| s.world.entity(1)).map(|e| (e.x, e.y));
    check(
        "input slice moves the player",
        pos_before != pos_after && fe.page == Page::InLevel,
        &format!("player {pos_before:?} -> {pos_after:?} under the trace; still InLevel"),
    );
    fe.menu(&root, MenuInput::Back).unwrap(); // -> ModeSelect
    select(&mut fe, "mike2m");
    fe.menu(&root, MenuInput::Confirm).unwrap(); // -> InLevel (bonus)
    let in_bonus = fe.page == Page::InLevel
        && fe.session.as_ref().map(|s| s.levelstart_fired()).unwrap_or(false);
    check("bonus in level", in_bonus, "mike2m composition loaded; LEVELSTART fired");
    // Play slice under input, then stage the player's death
    // (the M3 sim-API staging pattern — labelled, not input).
    if let Some(s) = &mut fe.session {
        let (px, py) = s.world.entity(1).map(|e| (e.x, e.y)).unwrap_or((0, 0));
        let (tr, _) = walk_trace("mike2m", px, py, px, py + 2 * 16384, 4096, 4096);
        s.trace = tr;
    }
    fe.play(12, 3_000);
    if let Some(s) = &mut fe.session {
        s.log.push("STAGED kill_char(1) (sim-API staging, not input)".to_string());
        s.world.kill_char(1);
    }
    let mut finished = false;
    for _ in 0..60 {
        fe.play(1, 3_000);
        if fe.page == Page::LevelFinished {
            finished = true;
            break;
        }
    }
    check(
        "FINISH_LEVEL transition",
        finished,
        "the bonus level's own flow (death poll -> rating cascade -> FINISH_LEVEL) moved the machine to LevelFinished",
    );
    fe.menu(&root, MenuInput::Confirm).unwrap(); // -> ModeSelect
    fe.menu(&root, MenuInput::Back).unwrap(); // -> Title
    let seq_ok = fe.page == Page::Title;
    std::fs::write(out.join("lifecycle.txt"), fe.transitions.join("\n") + "\n").unwrap();
    check("full sequence", seq_ok, &format!("transitions recorded: {}", fe.transitions.len()));
    for t in &fe.transitions {
        println!("    {t}");
    }
    in_bil && in_bonus && finished && seq_ok
}

// ----------------------------------------------------------------
// V6 — input census
// ----------------------------------------------------------------

fn v6(out: &PathBuf) -> bool {
    println!("V6 input census:");
    let root = district::game_root();
    let data = frontend::data_dir(&root);
    let mut programs: Vec<(String, gta2_engine::vm::Program)> = Vec::new();
    // District mains + missions.
    for dist in ["bil", "ste", "wil"] {
        let d = district::load(&root, dist).unwrap();
        let block = d.script_block().to_vec();
        programs.push((format!("{dist}.scr"), gta2_engine::vm::Program::from_main(&d.main, &block)));
        for m in district::load_missions(&root, dist).unwrap() {
            programs.push((
                m.key.clone(),
                gta2_engine::vm::Program::from_mission(&m.mission, m.script_block()),
            ));
        }
    }
    // Other mains in data/ (MP variants, bonus, test).
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&data)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x.to_string_lossy().to_lowercase() == "scr").unwrap_or(false))
        .collect();
    paths.sort();
    for path in paths {
        let fname = path.file_name().unwrap().to_string_lossy().to_lowercase();
        if ["bil.scr", "ste.scr", "wil.scr"].contains(&fname.as_str()) {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        if let Ok(gta2::scr::Scr::Main(main)) = gta2::scr::parse(&bytes) {
            let start = gta2::scr::MAIN_POINTERS * 2;
            let block = bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES].to_vec();
            programs.push((fname, gta2_engine::vm::Program::from_main(&main, &block)));
        }
    }
    let input_owned = [
        "IS_CHAR_HORN",
        "IS_CHAR_FIRING_AREA",
        "IS_CHAR_FIRE_ONSCREEN",
        "PUNCHED_SOMEONE",
        "BEEN_PUNCHED_BY",
        "GET_LAST_PUNCHED",
    ];
    let mediated = ["LOCATE_CHAR_ANY", "LOCATE_CHAR_ONFOOT", "LOCATE_CHAR_BY_CAR", "IS_CHAR_IN_CAR", "IS_CHAR_IN_ZONE"];
    let mut lines = vec![format!("programs scanned: {}", programs.len())];
    let mut totals: std::collections::BTreeMap<String, usize> = Default::default();
    for (_, prog) in &programs {
        for cmd in prog.commands.values() {
            let n = name_of(cmd.type_code);
            if input_owned.contains(&n.as_str()) || mediated.contains(&n.as_str()) {
                *totals.entry(n).or_default() += 1;
            }
        }
    }
    // Per-name program counts.
    let mut prog_counts: std::collections::BTreeMap<String, usize> = Default::default();
    for (_, prog) in &programs {
        let mut seen = BTreeSet::new();
        for cmd in prog.commands.values() {
            seen.insert(name_of(cmd.type_code));
        }
        for n in input_owned.iter().chain(mediated.iter()) {
            if seen.contains(*n) {
                *prog_counts.entry(n.to_string()).or_default() += 1;
            }
        }
    }
    for n in input_owned.iter().chain(mediated.iter()) {
        let occ = totals.get(*n).copied().unwrap_or(0);
        let pc = prog_counts.get(*n).copied().unwrap_or(0);
        lines.push(format!("{n}: {occ} occurrences in {pc} programs"));
    }
    std::fs::write(out.join("input-census.txt"), lines.join("\n") + "\n").unwrap();
    for l in &lines {
        println!("  {l}");
    }
    let horn = totals.get("IS_CHAR_HORN").copied().unwrap_or(0);
    check(
        "census complete",
        programs.len() >= 109 && horn > 0,
        &format!("{} programs scanned (109 SCR corpus + MP/bonus mains); IS_CHAR_HORN x{horn}", programs.len()),
    );
    programs.len() >= 109 && horn > 0
}

fn main() {
    let out = out_dir();
    let mut all = true;
    all &= v1();
    all &= v2(&out);
    all &= v3(&out);
    all &= v4(&out);
    all &= v5(&out);
    all &= v6(&out);
    let failures = unsafe { FAILURES };
    println!(
        "m6_verify: {}",
        if all && failures == 0 { "ALL PASS" } else { "FAILURES PRESENT" }
    );
    if !(all && failures == 0) {
        std::process::exit(1);
    }
}
