//! The SCR VM host (M2: full command-set adjudication).
//!
//! Thread model, established from the compiled corpus (M1 flow
//! probe of bil.scr, read directly from the operator's copy; see
//! ../PROVENANCE.md):
//!
//! * Every command's `cmd_next` is its compiled successor — the
//!   thread is a linked list over the index space (lesson 4).
//!   GOTO needs no special case: its `cmd_next` *is* the target.
//! * A condition command's `cmd_next` is the IF_JUMP that consumes
//!   it (possibly through a NOT). IF_JUMP's own `cmd_next` is the
//!   true edge; its payload field `else_jump_or_endif_index`
//!   (u16 at payload offset 2) is the false edge. Condition groups
//!   combine with AND unless an OR record intervenes or the
//!   IF_JUMP's own `or_logical_operator` field is set — the field
//!   name is the Phase 2 schema's, and it is the only OR evidence
//!   the compiled form carries (the AND/OR type codes themselves
//!   never occur in the corpus).
//! * LEVELEND's `cmd_next` is 65535: the thread terminator.
//!
//! Startup model: the region before LEVELSTART (MISSIONSTART in a
//! mission) is a declaration database (lesson 5) *plus* dormant
//! function bodies. A body is headed by a THREAD_DECLARE*/FUNCTION
//! pair and extends to the next THREAD_DECLARE*/FUNCTION header or
//! the region's end — NOT to the first RETURN: wil.scr's body at
//! #1117 contains a mid-body RETURN at #1120 with a jump-target
//! segment after it (#1122–1127, holding DISABLE_THREAD /
//! STOP_PHONE_RING / LAUNCH_MISSION wil_tra), which M1's
//! RETURN-closed sweep misread as open region. M2 corrects the
//! extent rule; the wil sweep numbers change accordingly and the
//! M2 receipt explains the delta. Bodies are definitions: the
//! sweep registers their thread headers (and a body's leading
//! DO_EASY_PHONE/PHONE_TEMPLATE record, the load-time phone
//! registration Phase 3's AddPhoneThread implies) and counts the
//! rest dormant.
//!
//! Threads: the main thread restarts at LEVELSTART's successor
//! each pass (M1 pass model, retained — see the M2 receipt's
//! reconciliation against Phase 3's ScriptManager account).
//! START_EXEC spawns a real thread over its block (entry =
//! cmd_next, end = the matching STOP_EXEC, depth-counted); the
//! spawning thread continues at the STOP_EXEC's successor. A
//! spawned thread runs after its spawner yields or ends, in spawn
//! order. DELAY / DELAY_HERE and a standalone LOCATE_* (the
//! language's wait construct) block the executing thread until the
//! next pass. Declared threads (THREAD_DECLARE*) are registered
//! but never auto-started: in the engine they run on game events
//! (phone answered, char reached, ...), and a headless rest-state
//! run has none. ENABLE_THREAD / DISABLE_THREAD flip their
//! registered state (operand = the declare record's own index —
//! wil.scr #1123 disables thread 1117, its own declare).
//!
//! Missions: LAUNCH_MISSION's operand is a string id into the
//! *main* script's string table (Phase 3: FindStringById),
//! resolving to a type-21 mission filename (bil #1083 -> string
//! 1083 "bil_end.mis"; ste's every LAUNCH carries 551 =
//! "ste_end.mis"; wil carries 822 = "wil_end.mis" and 1125 =
//! "wil_tra.mis"). The mission file of that name (`.mis` -> `.scr`,
//! in the district's mission directory) loads as an overlay
//! program and runs to completion in the same world before the
//! launching thread resumes. DECLARE_MISSION (var1=1, var2=N)
//! declares counter N as the mission-state counter: every phone
//! body's guard reads exactly that counter (bil 144, ste 301,
//! wil 538/547 pair) before launching.
//!
//! Adjudication classes (see `classify`): every type code is
//! genuine (VM-owned state semantics), genuine-record (its
//! complete effect is a world record written through its proven
//! Phase 2 schema), recorded-op (its complete script-level effect
//! is the recorded operation; the simulation consequences belong
//! to M3+), structural (compile-structure marker), sim-condition
//! (a condition over state M3 will simulate — evaluated false and
//! counted, never hidden), or deferred (no schema exists to
//! decode it with; none occur in the corpus).

use std::collections::{BTreeMap, HashSet, VecDeque};

use gta2::disasm::{self, FieldValue};
use gta2::opcodes;
use gta2::payloads;
use gta2::scr::{Command, MainScr, MissionScr, StringEntry};

use crate::world::{PhoneInfo, Spawn, ThreadInfo, World};

// ----------------------------------------------------------------
// Programs
// ----------------------------------------------------------------

/// One loaded script (a district main, or one mission overlay).
pub struct Program {
    pub commands: BTreeMap<u16, Command>,
    pub block: Vec<u8>,
    pub strings: Vec<StringEntry>,
}

impl Program {
    pub fn from_main(main: &MainScr, block: &[u8]) -> Program {
        Program {
            commands: main.commands.iter().map(|c| (c.index, c.clone())).collect(),
            block: block.to_vec(),
            strings: main.strings.clone(),
        }
    }

    pub fn from_mission(mission: &MissionScr, block: Vec<u8>) -> Program {
        Program {
            commands: mission
                .commands
                .iter()
                .map(|c| (c.index, c.clone()))
                .collect(),
            block,
            strings: Vec::new(),
        }
    }

    fn payload<'a>(&'a self, cmd: &Command) -> &'a [u8] {
        let start = cmd.offset + 8;
        let end = cmd.offset + cmd.len;
        if start > end || end > self.block.len() {
            return &[];
        }
        &self.block[start..end]
    }

    pub fn string_value(&self, id: u16) -> Option<&str> {
        self.strings
            .iter()
            .find(|s| s.id == id as u32)
            .map(|s| s.value.as_str())
    }

    fn decoded(&self, cmd: &Command) -> Option<Vec<(String, FieldValue)>> {
        let schema = payloads::payload_schema(cmd.type_code)?;
        let values = disasm::decode_payload(schema, self.payload(cmd)).ok()?;
        Some(
            schema
                .fields
                .iter()
                .map(|f| f.name.to_string())
                .zip(values)
                .collect(),
        )
    }

    /// One-line decoded summary of a command (the disassembler's
    /// own rendering: index, name, every field view).
    fn summary(&self, cmd: &Command) -> String {
        disasm::disassemble_command(&self.block, cmd)
            .unwrap_or_else(|_| format!("#{} {}", cmd.index, name_of(cmd.type_code)))
    }

    fn field_u16(&self, cmd: &Command, want: &str) -> Option<u16> {
        self.decoded(cmd)?.into_iter().find_map(|(n, v)| {
            if n == want {
                match v {
                    FieldValue::U16(x) => Some(x),
                    FieldValue::I16(x) => Some(x as u16),
                    FieldValue::U8(x) => Some(x as u16),
                    _ => None,
                }
            } else {
                None
            }
        })
    }
}

// ----------------------------------------------------------------
// Reports
// ----------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreadEnd {
    LevelStart,
    MissionStart,
    LevelEnd,
    FinishedLevel,
    MissionEnd,
    FinishedMission,
    StopExec,
    Blocked,
    StepCap,
    ReturnEmpty,
    Sentinel,
    Fault(String),
}

impl ThreadEnd {
    pub fn label(&self) -> String {
        match self {
            ThreadEnd::LevelStart => "levelstart".to_string(),
            ThreadEnd::MissionStart => "missionstart".to_string(),
            ThreadEnd::LevelEnd => "levelend".to_string(),
            ThreadEnd::FinishedLevel => "finished_level".to_string(),
            ThreadEnd::MissionEnd => "missionend".to_string(),
            ThreadEnd::FinishedMission => "finished_mission".to_string(),
            ThreadEnd::StopExec => "stop_exec".to_string(),
            ThreadEnd::Blocked => "blocked".to_string(),
            ThreadEnd::StepCap => "step_cap".to_string(),
            ThreadEnd::ReturnEmpty => "return_empty".to_string(),
            ThreadEnd::Sentinel => "sentinel".to_string(),
            ThreadEnd::Fault(m) => format!("fault: {m}"),
        }
    }
}

