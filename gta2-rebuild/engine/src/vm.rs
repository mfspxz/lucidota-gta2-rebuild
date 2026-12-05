//! The SCR VM host (M1 scope).
//!
//! Thread model, established from the compiled corpus (M1 flow
//! probe of bil.scr, read directly from the operator's copy; see
//! ../PROVENANCE.md):
//!
//! * Every command's `cmd_next` is its compiled successor — the
//!   thread is a linked list over the index space (lesson 4).
//!   GOTO needs no special case: its `cmd_next` *is* the target
//!   (bil.scr #1127 GOTO has cmd_next 1078, the loop head).
//! * A condition command's `cmd_next` is the IF_JUMP that consumes
//!   it (possibly through a NOT). IF_JUMP's own `cmd_next` is the
//!   true edge; its payload field `else_jump_or_endif_index`
//!   (u16 at payload offset 2) is the false edge.
//! * LEVELEND's `cmd_next` is 65535: the thread terminator.
//!
//! Startup model, established by the same probe: the region
//! before LEVELSTART is a declaration database (lesson 5) *plus*
//! dormant function bodies — blocks headed by THREAD_DECLARE*/
//! FUNCTION records and closed by RETURN (bil.scr #757–788:
//! DO_EASY_PHONE / PHONE_TEMPLATE bodies; ste.scr #545–554: a
//! phone function containing conditions, SET_COUNTER_INT and
//! LAUNCH_MISSION). Those bodies are definitions, not a thread:
//! the declaration pass therefore *sweeps* the region in index
//! order, applying declaration effects, registering function
//! headers, and counting body contents as dormant — it does not
//! thread-execute them. The engine's own load-time mechanics
//! beyond this are Phase 3 evidence, still outstanding; the
//! sweep is the M1 model and its boundary is stated in the
//! receipt.
//!
//! M1 genuine semantics (each cites its evidence in
//! PROVENANCE.md): declaration spawns (via the format layer's
//! proven payload schemas), the counter/variable family
//! (SET_COUNTER_INT/VAR, S_PLUS/S_MINUS _I/_S), the integer
//! comparison family (S_EQUAL/S_LEQUAL/S_LESS/S_GEQUAL/S_GREATER
//! _I/_S), CHECK_SCORE against the world score, ADD_SCORE*, NOT,
//! IF_JUMP, GOSUB/RETURN, LEVELSTART/LEVELEND/FINISH_LEVEL/
//! LAUNCH_MISSION as lifecycle events.
//!
//! Everything else executes as a *counted* no-op: the receipt
//! names every type code the VM walked without semantics, and
//! every condition it could not evaluate genuinely (world-state
//! conditions like LOCATE_* are evaluated false and counted —
//! never silently treated as modelled). Multi-condition groups
//! feeding one IF_JUMP are combined with AND and the group is
//! recorded as an anomaly; OR-group adjudication is M2 work.

use std::collections::BTreeMap;

use gta2::disasm::{self, FieldValue};
use gta2::opcodes;
use gta2::payloads;
use gta2::scr::{Command, MainScr};

use crate::world::{Spawn, World};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreadEnd {
    /// The pass reached LEVELSTART (its index is in final_pc's
    /// predecessor; final_pc holds LEVELSTART's cmd_next, the
    /// main thread's entry).
    LevelStart,
    LevelEnd,
    FinishedLevel,
    StepCap,
    ReturnEmpty,
    /// cmd_next was the 65535 terminator outside LEVELEND.
    Sentinel,
    Fault(String),
}

impl ThreadEnd {
    pub fn label(&self) -> String {
        match self {
            ThreadEnd::LevelStart => "levelstart".to_string(),
            ThreadEnd::LevelEnd => "levelend".to_string(),
            ThreadEnd::FinishedLevel => "finished_level".to_string(),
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
    /// For a thread: the next command that would have run (or the
    /// terminator's successor). For the sweep: LEVELSTART's
    /// cmd_next.
    pub final_pc: Option<u16>,
    /// Every executed command, by name.
    pub histogram: BTreeMap<String, usize>,
    /// Executed commands with no M1 semantics, by name.
    pub unmodelled: BTreeMap<String, usize>,
    /// Commands inside dormant function bodies (sweep only), by
    /// name — definitions the pass registered but did not run.
    pub dormant: BTreeMap<String, usize>,
    /// Function headers registered by the sweep.
    pub functions_declared: usize,
    /// Conditions the VM could not evaluate genuinely, by name.
    pub unevaluated_conditions: BTreeMap<String, usize>,
    pub anomalies: Vec<String>,
    /// Disassembly of the first executed commands.
    pub trace: Vec<String>,
}

pub struct Vm<'a> {
    commands: BTreeMap<u16, &'a Command>,
    block: &'a [u8],
    call_stack: Vec<u16>,
    pending: Option<bool>,
}

fn name_of(code: u16) -> String {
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

/// Second u16 operand (payload offset 2): the immediate of the _I
/// family (read as i16) and the variable index of the _S family.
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
        i32::from_le_bytes([payload[off], payload[off + 1], payload[off + 2], payload[off + 3]])
    } else {
        0
    }
}

