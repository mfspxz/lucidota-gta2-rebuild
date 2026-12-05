# PROVENANCE — GTA2 clean-room recreation, format layer

This recreation is ours only because it is genuinely clean-room. Every
module below names where its knowledge came from. The rules, restated
for every future lane that touches this tree:

1. **Spec first, code second.** Behaviour and formats are specified
   from the sources in the table, then implemented from the spec.
2. **gta2_re (CriminalRETeam) has NO licence.** Its documentation and
   function-status maps may be read for *what exists*; its code and
   decompiled source are never copied or lifted into this tree.
3. **reG2 is AGPL-3.0+.** Study-only. No code is copied unless the
   operator explicitly accepts AGPL for the result (he has not).
4. **opengta2 is MIT.** Usable with attribution (below). Consulted for
   the SCR container layout and the CMAP/DMAP column-entry count rule;
   the Rust code here is an independent implementation from the DMA
   specifications, cross-checked against it.
5. **The T.M./Valps SCR decompiler** carries T.M.'s custom licence
   (free use excluding commercial applications; attribution required).
   Its *published format documentation* (SCR_CMD_HEADER, the strings
   array, the mission header struct) and its factual command-code table
   are used as format evidence; its code is not copied.
6. **The acquired game binary and its assets never leave the lab
   machine and are never redistributed.** This recreation ships no
   Rockstar assets — placeholder/self-made assets only, in formats
   compatible with the parsers here. The parsers read the operator's
   own copy of the game data as test fixtures, read-only, on-machine.

## Per-module source of knowledge

