//! m5_probe3: the CREATE_SOUND records whose varname is NOT a
//! SOUND record index in the same file (the 4 exceptions).
use std::collections::BTreeSet;
use gta2_engine::district;
use gta2_engine::vm::Program;

fn main() {
    let root = district::game_root();
    let data = root.join("App_Executables").join("data");
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    let mut stack = vec![data];
    while let Some(dir) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() { stack.push(p); }
                else if p.extension().map(|x| x.to_string_lossy().to_lowercase()=="scr").unwrap_or(false) { files.push(p); }
            }
        }
    }
    files.sort();
    for f in &files {
        let Ok(bytes) = std::fs::read(f) else { continue };
        let Ok(scr) = gta2::scr::parse(&bytes) else { continue };
        let (cmds, block): (Vec<gta2::scr::Command>, Vec<u8>) = match &scr {
            gta2::scr::Scr::Main(m) => (m.commands.clone(), bytes[gta2::scr::MAIN_POINTERS*2..gta2::scr::MAIN_POINTERS*2+gta2::scr::MAIN_SCRIPT_BYTES].to_vec()),
            gta2::scr::Scr::Mission(m) => (m.commands.clone(), bytes[8+gta2::scr::MISSION_POINTERS*2..].to_vec()),
        };
        let sound_idx: BTreeSet<u16> = cmds.iter().filter(|c| c.type_code==326).map(|c| c.index).collect();
        for c in &cmds {
            if c.type_code==328 {
                let pay = &block[c.offset+8..c.offset+28];
                let var = u16::from_le_bytes([pay[0],pay[1]]);
                if !sound_idx.contains(&var) {
                    println!("{} #{} CREATE_SOUND varname={} (SOUND idx in file: {:?}...)",
                        f.file_name().unwrap().to_string_lossy(), c.index, var,
                        sound_idx.iter().take(6).collect::<Vec<_>>());
                }
            }
        }
    }
}
