# M7 RECEIPT — Differential campaign & closure

Milestone M7 of DEC-2026-D6 (the GTA2 1-for-1 clean-room
rebuild). Charter: `../CHARTER.md` §M7 — *"Golden traces
across all districts and missions; the subsystem checklist
re-verdicted row by row; the programme closes only when no
row rests on an unexamined claim."*

Date: 2026-12-05. Verifier outputs:
`receipts/m7/audio_verify-output.txt`,
`receipts/m7/m6_verify-output.txt` (m3_verify and the
district runs print to stdout; their results are recorded
in §3 below). Final dispositions for the 42 deferred codes:
`receipts/m7/M7-DISPOSITIONS.md`. Regenerated adjudication:
`receipts/M7-ADJUDICATION.csv`.

---

## 1. The 42 deferred-no-schema codes — closed

At M3, 42 of the 450 SCR type codes were `deferred-no-schema`
(no Phase 2 payload schema; zero occurrences in the shipped
corpus of 109 programs / 43,769 records). M7 swept the
remaining evidence: T.M.'s published decompiler sources
(every layout, `LinkToFunc` binding and layout-macro entry),
DMA's *GTA2 Scripting Information* manual (structures
chapter + all 298 documented commands; Project Cerbera HTML
edition of DMA's Word documents, consulted 2026-12-05), the
Phase 3 v10.5 host handler census, and the Phase 2 schema
JSON (which covers 408 codes — the 42 are exactly its gap).

Result (full table with per-code evidence:
`receipts/m7/M7-DISPOSITIONS.md`):

- **Recovered (1):** 291 START_BONUS4 → SCR_START_BONUS
  (20 B), on T.M.'s published-but-commented-out
  `LinkToFunc(SCRCMD_START_BONUS4, read_START_BONUS)`
  ("havent been able to produce this command in SCR!").
  Schema added to the format layer
  (`../gta2/src/payloads.rs`; provenance in
  `../gta2/PROVENANCE.md`). Whether miss2 ever emits the
  code remains UNKNOWN — T.M. could not produce it and the
  corpus has none.
- **Closed UNKNOWN (41)**, in four evidenced classes:
  U1 unnamed/reserved enum slots (0–4, 447 MAX_COMMANDS —
  T.M.: "in case needed"); U2 source-language constructs
  that are never record types (FOR_LOOP — DMA: "This
  feature is not available and was never used" — DO_WHILE,
  WHILE, WHILE_EXEC, AND, OR, IF, THEN, ELSE, SET,
  FORWARD_DECLARE; their compiled forms are the proven
  IF_JUMP/GOTO/EXEC-block/S_IS_* machinery); U3 a source
  form the shipped compiler rejects (S_MINUS_I — T.M.:
  "wont compile!"); U4 real commands whose record layout
  was never published by any source in the evidence base
  (23 codes, incl. SEND_CAR_TO_BLOCK, ROAD_ON_OFF and
  SWITCH_GENERATOR3 with exact Phase 3 host handlers, and
  SAVE_RESPECT/RESTORE_RESPECT with the census's combined
  SAVE_RESTORE_RESPECT handler). For every U4 code the
  deciding evidence is named: a carrying corpus or a
  published layout for the specific code. Sibling layouts
  were **not** assigned by analogy — the one mapping the
  format's documenter himself published (291) was the one
  recovered.

Regenerated adjudication (`adjudicate.rs`, same Phase 2
census + Phase 3 handler inputs as M3) differs from
`receipts/M3-ADJUDICATION.csv` in exactly one row (291).
Counts at closure: genuine 75, genuine-record 69,
recorded-op 90, sim-genuine 50, structural 3,
specified-family 122, deferred-no-schema 41 — every one of
the 41 with its final UNKNOWN closure on record. **No code
is left in limbo.**

## 2. The differential campaign

Method (the fixed-point discipline of M1–M6): the rebuild's
canonical behaviour records — the district run JSONs and
PNGs in `receipts/run/`, the M4 render artifacts, the M5
audio artifacts, and the verifiers' own outputs — were
regenerated from scratch under the M7 code (which differs
from M6 code in exactly one place: the START_BONUS4 schema
in the format layer) and compared byte-for-byte against the
committed artifacts. Those committed artifacts are the
golden traces: canonical state traces whose semantics were
adjudicated code-by-code against the original's evidenced
behaviour at M2/M3 (43,769 records, every occurring code
classified and, for the genuine families, executed against
corpus-measured expectations). A byte difference anywhere
is a divergence; divergences are fixed at the mechanism or
recorded named and evidenced — never smoothed over.

Results — **zero divergences**:

