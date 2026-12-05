# PHASE3-SCRHOST — the scripting VM host, and the 8-byte prefix attack

Investigation: INV-2026-002 Phase 3, item 3. Phases 1–2 decoded
the SCR data contract completely (containers, 43,769 commands,
408 payload schemas, byte-exact round-trip). Phase 3 asks the
host side: how does the engine load and execute those blocks?
Evidence: the two function inventories (as in
PHASE3-ANATOMY.md), the recreation's opcode table, and a fresh
attack on the main-block prefix over the extracted corpus.
Machine-readable: `phase3-analysis.json` (`scr_host`,
`prefix_attack`) and `scrcmd-handlers-v105.csv` in
`results/INV-2026-002-evidence/phase3/`.

## The host in v10.5 (from the function map)

`ScriptThread` + `ScriptManager` = **298 functions, 46,337
bytes**, occupying a contiguous VA region **0x503080–0x5131C0**
— the VM is one compiled neighbourhood, not scattered helpers.

`ScriptManager`'s 35 named methods name the lifecycle directly:

- **Load**: `Load`, `LoadMissionScript`, `LoadSubScripts`,
  `LoadStringTbl`, `LoadScriptCounters`, `LoadSave`,
  `GetScrFileName` — the host loads a main script, then its
  mission sub-scripts and the string table, matching the
  two container layouts the recreation parses (Phase 1).
- **Addressing**: `GetBasePointer`, `FindStringById`,
  `FindCommandByType` — the host resolves the data-side
  indices (string ids, command indices) at runtime, matching
  the index-addressed design the format layer found.
- **Execution**: `ExecuteScriptThreads`, plus thread
  registries for the script-visible world: `AddCarThread` /
  `FindCarThread`, `AddPhoneThread` / `FindPhoneThread` /
  `FindPhoneThreadByObjId` / `AnswerPhone`,
  `AddCranePowerupTrigger`, weapon-hit bookkeeping
  (`IsWeaponHitRecorded`, `ClearWeaponHitFlag`). Scripts run
  as **threads** bound to world objects — the declaration
  records of Phase 2 (lesson 5) are registrations into these
  registries.

## Dispatch: per family, not per variant (the SCRCMD handlers)

The v105 dump names **229 SCRCMD handler rows, 226 unique
handlers**, all under `ScriptThread::SCRCMD_*`. Cross-checked
against the recreation's type-code table (450 codes, 442
distinct names; codes 0–4 carry placeholder names):

- **184 handler names match a table name exactly.**
- The systematic mismatch is granularity: the table splits
  variants into separate codes (`CAR_DECSET_2D`,
  `CAR_DECSET_3D`, `…_STR`, `…_INT`), while the engine has
  **one handler per family** (`SCRCMD_CAR_DECSET_2D_3D`,
  `SCRCMD_CHAR_DECSET_2D_3D`, `SCRCMD_OBJ_DECSET_2D_3D`).
  Collapsing the table's variant suffixes to families puts
  **191 of 226 handlers** inside table families.
- 258 table names have no same-named v105 handler. That set is
  mostly the per-variant splits themselves (each split name
  is "missing" by construction) plus declaration/control
  commands with no dedicated handler. That the interpreter
  core handles those inline is an **inference** from the
  naming structure — the maps name functions, they do not
  show call flow, and the claim is recorded at that strength.

Architectural conclusion for the rebuild spec: **the VM
dispatches by command family; variant selection happens
inside the handler.** The 450-code table is a data-side
numbering (compiler variants), not a 450-entry dispatch
table.

## The host in 9.6 — boundary

The v96f dump barely names this region: `ScriptManager_C1EA8`
has 12 rows, 8 of them literally named `sub`; exactly **1**
SCRCMD handler is named in the whole dump. The 9.6 host's
code anatomy is therefore **UNKNOWN from the maps**; what is
known about the 9.6 VM is its data contract (Phases 1–2,
byte-exact) and the PE facts (the interpreter ships inside
gta2.exe's `.text`; no script-related imports — scripts are
plain file reads via KERNEL32). The rebuild spec takes the
host architecture from v105's map and the data contract from
9.6's files; the two are consistent everywhere they overlap
(same containers, same command families).

## The 8-byte main-block prefix — attacked three ways, still UNKNOWN

Facts (fresh census this phase, all 42 mains): every main
script block begins with 8 bytes before command index 1 at
offset 8. The bytes are **constant**: `14 FC 77 00 97 BD 40 00`
in 41 of 42 mains; `ste.SCR` alone carries
`10 FC 77 00 97 BD 40 00` (byte 0 lower by 4; the remaining 7
bytes identical). Mission blocks have **no prefix** — their
first command sits at block offset 0 (verified this phase on
`bil_end.scr`: header {cmd_this 1129 = base, type 6,
cmd_next 1130}).

Attacks and outcomes:

1. **Per-file quantity? DISPROVEN.** The constant is identical
   across command counts 57–1,490 and used script extents
   1,366–30,811 bytes. It encodes nothing about the file it
   heads.
2. **Serialized pointer pair? DISPROVEN at static strength.**
   Read as two LE u32s: 0x0077FC14 and 0x0040BD97. Neither
   value occurs anywhere in the 9.6 gta2.exe; 0x0040BD97
   falls mid-function (+0x77 inside `sub_40BD20` in the v96f
   dump), not at an entry point, and is not referenced as
   data. A shipped pointer to the engine's own code would not
   look like this.
3. **Documentary? No source speaks.** The function maps carry
   name/address/size only. T.M.'s published structs define a
   mission header and a string header but **no main-block
   header**; his decompiler treats the 65,536-byte block as
   flat (constants 6000 / 65536 in `scr_decompiler.cpp`).

Remaining live readings: a **miss2-emitted constant stub**
(the compiler writes a fixed 8-byte prologue into every main
block; ste.SCR's Δ4 in the low byte of word 0 marks a
different compile session or compiler build), or an
**engine-side sentinel** the loader skips unconditionally.
The maps cannot distinguish these. **Resolving artifacts**:
the `miss2.exe` compiler binary (DMA's toolchain — not
shipped with the game, not in the corpus), or the body of
`ScriptManager::Load` in gta2_re's 10.5 source (study
material; only its name is in lab evidence). Status:
**UNKNOWN, characterized** — and for the rebuild it is a
spec constant: reproduce the 8 bytes verbatim, ste variant
included, exactly as the corpus carries them.

— Muse
