//! gta2-inspect: run the clean-room format parsers over game data files
//! and print a one-line JSON coverage report per file. Read-only: the
//! data files are the operator's own copy and are never modified.

use std::process::ExitCode;

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn j_pairs(v: &[(String, usize)]) -> String {
    let inner: Vec<String> = v
        .iter()
        .map(|(a, b)| format!("[\"{}\",{}]", esc(a), b))
        .collect();
    format!("[{}]", inner.join(","))
}

fn j_triples(v: &[(String, usize, usize)]) -> String {
    let inner: Vec<String> = v
        .iter()
        .map(|(a, b, c)| format!("[\"{}\",{},{}]", esc(a), b, c))
        .collect();
    format!("[{}]", inner.join(","))
}

fn j_nums<T: std::fmt::Display>(v: &[T]) -> String {
    let inner: Vec<String> = v.iter().map(|x| x.to_string()).collect();
    format!("[{}]", inner.join(","))
}

fn report_sty(path: &str, data: &[u8]) -> String {
    match gta2::sty::parse(data) {
        Ok(s) => format!(
            "{{\"file\":\"{}\",\"format\":\"sty\",\"ok\":true,\"version\":{},\"chunks\":{},\"tiles\":{},\"sprites\":{},\"cars\":{},\"objects\":{},\"delta_sets\":{},\"spec_lists\":{},\"undecoded_chunks\":{},\"discrepancies\":{}}}",
            esc(path),
            s.version,
            s.chunks.len(),
            s.tile_count.unwrap_or(0),
            s.sprite_entries.len(),
            s.cars.len(),
            s.objects.len(),
            s.delta_index.len(),
            s.spec_lists.len(),
            j_pairs(&s.coverage.undecoded_chunks),
            j_triples(&s.coverage.chunk_discrepancies),
        ),
        Err(e) => format!(
            "{{\"file\":\"{}\",\"format\":\"sty\",\"ok\":false,\"error\":\"{}\"}}",
            esc(path),
            esc(&e.0)
        ),
    }
}

fn report_gmp(path: &str, data: &[u8]) -> String {
    match gta2::gmp::parse(data) {
        Ok(g) => {
            let (db, dc, dw) = match &g.dmap {
                Some(m) => (m.blocks.len(), m.columns.len(), m.column_words_accounted),
                None => (0, 0, 0),
            };
            let (cb, cc) = match &g.cmap {
                Some(m) => (m.blocks.len(), m.columns.len()),
                None => (0, 0),
            };
            format!(
                "{{\"file\":\"{}\",\"format\":\"gmp\",\"ok\":true,\"version\":{},\"chunks\":{},\"dmap_blocks\":{},\"dmap_columns\":{},\"dmap_column_words_accounted\":{},\"cmap_blocks\":{},\"cmap_columns\":{},\"zones\":{},\"objects\":{},\"lights\":{},\"animations\":{},\"undecoded_chunks\":{},\"discrepancies\":{}}}",
                esc(path),
                g.version,
                g.chunks.len(),
                db,
                dc,
                dw,
                cb,
                cc,
                g.zones.len(),
                g.objects.len(),
                g.lights.len(),
                g.animations.len(),
                j_pairs(&g.coverage.undecoded_chunks),
                j_triples(&g.coverage.chunk_discrepancies),
            )
        }
        Err(e) => format!(
            "{{\"file\":\"{}\",\"format\":\"gmp\",\"ok\":false,\"error\":\"{}\"}}",
            esc(path),
            esc(&e.0)
        ),
    }
}

fn report_scr(path: &str, data: &[u8]) -> String {
    match gta2::scr::parse(data) {
        Ok(gta2::scr::Scr::Main(m)) => format!(
            "{{\"file\":\"{}\",\"format\":\"scr-main\",\"ok\":true,\"commands\":{},\"strings\":{},\"command_bytes\":{},\"prefix_bytes\":{},\"trailing_script_bytes\":{},\"trailing_nonzero\":{},\"string_padding_bytes\":{},\"unknown_type_codes\":{},\"index_mismatches\":{},\"unbounded\":{}}}",
            esc(path),
            m.commands.len(),
            m.strings.len(),
            m.coverage.command_bytes,
            m.coverage.script_prefix_bytes,
            m.coverage.trailing_script_bytes,
            m.coverage.trailing_script_nonzero,
            m.coverage.string_padding_bytes,
            j_nums(&m.coverage.unknown_type_codes),
            m.coverage.index_mismatches,
            m.coverage.unbounded_commands,
        ),
        Ok(gta2::scr::Scr::Mission(m)) => format!(
            "{{\"file\":\"{}\",\"format\":\"scr-mission\",\"ok\":true,\"base\":{},\"commands\":{},\"command_bytes\":{},\"unknown_type_codes\":{},\"index_mismatches\":{},\"unbounded\":{}}}",
            esc(path),
            m.base_command_count,
            m.commands.len(),
            m.coverage.command_bytes,
            j_nums(&m.coverage.unknown_type_codes),
            m.coverage.index_mismatches,
            m.coverage.unbounded_commands,
        ),
        Err(e) => format!(
            "{{\"file\":\"{}\",\"format\":\"scr\",\"ok\":false,\"error\":\"{}\"}}",
            esc(path),
            esc(&e.0)
        ),
    }
}

fn report_gxt(path: &str, data: &[u8]) -> String {
    match gta2::gxt::parse(data) {
        Ok(g) => format!(
            "{{\"file\":\"{}\",\"format\":\"gxt\",\"ok\":true,\"version\":{},\"keys\":{},\"resolved\":{},\"dangling\":{},\"undecoded_chunks\":{}}}",
            esc(path),
            g.version,
            g.coverage.keys,
            g.coverage.resolved,
            j_nums(&g.coverage.dangling_offsets),
            j_pairs(&g.coverage.undecoded_chunks),
        ),
        Err(e) => format!(
            "{{\"file\":\"{}\",\"format\":\"gxt\",\"ok\":false,\"error\":\"{}\"}}",
            esc(path),
            esc(&e.0)
        ),
    }
}

fn inspect(path: &std::path::Path) -> Option<String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !matches!(ext.as_str(), "sty" | "gmp" | "scr" | "gxt") {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let p = path.to_string_lossy();
    Some(match ext.as_str() {
        "sty" => report_sty(&p, &data),
        "gmp" => report_gmp(&p, &data),
        "scr" => report_scr(&p, &data),
        _ => report_gxt(&p, &data),
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: gta2-inspect <file-or-dir> [...]");
        return ExitCode::from(2);
    }
    let mut failures = 0;
    let mut stack: Vec<std::path::PathBuf> = args.iter().map(std::path::PathBuf::from).collect();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&path) {
                for e in rd.flatten() {
                    stack.push(e.path());
                }
            }
        } else if let Some(line) = inspect(&path) {
            if line.contains("\"ok\":false") {
                failures += 1;
            }
            println!("{line}");
        }
    }
    if failures > 0 {
        eprintln!("{failures} file(s) failed to parse");
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
