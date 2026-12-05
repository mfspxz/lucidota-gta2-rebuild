# PHASE2-RGEN — RGEN (junction list) chunk serialization recovered

Investigation: INV-2026-002 Phase 2. Static analysis only; the 17
`.gmp` files are the operator's own copy in the lab sandbox
(`sandbox/targets/INV-2026-002/extracted/game/App_Executables/data/`).
No Rockstar assets are in the recreation tree; the parsers read the
corpus read-only as test fixtures.

## Headline correction to the brief's established facts

The 21-byte junction layout (DMA spec §10 as transcribed by
opengta2's MIT `Junction` struct: 4 × u32 links + u8 type + 4 × u8
coords) is **DISPROVEN** against the released files, as is the
capacity family derived from it ((320,670), (400,565), (480,460)).
So is the assumption that junction records are dense at 21 bytes from
offset 0. The DMA text itself only says links are "4 byte
descriptions of the 'links' to other junctions" and names a
`search_type`; the released files store something narrower. What the
data proves instead:

## Proven layout (all 17 maps, exact byte accounting)

```
offset 0      junction[545]    545 * 16 = 8720 bytes
offset 8720   h_segment[545]   545 *  8 = 4360 bytes
offset 13080  v_segment[545]   545 *  8 = 4360 bytes
offset 17440  u16 num_junctions, u16 num_h_segments, u16 num_v_segments
total payload 17446 bytes
```

- **Capacities: Jmax = Hmax = Vmax = 545.** Proof: for every map, the
  nonzero runs of the payload end at exactly `16 * num_junctions`,
  `8720 + 8 * num_h_segments` and `13080 + 8 * num_v_segments`, and
  every byte after each used region, up to the next array's base, is
  zero (verified per map, all 17). No other capacity triple is
  consistent with all 17 files; under the 21-byte assumption *no*
  triple is consistent. The segment half of the brief (8-byte segment
  records, counts as the final 6 bytes) is **PROVEN** as stated.
- **Junction record (16 bytes):** `u16 link[4]` (north, south, east,
  west — spec field order), `u32 junc_type`, `u8 min_x, min_y, max_x,
  max_y`. Only the low byte of `junc_type` is ever nonzero.
- **Segment record (8 bytes):** as briefed — `u16 junction_num1,
  junction_num2, u8 min_x, min_y, max_x, max_y`. **PROVEN.**

## Link semantics — PROVEN

A link is a `u16`; 0 = no link. A nonzero link is a directed
routefinder edge:

- bits 0..=8 — target junction index (corpus max target 329; 9 bits
  are required and sufficient),
- bits 9..=14 — travel distance = Manhattan distance, in blocks,
  between the two junctions' `(min_x, min_y)` corners, **modulo 64**,
- bit 15 — set on every nonzero link (3 of the 3,986 links have a
  true distance ≥ 64 — 64 and 79 in `ste`, one more — and wrap in
  the 6-bit field; the flag bit coincides with distance bit 6).

Verification, all 17 maps: **3,986 / 3,986** nonzero links satisfy
`distance_field == manhattan(min corners) mod 64` *and* point at a
junction joined to the source by a segment lying in the slot's
cardinal direction. Segment records are stored **once per directed
edge** (a two-way road = two identical segment records), and the
nonzero-link count equals the segment-record count in every map
(3,986 = 3,986 in total). Junctions can hold two segments in one
cardinal direction; the single slot then names one of them (11 such
links, enumerated in analysis; in each case the stored target is
also a same-direction segment neighbour).

## Junction 0 sentinel — PROVEN

Junction 0 is 16 zero bytes in all 17 files and is included in
`num_junctions`. The `mike2*` maps have `num_junctions == 1` and no
other RGEN content at all. No other used junction is all-zero.

## Per-map validation

Counts are (junctions / h-segments / v-segments). "Violations" =
junction or segment bounding boxes with min > max, plus segment
endpoint indices ≥ num_junctions: **zero of every kind, every map**.
Road hit = share of real junctions (sentinel excluded) whose bbox
contains a road cell in the decoded DMAP (a cell is road if any block
in its column has `arrows != 0` or `ground_type == 1`; ground_type 1
alone covers ≥ 99.96% of junction cells in the district maps, which
is what identifies it as "road"). Baseline = map-wide road-cell
fraction under the same definition.

