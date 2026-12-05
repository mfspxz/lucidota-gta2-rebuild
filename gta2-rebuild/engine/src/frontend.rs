//! Front-end: level compositions and the menu state machine
//! (M6, CHARTER S9 front-end scope; Lesson 10 — a mode is a
//! manifest).
//!
//! A level is a composition of existing assets, never a code
//! path. The original ships that discipline literally: 30 `.mmp`
//! files in data/ are INI text binding a GMP, an STY and an SCR
//! plus a description and a player count ([MapFiles] — GTAMP
//! MMP spec; Phase 1 census counted 30 `.mmp` in the installer
//! table and the extracted tree holds the same 30). The three
//! single-player districts ship as bare file triples
//! (bil/ste/wil .gmp/.sty/.scr with no manifest) and the nine
//! bonus maps as GMP+SCR pairs; this module represents all
//! three kinds in the one `Composition` shape — the districts
//! and bonuses as compositions whose manifests are the file
//! triples themselves (their STY binding for the bonus maps is
//! not in the evidence and is carried unbound, never invented).
//!
//! Charter reconciliation: the S9 verification text says "25
//! multiplayer maps". The census and the disk agree on 30 MMP
//! files (6 families x 2P..6P); 25 matches no count in the
//! evidence and is recorded as a charter erratum in the M6
//! receipt. All 30 are load-tested.
//!
//! The page machine's shape is the shipped frontend's own: its
//! screens (data/frontend/*.tga) name the pages — `1_Play`,
//! `1_Options`, `1_Quit` on the first page; `2_Level1..3`,
//! `2_Bonus1..3`, `2_League`, `2_Name`, `2_Restart`,
//! `3_Tables`; and the outcome screens `LevelComplete`,
//! `GameComplete`, `PlayerDead`, `MPLose`. The host side
//! agrees: `Frontend::read_menu_input`,
//! `Frontend::UpdatePageFromUserInput`,
//! `Frontend::KeyBoard_GetKeyStates` — the frontend reads its
//! own input, separately from the game. This module models the
//! page machine at that level: states and transitions proven by
//! traces, rendering left to the M4 renderer (no new UI stack).
//! Menu key semantics are the rebuild's stated mapping (the
//! original's menu bindings are not in the evidence): FORWARD
//! = up, BACK = down, ENTER/ATTACK = confirm, SPECIAL = back —
//! press edges only.
//!
//! A level session owns the clock. The VM's scheduler
//! fast-forwards between timer wakes; a session instead
//! advances one tick per quantum: apply the input trace's held
//! state for that tick (input.rs), then resume the VM with a
//! zero tick budget and a bounded step budget. Busy-poll
//! scripts (the bonus mains poll HAS_CHAR_DIED with no waits)
//! therefore poll per tick instead of burning a whole run's
//! budget in one call — the step-cap end a quantum reports is
//! the M3 resumable cap, not a termination. Session/input
//! state is not simulation state: nothing here enters
//! `World::canonical()` except the effects input and scripts
//! themselves produce through the world API.

use std::path::{Path, PathBuf};

use crate::input::{self, Trace, ATTACK, BACK, ENTER, FORWARD, SPECIAL};
use crate::vm::Vm;
use crate::world::{World, ZoneRect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A shipped .mmp manifest.
    Mmp,
    /// A district file triple (no manifest in the tree).
    District,
    /// A bonus-map GMP+SCR pair (no manifest, STY unbound).
    Bonus,
}

