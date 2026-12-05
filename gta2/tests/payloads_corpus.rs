//! Phase 2 corpus benchmark: payload decode → encode round-trip over
//! every command of every shipped script, plus block-level
//! re-assembly byte equality. This is the Phase 2 SCR acceptance
//! test: 43,769 records, 109 files, zero mismatches allowed.

use std::path::PathBuf;

fn game_dir() -> PathBuf {
    std::env::var("GTA2_GAME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(
                "/home/hatch/workspace/rea-lab/sandbox/targets/INV-2026-002/extracted/game",
            )
        })
}

fn collect(dir: &std::path::Path, ext: &str, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                collect(&p, ext, out);
            } else if p
                .extension()
                .map(|x| x.to_string_lossy().eq_ignore_ascii_case(ext))
                .unwrap_or(false)
            {
                out.push(p);
            }
        }
    }
}

#[test]
fn corpus_scr_payload_round_trip() {
    let mut files = Vec::new();
    collect(&game_dir(), "scr", &mut files);
    assert_eq!(files.len(), 109, "expected the 109 extracted .scr files");
    let mut total_commands = 0usize;
    let mut distinct_codes = std::collections::BTreeSet::new();
    for f in &files {
        let data = std::fs::read(f).unwrap();
        let scr = gta2::scr::parse(&data).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let (commands, block): (&Vec<gta2::scr::Command>, &[u8]) = match &scr {
            gta2::scr::Scr::Main(m) => (&m.commands, &data[12000..12000 + 65536]),
            gta2::scr::Scr::Mission(m) => (&m.commands, &data[3080..]),
        };
        for cmd in commands {
            distinct_codes.insert(cmd.type_code);
            let schema = gta2::payloads::payload_schema(cmd.type_code)
                .unwrap_or_else(|| panic!("{}: no schema for code {}", f.display(), cmd.type_code));
            let payload = &block[cmd.offset + 8..cmd.offset + cmd.len];
            assert_eq!(
                payload.len(),
                schema.size as usize,
                "{}: code {} payload size",
                f.display(),
                cmd.type_code
            );
            let values = gta2::disasm::decode_payload(schema, payload)
                .unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            let encoded = gta2::disasm::encode_payload(schema, &values)
                .unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            assert_eq!(
                encoded, payload,
                "{}: code {} round-trip mismatch at index {}",
                f.display(),
                cmd.type_code,
                cmd.index
            );
            total_commands += 1;
        }
        let reassembled = gta2::disasm::reassemble_block(block, commands)
            .unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        assert_eq!(reassembled, block, "{}: block re-assembly differs", f.display());
    }
    assert_eq!(total_commands, 43769, "Phase 1 command census");
    assert_eq!(distinct_codes.len(), 287, "distinct type codes in corpus");
}

#[test]
fn corpus_scr_disassembly_smoke() {
    let data = std::fs::read(game_dir().join("App_Executables/data/bil.scr")).unwrap();
    let scr = gta2::scr::parse(&data).unwrap();
    match scr {
        gta2::scr::Scr::Main(m) => {
            let text = gta2::disasm::disassemble_main(&data, &m).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(lines.len(), m.commands.len() + 1);
            assert!(
                lines[1].contains("PLAYER_PED"),
                "first command is PLAYER_PED: {}",
                lines[1]
            );
        }
        _ => panic!("bil.scr must parse as a main script"),
    }
}