#[derive(Debug, Default)]
pub struct ThreadReport {
    pub start: u16,
    pub steps: usize,
    pub end: Option<ThreadEnd>,
    pub final_pc: Option<u16>,
    pub histogram: BTreeMap<String, usize>,
    pub unmodelled: BTreeMap<String, usize>,
    pub dormant: BTreeMap<String, usize>,
    pub functions_declared: usize,
    pub unevaluated_conditions: BTreeMap<String, usize>,
    pub anomalies: Vec<String>,
    pub trace: Vec<String>,
    /// Threads run during this pass (main + spawned exec threads).
    pub threads_run: usize,
    /// Missions launched during this pass/sweep, by filename.
    pub missions_launched: Vec<String>,
}

impl ThreadReport {
    fn anomaly(&mut self, msg: String) {
        if self.anomalies.len() < 32 {
            self.anomalies.push(msg);
        }
    }
    fn merge(&mut self, other: ThreadReport) {
        self.steps += other.steps;
        for (k, v) in other.histogram {
            *self.histogram.entry(k).or_insert(0) += v;
        }
        for (k, v) in other.unmodelled {
            *self.unmodelled.entry(k).or_insert(0) += v;
        }
        for (k, v) in other.dormant {
            *self.dormant.entry(k).or_insert(0) += v;
        }
        for (k, v) in other.unevaluated_conditions {
            *self.unevaluated_conditions.entry(k).or_insert(0) += v;
        }
        self.functions_declared += other.functions_declared;
        self.anomalies.extend(other.anomalies);
        self.missions_launched.extend(other.missions_launched);
        self.trace.extend(other.trace);
    }
}

// ----------------------------------------------------------------
// Adjudication
// ----------------------------------------------------------------

/// The M2 disposition classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Full semantics over VM-owned state.
    Genuine,
    /// Complete effect is a world record (declaration/registration).
    Record,
    /// Complete script-level effect is the recorded operation;
    /// simulation consequences belong to M3+.
    RecordedOp,
    /// Compile-structure marker; no runtime effect.
    Structural,
    /// Condition over state the simulation (M3) will own.
    SimCondition,
    /// No Phase 2 schema exists; cannot be decoded. None occur in
    /// the corpus.
    DeferredNoSchema,
}

impl Class {
    pub fn label(&self) -> &'static str {
        match self {
            Class::Genuine => "genuine",
            Class::Record => "genuine-record",
            Class::RecordedOp => "recorded-op",
            Class::Structural => "structural",
            Class::SimCondition => "sim-condition",
            Class::DeferredNoSchema => "deferred-no-schema",
        }
    }
}

const COMPARISONS_I: &[&str] = &["S_EQUAL_I", "S_LEQUAL_I", "S_LESS_I", "S_GEQUAL_I", "S_GREATER_I"];
const COMPARISONS_S: &[&str] = &["S_EQUAL_S", "S_LEQUAL_S", "S_LESS_S", "S_GEQUAL_S", "S_GREATER_S"];

/// Conditions the VM evaluates genuinely (VM-owned state only).
fn is_genuine_condition(name: &str) -> bool {
    COMPARISONS_I.contains(&name)
        || COMPARISONS_S.contains(&name)
        || matches!(
            name,
            "CHECK_SCORE"
                | "CHECK_RESPECT_IS"
                | "CHECK_RESPECT_GREATER"
                | "BRIEF_ONSCREEN"
                | "CHECK_MULT"
                | "CHECK_NUM_LIVES"
        )
}

/// Conditions over simulated state (positions, health, damage,
/// group membership, event flags): M3 owns the state they query.
fn is_sim_condition(name: &str) -> bool {
    matches!(
        name,
        "IS_CHAR_IN_CAR"
            | "IS_CHAR_IN_MODEL"
            | "IS_CHAR_IN_ANY_CAR"
            | "CHECK_HEALTH"
            | "HAS_CHAR_DIED"
            | "CHECK_CAR_DAMAGE"
            | "IS_CHAR_OBJ_PASS"
            | "IS_CAR_IN_BLOCK"
            | "IS_CAR_WRECKED"
            | "CHECK_CAR_MODEL"
            | "CHECK_CAR_REMAP"
            | "IS_ITEM_ONSCREEN"
            | "IS_CHAR_FIRE_ONSCREEN"
            | "IS_CHAR_IN_GANG"
            | "CHECK_NUM_ALIVE"
            | "HAS_CAR_WEAPON"
            | "IS_CHAR_IN_ZONE"
            | "IS_CHAR_HORN"
            | "CHECK_MAX_PASS"
            | "IS_TRAILER_ATT"
            | "IS_CAR_ON_TRAIL"
            | "SPOTTED_PLAYER"
            | "IS_GROUP_IN_CAR"
            | "BEEN_PUNCHED_BY"
            | "IS_CAR_CRUSHED"
            | "CHECK_HEADS"
            | "CHECK_DEATH_ARR"
            | "CHECK_BONUS1"
            | "CHECK_BONUS2"
            | "CHECK_BONUS3"
            | "MODEL_CHECK"
            | "CARBOMB_ACTIVE"
            | "WEAP_HIT_CAR"
            | "ANY_WEAPON_HIT_CAR"
            | "CAR_IN_AREA"
            | "IS_CHAR_OBJ_FAIL"
            | "IS_CHAR_STOPPED"
            | "IS_CHAR_STUNNED"
            | "CHECK_CAR_DRIVER"
            | "IS_ALARM_RINGING"
            | "LAST_WEAPON_HIT"
            | "CHECK_WEAPONHIT"
            | "IS_CHAR_ON_FIRE"
            | "GROUP_IN_AREA"
            | "CHECK_CURRENT_WEAPON"
            | "CAR_IN_AIR"
            | "CHAR_IN_AIR"
            | "CHAR_SUNK"
            | "IS_BUS_FULL"
            | "CHECK_CAR_BOTH"
            | "IS_CHAR_FIRING_AREA"
            | "CAR_GOT_DRIVER"
            | "PUNCHED_SOMEONE"
            | "CHECK_PHONE"
            | "CHECK_PHONETIMER"
            | "GET_LAST_PUNCHED"
    )
}

/// The wait-construct family: standalone, a LOCATE blocks the
/// thread until its area test holds (never, at rest).
fn is_locate(name: &str) -> bool {
    matches!(
        name,
        "LOCATE_CHAR_ANY"
            | "LOCATE_CHAR_ONFOOT"
            | "LOCATE_CHAR_BY_CAR"
            | "LOC_SECOND_CHAR"
            | "LOC_SEC_CHAR_CAR"
            | "LOC_SEC_CHAR_ANY"
    )
}

/// Commands with genuine VM-state semantics beyond the generic
/// record mechanisms (control flow is matched separately).
fn is_genuine(name: &str) -> bool {
    is_genuine_condition(name)
        || matches!(
            name,
            "SET_COUNTER_INT"
                | "SET_COUNTER_VAR"
                | "S_PLUS_I"
                | "S_MINUS_I"
                | "S_PLUS_S"
                | "S_MINUS_S"
                | "S_IS_S_PLUS_I"
                | "S_IS_S_MINUS_I"
                | "S_IS_S_PLUS_S"
                | "S_IS_S_MINUS_S"
                | "S_IS_S_DIV_I"
                | "S_IS_S_DIV_S"
                | "S_IS_S_MULT_I"
                | "S_IS_S_MULT_S"
                | "S_IS_S_MOD_I"
                | "S_IS_S_MOD_S"
                | "INCREMENT"
                | "DECREMENT"
                | "ADD_SCORE1"
                | "ADD_SCORE2"
                | "ADDSCORE_NO_MULT"
                | "GET_SCORE"
                | "ADD_MULTIPLIER"
                | "GET_MULT"
                | "CHECK_MULT"
                | "ADD_LIVES"
                | "GET_NUM_LIVES"
                | "CHECK_NUM_LIVES"
                | "SET_GANG_RESPECT"
                | "CHANGE_RESPECT"
                | "CHANGE_GANG_RESP"
                | "SAVE_RESPECT"
                | "RESTORE_RESPECT"
                | "CLEAR_WANTED_LEVEL"
                | "ALT_WANTED_LEVEL"
                | "ALTER_WANTED_LEVEL"
                | "OPEN_DOOR"
                | "CLOSE_DOOR"
                | "SET_DOOR_AUTO"
                | "SET_DOOR_MANUAL"
                | "SWITCH_GENERATOR1"
                | "SWITCH_GENERATOR2"
                | "SWITCH_GENERATOR3"
                | "SWITCH_GENERATOR4"
                | "ENABLE_CRANE"
                | "DISABLE_CRANE"
                | "ENABLE_THREAD"
                | "DISABLE_THREAD"
                | "DISPLAY_BRIEF"
                | "DISPLAY_BRIEF_NOW"
                | "DISPLAY_BRIEF_SOON"
                | "DISPLAY_MESSAGE"
                | "CLEAR_BRIEFS"
                | "ONSCREEN_COUNTER_DEC"
                | "ADD_ONSCREEN_COUNTER"
                | "CLEAR_COUNTER"
                | "SET_AMBIENT"
                | "SET_STATION"
                | "SET_EMPTY_STATION"
                | "COUNTER_SAVE"
                | "DO_SAVE_GAME"
                | "DECLARE_MISSION"
                | "GIVE_WEAPON1"
                | "GIVE_WEAPON2"
                | "REMOVE_WEAPON"
                | "SET_PHONE_DEAD"
                | "NOT"
                | "AND"
                | "OR"
                | "IF_JUMP"
                | "GOSUB"
                | "RETURN"
                | "GOTO"
                | "LEVELEND"
                | "FINISH_LEVEL"
                | "MISSIONEND"
                | "FINISH_MISSION"
                | "START_EXEC"
                | "STOP_EXEC"
                | "DELAY"
                | "DELAY_HERE"
                | "LAUNCH_MISSION"
        )
}

