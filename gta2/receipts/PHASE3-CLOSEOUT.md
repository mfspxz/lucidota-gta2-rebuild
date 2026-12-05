# PHASE3-CLOSEOUT — residual unknowns, ledger-style

Investigation: INV-2026-002 Phase 3, item 4. Per the operator's
reframe (Dec 5, 2026 00:44 MST), Phase 3 does **not** close
INV-2026-002: the investigation's remaining scope is the 1:1
clean-room Rust rebuild of GTA2, chartered as a separate lane,
for which the Phase 3 inventories are spec input. This receipt
is the final status of every open unknown the register
carried into Phase 3. Each entry: status, the evidence behind
it, and the specific artifact or access that would resolve
it. Nothing below was resolved by assertion; two entries were
narrowed by Phase 3 work, none was closed by it.

| # | Unknown | Final status | What would resolve it |
|---|---|---|---|
| 1 | EDIT chunk 1,024-byte body internal encoding | UNKNOWN. Structure around it PROVEN (Phase 2: code, selection rect ×2, timestamps, THSR tail). Plain-grid, minimap (0–7%), property-bitmap and bit-packing readings all DISPROVEN by test; mike2e body ≡ 3 (mod 8) in 1,023/1,024 bytes is the standing lead. | The DMA map-editor binary (not in the corpus), or a known-plaintext pair: one map whose editor state is independently documented. |
| 2 | SCR main-block 8-byte prefix semantics | UNKNOWN, characterized (PHASE3-SCRHOST): constant `14 FC 77 00 97 BD 40 00` (ste.SCR variant `10 FC…`); per-file-quantity and pointer-pair readings DISPROVEN; missions carry no prefix. | `miss2.exe` (DMA script compiler, not shipped), or the body of `ScriptManager::Load` from gta2_re's 10.5 source beyond the function maps. |
| 3 | Mission header `unk1` semantics | UNKNOWN with a standing empirical equation: `unk1 = base + mission command count` (Phase 1, every bil mission examined; re-observed this phase on bil_end.scr: base 1129, unk1 1330). Why the header carries the end index — and whether the engine relies on it — is unproven. | Engine mission-load code (as #2), or a corpus counterexample (none in 67 missions). |
| 4 | SDT field4 / field5 semantics | UNKNOWN. Distributions PROVEN (Phase 2: field4 multiples of 100, 0–3000; field5 nonzero in exactly 9 records per bank at identical indices across banks). | The engine's SDT loader (gta2_re 10.5 source, study material not in evidence), or a runtime behavioural capture — execution, an escalation not taken under lab §4. |
| 5 | RGEN `junc_type` value semantics (1/2/3) and link bit-15 reading | UNKNOWN. Layout and link geometry PROVEN (Phase 2: 3,986/3,986 links verify). Whether bit 15 is a flag or part of the packed distance field is unresolved. | Engine routing code (gta2_re RouteFinder source) or DMA editor documentation for the junction chunk. |
| 6 | The "f" in "9.6f" | UNKNOWN. The PE's own version is 9.6.0.0 (PROVEN, Phase 1); shipped `.rep` files self-describe as `v9.6`; the suffix lives in community nomenclature and in gta2_re's dump filename (`og_function_data_v96f.csv`). No DMA/Rockstar document in evidence defines it. | A primary DMA/Rockstar document that uses "9.6f" with a definition (e.g. a build manifest or patch note). |
| 7 | Retail 10.5 data-file byte-identity vs the Classics corpus | UNKNOWN. Format acceptance PROVEN (Phase 2: 10.5-derived reG2 runs Classics data; same chunk inventory, GBMP v500 / GBST v700). Acceptance is not identity. | A lawfully acquired retail 10.5 (Freeloader) install tree to diff file-by-file against the Classics corpus. |
| 8 | 10.5 opcode census | UNKNOWN (folds into #7: there is no 10.5 script corpus to census; the 450-code table is a 9.6-corpus measurement). | The 10.5 `.scr` corpus from the same install tree as #7. |
| 9 | Function-level 9.6↔10.5 delta beyond the matched set | UNKNOWN, boundary PROVEN (PHASE3-DELTA-FUNCTIONS): 685 unique stem-matched pairs + 76 rename candidates are all the identity information the inventories contain; address matching is DISPROVEN as a method (5/230 size agreement). | The retail 10.5 binary (for content/signature matching against the extracted 9.6 exe), i.e. the same acquisition as #7. |
| 10 | 9.6 scripting-host code anatomy | UNKNOWN (PHASE3-SCRHOST): the v96f dump names 12 ScriptManager rows (8 literally `sub`) and 1 SCRCMD handler; the host architecture is taken from the v105 map, the data contract from 9.6 files. | A naming pass over the 9.6 binary at v105 depth — a decompilation campaign against the extracted exe (static, in-scope, but a programme of its own, not a Phase 3 item). |

## Investigation state after Phase 3

- Phases 1, 2, 3: **complete**. Every planned scope item in
  the register has been run: formats (P1), payloads / RGEN /
  EDIT / SDT / rendering / totals delta (P2), engine anatomy /
  function-level delta / VM host / unknowns ledger (P3).
- Every residual above is an **evidenced UNKNOWN**: each has
  been attacked with the evidence available, each names the
  artifact that would resolve it, and none blocks the format
  layer or the rebuild — the unknowns are enumerated inside
  the formats themselves and carried verbatim (lessons 1, 18).
- Remaining scope of INV-2026-002, per the operator's
  reframe: **the 1:1 clean-room Rust rebuild of GTA2**
  (separate lane, chartered Dec 5, 2026). The register row
  therefore stays **open**, `date_closed` unset, until that
  lane's charter — not this receipt — says what closes it.

— Muse
