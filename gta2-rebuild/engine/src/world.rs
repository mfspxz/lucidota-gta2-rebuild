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

/// A script sound object (M5): a SOUND_DECSET declaration or
/// the object a CREATE_SOUND binds into a SOUND declaration
/// slot. Identity is the declaration slot (the M5 linkage
/// census in the M5 receipt): the map key is the slot — a
/// SOUND_DECSET's own command index, or the varname a
/// CREATE_SOUND carries. Positions are SCR_f raw values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundDef {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// The script sound type (payload byte 16 of the family's
    /// 20-byte record shape).
    pub sound_id: u8,
    /// The script play type (payload byte 17): 0 = PLAY_FOREVER,
    /// 1 = PLAY_INSTANT. The byte-to-enum mapping is graded
    /// INFERENCE in the M5 receipt.
    pub play_type: u8,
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
    /// CHECK_ANSWERED_PHONE state.
    pub answered: bool,
    /// CHECK_FAIL_PHONE_TIMER state.
    pub timer_failed: bool,
}

/// Door state (DOOR_DECLARE* / OPEN_DOOR / CLOSE_DOOR /
/// SET_DOOR_AUTO / SET_DOOR_MANUAL / SET_DOOR_INFO).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DoorState {
    pub open: bool,
    pub automatic: bool,
}

// ----------------------------------------------------------------
// M3 simulation state
// ----------------------------------------------------------------

/// What kind of entity a declaration placed. The SCR condition
/// family dispatches on this (car queries vs char queries).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntKind {
    Char,
    Car,
    Object,
}

/// Dynamic state of one placed entity, keyed by its variable
/// slot (lesson 4: identity is the index; the player is slot 1 —
/// the corpus's own convention, proven at M2 for the score
/// family and used by every char condition whose var1 is 1).
///
/// Every field is state the M3 conditions read, and every field's
/// at-rest value is the value the declaration records imply:
/// alive, unwrecked, undamaged, on foot, no events recorded.
/// Fields whose dynamics belong to a later milestone (camera
/// "onscreen", input "horn") exist as owned state whose M3
/// population is empty/false — the condition is genuine over the
/// state; the state is honestly unpopulated, and the M3 receipt
/// names the owning milestone for each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entity {
    pub kind: EntKind,
    /// SCR_f raw position (mutable: the simulation moves things).
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub rot: u16,
    /// Cars: the declaration's car_id. Objects: obj_id. Chars:
    /// occupation. (CHECK_CAR_MODEL / CHECK_OBJ_MODEL read it.)
    pub model: i32,
    /// The declaration's remap word, as a signed value.
    pub remap: i32,
    // -- char state --
    /// Health on the corpus's own scale: the only CHECK_HEALTH
    /// site tests the player against 100 (bil_km3 #1707), and
    /// chars spawn undamaged — full health is modelled as 100.
    /// The scale anchor is an inference from that single site,
    /// recorded in the M3 receipt.
    pub health: i32,
    pub dead: bool,
    pub arrested: bool,
    /// Car slot the char is in, if any (IS_CHAR_IN_CAR family).
    pub in_car: Option<u16>,
    /// Group number from ADD_GROUP (group membership is by
    /// number: ADD_GROUP_TO_CHARACTER in T.M.'s published forms).
    pub group: Option<i32>,
    pub obj_pass: bool,
    pub obj_fail: bool,
    pub spotted_player: bool,
    pub heads: i32,
    pub horn: bool,
    pub firing: bool,
    pub on_fire: bool,
    pub stopped: bool,
    pub stunned: bool,
    pub in_air: bool,
    pub sunk: bool,
    // -- car state --
    /// Damage level (CHECK_CAR_DAMAGE_LEVEL). 0 = undamaged.
    pub damage: i32,
    pub wrecked: bool,
    pub crushed: bool,
    /// Char slot of the driver, if any.
    pub driver: Option<u16>,
    /// Weapon ids the car carries (HAS_CAR_GOT_WEAPON).
    pub weapons: std::collections::BTreeSet<i32>,
    pub carbomb: bool,
    /// Trailer slot this car is loaded ON (PUT_CAR_ON_TRAILER).
    pub on_trailer: Option<u16>,
    /// Trailer slot attached behind this car (IS_TRAILER_ATTACHED).
    pub trailer_attached: Option<u16>,
    pub emerg_lights: bool,
}

