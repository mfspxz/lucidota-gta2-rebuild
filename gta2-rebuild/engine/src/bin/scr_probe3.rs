//! scr_probe3: raw payload samples for named commands across the corpus.

use std::path::PathBuf;

use gta2::opcodes;
use gta2::scr::{Scr};

fn walk(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p
            .extension()
            .map(|x| x.to_string_lossy().to_lowercase() == "scr")
            .unwrap_or(false)
        {
            out.push(p);
        }
    }
}

fn main() {
    let want: Vec<String> = std::env::args().skip(1).collect();
    let root = gta2_engine::district::game_root();
    let data = root.join("App_Executables").join("data");
    let mut files = Vec::new();
    walk(&data, &mut files);
    files.sort();
    let mut counts: std::collections::HashMap<String, usize> = Default::default();
    for f in files {
        let bytes = std::fs::read(&f).unwrap();
        let parsed = gta2::scr::parse(&bytes).unwrap();
        let (cmds, block): (Vec<gta2::scr::Command>, &[u8]) = match &parsed {
            Scr::Main(m) => {
                let start = gta2::scr::MAIN_POINTERS * 2;
                (m.commands.clone(), &bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES])
            }
            Scr::Mission(m) => (
                m.commands.clone(),
                &bytes[8 + gta2::scr::MISSION_POINTERS * 2..],
            ),
        };
        let rel = f
            .strip_prefix(&data)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        for c in &cmds {
            let n = opcodes::command_name(c.type_code).unwrap_or("?").to_string();
            if want.contains(&n) {
                let e = counts.entry(n.clone()).or_insert(0);
                if *e < 4000 {
                    let payload = &block[c.offset + 8..c.offset + c.len];
                    let words: Vec<String> = payload
                        .chunks(2)
                        .map(|w| {
                            if w.len() == 2 {
                                format!("{}", u16::from_le_bytes([w[0], w[1]]))
                            } else {
                                format!("{}", w[0])
                            }
                        })
                        .collect();
                    println!("{rel} #{} {n} words=[{}]", c.index, words.join(","));
                }
                *e += 1;
            }
        }
    }
    for (n, c) in counts {
        println!("TOTAL {n}: {c}");
    }
}
