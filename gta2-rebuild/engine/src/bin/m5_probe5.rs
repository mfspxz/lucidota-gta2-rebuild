//! m5_probe5: DISPLAY_MESSAGE id census vs the documented
//! announcer-vocal id set; which scripts display vocal ids.
use std::collections::{BTreeMap, BTreeSet};
use gta2_engine::district;

fn main() {
    let vocal: BTreeSet<u16> = [
        1124, 1125, 5000, 5015, 5031, 5032, 5050, 5051, 5052, 5053, 5054, 5055, 5056, 5057, 5058,
        5059, 5060, 5061, 5062, 5063, 5501, 5502, 5503, 5504, 5505, 5506, 5507, 5508, 5509, 5510,
    ]
    .into_iter()
    .collect();
    let root = district::game_root();
    let data = root.join("App_Executables").join("data");
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    let mut stack = vec![data];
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
    let mut census: BTreeMap<u16, usize> = BTreeMap::new();
    for f in &files {
        let Ok(bytes) = std::fs::read(f) else { continue };
        let Ok(scr) = gta2::scr::parse(&bytes) else { continue };
        let (cmds, block): (Vec<gta2::scr::Command>, &[u8]) = match &scr {
            gta2::scr::Scr::Main(m) => (
                m.commands.clone(),
                &bytes[gta2::scr::MAIN_POINTERS * 2
                    ..gta2::scr::MAIN_POINTERS * 2 + gta2::scr::MAIN_SCRIPT_BYTES],
            ),
            gta2::scr::Scr::Mission(m) => {
                (m.commands.clone(), &bytes[8 + gta2::scr::MISSION_POINTERS * 2..])
            }
        };
        for c in &cmds {
            if c.type_code == 117 {
                let pay = &block[c.offset + 8..c.offset + c.len];
                if pay.len() >= 2 {
                    let id = u16::from_le_bytes([pay[0], pay[1]]);
                    *census.entry(id).or_default() += 1;
                    if vocal.contains(&id) {
                        println!(
                            "vocal message {id} in {} #{}",
                            f.file_name().unwrap().to_string_lossy(),
                            c.index
                        );
                    }
                }
            }
        }
    }
    let total: usize = census.values().sum();
    println!(
        "DISPLAY_MESSAGE total {total}, distinct ids {}",
        census.len()
    );
    let hits: Vec<u16> = census
        .keys()
        .filter(|k| vocal.contains(k))
        .cloned()
        .collect();
    println!("vocal-set ids occurring: {hits:?}");
}