impl Entity {
    pub fn new(kind: EntKind, x: i32, y: i32, z: i32, rot: u16, model: i32, remap: i32) -> Entity {
        Entity {
            kind,
            x,
            y,
            z,
            rot,
            model,
            remap,
            health: 100,
            dead: false,
            arrested: false,
            in_car: None,
            group: None,
            obj_pass: false,
            obj_fail: false,
            spotted_player: false,
            heads: 0,
            horn: false,
            firing: false,
            on_fire: false,
            stopped: false,
            stunned: false,
            in_air: false,
            sunk: false,
            damage: 0,
            wrecked: false,
            crushed: false,
            driver: None,
            weapons: std::collections::BTreeSet::new(),
            carbomb: false,
            on_trailer: None,
            trailer_attached: None,
            emerg_lights: false,
        }
    }

    /// Block coordinates of the entity's position (SCR_f raw /
    /// 16384, floored — positions sit at block centres, .5).
    pub fn block(&self) -> (i32, i32, i32) {
        (
            self.x.div_euclid(16384),
            self.y.div_euclid(16384),
            self.z.div_euclid(16384),
        )
    }
}

/// One map zone from the district's GMP (name + block rect).
/// IS_CHAR_IN_ZONE / IS_CHAR_IN_GANGZONE resolve a script string
/// to a zone name and test the char's block against the rect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneRect {
    pub name: String,
    pub zone_type: u8,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Bonus-object outcome state (HAS_BONUS_PASSED / _FAILED /
/// _FINISHED), keyed by the bonus's variable slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BonusState {
    pub passed: bool,
    pub failed: bool,
    pub finished: bool,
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
    // -- M3 simulation state (see Entity) --
    /// Placed entities by variable slot; the player is slot 1.
    pub entities: BTreeMap<u16, Entity>,
    /// The district's map zones (from the GMP), for the zone
    /// conditions. Empty until the district loader supplies them.
    pub zones: Vec<ZoneRect>,
    /// Weapon-hit records: (car slot, weapon/KILLED_BY id) —
    /// Phase 3's host account names this bookkeeping explicitly
    /// (IsWeaponHitRecorded / ClearWeaponHitFlag).
    pub weapon_hits: BTreeSet<(u16, i32)>,
    /// Weapon-hit records against chars: (char slot, weapon id)
    /// — CHECK_WEAPON_TYPE_HIT_CHAR's state.
    pub char_hits: BTreeSet<(u16, i32)>,
    /// Alarms currently ringing, by entity slot
    /// (IS_ALARM_RINGING's state; unpopulated at M3).
    pub alarms_ringing: BTreeSet<u16>,
    /// Punch records: (victim slot, attacker slot).
    pub punches: BTreeSet<(u16, u16)>,
    /// Last attacker per victim (STORE_LAST_CHAR_PUNCHED).
    pub last_punched_by: BTreeMap<u16, u16>,
    /// Bonus outcome state by bonus slot.
    pub bonuses: BTreeMap<u16, BonusState>,
    /// SETUP_MODELCHECK_DESTROY target car model, when armed.
    pub model_check_target: Option<i32>,
    /// A target-model wreck is waiting to be consumed by
    /// MODEL_CHECK (HAS_MODELCHECK_HAPPENED). Consume-on-read:
    /// the compiled counting loops in bil_rm1 increment a counter
    /// per MODEL_CHECK evaluation, which only counts wrecks if
    /// each true evaluation consumes one event.
    pub model_check_pending: bool,
    /// CHECK_DEATHARREST_EXECUTED state.
    pub death_arrest_executed: bool,
    /// HAS_PARK_FINISHED state.
    pub park_finished: bool,
    /// Crane load state by crane slot (GET_CAR_INFO_FROM_CRANE's
    /// boolean side: is the crane holding a car).
    pub crane_holding: BTreeMap<u16, bool>,
    /// Group leaders by group number (MAKE_NEW_LEADER_OF_GROUP).
    pub group_leaders: BTreeMap<i32, u16>,
    /// Items currently on screen, populated by the M4 camera
    /// (`set_camera` below). At M3 no component populated it, so
    /// IS_ITEM_ONSCREEN read it genuinely and found it empty.
    pub onscreen_items: BTreeSet<u16>,
    /// Camera rectangle in SCR_f raw units, half-open
    /// [x0, x1) x [y0, y1), set by the M4 renderer. Renderer state,
    /// not simulation state: like `tick`, it is not part of
    /// `canonical()`.
    pub camera: Option<(i32, i32, i32, i32)>,
    /// Simulation tick: the scheduler's clock. DELAY timers are
    /// measured in ticks. Not part of `canonical()` — the fixed
    /// point is a property of the state, not of the clock.
    pub tick: u64,
    /// DECLARE_MISSION operands (var1, mission-state counter var2),
    /// when the script declares them.
    pub declared_mission: Option<(u16, u16)>,
    /// Exec-block entry indices spawned by START_EXEC.
    pub exec_entries: BTreeSet<u16>,
    /// Named occurrences in execution order: LEVELSTART,
    /// FINISH_LEVEL, LAUNCH_MISSION <string-id>, ...
    pub events: Vec<String>,
    /// Script sound objects by declaration slot (M5).
    /// Presentation-layer state: like `tick` and `camera`, it
    /// is not part of `canonical()`, so the M1–M4 fixed-point
    /// hashes reproduce byte-for-byte.
    pub sounds: BTreeMap<u16, SoundDef>,
    /// Tick-stamped audio event log (M5): emitter creations
    /// and deletions and announcer vocal events, in execution
    /// order. A run log, not state — excluded from
    /// `canonical()` like `events`.
    pub audio_log: Vec<String>,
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

    /// Set the camera rectangle (SCR_f raw units, half-open) and
    /// repopulate `onscreen_items` with the entities whose
    /// position falls inside it. This is the population M3 left
    /// to M4: IS_ITEM_ONSCREEN / IS_CHAR_FIRE_ONSCREEN read the
    /// set genuinely, POINT_ONSCREEN reads the rectangle.
    pub fn set_camera(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.camera = Some((x0, y0, x1, y1));
        self.onscreen_items = self
            .entities
            .iter()
            .filter(|(_, e)| e.x >= x0 && e.x < x1 && e.y >= y0 && e.y < y1)
            .map(|(slot, _)| *slot)
            .collect();
    }

    /// Is the SCR_f point (x, y) inside the camera rectangle?
    /// No camera -> nothing is on screen.
    pub fn point_onscreen(&self, x: i32, y: i32) -> bool {
        match self.camera {
            Some((x0, y0, x1, y1)) => x >= x0 && x < x1 && y >= y0 && y < y1,
            None => false,
        }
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

    // ------------------------------------------------------------
    // M3 simulation API
    //
    // The state transitions the simulated world (and the M3
    // adversarial scenarios) can perform. Script conditions read
    // exactly this state; nothing else mutates it except the
    // script state-effect commands the VM adjudicates as genuine.
    // ------------------------------------------------------------

    /// Register or refresh the entity a declaration placed, keyed
    /// by variable slot. Refresh updates the declaration facts
    /// (position, model, remap) and preserves dynamic state —
    /// re-executing a declaration must not un-wreck a car.
    pub fn place_entity(&mut self, slot: u16, fresh: Entity) {
        match self.entities.get_mut(&slot) {
            Some(e) => {
                e.x = fresh.x;
                e.y = fresh.y;
                e.z = fresh.z;
                e.rot = fresh.rot;
                e.model = fresh.model;
                e.remap = fresh.remap;
            }
            None => {
                self.entities.insert(slot, fresh);
            }
        }
    }

    pub fn entity(&self, slot: u16) -> Option<&Entity> {
        self.entities.get(&slot)
    }

    /// Wreck a car: damage full, wrecked set; if the car matches
    /// an armed SETUP_MODELCHECK_DESTROY target, a model-check
    /// event becomes pending.
    pub fn wreck_car(&mut self, slot: u16) {
        let model = match self.entities.get_mut(&slot) {
            Some(e) => {
                e.wrecked = true;
                e.damage = 100;
                Some(e.model)
            }
            None => None,
        };
        if let (Some(m), Some(target)) = (model, self.model_check_target) {
            if m == target {
                self.model_check_pending = true;
            }
        }
    }

    pub fn crush_car(&mut self, slot: u16) {
        if let Some(e) = self.entities.get_mut(&slot) {
            e.crushed = true;
            e.wrecked = true;
            e.damage = 100;
        }
    }

    pub fn sink_car(&mut self, slot: u16) {
        if let Some(e) = self.entities.get_mut(&slot) {
            e.sunk = true;
        }
    }

    pub fn kill_char(&mut self, slot: u16) {
        if let Some(e) = self.entities.get_mut(&slot) {
            e.dead = true;
            e.health = 0;
        }
    }

    /// Move an entity to a raw SCR_f position (the scenario
    /// driver for LOCATE waits: the player walks into the area).
    pub fn move_entity(&mut self, slot: u16, x: i32, y: i32, z: i32) {
        if let Some(e) = self.entities.get_mut(&slot) {
            e.x = x;
            e.y = y;
            e.z = z;
        }
        // Keep the declaration-side spawn record in step for the
        // player (the render boundary reads spawns).
        if slot == 1 {
            if let Some(sp) = self.spawns.iter_mut().find(|s| s.kind == "PLAYER_PED") {
                sp.x = x;
                sp.y = y;
                sp.z = z;
            }
        }
    }

    /// Put a char in a car (as driver when the car has none).
    pub fn enter_car(&mut self, char_slot: u16, car_slot: u16) {
        if let Some(c) = self.entities.get_mut(&car_slot) {
            if c.driver.is_none() {
                c.driver = Some(char_slot);
            }
        }
        if let Some(ch) = self.entities.get_mut(&char_slot) {
            ch.in_car = Some(car_slot);
        }
    }

    pub fn exit_car(&mut self, char_slot: u16) {
        let car = self.entities.get(&char_slot).and_then(|ch| ch.in_car);
        if let Some(car_slot) = car {
            if let Some(c) = self.entities.get_mut(&car_slot) {
                if c.driver == Some(char_slot) {
                    c.driver = None;
                }
            }
        }
        if let Some(ch) = self.entities.get_mut(&char_slot) {
            ch.in_car = None;
        }
    }

    /// Number of chars currently in a car (driver + passengers).
    pub fn car_occupants(&self, car_slot: u16) -> i32 {
        self.entities
            .values()
            .filter(|e| e.in_car == Some(car_slot))
            .count() as i32
    }

    /// Number of living members of a group number; a char with no
    /// group forms a singleton group of itself (the reading that
    /// makes CHECK_NUMBER_ALIVE_IN_GROUP(player, 1) meaningful —
    /// recorded as an inference in the M3 receipt).
    pub fn group_alive_count(&self, char_slot: u16) -> i32 {
        match self.entities.get(&char_slot) {
            None => 0,
            Some(e) => match e.group {
                None => {
                    if e.dead {
                        0
                    } else {
                        1
                    }
                }
                Some(g) => self
                    .entities
                    .values()
                    .filter(|m| m.group == Some(g) && !m.dead)
                    .count() as i32,
            },
        }
    }

    pub fn punch(&mut self, victim: u16, attacker: u16) {
        self.punches.insert((victim, attacker));
        self.last_punched_by.insert(victim, attacker);
    }

    pub fn weapon_hit_car(&mut self, car: u16, weapon: i32) {
        self.weapon_hits.insert((car, weapon));
    }

    /// Is a char inside the named zone? Zone names resolve
    /// through the script string table (the caller resolves the
    /// string id); the rect test is on block coordinates.
    pub fn char_in_zone(&self, char_slot: u16, zone_name: &str) -> bool {
        let Some(e) = self.entities.get(&char_slot) else {
            return false;
        };
        let (bx, by, _) = e.block();
        self.zones.iter().any(|z| {
            z.name == zone_name && bx >= z.x && bx < z.x + z.w && by >= z.y && by < z.y + z.h
        })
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
            let _ = writeln!(s, "phone {k} {} dead={} answered={} timer_failed={}", p.summary, p.dead, p.answered, p.timer_failed);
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
        // M3 simulation state.
        for (slot, e) in &self.entities {
            let _ = writeln!(
                s,
                "ent {slot} {:?} {} {} {} rot={} model={} remap={} health={} dead={} arrested={} in_car={:?} group={:?} obj={}/{} spotted={} heads={} horn={} firing={} on_fire={} stopped={} stunned={} in_air={} sunk={} damage={} wrecked={} crushed={} driver={:?} weapons={:?} carbomb={} on_trailer={:?} trailer_att={:?} emerg={}",
                e.kind, e.x, e.y, e.z, e.rot, e.model, e.remap, e.health, e.dead,
                e.arrested, e.in_car, e.group, e.obj_pass, e.obj_fail,
                e.spotted_player, e.heads, e.horn, e.firing, e.on_fire,
                e.stopped, e.stunned, e.in_air, e.sunk, e.damage, e.wrecked,
                e.crushed, e.driver, e.weapons, e.carbomb, e.on_trailer,
                e.trailer_attached, e.emerg_lights
            );
        }
        for z in &self.zones {
            let _ = writeln!(s, "zone {} type={} {} {} {} {}", z.name, z.zone_type, z.x, z.y, z.w, z.h);
        }
        for (car, w) in &self.weapon_hits {
            let _ = writeln!(s, "weapon_hit {car} {w}");
        }
        for (v, a) in &self.punches {
            let _ = writeln!(s, "punch {v} {a}");
        }
        for (v, a) in &self.last_punched_by {
            let _ = writeln!(s, "last_punched {v} {a}");
        }
        for (k, b) in &self.bonuses {
            let _ = writeln!(s, "bonus {k} passed={} failed={} finished={}", b.passed, b.failed, b.finished);
        }
        if let Some(t) = self.model_check_target {
            let _ = writeln!(s, "model_check_target {t}");
        }
        let _ = writeln!(s, "model_check_pending {}", self.model_check_pending);
        let _ = writeln!(s, "death_arrest_executed {}", self.death_arrest_executed);
        let _ = writeln!(s, "park_finished {}", self.park_finished);
        for (k, v) in &self.crane_holding {
            let _ = writeln!(s, "crane_holding {k} {v}");
        }
        for (k, v) in &self.group_leaders {
            let _ = writeln!(s, "group_leader {k} {v}");
        }
        for i in &self.onscreen_items {
            let _ = writeln!(s, "onscreen {i}");
        }
        for (c, w) in &self.char_hits {
            let _ = writeln!(s, "char_hit {c} {w}");
        }
        for a in &self.alarms_ringing {
            let _ = writeln!(s, "alarm {a}");
        }
        s
    }
}
