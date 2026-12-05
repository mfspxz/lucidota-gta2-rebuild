# M7 — Final dispositions for the 42 deferred-no-schema SCR codes

Generated as part of the M7 closure (receipts/M7-RECEIPT.md).
At M3, 42 of the 450 SCR type codes carried the disposition
`deferred-no-schema`: no Phase 2 payload schema and zero
occurrences in the shipped corpus (109 programs, 43,769
records). M7's charter duty: a final disposition for each — a
recovered schema from remaining evidence, or closure as UNKNOWN
with the deciding evidence named. No code left in limbo.

## Evidence swept at M7 (2026-12-05)

1. The shipped corpus itself (INV-2026-002 Phase 2 census):
   0 occurrences for every code below.
2. T.M.'s published decompiler sources (`scr_commands.h`,
   `scr_structs.h`, `scr_functions.h`, `scr_helperfuncs.h` —
   INV-2026-002 Phase 2 reference set): every layout struct,
   `LinkToFunc` binding (incl. commented-out bindings) and
   `*_LAYOUT` macro entry was checked for all 42 names.
3. DMA Design, *GTA2 Scripting Information* (1998/99) — the
   publisher's own scripting manual, consulted in the Project
   Cerbera HTML edition of DMA's Word documents
   (projectcerbera.com/gta/2/tutorials/scripting, 2026-12-05):
   the "Mission Language Structures" chapter and all 298
   documented commands were checked for each name/form.
4. The Phase 3 v10.5 host handler census
   (`scrcmd-handlers-v105.csv`, study-only function map):
   exact-name handler presence for each code.
5. The Phase 2 schema JSON: no entry exists for any of the 42
   (408 of 450 codes covered; the 42 are exactly the gap).

## Result

- **Recovered: 1** (291 START_BONUS4 — schema added to the
  format layer; regenerated adjudication:
  `receipts/M7-ADJUDICATION.csv`, deferred count 42 → 41).
- **Closed UNKNOWN: 41**, in four classes below. "Closed" means:
  the rebuild's claim for the code is final — it is not a
  record type the rebuild must implement, or its record layout
  is unrecovered — and the evidence that would decide it is
  named in each case. The uniform deciding evidence for a
  layout is a *carrying corpus* (any miss2-compiled .scr
  containing the code: the layout then falls out of the
  pointer-stream walk, the same way M2 recovered every
  occurring code) or a published layout of T.M.'s class for
  the specific code. Neither exists in the evidence base.

### Recovered

| Code | Name | Disposition |
|---|---|---|
| 291 | START_BONUS4 | **Schema recovered: SCR_START_BONUS, 20 bytes** — the format's own documenter published the binding `LinkToFunc(SCRCMD_START_BONUS4, read_START_BONUS)` in `scr_functions.h`, commented out with his note "havent been able to produce this command in SCR!". The mapping is T.M.'s published assertion; only its *exercise* is unobserved. Added to `../gta2/src/payloads.rs` (provenance recorded in `../gta2/PROVENANCE.md`); the engine's `is_record` name set already carried START_BONUS4. New adjudication label: `specified-family (genuine-record)`. Whether miss2 ever emits the code remains UNKNOWN (T.M. could not produce it; 0 corpus occurrences). |

### Class U1 — unnamed / reserved enum slots (6) — closed UNKNOWN

| Code | Name | Basis |
|---|---|---|
| 0 | — | No name in DMA's 298-command set or T.M.'s table (`SCRCMD_0`; his only remark: "this seems to be FORWARD command, the end of IF and some other random crap" — speculation about compiler internals, not a command). |
| 1 | — | `SCRCMD_1`, unnamed. |
| 2 | — | `SCRCMD_2`, unnamed. |
| 3 | — | `SCRCMD_3`, unnamed. |
| 4 | — | `SCRCMD_4`, unnamed. |
| 447 | MAX_COMMANDS | T.M.'s table entry carries his comment "in case needed" — the enum's count sentinel, positioned after the last real command (446). |

Deciding evidence (all six): the miss2 compiler's own
enum/codegen table. The compiler is not among the evidence;
the shipped corpus contains none of them in 43,769 records.

### Class U2 — source-language constructs, never record types (11) — closed UNKNOWN as record types

