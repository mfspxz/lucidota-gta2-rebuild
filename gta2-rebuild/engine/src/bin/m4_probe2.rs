//! m4_probe2: brief-id resolution + CARI model set + e.gxt census.
use std::collections::BTreeMap;

use gta2_engine::district;

fn main() {
    let root = district::game_root();
    let data_dir = root.join("App_Executables").join("data");
    let e_bytes = std::fs::read(data_dir.join("e.gxt")).unwrap();
    let gxt = gta2::gxt::parse(&e_bytes).unwrap();
    println!("e.gxt keys={}", gxt.entries.len());
    let gxt_map: BTreeMap<&str, &str> = gxt
        .entries
        .iter()
        .map(|e| (e.key.as_str(), e.value.as_str()))
        .collect();

    for name in ["bil", "ste", "wil"] {
        let d = district::load(&root, name).unwrap();
        println!("\n===== {name} =====");
        let models: Vec<u8> = d.sty.cars.iter().map(|c| c.model).collect();
        println!("CARI models ({}): {:?}", models.len(), models);
        println!("main strings ({}):", d.main.strings.len());
        for s in &d.main.strings {
            println!("  id={} type={} value={:?}", s.id, s.data_type, s.value);
        }
        // DISPLAY_BRIEF summaries in the main program.
        let block = d.script_block().to_vec();
        let prog = gta2_engine::vm::Program::from_main(&d.main, &block);
        for (idx, cmd) in &prog.commands {
            let s = prog.summary(cmd);
            if s.contains("DISPLAY_BRIEF") || s.contains("DISPLAY_MESSAGE") {
                println!("  #{idx} {s}");
            }
        }
        // Try resolving every string value against e.gxt.
        let mut hits = 0;
        for s in &d.main.strings {
            if gxt_map.contains_key(s.value.as_str()) {
                hits += 1;
            }
        }
        println!("main string values found in e.gxt: {hits}/{}", d.main.strings.len());
    }
    // A few known-shape keys.
    for k in ["bil1_1", "bil1_5", "ste1_1", "wil1_1"] {
        println!("gxt[{k}] = {:?}", gxt_map.get(k));
    }
}