| Map | Counts | Violations | Seg bbox = ∪ junction bboxes | Junction road hit | Junction-bbox cells on road | Map baseline |
|---|---|---|---|---|---|---|
| MP1-comp | 21/22/17 | 0 | 35/39 | 20/20 = 1.000 | 214/223 = 0.960 | 0.013 |
| MP2-comp | 15/16/16 | 0 | 32/32 | 14/14 = 1.000 | 128/128 = 1.000 | 0.014 |
| MP5-comp | 38/46/40 | 0 | 86/86 | 37/37 = 1.000 | 252/252 = 1.000 | 0.025 |
| bil | 330/353/359 | 0 | 696/712 | 329/329 = 1.000 | 2531/2531 = 1.000 | 0.265 |
| bil-multi | 330/353/359 | 0 | 696/712 | 329/329 = 1.000 | 2531/2531 = 1.000 | 0.265 |
| lorne2e | 36/57/57 | 0 | 114/114 | 35/35 = 1.000 | 140/140 = 1.000 | 0.017 |
| lorne2h | 29/36/32 | 0 | 68/68 | 28/28 = 1.000 | 112/112 = 1.000 | 0.014 |
| lorne2m | 29/32/36 | 0 | 68/68 | 28/28 = 1.000 | 112/112 = 1.000 | 0.013 |
| mike1e | 13/6/6 | 0 | 12/12 | 12/12 = 1.000 | 48/48 = 1.000 | 0.007 |
| mike1h | 14/5/6 | 0 | 11/11 | 13/13 = 1.000 | 52/52 = 1.000 | 0.010 |
| mike1m | 12/5/5 | 0 | 10/10 | 11/11 = 1.000 | 54/54 = 1.000 | 0.012 |
| mike2e | 1/0/0 | 0 | 0/0 | — (no junctions; empty map, baseline 0.000) | — | 0.000 |
| mike2h | 1/0/0 | 0 | 0/0 | — | — | 0.000 |
| mike2m | 1/0/0 | 0 | 0/0 | — | — | 0.000 |
| ste | 268/324/336 | 0 | 659/660 | 267/267 = 1.000 | 2037/2037 = 1.000 | 0.295 |
| wil | 312/366/365 | 0 | 728/731 | 311/311 = 1.000 | 2628/2629 = 0.9996 | 0.268 |
| wil-multi | 312/366/365 | 0 | 728/731 | 311/311 = 1.000 | 2628/2629 = 0.9996 | 0.268 |

Semantic verdict: **PROVEN.** 100% of real junctions in all 14
non-empty maps sit on road cells, against baselines of 0.7%–29.5%;
segment records also hit road cells at 100% in every non-empty map.
The 43 segment records (of 3,986) whose bbox is not exactly the union
of their endpoint junctions' bboxes are clipped by 1–3 blocks in one
axis — the segment's own stored area, not a decode error; segment
coords are always ordered and endpoints always in range.

## What remains UNKNOWN

- **`junc_type` value semantics.** Distribution over the 1,745 real
  junctions: 1 → 1,472; 2 → 200; 3 → 73 (0 only on sentinels). The
  spec says `search_type` "defines what arrows are involved with
  this junction"; which arrow sets 1/2/3 name is not established by
  this static evidence.
- Whether bit 15 of a link is an independent valid flag or simply
  distance bit 6 — indistinguishable on this corpus (distance is
  never 0 for a real link, and the 3 wrapping links are consistent
  with either reading). The implementation exposes the raw value
  plus the proven `target()` / `distance()` decoders.
- Why 545: no spec source states the capacity; it is purely
  empirical (but exact on 17/17 files).

## Implementation

- `src/rgen.rs` (new): `Rgen { junctions, h_segments, v_segments,
  counts, coverage }`, `Junction`, `JunctionSegment`, `JunctionLink`
  (with `target()` / `distance()`), layout constants; total parser —
  wrong payload size or a count over capacity is a `ParseError`,
  nonzero padding is reported in coverage, never panics.
- `tests/rgen_corpus.rs` (new): over all 17 maps — chunk size
  17,446; counts match decoded arrays; capacities 545 tile the chunk
  exactly (545·16 + 545·8 + 545·8 + 6 = 17,446); padding zero;
  sentinel; bbox/endpoint invariants; per-link target, distance and
  same-direction-segment checks; nonzero links == segment records
  per map and 3,986 in total.
- Integration was compile-tested by temporarily adding
  `pub mod rgen;` to `src/lib.rs`, then restoring it. lib.rs
  sha256 before and after: `fd6297e667e5674eaf77f3cc9cca370767fbd006dfc78553d4a956dfe1bec62b`
  (byte-identical; the parent integrates the module line).

### cargo test output (with the module temporarily wired)

```
     Running tests/rgen_corpus.rs (target/debug/deps/rgen_corpus-ecec1ce376ef3d80)

running 2 tests
test corpus_rgen_structural_invariants ... ok
test corpus_rgen_layout_and_counts ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.00s
```

The pre-existing `corpus` (4 passed) and `payloads_corpus` (2
passed) targets also pass unchanged. Note: `cargo test` for the
whole workspace currently fails to compile `tests/sdt_corpus.rs`
(`gta2::sdt` is not declared in lib.rs, although `src/sdt.rs`
exists) — a pre-existing condition from a parallel lane, unrelated
to RGEN; not touched by this lane.

## Proposed PROVENANCE.md entry (for the parent to insert)

| Module | Knowledge source | Licence posture |
|---|---|---|
| `src/rgen.rs` (RGEN junction list) | DMA Design, *GBH Map Format* v8.2 §10 (rev. 8.3 notes, gtamp.com) for the chunk's purpose, field order and segment struct; record sizes, capacities (545×3), the 2-byte link encoding and the sentinel were established by the lab's own static analysis of the extracted corpus (INV-2026-002 Phase 2), which **corrects** the spec/opengta2 21-byte junction layout against the released files | DMA's own published documentation + own analysis; opengta2 (MIT) consulted and found inaccurate on this chunk |
