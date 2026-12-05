//! Corpus tests for the SDT/RAW audio banks: run the parser over
//! every bank in the real extracted game data (the operator's own
//! copy, read-only, on this machine only) and require exact byte
//! accounting against the paired RAW file. Set GTA2_GAME_DIR to the
//! extracted tree root; defaults to the lab's INV-2026-002 extraction.
//!
//! NOTE (integration): this file uses `gta2::sdt`, which requires
//! `pub mod sdt;` in src/lib.rs — added by the integrating parent.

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

/// Pair each .sdt with the .raw of the same stem (case-insensitive)
/// in the same directory.
fn banks() -> Vec<(PathBuf, PathBuf)> {
    let mut sdts = Vec::new();
    collect(&game_dir(), "sdt", &mut sdts);
    sdts.sort();
    let mut pairs = Vec::new();
    for sdt in sdts {
        let stem = sdt.file_stem().unwrap().to_string_lossy().to_lowercase();
        let dir = sdt.parent().unwrap().to_path_buf();
        let mut raw = None;
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.extension()
                .map(|x| x.to_string_lossy().eq_ignore_ascii_case("raw"))
                .unwrap_or(false)
                && p.file_stem().unwrap().to_string_lossy().to_lowercase() == stem
            {
                raw = Some(p);
            }
        }
        pairs.push((sdt, raw.expect("every SDT has a paired RAW")));
    }
    pairs
}

#[test]
fn corpus_sdt_exact_accounting() {
    let pairs = banks();
    assert_eq!(pairs.len(), 4, "expected the 4 extracted audio banks");
    for (sdt_path, raw_path) in &pairs {
        let sdt = std::fs::read(sdt_path).unwrap();
        let raw = std::fs::read(raw_path).unwrap();
        let bank =
            gta2::sdt::parse_sdt(&sdt).unwrap_or_else(|e| panic!("{}: {e}", sdt_path.display()));
        let cov = &bank.coverage;
        // SDT side: the record array is the whole file.
        assert_eq!(cov.sdt_bytes, sdt.len(), "{}", sdt_path.display());
        assert_eq!(cov.record_bytes, sdt.len(), "{}", sdt_path.display());
        assert_eq!(cov.trailing_bytes, 0, "{}", sdt_path.display());
        assert_eq!(cov.records * gta2::sdt::RECORD_LEN, sdt.len());
        // RAW side: cumulative offsets tile the RAW file exactly.
        assert!(
            cov.cumulative,
            "{}: offset chain breaks",
            sdt_path.display()
        );
        assert!(cov.offset_breaks.is_empty(), "{}", sdt_path.display());
        assert_eq!(
            cov.final_end as usize,
            raw.len(),
            "{} vs {}",
            sdt_path.display(),
            raw_path.display()
        );
        assert_eq!(cov.total_sample_bytes as usize, raw.len());
        // Sentinel: every record carries 0xFFFFFFFF.
        assert!(
            cov.sentinel_mismatches.is_empty(),
            "{}: sentinel mismatches {:?}",
            sdt_path.display(),
            cov.sentinel_mismatches
        );
        // Every sample slices out of the RAW at exactly its size, and
        // the slices reassemble the RAW byte-for-byte.
        let mut reassembled = Vec::with_capacity(raw.len());
        for entry in &bank.samples {
            let pcm = gta2::sdt::sample_pcm(entry, &raw)
                .unwrap_or_else(|e| panic!("{}: {e}", sdt_path.display()));
            assert_eq!(pcm.len(), entry.size as usize);
            reassembled.extend_from_slice(pcm);
        }
        assert_eq!(
            reassembled,
            raw,
            "{}: PCM slices != RAW",
            sdt_path.display()
        );
    }
}

#[test]
fn corpus_sdt_known_bank_shapes() {
    // Pinned census facts from INV-2026-002 Phase 2 (receipt
    // receipts/PHASE2-SDT.md): the three level banks carry 320
    // records, the frontend bank 18; FSTYLE is uniformly
    // 22050 Hz / 16-bit; each level bank carries exactly 9 records
    // with a nonzero field5.
    for (sdt_path, _raw_path) in banks() {
        let sdt = std::fs::read(&sdt_path).unwrap();
        let bank = gta2::sdt::parse_sdt(&sdt).unwrap();
        let stem = sdt_path
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_lowercase();
        if stem == "fstyle" {
            assert_eq!(bank.coverage.records, 18);
            assert_eq!(bank.coverage.rate_census, vec![(22050, 18)]);
            assert_eq!(bank.coverage.depth_census, vec![(16, 18)]);
            assert!(bank.coverage.field5_nonzero.is_empty());
        } else {
            assert_eq!(bank.coverage.records, 320, "{stem}");
            assert_eq!(bank.coverage.field5_nonzero.len(), 9, "{stem}");
            // Depth rule: the 5500 Hz records are the 8-bit ones.
            for entry in &bank.samples {
                let expect = if entry.sample_rate == 5500 { 8 } else { 16 };
                assert_eq!(entry.inferred_bits_per_sample(), expect, "{stem}");
                assert_eq!(entry.channels(), 1, "{stem}");
            }
        }
    }
}