/// One level composition: the assets a mode binds.
#[derive(Debug, Clone)]
pub struct Composition {
    /// Lowercase file stem, e.g. "downtown-2p", "bil", "mike2m".
    pub id: String,
    pub gmp: String,
    pub sty: Option<String>,
    pub scr: String,
    pub description: String,
    pub player_count: u32,
    pub source: Source,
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

pub fn data_dir(root: &Path) -> PathBuf {
    root.join("App_Executables").join("data")
}

/// Parse one .mmp manifest ([MapFiles] INI, per the GTAMP spec
/// and the shipped files' own shape).
pub fn parse_mmp(id: &str, text: &str) -> Result<Composition, String> {
    let get = |key: &str| -> Option<String> {
        text.lines().find_map(|l| {
            let (k, v) = l.split_once('=')?;
            if k.trim().eq_ignore_ascii_case(key) {
                Some(v.trim().to_string())
            } else {
                None
            }
        })
    };
    Ok(Composition {
        id: id.to_string(),
        gmp: get("GMPFile").ok_or("mmp: no GMPFile")?,
        sty: get("STYFile"),
        scr: get("SCRFile").ok_or("mmp: no SCRFile")?,
        description: get("Description").unwrap_or_default(),
        player_count: get("PlayerCount")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        source: Source::Mmp,
    })
}

/// Every composition in the data dir: the 30 MMP manifests,
/// the 3 district triples, the 9 bonus pairs. Sorted by id.
pub fn load_compositions(root: &Path) -> Result<Vec<Composition>, String> {
    let dir = data_dir(root);
    let mut out: Vec<Composition> = Vec::new();
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("read {}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in &entries {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let lower = name.to_lowercase();
        if lower.ends_with(".mmp") {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("read {name}: {e}"))?;
            let id = lower.trim_end_matches(".mmp").to_string();
            out.push(parse_mmp(&id, &text)?);
        }
    }
    for d in ["bil", "ste", "wil"] {
        out.push(Composition {
            id: d.to_string(),
            gmp: format!("{d}.gmp"),
            sty: Some(format!("{d}.sty")),
            scr: format!("{d}.scr"),
            description: format!("District {d} (single player)"),
            player_count: 1,
            source: Source::District,
        });
    }
    for b in [
        "lorne2e", "lorne2h", "lorne2m", "mike1e", "mike1h", "mike1m", "mike2e", "mike2h", "mike2m",
    ] {
        out.push(Composition {
            id: b.to_string(),
            gmp: format!("{b}.gmp"),
            sty: None,
            scr: format!("{b}.scr"),
            description: format!("Bonus map {b}"),
            player_count: 1,
            source: Source::Bonus,
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

/// The per-asset verdict of a composition load test.
#[derive(Debug, Clone)]
pub struct LoadVerdict {
    pub id: String,
    pub gmp: Result<String, String>,
    pub sty: Result<String, String>,
    pub scr: Result<String, String>,
}

impl LoadVerdict {
    pub fn ok(&self) -> bool {
        self.gmp.is_ok() && self.sty.is_ok() && self.scr.is_ok()
    }
    fn one(r: &Result<String, String>) -> String {
        match r {
            Ok(s) => format!("ok ({s})"),
            Err(e) => format!("FAIL ({e})"),
        }
    }
    pub fn line(&self) -> String {
        format!(
            "{}: gmp={} sty={} scr={}",
            self.id,
            Self::one(&self.gmp),
            Self::one(&self.sty),
            Self::one(&self.scr)
        )
    }
}

/// Load-test one composition: resolve each bound file
/// (case-insensitively, as the loader does) and parse it with
/// the format layer. The SCR must parse as a main script (a
/// level's script always is one in this corpus).
pub fn load_test(root: &Path, c: &Composition) -> LoadVerdict {
    let dir = data_dir(root);
    let resolve = |name: &str| -> Result<Vec<u8>, String> {
        let p = find_file(&dir, &name.to_lowercase())
            .ok_or_else(|| format!("{name} not found"))?;
        std::fs::read(&p).map_err(|e| format!("read {name}: {e}"))
    };
    let gmp = resolve(&c.gmp).and_then(|b| {
        gta2::gmp::parse(&b)
            .map(|g| format!("{} zones", g.zones.len()))
            .map_err(|e| format!("gmp parse: {e}"))
    });
    let sty = match &c.sty {
        None => Ok("unbound (no STY in evidence)".to_string()),
        Some(name) => resolve(name).and_then(|b| {
            gta2::sty::parse(&b)
                .map(|s| format!("{} tiles", s.tile_count.unwrap_or(0)))
                .map_err(|e| format!("sty parse: {e}"))
        }),
    };
    let scr = resolve(&c.scr).and_then(|b| {
        gta2::scr::parse(&b)
            .map_err(|e| format!("scr parse: {e}"))
            .and_then(|s| match s {
                gta2::scr::Scr::Main(m) => Ok(format!("main, {} commands", m.commands.len())),
                gta2::scr::Scr::Mission(_) => Err("parses as mission, not main".to_string()),
            })
    });
    LoadVerdict {
        id: c.id.clone(),
        gmp,
        sty,
        scr,
    }
}

/// Front-end pages (the shipped frontend's page inventory,
/// modelled at state level).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Title,
    ModeSelect,
    Loading,
    InLevel,
    LevelFinished,
    Quit,
}

impl Page {
    pub fn name(&self) -> &'static str {
        match self {
            Page::Title => "Title",
            Page::ModeSelect => "ModeSelect",
            Page::Loading => "Loading",
            Page::InLevel => "InLevel",
            Page::LevelFinished => "LevelFinished",
            Page::Quit => "Quit",
        }
    }
}

/// Menu inputs, press-edge level (see the module docs for the
/// stated key mapping).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuInput {
    Up,
    Down,
    Confirm,
    Back,
}

/// The stated menu mapping over the action bits: press edges
/// only. Priority order is fixed so a chord resolves
/// deterministically.
pub fn menu_input_from_bits(bits: input::Bits, prev: input::Bits) -> Option<MenuInput> {
    let pressed = bits & !prev;
    if pressed & FORWARD != 0 {
        Some(MenuInput::Up)
    } else if pressed & BACK != 0 {
        Some(MenuInput::Down)
    } else if pressed & (ENTER | ATTACK) != 0 {
        Some(MenuInput::Confirm)
    } else if pressed & SPECIAL != 0 {
        Some(MenuInput::Back)
    } else {
        None
    }
}

/// A running level: the composition's VM + world under the
/// session clock.
pub struct LevelSession {
    pub composition: Composition,
    pub vm: Vm,
    pub world: World,
    /// The main thread's start pc (LEVELSTART's successor).
    pub start_pc: u16,
    /// Session tick (the trace's clock; world.tick mirrors it).
    pub tick: u64,
    pub trace: Trace,
    /// Session log: input effects and observations, in order.
    pub log: Vec<String>,
    prev_bits: input::Bits,
}

impl LevelSession {
    /// Load a composition and run its declaration sweep. On
    /// success the world has seen LEVELSTART (the sweep ends
    /// there) and the main thread is ready at `start_pc`.
    pub fn load(root: &Path, c: &Composition) -> Result<LevelSession, String> {
        let dir = data_dir(root);
        let scr_path = find_file(&dir, &c.scr.to_lowercase())
            .ok_or_else(|| format!("{} not found", c.scr))?;
        let scr_bytes = std::fs::read(&scr_path).map_err(|e| format!("read: {e}"))?;
        let main = match gta2::scr::parse(&scr_bytes).map_err(|e| format!("scr: {e}"))? {
            gta2::scr::Scr::Main(m) => m,
            gta2::scr::Scr::Mission(_) => {
                return Err(format!("{} is a mission script", c.scr))
            }
        };
        let gmp_path = find_file(&dir, &c.gmp.to_lowercase())
            .ok_or_else(|| format!("{} not found", c.gmp))?;
        let gmp_bytes = std::fs::read(&gmp_path).map_err(|e| format!("read: {e}"))?;
        let gmp = gta2::gmp::parse(&gmp_bytes).map_err(|e| format!("gmp: {e}"))?;
        let start = gta2::scr::MAIN_POINTERS * 2;
        let block = scr_bytes[start..start + gta2::scr::MAIN_SCRIPT_BYTES].to_vec();
        let mut vm = Vm::new(&main, &block);
        // District compositions carry mission overlays; register
        // them so a session can stage mission runs in the same
        // world (LAUNCH_MISSION resolution uses the same table).
        if c.source == Source::District {
            for m in crate::district::load_missions(root, &c.id)? {
                vm.add_mission(m.key.clone(), &m.mission, m.script_block());
            }
        }
        let mut world = World::new();
        world.zones = gmp
            .zones
            .iter()
            .map(|z| ZoneRect {
                name: z.name.clone(),
                zone_type: z.zone_type,
                x: z.x as i32,
                y: z.y as i32,
                w: z.w as i32,
                h: z.h as i32,
            })
            .collect();
        let sweep = vm.run_sweep(&mut world, 0);
        let start_pc = sweep.final_pc.unwrap_or(0);
        Ok(LevelSession {
            composition: c.clone(),
            vm,
            world,
            start_pc,
            tick: 0,
            trace: Trace::new(&c.id),
            log: Vec::new(),
            prev_bits: 0,
        })
    }

