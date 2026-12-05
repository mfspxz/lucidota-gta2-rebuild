//! Phase 2 EDIT corpus test: the recovered editor-state layout must
//! account for every byte of all 17 EDIT chunks, with the header,
//! timestamp, and THSR-tail invariants holding exactly.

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
fn corpus_edit_exact_accounting() {
    let mut files = Vec::new();
    collect(&game_dir(), "gmp", &mut files);
    assert_eq!(files.len(), 17, "expected the 17 extracted .gmp files");
    let mut with_tail = 0usize;
    let mut total_flagged = 0usize;
    for f in &files {
        let data = std::fs::read(f).unwrap();
        let gmp = gta2::gmp::parse(&data).unwrap();
        let chunk = gmp
            .chunks
            .iter()
            .find(|c| c.name == "EDIT")
            .unwrap_or_else(|| panic!("{}: no EDIT chunk", f.display()));
        let payload = gta2::chunk_data(&data, chunk);
        let edit = gta2::edit::parse_edit(payload)
            .unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        assert!(
            [8400, 8500, 8700].contains(&edit.code),
            "{}: unexpected EDIT code {}",
            f.display(),
            edit.code
        );
        // stamps: B in the pre-release window 1999-09-01..1999-11-01
        assert!(
            (0x37D7_0000..0x381A_0000).contains(&edit.stamp_b),
            "{}: stamp_b {:#x} outside the 1999 window",
            f.display(),
            edit.stamp_b
        );
        if let Some(recs) = &edit.flagged {
            with_tail += 1;
            total_flagged += recs.len();
            for &(x, y, z, w) in recs {
                assert!(z <= 7, "{}: flagged cell z={z}", f.display());
                let _ = (x, y, w);
            }
        }
        println!(
            "{}: code={} rect=({},{})-({},{}) n={} stamps=({:#x},{:#x}) body distinct={} mode=({:#x},{}) tail={}",
            f.file_name().unwrap().to_string_lossy(),
            edit.code,
            edit.x1,
            edit.y1,
            edit.x2,
            edit.y2,
            edit.n,
            edit.stamp_a,
            edit.stamp_b,
            edit.body_distinct_bytes,
            edit.body_mode.0,
            edit.body_mode.1,
            edit.flagged.as_ref().map(|r| r.len()).unwrap_or(0),
        );
    }
    assert_eq!(with_tail, 11, "11 of 17 EDIT chunks carry the THSR tail");
    println!("total flagged cells across corpus: {total_flagged}");
}
