//! World state for the rebuild.
//!
//! Lesson 5 (GTA2-LESSONS.md): scripts are a database first — most
//! commands are declaration records that place things in the world.
//! The world is therefore the accumulated effect of the records the
//! VM has executed: the declaration database, the script variable
//! space, and every piece of state the SCR command set adjudicates
//! over (score, multiplier, respect, doors, generators, cranes,
//! phones, threads, saved counters — M2). Simulation (movement,
//! physics, traffic) is M3; nothing here pretends to it.
//!
//! All coordinates are SCR_f raw units (1/16384), kept as integers:
//! lesson 6 — simulation state in fixed point, floats only at the
//! render boundary.
//!
//! Canonical form: every state component below is folded into
//! `canonical()` in a deterministic order, so the state-trace hash
//! in the run receipts covers all of it. Record-style state
//! (declarations, ops, block edits) lives in sorted sets, which
//! makes re-executing a record in a later pass idempotent — the
//! same modelling rule M1 established for spawns.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// One entity placed by a declaration record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spawn {
    /// Index of the command that placed it (lesson 4: identity is
    /// the table index).
    pub command_index: u16,
    /// Command name, e.g. PLAYER_PED, CHAR_DECSET_2D, CAR_DECSET_3D.
    pub kind: String,
    /// SCR_f raw coordinates.
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub rot: u16,
}

/// A registered script thread (THREAD_DECLARE* record).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadInfo {
    /// Command index of the FUNCTION record heading the body.
    pub entry: u16,
    /// Char the thread is bound to (declare record's charname).
    pub charname: u16,
    /// Variable slot the thread is bound to (declare's varname).
    pub varname: u16,
    /// ENABLE_THREAD / DISABLE_THREAD state.
    pub enabled: bool,
}

/// A registered phone (DO_EASY_PHONE / PHONE_TEMPLATE record).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneInfo {
    /// Full decoded record summary (schema fields, in order).
    pub summary: String,
    /// String id of the first mission the phone launches.
    pub mission1: u16,
    /// String id of the second mission (0 = none).
    pub mission2: u16,
    /// SET_PHONE_DEAD state.
    pub dead: bool,
}

/// Door state (DOOR_DECLARE* / OPEN_DOOR / CLOSE_DOOR /
/// SET_DOOR_AUTO / SET_DOOR_MANUAL / SET_DOOR_INFO).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DoorState {
    pub open: bool,
    pub automatic: bool,
}