    /// Advance the session `ticks` ticks: per tick, apply the
    /// trace's held input, then resume the main thread with a
    /// zero tick budget and `step_budget` steps. Returns the
    /// number of VM steps executed across the slice.
    pub fn play_ticks(&mut self, ticks: u64, step_budget: usize) -> usize {
        let mut steps = 0;
        for _ in 0..ticks {
            let bits = self.trace.bits_at(self.tick);
            self.world.tick = self.tick;
            for line in input::apply_tick(&mut self.world, bits, self.prev_bits) {
                self.log.push(format!("t{} {line}", self.tick));
            }
            self.prev_bits = bits;
            let rep = self
                .vm
                .run_thread_ticks(&mut self.world, self.start_pc, step_budget, 0, 0);
            steps += rep.steps;
            self.tick += 1;
        }
        steps
    }

    /// Has the level's script fired FINISH_LEVEL?
    pub fn finish_level_fired(&self) -> bool {
        self.world.events.iter().any(|e| e == "FINISH_LEVEL")
    }

    /// Has the level's script fired LEVELSTART?
    pub fn levelstart_fired(&self) -> bool {
        self.world.events.iter().any(|e| e == "LEVELSTART")
    }
}

/// The front-end state machine. Transitions are recorded in
/// `transitions` as "From -> To (cause)" lines — the trace the
/// M6 verification asserts over.
pub struct Frontend {
    pub page: Page,
    pub compositions: Vec<Composition>,
    pub selected: usize,
    pub session: Option<LevelSession>,
    pub transitions: Vec<String>,
}

impl Frontend {
    pub fn new(compositions: Vec<Composition>) -> Frontend {
        Frontend {
            page: Page::Title,
            compositions,
            selected: 0,
            session: None,
            transitions: Vec::new(),
        }
    }

