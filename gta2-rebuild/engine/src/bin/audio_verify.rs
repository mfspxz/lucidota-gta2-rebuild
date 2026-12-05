//! audio_verify: the M5 playback-model verification driver.
//!
//! Scenarios (all headless; the rendered buffers are offline
//! verification artifacts, NOT device output):
//!
//!   V  VOCALS   — every loose Vocals WAV decodes under the
//!                 IMA-ADPCM decoder and its decoded frame
//!                 count equals its fact chunk; every file in
//!                 the DMA manual's announcer table exists.
//!   A  MECHANICS— bank samples played by index (no hypothesis
//!                 involved): a loop record wraps exactly at
//!                 its field5 loop point; a variation record
//!                 plays at rate + the seeded displacement and
//!                 ends at the exact predicted frame; a
//!                 three-voice mix equals the clamped sum of
//!                 its solos (positional gains applied).
//!   B  MISSION  — the VM's registration paths against real
//!                 runs: bil main's DECSET set registers
//!                 exactly (recount from the program itself);
//!                 bil_kh1's three CREATE_SOUND emitters
//!                 register at their measured positions during
//!                 an at-rest run, and a buffer render of them
//!                 (bank index = type, a LABELLED HYPOTHESIS —
//!                 the mapping is UNKNOWN) is non-silent with
//!                 the predicted rates; bil_kh2's four
//!                 CREATE_SOUND records are censused from its
//!                 program (its at-rest thread never reaches
//!                 them — it waits at its LOCATE loop).
//!   C  CORPUS   — all three districts' mains + missions run at
//!                 rest; the audio event census (emitter
//!                 creations, deletions, announcer vocals) is
//!                 reported, and any vocal event that fires is
//!                 an end-to-end announcer proof.
//!
//! Determinism: scenarios A and B run twice; trace text and
//! buffer hashes must be byte-identical.
//!
//! Artifacts land in receipts/m5/ (override with M5_OUT).

use std::collections::BTreeMap;
use std::path::PathBuf;

use gta2_engine::audio::{self, Bank, Mixer, Rng};
use gta2_engine::district;
use gta2_engine::sha256::sha256_hex;
use gta2_engine::vm::Vm;
use gta2_engine::world::{SoundDef, World};

const SEED: u32 = 0xA5A5_0001;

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

struct Rig {
    vm: Vm,
    world: World,
    bank: Bank,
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
    world.zones = zones_of(&d);
    let bank = d.audio.clone().expect("district audio bank");
    Rig { vm, world, bank }
}

/// Run a district main to quiescence (the main.rs pattern).
fn run_main(rig: &mut Rig) {
    let setup = rig.vm.run_sweep(&mut rig.world, 0);
    if let Some(gta2_engine::vm::ThreadEnd::LevelStart) = &setup.end {
        let start = setup.final_pc.unwrap_or(0);
        rig.vm.run_thread(&mut rig.world, start, 2_000_000, 0);
    }
}

