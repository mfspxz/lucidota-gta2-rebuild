//! m5_probe: census of the SCR sound family (SOUND 326,
//! SOUND_DECSET 327, CREATE_SOUND 328) across all mains and
//! missions of the three districts. M5 evidence gathering:
//! payload field distributions, and whether SOUND records
//! reference SOUND_DECSET declarations by varname in the same
//! script.

use std::collections::BTreeMap;

use gta2_engine::district;
use gta2_engine::vm::Program;

fn le_u16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn le_i32(b: &[u8], o: usize) -> i32 {
    i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

#[derive(Default)]
struct Agg {
    n: usize,
    sound_ids: BTreeMap<u8, usize>,
    play_types: BTreeMap<u8, usize>,
    unk2: BTreeMap<u16, usize>,
    padding_nonzero: usize,
    pos_zero: usize,
    varnames: Vec<u16>,
}

fn main() {
    let root = district::game_root();
    let mut per_code: BTreeMap<u16, Agg> = BTreeMap::new();
    // per script: decset varnames, sound varnames
    let mut link_total = 0usize;
    let mut link_hit = 0usize;
    let mut examples: Vec<String> = Vec::new();

    for district_name in ["bil", "ste", "wil"] {
        let d = district::load(&root, district_name).unwrap();
        let block = d.script_block().to_vec();
        let prog = Program::from_main(&d.main, &block);
        let mut scripts: Vec<(String, &Program, Vec<(u16, u16, &[u8])>)> = Vec::new();
        let main_cmds: Vec<(u16, u16, &[u8])> = d
            .main
            .commands
            .iter()
            .filter(|c| (326..=328).contains(&c.type_code))
            .map(|c| (c.index, c.type_code, prog.payload(c)))
            .collect();
        scripts.push((format!("{district_name}.scr"), &prog, main_cmds));
        let missions = district::load_missions(&root, district_name).unwrap();
        let mprogs: Vec<(String, Program, Vec<(u16, u16, Vec<u8>)>)> = missions
            .iter()
            .map(|m| {
                let blk = m.script_block();
                let p = Program::from_mission(&m.mission, blk);
                let cmds: Vec<(u16, u16, Vec<u8>)> = m
                    .mission
                    .commands
                    .iter()
                    .filter(|c| (326..=328).contains(&c.type_code))
                    .map(|c| (c.index, c.type_code, p.payload(c).to_vec()))
                    .collect();
                (m.key.clone(), p, cmds)
            })
            .collect();
        for (key, p, cmds) in &mprogs {
            let refs: Vec<(u16, u16, &[u8])> =
                cmds.iter().map(|(i, t, b)| (*i, *t, b.as_slice())).collect();
            scripts.push((key.clone(), p, refs));
        }
        for (sname, _p, cmds) in &scripts {
            let decset_vars: Vec<u16> = cmds
                .iter()
                .filter(|(_, t, _)| *t == 327)
                .map(|(_, _, b)| le_u16(b, 0))
                .collect();
            for (idx, code, b) in cmds {
                let a = per_code.entry(*code).or_default();
                a.n += 1;
                if b.len() >= 20 {
                    let varname = le_u16(b, 0);
                    *a.sound_ids.entry(b[16]).or_default() += 1;
                    *a.play_types.entry(b[17]).or_default() += 1;
                    *a.unk2.entry(le_u16(b, 2)).or_default() += 1;
                    if le_u16(b, 18) != 0 {
                        a.padding_nonzero += 1;
                    }
                    if le_i32(b, 4) == 0 && le_i32(b, 8) == 0 && le_i32(b, 12) == 0 {
                        a.pos_zero += 1;
                    }
                    a.varnames.push(varname);
                    if *code == 326 {
                        link_total += 1;
                        if decset_vars.contains(&varname) {
                            link_hit += 1;
                        }
                    }
                    if examples.len() < 14 {
                        examples.push(format!(
                            "{sname} #{idx} code={code} var={} unk2={} pos=({},{},{}) sid={} pt={}",
                            varname,
                            le_u16(b, 2),
                            le_i32(b, 4),
                            le_i32(b, 8),
                            le_i32(b, 12),
                            b[16],
                            b[17]
                        ));
                    }
                }
            }
        }
    }

    for (code, a) in &per_code {
        println!(
            "code {code}: n={} pos_zero={} padding_nonzero={}",
            a.n, a.pos_zero, a.padding_nonzero
        );
        println!("  sound_id census: {:?}", a.sound_ids);
        println!("  play_type census: {:?}", a.play_types);
        println!("  unk2 census: {:?}", a.unk2);
        let mut vs = a.varnames.clone();
        vs.sort();
        let uniq = {
            let mut v = vs.clone();
            v.dedup();
            v.len()
        };
        println!("  varnames: {} records, {} distinct", vs.len(), uniq);
    }
    println!("SOUND varname in same-script DECSET set: {link_hit}/{link_total}");
    for e in &examples {
        println!("  ex: {e}");
    }

    // Full-corpus census: every .scr under data/ (mains, missions,
    // multiplayer mains — the Phase 2 census's 109 files).
    let data = root.join("App_Executables").join("data");
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    let mut stack = vec![data.clone()];
    while let Some(dir) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p
                    .extension()
                    .map(|x| x.to_string_lossy().to_lowercase() == "scr")
                    .unwrap_or(false)
                {
                    files.push(p);
                }
            }
        }
    }
    files.sort();
    let mut tot: BTreeMap<u16, usize> = BTreeMap::new();
    let mut sound_var: BTreeMap<u16, usize> = BTreeMap::new();
    let mut sid_census: BTreeMap<u16, BTreeMap<u8, usize>> = BTreeMap::new();
    let mut pt_census: BTreeMap<u16, BTreeMap<u8, usize>> = BTreeMap::new();
    let mut decset_var: BTreeMap<u16, usize> = BTreeMap::new();
    let mut link2_hit = 0usize;
    let mut link2_tot = 0usize;
    let mut parsed = 0usize;
    for f in &files {
        let Ok(bytes) = std::fs::read(f) else { continue };
        let Ok(scr) = gta2::scr::parse(&bytes) else { continue };
        parsed += 1;
        let cmds: Vec<(u16, u16, usize)> = match &scr {
            gta2::scr::Scr::Main(m) => m
                .commands
                .iter()
                .map(|c| (c.index, c.type_code, c.offset))
                .collect(),
            gta2::scr::Scr::Mission(m) => m
                .commands
                .iter()
                .map(|c| (c.index, c.type_code, c.offset))
                .collect(),
        };
        let block: &[u8] = match &scr {
            gta2::scr::Scr::Main(_) => {
                &bytes[gta2::scr::MAIN_POINTERS * 2
                    ..gta2::scr::MAIN_POINTERS * 2 + gta2::scr::MAIN_SCRIPT_BYTES]
            }
            gta2::scr::Scr::Mission(_) => &bytes[8 + gta2::scr::MISSION_POINTERS * 2..],
        };
        let mut file_sound_idx: std::collections::BTreeSet<u16> = Default::default();
        let mut file_create_targets: Vec<u16> = Vec::new();
        for (idx, code, off) in cmds {
            if (326..=328).contains(&code) {
                *tot.entry(code).or_default() += 1;
                if off + 28 <= block.len() {
                    let pay = &block[off + 8..off + 28];
                    if code == 326 {
                        *sound_var.entry(le_u16(pay, 0)).or_default() += 1;
                        file_sound_idx.insert(idx);
                    }
                    if code == 327 || code == 328 {
                        *sid_census.entry(code).or_default().entry(pay[16]).or_default() += 1;
                        *pt_census.entry(code).or_default().entry(pay[17]).or_default() += 1;
                    }
                    if code == 327 {
                        *decset_var.entry(le_u16(pay, 0)).or_default() += 1;
                    }
                    if code == 328 {
                        file_create_targets.push(le_u16(pay, 0));
                    }
                }
            }
        }
        for t in &file_create_targets {
            link2_tot += 1;
            if file_sound_idx.contains(t) {
                link2_hit += 1;
            }
        }
    }
    println!("full corpus: {parsed} files parsed; totals: {tot:?}");
    println!("SOUND payload first-u16 (at payload+0) census: {sound_var:?}");
    println!("DECSET sound_id census: {:?}", sid_census.get(&327));
    println!("DECSET play_type census: {:?}", pt_census.get(&327));
    println!("CREATE_SOUND sound_id census: {:?}", sid_census.get(&328));
    println!("CREATE_SOUND play_type census: {:?}", pt_census.get(&328));
    println!("DECSET varname census: {decset_var:?}");
    println!(
        "CREATE_SOUND varname == a SOUND record index in same file: {link2_hit}/{link2_tot}"
    );

    // Raw dump: SOUND payloads as ASCII across all district
    // missions (the payload bytes look like text, not a struct).
    let root2 = district::game_root();
    let mut shown = 0;
    for dn in ["bil", "ste", "wil"] {
        let ms = district::load_missions(&root2, dn).unwrap();
        for m in &ms {
            let blk = m.script_block();
            let p = Program::from_mission(&m.mission, blk);
            for c in m.mission.commands.iter() {
                if c.type_code == 326 && shown < 24 {
                    shown += 1;
                    let pay = p.payload(c);
                    let asc: String = pay
                        .iter()
                        .map(|b| {
                            if (0x20..0x7f).contains(b) {
                                *b as char
                            } else {
                                '.'
                            }
                        })
                        .collect();
                    println!("SOUND {} #{} len={} ascii=\"{}\"", m.key, c.index, c.len, asc);
                }
            }
        }
    }
}
// (appended census in main2 below — see m5_probe2)
