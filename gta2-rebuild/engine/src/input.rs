//! Input: the player's controls as recorded, replayable state
//! (M6, CHARTER S9-adjacent front-end scope).
//!
//! Evidence base (all from the operator's own copy + Phase 3):
//!
//! - The host reads input through DirectInput into per-player
//!   *input bits*: `InputDevices::AddKeyToInputBits`,
//!   `InputDevices::read_input_device` (0x430 bytes — the largest
//!   input function), `InputDevices::flush_keyboard_and_gamepad`,
//!   `Game::UpdateAllPlayersControls` (gta2_re function data,
//!   study-only source per charter). Keyboard AND gamepad are
//!   first-class: `InputDevices::game_pads_init`,
//!   `InputDevices::set_game_pad_device_properties`,
//!   `InputDevices::game_pad_read`; gta2.exe imports exactly one
//!   DINPUT8 function (Phase 1 import census).
//! - The host *records* input for replay: `InputRecorder`
//!   (`set_input` / `clear_input` / `should_record_input` /
//!   `save_replay_record` / `SaveReplay`), and the shipped
//!   attract-mode `.rep` files are its output: a header binding
//!   version ("v9.6"), date, player name and the level's
//!   GMP/STY/SCR files, then the recorded stream. A replay is a
//!   level composition + a tick-indexed input stream — the shape
//!   this module's `Trace` adopts.
//! - The control *actions* are named by two independent
//!   artifacts: gta2 manager.exe's control configuration
//!   (registry key `SOFTWARE\DMA Design Ltd\GTA2\Control`,
//!   class `CControlCfg`, blocks `contdef` / `contcur` /
//!   `keydef`) lists, in order: forward, back, left, right,
//!   attack, enter, jump, prev, next, special, spec2. The
//!   frontend text table (data/bob_e.gxt) carries the same
//!   action keys. Key *names* are the manager's `k*` vocabulary
//!   (kup, kdown, kleft, kright, kreturn, klctrl, kspace, ...)
//!   and pad names `jup/jdown/jleft/jright/jbtn*`; the per-locale
//!   key-label tables ship as data/Keyboard/{ENG,FRE,GER,ITA,
//!   POR,SPA}_KB.cfg (key names in DirectInput order, one per
//!   line, `~PADDING` for unassigned positions).
//! - The factory default key->action pairs are NOT in the
//!   evidence: they live in the manager's compiled `contdef`
//!   table (deciding evidence: that table, or a first-run
//!   registry capture). The bindings below are therefore the
//!   rebuild's STATED defaults — remappable, like the original's
//!   — not recovered factory values.
//!
//! What the scripts can read (the input-owned sim-conditions,
//! vm.rs eval): IS_CHAR_HORN reads `Entity::horn`; the firing
//! conditions read `Entity::firing`; the punch conditions read
//! `World::punches`. At M3 all three were honestly unpopulated.
//! This module populates them from the trace, and nothing else
//! writes them during a driven session.
//!
//! Application model (STATED, per the M5 precedent of labelling
//! the curve where the mechanism is proven): the locomotion
//! *path* (input bits -> player displacement -> position-reading
//! conditions) is what M6 proves. The gait is a stated model:
//! on foot the four movement actions displace the player in
//! world-cardinal directions at [`STEP`] raw units per tick and
//! set `rot` to the DMA angle of travel (0=S, 90=E, 180=N,
//! 270=W — scripting manual SS2.3 via M4); car locomotion is
//! S6's open physics and is not modelled (the same bits are the
//! car's control state in the original — `Car::HandleUserInput`
//! — but no car moves here). Interaction rules are stated:
//! ENTER's press edge enters the nearest car within
//! [`INTERACT_RADIUS`] (or exits the current car); ATTACK held
//! is the firing state; ATTACK's press edge on foot punches the
//! nearest other char within [`INTERACT_RADIUS`]; SPECIAL held
//! while in a car is the horn (INFERENCE: the host splits
//! `Car::HandleSpecialInput` from `Car::HandleUserInput`, and
//! the manager carries a `do_show_horn` option; the deciding
//! evidence is the game manual's controls page or that
//! function's code). JUMP / PREV / NEXT / SPEC2 are carried in
//! the action state and the log with no world effect modelled
//! (their effects are host behaviour outside the evidence).
//!
//! Input state is session state, not simulation state: it lives
//! here, never in `World::canonical()`. Its *effects* enter the
//! world only through the world's own simulation API
//! (`move_entity`, `enter_car`, `exit_car`, `punch`, and the
//! horn/firing fields the conditions read) — the same API the
//! M3 adversarial scenarios used.

