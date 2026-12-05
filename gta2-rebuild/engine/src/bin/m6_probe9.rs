//! M6 probe 9 (diagnostic): for every mission with an
//! IS_CHAR_HORN site, dump the surrounding block (12 before,
//! 8 after) to find a horn gate whose full conjunction is
//! reachable with on-foot / enter-car mechanics only.
use gta2_engine::district;
use gta2_engine::vm::{name_of, Vm};

fn show(vm: &Vm, key: &str) {
    let prog = vm.mission_program(key).unwrap();
    let pcs: Vec<u16> = prog.commands.keys().copied().collect();
    for (i, pc) in pcs.iter().enumerate() {
        let cmd = &prog.commands[pc];
        if name_of(cmd.type_code) != "IS_CHAR_HORN" {
            continue;
        }
        println!("--- {key} IS_CHAR_HORN at #{pc} ---");
        let lo = i.saturating_sub(12);
        let hi = (i + 9).min(pcs.len());
        for j in lo..hi {
            let p = pcs[j];
            let c = &prog.commands[&p];
            let pl = prog.payload(c);
            let v0 = if pl.len() >= 2 {
                u16::from_le_bytes([pl[0], pl[1]]).to_string()
            } else {
                "-".into()
            };
            let mark = if j == i { ">>>" } else { "   " };
            println!(" {mark} #{p} {} var0={v0}", name_of(c.type_code));
        }
    }
}

fn main() {
    let root = district::game_root();
    let cases: Vec<(&str, Vec<&str>)> = vec![
        ("bil", vec!["bil_re2.scr", "bil_km1.scr"]),
        ("ste", vec!["ste_se1.scr", "ste_se2.scr", "ste_sm2.scr"]),
        (
            "wil",
            vec!["wil_ye1.scr", "wil_ym1.scr", "wil_ze1.scr", "wil_zm1.scr", "wil_zm2.scr", "wil_zm3.scr"],
        ),
    ];
    for (dist, keys) in cases {
        let d = district::load(&root, dist).unwrap();
        let block = d.script_block().to_vec();
        let mut vm = Vm::new(&d.main, &block);
        for m in district::load_missions(&root, dist).unwrap() {
            vm.add_mission(m.key.clone(), &m.mission, m.script_block());
        }
        for k in keys {
            show(&vm, k);
        }
    }
}