| Campaign element | Result |
|---|---|
| District runs (bil/ste/wil mains + 67 missions + 42 mains census) regenerated | 11/11 artifacts byte-identical (5 JSON + 6 PNG) |
| Fixed-point state-trace hashes | bil `0688ff8830edfaa7`, ste `bd10541ed30a6bcb`, wil `7b08d475c28c3dd0` — unchanged, all converged |
| `m3_verify` (5 adversarial world-mutation scenarios) | ALL PASS |
| `render_m4` | 30/30 `receipts/m4/` artifacts byte-identical |
| `audio_verify` | ALL CHECKS PASS; `receipts/m5/summary.txt`, kh1 trace and both buffer WAVs byte-identical (summary MD5 `9754e751…` unchanged); buffer hashes `dcf2f93c…` / `2ad706b8…` match M5's recorded values |
| `m6_verify` | 21/21 PASS; PASS lines identical to M6's committed output; canonical state hash `ac66e158…` unchanged |
| `cargo test --offline` (engine + format crate) | all suites pass |
| Adjudication regeneration | 1-row diff vs M3 (code 291, §1) — the campaign's only change, proven behaviourally inert by every row above |

Process note (recorded, per the receipts discipline): the
first M7 verifier runs (debug builds) were interrupted
mid-run by a VM/session teardown that also cleared /tmp
(audio_verify had passed its A/B sections; m6_verify its
V1–V3 sections; neither wrote a final verdict). Both were
re-run from scratch as release builds, detached, logging
into `receipts/m7/`; the verdicts above are from those
complete runs. The interrupted partial output was discarded.

## 3. The carried seams — final verdicts

Every UNKNOWN carried into M7 was re-examined against the
full evidence base, including the DMA manual consulted
fresh at M7. None of the seams is decided by evidence that
exists; each closes UNKNOWN with its deciding evidence
named. Nothing was resolved by analogy or by silence.

