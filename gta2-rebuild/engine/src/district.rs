//! District loading: one asset bundle per district, read from the
//! operator's own copy of the game data at runtime.
//!
//! Inventory (Phase 1 census of the extracted Classics tree): per
//! district, `<name>.sty`, `<name>.gmp`, `<name>.scr` in
//! `App_Executables/data/`, plus `Audio/<name>.sdt` /
//! `Audio/<name>.raw`. The Classics extraction mixes filename
//! cases (bil.scr vs ste.SCR), so lookup is case-insensitive.
//! Text tables (`.gxt`) are shared per language, not per district;
//! the loader reports the first one's key count as a load check.
//!
//! The data is read-only here and never copied into this tree.

use std::path::{Path, PathBuf};

use gta2::gmp::Gmp;
use gta2::scr::{MainScr, Scr};
use gta2::sty::Sty;

pub struct District {
    pub name: String,
    pub sty: Sty,
    pub sty_bytes: Vec<u8>,
    pub gmp: Gmp,
    pub main: MainScr,
    pub scr_bytes: Vec<u8>,
    /// SDT bank sample count, if the district's audio bank loaded.
    pub audio_samples: Option<usize>,
    /// RAW blob length paired with the bank.
    pub audio_raw_bytes: Option<usize>,
    /// The decoded audio bank (M5): SDT records + PCM decoded
    /// from the paired RAW, when both loaded and parsed.
    pub audio: Option<crate::audio::Bank>,
    /// Key count of the shared GXT text table, if one loaded.
    pub gxt_keys: Option<usize>,
}

/// Root of the operator's extracted game tree: `GTA2_GAME_DIR` if
/// set (the format layer's convention), else the lab's staged
/// extraction of the operator's Classics copy.
pub fn game_root() -> PathBuf {
    match std::env::var("GTA2_GAME_DIR") {
        Ok(p) if !p.is_empty() => PathBuf::from(p),
        _ => PathBuf::from(
            "/home/hatch/workspace/rea-lab/sandbox/targets/INV-2026-002/extracted/game",
        ),
    }
}

fn find_file(dir: &Path, want_lowercase: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut hits: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_lowercase() == want_lowercase)
                .unwrap_or(false)
        })
        .collect();
    hits.sort();
    hits.into_iter().next()
}

fn find_dir(dir: &Path, want_lowercase: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut hits: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .map(|n| n.to_string_lossy().to_lowercase() == want_lowercase)
                    .unwrap_or(false)
        })
        .collect();
    hits.sort();
    hits.into_iter().next()
}

fn read_required(dir: &Path, district: &str, ext: &str) -> Result<Vec<u8>, String> {
    let want = format!("{district}.{ext}");
    let path = find_file(dir, &want)
        .ok_or_else(|| format!("missing {want} in {}", dir.display()))?;
    std::fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))
}