#[derive(Debug, Clone, Default)]
pub struct World {
    pub spawns: Vec<Spawn>,
    /// Script variable space, index-addressed. Sized generously past
    /// the main scripts' 6000-slot pointer tables; unwritten slots
    /// read as 0, matching the corpus's zero-filled convention
    /// (lesson 2).
    pub vars: Vec<i32>,
    /// Player score (the value CHECK_SCORE adjudicates against).
    pub score: i32,
    /// Score multiplier (ADD_MULTIPLIER). Starts at 1: the corpus's
    /// ADD_MULTIPLIER records carry (player=1, amount=1) and the
    /// multiplier is meaningless at 0.
    pub multiplier: i32,
    /// Player wanted level (CLEAR_WANTED_LEVEL / ALT_WANTED_LEVEL /
    /// ALTER_WANTED_LEVEL).
    pub wanted_level: i32,
    /// Player lives (ADD_LIVES / GET_NUM_LIVES / CHECK_NUM_LIVES).
    /// No corpus record exercises the family; the counter starts
    /// at 0 per the corpus's zero-filled convention.
    pub lives: i32,
    /// Per-gang respect, keyed by gang slot (the respect family's
    /// first operand in the write commands; see vm.rs).
    pub respect: BTreeMap<u16, i32>,
    /// Gang records from SET_GANG_INFO1, keyed by the resolved gang
    /// name string (or `string#<id>` when unresolved).
    pub gang_info: BTreeMap<String, String>,
    /// Entity bindings: variable slot -> declaring command name,
    /// from every record carrying a `varname` field.
    pub bindings: BTreeMap<u16, String>,
    /// Entity attribute writes: (variable slot, attribute) -> value.
    /// The attribute is the writing command's name (GIVE_WEAPON1,
    /// SET_THREAT_REACT, CAR_BULLETPROOF, ...).
    pub attributes: BTreeMap<(u16, String), i32>,
    /// Every declaration/registration record applied, as a decoded
    /// one-line summary. Set semantics: idempotent across passes.
    pub declarations: BTreeSet<String>,
    /// Every runtime operation whose complete script-level effect
    /// is the operation record itself (orders to the simulation:
    /// drive, explode, warp, edit this block, ...), as a decoded
    /// one-line summary. Set semantics: idempotent across passes.
    pub ops: BTreeSet<String>,
    /// Door state by door slot (declare records key by their own
    /// command index; door operations key by their operand).
    pub doors: BTreeMap<u16, DoorState>,
    /// Generator on/off by generator slot (SWITCH_GENERATOR1).
    pub generators: BTreeMap<u16, bool>,
    /// Crane enabled state by crane slot (ENABLE/DISABLE_CRANE).
    pub cranes: BTreeMap<u16, bool>,
    /// Train-station records by platform id (SET_STATION /
    /// SET_EMPTY_STATION summaries).
    pub stations: BTreeMap<u16, String>,
    /// Registered phones by declaring command index.
    pub phones: BTreeMap<u16, PhoneInfo>,
    /// Registered threads by THREAD_DECLARE* command index.
    pub threads: BTreeMap<u16, ThreadInfo>,
    /// Brief ids shown (DISPLAY_BRIEF family).
    pub briefs: BTreeSet<u16>,
    /// Message ids shown (DISPLAY_MESSAGE).
    pub messages: BTreeSet<u16>,
    /// On-screen counter slots currently displayed
    /// (ONSCREEN_COUNTER_DEC / ADD_ONSCREEN_COUNTER / CLEAR_COUNTER).
    pub display_counters: BTreeSet<u16>,
    /// Ambient state from SET_AMBIENT: (level raw SCR_f, time).
    pub ambient: Option<(i32, u16)>,
    /// District meta declarations (FINISH_SCORE, TOTAL_MISSIONS,
    /// PASSED_FLAG, GANG_*_MISSION_TOTAL, DEATH_ARR_STATE, ...):
    /// command name -> declared value.
    pub level_meta: BTreeMap<String, i32>,
    /// Saved-counter snapshot (COUNTER_SAVE / DO_SAVE_GAME).
    pub saved_vars: BTreeMap<u16, i32>,
    /// Indices of COUNTER_SET_SAVE records (the save-slot table).
    pub save_slots: BTreeSet<u16>,
    /// DECLARE_MISSION operands (var1, mission-state counter var2),
    /// when the script declares them.
    pub declared_mission: Option<(u16, u16)>,
    /// Exec-block entry indices spawned by START_EXEC.
    pub exec_entries: BTreeSet<u16>,
    /// Named occurrences in execution order: LEVELSTART,
    /// FINISH_LEVEL, LAUNCH_MISSION <string-id>, ...
    pub events: Vec<String>,
}

impl World {
    pub fn new() -> Self {
        World {
            vars: vec![0; 8192],
            multiplier: 1,
            ..Default::default()
        }
    }

    pub fn var(&self, idx: u16) -> i32 {
        self.vars.get(idx as usize).copied().unwrap_or(0)
    }

    pub fn set_var(&mut self, idx: u16, value: i32) {
        let i = idx as usize;
        if i >= self.vars.len() {
            self.vars.resize(i + 1, 0);
        }
        self.vars[i] = value;
    }

    pub fn player_spawn(&self) -> Option<&Spawn> {
        self.spawns.iter().find(|s| s.kind == "PLAYER_PED")
    }

