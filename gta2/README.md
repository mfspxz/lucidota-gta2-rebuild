# GTA2 — clean-room recreation (format layer)

A Rust implementation of Grand Theft Auto 2's four data formats,
written clean-room from DMA Design's published format documents and
the REA lab's own static analysis. See `PROVENANCE.md` for the
clean-room rules and the per-module source of knowledge — read it
before changing anything here.

Phase 1 (this code): the format layer only. No renderer, no game loop.

- `gta2::sty` — STY/GBST style files: chunk walk plus typed decoders
  for palettes, tiles, sprites, deltas, fonts, cars, objects,
  recycling and SPEC surface lists.
- `gta2::gmp` — GMP/GBMP map files: CMAP+DMAP decompression to
  columns and distinct blocks, zones, map objects, PSX table, tile
  animations, lights. (RGEN and EDIT chunks are carried opaque and
  enumerated in the coverage report; their formats are not yet
  recovered.)
- `gta2::scr` — SCR mission scripts, both container layouts (main and
  mission): pointer tables, the command-record walk (43,769 commands
  over the extracted corpus, every header verified against its
  pointer index), and the main scripts' strings array. Payload
  decoding per command type is Phase 2.
- `gta2::gxt` — GXT/GBLx text tables: TKEY/TDAT, all keys resolved.

Every parser reports coverage: bytes consumed vs file size, records
parsed, and anything it could not decode — enumerated, never silently
skipped.

## Tools

`gta2-inspect <file-or-dir> [...]` runs the parsers over game data and
prints one JSON coverage line per file. Read-only.

## Tests

`cargo test` runs the corpus suite against the lab's extracted copy of
the game (read-only fixtures; override with `GTA2_GAME_DIR`). The
corpus itself is the operator's own copy of the 2004 Rockstar Classics
release and is **not** part of this repository — it never leaves the
lab machine.

## Pipeline citizen

This recreation is pipeline citizen 1 under the estate's REA Way
procedure (skill `rea-way`). Its gate state and next phase are
registered in `../../PIPELINE-CITIZENS.md`; its evidence record is
INV-2026-002 in `../../results/register.jsonl`.
