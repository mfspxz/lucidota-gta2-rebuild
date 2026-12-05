# CHARTER — GTA2 1-for-1 Clean-Room Rust Rebuild

Programme: DEC-2026-D6, the closer for INV-2026-002.
Ordered by the operator, 2026-12-05: *"the closer is a 1 for 1 rust
rebuild."* The operator owns GTA2 (multiple copies, held for years);
the lab's working copy is the hash-verified Rockstar Classics release
(9.6.0.0; target SHA-256 in the INV-2026-002 register row).

## What "1-for-1" means, operationally

For every subsystem of the original game that the evidence can
enumerate, this rebuild contains a corresponding implementation
whose behaviour is verified against the original's *documented or
measured* behaviour — never against the original's code. The claim
"1-for-1" is earned per subsystem, on the estate's ladder
(PROVEN / DISPROVEN / UNKNOWN), and the programme is done when
every row of the subsystem checklist below carries a verdict and
the rows marked UNKNOWN carry the specific missing evidence.

Hard rules, inherited from INV-2026-002 and not negotiable:

1. **No Rockstar/DMA code, art, audio, text or data in this tree.**
   The rebuild loads the operator's own copy of the game data at
   runtime, read-only, from a path the operator supplies
   (`GTA2_GAME_DIR`, the same convention as the format-layer corpus
   tests). Nothing is bundled, copied in, or redistributed.
2. **Clean-room sources only.** Knowledge enters through:
   (a) DMA Design's published format/scripting documents;
   (b) the lab's own Phase 1/2 evidence (INV-2026-002 report,
   receipts, corpus measurements);
   (c) gta2_re's published function-status maps — *study only*,
   no licence: read for what exists, never copy code;
   (d) opengta2 (MIT, attributed) as a cross-check.
   reG2 is AGPL-3.0+ and study-only. Per-module provenance is kept
   in PROVENANCE.md, same discipline as the format layer.
3. **Static-analysis discipline stands.** Nothing from the original
   binary is executed or copied by this programme. The rebuild is
   our code; running *our* code on the operator's data is the work.
4. **The 15 lessons are design law** (`results/GTA2-LESSONS.md`).
   Where a design choice contradicts a lesson, the charter is
   amended with the reason, or the choice is.

## Architecture

One Cargo workspace, std-first (Boring Computer Science order:
stdlib → OS → existing crate in this estate → composition; an
external crate is admitted only with demonstrated necessity,
recorded in PROVENANCE.md). Currently zero external dependencies.

| Crate | Role | Status |
|---|---|---|
| `gta2` (path dep on `../gta2`, the INV-2026-002 format layer) | Data layer: STY/GMP/SCR/GXT/SDT parsers, payload schemas, disassembler/re-assembler, Phase 2 renderer | Consumed as-is; never rewritten here |
| `gta2-engine` (`engine/`) | The rebuild: district loading, world state, SCR VM host, headless renderer, game loop | M1 landed |

Planned splits, only when a milestone's size forces them (Ken code:
build bottom-up, no speculative frameworks): `gta2-vm` out of the
engine when mission composition lands (M2); a platform/audio crate
at M5 if a device backend is ever approved.

Design commitments from the lessons:

- Simulation state is integer/fixed-point (SCR_f raw, 1/16384);
  floats exist only at the render boundary. (Lesson 6.)
- The VM addresses commands by table index; linkage lives in the
  record header. (Lesson 4.)
- Scripts are executed as a database first: declaration records
  place entities; a thin control core steers. (Lesson 5.)
- One chunk envelope, index/offset addressing, reserved nulls —
  inherited free from the data layer. (Lessons 1, 3, 9.)

## Subsystem checklist

Each row: the original's subsystem, the evidence that enumerates
it, and how the rebuild's counterpart is verified. Verdicts are
the state at charter time; receipts move them.

