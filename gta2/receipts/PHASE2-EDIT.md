# PHASE2-EDIT — GMP EDIT chunk recovery

Investigation: INV-2026-002 Phase 2, item 2 (EDIT half; RGEN has
its own receipt). The DMA GBH Map Format spec (rev 8.3, §11)
records EDIT as editor data whose "format is not known". Verdict:
**structure PROVEN with exact byte accounting on all 17 chunks;
the 1,024-byte body's internal encoding remains UNKNOWN** — the
honest split, with the negative evidence preserved below.

## Proven layout (17/17 chunks, implemented in `src/edit.rs`)

| Range | Content | Evidence |
|---|---|---|
| 0..4 | u32 code ∈ {8400, 8500, 8700} | 17/17 in the set; semantics UNKNOWN (editor build vs save counter inseparable on this evidence) |
| 4..14 | Editor selection rectangle stored twice: u16 x1, u16 y1, u16 n, then u8 x2, u8 y2, u8 n, u8 const 1 | n agrees in both copies 17/17; trailing byte 1 in 17/17; rectangle is a single cell in 14 maps (MP1 3×1, MP2 2×1, mike2e 9×8 are the exceptions); n ∈ 1..5 — plausibly the working z-level, stated not proven |
| 14..1038 | 1,024-byte editor body | fixed size in 17/17 (all chunk lengths decompose exactly); internal encoding UNKNOWN (below) |
| 1038..1046 | Two u32 Unix timestamps A ≤ B | A ∈ {0} ∪ [1999-05-31, 1999-09-17]; B ∈ [1999-09-24, 1999-10-08] in 17/17 — editor save stamps from the weeks before GTA2's October 1999 release; A = 0 exactly in the bil/ste/wil district lineages |
| 1046.. (11 of 17 maps) | `THSR` magic + u32 byte count + 4-byte records {x, y, z, w} | byte count == remaining bytes in 11/11; z ≤ 7 in all 85 records; w = 0 except lorne2h's single record (w = 4) |

The THSR records are editor-flagged cells: they are **not** light
positions (0/85 exact matches against LGHT), not zone corners,
not route junctions. At the flagged cells the blocks are ordinary
surface blocks (wil: lid tile 64 at z=1 across 38 cells spread
over the whole map; bil: lid 527 at z=2 in a 2×2 patch). What the
flag denotes is UNKNOWN.

## The body: what was tested and disproven

- **Plain grids** (32×32×8b, 64×64×2b, 128×64×1b, 256×32×1b):
  rendered and inspected — no map-like structure (the visible
  patterns are byte-value artefacts, e.g. 0x03 striping).
- **Dominant-lid minimap** (32×32 dominant tile per 8×8 region,
  three encodings): agreement 0–7% — chance. DISPROVEN.
- **Bitmap of a map property** (non-empty / road / arrows):
  density mismatch (body bytes are dominated by a single value
  per map: 0x03 in most, 0x53 in the lorne family, 0xcf in
  mike1m at 1,023/1,024, 0x00 in MP1/MP2). No tested property
  has that distribution.
- **Bit-packed small fields** (2-bit/3-bit streams): histograms
  show no dominant symbol consistent with a grid reading.
- Notable unexplained structure: mike2e/mike2h/mike2m body bytes
  are ≡ 3 (mod 8) in 1,023/1,024 positions; bil's in 870/1,024.
  Whatever the encoding is, it quantizes most bytes to
  `8k + 3` — recorded here as the lead for any future attempt.

The body is carried verbatim by the parser with its histogram in
coverage; nothing about it is guessed in code.

## Implementation

- `src/edit.rs` (new): total parser enforcing every invariant in
  the table (header agreement, stamp order, THSR accounting),
  errors not panics.
- `tests/edit_corpus.rs` (new): all 17 chunks parse and account
  exactly; codes in the proven set; stamp_b inside the 1999
  window; 11 tails; 85 flagged records. Passed.
- Probe tools: `sandbox/tools/inv2026_002_edit_probe.py`,
  `inv2026_002_phase2_probe.py`; body visualisations in
  `results/INV-2026-002-evidence/phase2-edit/`.