    /// Place an entity. Spawn identity is the placing command's
    /// index (lessons 4 and 9: index-addressed, one reserved slot
    /// per declaration), so re-executing a declaration record in a
    /// later main-thread pass refreshes its entity in place rather
    /// than duplicating it. This is a stated M1 modelling rule.
    pub fn add_spawn(&mut self, spawn: Spawn) {
        if let Some(existing) = self
            .spawns
            .iter_mut()
            .find(|s| s.command_index == spawn.command_index)
        {
            *existing = spawn;
        } else {
            self.spawns.push(spawn);
        }
    }

    /// Canonical text form of the world state — the input to the
    /// state-trace hash in the run receipts. Deterministic: spawns
    /// in execution order, everything else in sorted order. Events
    /// are a run log, not state, and are excluded.
    pub fn canonical(&self) -> String {
        let mut s = String::new();
        for sp in &self.spawns {
            let _ = writeln!(
                s,
                "spawn {} {} {} {} {} {}",
                sp.command_index, sp.kind, sp.x, sp.y, sp.z, sp.rot
            );
        }
        let _ = writeln!(s, "score {}", self.score);
        let _ = writeln!(s, "multiplier {}", self.multiplier);
        let _ = writeln!(s, "wanted {}", self.wanted_level);
        let _ = writeln!(s, "lives {}", self.lives);
        for (i, v) in self.vars.iter().enumerate() {
            if *v != 0 {
                let _ = writeln!(s, "var {i} {v}");
            }
        }
        for (k, v) in &self.respect {
            let _ = writeln!(s, "respect {k} {v}");
        }
        for (k, v) in &self.gang_info {
            let _ = writeln!(s, "gang {k} {v}");
        }
        for (k, v) in &self.bindings {
            let _ = writeln!(s, "bind {k} {v}");
        }
        for ((k, a), v) in &self.attributes {
            let _ = writeln!(s, "attr {k} {a} {v}");
        }
        for d in &self.declarations {
            let _ = writeln!(s, "decl {d}");
        }
        for o in &self.ops {
            let _ = writeln!(s, "op {o}");
        }
        for (k, d) in &self.doors {
            let _ = writeln!(s, "door {k} open={} auto={}", d.open, d.automatic);
        }
        for (k, v) in &self.generators {
            let _ = writeln!(s, "generator {k} {v}");
        }
        for (k, v) in &self.cranes {
            let _ = writeln!(s, "crane {k} {v}");
        }
        for (k, v) in &self.stations {
            let _ = writeln!(s, "station {k} {v}");
        }
        for (k, p) in &self.phones {
            let _ = writeln!(s, "phone {k} {} dead={}", p.summary, p.dead);
        }
        for (k, t) in &self.threads {
            let _ = writeln!(
                s,
                "thread {k} entry={} char={} var={} enabled={}",
                t.entry, t.charname, t.varname, t.enabled
            );
        }
        for b in &self.briefs {
            let _ = writeln!(s, "brief {b}");
        }
        for m in &self.messages {
            let _ = writeln!(s, "message {m}");
        }
        for c in &self.display_counters {
            let _ = writeln!(s, "display_counter {c}");
        }
        if let Some((level, time)) = self.ambient {
            let _ = writeln!(s, "ambient {level} {time}");
        }
        for (k, v) in &self.level_meta {
            let _ = writeln!(s, "meta {k} {v}");
        }
        for (k, v) in &self.saved_vars {
            let _ = writeln!(s, "saved {k} {v}");
        }
        for sl in &self.save_slots {
            let _ = writeln!(s, "save_slot {sl}");
        }
        if let Some((a, b)) = self.declared_mission {
            let _ = writeln!(s, "declared_mission {a} {b}");
        }
        for e in &self.exec_entries {
            let _ = writeln!(s, "exec {e}");
        }
        s
    }
}
