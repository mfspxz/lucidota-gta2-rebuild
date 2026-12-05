# M6 RECEIPT — Input & front-end (CHARTER M6; S9-adjacent)

Milestone M6 of the GTA2 1-for-1 clean-room rebuild
(programme DEC-2026-D6, investigation INV-2026-002).
Verifier: `engine/src/bin/m6_verify.rs` — **21/21 checks
PASS**; full output at `receipts/m6/m6_verify-output.txt`,
artifacts in `receipts/m6/` (compositions.txt,
input-census.txt, lifecycle.txt, traces/). Two consecutive
full verifier runs produced **byte-identical output**
(including the V3 state hash), so the suite is deterministic
as delivered, not merely on the scenario it names.

Code: `engine/src/input.rs` (trace format, binding tables,
per-tick application), `engine/src/frontend.rs` (MMP/district/
bonus compositions, the menu state machine, level sessions).
No changes to `vm.rs` / `world.rs` semantics were needed:
input writes only through the M3 world API, and input/session
state lives outside `World::canonical()` under the M4/M5
precedent (tick, camera, sounds) — proven inert by the total
M1–M5 regression in §5.

## 1. The original's input surface, recovered from evidence

- **Host census (Phase 3, study-only function data).** The
  input subsystem is 60 functions / 11,262 B, incl.
  `InputDevices::AddKeyToInputBits`, `read_input_device`
  (0x430 B), `flush_keyboard_and_gamepad`, `game_pads_init`,
  `set_game_pad_device_properties`, `game_pad_read`,
  `get_registry_controls`, `Game::UpdateAllPlayersControls`,
  `Car::HandleUserInput`, and `Car::HandleSpecialInput` —
  a *separate* function from `HandleUserInput`.
  `Frontend::read_menu_input / UpdatePageFromUserInput /
  KeyBoard_GetKeyStates` serve the front-end. An
  `InputRecorder` class (`set_input / clear_input /
  should_record_input / save_replay_record / SaveReplay`)
  exists in the host. gta2.exe imports exactly one
  DirectInput function (DINPUT8).
- **The original's replay shape.** The four `.rep` attract
  files in `data/attract/` open with a `"v9.6"` header, a
  build date string, a player name, then fixed-width paths
  to one composition triple (`data\wil.gmp / wil.sty /
  wil.scr`) — the original's recorded run is *composition +
  recorded input stream*. The M6 trace format adopts that
  shape (§2).
- **Action vocabulary — PROVEN.** The gta2 manager.exe
  carries the registry key `SOFTWARE\DMA Design Ltd\GTA2\
  Control`, class `CControlCfg`, blocks `contdef / contcur /
  keydef / keyclas / condata`, and the action names **in
  order: forward, back, left, right, attack, enter, jump,
  prev, next, special, spec2**; key names are `k*`
  (kup, kdown, kleft, kright, kreturn, klctrl, kspace,
  knp+/-, klshift, kralt, …), pad names `j*` (jup, jdown,
  jleft, jright, jbtn…), plus the option string
  `do_show_horn`. The front-end text table `data/bob_e.gxt`
  carries the same action keys. `data/Keyboard/ENG_KB.cfg`
  (+ FRE/GER/ITA/POR/SPA) are key-*label* tables in
  DirectInput order with `~PADDING` for unassigned slots —
  the naming layer, not defaults.
- **Factory default key→action pairs: UNKNOWN.** No
  recovered artifact carries them; the deciding evidence is
  the manager's compiled `contdef` table or a first-run
  registry capture. The M6 bindings (§2) are therefore
  **stated, remappable defaults in the proven vocabulary** —
  never presented as recovered.

## 2. The input layer (`engine/src/input.rs`)

- **Bits.** `Bits = u16`; the 11 actions take bit positions
  in the manager's `contdef` order (forward 1<<0 … spec2
  1<<10). The order is the original's; the bit assignment
  is our format's.
