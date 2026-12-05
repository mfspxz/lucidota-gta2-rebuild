//! World state for the rebuild.
//!
//! Lesson 5 (GTA2-LESSONS.md): scripts are a database first — most
//! commands are declaration records that place things in the world.
//! The world is therefore, at M1, exactly the accumulated effect of
//! the declaration records the VM has executed, plus the script
//! variable space and the score. Simulation (movement, physics,
//! traffic) is M3; nothing here pretends to it.
//!
//! All coordinates are SCR_f raw units (1/16384), kept as integers:
//! lesson 6 — simulation state in fixed point, floats only at the
//! render boundary.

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
    /// Named occurrences in execution order: LEVELSTART,
    /// FINISH_LEVEL, LAUNCH_MISSION <payload-var1>, ...
    pub events: Vec<String>,
}

impl World {
    pub fn new() -> Self {
        World {
            spawns: Vec::new(),
            vars: vec![0; 8192],
            score: 0,
            events: Vec::new(),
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
    /// in execution order, non-zero variables in index order.
    /// Events are a run log, not state, and are excluded.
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
        for (i, v) in self.vars.iter().enumerate() {
            if *v != 0 {
                let _ = writeln!(s, "var {i} {v}");
            }
        }
        s
    }
}