| Module | Knowledge source | Licence posture |
|---|---|---|
| `src/sty.rs` (STY/GBST) | DMA Design, *GBH Style Format* v4.6 (1999-11-16), rev. 4.7 notes (gtamp.com, Nov 2026): header, chunk container, palette_index, palette_base, sprite_entry, sprite_base, delta_entry, font_base, car_info, object_info, recycling list, SPEC lists | DMA's own published documentation |
| `src/gmp.rs` (GMP/GBMP) | DMA Design, *GBH Map Format* v8.2 (1999-08-18), rev. 8.3 notes (gtamp.com): block_info, CMAP/DMAP compression, zones, map objects, PSX table, tile animations, lights | DMA's own published documentation |
| CMAP/DMAP column entry count = `height - offset` | DMA spec §4 prose ("blockd[0] storing the block at z=offset") — confirmed against opengta2's working MapReader (MIT, ikkentim/opengta2) after the spec's struct comment ("see height") proved ambiguous against the real files | DMA doc + MIT prior art cross-check |
| `src/scr.rs` (SCR containers) | Container layouts established by the lab's own static analysis of the extracted corpus (INV-2026-002 Phase 1) and verified by exact byte accounting on all 109 files; consistent with opengta2's ScriptParser (MIT) for the main layout and T.M.'s SCR_MISSION_HEADER for the mission layout | Own analysis + DMA/T.M. published docs + MIT cross-check |
| SCR command records | T.M., published SCR documentation (gtamp.com): SCR_CMD_HEADER {cmd_this, type, cmd_next, return_value}; strings-array format (entry {u32 id, u32 type, u8 len, bytes}, types 10/17/21) | T.M.'s published documentation (custom licence, attribution here) |
| `src/opcodes.rs` (type-code → name table) | Factual format data: DMA's 298-command scripting set (*GTA2 Scripting Information*, 1998/99) as enumerated in T.M.'s published SCRCMD table (Valps/gta2-tm-scr-decompiler v1.0.1, `scr_commands.h`); 450 type codes including compiler variants | Factual data (command codes/names), cross-checked, no code copied |
| `src/gxt.rs` (GXT/GBLx) | The lab's own static analysis of the extracted corpus (GBL + language byte; TKEY 12-byte entries {u32 offset, 8-byte key}; TDAT UTF-16LE NUL-terminated strings) | Own analysis |
| `src/sdt.rs` (SDT/RAW) | The lab's own static analysis of the extracted corpus (INV-2026-002 Phase 2): 24-byte records {u32 raw_offset, u32 size, u32 sample_rate, u32 field4 (semantics UNKNOWN), u32 field5 (semantics UNKNOWN), u32 0xFFFFFFFF}; records tile the paired RAW exactly; PCM mono — 16-bit signed LE, except 5500 Hz records which are 8-bit unsigned — established by per-record waveform-continuity statistics over all 978 records in 4 banks | Own analysis |
| `src/rgen.rs` (RGEN junction list) | DMA Design, *GBH Map Format* v8.2 §10 (rev. 8.3 notes, gtamp.com) for the chunk's purpose, field order and segment struct; record sizes, capacities (545×3), the 2-byte link encoding and the sentinel were established by the lab's own static analysis of the extracted corpus (INV-2026-002 Phase 2), which **corrects** the spec/opengta2 21-byte junction layout against the released files | DMA's own published documentation + own analysis; opengta2 (MIT) consulted and found inaccurate on this chunk |
| `src/payloads.rs` + `src/disasm.rs` (SCR payloads) | Field layouts published in T.M.'s decompiler sources (`scr_structs.h`, `scr_functions.h`, `scr_commands.h`, incl. the LAYOUT macro families in `scr_helperfuncs.h`), extracted mechanically and adjudicated against the shipped corpus: schema sizes agree with all 43,769 records; 10 corpus-adjudicated overrides are recorded in receipts/PHASE2-SCR.md (the corpus won every conflict). **M7 addition (2026-12-05):** code 291 START_BONUS4 carries the SCR_START_BONUS layout on the basis of T.M.'s published-but-commented-out `LinkToFunc(SCRCMD_START_BONUS4, read_START_BONUS)` in `scr_functions.h` ("havent been able to produce this command in SCR!") — recovered as specified-family, never observed in any corpus; full adjudication in the rebuild's receipts/M7-RECEIPT.md | T.M.'s published format facts (custom non-commercial licence, attribution here); no code copied |
| `src/render.rs` (STY/GMP pixels) | Tile page layout (256×256 pages, 16 tiles per page) and palette resolution (PALX → physical palette, entry-major BGRA pages) per DMA's GBH Style Format §3 as implemented by opengta2 (MIT, attributed); face-word bit layout from the DMA GMP spec's block_info, cross-checked against the SCR CHANGE_BLOCK bitfields; validated by internal consistency only (no reference captures exist for this build) | DMA doc + MIT prior art |
| `src/edit.rs` (GMP EDIT chunk) | The lab's own static analysis of the 17 shipped EDIT chunks (INV-2026-002 Phase 2): header rectangle, two u32 save timestamps (Sep–Oct 1999), optional THSR flagged-cell tail — all proven; the fixed 1,024-byte body's internal encoding remains UNKNOWN and is carried verbatim | Own analysis |
| Overlay extractor (`sandbox/tools/inv2026_002_overlay_extract.py`, lab-side) | Format established from the lab's own evidence in the acquired installer; the record-stream shape was corroborated by the winrecomp project's published tooling approach (almost-drowned-rat/Grand-Theft-Auto-2-Recompiled v1.2.1) | Own implementation from own evidence |

## Attribution

- opengta2 — © ikkentim and contributors, MIT licence.
  https://github.com/ikkentim/opengta2
- SCR format documentation and the SCRCMD table — © T.M. (Epic GTA2
  Script Decompiler, 2011) and Valps (2024 completion).
  https://github.com/Valps/gta2-tm-scr-decompiler
- GBH Style Format / GBH Map Format — © 1997-1999 DMA Design Ltd,
  published by DMA and revised/hosted by gtamp.com.
- Grand Theft Auto 2, its code, art and data — © DMA Design / Rockstar
  Games. The 2004 Rockstar Classics release was free of charge; it is
  not freely redistributable and carries no open licence. Nothing from
  it is included in this recreation.

## What is NOT in this tree

- No Rockstar/DMA code, art, audio, text or data files.
- No code from gta2_re (unlicensed) or reG2 (AGPL-3.0+).
- No code from the T.M./Valps decompiler (custom non-commercial
  licence); only its published format facts, attributed above.
