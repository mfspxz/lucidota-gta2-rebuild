//! m4_probe3: how do brief_ids resolve? Inspect the e.gxt key space.
use gta2_engine::district;

fn main() {
    let root = district::game_root();
    let data_dir = root.join("App_Executables").join("data");
    for f in ["e.gxt", "bob_e.gxt"] {
        let bytes = std::fs::read(data_dir.join(f)).unwrap();
        let gxt = gta2::gxt::parse(&bytes).unwrap();
        println!("{f}: {} keys", gxt.entries.len());
        let keys: Vec<&str> = gxt.entries.iter().map(|e| e.key.as_str()).collect();
        println!("  first 20: {:?}", &keys[..20.min(keys.len())]);
        let numeric: Vec<&&str> = keys.iter().filter(|k| k.chars().all(|c| c.is_ascii_digit())).collect();
        println!("  purely numeric keys: {} {:?}", numeric.len(), &numeric[..10.min(numeric.len())]);
        for want in ["3230", "3724", "6146", "2900"] {
            let hit = gxt.entries.iter().find(|e| e.key == want);
            println!("  key {want}: {:?}", hit.map(|e| &e.value));
        }
        let bkeys: Vec<&&str> = keys.iter().filter(|k| k.starts_with('b')).take(10).collect();
        println!("  b-keys sample: {bkeys:?}");
    }
}