/// Declaration/registration records: their complete effect is the
/// world record they write (plus bindings/spawns where positional).
fn is_record(name: &str) -> bool {
    name.contains("_DEC")
        || matches!(
            name,
            "PLAYER_PED"
                | "COUNTER"
                | "COUNTER_SET_SAVE"
                | "THREAD_DECLARE1"
                | "THREAD_DECLARE2"
                | "THREAD_DECLARE3"
                | "THREAD_DECLARE4"
                | "THREAD_DECLARE5"
                | "DO_EASY_PHONE"
                | "PHONE_TEMPLATE"
                | "SET_GANG_INFO1"
                | "SET_GANG_INFO2"
                | "MAP_ZONE1"
                | "MAP_ZONE2"
                | "MAP_ZONE_SET"
                | "SET_DOOR_INFO"
                | "DOOR_DECLARE_S1"
                | "DOOR_DECLARE_S2"
                | "DOOR_DECLARE_S3"
                | "DOOR_DECLARE_D1"
                | "DOOR_DECLARE_D2"
                | "DOOR_DECLARE_D3"
                | "DECLARE_CARLIST"
                | "DECLARE_POLICE"
                | "TIMER_DECLARE"
                | "BONUS_DECLARE"
                | "START_BONUS1"
                | "START_BONUS2"
                | "START_BONUS3"
                | "START_BONUS4"
                | "START_BASIC_KF"
                | "DO_BASIC_KF"
                | "SET_BONUS_RATING"
                | "FINISH_SCORE"
                | "TOTAL_MISSIONS"
                | "TOTAL_SECRETS"
                | "PASSED_FLAG"
                | "1_PASSED_FLAG"
                | "2_PASSED_FLAG"
                | "3_PASSED_FLAG"
                | "SECRETS_PASSED"
                | "SECRETS_FAILED"
                | "GANG_1_MISSION_TOTAL"
                | "GANG_2_MISSION_TOTAL"
                | "GANG_3_MISSION_TOTAL"
                | "DEC_GANG_1_FLAG"
                | "DEC_GANG_2_FLAG"
                | "DEC_GANG_3_FLAG"
                | "DEATH_ARR_STATE"
                | "DEC_DEATH_BASE_1"
                | "DEC_DEATH_BASE_2"
                | "DEC_DEATH_BASE_3"
                | "SETUP_MODEL_CHECK"
                | "RADIOSTATION_DEC"
                | "MAKE_CAR_DUMMY"
                | "SUPPRESS_MODEL"
                | "LEVEL_END_ARROW1"
                | "LEVEL_END_ARROW2"
        )
}

/// The disposition of one type code, from its name and whether a
/// Phase 2 payload schema exists for it. The executor's dispatch
/// uses the same name sets, so the table cannot drift from the
/// implementation.
pub fn classify(code: u16) -> Class {
    let Some(name) = opcodes::command_name(code) else {
        return Class::DeferredNoSchema;
    };
    if payloads::payload_schema(code).is_none() {
        return Class::DeferredNoSchema;
    }
    if matches!(name, "FUNCTION" | "LEVELSTART" | "MISSIONSTART") {
        return Class::Structural;
    }
    if is_genuine(name) {
        return Class::Genuine;
    }
    if is_sim_condition(name) || is_locate(name) {
        return Class::SimCondition;
    }
    if is_record(name) {
        return Class::Record;
    }
    Class::RecordedOp
}

// ----------------------------------------------------------------
// Operand helpers
// ----------------------------------------------------------------

pub fn name_of(code: u16) -> String {
    opcodes::command_name(code)
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("type_{code}"))
}

fn p1(payload: &[u8]) -> u16 {
    if payload.len() >= 2 {
        u16::from_le_bytes([payload[0], payload[1]])
    } else {
        0
    }
}

fn p2(payload: &[u8]) -> u16 {
    if payload.len() >= 4 {
        u16::from_le_bytes([payload[2], payload[3]])
    } else {
        0
    }
}

fn p2i(payload: &[u8]) -> i16 {
    p2(payload) as i16
}

fn i32_at(payload: &[u8], off: usize) -> i32 {
    if payload.len() >= off + 4 {
        i32::from_le_bytes([
            payload[off],
            payload[off + 1],
            payload[off + 2],
            payload[off + 3],
        ])
    } else {
        0
    }
}

fn compare(name: &str, lhs: i32, rhs: i32) -> bool {
    match name
        .strip_suffix("_I")
        .or_else(|| name.strip_suffix("_S"))
        .unwrap_or(name)
    {
        "S_EQUAL" => lhs == rhs,
        "S_LEQUAL" => lhs <= rhs,
        "S_LESS" => lhs < rhs,
        "S_GEQUAL" => lhs >= rhs,
        "S_GREATER" => lhs > rhs,
        _ => false,
    }
}

fn is_thread_declare(name: &str) -> bool {
    name.starts_with("THREAD_DECLARE")
}

// ----------------------------------------------------------------
// Threads
// ----------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    /// Thread finished (carries the end kind).
    Ended(ThreadEnd),
    /// Thread waits (DELAY / standalone LOCATE): resume next pass
    /// at the stored pc.
    Blocked,
    /// Thread launched a mission; it suspends until the mission
    /// completes, then resumes at the stored pc.
    Launch(String),
}

#[derive(Debug, Clone)]
struct ThreadState {
    pc: u16,
    stack: Vec<u16>,
    /// The condition flag: condition commands set it (combining
    /// into an open group), NOT flips it, IF_JUMP branches on it.
    /// This is the compiled corpus's own model: condition chains
    /// are short-circuit sequences of condition + IF_JUMP records
    /// (bil_ke2 #1155-1161), ops may sit between a condition and
    /// its IF_JUMP without closing the group (bil_end #1213-1217),
    /// and an IF_JUMP reached with no open group simply re-tests
    /// the flag (the structural jump chains at loop heads).
    flag: bool,
    /// A condition has executed since the last IF_JUMP.
    group_open: bool,
    /// True for the district main thread / a mission's main thread.
    is_main: bool,
}

impl ThreadState {
    fn new(pc: u16, is_main: bool) -> ThreadState {
        ThreadState {
            pc,
            stack: Vec::new(),
            flag: false,
            group_open: false,
            is_main,
        }
    }
    /// Combine one condition result into the flag. `or_mode` is
    /// the consuming IF_JUMP's or_logical_operator, found by
    /// walking the condition's own cmd_next chain.
    fn combine(&mut self, value: bool, or_mode: bool) {
        if self.group_open {
            self.flag = if or_mode {
                self.flag || value
            } else {
                self.flag && value
            };
        } else {
            self.flag = value;
            self.group_open = true;
        }
    }
}

/// The or_logical_operator of the IF_JUMP that consumes the
/// condition at `cmd`: follow cmd_next through any further
/// conditions and NOTs until an IF_JUMP (or anything else).
fn group_or_mode(prog: &Program, cmd: &Command) -> bool {
    let mut cur = cmd.cmd_next;
    for _ in 0..64 {
        let Some(c) = prog.commands.get(&cur) else {
            return false;
        };
        let n = name_of(c.type_code);
        if n == "IF_JUMP" {
            let pl = prog.payload(c);
            return pl.len() >= 2 && u16::from_le_bytes([pl[0], pl[1]]) != 0;
        }
        if n == "NOT" || is_genuine_condition(&n) || is_sim_condition(&n) || is_locate(&n) {
            cur = c.cmd_next;
            continue;
        }
        return false;
    }
    false
}

