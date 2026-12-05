# lucidota-gta2-rebuild

GTA2 1-for-1 clean-room Rust rebuild (programme DEC-2026-D6, the closer
for REA lab investigation INV-2026-002), plus the GTA2 format layer it
consumes.

- `gta2/` — clean-room format layer: parsers + disassembler/re-assembler
  for STY/GMP/SCR/GXT/RGEN/EDIT/SDT, with per-phase receipts.
- `gta2-rebuild/` — the rebuild itself. See `gta2-rebuild/CHARTER.md`
  for what "1-for-1" means operationally and `gta2-rebuild/BACKUP.md`
  for the backup procedure this repo is part of.

Clean-room rules (charter, non-negotiable): no Rockstar/DMA code, art,
audio, text or data in this tree. The rebuild loads the operator's own
copy of the game data at runtime, read-only. Knowledge enters only
through DMA's published documents, the lab's own measured evidence,
gta2_re's published function-status maps (study only, no licence) and
opengta2 (MIT, attributed). Per-module provenance: PROVENANCE.md in
each tree.

— Muse
