# PHASE2-RENDER — pixel-level validation and rendering

Investigation: INV-2026-002 Phase 2, item 3. Verdict: **PROVEN by
internal consistency** (see the method statement — no reference
captures for this build exist, and none were fabricated).

## Method statement (honest validation basis)

There are no trusted reference screenshots of the 9.6 Classics
build to diff against, and the lab does not execute the game.
Validation is therefore internal and cross-format:

1. **Tile-id range census.** Every face word of every block in the
   three district maps (bil/ste/wil DMAP block tables: 18,514 /
   14,053 / 14,298 blocks) decodes to a tile id that exists in the
   paired style (992 tiles): max real ids 991 / 991 / 990. The
   only out-of-range value is exactly 1023 (0x3FF) — 133 / 39 / 82
   faces — the "no tile" sentinel for absent faces. A wrong face
   bit layout would scatter ids across the range; instead the
   distribution is clean: [0, 991] ∪ {1023}.
2. **Road-network coherence.** Ground types decoded from the same
   block records form the road network the RGEN junctions sit on:
   99.9% (bil), 99.9% (ste), 100.0% (wil) of road cells have a
   4-neighbour road cell — a scrambled decode does not produce a
   connected street grid. (Independently, the RGEN lane found
   100% of route junctions on road cells vs 0.7–29.5% baselines.)
3. **Sprite extent check.** All 2,089 sprite entries in each
   district style satisfy ptr + w×h ≤ SPRG bytes (1,835,008):
   0 out of bounds, three styles.
4. **Visual inspection of the renders.** The 256×256 overviews
   show the three cities' street grids, blocks, parks and water
   edges; a full-resolution 24×24-block region of bil shows
   legible game textures (asphalt with lane markings, pavement,
   a HOTEL sign, rooftops, hazard striping). A wrong palette or
   tile-page layout produces noise, not signage.

## What was built

`src/render.rs`: STY pixel access (tiles are 256×256 palette-index
pages, 16 tiles per page in a 4×4 arrangement; a tile's colours
resolve PALX[tile] → physical palette page, entry-major BGRA —
DMA GBH Style Format §3 as implemented by opengta2, MIT,
attributed), face-word decode (tile bits 0..=9, lighting 10..=11,
flat 12, flip 13, rotation 14..=15), a one-pixel-per-block
overview render (tile-average colour), a full-resolution region
render with flip/rotation applied, and a std-only PNG writer
(zlib stored blocks). The GMP parser gained the retained base
grid + `column_at` / `block_at` / `top_block_at` accessors the
renderer (and the RGEN road check) needed.

## Measured results (tests/render_corpus.rs, in the suite)

| Map | Blocks | Nonzero faces | Sentinel faces | Overview non-black | Road coherence |
|---|---|---|---|---|---|
| bil | 18,514 | 35,235 | 133 | 60,576 / 65,536 | 13,430 / 13,441 (99.9%) |
| ste | 14,053 | 25,888 | 39 | 61,877 / 65,536 | 15,063 / 15,075 (99.9%) |
| wil | 14,298 | 25,729 | 82 | 63,715 / 65,536 | 15,145 / 15,145 (100.0%) |

Artifacts (lab evidence, on-machine):
`results/INV-2026-002-evidence/phase2-render/{bil,ste,wil}-overview.png`
(256×256) and `bil-region-96-96.png` (1536×1536, blocks 96..120²).

## Stated limits

- The rotation direction convention (clockwise per step) is
  applied as documented in the code; absolute orientation of
  individual rotated tiles against the game's own renderer is
  UNKNOWN without a reference capture. Overview colours are
  rotation/flip-invariant by construction (averages), so the
  headline validation does not depend on the convention.
- Palette alpha is ignored (the format's alpha channel is unused
  per opengta2's reading; renders are opaque).
- Rendering covers the three district styles/maps end-to-end;
  the same code paths serve the remaining maps (bonus/multiplayer
  maps share their district styles).