pub struct Vm {
    main: Program,
    missions: BTreeMap<String, Program>,
    /// Missions whose declaration sweep has already run.
    swept_missions: HashSet<String>,
    /// Main thread saved across passes when it blocks.
    main_saved: Option<ThreadState>,
    /// Exec threads still live (blocked) across passes.
    exec_live: Vec<ThreadState>,
}

impl Vm {
    pub fn new(main: &MainScr, block: &[u8]) -> Vm {
        Vm {
            main: Program::from_main(main, block),
            missions: BTreeMap::new(),
            swept_missions: HashSet::new(),
            main_saved: None,
            exec_live: Vec::new(),
        }
    }

    /// Register a mission overlay program under its lowercase
    /// `.scr` filename (e.g. "bil_end.scr").
    pub fn add_mission(&mut self, key: String, mission: &MissionScr, block: Vec<u8>) {
        self.missions
            .insert(key, Program::from_mission(mission, block));
    }

    pub fn main_program(&self) -> &Program {
        &self.main
    }

    /// Index of the LEVELSTART command in the main script.
    pub fn levelstart_index(&self) -> Option<u16> {
        self.main
            .commands
            .values()
            .find(|c| name_of(c.type_code) == "LEVELSTART")
            .map(|c| c.index)
    }

    fn terminator_index(prog: &Program, name: &str) -> Option<u16> {
        prog.commands
            .values()
            .find(|c| name_of(c.type_code) == name)
            .map(|c| c.index)
    }

    /// Is `cmd` a condition feeding an IF_JUMP? Structural test
    /// from the compiled thread shape: its successor is an
    /// IF_JUMP, or a NOT whose successor is an IF_JUMP.
    fn feeds_if_jump(prog: &Program, cmd: &Command) -> bool {
        let next_name = prog
            .commands
            .get(&cmd.cmd_next)
            .map(|c| name_of(c.type_code));
        match next_name.as_deref() {
            Some("IF_JUMP") => true,
            Some("NOT") => prog
                .commands
                .get(&cmd.cmd_next)
                .and_then(|n| prog.commands.get(&n.cmd_next))
                .map(|c| name_of(c.type_code) == "IF_JUMP")
                .unwrap_or(false),
            _ => false,
        }
    }

    // ------------------------------------------------------------
    // Record application (declarations, bindings, spawns, ops)
    // ------------------------------------------------------------

    /// Declaration spawns: a command places an entity when its
    /// name marks it as a declaration/creation and its proven
    /// payload schema carries pos.x/pos.y/pos.z.
    fn try_spawn(prog: &Program, cmd: &Command, name: &str, world: &mut World) {
        if !(name == "PLAYER_PED" || name.contains("_DEC") || name.starts_with("CREATE_")) {
            return;
        }
        let Some(schema) = payloads::payload_schema(cmd.type_code) else {
            return;
        };
        let Ok(values) = disasm::decode_payload(schema, prog.payload(cmd)) else {
            return;
        };
        let (mut x, mut y, mut z, mut rot) = (None, None, None, 0u16);
        for (field, value) in schema.fields.iter().zip(values.iter()) {
            match (field.name, value) {
                ("pos.x", FieldValue::Fixed(v)) => x = Some(*v),
                ("pos.y", FieldValue::Fixed(v)) => y = Some(*v),
                ("pos.z", FieldValue::Fixed(v)) => z = Some(*v),
                ("rot", FieldValue::U16(v)) => rot = *v,
                _ => {}
            }
        }
        if let (Some(x), Some(y), Some(z)) = (x, y, z) {
            world.add_spawn(Spawn {
                command_index: cmd.index,
                kind: name.to_string(),
                x,
                y,
                z,
                rot,
            });
        }
    }

