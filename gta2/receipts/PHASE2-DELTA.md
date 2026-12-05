# PHASE2-DELTA — 9.6 (Classics) ↔ 10.5 (Freeloader) delta

Investigation: INV-2026-002 Phase 2, item 5. Sources: the lab's
9.6.0.0 corpus (this investigation) and gta2_re's published
bin_comp function inventories for both builds
(`Scripts/bin_comp/og_function_data_v96f.csv`,
`og_function_data_v105.csv`, fetched 2026-12-05 into
`results/INV-2026-002-evidence/phase2-refs/`; gta2_re is
no-licence — study only, nothing copied). Verdicts per axis:

## Data formats — no version delta in the shipped artifacts: PROVEN (at engine-acceptance strength)

- The Classics data carries GBMP version **500** and GBST version
  **700** (all district files measured; Phase 1 census covers the
  full corpus).
- reG2 — the source port built on the 10.5 codebase — runs the
  free 2004 Classics release data (Phase 1 recorded this from
  reG2's own documentation). The 10.5-derived engine therefore
  accepts the 9.6 data files as shipped: whatever changed between
  the builds, DMA/Rockstar did not re-version or re-encode the
  map/style/script/audio data for 10.5.
- gta2_re's 10.5 map module (`Source/map_0x370.*`, read as
  documentation) loads maps generically by GBMP chunk through the
  same chunk inventory our 9.6 parser walks (UMAP/CMAP/DMAP/ZONE/
  MOBJ/ANIM/LGHT/RGEN/EDIT/PSXM) — no chunk is 10.5-only, none is
  missing.
- Byte-level identity of *retail 10.5* data files against the
  Classics files is **UNKNOWN**: Rockstar data is not in the
  gta2_re repo (they redistribute no game data), so no 10.5 data
  file was available to diff. The claim above is acceptance, not
  file identity.

## Engine binary — totals measured; function-level delta UNKNOWN

From the bin_comp inventories (name, address, size per function):

| | v9.6f dump | v10.5 dump |
|---|---|---|
| Functions listed | 9,156 | 4,459 |
| Summed function bytes | 920,672 | 889,285 |
| Highest function address | 0x56DBB0 | 0x5FAE0A |

- The two dumps were produced with different tooling conventions
  (the v96f dump truncates names at ~30 chars and carries IDA
  dedup suffixes; the v105 dump is the project's primary target
  with far more identified names). Function-count and name-set
  comparisons are therefore **not meaningful** and are not
  reported as a delta.
- What survives the caveat: summed code bytes are the same order
  (10.5 ≈ 3.4% smaller by this measure) while the 10.5 image
  extends ≈ 9.5% higher in address space — consistent with a
  revised build of substantially the same engine (more data /
  different section layout), not a rewrite. Stated at exactly
  that strength.
- The 347 normalized names present in both dumps agree in size
  in 228 cases — reported for the record; given the tooling
  asymmetry this is weak evidence and no verdict rests on it.

## Behaviour axis

- 10.5 is the "Freeloader" build (Phase 1); the Classics build's
  own replay files self-describe as `v9.6` (Phase 1, `.rep`
  header). The trailing "f" of "9.6f" appears nowhere in the
  9.6.0.0 PE (Phase 1 appendix A3) and remains **UNKNOWN**.
- The SCR command set is data-side: mission scripts are files,
  and per the format finding above the 10.5 line consumes the
  same scripts. A 10.5-specific opcode census is **UNKNOWN**
  (no 10.5 script corpus exists to census; the 450-code table is
  a 9.6-corpus measurement).

## Bottom line

For the recreation's purposes the delta is: **engine revised,
data stable**. The clean-room format layer built against the 9.6
corpus is, on the available evidence, the 10.5 format layer too —
which is exactly why reG2 can run the Classics data on the
10.5-derived codebase.