pub fn load(root: &Path, district: &str) -> Result<District, String> {
    let data_dir = root.join("App_Executables").join("data");
    if !data_dir.is_dir() {
        return Err(format!("no data dir at {}", data_dir.display()));
    }
    let sty_bytes = read_required(&data_dir, district, "sty")?;
    let sty = gta2::sty::parse(&sty_bytes).map_err(|e| format!("sty: {e}"))?;
    let gmp_bytes = read_required(&data_dir, district, "gmp")?;
    let gmp = gta2::gmp::parse(&gmp_bytes).map_err(|e| format!("gmp: {e}"))?;
    let scr_bytes = read_required(&data_dir, district, "scr")?;
    let main = match gta2::scr::parse(&scr_bytes).map_err(|e| format!("scr: {e}"))? {
        Scr::Main(m) => m,
        Scr::Mission(_) => return Err(format!("{district}.scr is a mission script, not a main")),
    };

    // Audio bank (optional in the report, loaded when present).
    let (mut audio_samples, mut audio_raw_bytes, mut audio) = (None, None, None);
    if let Some(audio_dir) = find_dir(&data_dir, "audio") {
        let mut sdt_bytes = None;
        if let Some(sdt_path) = find_file(&audio_dir, &format!("{district}.sdt")) {
            if let Ok(bytes) = std::fs::read(&sdt_path) {
                if let Ok(bank) = gta2::sdt::parse_sdt(&bytes) {
                    audio_samples = Some(bank.samples.len());
                }
                sdt_bytes = Some(bytes);
            }
        }
        let mut raw_bytes = None;
        if let Some(raw_path) = find_file(&audio_dir, &format!("{district}.raw")) {
            if let Ok(bytes) = std::fs::read(&raw_path) {
                audio_raw_bytes = Some(bytes.len());
                raw_bytes = Some(bytes);
            }
        }
        // M5: the decoded bank for the playback model. A bank
        // that fails to decode leaves the M1-era counts standing
        // and the model without a bank — never a load failure.
        if let (Some(sdt), Some(raw)) = (sdt_bytes, raw_bytes) {
            audio = crate::audio::Bank::from_bytes(&sdt, raw).ok();
        }
    }

    // Shared text table: first .gxt in the data dir, sorted for
    // determinism.
    let mut gxt_keys = None;
    if let Ok(entries) = std::fs::read_dir(&data_dir) {
        let mut gxts: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .map(|e| e.to_string_lossy().to_lowercase() == "gxt")
                    .unwrap_or(false)
            })
            .collect();
        gxts.sort();
        if let Some(path) = gxts.into_iter().next() {
            if let Ok(bytes) = std::fs::read(&path) {
                if let Ok(gxt) = gta2::gxt::parse(&bytes) {
                    gxt_keys = Some(gxt.entries.len());
                }
            }
        }
    }

    Ok(District {
        name: district.to_string(),
        sty,
        sty_bytes,
        gmp,
        main,
        scr_bytes,
        audio_samples,
        audio_raw_bytes,
        audio,
        gxt_keys,
    })
}

impl District {
    /// The main script's raw 65536-byte script block (the VM's
    /// address space), sliced out of the container per the layout
    /// the format layer established.
    pub fn script_block(&self) -> &[u8] {
        let start = gta2::scr::MAIN_POINTERS * 2;
        &self.scr_bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES]
    }
}

/// One mission overlay script of a district.
pub struct MissionFile {
    /// Lowercase `.scr` filename, e.g. "bil_end.scr" — the key
    /// LAUNCH_MISSION resolution produces (string-table filename
    /// with `.mis` replaced by `.scr`).
    pub key: String,
    pub mission: gta2::scr::MissionScr,
    pub bytes: Vec<u8>,
}

impl MissionFile {
    /// The mission's raw script block (everything after the 8-byte
    /// header and the 1536-entry pointer table).
    pub fn script_block(&self) -> Vec<u8> {
        let start = 8 + gta2::scr::MISSION_POINTERS * 2;
        self.bytes[start..].to_vec()
    }
}

/// Load every mission script in the district's mission directory
/// (`data/<district>/`), sorted by filename for determinism.
/// Multiplayer mains live directly in `data/` and are not
/// missions; they are not loaded here.
pub fn load_missions(root: &Path, district: &str) -> Result<Vec<MissionFile>, String> {
    let data_dir = root.join("App_Executables").join("data");
    let Some(dir) = find_dir(&data_dir, district) else {
        return Ok(Vec::new());
    };
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("read {}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .map(|x| x.to_string_lossy().to_lowercase() == "scr")
                .unwrap_or(false)
        })
        .collect();
    paths.sort();
    let mut out = Vec::new();
    for path in paths {
        let bytes = std::fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        let key = path
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match gta2::scr::parse(&bytes).map_err(|e| format!("scr {}: {e}", path.display()))? {
            Scr::Mission(m) => out.push(MissionFile {
                key,
                mission: m,
                bytes,
            }),
            Scr::Main(_) => {
                return Err(format!("{} parses as a main script, not a mission", path.display()))
            }
        }
    }
    Ok(out)
}