- **Trace format.** Text: header `gta2-input-trace 1`, a
  `composition <id>` line, then change points `@<tick>
  <action names…>` (`-` = no actions held); `bits_at(tick)`
  is the last change point at or before the tick. The parser
  rejects unknown actions, non-increasing ticks and bad
  headers. Serialize → parse → serialize is byte-identical
  (Lesson 13), verified in V1. (Process note: the first
  generated walk trace had 3,461 lines for 3 change points —
  `Trace::set` recorded every call, not every change. Found
  by artifact inspection, fixed to record changes only, and
  the full suite re-ran with output byte-identical to the
  pre-fix run, state hash included: the defect was in the
  recording surface, never in the driven runs.)
- **Bindings (STATED defaults).** Keyboard: kup/kdown/
  kleft/kright = movement, klctrl = attack, kreturn =
  enter, kspace = jump, knp- = prev, knp+ = next,
  klshift = special, kralt = spec2. Gamepad: jup/jdown/
  jleft/jright + jbtn1 = attack, jbtn2 = enter, jbtn3 =
  jump, jbtn4 = special (pad existence and direction names
  proven; button numbering stated). V1 verifies both
  columns resolve and every action is bound.
- **`apply_tick(world, bits, prev)`** — player slot 1 only
  (the corpus's own convention):
  - *Levels* (held state the conditions read): ATTACK →
    `Entity::firing`; SPECIAL while in a car → `Entity::
    horn`. The SPECIAL→horn mapping is an **INFERENCE**:
    the host splits `Car::HandleSpecialInput` from
    `HandleUserInput`, and the manager carries a
    `do_show_horn` option; deciding evidence = a manual
    controls page or that function's code.
  - *Edges* (press transitions): ENTER exits the current
    car, or enters the nearest car within the interaction
    radius (24,576 raw = 1.5 blocks, stated); ATTACK on
    foot punches the nearest other char in radius
    (`world.punch(victim, 1)` — the record BEEN_PUNCHED_BY /
    PUNCHED_SOMEONE read).
  - *Locomotion* (on foot only): cardinal screen-relative
    displacement, STEP = 1,024 raw/tick per held direction
    (1/16 block; stated parameter — gait physics is S6),
    `rot` set to the DMA angle of travel (N=180, S=0, E=90,
    W=270 + diagonals; the angle system proven at M4).
  - JUMP / PREV / NEXT / SPEC2 are carried in state and
    log; no world effect is modelled (host behaviour
    outside the evidence). Car locomotion is NOT modelled
    (S6): in the original the same bits are the car's
    control state.
- **Clock discipline.** `World::run_ticks` fast-forwards
  `world.tick` between timer wakes, so input sessions own
  the clock: per-tick quanta set `world.tick` to the
  session tick, apply the trace, then resume the VM with
  `max_ticks = 0` under a bounded step budget. Step-cap
  ends under this regime are the M3 resumable-cap artifact,
  not termination.

## 3. Input-condition census — every occurrence accounted

V6 scans all 109 programs (42 mains + 67 missions,
MP/bonus mains included). The input-owned conditions
(reading state only the player can set) and the
input-mediated conditions (reading player position /
car occupancy, which locomotion and ENTER drive):

| Condition | Occurrences | Programs | Driven by |
|---|---|---|---|
| IS_CHAR_HORN | 20 | 11 | trace (SPECIAL level → `horn`) |
| IS_CHAR_FIRE_ONSCREEN | 1 | 1 | trace (ATTACK level → `firing`) |
| IS_CHAR_FIRING_AREA | 0 | 0 | (no occurrences in the corpus) |
| BEEN_PUNCHED_BY | 1 | 1 | trace (ATTACK edge → punch record) |
| PUNCHED_SOMEONE | 0 | 0 | (no occurrences) |
| GET_LAST_PUNCHED | 0 | 0 | (no occurrences) |
| LOCATE_CHAR_ANY | 76 | 28 | trace locomotion (player position) |
| LOCATE_CHAR_ONFOOT | 47 | 17 | trace locomotion |
| LOCATE_CHAR_BY_CAR | 62 | 14 | locomotion + car occupancy (see §6.2) |
| IS_CHAR_IN_CAR | 284 | 37 | trace ENTER edge (enter/exit car) |
| IS_CHAR_IN_ZONE | 102 | 15 | trace locomotion (player position) |

No input-reading condition in the corpus reads ambient
state: every field above is populated only by
`apply_tick` from the trace (or left at its M3 default,
which the control runs show keeps every gate shut).

## 4. Front-end (`engine/src/frontend.rs`)

- **Compositions.** A level/mode is a manifest (Lesson
  10). `load_compositions` enumerates **42**: the 30 `.mmp`
  manifests under `data/` (6 families × 2P–6P: downtown,
  Industrial, res, mp1, mp2, mp5), parsed as INI
  `[MapFiles]` bindings of GMP/STY/SCR + description +
  player count; the 3 district triples; and the 9 bonus
  pairs (lorne2e/h/m, mike1e/h/m, mike2e/h/m). MMP bindings
  are read, never inferred from filenames — downtown-2p.mmp
  binds wil-multi.gmp + wil.sty + downtown-2P.scr. Bonus
  compositions carry **STY unbound**: no artifact binds a
  style to a bonus map (recorded, not filled in).
- **Load tests (V2).** Every composition resolves each
  bound asset case-insensitively under the game root and
  parses it at the format layer (GMP zone count, STY tile
  count, SCR parses as a Main program): 42/42 verdicts in
  `receipts/m6/compositions.txt`.
- **Charter erratum.** CHARTER S9 says "25 multiplayer
  maps". Both the Phase 1 installer-table census and the
  on-disk inventory count **30** `.mmp` files; "25" matches
  no evidence count and is corrected in the S9 row with
  this receipt.
- **State machine.** Pages Title → ModeSelect → Loading →
  InLevel → LevelFinished, plus Quit — the model level of
  the original's front-end page inventory
  (`data/frontend/*.tga`: 1_Play, 1_Options, 1_Quit,
  2_Level1/2/3, 2_Bonus1/2/3, 2_League, 2_Name, 2_Restart,
  3_Tables, Credits, DemoInfo, GameComplete, LevelComplete,
  PlayerDead, MPLose). Menu input is stated over the action
  bits (FORWARD = up, BACK = down, ENTER|ATTACK = confirm,
  SPECIAL = back, press edges). Menu *rendering* rides the
  M4 renderer by charter instruction — no new UI stack was
  built; what is proven here is states + transitions.
- **Level sessions.** `LevelSession::load` parses the
  composition's SCR/GMP, loads zones, runs the declaration
  sweep to LEVELSTART (district compositions also register
  their mission overlays); `play_ticks` runs per-tick
  input quanta under a trace. A FINISH_LEVEL event in the
  session world moves the machine InLevel → LevelFinished.

## 5. Verification — `m6_verify`, 21/21 PASS

- **V1 trace format & bindings** (5 checks): round-trip
  byte-identity; `bits_at` held-state semantics; malformed
  traces rejected; keyboard column complete; gamepad
  column resolves (kup and jup both → forward).
- **V2 compositions** (2): inventory = 30 MMP + 3 district
  + 9 bonus = 42; every composition load-tested (above).
- **V3 LOCATE walk** (3): the site search finds
  bil/bil_ze1.scr waiting at #1208 on LOCATE_CHAR_* for
  the player, rect centre (2179072, 3776512), half-extents
  (8192, 8192). Control: under an empty trace the thread is
  still waiting after 400 ticks. Driven: the recorded walk
  trace (`traces/walk-locate.trace` — 3 change points)
  enters the rect at tick 3456 and the thread leaves #1208.
  Determinism: two fresh runs give the same entry tick and
  the same canonical state hash
  `ac66e15872710fd970a704a93f8530e26373085439c2c2222dd539eefafc856a`.
- **V4 horn** (5): bil_re2's at-rest run evaluates
  IS_CHAR_HORN 1,538× (all four re2 sites read varname 1,
  the player). Control: 30 idle ticks, no new events. The
  trace chain walk → `enter_car 28127` → `horn=true`
  appears in the applied-input log
  (`traces/horn-gate.log`); the player's `horn` field is
  true exactly inside the held window and false after
  release, while the condition evaluates 2,400× during
  the window — the input side of the gate is proven at
  the field the condition reads. The end-to-end gate is
  a different matter; see §6.2.
- **V5 lifecycle** (5): Title → ModeSelect → bil InLevel
  (LEVELSTART fired; a 4-block input slice moves the
  player (729088, 1671168) → (790528, 1671168)) →
  ModeSelect → mike2m InLevel (LEVELSTART) → staged
  player death → the level's own death poll → rating
  cascade → FINISH_LEVEL event → LevelFinished →
  ModeSelect → Title. All 28 transitions recorded in
  `receipts/m6/lifecycle.txt`.
- **V6 census** (1): §3's table, generated from the
  corpus (`receipts/m6/input-census.txt`).

**Regression (M1–M5).** The district runs regenerate
`receipts/run/{bil,ste,wil,missions,mains}.json` and all
six PNGs **byte-identical** — the fixed points stand (bil
`0688ff88…`, ste `bd10541e…`, wil `7b08d475…`).
`m3_verify`: ALL PASS. `render_m4`: every artifact in
`receipts/m4/` reproduces byte-identical. `audio_verify`:
exit 0, `summary.txt`, the kh1 trace and both buffer WAVs
byte-identical to `receipts/m5/`. `cargo test
--offline -p gta2-engine`: pass (exit 0). Input and
session state are therefore proven inert with respect to
canonical simulation state, per the established
precedent.

## 6. Carried UNKNOWN / corrections (deciding evidence named)

1. **Factory default bindings** — UNKNOWN (§1); deciding
   evidence: the manager's compiled `contdef` table or a
   first-run registry capture.
2. **End-to-end horn gates** — UNKNOWN at M6. All 20
   IS_CHAR_HORN sites (11 programs) sit in conjunctions
   that also require a car-position conjunct — e.g.
   bil_re2 #1240: IS_CHAR_HORN(1) ∧ phase counters ∧
   IS_CHAR_IN_CAR(1, the mission's gang car 1148) ∧ a
   preceding LOC_SEC_CHAR_CAR positioning phase; bil_km1
   #1483 additionally sits behind S6 objective phases.
   Horn alone correctly does not fire re2's brief 3527,
   and the audit is a verifier check, not an excuse: the
   input conjunct is proven (§5 V4); the positioning
   conjuncts are S6-owned. Deciding evidence: S6 car
   locomotion / char-objective movement. The same applies
   to LOCATE_CHAR_BY_CAR end-to-end flows (62 sites).
   *Correction recorded:* an earlier M6 probe read re2's
   brief 3520 as horn downstream and waiting-pc movement
   as gate progression; 3520 is the mission-start brief
   (it fires in the settle run) and waiting pcs under
   step caps are poll-cycle positions. The verifier's
   first V4 failed on exactly this misreading; the audit
   above replaces it.
3. **SPECIAL → horn** — INFERENCE (§2); deciding evidence:
   a manual controls page or `Car::HandleSpecialInput`'s
   code (study-only sources).
4. **Bonus-map STY binding** — not in evidence; carried
   unbound (§4). Deciding evidence: a manifest or menu
   table binding a style to a bonus map.
5. **Locomotion parameters** (STEP, interaction radius) —
   stated model values, not measurements; gait/car
   physics remain S6. **Tick wall-clock duration** stays
   UNKNOWN from M3 (input quanta inherit the tick, not a
   duration).
6. **Networked multiplayer** — EXCLUDED (S10), unchanged:
   M6 proves MMP *compositions* load and run as local
   data, identically to single-player; no network claim
   is made or implied.

## 7. Operational notes

- Builds and verifier runs used the in-tree `target/`
  (debug profile). The verifier's artifact staging used
  `M6_OUT=/tmp/m6-out3` for the final run and the files
  were copied verbatim into `receipts/m6/` — an output
  redirect only; no /tmp build redirect was needed this
  milestone, and no other programme's caches were touched.
- The verifier is slow under this VM's shared CPU
  (the V3 walk drives ~3,500 ticks × 2 runs); wall time
  is contention, not work — the driven step counts are
  in the artifacts.
- Probes `m6_probe.rs` … `m6_probe9.rs` are kept in-tree
  per the M5 precedent; probe7/probe8/probe9 are the
  diagnostics behind §6.2's correction.

— Muse, 2026-12-05
