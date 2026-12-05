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
| `engine/src/vm.rs` (SCR VM host) | Command record structure and payload schemas from the format layer (DMA Scripting Information + T.M. published structs, adjudicated against the corpus in PHASE2-SCR). Thread model — `cmd_next` as the compiled successor link, LEVELEND `cmd_next` = 65535 as the thread terminator — established by the M1 flow probe of bil.scr (indices 977–1128 read directly from the operator's copy, 2026-12-05) and consistent with T.M.'s published SCR_CMD_HEADER semantics. M2 additions, each from the operator's own corpus or the lab's Phase 3 evidence: (a) condition evaluation is a per-thread flag — conditions set/combine into it, NOT flips it, IF_JUMP branches on it, groups combine per the consuming IF_JUMP's `or_logical_operator` field — read from the compiled short-circuit chains in bil_ke2.scr (#1152–1161) and bil_end.scr (#1213–1222); (b) function-body extent runs to the next THREAD_DECLARE*/FUNCTION header, not the first RETURN (wil.scr body at #1117, mid-body RETURN at #1120); (c) LAUNCH_MISSION's operand is a string id resolved through the main script's string table to a type-21 mission filename (bil #1083, ste #551, wil #822/#1125, read from the corpus string tables), matching Phase 3's ScriptManager::FindStringById / LoadMissionScript account in ../gta2/receipts/PHASE3-SCRHOST.md; (d) START_EXEC/STOP_EXEC thread blocks, THREAD_DECLARE* registration, ENABLE/DISABLE_THREAD by declare-record index (wil.scr #1123) — corpus structure + Phase 3's ScriptThread/ScriptManager registry account; (e) per-family operand conventions measured from the corpus (respect family, SWITCH_GENERATOR state word, S_IS_S_* operand roles, GET_SCORE/ADD_MULTIPLIER player-index convention) — samples in receipts/M2-RECEIPT.md. M3 additions: (f) the cooperative tick scheduler (threads block on DELAY timers and LOCATE waits, clock fast-forwards between wakes, quiescence is the fixed point) — adopted because it explains the respect drift the M2 pass model produced, and is consistent with Phase 3's ExecuteScriptThreads + thread-registry account; the original's internal scheduling remains UNKNOWN (receipts/M3-RECEIPT.md); (g) DELAY as a condition-shaped per-thread timer and DELAY_HERE as the blocking sleep, operand census measured from the corpus (var1 = 65535 at all 161 sites); (h) sim-condition semantics from T.M.'s published source forms in ../../results/INV-2026-002-evidence/phase2-refs/scr_functions.h (attributed published facts, same source class as the Phase 2 schemas), with inferences labelled in the M3 receipt. M4 addition: (i) POINT_ONSCREEN evaluates genuinely over the camera rectangle (it was hardcoded false at M3, when no camera existed); its payload is three SCR_f i32s (x, y, z), measured on all 12 corpus sites (receipts/M4-RECEIPT.md) | DMA docs + T.M. published facts (attributed) + Phase 3 lab evidence + own corpus measurement |
| `engine/src/world.rs` (world state) | Entity placement = the declaration records themselves (Lesson 5: scripts are a database first). Spawn coordinates decoded through the format layer's proven payload schemas (pos.x/pos.y/pos.z, SCR_f raw). M2 state (score multiplier, wanted level, lives, respect map, gang/phone/thread registries, door/generator/crane/station state, saved counters, declaration + operation logs) is exactly the state the SCR command set adjudicates over, per the per-code dispositions in receipts/M2-ADJUDICATION.csv. M3 additions: the simulation state the sim-condition family reads — entities keyed by variable slot (player = slot 1, the corpus's own convention) with kind/position/model/remap/health/death/group/trailer/event fields, GMP map zones, weapon-hit and punch records, bonus outcomes, model-check state — each field traced to an occurring condition's operands in receipts/M3-RECEIPT.md; the public simulation API (wreck/kill/move/enter-car/…) is the scenarios' mutation path. M4 addition: the camera rectangle and `set_camera`'s population of `onscreen_items` — renderer state (like `tick`, excluded from `canonical()`, proven by the M3 state hashes reproducing unchanged under M4) | Own design over proven format facts |
| `engine/src/bin/scr_probe*.rs`, `statediff.rs`, `adjudicate.rs` (lab tooling) | Own analysis tools over the operator's corpus: disassembly windows, operand sampling, state diffing (M3: sweep→run→resume diffs), and the adjudication-table generator (driven by the Phase 2 census + Phase 3 handler inventory in ../../results/INV-2026-002-evidence/) | Own work |
| `engine/src/bin/m3_probe*.rs`, `m3_trace.rs`, `m3_verify.rs` (M3 tooling) | Own M3 measurement and verification tools: operand censuses for the sim-condition/DELAY families (incl. the IF_JUMP-feed census that found M2's stale-flag defect), mission flow traces/listings, and the staged adversarial scenarios (wreck/locate/delay/died) that drive the simulation API mid-wait — receipts/M3-RECEIPT.md | Own work |
| `engine/src/sprites.rs` (M4 sprite bank) | DMA GBH Style Format (gtamp.com revision) for the chunk semantics — PALB/SPRB per-set counts, sequential car sprite assignment at load (§10 note), car remap areas, font sprite formula, delta streams (§11) — each adjudicated against the operator's corpus by measurement: page-space sprite layout (0 overlaps / exact coverage over 2,089 entries), car sprite fields summing to exactly the SPRB car count (77), DELX sizes summing to exactly the DELS length (202,947), delta relative-page addressing fitting 819/819 sets (three rival addressings measured and disproven), font first character 33 by contact-sheet fit. The remap-word reading (direct area number, not a CARI list index) and code-object direct indexing are inferences from numeric/range fits, labelled in receipts/M4-RECEIPT.md | DMA docs + own corpus measurement |
| `engine/src/anim.rs` (M4 animation/light state) | DMA GBH Map Format §8 (tile animation: frame_rate in game frames, repeat 0 = forever) and §9 (lights: on_time 0 = steady, on/off in game cycles, shape = random variance bound, spherical only) — implemented as pure functions of the tick; the shape-variance RNG, the finite-repeat end state and the initial phase are stated models where the document is silent, labelled in the M4 receipt | DMA docs + own modelling where silent (labelled) |
| `engine/src/render2.rs` (M4 renderer + HUD) | Tile layer = the format layer's Phase 2 semantics consumed through `gta2::render::StylePixels` (proven byte-identical to `render_region` with all M4 layers off, all 3 districts). Entity rotation: DMA Scripting Information §2.3 angle table (0°=S, 90°=E, 180°=N, 270°=W), corroborated by the live-state rot census (values in [0,360), clustered at 45° multiples); the stored-sprite front edge is carried UNKNOWN (arrow-flow discriminator measured, does not discriminate). Light blend/falloff and lid shading factors are stated models (document gives levels, not curves). HUD text: brief_id → numeric GXT key (measured on the live briefs 3230/6146), zone names are GXT keys (measured: m14→Tedium, m28→Morton, m42→Avalon), gang names via the main string table; layout/metrics are presentation choices | DMA docs + own corpus measurement + stated models (labelled) |
| `engine/src/bin/render_m4.rs`, `m4_probe*.rs` (M4 driver + probes) | Own M4 tooling: fixed-point world runs, region/downtown/camera renders with draw censuses, animation/light traces, the arrow-flow and window-selection measurements, and the POINT_ONSCREEN standalone comparison — receipts/M4-RECEIPT.md, artifacts in receipts/m4/ | Own work |
| `engine/src/audio.rs` (M5 playback model) | Bank mechanics from the format layer's Phase 2 SDT account plus: the SDT field layout {VariationSampleRate, LoopStart, LoopEnd} from opengta2's SoundEntry.cs (MIT, attributed cross-check — its GetPcm applies the variation as a per-play ±field4 Hz displacement), corroborated by the v10.5 host census's own method names (cSampleManager::GetLoopStart/GetLoopEnd/SetChannelLoopPoints, GetRandomDisplacement/ConvertToPlayBackRate) and by own corpus shape tests (variation < rate in 978/978 records; the authored-loop wrap-continuity signature at field5 in 27/27 nonzero records). Script sound objects from the DMA Scripting Information §Sounds (sound objects, PLAY_FOREVER/PLAY_INSTANT, DELETE_ITEM removal) and own corpus linkage census (CREATE_SOUND's varname = the SOUND declaration slot's command index, 159/163 with the bil_rh2 compiler anomaly documented). Announcer table from the manual's §"Messages which Play a Sound" (30 ids), files verified present and IMA-ADPCM-decoded against their fact chunks (97/97). Positional gain/pan laws and the variation RNG are stated models where the evidence names mechanisms but not curves (M4 precedent), labelled in receipts/M5-RECEIPT.md | DMA docs + opengta2 (MIT) cross-check + Phase 3 lab evidence + own corpus measurement; stated models labelled |
| `engine/src/bin/audio_verify.rs`, `m5_probe*.rs` (M5 driver + probes) | Own M5 tooling: the SCR sound-family censuses, the CREATE_SOUND↔SOUND linkage measurement, the DISPLAY_MESSAGE/vocal-id census, and the 17-check verification driver (vocal decode, bank-mechanics renders against an independent phase/loop oracle, mission-slice registration + buffer render, corpus audio census, determinism) — receipts/M5-RECEIPT.md, artifacts in receipts/m5/ | Own work |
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