use crate::world::World;

/// One player's held controls for one tick, as a bitfield —
/// the host's own model (AddKeyToInputBits). Bit positions are
/// this module's format assignment; the action *order* follows
/// the manager's contdef list.
pub type Bits = u16;

pub const FORWARD: Bits = 1 << 0;
pub const BACK: Bits = 1 << 1;
pub const LEFT: Bits = 1 << 2;
pub const RIGHT: Bits = 1 << 3;
pub const ATTACK: Bits = 1 << 4;
pub const ENTER: Bits = 1 << 5;
pub const JUMP: Bits = 1 << 6;
pub const PREV: Bits = 1 << 7;
pub const NEXT: Bits = 1 << 8;
pub const SPECIAL: Bits = 1 << 9;
pub const SPEC2: Bits = 1 << 10;

/// The eleven actions, in the manager's contdef order, with the
/// manager's own names.
pub const ACTIONS: [(&str, Bits); 11] = [
    ("forward", FORWARD),
    ("back", BACK),
    ("left", LEFT),
    ("right", RIGHT),
    ("attack", ATTACK),
    ("enter", ENTER),
    ("jump", JUMP),
    ("prev", PREV),
    ("next", NEXT),
    ("special", SPECIAL),
    ("spec2", SPEC2),
];

pub fn action_bit(name: &str) -> Option<Bits> {
    ACTIONS.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

pub fn bits_names(bits: Bits) -> Vec<&'static str> {
    ACTIONS
        .iter()
        .filter(|(_, b)| bits & b != 0)
        .map(|(n, _)| *n)
        .collect()
}

/// On-foot locomotion rate: SCR_f raw units per tick per held
/// movement action (1/16 block per tick). STATED model
/// parameter — see the module docs.
pub const STEP: i32 = 1024;

/// Interaction radius for ENTER / punch, SCR_f raw units
/// (1.5 blocks). STATED model parameter.
pub const INTERACT_RADIUS: i64 = 24_576;

/// A deterministic, tick-indexed input trace: the recorded
/// stream of one player's controls over a session. Text format
/// (round-trips byte-for-byte through `serialize`/`parse`):
///
/// ```text
/// gta2-input-trace 1
/// composition mike2m
/// @0 -
/// @12 forward
/// @30 forward attack
/// @44 -
/// ```
///
/// Each `@tick` line sets the complete held-action state from
/// that tick until the next line; `-` is the empty state. The
/// header binds the level composition the stream was recorded
/// against — the .rep header's own discipline (it binds the
/// GMP/STY/SCR triple; a composition name binds the same thing
/// one level up, Lesson 10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    pub composition: String,
    /// (tick, bits) change points, strictly increasing ticks.
    pub points: Vec<(u64, Bits)>,
}

impl Trace {
    pub fn new(composition: &str) -> Trace {
        Trace {
            composition: composition.to_string(),
            points: Vec::new(),
        }
    }

    /// Append a change point (ticks must increase).
    pub fn set(&mut self, tick: u64, bits: Bits) {
        if let Some(last) = self.points.last_mut() {
            if last.0 == tick {
                last.1 = bits;
                return;
            }
        }
        // Change points only: a set that repeats the held
        // state adds no information and is not recorded.
        if self.bits_at(tick) == bits {
            return;
        }
        self.points.push((tick, bits));
    }

