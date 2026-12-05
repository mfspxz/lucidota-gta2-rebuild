//! Corpus tests: run every parser over the real extracted game data
//! (the operator's own copy, read-only, on this machine only) and
//! require exact byte accounting. Set GTA2_GAME_DIR to the extracted
//! tree root; defaults to the lab's INV-2026-002 extraction.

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
fn corpus_sty_exact_accounting() {
    let mut files = Vec::new();
    collect(&game_dir(), "sty", &mut files);
    assert_eq!(files.len(), 4, "expected the 4 extracted .sty files");
    for f in files {
        let data = std::fs::read(&f).unwrap();
        let sty = gta2::sty::parse(&data).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        assert_eq!(sty.coverage.chunk_bytes, data.len());
        assert!(
            sty.coverage.chunk_discrepancies.is_empty(),
            "{}: discrepancies {:?}",
            f.display(),
            sty.coverage.chunk_discrepancies
        );
    }
}

#[test]
fn corpus_gmp_exact_accounting() {
    let mut files = Vec::new();
    collect(&game_dir(), "gmp", &mut files);
    assert_eq!(files.len(), 17, "expected the 17 extracted .gmp files");
    for f in files {
        let data = std::fs::read(&f).unwrap();
        let gmp = gta2::gmp::parse(&data).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        assert_eq!(gmp.coverage.chunk_bytes, data.len());
        assert!(gmp.dmap.is_some(), "{}: no DMAP", f.display());
    }
}

#[test]
fn corpus_scr_exact_accounting() {
    let mut files = Vec::new();
    collect(&game_dir(), "scr", &mut files);
    assert_eq!(files.len(), 109, "expected the 109 extracted .scr files");
    for f in files {
        let data = std::fs::read(&f).unwrap();
        let scr = gta2::scr::parse(&data).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        match scr {
            gta2::scr::Scr::Main(m) => {
                assert_eq!(m.coverage.trailing_script_nonzero, 0, "{}", f.display());
                assert_eq!(m.coverage.index_mismatches, 0, "{}", f.display());
                assert_eq!(m.coverage.unbounded_commands, 0, "{}", f.display());
            }
            gta2::scr::Scr::Mission(m) => {
                assert_eq!(m.coverage.index_mismatches, 0, "{}", f.display());
                assert_eq!(m.coverage.unbounded_commands, 0, "{}", f.display());
            }
        }
    }
}

#[test]
fn corpus_gxt_exact_accounting() {
    let mut files = Vec::new();
    collect(&game_dir(), "gxt", &mut files);
    assert_eq!(files.len(), 4, "expected the 4 extracted .gxt files");
    for f in files {
        let data = std::fs::read(&f).unwrap();
        let gxt = gta2::gxt::parse(&data).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        assert_eq!(gxt.coverage.chunk_bytes, data.len());
        assert_eq!(
            gxt.coverage.resolved,
            gxt.coverage.keys,
            "{}: unresolved keys",
            f.display()
        );
    }
}
