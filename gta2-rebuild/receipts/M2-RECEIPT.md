# M2 RECEIPT — Full SCR command-set adjudication

Programme DEC-2026-D6 · Milestone M2 · 2026-12-05 · Muse

**Verdict: M2 complete.** Every one of the 450 SCR type codes now
carries a disposition in `receipts/M2-ADJUDICATION.csv`, assigned
by the same name sets the executor dispatches on (the table is
generated from `vm::classify`, so it cannot drift from the code).
All three district scripts execute their declaration sweeps and
main passes with **zero walked-by-name-only commands and zero
unevaluated conditions on every path taken**; all 67 mission
scripts and all 39 remaining main scripts run headless with zero
unmodelled commands and no VM fault. Reports are byte-identical
across re-runs.

## Dispositions (450 codes)

| Disposition | Count | Meaning |
|---|---|---|
| genuine | 68 | Full semantics over VM-owned state |
| genuine-record | 69 | Complete effect is a world record written through the proven Phase 2 schema (declarations, bindings, spawns, registries) |
| recorded-op | 105 | Complete script-level effect is the recorded operation (full schema decode into the ops log + attribute write); simulation consequences belong to M3+ |
| sim-condition | 42 | Condition over state the M3 simulation will own; evaluated false and **counted by name** wherever it feeds an IF_JUMP, never silently modelled |
| structural | 3 | FUNCTION / LEVELSTART / MISSIONSTART — compile-structure markers |
| specified-family | 121 | Zero corpus occurrences; disposition assigned by family from the published-source Phase 2 schema; decoder genuine, execution unverifiable against this corpus |
| deferred-no-schema | 42 | No Phase 2 schema exists and the code never occurs in the corpus; nothing can be decoded. Owning milestone: M7 |

Occurring codes: 287 (= 68+69+105+42+3), agreeing with the Phase 2
census (43,769 records). Handler cross-check (Phase 3 v10.5
inventory): 144 exact + 52 family handler matches among occurring
codes; 91 occurring codes have no same-named handler — the
comparison family among them, which corroborates Phase 3's
finding that condition/control dispatch is inline in the engine,
not per-command handlers.

## Semantic findings (all measured from the operator's corpus)