    fn go(&mut self, to: Page, cause: &str) {
        self.transitions
            .push(format!("{} -> {} ({cause})", self.page.name(), to.name()));
        self.page = to;
    }

    /// The composition the selection cursor rests on.
    pub fn current(&self) -> &Composition {
        &self.compositions[self.selected]
    }

    /// Drive the machine with one menu input. Loading is a
    /// recorded pass-through: Confirm on a composition records
    /// ModeSelect -> Loading -> InLevel (or back to ModeSelect
    /// with the failure recorded in `transitions`).
    pub fn menu(&mut self, root: &Path, input: MenuInput) -> Result<(), String> {
        match (self.page, input) {
            (Page::Title, MenuInput::Confirm) => self.go(Page::ModeSelect, "confirm"),
            (Page::Title, MenuInput::Back) => self.go(Page::Quit, "back at title"),
            (Page::ModeSelect, MenuInput::Up) => {
                let n = self.compositions.len();
                self.selected = (self.selected + n - 1) % n;
                self.transitions
                    .push(format!("ModeSelect: select {}", self.current().id));
            }
            (Page::ModeSelect, MenuInput::Down) => {
                let n = self.compositions.len();
                self.selected = (self.selected + 1) % n;
                self.transitions
                    .push(format!("ModeSelect: select {}", self.current().id));
            }
            (Page::ModeSelect, MenuInput::Confirm) => {
                let c = self.current().clone();
                self.go(Page::Loading, &format!("confirm {}", c.id));
                match LevelSession::load(root, &c) {
                    Ok(s) => {
                        self.session = Some(s);
                        self.go(Page::InLevel, "loaded");
                    }
                    Err(e) => {
                        self.go(Page::ModeSelect, &format!("load failed: {e}"));
                    }
                }
            }
            (Page::ModeSelect, MenuInput::Back) => {
                self.session = None;
                self.go(Page::Title, "back");
            }
            (Page::InLevel, MenuInput::Back) => {
                self.session = None;
                self.go(Page::ModeSelect, "leave level");
            }
            (Page::LevelFinished, MenuInput::Confirm) => {
                self.session = None;
                self.go(Page::ModeSelect, "confirm after finish");
            }
            (Page::LevelFinished, MenuInput::Back) => {
                self.session = None;
                self.go(Page::Title, "back after finish");
            }
            _ => {}
        }
        Ok(())
    }

    /// Advance the in-level session; observe FINISH_LEVEL and
    /// transition. Returns the steps executed (0 when not in a
    /// level).
    pub fn play(&mut self, ticks: u64, step_budget: usize) -> usize {
        if self.page != Page::InLevel {
            return 0;
        }
        let steps = match &mut self.session {
            Some(s) => s.play_ticks(ticks, step_budget),
            None => 0,
        };
        if let Some(s) = &self.session {
            if s.finish_level_fired() {
                self.go(Page::LevelFinished, "FINISH_LEVEL event");
            }
        }
        steps
    }
}