fn buf_hash(pcm: &[i16]) -> String {
    let mut bytes = Vec::with_capacity(pcm.len() * 2);
    for s in pcm {
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    sha256_hex(&bytes)
}

/// Independent reimplementation of one voice's expected output
/// (the differential oracle for scenario A): integer phase
/// accumulator, loop wrap at `loop_start`, nearest-neighbour.
fn expected_solo(entry: &audio::BankEntry, eff_rate: u32, frames: usize) -> Vec<i16> {
    let mut out = Vec::with_capacity(frames);
    let mut phase: u64 = 0;
    let len = entry.pcm.len();
    for _ in 0..frames {
        let mut idx = (phase / audio::RENDER_RATE as u64) as usize;
        if idx >= len {
            let span = (len - entry.loop_start.min(len - 1)) as u64;
            phase -= span * audio::RENDER_RATE as u64;
            idx = (phase / audio::RENDER_RATE as u64) as usize;
        }
        out.push(entry.pcm[idx]);
        phase += eff_rate as u64;
    }
    out
}

fn check(name: &str, ok: bool, detail: &str, failures: &mut Vec<String>, log: &mut String) {
    let line = format!("[{}] {} — {}", if ok { "PASS" } else { "FAIL" }, name, detail);
    println!("{line}");
    log.push_str(&line);
    log.push('\n');
    if !ok {
        failures.push(name.to_string());
    }
}

fn main() {
    let out_dir = PathBuf::from(std::env::var("M5_OUT").unwrap_or_else(|_| "receipts/m5".into()));
    std::fs::create_dir_all(&out_dir).unwrap();
    let mut failures: Vec<String> = Vec::new();
    let mut log = String::new();

    // ---------------- Scenario V: vocals ----------------
    let root = district::game_root();
    let vocals_dir = root
        .join("App_Executables")
        .join("data")
        .join("Audio")
        .join("Vocals");
    let mut names: Vec<String> = std::fs::read_dir(&vocals_dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    let mut decoded = 0usize;
    let mut fact_ok = 0usize;
    let mut fact_present = 0usize;
    let mut total_frames = 0usize;
    for name in &names {
        let bytes = std::fs::read(vocals_dir.join(name)).unwrap();
        match audio::decode_vocal_wav(&bytes) {
            Ok(v) => {
                decoded += 1;
                total_frames += v.frames;
                if let Some(f) = v.fact_frames {
                    fact_present += 1;
                    if v.frames == f {
                        fact_ok += 1;
                    } else {
                        println!("  fact mismatch {name}: decoded {} vs fact {f}", v.frames);
                    }
                }
            }
            Err(e) => println!("  decode failed {name}: {e}"),
        }
    }
    check(
        "V1 vocal decode",
        decoded == names.len(),
        &format!("{decoded}/{} files decoded, {total_frames} frames total", names.len()),
        &mut failures,
        &mut log,
    );
    check(
        "V2 fact-chunk frame counts",
        fact_present > 0 && fact_ok == fact_present,
        &format!("{fact_ok}/{fact_present} files with a fact chunk match it exactly"),
        &mut failures,
        &mut log,
    );
    let lower: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let table_missing: Vec<&str> = (0..=u16::MAX)
        .filter_map(audio::vocal_for_message)
        .filter(|f| !lower.contains(&f.to_lowercase()))
        .collect();
    check(
        "V3 announcer table files exist",
        table_missing.is_empty(),
        &format!("30 documented ids; missing files: {table_missing:?}"),
        &mut failures,
        &mut log,
    );

    // ---------------- Scenario A: bank mechanics ----------------
    let rig_a = rig("bil");
    let bank = &rig_a.bank;
    check(
        "A0 bank shape",
        bank.len() == 320,
        &format!("bil bank entries: {}", bank.len()),
        &mut failures,
        &mut log,
    );
    // A1: the loop record (idx 20: field5 = 5568 B = 2784 samples).
    let e20 = bank.entry(20).unwrap().clone();
    check(
        "A1a loop record fields",
        e20.loop_start == 2784 && e20.variation == 0,
        &format!(
            "idx20 rate={} loop_start={} len={}",
            e20.rate,
            e20.loop_start,
            e20.pcm.len()
        ),
        &mut failures,
        &mut log,
    );
    let def_at = |x: i32, y: i32, pt: u8| SoundDef {
        x,
        y,
        z: 0,
        sound_id: 0,
        play_type: pt,
    };
    let listener = (0i32, 0i32);
    let frames3s = 3 * audio::RENDER_RATE as usize;
    let solo20 = {
        let mut mx = Mixer::new(bank, SEED);
        mx.start_script(9001, 20, &def_at(0, 0, 0), 0, listener).unwrap();
        mx.render(frames3s)
    };
    let expect20 = expected_solo(&e20, e20.rate, frames3s);
    let exact20 = solo20
        .chunks_exact(2)
        .zip(&expect20)
        .all(|(lr, e)| lr[0] == *e && lr[1] == *e);
    check(
        "A1b loop wrap sample-exact",
        exact20,
        "idx20 solo render equals the independent phase/loop simulation at every frame (wrap at loop_start 2784)",
        &mut failures,
        &mut log,
    );
    // A2: the variation record (idx 41: field4 = 2000).
    let e41 = bank.entry(41).unwrap().clone();
    let mut oracle = Rng::new(SEED);
    let disp41 = oracle.displacement(e41.variation);
    let eff41 = (e41.rate as i32 + disp41).max(1) as u32;
    let (end41, disp_seen) = {
        let mut mx = Mixer::new(bank, SEED);
        mx.start_script(9002, 41, &def_at(0, 0, 1), 0, listener).unwrap();
        let _ = mx.render(frames3s);
        let ev = &mx.events()[0];
        (ev.end_frame, ev.displacement)
    };
    let expect_end41 = (e41.pcm.len() as u64 * audio::RENDER_RATE as u64).div_ceil(eff41 as u64) as usize;
    check(
        "A2 variation rate + exact end",
        disp_seen == disp41 && end41 == Some(expect_end41),
        &format!(
            "idx41 rate={} variation={} displacement={} eff_rate={} end_frame={:?} expected={}",
            e41.rate, e41.variation, disp41, eff41, end41, expect_end41
        ),
        &mut failures,
        &mut log,
    );
    // A3: mix == clamped sum of solos (three variation-0 voices
    // at stated positions; the variation path is covered by A2).
    let third = (0..bank.len())
        .find(|&i| {
            let e = bank.entry(i).unwrap();
            i != 0
                && i != 20
                && e.variation == 0
                && e.loop_start == 0
                && e.rate != 5500
                && e.pcm.len() > 4000
        })
        .unwrap();
    let positions: [(u16, usize, i32, u8); 3] = [
        (9101, 20, 0, 0),
        (9102, 0, 8 * 16384, 1),
        (9103, third, -8 * 16384, 1),
    ];
    let mut solos: Vec<Vec<i16>> = Vec::new();
    for (slot, idx, x, pt) in positions {
        let mut mx = Mixer::new(bank, SEED);
        mx.start_script(slot, idx, &def_at(x, 0, pt), 0, listener).unwrap();
        solos.push(mx.render(frames3s));
    }
    let mix = {
        let mut mx = Mixer::new(bank, SEED);
        for (slot, idx, x, pt) in positions {
            mx.start_script(slot, idx, &def_at(x, 0, pt), 0, listener).unwrap();
        }
        mx.render(frames3s)
    };
    let mut max_diff = 0i32;
    for f in 0..frames3s {
        for ch in 0..2 {
            let s: i32 = solos.iter().map(|s| s[f * 2 + ch] as i32).sum();
            let d = (mix[f * 2 + ch] as i32 - s.clamp(-32768, 32767)).abs();
            max_diff = max_diff.max(d);
        }
    }
    check(
        "A3 mix == clamped sum of solos (±1 LSB rounding)",
        max_diff <= 1,
        &format!(
            "voices idx20 (loop, gain 1), idx0 (+8 blocks), idx{third} (−8 blocks); max |diff| {max_diff}"
        ),
        &mut failures,
        &mut log,
    );
    let mix_hash_a = buf_hash(&mix);
    audio::write_wav_stereo(&out_dir.join("buffer-mechanics.wav"), &mix, audio::RENDER_RATE).unwrap();

    // ---------------- Scenario B: mission slice ----------------
    // B1: bil main's DECSET registrations, recounted from the
    // main program itself (identity = the record's own index).
    let mut rig_b1 = rig("bil");
    run_main(&mut rig_b1);
    let (decset_ok, decset_count) = {
        let prog = rig_b1.vm.main_program();
        let mut ok = true;
        let mut n = 0usize;
        for cmd in prog.commands.values() {
            if cmd.type_code == 327 {
                n += 1;
                let p = prog.payload(cmd);
                let want = SoundDef {
                    x: i32::from_le_bytes([p[4], p[5], p[6], p[7]]),
                    y: i32::from_le_bytes([p[8], p[9], p[10], p[11]]),
                    z: i32::from_le_bytes([p[12], p[13], p[14], p[15]]),
                    sound_id: p[16],
                    play_type: p[17],
                };
                if rig_b1.world.sounds.get(&cmd.index) != Some(&want) {
                    ok = false;
                }
            }
        }
        (ok, n)
    };
    check(
        "B1 main DECSET registration exact",
        decset_ok && rig_b1.world.sounds.len() >= decset_count,
        &format!(
            "{decset_count} DECSET records in bil main; world holds {} sound objects, every DECSET def present and exact",
            rig_b1.world.sounds.len()
        ),
        &mut failures,
        &mut log,
    );

    // B2–B3: bil_kh1's CREATE_SOUND emitters in an at-rest run,
    // plus their buffer render.
    let run_kh1 = || -> (Vec<String>, Vec<i16>, Vec<String>, Vec<(u16, SoundDef)>) {
        let mut r = rig("bil");
        run_main(&mut r);
        r.vm.run_mission_standalone(&mut r.world, "bil_kh1.scr", 2_000_000, 0, 1_000_000);
        let trace = r.world.audio_log.clone();
        let defs: Vec<(u16, SoundDef)> = [1201u16, 1202, 1203]
            .iter()
            .map(|s| (*s, r.world.sounds[s]))
            .collect();
        let bank_b = r.bank.clone();
        let listener_b = (104 * 16384, 199 * 16384);
        let mut mx = Mixer::new(&bank_b, SEED);
        let mut events = Vec::new();
        for (slot, def) in &defs {
            mx.start_script(*slot, def.sound_id as usize, def, 0, listener_b)
                .unwrap();
        }
        let buf = mx.render(2 * audio::RENDER_RATE as usize);
        for ev in mx.events() {
            events.push(format!(
                "slot={} {} start={} end={:?} eff_rate={} disp={} gain={:.4} pan={:.4}",
                ev.slot, ev.label, ev.start_frame, ev.end_frame, ev.eff_rate, ev.displacement,
                ev.gain, ev.pan
            ));
        }
        (trace, buf, events, defs)
    };
    let (trace_b, buf_b, events_b, defs_b) = run_kh1();
    let expect_kh1: Vec<(u16, SoundDef)> = vec![
        (1201, SoundDef { x: 1703936, y: 3211264, z: 98304, sound_id: 5, play_type: 0 }),
        (1202, SoundDef { x: 1654784, y: 3309568, z: 98304, sound_id: 5, play_type: 0 }),
        (1203, SoundDef { x: 1753088, y: 3309568, z: 98304, sound_id: 5, play_type: 0 }),
    ];
    check(
        "B2 kh1 CREATE_SOUND defs exact",
        defs_b == expect_kh1,
        "slots 1201–1203 carry type 5, play_type 0 at (104,196,6),(101,202,6),(107,202,6)",
        &mut failures,
        &mut log,
    );
    let kh1_log_ok = [1201u16, 1202, 1203].iter().all(|s| {
        trace_b
            .iter()
            .any(|l| l.contains(" create ") && l.contains(&format!("slot={s} ")))
    });
    check(
        "B2b kh1 creations logged",
        kh1_log_ok,
        "the audio trace carries the three creation events (at the run's tick 0 — kh1 runs first in this scenario; in the corpus census, after earlier missions advance the clock, the same creations log at t600)",
        &mut failures,
        &mut log,
    );
    let peak_b = buf_b.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    let e5 = rig_b1.bank.entry(5).unwrap().clone();
    let mut oracle5 = Rng::new(SEED);
    let disp5: Vec<i32> = (0..3).map(|_| oracle5.displacement(e5.variation)).collect();
    let eff5: Vec<u32> = disp5
        .iter()
        .map(|d| (e5.rate as i32 + d).max(1) as u32)
        .collect();
    let rates_ok = events_b.len() == 3
        && events_b.iter().enumerate().all(|(i, e)| {
            e.contains(&format!("eff_rate={}", eff5[i]))
                && e.contains(&format!("disp={}", disp5[i]))
        });
    check(
        "B3 kh1 buffer render",
        peak_b > 1000 && rates_ok,
        &format!(
            "peak {peak_b}; bank[5] rate={} variation={} predicted eff_rates {eff5:?} (type==index hypothesis)",
            e5.rate, e5.variation
        ),
        &mut failures,
        &mut log,
    );
    let hash_b = buf_hash(&buf_b);
    audio::write_wav_stereo(&out_dir.join("buffer-kh1.wav"), &buf_b, audio::RENDER_RATE).unwrap();
    let mut trace_txt = String::from(
        "# bil main + bil_kh1 audio event trace (M5 scenario B)\n\
         # buffer-kh1.wav renders kh1's three emitters under the\n\
         # type==index hypothesis (mapping UNKNOWN — see M5 receipt).\n",
    );
    for l in &trace_b {
        trace_txt.push_str(l);
        trace_txt.push('\n');
    }
    trace_txt.push_str("# voice events (render):\n");
    for e in &events_b {
        trace_txt.push_str(e);
        trace_txt.push('\n');
    }
    std::fs::write(out_dir.join("trace-bil_kh1.txt"), &trace_txt).unwrap();

    // B4: bil_kh2's CREATE_SOUND records, censused from its
    // program (its at-rest thread waits at its LOCATE loop and
    // never reaches them — probe m5_probe6/7).
    let kh2_defs: Vec<(u16, u8, u8, i32, i32, i32)> = {
        let root = district::game_root();
        let mut out = Vec::new();
        for m in district::load_missions(&root, "bil").unwrap() {
            if m.key == "bil_kh2.scr" {
                let prog = gta2_engine::vm::Program::from_mission(&m.mission, m.script_block());
                for cmd in prog.commands.values() {
                    if cmd.type_code == 328 {
                        let p = prog.payload(cmd);
                        out.push((
                            u16::from_le_bytes([p[0], p[1]]),
                            p[16],
                            p[17],
                            i32::from_le_bytes([p[4], p[5], p[6], p[7]]),
                            i32::from_le_bytes([p[8], p[9], p[10], p[11]]),
                            i32::from_le_bytes([p[12], p[13], p[14], p[15]]),
                        ));
                    }
                }
            }
        }
        out.sort();
        out
    };
    check(
        "B4 kh2 CREATE_SOUND census",
        kh2_defs
            == vec![
                (1192, 33, 0, 3809280, 1007616, 98304),
                (1193, 33, 0, 3923968, 1007616, 98304),
                (1194, 33, 0, 3809280, 1056768, 98304),
                (1195, 33, 0, 3923968, 1056768, 98304),
            ],
        "kh2 carries exactly four CREATE_SOUND records binding slots 1192–1195 to type 33, play_type 0",
        &mut failures,
        &mut log,
    );

    // ---------------- Scenario C: corpus census ----------------
    let mut total_creates = 0usize;
    let mut total_deletes = 0usize;
    let mut vocal_events: Vec<String> = Vec::new();
    for name in ["bil", "ste", "wil"] {
        let mut r = rig(name);
        run_main(&mut r);
        let keys = r.vm.mission_keys();
        for key in &keys {
            r.vm.run_mission_standalone(&mut r.world, key, 2_000_000, 0, 1_000_000);
        }
        total_creates += r.world.audio_log.iter().filter(|l| l.contains(" create ")).count();
        total_deletes += r.world.audio_log.iter().filter(|l| l.contains(" delete ")).count();
        for l in &r.world.audio_log {
            if l.contains(" vocal ") {
                vocal_events.push(format!("{name}: {l}"));
            }
        }
    }
    check(
        "C1 corpus audio census",
        total_creates > 0,
        &format!(
            "at-rest corpus runs: {total_creates} emitter creations, {total_deletes} deletions, {} announcer vocal events",
            vocal_events.len()
        ),
        &mut failures,
        &mut log,
    );
    for v in &vocal_events {
        println!("  vocal fired: {v}");
        log.push_str(&format!("  vocal fired: {v}\n"));
    }

    // ---------------- Determinism ----------------
    let (trace_b2, buf_b2, _, _) = run_kh1();
    check(
        "D1 trace determinism",
        trace_b == trace_b2,
        "two fresh bil+kh1 runs produce identical audio traces",
        &mut failures,
        &mut log,
    );
    check(
        "D2 buffer determinism",
        buf_hash(&buf_b2) == hash_b,
        &format!("kh1 buffer sha256 {hash_b}"),
        &mut failures,
        &mut log,
    );
    let mix2 = {
        let mut mx = Mixer::new(bank, SEED);
        for (slot, idx, x, pt) in positions {
            mx.start_script(slot, idx, &def_at(x, 0, pt), 0, listener).unwrap();
        }
        mx.render(frames3s)
    };
    check(
        "D3 mechanics determinism",
        buf_hash(&mix2) == mix_hash_a,
        &format!("mechanics buffer sha256 {mix_hash_a}"),
        &mut failures,
        &mut log,
    );
    // Keep solo20 referenced (rendered above for the A1 check).
    let _ = &solo20;

    let summary = format!(
        "M5 audio_verify — {}\n{}\nkh1 buffer sha256: {}\nmechanics buffer sha256: {}\n",
        if failures.is_empty() {
            "ALL CHECKS PASS"
        } else {
            "FAILURES PRESENT"
        },
        log,
        hash_b,
        mix_hash_a
    );
    std::fs::write(out_dir.join("summary.txt"), &summary).unwrap();
    println!("\n{summary}");
    if !failures.is_empty() {
        println!("FAILED: {failures:?}");
        std::process::exit(1);
    }
}