    /// The held state in effect at `tick` (empty before the
    /// first change point).
    pub fn bits_at(&self, tick: u64) -> Bits {
        let mut bits = 0;
        for (t, b) in &self.points {
            if *t > tick {
                break;
            }
            bits = *b;
        }
        bits
    }

    pub fn serialize(&self) -> String {
        let mut s = String::new();
        s.push_str("gta2-input-trace 1\n");
        s.push_str(&format!("composition {}\n", self.composition));
        for (t, b) in &self.points {
            let names = bits_names(*b);
            if names.is_empty() {
                s.push_str(&format!("@{t} -\n"));
            } else {
                s.push_str(&format!("@{t} {}\n", names.join(" ")));
            }
        }
        s
    }

    pub fn parse(text: &str) -> Result<Trace, String> {
        let mut lines = text.lines();
        match lines.next() {
            Some("gta2-input-trace 1") => {}
            other => return Err(format!("bad trace header: {other:?}")),
        }
        let mut composition = String::new();
        let mut points: Vec<(u64, Bits)> = Vec::new();
        for line in lines {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("composition ") {
                composition = rest.trim().to_string();
                continue;
            }
            let Some(rest) = line.strip_prefix('@') else {
                return Err(format!("bad trace line: {line:?}"));
            };
            let mut parts = rest.split_whitespace();
            let tick: u64 = parts
                .next()
                .and_then(|p| p.parse().ok())
                .ok_or_else(|| format!("bad tick in line: {line:?}"))?;
            let mut bits: Bits = 0;
            for name in parts {
                if name == "-" {
                    continue;
                }
                bits |= action_bit(name)
                    .ok_or_else(|| format!("unknown action {name:?} in line: {line:?}"))?;
            }
            if let Some(last) = points.last() {
                if tick <= last.0 {
                    return Err(format!("trace ticks not increasing at {tick}"));
                }
            }
            points.push((tick, bits));
        }
        Ok(Trace {
            composition,
            points,
        })
    }
}

