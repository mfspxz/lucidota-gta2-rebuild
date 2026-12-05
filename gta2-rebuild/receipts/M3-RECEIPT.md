# M3 RECEIPT — Simulated world state, tick scheduling, sim-condition semantics

Programme DEC-2026-D6 · Milestone M3 · 2026-12-05 · Muse

**Verdict: M3 complete, with its limits stated.** The three debts
M2 left are closed:

1. **The sim-condition family is genuine.** All 50 occurring
   sim-condition codes now evaluate against world state the
   simulation owns (placed entities with position/model/health/
   damage/wreck/group/event state, map zones from the district
   GMP, weapon-hit and punch records, bonus state, the
   model-check event). M2's per-name unevaluated counts (led by
   IS_CAR_WRECKED 1,231,790 evaluations across 24 missions) are
   **zero everywhere**: 67 missions + 39 mains + 3 districts run
   headless with 0 unmodelled and 0 unevaluated on every path
   taken, no exceptions.
2. **DELAY timing is tick-exact inside the model.** DELAY is a
   condition-shaped per-thread timer; DELAY_HERE is the blocking
   sleep. Both are proven to the tick by staged runs (below).
   The tick's wall-clock duration is **UNKNOWN** — Phase 3's host
   account names no timing function, and no lab evidence decides
   it. What is determined: the operand is a pure tick count,
   var1 is the constant 65535 at all 161 corpus sites, durations
   run 1–600, and relative timing is exact.