1. **Conditions are a per-thread flag, not a pending group.**
   M1's group model produced "IF_JUMP/NOT with no pending
   condition" anomalies in 56 of 67 missions. The compiled form
   (bil_ke2.scr #1152–1161, bil_end.scr #1213–1222) is
   short-circuit chains: a condition sets the flag, a following
   condition combines into it (AND, or OR when the consuming
   IF_JUMP's `or_logical_operator` field is set — the combinator
   is read by walking the condition's own `cmd_next` chain to its
   IF_JUMP), NOT flips it, IF_JUMP branches on it without
   consuming it, and ordinary commands between a condition and
   its IF_JUMP do not close the group. M2 implements exactly
   this; mission anomalies went to zero.
2. **Function-body extent is header-delimited, not
   RETURN-closed.** wil.scr's body at #1117 contains a mid-body
   RETURN at #1120 and a jump-target segment after it
   (#1122–1127). M1's sweep misread that segment as open region
   and recorded a phantom LAUNCH_MISSION event. M2 bodies run to
   the next THREAD_DECLARE*/FUNCTION header. Sweep step counts
   are unchanged (916/664/1,178); dormant classification shifts
   (bil 160→121, ste 150→131, wil 402→367) as records move
   between dormant bodies and registered headers/open records;
   the phantom event is gone.
3. **LAUNCH_MISSION linkage is solved.** Its operand is a string
   id resolved through the *main* script's string table to a
   type-21 mission filename: bil #1083 → `bil_end.mis`, all 15
   ste sites → 551 = `ste_end.mis`, wil #822 → `wil_end.mis` and
   #1125 → `wil_tra.mis`. The district's phone missions are
   launched by the engine's phone machinery from the phone
   records' `mission1`/`mission2` string ids (DO_EASY_PHONE /
   PHONE_TEMPLATE), not by script LAUNCH_MISSIONs; the script
   command is the district-finale/traffic launch, guarded by the
   mission-state counter that DECLARE_MISSION declares
   (bil 144, ste 301, wil 538). The VM loads the overlay
   (`.mis` → `.scr`, district mission directory) and runs it to
   completion in the same world before the caller resumes. No
   launch fires at rest in the district runs (guards are false);
   the machinery is exercised by the standalone mission runs.
4. **Exec blocks are real threads.** START_EXEC spawns a thread
   over its block (to the depth-counted matching STOP_EXEC); the
   spawner continues at the STOP_EXEC successor. ste's main pass
   runs 2 threads (main + the #749 setup block), wil's runs 2,
   and the block contents (CREATE_SOUND ×33, CREATE_CHAR_2D,
   GIVE_WEAPON1, …) now execute as thread work instead of
   inline fall-through. DELAY / DELAY_HERE and standalone
   LOCATE_* (the wait construct) block a thread until the next
   pass. Declared threads are registered (THREAD_DECLARE
   records: bil 39, ste 19, wil 40 — wil has 42 FUNCTIONs; two
   are declare-less GOSUB targets) and ENABLE/DISABLE_THREAD
   flip their state by declare-record index; they are not
   auto-started — in the engine they run on game events, and a
   rest-state run has none.
5. **Operand conventions measured, one inference flagged.**
   SWITCH_GENERATOR1's state word is corpus-constant −1
   (×2,188) → boolean on. S_IS_S_* is FOUR_PARAMS
   dest=var1, sources var2/var3 ([1144,1146,1148] — three
   distinct counters), _I immediates are the i32 at offset 4
   ([47,44,3]: var47 := var44/3); division/modulo by zero is a
   VM fault (no corpus site divides by zero at rest). GET_SCORE
   / ADD_MULTIPLIER / CHECK_SCORE share the (player=1, operand)
   convention. **The respect family's operand roles are a corpus
   inference** — writes key the gang slot at var1 with the i16 at
   offset 2 (SET assigns; CHANGE adds — the mission-end pattern
   is +1 on success paths, −1 on fail paths, ×148), checks read
   (player=1, i16 value, gang slot at offset 4). The state
   machine is fully determined; only the word-role gloss is
   inferred, and it is marked as such in the table.

## Reconciliation against Phase 3 (ScriptManager/ScriptThread)

| Point | Verdict |
|---|---|
| Index addressing + runtime resolution (GetBasePointer / FindCommandByType / FindStringById) | **Agreement** — the VM's index-keyed command maps and string-id resolution (finding 3) are the same mechanics the Phase 3 method names describe |
| Load order (Load → LoadMissionScript / LoadSubScripts → LoadStringTbl → LoadScriptCounters) | **Agreement** — district loader + mission overlays + string table + saved-counter table follow the same order; COUNTER_SET_SAVE records form the save-slot table the sweep registers |
| Threads are first-class, registry-held objects (car/phone thread registries, ExecuteScriptThreads) | **Agreement in kind** — M2's thread table + exec threads match the registry account; declared threads bind charname/varname exactly as the declare records carry them |
| Dispatch is per family, not per variant (229 handlers / 226 unique vs 450 codes) | **Agreement** — the VM also dispatches by family; the adjudication table's handler column shows the same many-to-one shape |
| Whole-pass main-thread re-execution per tick | **Divergence, unresolved** — the maps cannot confirm it; ExecuteScriptThreads suggests cooperative scheduling of persistent threads. M1's pass model is retained as the headless scheduling fiction (finding: the cascade's back-edge is internal, passes are how a rest-state run advances time), with blocked-thread resume added in M2. The fiction is now *visible* in exactly one place: see fixed-point note |
| 9.6 host anatomy; 8-byte main prefix | **Still UNKNOWN** (Phase 3's own ledger); the prefix is reproduced verbatim as a spec constant per the strict-1:1 rule, as in M1 |

## Verification

Districts (M1 → M2; step counts identical everywhere):

| District | Sweep steps | Dormant | Pass steps | Threads | Unmodelled | Unevaluated | Converged |
|---|---|---|---|---|---|---|---|
| bil | 916 | 160 → 121 | 102 → 100 | 1 | 0 | 0 | pass 2 |
| ste | 664 | 150 → 131 | 272 → 150 | 2 | 0 | 0 | pass 2 |
| wil | 1,178 | 402 → 367 | 91 → 91 | 2 | 0 | 0 | pass 2 |

Final state-trace SHA-256 (M2 canonical, covers all new state):
bil `cf9af6f6e25acb6a…`, ste `95e7115c153d10ed…`,
wil `992cf00436c623fd…` (wil's raw hash is pass-invariant).

**Fixed point, and its one explained change.** M1's fixed point
holds for every state component except the respect map in bil
and ste. Each district's setup region carries one CHANGE_RESPECT
delta (bil #1061: gang 48, −5; ste: gang 194, −5) that the engine
executes once at load; the pass fiction re-executes it, so the
value accumulates linearly (−5/pass; proven by the `statediff`
tool: pass-to-pass canonical diffs are exactly that one line in
bil and ste, empty in wil). Convergence is therefore judged on
the canonical projection excluding respect lines, and it holds
at pass 2 in all three districts, as in M1. Final respect maps:
bil {45:1, 46:1, 47:1, 48:−10}, ste {190:1, 191:1, 192:1,
194:−10}, wil {238:1, 239:1, 240:1} (after 2 passes).

**Newly-adjudicated families firing** (pass-1 traces/histograms,
`receipts/run/*.json`): bil — SET_GANG_RESPECT ×3 (trace #988–990),
OPEN_DOOR ×12, SET_DOOR_MANUAL ×21, SWITCH_GENERATOR1 ×31,
SET_STATION ×6, GIVE_CAR_ALARM ×7, DISPLAY_BRIEF 3230 (event
logged); ste — START_EXEC #749 with its block as thread 2,
CREATE_SOUND ×33, SWITCH_GENERATOR1 ×32, SET_GANG_RESPECT ×3;
wil — START_EXEC #1284, SET_GANG_RESPECT ×3 (trace #1286–1288),
GIVE_CAR_ALARM ×28, and the FUNCTION record on the main path
executed as the structural marker it is.

**Missions (67) and other mains (39).** Zero unmodelled, zero
anomalies, zero faults (`receipts/run/missions.json`,
`receipts/run/mains.json`). Mission threads at rest mostly poll:
57 of 67 end their final pass at the step cap inside wait loops
whose sim-conditions never hold without a player — the counted
unevaluated evaluations are therefore large (IS_CAR_WRECKED
1,231,790 evaluations across 24 missions; full per-name table in
missions.json) while the *sites* are few and every one is a
named sim-condition. 6 missions reach FINISH_MISSION, 2 end at
STOP_EXEC, 2 park blocked at a wait; 1 mission (wil_zh1.scr) still had
changing state at the 60-pass cap (a per-pass counter loop) —
no fault in any case. Other mains: 30 reach LEVELEND, 9 poll at
the step cap, none fault.

**Determinism.** Full re-runs produce byte-identical reports
(bil/ste/wil/missions/mains JSON all cmp-clean against a second
run). Report SHA-256 prefixes: bil `a32cfd557208d316`,
ste `852abf41c10dc6e5`, wil `1f4802a5f0fcbfe7`,
missions `17af6f81280202ba`, mains `f8b1baf658abcbf8`,
adjudication CSV `3764626374d57e66`.

## Boundaries

- Sim-conditions (42 codes) are the M3 boundary, stated not
  hidden: they evaluate false at rest and are counted by name;
  M3's simulation will own the state they query. On district
  main paths none occur (0 unevaluated in all three districts,
  as in M1).
- recorded-op (105 codes) claims the script-level effect only:
  the operation is fully decoded and recorded; what a car does
  with a drive order is M3's simulation, what a brief looks
  like is M4's renderer, what a sound sounds like is M5's.
- DO_SAVE_GAME snapshots all nonzero counters; which counters
  the engine persists is a Phase 3 unknown — the act and the
  image are recorded, the membership rule is not claimed.
- The ADD_LIVES / GET_NUM_LIVES / CHECK_NUM_LIVES family and
  118 other specified-family codes have no corpus occurrence to
  verify against; their semantics are family assignments, and
  the table says so per code.
- One defect was found and fixed during M2 verification: the
  first M2 build's sweep could loop forever on an open-region
  state-effect record (a `continue` skipped the index advance).
  It hung the first full run; the fix is in the shipped code
  and the full suite now completes in ~9 s of CPU.

## Files M2 produced (for the backup lane, per BACKUP.md)

- `engine/src/vm.rs` (rewritten), `engine/src/world.rs`
  (extended), `engine/src/district.rs` (mission loading),
  `engine/src/main.rs` (mission/other-main verification,
  convergence projection, respect in report),
  `engine/src/bin/{scr_probe.rs, scr_probe2.rs, scr_probe3.rs,
  scr_probe4.rs, statediff.rs, adjudicate.rs}` (tooling)
  → GitHub route.
- `receipts/M2-ADJUDICATION.csv`, `receipts/M2-RECEIPT.md`,
  `receipts/run/{bil,ste,wil,missions,mains}.json` + PNG frames
  (regenerated) → rfcs zip route.
- `target/release/gta2-rebuild` (1,196,672 B) → binaries route.
- `PROVENANCE.md` (vm.rs/world.rs rows updated; tooling row
  added) → GitHub route.

Backup was executed for this milestone after this receipt was
written; its verification results are logged in BACKUP.md
(Run 2) rather than asserted here.

— Muse