/// Key -> action bindings. Two tables over one action set:
/// keyboard (manager `k*` names) and gamepad (`j*` names). The
/// gamepad's existence and direction names are proven (host
/// game_pad functions; manager/bob_e vocabulary); the pad
/// button numbering is the rebuild's stated assignment (the
/// manager's vocabulary carries a generic `jbtn` stem — the
/// per-button defaults are not in the evidence).
pub struct Bindings {
    pub keyboard: Vec<(&'static str, Bits)>,
    pub gamepad: Vec<(&'static str, Bits)>,
}

/// The rebuild's STATED default bindings (see module docs: the
/// factory pairs are UNKNOWN, deciding evidence named there).
/// Keyboard names are the manager's own `k*` vocabulary.
pub fn default_bindings() -> Bindings {
    Bindings {
        keyboard: vec![
            ("kup", FORWARD),
            ("kdown", BACK),
            ("kleft", LEFT),
            ("kright", RIGHT),
            ("klctrl", ATTACK),
            ("kreturn", ENTER),
            ("kspace", JUMP),
            ("knp-", PREV),
            ("knp+", NEXT),
            ("klshift", SPECIAL),
            ("kralt", SPEC2),
        ],
        gamepad: vec![
            ("jup", FORWARD),
            ("jdown", BACK),
            ("jleft", LEFT),
            ("jright", RIGHT),
            ("jbtn1", ATTACK),
            ("jbtn2", ENTER),
            ("jbtn3", JUMP),
            ("jbtn4", SPECIAL),
        ],
    }
}

impl Bindings {
    /// Translate a device key name to its action bit, if bound.
    pub fn lookup(&self, device_key: &str) -> Option<Bits> {
        self.keyboard
            .iter()
            .chain(self.gamepad.iter())
            .find(|(k, _)| *k == device_key)
            .map(|(_, b)| *b)
    }

    /// The device key bound to an action (first binding wins).
    pub fn key_for(&self, action: Bits, gamepad: bool) -> Option<&'static str> {
        let table = if gamepad { &self.gamepad } else { &self.keyboard };
        table.iter().find(|(_, b)| *b == action).map(|(k, _)| *k)
    }
}

/// Apply one tick of player input to the world, through the
/// world's simulation API. `prev` is last tick's bits (press
/// edges are `bits & !prev`). Returns the effect log lines for
/// this tick (the caller stamps them with the tick). Only the
/// player (slot 1) is driven — the corpus's own convention.
pub fn apply_tick(world: &mut World, bits: Bits, prev: Bits) -> Vec<String> {
    let mut log = Vec::new();
    let pressed = bits & !prev;
    let Some(player) = world.entity(1).cloned() else {
        return log;
    };
    let in_car = player.in_car.is_some();

    // Held-state conditions: firing and horn are levels, not
    // events — the conditions read them while held.
    let firing = bits & ATTACK != 0;
    if firing != player.firing {
        if let Some(e) = world.entities.get_mut(&1) {
            e.firing = firing;
        }
        log.push(format!("firing={firing}"));
    }
    let horn = in_car && bits & SPECIAL != 0;
    if horn != player.horn {
        if let Some(e) = world.entities.get_mut(&1) {
            e.horn = horn;
        }
        log.push(format!("horn={horn}"));
    }

    // ENTER edge: exit the current car, or enter the nearest
    // car within the interaction radius.
    if pressed & ENTER != 0 {
        if in_car {
            world.exit_car(1);
            log.push("exit_car".to_string());
        } else if let Some(car) = nearest(world, 1, crate::world::EntKind::Car) {
            world.enter_car(1, car);
            log.push(format!("enter_car {car}"));
        }
    }

    // ATTACK edge on foot: punch the nearest other char in
    // radius (the punch record the punch conditions read).
    if pressed & ATTACK != 0 && !in_car {
        if let Some(victim) = nearest(world, 1, crate::world::EntKind::Char) {
            world.punch(victim, 1);
            log.push(format!("punch {victim}"));
        }
    }

    // Locomotion (on foot only; car motion is S6). Cardinal,
    // screen-relative; rot follows the direction of travel.
    if !in_car && bits & (FORWARD | BACK | LEFT | RIGHT) != 0 {
        let (mut dx, mut dy) = (0i32, 0i32);
        if bits & FORWARD != 0 {
            dy -= STEP;
        }
        if bits & BACK != 0 {
            dy += STEP;
        }
        if bits & LEFT != 0 {
            dx -= STEP;
        }
        if bits & RIGHT != 0 {
            dx += STEP;
        }
        let (nx, ny) = (player.x + dx, player.y + dy);
        // DMA angles: 0=S(+y), 90=E(+x), 180=N(-y), 270=W(-x).
        let rot: u16 = match (dx.signum(), dy.signum()) {
            (0, -1) => 180,
            (1, -1) => 135,
            (1, 0) => 90,
            (1, 1) => 45,
            (0, 1) => 0,
            (-1, 1) => 315,
            (-1, 0) => 270,
            (-1, -1) => 225,
            _ => player.rot,
        };
        world.move_entity(1, nx, ny, player.z);
        if let Some(e) = world.entities.get_mut(&1) {
            e.rot = rot;
        }
        log.push(format!("move -> ({nx}, {ny}) rot={rot}"));
    }
    log
}

/// Nearest entity of `kind` to `from`'s entity, within
/// INTERACT_RADIUS (Euclidean over raw coordinates), excluding
/// `from` itself. Deterministic: slot order breaks ties.
fn nearest(world: &World, from: u16, kind: crate::world::EntKind) -> Option<u16> {
    let me = world.entity(from)?;
    let mut best: Option<(u16, i64)> = None;
    for (slot, e) in &world.entities {
        if *slot == from || e.kind != kind {
            continue;
        }
        let dx = (e.x - me.x) as i64;
        let dy = (e.y - me.y) as i64;
        let d2 = dx * dx + dy * dy;
        if d2 <= INTERACT_RADIUS * INTERACT_RADIUS {
            if best.map(|(_, bd)| d2 < bd).unwrap_or(true) {
                best = Some((*slot, d2));
            }
        }
    }
    best.map(|(s, _)| s)
}