The DMA manual treats every one of these as *source syntax*
(the "Mission Language Structures" chapter, or the expression /
SET COUNTER sections), not as one of the 298 commands. Their
compiled forms are proven corpus codes, implemented and
verified at M2/M3: IF/THEN/ELSE/AND/OR/NOT compile to IF_JUMP
(98) with its and/or operator fields and not_invert flag plus
GOTO (77) block-exit jumps; WHILE compiles to IF_JUMP
back-edges; WHILE_EXEC compiles to the START_EXEC/STOP_EXEC
(63/64) thread-block machinery (T.M. on STOP_EXEC: "something
to do with WHILE_EXEC perhaps"); SET compiles to the S_IS_*
assignment family; FORWARD_DECLARE is the `FORWARD name:`
declaration syntax whose compiled trace is the base script's
pointer table (the manual's Multi Scripts section and bonus
examples use it as source syntax only).

| Code | Name | Manual evidence |
|---|---|---|
| 65 | FOR_LOOP | "FOR Loops — (This feature is not available and was never used.)" DMA's own words: the shipped compiler/game never implemented it. |
| 66 | DO_WHILE | Structure chapter: `DO … WHILE_TRUE (expression)` — source form only. |
| 69 | WHILE | Structure chapter: `WHILE (expression) … ENDWHILE` — source form only. |
| 70 | WHILE_EXEC | Structure chapter: same-frame block execution — the source construct the EXEC block implements. |
| 72 | AND | Expressions section: an operator inside IF conditions. |
| 73 | OR | Expressions section: an operator inside IF conditions. |
| 74 | IF | Structure chapter: `IF (…) THEN (…) ENDIF` — source form only. |
| 75 | THEN | Structure keyword of the IF form. |
| 76 | ELSE | Structure keyword of the IF/ELSE form. |
| 85 | SET | "SET COUNTER" section: `SET counter = value/counter/expression` — source syntax for the S_IS_* family. |
| 99 | FORWARD_DECLARE | `FORWARD name:` declaration syntax (manual examples; Multi Scripts §). |

Deciding evidence (all eleven): a miss2-compiled .scr
emitting any of them as a record in the pointer stream. None
exists in the 109-program corpus; the manual's account of the
language leaves no record form for them.

### Class U3 — source form the shipped compiler rejects (1) — closed UNKNOWN

| Code | Name | Basis |
|---|---|---|
| 82 | S_MINUS_I | T.M.'s published source carries the note "(note: S_MINUS_I wont compile!)" on this entry, and — consistently — publishes TWO_PARAMS layouts for all five sibling arithmetic forms (S_PLUS_I, I_PLUS_S, I_MINUS_S, S_PLUS_S, S_MINUS_S) but none for S_MINUS_I. |

Deciding evidence: a compiled record — barred, per the
published source, by the compiler's own rejection.

### Class U4 — real commands, record layout never published (23) — closed UNKNOWN

These are genuine commands of the language: DMA's manual
documents the source form, and/or the Phase 3 census shows
the v10.5 host dispatching the code. What was never
published — by DMA, by T.M., or by any source in the
evidence base — is the compiled record layout, and the
shipped corpus never exercises any of them (0 occurrences
each), so the M2 corpus-recovery route is also closed.
Assigning a sibling's layout by analogy is exactly the
uncited semantic the programme's doctrine forbids; the one
case where the format's documenter himself published the
mapping (291, above) was recovered, and the rest close here.

| Code | Name | Evidence of existence | Why no schema |
|---|---|---|---|
| 22 | COUNTER_SET | Manual: `COUNTER name = value` declaration form | All 1,430 corpus counter declarations are code 21 (COUNTER); T.M. publishes no layout for 22. (Its saved-counter analogue COUNTER_SET_SAVE, 276, does carry TWO_PARAMS and occurs ×364 — analogy noted, not merged.) |
| 53 | CREATE_CONVEYOR_2D | T.M.'s compiler table only | No source form in the manual (CONVEYOR exists only as a declaration, compiling to 25–27); no T.M. layout or link. |
| 54 | CREATE_CONVEYOR_3D | T.M.'s compiler table only | As 53. |
| 55 | CREATE_GENERATOR_2D | T.M.'s compiler table only | No source form in the manual (GENERATOR declarations compile to 28–32); no T.M. layout or link. |
| 56 | CREATE_GENERATOR_3D | T.M.'s compiler table only | As 55. |
| 57 | CREATE_DESTRUCTOR_2D | Manual: `name = CREATE_DESTRUCTOR (X,Y) (width,height)` — "Creates a destructor mid-game" | T.M. publishes the DESTRUCTOR declare layout (SCR_DESTRUCTOR, codes 33–35) but no layout/link for the mid-game create codes; DMA heads the manual entry "(crashes the game)". |
| 58 | CREATE_DESTRUCTOR_3D | Manual: `(X,Y,Z)` form | As 57. |
| 169 | SEND_CAR_TO_BLOCK | Phase 3 census: exact host handler 0x50bb80, 74 B | Absent from the manual entirely (its worked example uses SEND_PED_TO_BLOCK, a different command); no T.M. layout. |
| 172 | PLAY_SOUND | T.M.'s compiler table only | Absent from the manual; the documented sound forms are carried by SOUND (326), SOUND_DECSET (327), CREATE_SOUND (328), all genuine. No T.M. layout. |
| 181 | ROAD_ON_OFF | Phase 3 census: exact host handler 0x50cb20, 75 B; manual: `SWITCH_ROAD ON/OFF (X,Y,Z)` | One compiled code serves both source forms; no T.M. layout published. |
| 204 | LAST_WEAPON_HIT | T.M.'s compiler table only | No manual command of this name (the weapon-hit family is documented as CHECK_*/STORE_* forms carried by other codes); no T.M. layout. |
| 225 | SET_CHAR_RESPECT | T.M.'s compiler table only | The manual's respect writes are CHANGE_GANG_CHAR_RESPECT / _AND_UPDATE (their own codes); no SET_CHAR_RESPECT form, no T.M. layout. |
| 295 | SET_STATION_4 | T.M.'s compiler table only | The manual documents exactly two SET_STATION_INFO forms — with counts (→ SET_STATION 285, genuine ×44) and NO_TRAIN (→ SET_EMPTY_STATION 286, genuine ×2). No third/fourth form, no T.M. layout. |
| 296 | SET_STATION_3 | T.M.'s compiler table only | As 295. |
| 297 | SET_STATION_2 | T.M.'s compiler table only | As 295. |
| 298 | SET_STATION_1 | T.M.'s compiler table only | As 295. |
| 314 | IS_ALARM_RINGING | T.M.'s compiler table only | The manual documents GIVE_CAR_ALARM only; no query form, no T.M. layout. |
| 322 | SET_GANG_INFO2 | T.M.'s compiler table only | The manual documents one SET_GANG_INFO form (→ SET_GANG_INFO1 223, genuine ×15, SCR_SET_GANG_INFO); T.M. links only code 223. |
| 323 | MAP_ZONE2 | T.M.'s compiler table only | The manual documents two MAP_ZONE forms (declare → MAP_ZONE1 101; set → MAP_ZONE_SET 102, both genuine); T.M. links only 101/102. |
| 351 | SWITCH_GENERATOR3 | Phase 3 census: exact host handler 0x50cd30, 128 B | T.M. publishes TWO_PARAMS layouts for SWITCH_GENERATOR1 (268: name, ON/OFF) and SWITCH_GENERATOR2 (269: name, count) only. INFERENCE (labelled, not merged): 351/352 are the corresponding pair for ammo generators (cf. T.M.'s ammo/normal split in the GENERATOR_DECSET comments). |
| 352 | SWITCH_GENERATOR4 | Family pair to 351 (Phase 2/3 family match to SWITCH_GENERATOR1) | As 351. |
| 445 | SAVE_RESPECT | Phase 3 census: one combined SAVE_RESTORE_RESPECT handler, 0x510780, 195 B | Absent from the manual (its persistence commands are SAVE_GAME and SAVED_COUNTER); no T.M. layout for either code. |
| 446 | RESTORE_RESPECT | Same combined host handler as 445 | As 445. |

Deciding evidence (all 23): a carrying corpus or a published
layout for the specific code, as above.

## Net effect on the adjudication

`receipts/M7-ADJUDICATION.csv` (regenerated by
`engine/src/bin/adjudicate.rs` from the same Phase 2 census +
Phase 3 handler inputs as M3's table) differs from
`receipts/M3-ADJUDICATION.csv` in exactly one row — code 291.
Disposition counts at closure: genuine 75, genuine-record 69,
recorded-op 90, sim-genuine 50, structural 3, specified-family
122 (was 121), deferred-no-schema 41 (was 42) — and all 41
remaining deferred codes carry their final UNKNOWN closure
in this file. No code is left in limbo.

— Muse, 2026-12-05