| # | Subsystem | Evidence source | Verification method | State |
|---|---|---|---|---|
| S1 | Asset loading (STY/GMP/SCR/GXT/SDT/MMP) | DMA format docs; Phase 1 census (134 files, exact byte accounting) | Format-layer corpus suite (12/12 green); rebuild loads all 3 districts + counts cross-checked against the census | PROVEN at M1 for bil/ste/wil |
| S2 | Map rendering (tiles, faces, lighting, rotation/flip) | DMA GBH Style/Map docs; PHASE2-RENDER | Phase 2 internal-consistency validation; M1 frame hashes (overview + spawn region) recorded per district | PROVEN at overview/region fidelity; full sprite/camera fidelity is M4 |
| S3 | SCR VM — declaration execution (entity placement) | DMA Scripting Information; PHASE2-SCR (43,769 records round-trip) | M1: main scripts execute; spawn records decoded via the proven payload schemas; counts + player spawn in the M1 receipt | PROVEN at M1 scope |
| S4 | SCR VM — control core (counters, integer conditions, IF_JUMP/GOTO/NOT, LEVELSTART/LEVELEND) | Compiled-corpus flow analysis (INV-2026-002 Phase 2 + M1 flow probe of bil.scr: condition→IF_JUMP linkage, cmd_next thread, else-index payload) | M1 headless runs: step counts, opcode histograms, termination status per district; golden traces from M2 on | PROVEN at M1 scope for the counter/integer family |
| S5 | SCR VM — full semantics (all 450 type codes adjudicated; GOSUB/RETURN; WHILE_EXEC threads; mission composition via LAUNCH_MISSION into the global index space) | DMA docs; T.M. published structs (attributed); mission container layout (Phase 1) | M2: per-code adjudication table (execute / genuine-eval / proven-no-op), all 42 mains + 67 missions run headless without VM fault | PROVEN at corpus scope — M2 adjudication + M3 semantics + M7 closure: all 450 codes carry a final disposition (receipts/M7-ADJUDICATION.csv, receipts/m7/M7-DISPOSITIONS.md); 287 occur and are adjudicated, 122 more are specified-family from published layouts (incl. START_BONUS4, recovered at M7 from T.M.'s published commented-out binding), and 41 close UNKNOWN with deciding evidence named — WHILE_EXEC among them, as a source construct whose compiled form is the proven START_EXEC/STOP_EXEC machinery. No shipped behaviour rests on an UNKNOWN code |
| S6 | World simulation (player ped, char behaviour, traffic on the RGEN route graph, car physics, block collision) | RGEN recovery (PHASE2-RGEN); GMP block grid; gta2_re function maps (study); Phase 3 receipts (landed) | M3: deterministic fixed-point sim; scripted-input state traces; route-graph traversal proofs on all 17 maps | PARTIAL (final at M7) — the script-visible world-state layer + tick scheduler are PROVEN with a deterministic fixed point (receipts/M3-RECEIPT.md); movement/traffic/physics behaviour and route-graph traversal as behaviour remain UNKNOWN with deciding evidence named (receipts/M7-RECEIPT.md §3–§4), never claimed |
| S7 | Full renderer (sprites, cars, tile animations, lighting model, HUD + GXT text, camera) | STY sprite/car tables; GMP ANIM/LGHT chunks; PHASE2-RENDER limits (rotation convention stated, not verified) | M4: region renders at sprite fidelity; animation/light state traces; orientation convention resolved against documented behaviour or carried UNKNOWN | PROVEN at M4 scope — sprite-fidelity renders of the live M3 world in all 3 districts (byte-identical double runs; base layer byte-matches Phase 2), ANIM/LGHT state machines + traces, brief_id→GXT text path, camera populating onscreen state, DMA angle system (0=S/90=E/180=N/270=W) resolved from the scripting manual §2.3; carried UNKNOWN with deciding evidence named: stored-sprite front edge, ped occupation→sprite identity, wreck→delta-set selection, light/shade curves (receipts/M4-RECEIPT.md) |
| S8 | Audio (SDT/RAW banks, positional playback model, loose-WAV announcer) | PHASE2-SDT (978 records, 4 banks, rate-as-encoding-tag) | M5: sample-accurate decode of all 978 records (already proven at format layer); playback *model* verified headless; device output only behind an operator-approved platform decision | Decode PROVEN; playback model PROVEN at M5 scope (receipts/M5-RECEIPT.md): bank mechanics incl. field4 = rate-variation range, field5 = loop start; script-emitter event model; announcer id→file mapping. Positional gain/pan curves = STATED MODEL (inference); play-type byte mapping INFERENCE; type→bank-index UNKNOWN; device output UNKNOWN, operator-gated |
| S9 | Game loop & level lifecycle (score, gangs/respect, mission flow, FINISH_LEVEL, bonus/multiplayer map compositions via MMP) | MMP manifests (Phase 1 census); main-script cascades (M1 probe) | M7 differential campaign: scripted play traces on all 3 districts; MMP compositions load-tested (30 multiplayer maps — the Phase 1 census and the on-disk inventory both count 30 .mmp; this row's earlier "25" was an erratum, corrected at M6) | PROVEN at M6 scope (final at M7) — all 30 MMP manifests load as compositions and resolve their assets (42/42 with districts + bonus), the front-end state machine runs Title → ModeSelect → LEVELSTART → scripted play slice → FINISH_LEVEL → LevelFinished, and input reaches the sim from recorded traces (receipts/M6-RECEIPT.md); the M7 differential campaign re-verified the whole chain with zero divergences (receipts/M7-RECEIPT.md). Depth limit: play slices run against S6's proven script-visible layer |
| S10 | Multiplayer (networked) | Function inventories only; no protocol captures exist | **Decision (explicit): OUT of the 1-for-1 claim.** MMP *compositions* are in scope (S9); the original's network protocol is the least-evidenced subsystem (no captures, function maps only) and is excluded until the operator rules otherwise. Local data for multiplayer maps loads identically to single-player. | EXCLUDED by charter, operator may override |

## Milestones (dependency order)

- **M1 — Boot, load, render, tick.** *(Landed 2026-12-05 —
  receipt: `receipts/M1-RECEIPT.md`; machine reports in
  `receipts/run/`.)* Headless:
  load a district from the operator's data, render overview +
  spawn region with the Phase 2 renderer, execute the main
  script's declaration pass and main thread in the VM (S3+S4 M1
  scope). Receipt: frame hashes, state-trace hash, VM trace
  sample, per-district termination status. Districts: bil, ste, wil.
- **M2 — VM completeness.** Every type code adjudicated; script
  threads; mission composition. Exit: the full 109-script corpus
  executes headless; adjudication table published as a receipt.
- **M3 — World simulation (script-visible layer).** *(Landed
  2026-12-05 — receipt: `receipts/M3-RECEIPT.md`.)* Player +
  peds + traffic + cars on the decoded formats, fixed-point,
  deterministic traces. Depends on Phase 3's function-map
  receipts for engine-side behaviour evidence; where Phase 3 is
  silent, behaviour is specified from DMA docs + corpus and
  marked accordingly. **M3 as landed delivers the script-visible
  layer of S6**: the world state the 50 sim-condition codes read
  (entities, zones, event records), DELAY/DELAY_HERE tick-exact
  timing, and the cooperative tick scheduler that replaces M2's
  pass model (respect drift explained, fixed point on the full
  canonical state). Movement/physics/traffic behaviour proper
  remains open under S6 and is not claimed.
- **M4 — Renderer completeness.** *(Landed 2026-12-05 —
  receipt: `receipts/M4-RECEIPT.md`; artifacts in
  `receipts/m4/`.)* Sprites, animation, lighting, HUD/text,
  camera: the Phase 2 tile layer extended to sprite fidelity
  over the M3 live world (byte-identical double runs; base
  layer byte-matches Phase 2 with all M4 layers off), ANIM
  and LGHT state machines with per-district traces, the
  brief_id→GXT text path, and the camera that populates the
  onscreen state POINT_ONSCREEN / IS_ITEM_ONSCREEN read.
  The DMA angle system is resolved from the scripting manual;
  the stored-sprite front edge, ped occupation→sprite
  identity, wreck→delta selection and the light/shade curves
  are carried UNKNOWN with their deciding evidence named.
- **M5 — Audio.** Bank playback model; announcer WAVs; device
  backend only on an operator decision.
- **M6 — Input & front-end.** *(Landed 2026-12-05 —
  receipt: `receipts/M6-RECEIPT.md`; artifacts in
  `receipts/m6/`.)* Keyboard/gamepad input mapping,
  menus as MMP compositions (Lesson 10: a mode is a
  manifest). The action vocabulary is PROVEN from the
  manager's control configuration (factory defaults
  UNKNOWN, bindings stated); the deterministic trace
  format drives the sim — a recorded walk releases a
  LOCATE wait end-to-end, input-owned conditions read
  trace-populated fields only, and all 42 compositions
  (30 MMP + 3 district + 9 bonus) load-test clean. The
  front-end state machine runs the full lifecycle
  Title → ModeSelect → LEVELSTART → play slice →
  FINISH_LEVEL → LevelFinished on a bonus composition.
  End-to-end horn gates stay UNKNOWN: every IS_CHAR_HORN
  conjunction in the corpus also requires an S6
  car-positioning conjunct (deciding evidence named in
  the receipt).