const COMPARISONS_I: &[&str] = &["S_EQUAL_I", "S_LEQUAL_I", "S_LESS_I", "S_GEQUAL_I", "S_GREATER_I"];
const COMPARISONS_S: &[&str] = &["S_EQUAL_S", "S_LEQUAL_S", "S_LESS_S", "S_GEQUAL_S", "S_GREATER_S"];

fn compare(name: &str, lhs: i32, rhs: i32) -> bool {
    match name.strip_suffix("_I").or_else(|| name.strip_suffix("_S")).unwrap_or(name) {
        "S_EQUAL" => lhs == rhs,
        "S_LEQUAL" => lhs <= rhs,
        "S_LESS" => lhs < rhs,
        "S_GEQUAL" => lhs >= rhs,
        "S_GREATER" => lhs > rhs,
        _ => false,
    }
}

fn is_function_header(name: &str) -> bool {
    name == "FUNCTION" || name.starts_with("THREAD_DECLARE")
}

impl<'a> Vm<'a> {
    pub fn new(main: &'a MainScr, block: &'a [u8]) -> Vm<'a> {
        Vm {
            commands: main.commands.iter().map(|c| (c.index, c)).collect(),
            block,
            call_stack: Vec::new(),
            pending: None,
        }
    }

    pub fn command(&self, idx: u16) -> Option<&'a Command> {
        self.commands.get(&idx).copied()
    }

    /// Index of the LEVELSTART command, if the script has one.
    pub fn levelstart_index(&self) -> Option<u16> {
        self.commands
            .values()
            .find(|c| c.type_code == 59)
            .map(|c| c.index)
    }

    fn payload(&self, cmd: &Command) -> &'a [u8] {
        let start = cmd.offset + 8;
        let end = cmd.offset + cmd.len;
        if start > end || end > self.block.len() {
            return &[];
        }
        &self.block[start..end]
    }

    fn type_of(&self, idx: u16) -> Option<u16> {
        self.commands.get(&idx).map(|c| c.type_code)
    }

    /// Is `cmd` a condition feeding an IF_JUMP? Structural test
    /// from the compiled thread shape: its successor is an
    /// IF_JUMP, or a NOT whose successor is an IF_JUMP.
    fn feeds_if_jump(&self, cmd: &Command) -> bool {
        const IF_JUMP: u16 = 98;
        const NOT: u16 = 71;
        match self.type_of(cmd.cmd_next) {
            Some(IF_JUMP) => true,
            Some(NOT) => self
                .command(cmd.cmd_next)
                .map(|n| self.type_of(n.cmd_next) == Some(IF_JUMP))
                .unwrap_or(false),
            _ => false,
        }
    }

    /// Declaration records place entities (lesson 5). A command
    /// is a spawn when its name marks it as a declaration/creation
    /// and its proven payload schema carries pos.x/pos.y/pos.z.
    fn try_spawn(&self, cmd: &Command, name: &str, world: &mut World) {
        if !(name == "PLAYER_PED" || name.contains("_DEC") || name.starts_with("CREATE_")) {
            return;
        }
        let Some(schema) = payloads::payload_schema(cmd.type_code) else {
            return;
        };
        let Ok(values) = disasm::decode_payload(schema, self.payload(cmd)) else {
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

    /// The state-effect families shared by the sweep and the
    /// thread: variable writes, arithmetic, score. Returns true
    /// when the command was one of them.
    fn state_effect(&self, cmd: &Command, name: &str, world: &mut World) -> bool {
        let payload = self.payload(cmd);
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
            "S_PLUS_S" => {
                let v = world.var(p1(payload)) + world.var(p2(payload));
                world.set_var(p1(payload), v);
            }
            "S_MINUS_S" => {
                let v = world.var(p1(payload)) - world.var(p2(payload));
                world.set_var(p1(payload), v);
            }
            _ if name.starts_with("ADD_SCORE") => {
                world.score += i32_at(payload, 4);
            }
            _ => return false,
        }
        true
    }

    /// Evaluate a genuine condition family. Returns Some(result)
    /// for the families M1 can evaluate from world state.
    fn eval_condition(&self, cmd: &Command, name: &str, world: &World) -> Option<bool> {
        let payload = self.payload(cmd);
        if COMPARISONS_I.contains(&name) {
            Some(compare(name, world.var(p1(payload)), p2i(payload) as i32))
        } else if COMPARISONS_S.contains(&name) {
            Some(compare(name, world.var(p1(payload)), world.var(p2(payload))))
        } else if name == "CHECK_SCORE" {
            Some(world.score >= i32_at(payload, 4))
        } else {
            None
        }
    }

    fn anomaly(report: &mut ThreadReport, msg: String) {
        if report.anomalies.len() < 16 {
            report.anomalies.push(msg);
        }
    }

    fn set_condition(&mut self, report: &mut ThreadReport, at: u16, value: bool) {
        if let Some(prev) = self.pending {
            // A second condition before any IF_JUMP consumed the
            // first: a condition group. M1 combines with AND and
            // records it; OR-group adjudication is M2.
            Self::anomaly(
                report,
                format!("condition group at {at}: combined with AND (M1 rule)"),
            );
            self.pending = Some(prev && value);
        } else {
            self.pending = Some(value);
        }
    }

    fn trace(&self, report: &mut ThreadReport, cmd: &Command, name: &str, limit: usize) {
        if report.trace.len() < limit {
            let text = disasm::disassemble_command(self.block, cmd)
                .unwrap_or_else(|_| format!("#{} {}", cmd.index, name));
            report.trace.push(text);
        }
    }

    /// The declaration pass: sweep the region before LEVELSTART
    /// in index order. Declaration effects apply; function bodies
    /// (THREAD_DECLARE*/FUNCTION … RETURN) are registered and
    /// counted dormant, never executed. Ends at LEVELSTART with
    /// final_pc = LEVELSTART's cmd_next.
    pub fn run_sweep(&mut self, world: &mut World, trace_limit: usize) -> ThreadReport {
        let mut report = ThreadReport::default();
        let Some(ls_idx) = self.levelstart_index() else {
            report.end = Some(ThreadEnd::Fault("no LEVELSTART in script".into()));
            return report;
        };
        report.start = self.commands.keys().next().copied().unwrap_or(0);
        let mut in_function = false;
        // BTreeMap iteration is index order — the database order.
        let indices: Vec<u16> = self
            .commands
            .keys()
            .copied()
            .filter(|&i| i < ls_idx)
            .collect();
        for idx in indices {
            let cmd = self.command(idx).expect("index from map").clone();
            let name = name_of(cmd.type_code);
            report.steps += 1;
            if in_function {
                *report.dormant.entry(name.clone()).or_insert(0) += 1;
                if name == "RETURN" {
                    in_function = false;
                }
                continue;
            }
            if is_function_header(&name) {
                report.functions_declared += 1;
                *report.histogram.entry(name.clone()).or_insert(0) += 1;
                in_function = true;
                continue;
            }
            *report.histogram.entry(name.clone()).or_insert(0) += 1;
            self.trace(&mut report, &cmd, &name, trace_limit);
            self.try_spawn(&cmd, &name, world);
            if self.state_effect(&cmd, &name, world) {
                continue;
            }
            if let Some(v) = self.eval_condition(&cmd, &name, world) {
                // A genuine condition in the open region: evaluated
                // and recorded; the sweep takes no branch (there
                // is no thread here to branch).
                self.set_condition(&mut report, cmd.index, v);
                continue;
            }
            match name.as_str() {
                "LAUNCH_MISSION" => {
                    world
                        .events
                        .push(format!(
                            "LAUNCH_MISSION {} @{}",
                            p1(self.payload(&cmd)),
                            cmd.index
                        ));
                }
                "NOT" | "IF_JUMP" | "GOTO" | "GOSUB" | "RETURN" => {
                    // Control records outside a function body:
                    // counted dormant — the sweep has no thread.
                    *report.dormant.entry(name.clone()).or_insert(0) += 1;
                }
                _ => {
                    if self.feeds_if_jump(&cmd) {
                        *report
                            .unevaluated_conditions
                            .entry(name.clone())
                            .or_insert(0) += 1;
                        self.set_condition(&mut report, cmd.index, false);
                    } else {
                        *report.unmodelled.entry(name.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
        self.pending = None;
        let ls = self.command(ls_idx).expect("levelstart from map").clone();
        world.events.push("LEVELSTART".to_string());
        report.end = Some(ThreadEnd::LevelStart);
        report.final_pc = Some(ls.cmd_next);
        report
    }

    /// Run the main thread from `start`, following cmd_next with
    /// IF_JUMP branching, until a lifecycle end or the step cap.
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
        let mut pc = start;
        loop {
            if report.steps >= max_steps {
                report.end = Some(ThreadEnd::StepCap);
                report.final_pc = Some(pc);
                break;
            }
            let Some(cmd) = self.command(pc) else {
                report.end = Some(ThreadEnd::Fault(format!("pc {pc} is not a command")));
                report.final_pc = Some(pc);
                break;
            };
            let cmd = cmd.clone();
            let name = name_of(cmd.type_code);
            *report.histogram.entry(name.clone()).or_insert(0) += 1;
            self.trace(&mut report, &cmd, &name, trace_limit);
            report.steps += 1;

            self.try_spawn(&cmd, &name, world);
            let payload = self.payload(&cmd);
            let mut next = cmd.cmd_next;
            let mut end: Option<ThreadEnd> = None;
            let mut modelled = true;

            if let Some(v) = self.eval_condition(&cmd, &name, world) {
                self.set_condition(&mut report, cmd.index, v);
            } else if name == "NOT" {
                match self.pending {
                    Some(v) => self.pending = Some(!v),
                    None => Self::anomaly(
                        &mut report,
                        format!("NOT at {} with no pending condition", cmd.index),
                    ),
                }
            } else if name == "IF_JUMP" {
                let cond = self.pending.take().unwrap_or_else(|| {
                    Self::anomaly(
                        &mut report,
                        format!("IF_JUMP at {} with no pending condition", cmd.index),
                    );
                    false
                });
                if !cond {
                    // False edge: payload u16 at offset 2
                    // (else_jump_or_endif_index, SCR_IF_JUMP layout).
                    next = if payload.len() >= 4 {
                        u16::from_le_bytes([payload[2], payload[3]])
                    } else {
                        cmd.cmd_next
                    };
                }
            } else if self.state_effect(&cmd, &name, world) {
                // Variable/score effect applied.
            } else {
                // Structural conditions the M1 world cannot
                // evaluate genuinely (LOCATE_*, IS_* over
                // unsimulated state): evaluated false, counted,
                // never hidden.
                let structural = self.feeds_if_jump(&cmd);
                if structural {
                    *report
                        .unevaluated_conditions
                        .entry(name.clone())
                        .or_insert(0) += 1;
                    self.set_condition(&mut report, cmd.index, false);
                }
                match name.as_str() {
                    "LEVELSTART" => {
                        world.events.push("LEVELSTART".to_string());
                    }
                    "LEVELEND" => {
                        world.events.push("LEVELEND".to_string());
                        end = Some(ThreadEnd::LevelEnd);
                    }
                    "FINISH_LEVEL" => {
                        world.events.push("FINISH_LEVEL".to_string());
                        end = Some(ThreadEnd::FinishedLevel);
                    }
                    "LAUNCH_MISSION" => {
                        world.events.push(format!(
                            "LAUNCH_MISSION {} @{}",
                            p1(payload),
                            cmd.index
                        ));
                    }
                    "GOSUB" => {
                        let target = p1(payload);
                        if self.commands.contains_key(&target) {
                            self.call_stack.push(cmd.cmd_next);
                            next = target;
                        } else {
                            modelled = false;
                        }
                    }
                    "RETURN" => match self.call_stack.pop() {
                        Some(ret) => next = ret,
                        None => end = Some(ThreadEnd::ReturnEmpty),
                    },
                    _ => {
                        if !structural {
                            modelled = false;
                        }
                    }
                }
            }

            if !modelled {
                *report.unmodelled.entry(name.clone()).or_insert(0) += 1;
            }
            if let Some(e) = end {
                report.end = Some(e);
                report.final_pc = Some(next);
                break;
            }
            if next == 65535 {
                report.end = Some(ThreadEnd::Sentinel);
                report.final_pc = Some(pc);
                break;
            }
            if next == 0 {
                report.end = Some(ThreadEnd::Fault(format!(
                    "cmd_next 0 at {}",
                    cmd.index
                )));
                report.final_pc = Some(pc);
                break;
            }
            pc = next;
        }
        report
    }
}