3. **The scheduling divergence is resolved in favour of
   cooperative tick scheduling, and the pass model is retired.**
   The main thread now runs exactly once from the LEVELSTART
   successor; threads block on timers and LOCATE waits; the
   clock fast-forwards between wakes; a run ends at LEVELEND,
   quiescence, or cap. The respect drift — the visible seam —
   is explained and gone: bil respect is now
   {45:1, 46:1, 47:1, 48:−5}, ste {190:1, 191:1, 192:1, 194:−5},
   wil {238:1, 239:1, 240:1} — the single-application values,
   where M2's pass fiction produced −10 in bil and ste by
   re-executing the post-LEVELSTART CHANGE_RESPECT once per
   pass. The fixed point is re-established on the **full**
   canonical state (M2's respect-exclusion projection is
   deleted): for all three districts a resume run executes 0
   steps and the state diff is +0/−0 (statediff, below).
   Grading: the cooperative model is **PROVEN consistent with
   all lab evidence** (Phase 3's ExecuteScriptThreads +
   persistent thread registries; the M1 flow probe: the main
   graph reaches LEVELEND with no back-edge to the LEVELSTART
   successor). The original engine's internal scheduling remains
   **UNKNOWN** — function maps name functions, they do not show
   call flow (Phase 3's own caveat). Deciding evidence, not in
   the lab: runtime observation of the original (barred by the
   lab's static discipline) or the ExecuteScriptThreads body in
   gta2_re (study-only, not lab evidence).

## A defect M3 found in M2 (and closed)

Eight boolean commands that T.M.'s published forms mark as
conditions — CAR_SUNK, CHAR_ARRESTED, CHECK_OBJ_MODEL,
PARK_FINISHED, POINT_ONSCREEN, GET_CAR_FROM_CRANE,
CAR_WRECK_IN_LOCATION, EMERG_LIGHTS_ON — were classified
recorded-op at M2. **Every corpus site of all eight feeds an
IF_JUMP (221 sites, measured by probe)**, so at every one of
those sites M2's executor recorded an op and left the thread
flag at whatever the previous condition had set. Two mission
outcomes were artifacts of exactly this: ste_sm3 and wil_le2
"finished" at M2 in 2 passes because a stale flag carried them
past CHECK_OBJ_MODEL / CHAR_ARRESTED gates. Under genuine
evaluation both now wait in their poll loops like the other
waiting missions (ste_sm3's objects are created with obj_id
281 and checked against 282; wil_le2 waits on the player
arriving, being arrested, or dying). GET_LAST_PUNCHED was the
mirror-image error — a store op (STORE_LAST_CHAR_PUNCHED)
classified as a sim-condition; it is genuine now (0 corpus
occurrences). M2's "0 unevaluated" claim was true only under
its own classification; the M3 table below supersedes it.

## Dispositions (450 codes, regenerated from `vm::classify`)

| Disposition | M3 | M2 | Delta |
|---|---|---|---|
| genuine | 75 | 68 | +7 promotions (below) |
| genuine-record | 69 | 69 | — |
| recorded-op | 90 | 105 | −8 to sim-genuine, −7 to genuine |
| sim-genuine | 50 | (42 as sim-condition) | +8 boolean conditions recovered |
| structural | 3 | 3 | — |
| specified-family | 121 | 121 | same codes, relabelled per new classes |
| deferred-no-schema | 42 | 42 | — |

Occurring codes: 287 of 450, 43,769 records — identical totals
to M2 and the Phase 2 census. Full table:
`receipts/M3-ADJUDICATION.csv` (SHA-256
4f51183c6af083641ce1ecad9e96e809b299363f6b597ebf55b0d042fe4d06c3);
M2's table remains as history.

**Promotions to genuine state effects:** ADD_GROUP (80 occ),
ADD_CHAR_TO_GROUP (10), MAKE_LEADER (15), REMOVE_CHAR (4),
DESTROY_GROUP (15), PUT_CAR_ON_TRAILER (23), KILL_CHAR (1) —
the group/trailer/kill verbs whose state the conditions read.
SETUP_MODEL_CHECK is a genuine record effect (arms the
MODELCHECK target). Everything else M2 left as recorded-op
stays recorded-op (explosions, crusher, passenger kills are
positional/physics effects — later milestones' simulation, not
script-visible state at M3).

## The M3 world state (world.rs)

Entities are keyed by variable slot (the player is slot 1 — the
corpus's own convention), placed by the same declaration
records that place spawns; re-declaration refreshes declaration
facts and preserves dynamic state (re-execution never
un-wrecks a car). Fields are exactly what the occurring
conditions read: kind, position (SCR_f raw), model (car_id /
obj_id / occupation), remap, health, dead/arrested, in-car,
group, objective pass/fail, spotted-player, heads, horn/firing/
on-fire/stopped/stunned/in-air/sunk flags, damage, wrecked,
crushed, driver, weapons, carbomb, trailer links, emergency
lights. World-level: GMP zones, weapon-hit records (car and
char), punch records, bonus outcomes, model-check target +
pending event, death-arrest and park-finished flags, crane
loads, group leaders, onscreen items (owned, unpopulated —
the camera is M4's), and the tick clock (deliberately excluded
from the canonical state: the fixed point is a property of the
state, not of the clock). A public simulation API
(wreck_car, crush_car, sink_car, kill_char, move_entity,
enter_car/exit_car, punch, weapon_hit_car, …) is the only
mutation path besides adjudicated script effects — it is what
the adversarial scenarios drive.

**Operand conventions (corpus-measured, two probe tools):**
TWO_PARAMS conditions read var1 = entity slot, var2 =
parameter (0 = unused for unary queries); FOUR_PARAMS
conditions carry their value as the i32 at payload offset 4;
zone conditions carry a string id naming a GMP zone in var2.

## Inferences, labelled (not proven)

- **Rect reading:** rect pos is the centre, size the
  half-extent per axis; z compares block floors and is skipped
  at the SCR_EMPTYCOORD sentinel (255.0). No lab evidence
  decides centre-vs-corner; the adversarial LOCATE test places
  the char at the exact rect pos, which passes under either.
- **Threshold directions:** CHECK_HEADS is strictly greater
  (the published form is CHECK_HEADS_GREATER — that one is
  proven by name). CHECK_HEALTH / CHECK_CAR_DAMAGE /
  CHECK_NUM_ALIVE use >= by analogy.
- **Health scale:** full health = 100, anchored on the corpus's
  only CHECK_HEALTH site testing the player against 100
  (bil_km3 #1707).
- **Groups:** ADD_GROUP assigns a group number;
  ADD_CHAR_TO_GROUP joins the anchor's group (founding a
  slot-keyed one when the anchor has none); a group-less char
  counts as a singleton group for CHECK_NUM_ALIVE. The hybrid
  is forced by two corpus patterns (wil_ye2's player-anchored
  group; bil_km1's eleven chars sharing group 4); the residual
  ambiguity is recorded, not resolved.
- **MODEL_CHECK consume-on-read:** bil_rm1's compiled loops
  increment a counter per MODEL_CHECK evaluation; they count
  wrecks only if each true evaluation consumes one event.
- **IS_CAR_IN_BLOCK** (4 sites): no published form in the lab
  evidence establishes its second operand; it is evaluated
  against a packed block index and its semantics are recorded
  **UNKNOWN**.
- **POINT_ONSCREEN / IS_ITEM_ONSCREEN:** evaluated genuinely
  over the camera state, which no M3 component populates —
  false at rest by construction, owned by M4.

## Adversarial verification (`engine/src/bin/m3_verify.rs`, all PASS)

1. **WRECK** — search found bil_km1 polling IS_CAR_WRECKED
   571× at rest on existing car 1146. After `wreck_car(1146)`:
   the mission ran to **finished_mission** in 88 steps, 29
   state lines changed beyond the wreck itself.
2. **LOCATE** — search found bil_ze1 with a thread waiting at
   standalone LOCATE_CHAR_ANY #1208 (rect 133.0, 230.5, z 2).
   After `move_entity(1, rect pos)`: the thread proceeded
   (30,000 further steps, waiting set moved on).
3. **DELAY_HERE exactness** — bil_end #1154, duration 600:
   first tick of DELAY_HERE = 0, first tick of its successor =
   **600**. Exact.
4. **DELAY condition exactness** — bil_rm3 reaches DELAY
   conditions at rest (durations 10, first ticks 600/610/620/
   630/640); an event fires exactly at the 640+10 wake tick.
   PASS, with the search method recorded in the tool.
5. **DIED** — bil_end polls HAS_CHAR_DIED on char 1129. After
   `kill_char(1129)`: 7 state lines changed beyond the death
   itself on resume.

The full-corpus run doubles as the infinite-loop adversarial
test for the new machinery: the scheduler cannot spin without
burning the shared step budget (a budget cap now *suspends* the
thread at its next command instead of discarding it — a
resumable cap, so staged runs continue past it), and timer
waits fast-forward instead of iterating.

## Corpus results (receipts/run/, byte-identical double runs)

- Districts: sweeps unchanged (bil 916 steps / 121 dormant,
  ste 664 / 131, wil 1178 / 367). Main runs: bil 102 steps,
  ste 272, wil 91 — each exactly one execution of the main
  thread to LEVELEND, 0 unmodelled, 0 unevaluated, converged
  on the full hash with a 0-step resume. Final state SHA-256:
  bil 0688ff8830edfaa7…, ste bd10541ed30a6bcb…, wil
  7b08d475c28c3dd0… (full hashes in the JSON reports). All
  three state hashes differ from M2's — fully explained:
  respect single-application (−5 not −10 in bil/ste), plus the
  new canonical components (entities, zones, sim records).
- Missions: 67 run; 4 finish (bil_rm1, ste_se2, ste_sh1,
  wil_tra), 2 stop_exec (bil_rh1, ste_rm2), 61 end at the step
  cap in poll loops waiting on sim state only gameplay can
  change — the honest at-rest outcome, now with every poll
  genuinely evaluated. Outcome changes vs M2: exactly the four
  explained above (bil_end/ste_end: blocked-at-pass-cap →
  step_cap after consuming exactly 600 ticks of DELAY_HERE;
  ste_sm3/wil_le2: stale-flag finishes → genuine waits).
  67/67 state hashes differ from M2 (new canonical components;
  no other cause — sweeps and counters reconcile).
- Mains: 39 run; 30 reach LEVELEND, 9 step_cap; 0 unmodelled,
  0 unevaluated, no anomalies.
- Determinism: two full runs byte-identical (all JSON + PNG).
  Report SHA-256 prefixes: bil 8d0ee6135d3b5981, ste
  a96788556d76c0bd, wil 2552bc684a8e4093, missions
  a59ada1dcab171a8, mains e0a978b5312193f3.
- Build: `cargo build --release --offline`, zero warnings.
  New tooling: `m3_verify.rs` (scenarios), `m3_trace.rs` (flow
  traces/listings), `m3_probe*.rs` (operand measurements).

## What M3 did NOT do (scope honesty)

- No movement, physics, traffic, or ped behaviour: entities
  change state only through script effects and the simulation
  API. S6's route-graph/physics claims are untouched and stay
  UNKNOWN; M3 delivers the script-visible world-state layer
  and the tick scheduler that S6 builds on.
- No camera: onscreen conditions read an unpopulated set (M4).
- WHILE_EXEC remains deferred-no-schema (0 occurrences; the
  corpus's loops are IF_JUMP back-edges + thread waits, both
  modelled).
- The tick's wall-clock rate and the original's internal
  scheduler remain UNKNOWN (deciding evidence named above).

Signed: Muse