    /// Apply a declaration/registration record: bindings, the
    /// declarations log, and the typed registries (threads are
    /// registered by the sweep/thread code, phones and gangs here).
    fn apply_record_impl(
        main_prog: &Program,
        prog: &Program,
        cmd: &Command,
        name: &str,
        world: &mut World,
    ) {
        Self::try_spawn(prog, cmd, name, world);
        if let Some(varname) = prog.field_u16(cmd, "varname") {
            world.bindings.insert(varname, name.to_string());
        }
        world.declarations.insert(prog.summary(cmd));
        match name {
            "DO_EASY_PHONE" | "PHONE_TEMPLATE" => {
                let mission1 = prog.field_u16(cmd, "mission1").unwrap_or(0);
                let mission2 = prog.field_u16(cmd, "mission2").unwrap_or(0);
                let summary = prog.summary(cmd);
                world
                    .phones
                    .entry(cmd.index)
                    .and_modify(|p| {
                        p.summary = summary.clone();
                        p.mission1 = mission1;
                        p.mission2 = mission2;
                    })
                    .or_insert(PhoneInfo {
                        summary,
                        mission1,
                        mission2,
                        dead: false,
                    });
            }
            "SET_GANG_INFO1" | "SET_GANG_INFO2" => {
                if let Some(gid) = prog.field_u16(cmd, "gangname") {
                    let key = main_prog
                        .string_value(gid)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("string#{gid}"));
                    world.gang_info.insert(key, prog.summary(cmd));
                }
            }
            "DOOR_DECLARE_S1" | "DOOR_DECLARE_S2" | "DOOR_DECLARE_S3" | "DOOR_DECLARE_D1"
            | "DOOR_DECLARE_D2" | "DOOR_DECLARE_D3" => {
                world.doors.entry(cmd.index).or_default();
            }
            "COUNTER_SET_SAVE" => {
                world.save_slots.insert(cmd.index);
            }
            "FINISH_SCORE" | "TOTAL_MISSIONS" | "TOTAL_SECRETS" | "PASSED_FLAG"
            | "1_PASSED_FLAG" | "2_PASSED_FLAG" | "3_PASSED_FLAG" | "SECRETS_PASSED"
            | "SECRETS_FAILED" | "GANG_1_MISSION_TOTAL" | "GANG_2_MISSION_TOTAL"
            | "GANG_3_MISSION_TOTAL" | "DEC_GANG_1_FLAG" | "DEC_GANG_2_FLAG"
            | "DEC_GANG_3_FLAG" | "DEATH_ARR_STATE" | "DEC_DEATH_BASE_1"
            | "DEC_DEATH_BASE_2" | "DEC_DEATH_BASE_3" => {
                let payload = prog.payload(cmd);
                let v = if payload.len() >= 4 {
                    p2i(payload) as i32
                } else {
                    p1(payload) as i32
                };
                world.level_meta.insert(name.to_string(), v);
            }
            _ => {}
        }
    }

    /// Apply a recorded operation: the full decoded record goes to
    /// the ops log; a primary attribute write is extracted where
    /// the schema carries an entity operand (varname / charname /
    /// carname / var1) and a value operand (objective / var2 /
    /// the FOUR_PARAMS i32 at offset 4).
    fn apply_op_impl(prog: &Program, cmd: &Command, name: &str, world: &mut World) {
        Self::try_spawn(prog, cmd, name, world);
        world.ops.insert(prog.summary(cmd));
        if let Some(fields) = prog.decoded(cmd) {
            let target = ["varname", "charname", "carname", "var1"]
                .iter()
                .find_map(|want| {
                    fields.iter().find(|(n, _)| n == want).and_then(|(_, v)| match v {
                        FieldValue::U16(x) => Some(*x),
                        FieldValue::I16(x) => Some(*x as u16),
                        _ => None,
                    })
                });
            if let Some(t) = target {
                let value = ["objective", "var2"]
                    .iter()
                    .find_map(|want| {
                        fields.iter().find(|(n, _)| n == want).and_then(|(_, v)| match v {
                            FieldValue::U16(x) => Some(*x as i32),
                            FieldValue::I16(x) => Some(*x as i32),
                            _ => None,
                        })
                    })
                    .unwrap_or_else(|| i32_at(prog.payload(cmd), 4));
                world.attributes.insert((t, name.to_string()), value);
            }
        }
    }

    // ------------------------------------------------------------
    // Genuine semantics
    // ------------------------------------------------------------

    /// The genuine state-effect families (counter arithmetic,
    /// score, respect, doors, generators, cranes, display state,
    /// saved counters). Returns true when the command was claimed.
    /// Control-flow commands are handled by the executor itself.
    fn state_effect_impl(
        prog: &Program,
        cmd: &Command,
        name: &str,
        world: &mut World,
    ) -> bool {
        let payload = prog.payload(cmd);
        match name {
            "SET_COUNTER_INT" => world.set_var(p1(payload), p2i(payload) as i32),
            "SET_COUNTER_VAR" => {
                let v = world.var(p2(payload));
                world.set_var(p1(payload), v);
            }
            "S_PLUS_I" => {
                let v = world.var(p1(payload)) + p2i(payload) as i32;
                world.set_var(p1(payload), v);
            }
            "S_MINUS_I" => {
                let v = world.var(p1(payload)) - p2i(payload) as i32;
                world.set_var(p1(payload), v);
            }
            "S_IS_S_PLUS_I" => {
                let v = world.var(p2(payload)) + i32_at(payload, 4);
                world.set_var(p1(payload), v);
            }
            "S_IS_S_MINUS_I" => {
                let v = world.var(p2(payload)) - i32_at(payload, 4);
                world.set_var(p1(payload), v);
            }
            "S_PLUS_S" => {
                let v = world.var(p1(payload)) + world.var(p2(payload));
                world.set_var(p1(payload), v);
            }
            "S_MINUS_S" => {
                let v = world.var(p1(payload)) - world.var(p2(payload));
                world.set_var(p1(payload), v);
            }
            // The S_IS_S_* family is FOUR_PARAMS: var1 is the
            // destination, var2/var3 are source variable indices,
            // and the _I forms take their immediate as the i32 at
            // offset 4 (the CHECK_SCORE-validated convention).
            "S_IS_S_PLUS_S" => {
                let v = world.var(p2(payload))
                    + world.var(u16::from_le_bytes([payload[4], payload[5]]));
                world.set_var(p1(payload), v);
            }
            "S_IS_S_MINUS_S" => {
                let v = world.var(p2(payload))
                    - world.var(u16::from_le_bytes([payload[4], payload[5]]));
                world.set_var(p1(payload), v);
            }
            "S_IS_S_DIV_I" => {
                let d = i32_at(payload, 4);
                if d == 0 {
                    return false; // executor raises the fault
                }
                let v = world.var(p2(payload)) / d;
                world.set_var(p1(payload), v);
            }
            "S_IS_S_MULT_I" => {
                let v = world.var(p2(payload)) * i32_at(payload, 4);
                world.set_var(p1(payload), v);
            }
            "S_IS_S_DIV_S" => {
                let d = world.var(u16::from_le_bytes([payload[4], payload[5]]));
                if d == 0 {
                    return false;
                }
                let v = world.var(p2(payload)) / d;
                world.set_var(p1(payload), v);
            }
            "S_IS_S_MULT_S" => {
                let v = world.var(p2(payload))
                    * world.var(u16::from_le_bytes([payload[4], payload[5]]));
                world.set_var(p1(payload), v);
            }
            "S_IS_S_MOD_I" => {
                let d = i32_at(payload, 4);
                if d == 0 {
                    return false;
                }
                let v = world.var(p2(payload)) % d;
                world.set_var(p1(payload), v);
            }
            "S_IS_S_MOD_S" => {
                let d = world.var(u16::from_le_bytes([payload[4], payload[5]]));
                if d == 0 {
                    return false;
                }
                let v = world.var(p2(payload)) % d;
                world.set_var(p1(payload), v);
            }
            "INCREMENT" => {
                let v = world.var(p1(payload)) + 1;
                world.set_var(p1(payload), v);
            }
            "DECREMENT" => {
                let v = world.var(p1(payload)) - 1;
                world.set_var(p1(payload), v);
            }
            "ADD_SCORE1" | "ADD_SCORE2" => {
                let amount = i32_at(payload, 4);
                world.score += amount * world.multiplier;
            }
            "ADDSCORE_NO_MULT" => {
                world.score += i32_at(payload, 4);
            }
            "GET_SCORE" => {
                let s = world.score;
                world.set_var(p2(payload), s);
            }
            "ADD_MULTIPLIER" => {
                world.multiplier += p2(payload) as i32;
            }
            "GET_MULT" => {
                let m = world.multiplier;
                world.set_var(p2(payload), m);
            }
            "ADD_LIVES" => {
                world.lives += p2(payload) as i32;
            }
            "GET_NUM_LIVES" => {
                let l = world.lives;
                world.set_var(p2(payload), l);
            }
            "SET_GANG_RESPECT" => {
                world.respect.insert(p1(payload), p2i(payload) as i32);
            }
            "CHANGE_RESPECT" | "CHANGE_GANG_RESP" => {
                let cur = world.respect.get(&p1(payload)).copied().unwrap_or(0);
                world
                    .respect
                    .insert(p1(payload), cur + p2i(payload) as i32);
            }
            "SAVE_RESPECT" => {
                let cur = world.respect.get(&p1(payload)).copied().unwrap_or(0);
                world.saved_vars.insert(p1(payload), cur);
            }
            "RESTORE_RESPECT" => {
                let v = world.saved_vars.get(&p1(payload)).copied().unwrap_or(0);
                world.respect.insert(p1(payload), v);
            }
            "CLEAR_WANTED_LEVEL" => world.wanted_level = 0,
            "ALT_WANTED_LEVEL" | "ALTER_WANTED_LEVEL" => {
                world.wanted_level = p2i(payload) as i32;
            }
            "OPEN_DOOR" => {
                world.doors.entry(p1(payload)).or_default().open = true;
            }
            "CLOSE_DOOR" => {
                world.doors.entry(p1(payload)).or_default().open = false;
            }
            "SET_DOOR_AUTO" => {
                world.doors.entry(p1(payload)).or_default().automatic = true;
            }
            "SET_DOOR_MANUAL" => {
                world.doors.entry(p1(payload)).or_default().automatic = false;
            }
            "SET_DOOR_INFO" => {
                world.doors.entry(p1(payload)).or_default();
                world.ops.insert(prog.summary(cmd));
            }
            "SWITCH_GENERATOR1" | "SWITCH_GENERATOR2" | "SWITCH_GENERATOR3"
            | "SWITCH_GENERATOR4" => {
                // Corpus-constant second word is -1 (on); the
                // state is read as a boolean: nonzero = on.
                world.generators.insert(p1(payload), p2(payload) != 0);
            }
            "ENABLE_CRANE" => {
                world.cranes.insert(p1(payload), true);
            }
            "DISABLE_CRANE" => {
                world.cranes.insert(p1(payload), false);
            }
            "ENABLE_THREAD" => {
                if let Some(t) = world.threads.get_mut(&p1(payload)) {
                    t.enabled = true;
                } else {
                    world.ops.insert(prog.summary(cmd));
                }
            }
            "DISABLE_THREAD" => {
                if let Some(t) = world.threads.get_mut(&p1(payload)) {
                    t.enabled = false;
                } else {
                    world.ops.insert(prog.summary(cmd));
                }
            }
            "DISPLAY_BRIEF" | "DISPLAY_BRIEF_NOW" | "DISPLAY_BRIEF_SOON" => {
                world.briefs.insert(p1(payload));
                world
                    .events
                    .push(format!("DISPLAY_BRIEF {} @{}", p1(payload), cmd.index));
            }
            "DISPLAY_MESSAGE" => {
                world.messages.insert(p1(payload));
            }
            "CLEAR_BRIEFS" => {
                world.briefs.clear();
            }
            "ONSCREEN_COUNTER_DEC" | "ADD_ONSCREEN_COUNTER" => {
                world.display_counters.insert(p1(payload));
            }
            "CLEAR_COUNTER" => {
                world.display_counters.remove(&p1(payload));
            }
            "SET_AMBIENT" => {
                if let Some(fields) = prog.decoded(cmd) {
                    let mut level = 0;
                    let mut time = 0;
                    for (n, v) in fields {
                        match (n.as_str(), v) {
                            ("level", FieldValue::Fixed(x)) => level = x,
                            ("time", FieldValue::U16(x)) => time = x,
                            _ => {}
                        }
                    }
                    world.ambient = Some((level, time));
                }
            }
            "SET_STATION" | "SET_EMPTY_STATION" => {
                let platform = prog.field_u16(cmd, "platform").unwrap_or(0);
                world.stations.insert(platform, prog.summary(cmd));
            }
            "COUNTER_SAVE" => {
                let v = world.var(p1(payload));
                world.saved_vars.insert(p1(payload), v);
            }
            "DO_SAVE_GAME" => {
                // Snapshot every nonzero counter into the save
                // image. Which counters the engine persists is a
                // Phase 3 unknown; the act and the full image are
                // recorded, the membership rule is not claimed.
                for (i, v) in world.vars.clone().iter().enumerate() {
                    if *v != 0 {
                        world.saved_vars.insert(i as u16, *v);
                    }
                }
                world.events.push(format!("DO_SAVE_GAME @{}", cmd.index));
            }
            "DECLARE_MISSION" => {
                world.declared_mission = Some((p1(payload), p2(payload)));
            }
            "GIVE_WEAPON1" => {
                world
                    .attributes
                    .insert((p1(payload), "GIVE_WEAPON1".to_string()), p2(payload) as i32);
            }
            "GIVE_WEAPON2" => {
                world
                    .attributes
                    .insert((p1(payload), "GIVE_WEAPON2".to_string()), p2(payload) as i32);
            }
            "REMOVE_WEAPON" => {
                world
                    .attributes
                    .insert((p1(payload), "GIVE_WEAPON1".to_string()), 0);
                world
                    .attributes
                    .insert((p1(payload), "GIVE_WEAPON2".to_string()), 0);
            }
            "SET_PHONE_DEAD" => {
                // The operand is the phone's variable slot; the
                // phone record hangs off the FUNCTION entry of the
                // thread declared with that slot (its body's
                // leading record, at entry or entry+1).
                let target = p1(payload);
                let entries: Vec<u16> = world
                    .threads
                    .values()
                    .filter(|t| t.varname == target)
                    .map(|t| t.entry)
                    .collect();
                let mut hit = false;
                for e in entries {
                    for cand in [e, e + 1] {
                        if let Some(phone) = world.phones.get_mut(&cand) {
                            phone.dead = true;
                            hit = true;
                        }
                    }
                }
                if !hit {
                    world
                        .attributes
                        .insert((target, "SET_PHONE_DEAD".to_string()), 1);
                }
            }
            _ => return false,
        }
        true
    }
}

