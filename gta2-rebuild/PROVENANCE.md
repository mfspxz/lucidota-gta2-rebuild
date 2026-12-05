# PROVENANCE — GTA2 1-for-1 clean-room rebuild

This rebuild is ours only because it is genuinely clean-room. The
rules of the format layer (../gta2/PROVENANCE.md) carry over in
full; this file records what *this* tree's knowledge came from.

1. **Spec first, code second.** Behaviour is specified from the
   sources below, then implemented from the spec.
2. **gta2_re (CriminalRETeam) has NO licence.** Its documentation
   and function-status maps may be read for *what exists*; its
   code and decompiled source are never copied or lifted.
3. **reG2 is AGPL-3.0+.** Study-only. No code copied.
4. **opengta2 is MIT.** Usable with attribution (see the format
   layer's PROVENANCE.md). Cross-checks only; the code here is an
   independent implementation.
5. **The T.M./Valps decompiler** carries T.M.'s custom licence
   (free use excluding commercial applications; attribution
   required). Its published format documentation and factual
   command tables are format evidence; its code is not copied.
6. **The game binary and its assets never leave the lab machine
   and are never redistributed.** This tree contains no Rockstar
   assets. The engine reads the operator's own copy of the game
   data at runtime, read-only, via `GTA2_GAME_DIR`.

## Per-module source of knowledge

| Module | Knowledge source | Licence posture |
|---|---|---|
| Data layer (path dep `../gta2`) | Per its own PROVENANCE.md: DMA's published GBH Style/Map/Scripting documents, T.M.'s published SCR facts (attributed), the lab's own corpus analysis, opengta2 (MIT) cross-checks | MIT (estate-authored) |
| `engine/src/district.rs` (asset bundle loading) | File inventory of the operator's extracted Classics tree (Phase 1 census, INV-2026-002 A4): per district one .sty/.gmp/.scr + Audio/<district>.sdt/.raw; .gxt text tables shared per language | Own analysis of the operator's copy |
| `engine/src/vm.rs` (SCR VM host) | Command record structure and payload schemas from the format layer (DMA Scripting Information + T.M. published structs, adjudicated against the corpus in PHASE2-SCR). Thread model — `cmd_next` as the compiled successor link, LEVELEND `cmd_next` = 65535 as the thread terminator — established by the M1 flow probe of bil.scr (indices 977–1128 read directly from the operator's copy, 2026-12-05) and consistent with T.M.'s published SCR_CMD_HEADER semantics. M2 additions, each from the operator's own corpus or the lab's Phase 3 evidence: (a) condition evaluation is a per-thread flag — conditions set/combine into it, NOT flips it, IF_JUMP branches on it, groups combine per the consuming IF_JUMP's `or_logical_operator` field — read from the compiled short-circuit chains in bil_ke2.scr (#1152–1161) and bil_end.scr (#1213–1222); (b) function-body extent runs to the next THREAD_DECLARE*/FUNCTION header, not the first RETURN (wil.scr body at #1117, mid-body RETURN at #1120); (c) LAUNCH_MISSION's operand is a string id resolved through the main script's string table to a type-21 mission filename (bil #1083, ste #551, wil #822/#1125, read from the corpus string tables), matching Phase 3's ScriptManager::FindStringById / LoadMissionScript account in ../gta2/receipts/PHASE3-SCRHOST.md; (d) START_EXEC/STOP_EXEC thread blocks, THREAD_DECLARE* registration, ENABLE/DISABLE_THREAD by declare-record index (wil.scr #1123) — corpus structure + Phase 3's ScriptThread/ScriptManager registry account; (e) per-family operand conventions measured from the corpus (respect family, SWITCH_GENERATOR state word, S_IS_S_* operand roles, GET_SCORE/ADD_MULTIPLIER player-index convention) — samples in receipts/M2-RECEIPT.md | DMA docs + T.M. published facts (attributed) + Phase 3 lab evidence + own corpus measurement |
| `engine/src/world.rs` (world state) | Entity placement = the declaration records themselves (Lesson 5: scripts are a database first). Spawn coordinates decoded through the format layer's proven payload schemas (pos.x/pos.y/pos.z, SCR_f raw). M2 state (score multiplier, wanted level, lives, respect map, gang/phone/thread registries, door/generator/crane/station state, saved counters, declaration + operation logs) is exactly the state the SCR command set adjudicates over, per the per-code dispositions in receipts/M2-ADJUDICATION.csv | Own design over proven format facts |
| `engine/src/bin/scr_probe*.rs`, `statediff.rs`, `adjudicate.rs` (lab tooling) | Own analysis tools over the operator's corpus: disassembly windows, operand sampling, pass-to-pass state diffing, and the adjudication-table generator (driven by the Phase 2 census + Phase 3 handler inventory in ../../results/INV-2026-002-evidence/) | Own work |
| `engine/src/render_headless.rs` | The format layer's Phase 2 renderer (`gta2::render`), consumed unchanged | DMA docs + MIT cross-check (per format layer) |
| `engine/src/sha256.rs` | FIPS 180-4 SHA-256, implemented from the standard; verified against `sha256sum` on this tree's own receipt artifacts | Public standard |

## Dependencies

None beyond the Rust standard library and the estate's own
format-layer crate. Any future external crate requires a
demonstrated necessity recorded here before it is added.

## Attribution

- opengta2 — © ikkentim and contributors, MIT licence.
  https://github.com/ikkentim/opengta2
- SCR format documentation and the SCRCMD table — © T.M. (Epic
  GTA2 Script Decompiler, 2011) and Valps (2024 completion).
- GBH format documents — © 1997–1999 DMA Design Ltd, published
  by DMA and revised/hosted by gtamp.com.
- Grand Theft Auto 2, its code, art and data — © DMA Design /
  Rockstar Games. Not included in this tree, in whole or in part.

## What is NOT in this tree

- No Rockstar/DMA code, art, audio, text or data files.
- No code from gta2_re (unlicensed) or reG2 (AGPL-3.0+).
- No code from the T.M./Valps decompiler; only its published
  format facts, attributed above.