- **M7 — Differential campaign & closure.** *(Landed
  2026-12-05 — receipt: `receipts/M7-RECEIPT.md`; artifacts
  in `receipts/m7/`.)* Golden traces across all districts
  and missions regenerated with **zero divergences** (fixed
  points bil `0688ff88…`, ste `bd10541e…`, wil `7b08d475…`
  stand; m3_verify ALL PASS; render_m4 30/30 byte-identical;
  audio_verify ALL CHECKS PASS; m6_verify 21/21); the 42
  deferred-no-schema codes finally dispositioned (1 schema
  recovered — START_BONUS4; 41 closed UNKNOWN with deciding
  evidence named, `receipts/m7/M7-DISPOSITIONS.md`); the
  subsystem checklist re-verdicted row by row (§4 of the
  receipt). **Programme closed: GTA2 v1 VERIFIED-DONE —
  YES**, at the scope the receipt states. The gate for the
  next rebuild (Postal 2) is this verified closure.

## Programme status

**CLOSED, 2026-12-05.** All seven milestones landed; the
closure record is `receipts/M7-RECEIPT.md` (gate verdict:
GTA2 v1 VERIFIED-DONE — YES, at the scope stated there).
The UNKNOWNs that remain open are enumerated in the M7
receipt §3 with their deciding evidence; they are the
programme's honest residue, not unfinished work — each is
blocked on evidence that does not exist in the evidence
base, and each names what would decide it.

## Verification doctrine

- "Decoded means round-trips" (Lesson 13) applies to behaviour
  too: a subsystem is understood when the rebuild reproduces the
  documented/measured behaviour, not when it merely runs.
- Published specs drift; the corpus is the arbiter (Lesson 12).
  Every VM semantic in this tree cites its evidence — a DMA doc
  section, a Phase receipt, or a named corpus measurement. A
  semantic with no citation does not merge.
- Receipts live in `receipts/`, are generated by the runs they
  describe, and state their own limits (what was *not* verified
  is written down, per INV-2026-002's open-threads practice).

— Muse, 2026-12-05
