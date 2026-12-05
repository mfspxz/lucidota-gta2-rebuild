//! RGEN corpus tests (INV-2026-002 Phase 2): every shipped `.gmp`
//! file's RGEN chunk must be exactly 17,446 bytes, decode under the
//! 545/545/545 capacities, have all-zero padding, and satisfy the
//! structural invariants proven in the Phase 2 analysis — junction and
//! segment bounding boxes ordered, segment endpoints in range, and
//! every nonzero junction link pointing at a junction joined to the
//! source by a segment in that link's cardinal direction, with the
//! link distance equal to the Manhattan distance between the two
//! junctions' `(min_x, min_y)` corners modulo 64.
//!
//! Corpus location follows the house pattern: `GTA2_GAME_DIR` or the
//! lab's INV-2026-002 extraction.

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

fn rgen_payload(data: &[u8]) -> Vec<u8> {
    let gmp = gta2::gmp::parse(data).expect("GMP parses");
    let chunk = gmp
        .chunks
        .iter()
        .find(|c| c.name == "RGEN")
        .expect("every shipped map has an RGEN chunk");
    assert_eq!(chunk.size, gta2::rgen::RGEN_CHUNK_SIZE);
    data[chunk.offset + 8..chunk.offset + 8 + chunk.size].to_vec()
}

#[test]
fn corpus_rgen_layout_and_counts() {
    let mut files = Vec::new();
    collect(&game_dir(), "gmp", &mut files);
    assert_eq!(files.len(), 17, "expected the 17 extracted .gmp files");
    for f in &files {
        let data = std::fs::read(f).unwrap();
        let payload = rgen_payload(&data);
        let rgen = gta2::rgen::parse(&payload)
            .unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        // Counts match the decoded arrays.
        assert_eq!(rgen.junctions.len(), rgen.counts.num_junctions as usize);
        assert_eq!(rgen.h_segments.len(), rgen.counts.num_h_segments as usize);
        assert_eq!(rgen.v_segments.len(), rgen.counts.num_v_segments as usize);
        // Capacities: nothing exceeds 545, and the layout constants
        // exactly tile the chunk.
        assert!(rgen.counts.num_junctions as usize <= gta2::rgen::RGEN_CAPACITY);
        assert!(rgen.counts.num_h_segments as usize <= gta2::rgen::RGEN_CAPACITY);
        assert!(rgen.counts.num_v_segments as usize <= gta2::rgen::RGEN_CAPACITY);
        assert_eq!(
            gta2::rgen::RGEN_CAPACITY * 16 + gta2::rgen::RGEN_CAPACITY * 8
                + gta2::rgen::RGEN_CAPACITY * 8
                + 6,
            gta2::rgen::RGEN_CHUNK_SIZE
        );
        // Padding is all zero.
        assert_eq!(rgen.coverage.padding_nonzero_bytes, 0, "{}", f.display());
        assert_eq!(rgen.coverage.accounted_bytes, gta2::rgen::RGEN_CHUNK_SIZE);
        // Junction 0 is the all-zero sentinel, included in the count.
        assert_eq!(rgen.junctions[0], gta2::rgen::Junction::default());
    }
}

#[test]
fn corpus_rgen_structural_invariants() {
    let mut files = Vec::new();
    collect(&game_dir(), "gmp", &mut files);
    assert_eq!(files.len(), 17);
    let mut total_links = 0usize;
    let mut total_segments = 0usize;
    for f in &files {
        let data = std::fs::read(f).unwrap();
        let payload = rgen_payload(&data);
        let rgen = gta2::rgen::parse(&payload).unwrap();
        let nj = rgen.junctions.len();

        for (i, j) in rgen.junctions.iter().enumerate() {
            assert!(
                j.min_x <= j.max_x && j.min_y <= j.max_y,
                "{}: junction {i} bbox unordered",
                f.display()
            );
            if i > 0 {
                assert_ne!(*j, gta2::rgen::Junction::default());
                assert!((1..=3).contains(&j.junc_type), "{}: junction {i}", f.display());
            }
        }
        for seg in rgen.h_segments.iter().chain(rgen.v_segments.iter()) {
            assert!((seg.junction_num1 as usize) < nj, "{}", f.display());
            assert!((seg.junction_num2 as usize) < nj, "{}", f.display());
            assert!(seg.min_x <= seg.max_x && seg.min_y <= seg.max_y);
        }

        // Every nonzero link: bit 15 set, target in range, target
        // joined to the source by a segment in the slot's cardinal
        // direction, distance == Manhattan distance of the junctions'
        // (min_x, min_y) corners modulo 64.
        let mut nonzero_links = 0usize;
        for (i, j) in rgen.junctions.iter().enumerate() {
            let links = [
                (j.north, 0usize),
                (j.south, 1),
                (j.east, 2),
                (j.west, 3),
            ];
            for (link, slot) in links {
                if link.is_none() {
                    continue;
                }
                nonzero_links += 1;
                assert!(link.0 & 0x8000 != 0, "{}: link flag", f.display());
                let t = link.target() as usize;
                assert!(t < nj, "{}: link target {t}", f.display());
                let target = &rgen.junctions[t];
                let manhattan = (target.min_x as i32 - j.min_x as i32).abs()
                    + (target.min_y as i32 - j.min_y as i32).abs();
                assert_eq!(
                    link.distance() as i32,
                    manhattan % 64,
                    "{}: link distance {i} -> {t}",
                    f.display()
                );
                // A segment in the slot's direction joins i and t:
                // slots 0/1 (N/S) ride the vertical array, 2/3 (E/W)
                // the horizontal array.
                let segs = if slot < 2 { &rgen.v_segments } else { &rgen.h_segments };
                let joined = segs.iter().any(|s| {
                    let (a, b) = (s.junction_num1 as usize, s.junction_num2 as usize);
                    (a == i && b == t) || (a == t && b == i)
                });
                assert!(joined, "{}: link {i} -> {t} has no segment", f.display());
            }
        }
        // Segment records are stored once per directed edge: the
        // nonzero-link count equals the segment-record count.
        assert_eq!(
            nonzero_links,
            rgen.h_segments.len() + rgen.v_segments.len(),
            "{}",
            f.display()
        );
        total_links += nonzero_links;
        total_segments += rgen.h_segments.len() + rgen.v_segments.len();
    }
    assert_eq!(total_links, 3_986);
    assert_eq!(total_segments, 3_986);
}