// ----------------------------------------------------------------
// Executor
// ----------------------------------------------------------------

/// The matching STOP_EXEC for a START_EXEC at `from`: the next
/// STOP_EXEC in index order with exec-depth counted (nested blocks
/// pair with their own STOP_EXEC).
fn matching_stop_exec(prog: &Program, from: u16) -> Option<u16> {
    let mut depth = 0usize;
    for (idx, cmd) in prog.commands.range(from + 1..) {
        match name_of(cmd.type_code).as_str() {
            "START_EXEC" => depth += 1,
            "STOP_EXEC" => {
                if depth == 0 {
                    return Some(*idx);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

/// Execute one thread in `prog` until it ends, blocks, spawns
/// (the caller requeues it), or launches a mission. Spawns are
/// appended to `spawns`. `budget` is shared across the whole pass.
#[allow(clippy::too_many_arguments)]
fn exec_thread(
    prog: &Program,
    main_prog: &Program,
    world: &mut World,
    th: &mut ThreadState,
    budget: &mut usize,
    report: &mut ThreadReport,
    trace_limit: usize,
    spawns: &mut Vec<ThreadState>,
) -> Outcome {
    loop {
        if *budget == 0 {
            return Outcome::Ended(ThreadEnd::StepCap);
        }
        let Some(cmd) = prog.commands.get(&th.pc) else {
            report.anomaly(format!("pc {} is not a command", th.pc));
            return Outcome::Ended(ThreadEnd::Fault(format!(
                "pc {} is not a command",
                th.pc
            )));
        };
        let cmd = cmd.clone();
        let name = name_of(cmd.type_code);
        *budget -= 1;
        report.steps += 1;
        *report.histogram.entry(name.clone()).or_insert(0) += 1;
        if report.trace.len() < trace_limit {
            report.trace.push(prog.summary(&cmd));
        }
        let payload = prog.payload(&cmd);
        let mut next = cmd.cmd_next;
        let mut claimed = true;

        // --- conditions -------------------------------------------
        let cond_value: Option<bool> = if let Some(v) = eval_condition_free(prog, &cmd, &name, world) {
            Some(v)
        } else if (is_sim_condition(&name) || is_locate(&name)) && Vm::feeds_if_jump(prog, &cmd) {
            *report
                .unevaluated_conditions
                .entry(name.clone())
                .or_insert(0) += 1;
            Some(false)
        } else {
            None
        };
        if let Some(v) = cond_value {
            let or_mode = group_or_mode(prog, &cmd);
            th.combine(v, or_mode);
            if next == u16::MAX {
                return Outcome::Ended(ThreadEnd::Sentinel);
            }
            if next == 0 {
                report.anomaly(format!("cmd_next 0 at {}", cmd.index));
                return Outcome::Ended(ThreadEnd::Fault(format!(
                    "cmd_next 0 at {}",
                    cmd.index
                )));
            }
            th.pc = next;
            continue;
        }
        match name.as_str() {
            "NOT" => {
                th.flag = !th.flag;
            }
            "AND" | "OR" => {
                // Never occur in the corpus (the compiled form
                // carries the combinator in IF_JUMP's
                // or_logical_operator field); if a future script
                // carries them, they are group punctuation only.
            }
            "IF_JUMP" => {
                let cond = th.flag;
                th.group_open = false;
                if !cond {
                    next = if payload.len() >= 4 {
                        u16::from_le_bytes([payload[2], payload[3]])
                    } else {
                        cmd.cmd_next
                    };
                }
            }
            // --- control flow --------------------------------------
            "GOSUB" => {
                let target = p1(payload);
                if prog.commands.contains_key(&target) {
                    th.stack.push(cmd.cmd_next);
                    next = target;
                } else {
                    claimed = false;
                }
            }
            "RETURN" => match th.stack.pop() {
                Some(ret) => next = ret,
                None => return Outcome::Ended(ThreadEnd::ReturnEmpty),
            },
            "GOTO" | "FUNCTION" | "LEVELSTART" | "MISSIONSTART" => {
                if name == "LEVELSTART" {
                    world.events.push("LEVELSTART".to_string());
                }
                if name == "MISSIONSTART" {
                    world.events.push("MISSIONSTART".to_string());
                }
            }
            "LEVELEND" => {
                world.events.push("LEVELEND".to_string());
                return Outcome::Ended(ThreadEnd::LevelEnd);
            }
            "FINISH_LEVEL" => {
                world.events.push("FINISH_LEVEL".to_string());
                return Outcome::Ended(ThreadEnd::FinishedLevel);
            }
            "MISSIONEND" => {
                world.events.push("MISSIONEND".to_string());
                return Outcome::Ended(ThreadEnd::MissionEnd);
            }
            "FINISH_MISSION" => {
                world.events.push("FINISH_MISSION".to_string());
                return Outcome::Ended(ThreadEnd::FinishedMission);
            }
            "START_EXEC" => {
                match matching_stop_exec(prog, cmd.index) {
                    Some(stop) => {
                        world.exec_entries.insert(cmd.cmd_next);
                        spawns.push(ThreadState::new(cmd.cmd_next, false));
                        let stop_cmd = prog.commands[&stop].clone();
                        next = stop_cmd.cmd_next;
                        if next == u16::MAX || next == 0 {
                            return Outcome::Ended(ThreadEnd::StopExec);
                        }
                    }
                    None => {
                        report.anomaly(format!(
                            "START_EXEC at {} has no matching STOP_EXEC",
                            cmd.index
                        ));
                    }
                }
            }
            "STOP_EXEC" => {
                return Outcome::Ended(ThreadEnd::StopExec);
            }
            "DELAY" | "DELAY_HERE" => {
                th.pc = cmd.cmd_next;
                return Outcome::Blocked;
            }
            "LAUNCH_MISSION" => {
                let id = p1(payload);
                let file = main_prog
                    .string_value(id)
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                world.events.push(format!(
                    "LAUNCH_MISSION {id} ({file}) @{}",
                    cmd.index
                ));
                report.missions_launched.push(file.clone());
                th.pc = cmd.cmd_next;
                let key = file
                    .to_lowercase()
                    .replace(".mis", ".scr");
                return Outcome::Launch(key);
            }
            _ => {
                if is_locate(&name) {
                    // Standalone LOCATE: the wait construct. At
                    // rest the area test never holds, so the
                    // thread waits here (retried next pass).
                    return Outcome::Blocked;
                }
                // --- genuine state effects -------------------------
                let div_zero = matches!(
                    name.as_str(),
                    "S_IS_S_DIV_I" | "S_IS_S_MOD_I"
                ) && i32_at(payload, 4) == 0
                    || matches!(name.as_str(), "S_IS_S_DIV_S" | "S_IS_S_MOD_S")
                        && world.var(u16::from_le_bytes([payload[4], payload[5]])) == 0;
                if div_zero {
                    report.anomaly(format!("division by zero at {}", cmd.index));
                    return Outcome::Ended(ThreadEnd::Fault(format!(
                        "division by zero at {}",
                        cmd.index
                    )));
                }
                if state_effect_free(prog, &cmd, &name, world) {
                    // claimed
                } else if is_thread_declare(&name) {
                    register_thread_free(prog, &cmd, world);
                    world.declarations.insert(prog.summary(&cmd));
                } else if is_record(&name) {
                    apply_record_free(main_prog, prog, &cmd, &name, world);
                } else if payloads::payload_schema(cmd.type_code).is_some() {
                    apply_op_free(prog, &cmd, &name, world);
                } else {
                    claimed = false;
                }
            }
        }

        if !claimed {
            *report.unmodelled.entry(name.clone()).or_insert(0) += 1;
        }
        if next == u16::MAX {
            return Outcome::Ended(ThreadEnd::Sentinel);
        }
        if next == 0 {
            report.anomaly(format!("cmd_next 0 at {}", cmd.index));
            return Outcome::Ended(ThreadEnd::Fault(format!(
                "cmd_next 0 at {}",
                cmd.index
            )));
        }
        th.pc = next;
    }
}

fn eval_condition_free(
    prog: &Program,
    cmd: &Command,
    name: &str,
    world: &World,
) -> Option<bool> {
    let payload = prog.payload(cmd);
    if COMPARISONS_I.contains(&name) {
        Some(compare(name, world.var(p1(payload)), p2i(payload) as i32))
    } else if COMPARISONS_S.contains(&name) {
        Some(compare(name, world.var(p1(payload)), world.var(p2(payload))))
    } else if name == "CHECK_SCORE" {
        Some(world.score >= i32_at(payload, 4))
    } else if name == "CHECK_RESPECT_IS" || name == "CHECK_RESPECT_GREATER" {
        let gang = if payload.len() >= 6 {
            u16::from_le_bytes([payload[4], payload[5]])
        } else {
            0
        };
        let cur = world.respect.get(&gang).copied().unwrap_or(0);
        if name == "CHECK_RESPECT_IS" {
            Some(cur == p2i(payload) as i32)
        } else {
            Some(cur > p2i(payload) as i32)
        }
    } else if name == "BRIEF_ONSCREEN" {
        Some(!world.briefs.is_empty())
    } else if name == "CHECK_MULT" {
        Some(world.multiplier >= p2i(payload) as i32)
    } else if name == "CHECK_NUM_LIVES" {
        Some(world.lives >= p2i(payload) as i32)
    } else {
        None
    }
}

fn register_thread_free(prog: &Program, cmd: &Command, world: &mut World) {
    let entry = prog.field_u16(cmd, "funcname").unwrap_or(0);
    let charname = prog.field_u16(cmd, "charname").unwrap_or(0);
    let varname = prog.field_u16(cmd, "varname").unwrap_or(0);
    world.threads.entry(cmd.index).or_insert(ThreadInfo {
        entry,
        charname,
        varname,
        enabled: true,
    });
}

fn apply_record_free(
    main_prog: &Program,
    prog: &Program,
    cmd: &Command,
    name: &str,
    world: &mut World,
) {
    Vm::apply_record_impl(main_prog, prog, cmd, name, world);
}

fn apply_op_free(prog: &Program, cmd: &Command, name: &str, world: &mut World) {
    Vm::apply_op_impl(prog, cmd, name, world);
}

fn state_effect_free(prog: &Program, cmd: &Command, name: &str, world: &mut World) -> bool {
    Vm::state_effect_impl(prog, cmd, name, world)
}

// ----------------------------------------------------------------
// Sweep + scheduler
// ----------------------------------------------------------------

impl Vm {
    /// The declaration pass over one program: sweep the region
    /// before `terminator` ("LEVELSTART" / "MISSIONSTART") in index
    /// order. Declaration effects apply; function bodies are
    /// registered and counted dormant, never executed. A body's
    /// extent runs to the next THREAD_DECLARE*/FUNCTION header —
    /// mid-body RETURNs do not close it (wil.scr #1120).
    fn run_sweep_for(
        &self,
        prog: &Program,
        terminator: &str,
        world: &mut World,
        trace_limit: usize,
    ) -> ThreadReport {
        let mut report = ThreadReport::default();
        let Some(term_idx) = Self::terminator_index(prog, terminator) else {
            report.end = Some(ThreadEnd::Fault(format!(
                "no {terminator} in script"
            )));
            return report;
        };
        report.start = prog.commands.keys().next().copied().unwrap_or(0);
        let indices: Vec<u16> = prog
            .commands
            .keys()
            .copied()
            .filter(|&i| i < term_idx)
            .collect();
        let mut i = 0;
        while i < indices.len() {
            let idx = indices[i];
            let cmd = prog.commands[&idx].clone();
            let name = name_of(cmd.type_code);
            if is_thread_declare(&name) {
                report.steps += 1;
                *report.histogram.entry(name.clone()).or_insert(0) += 1;
                register_thread_free(prog, &cmd, world);
                world.declarations.insert(prog.summary(&cmd));
                i += 1;
                continue;
            }
            if name == "FUNCTION" {
                report.steps += 1;
                report.functions_declared += 1;
                *report.histogram.entry(name.clone()).or_insert(0) += 1;
                // Body extent: to the next header or region end.
                let mut j = i + 1;
                let mut first = true;
                while j < indices.len() {
                    let bcmd = prog.commands[&indices[j]].clone();
                    let bname = name_of(bcmd.type_code);
                    if is_thread_declare(&bname) || bname == "FUNCTION" {
                        break;
                    }
                    report.steps += 1;
                    *report.dormant.entry(bname.clone()).or_insert(0) += 1;
                    if first && (bname == "DO_EASY_PHONE" || bname == "PHONE_TEMPLATE") {
                        // Load-time phone registration (Phase 3:
                        // the host keeps a phone-thread registry).
                        apply_record_free(&self.main, prog, &bcmd, &bname, world);
                    }
                    first = false;
                    j += 1;
                }
                i = j;
                continue;
            }
            // Open region: declarations and load-time effects.
            // Advance first: every path below either processes the
            // record or skips it, and none may revisit this index.
            i += 1;
            report.steps += 1;
            *report.histogram.entry(name.clone()).or_insert(0) += 1;
            if report.trace.len() < trace_limit {
                report.trace.push(prog.summary(&cmd));
            }
            let payload = prog.payload(&cmd);
            if eval_condition_free(prog, &cmd, &name, world).is_some() {
                // A genuine condition in the open region: evaluated
                // for the record; the sweep takes no branch.
                continue;
            }
            if (is_sim_condition(&name) || is_locate(&name)) && Self::feeds_if_jump(prog, &cmd) {
                *report
                    .unevaluated_conditions
                    .entry(name.clone())
                    .or_insert(0) += 1;
                continue;
            }
            if state_effect_free(prog, &cmd, &name, world) {
                continue;
            }
            match name.as_str() {
                "LAUNCH_MISSION" => {
                    world.events.push(format!(
                        "LAUNCH_MISSION {} @{}",
                        p1(payload),
                        cmd.index
                    ));
                }
                "NOT" | "IF_JUMP" | "GOTO" | "GOSUB" | "RETURN" | "AND" | "OR" => {
                    // Control records in the open region: the sweep
                    // has no thread to branch; counted dormant.
                    *report.dormant.entry(name.clone()).or_insert(0) += 1;
                }
                _ => {
                    if is_record(&name) {
                        apply_record_free(&self.main, prog, &cmd, &name, world);
                    } else if payloads::payload_schema(cmd.type_code).is_some() {
                        apply_op_free(prog, &cmd, &name, world);
                    } else {
                        *report.unmodelled.entry(name.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
        let term = prog.commands[&term_idx].clone();
        world.events.push(terminator.to_string());
        report.end = Some(if terminator == "LEVELSTART" {
            ThreadEnd::LevelStart
        } else {
            ThreadEnd::MissionStart
        });
        report.final_pc = Some(term.cmd_next);
        report
    }

    /// Declaration pass over the main script (M1-compatible entry).
    pub fn run_sweep(&mut self, world: &mut World, trace_limit: usize) -> ThreadReport {
        self.run_sweep_for(&self.main.clone_ref(), "LEVELSTART", world, trace_limit)
    }

    /// One pass over a program: the main thread (or its blocked
    /// resume) plus live and newly spawned exec threads, in queue
    /// order. Suspended launches are returned for the caller to
    /// service between passes. Returns the main thread's end, if
    /// it ended this pass.
    #[allow(clippy::too_many_arguments)]
    fn run_pass(
        &self,
        prog: &Program,
        world: &mut World,
        main_saved: &mut Option<ThreadState>,
        exec_live: &mut Vec<ThreadState>,
        start: u16,
        budget: &mut usize,
        report: &mut ThreadReport,
        trace_limit: usize,
    ) -> (Option<ThreadEnd>, Vec<(String, ThreadState)>) {
        let mut queue: VecDeque<ThreadState> = VecDeque::new();
        let main_th = match main_saved.take() {
            Some(t) => t,
            None => ThreadState::new(start, true),
        };
        queue.push_back(main_th);
        for th in std::mem::take(exec_live) {
            queue.push_back(th);
        }
        let mut main_end: Option<ThreadEnd> = None;
        let mut launches: Vec<(String, ThreadState)> = Vec::new();
        while let Some(mut th) = queue.pop_front() {
            report.threads_run += 1;
            let mut spawns: Vec<ThreadState> = Vec::new();
            let outcome = exec_thread(
                prog,
                &self.main,
                world,
                &mut th,
                budget,
                report,
                trace_limit,
                &mut spawns,
            );
            for s in spawns {
                queue.push_back(s);
            }
            match outcome {
                Outcome::Ended(e) => {
                    if th.is_main {
                        report.final_pc = Some(th.pc);
                        main_end = Some(e);
                    }
                }
                Outcome::Blocked => {
                    if th.is_main {
                        *main_saved = Some(th);
                    } else {
                        exec_live.push(th);
                    }
                }
                Outcome::Launch(key) => {
                    launches.push((key, th));
                }
            }
            if *budget == 0 {
                // Save everything still queued and stop the pass.
                for rest in queue.drain(..) {
                    if rest.is_main {
                        *main_saved = Some(rest);
                        if main_end.is_none() {
                            main_end = Some(ThreadEnd::StepCap);
                        }
                    } else {
                        exec_live.push(rest);
                    }
                }
                break;
            }
        }
        (main_end, launches)
    }

    /// One main-thread pass over the district script
    /// (M1-compatible entry). Missions launched by the pass are
    /// serviced after it, before the next pass.
    pub fn run_thread(
        &mut self,
        world: &mut World,
        start: u16,
        max_steps: usize,
        trace_limit: usize,
    ) -> ThreadReport {
        let mut report = ThreadReport {
            start,
            ..Default::default()
        };
        let mut budget = max_steps;
        let prog = self.main.clone_ref();
        // Take the cross-pass thread state out (run_pass borrows
        // the Vm immutably), run the pass, put the state back.
        let mut saved = self.main_saved.take();
        let mut live = std::mem::take(&mut self.exec_live);
        let (end, launches) = self.run_pass(
            &prog,
            world,
            &mut saved,
            &mut live,
            start,
            &mut budget,
            &mut report,
            trace_limit,
        );
        self.main_saved = saved;
        self.exec_live = live;
        report.end = end;
        for (key, th) in launches {
            self.service_launch(world, &key, th, max_steps, trace_limit, &mut report);
        }
        report
    }

    /// Run a launched mission to completion in the same world,
    /// then requeue the launching thread for the next pass.
    fn service_launch(
        &mut self,
        world: &mut World,
        key: &str,
        th: ThreadState,
        max_steps: usize,
        trace_limit: usize,
        report: &mut ThreadReport,
    ) {
        if key.is_empty() || !self.missions.contains_key(key) {
            report.anomaly(format!("LAUNCH_MISSION target {key:?} not loaded"));
            world
                .events
                .push(format!("LAUNCH_MISSION_UNRESOLVED {key}"));
        } else {
            let sub = self.run_mission_inline(world, key, max_steps, trace_limit);
            report.merge(sub);
        }
        // The launching thread resumes next pass.
        if th.is_main {
            self.main_saved = Some(th);
        } else {
            self.exec_live.push(th);
        }
    }

    /// Sweep (once) + passes of a mission program in the current
    /// world, until the mission thread ends or its passes stop
    /// changing state (two identical consecutive hashes).
    fn run_mission_inline(
        &mut self,
        world: &mut World,
        key: &str,
        max_steps: usize,
        trace_limit: usize,
    ) -> ThreadReport {
        let mut total = ThreadReport::default();
        let prog = self.missions.get(key).expect("mission loaded").clone_ref();
        if !self.swept_missions.contains(key) {
            let sweep = self.run_sweep_for(&prog, "MISSIONSTART", world, trace_limit);
            total.merge(sweep);
            self.swept_missions.insert(key.to_string());
        }
        let Some(start) = Self::terminator_index(&prog, "MISSIONSTART")
            .and_then(|i| prog.commands.get(&i).map(|c| c.cmd_next))
        else {
            total.anomalies.push(format!("mission {key}: no MISSIONSTART"));
            return total;
        };
        let mut main_saved: Option<ThreadState> = None;
        let mut exec_live: Vec<ThreadState> = Vec::new();
        let mut prev_hash: Option<String> = None;
        for _ in 0..60 {
            let mut budget = max_steps;
            let mut rep = ThreadReport {
                start,
                ..Default::default()
            };
            let (end, launches) = self.run_pass(
                &prog,
                world,
                &mut main_saved,
                &mut exec_live,
                start,
                &mut budget,
                &mut rep,
                trace_limit,
            );
            rep.end = end.clone();
            total.merge(rep);
            for (k2, th) in launches {
                // Missions never launch in the corpus; if one did,
                // record and drop the thread (no recursion).
                total.anomalies.push(format!(
                    "mission {key}: nested LAUNCH_MISSION {k2} not serviced"
                ));
                let _ = th;
            }
            let hash = crate::sha256::sha256_hex(world.canonical().as_bytes());
            let ended = matches!(
                end,
                Some(ThreadEnd::MissionEnd)
                    | Some(ThreadEnd::FinishedMission)
                    | Some(ThreadEnd::Fault(_))
            );
            if ended || prev_hash.as_deref() == Some(hash.as_str()) {
                break;
            }
            prev_hash = Some(hash);
        }
        total
    }

    /// Standalone verification run of one mission: sweep + passes
    /// in a fresh world (the caller supplies it), returning the
    /// sweep report followed by one report per pass.
    pub fn run_mission_standalone(
        &mut self,
        world: &mut World,
        key: &str,
        max_steps: usize,
        trace_limit: usize,
        max_passes: usize,
    ) -> Vec<ThreadReport> {
        let mut out = Vec::new();
        let Some(prog) = self.missions.get(key).map(|p| p.clone_ref()) else {
            let mut r = ThreadReport::default();
            r.end = Some(ThreadEnd::Fault(format!("mission {key} not loaded")));
            out.push(r);
            return out;
        };
        let sweep = self.run_sweep_for(&prog, "MISSIONSTART", world, trace_limit);
        let start = sweep.final_pc.unwrap_or(0);
        out.push(sweep);
        let mut main_saved: Option<ThreadState> = None;
        let mut exec_live: Vec<ThreadState> = Vec::new();
        let mut prev_hash: Option<String> = None;
        for _ in 0..max_passes {
            let mut budget = max_steps;
            let mut rep = ThreadReport {
                start,
                ..Default::default()
            };
            let (end, launches) = self.run_pass(
                &prog,
                world,
                &mut main_saved,
                &mut exec_live,
                start,
                &mut budget,
                &mut rep,
                trace_limit,
            );
            rep.end = end.clone();
            for (k2, _th) in launches {
                rep.anomalies
                    .push(format!("nested LAUNCH_MISSION {k2} not serviced"));
            }
            let hash = crate::sha256::sha256_hex(world.canonical().as_bytes());
            let ended = matches!(
                end,
                Some(ThreadEnd::MissionEnd)
                    | Some(ThreadEnd::FinishedMission)
                    | Some(ThreadEnd::Fault(_))
            );
            out.push(rep);
            if ended || prev_hash.as_deref() == Some(hash.as_str()) {
                break;
            }
            prev_hash = Some(hash);
        }
        out
    }
}

/// Programs are immutable once loaded; the scheduler clones the
/// (small) program handle so it can hold one while the Vm
/// services launches between passes.
impl Program {
    fn clone_ref(&self) -> Program {
        Program {
            commands: self.commands.clone(),
            block: self.block.clone(),
            strings: self.strings.clone(),
        }
    }
}