1. **Tick wall-clock duration (from M3) — UNKNOWN.**
   DELAY/DELAY_HERE operands are pure tick counts (proven,
   tick-exact in the rebuild's scheduler). No evidence in
   the base converts ticks to seconds: the Phase 3 host
   account contains no timing function for the script
   scheduler. The manual's one time datum — a death flag
   "will remain TRUE for about 1 second (30 frames)" —
   prices *frames*, and no evidence identifies the
   scheduler tick with the frame period, so it does not
   decide the tick. Deciding evidence: runtime observation
   of the original (barred by the lab's static discipline)
   or the `ExecuteScriptThreads` body in gta2_re
   (study-only).
2. **Script sound type → SDT bank index (from M5) —
   UNKNOWN.** The scheduler takes the bank index as a
   parameter (the type==index hypothesis is what the
   verifiers exercise, labelled as such). Deciding
   evidence: the `InitSampleForType` table in gta2.exe or
   gta2_re's sound-type data (study-only).
3. **End-to-end horn gates (from M6) — UNKNOWN.** The
   input conjunct is proven (V4 audit: horn true exactly
   during the held window; horn alone correctly does not
   fire bil_re2's brief 3527). All 20 IS_CHAR_HORN sites
   (11 programs) are conjunctions that also require S6
   car-positioning conjuncts; the same holds for
   LOCATE_CHAR_BY_CAR end-to-end (62 sites). Deciding
   evidence: S6 car locomotion / char-objective movement.
4. **Factory default key bindings (from M6) — UNKNOWN.**
   The action vocabulary is PROVEN from the manager's
   control configuration; the shipped bindings are stated,
   remappable defaults. Deciding evidence: the manager's
   compiled `contdef` table or a first-run registry
   capture.
5. **Labelled INFERENCEs carried, unchanged:** play-type
   byte mapping 0=FOREVER / 1=INSTANT (M5); the positional
   gain/pan model (M5: gain = 100/(100+d²), pan linear
   clamp 16 blocks — a stated model, mechanisms proven);
   the rate-variation distribution shape (bound proven,
   uniform shape inferred, M5); SPECIAL → horn (M6);
   SWITCH_GENERATOR3/4 as the ammo-generator pair (M7,
   §1); the M3 readings (rect centre/half-extent, health
   scale 100, group hybrid semantics, MODEL_CHECK
   consume-on-read, IS_CAR_IN_BLOCK second operand
   UNKNOWN); locomotion STEP/radius as stated parameters
   (M6). Each stands labelled in its milestone receipt
   with its deciding evidence.
6. **S7 carried UNKNOWNs (from M4), unchanged:** stored-
   sprite front edge, ped occupation→sprite identity,
   wreck→delta-set selection, light falloff and lid-
   shading curves. Deciding evidence named in
   `receipts/M4-RECEIPT.md`.

## 4. Per-subsystem final verdicts (CHARTER checklist)

| # | Subsystem | Final verdict |
|---|---|---|
| S1 | Asset loading (STY/GMP/SCR/GXT/SDT/MMP) | **PROVEN** — format-layer corpus suite green; all districts, missions, bonus and MMP-bound assets load and cross-check against the Phase 1 census (M1, M6). |
| S2 | Map rendering (tiles, faces, lighting, rotation/flip) | **PROVEN** at overview/region fidelity (M1); superseded in depth by S7. |
| S3 | SCR VM — declaration execution | **PROVEN** — all declaration families execute via the proven payload schemas across all 109 programs (M1–M3). |
| S4 | SCR VM — control core | **PROVEN** — counters, integer conditions, IF_JUMP/GOTO/NOT, LEVELSTART/LEVELEND, tick-exact DELAY semantics (M1–M3). |
| S5 | SCR VM — full semantics | **PROVEN at corpus scope** — all 450 codes carry a final disposition (§1): 287 occur and are adjudicated (244 genuine/sim/recorded families execute or evaluate genuinely; the rest are recorded/structural with proven effects); 122 further codes are specified-family from published layouts; 41 close UNKNOWN with deciding evidence named — they occur in no shipped script, so no shipped behaviour rests on them. GOSUB/RETURN, WHILE_EXEC (EXEC-block form), mission composition into the global index space: proven (M2/M3). |
| S6 | World simulation | **PARTIAL — the script-visible layer is PROVEN; behaviour beyond it is UNKNOWN, never claimed.** Proven: the world state the 50 sim-condition codes read, the cooperative tick scheduler, deterministic fixed point on the full canonical state (M3). UNKNOWN (deciding evidence: Phase-3-class host behaviour evidence or runtime observation, both outside the evidence base): ped/traffic behaviour, car physics, route-graph traversal as behaviour, char-objective movement — the last is also the deciding evidence for the horn gates (§3.3). |
| S7 | Full renderer | **PROVEN at M4 scope** — sprite-fidelity renders of the live world in all 3 districts (byte-identical double runs; base layer byte-matches Phase 2), ANIM/LGHT state machines, GXT text path, camera-populated onscreen state, DMA angle system resolved. Four rendering details carried UNKNOWN with deciding evidence named (§3.6). |
| S8 | Audio | **PROVEN at M5 scope** — sample-accurate decode (978/978 records; 97/97 vocal files), bank mechanics (field4/5/6 resolved), script-emitter event model verified headless. Carried: type→bank-index UNKNOWN (§3.2); gain/pan curves and play-type mapping labelled INFERENCE; the announcer vocal event implemented but never observed in a trace (0 vocal events corpus-wide); device output UNKNOWN, operator-gated, not attempted. |
| S9 | Game loop & level lifecycle | **PROVEN at M6 scope** — lifecycle Title → ModeSelect → LEVELSTART → play → FINISH_LEVEL → LevelFinished runs on compositions; all 42 compositions (30 MMP + 3 district + 9 bonus) load-tested; score/respect/mission-flow state is the M3-proven canonical state the lifecycle drives. The depth limit is S6's: scripted play slices exercise the lifecycle against the script-visible world, not against unproven movement behaviour. |
| S10 | Multiplayer (networked) | **EXCLUDED by operator ruling** (charter decision, recorded — not a failure and not an UNKNOWN): no protocol captures exist; MMP compositions are in scope under S9 and proven there. |

## 5. The closure statement — what "1-for-1" covers

The rebuild is a 1-for-1 native Rust recreation of GTA2
**at the scope the evidence enumerates**: every asset
format the game ships (S1), the map and sprite renderers
(S2/S7), the complete script system as shipped — all 109
programs, every occurring command genuinely executed or
evaluated, every non-occurring code finally dispositioned
(S3/S4/S5) — the script-visible world simulation with a
deterministic fixed point (S6, proven layer), the audio
decode and playback model (S8), and the game loop,
lifecycle and map compositions (S9). Behaviour the
evidence cannot enumerate — S6's movement/physics/traffic
behaviour, four S7 rendering details, the §3 seams — is
recorded UNKNOWN with its deciding evidence named, and
networked multiplayer is excluded by the operator's
ruling (S10). No row of the checklist rests on an
unexamined claim; every claim in this record is PROVEN,
DISPROVEN, UNKNOWN-with-deciding-evidence, a labelled
INFERENCE, or excluded-by-ruling.

**Gate verdict: GTA2 v1 VERIFIED-DONE — YES**, at the
scope stated above. The differential campaign is green
end-to-end (§2), the deferred-code limbo is closed (§1),
and the subsystem checklist is fully verdicted (§4).
Under the REA queue discipline, this verified closure is
the gate for the next rebuild: **Postal 2 may fire.**

## 6. Backup Run 7

Executed as part of this closure per `../BACKUP.md`
(GitHub tree MATCH + Drive binary/receipts MD5-verified);
the measured record of the run is BACKUP.md's Run 7 log
entry.

— Muse, 2026-12-05
