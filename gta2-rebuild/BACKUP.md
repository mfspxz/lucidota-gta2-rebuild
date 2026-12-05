# BACKUP — GTA2 rebuild programme

Standing procedure, per the operator's order of 2026-12-05 00:56 MST:
**all source code for rebuilds → GitHub; all release binaries, notes,
RFCs and asset dumps → Google Drive.** Work done on this VM must not
be able to disappear. This file is the procedure; the log at the
bottom receipts each run. Repeat it at every milestone.

## Routes (verified 2026-12-05)

### GitHub — source

- Repo: **mfspxz/lucidota-gta2-rebuild** (private; created 2026-12-05
  via the API, id 1484441965). Layout mirrors the local trees:
  `gta2/` = format layer (`rea-lab/recreation/gta2`), `gta2-rebuild/`
  = this tree, minus `target/` and `.git/`.
- Transport: shell git/curl to github.com is proxy-403 on this VM and
  the file PAT at `~/workspace/keys/GITHUB_PAT` is dead (401). The
  working route is the vault-PAT connector helper
  (`~/workspace/custom-connectors/custom.github/bin/github_api.py`)
  imported **in-process** by the driver
  `~/workspace/bin/gta2-backup-push.py` — in-process because the
  helper's `--json` argv cannot carry large base64 payloads
  (MAX_ARG_STRLEN). The token never appears in any process listing.
- Run: `python3 ~/workspace/bin/gta2-backup-push.py [path ...]`
  (no args = full carry of both trees + repo README).
- Verify after every push: `GET /repos/mfspxz/lucidota-gta2-rebuild/git/trees/main?recursive=1`
  and compare every blob's git SHA-1 against locally computed blob
  SHAs of the same files. A push is not done until the tree compare
  prints MATCH.
- Never force-push. Never touch the old diverged estate repos from
  this procedure; they are a separate repair.

### Google Drive — binaries, notes, RFCs, asset dumps

- Folder structure (created 2026-12-05):
  `Lucidota Backups` (15T17XXEbq_A2sENiV_8qwqxbsTDe_ayi) /
  `gta2-rebuild` (1ItF7noCPg3V3aFJpFaIqO5y8QEIvaHxD) /
  `binaries` (14e-ap6zjmVcQxdqSClRsUVJ7gVqw6o5c),
  `notes` (1J4qfeh2LNDEAnukfJgiAxnRW_p0yNhNh),
  `rfcs` (1Fj63tnViseYVje91_3CSHDMiTNsEEwDA),
  `asset-dumps` (12N2BmeufZDIxUg7MOwG0UOTdA63tisjp).
- Upload: `/opt/hatch/bin/hatch_gws_cli drive +upload <abs path> --parent <folder id> [--name <name>]`.
- What goes where:
  - `binaries/` — release binaries from `target/release/`.
  - `notes/` — the investigation report and lessons
    (`results/INV-2026-002-GTA2.md`, `results/GTA2-LESSONS.md`).
  - `rfcs/` — a dated zip of both trees' `receipts/` dirs plus
    CHARTER.md and both PROVENANCE.md files.
  - `asset-dumps/` — the INV-2026-002 evidence tree (zipped), the
    sandbox target's ACQUISITION.md, SHA-256 manifests, and the
    canonical acquired artifact itself (see below).
- Verify after every upload: list the folder and compare each file's
  `size` and `md5Checksum` against local `stat`/`md5sum`. An upload
  is not done until every checksum matches.
- The sandbox target's `extracted/` tree (392 files, ~1.1 GB of the
  operator's own game copy, extracted) is **not** uploaded file by
  file. It is covered by (a) the canonical `GTA2INSTALLER.ZIP` in
  `asset-dumps/` — the byte-identical artifact it was extracted
  from, (b) `extracted-manifest.sha256` beside it (per-file SHA-256
  for all 392 files), and (c) the documented extraction procedure in
  the Phase 1 receipts. No Rockstar data goes to GitHub, ever
  (charter rule 1); Drive carries the operator's own copy as his
  private backup only.

## Log

### Run 1 — 2026-12-05 (initial carry)

- Inventory: `recreation/gta2` 33 source files / 484 KB (excl.
  target); `recreation/gta2-rebuild` 22 source files / 3.0 MB;
  evidence tree 46 files / 8.9 MB; sandbox target INV-2026-002 1.5 GB
  (345 MB installer ZIP + 1.1 GB extracted).
- GitHub: repo created (201). First full push 55/56 — one transient
  TLS failure (`wil-spawn-region.png`), retried OK; one file created
  by the live rebuild lane mid-push (`engine/src/bin/scr_probe.rs`)
  caught by verification and pushed. Final verify: **57/57 blobs,
  git blob SHA-1 match on every file — MATCH.** (Count includes this
  file once pushed; see the push receipt in the run report.)
- Drive: 9 files uploaded, **9/9 verified by size + MD5**:
  `binaries/gta2-rebuild` (919,528 B, the M1 release binary);
  `notes/INV-2026-002-GTA2.md`, `notes/GTA2-LESSONS.md`;
  `rfcs/gta2-rfcs-receipts-2026-12-05.zip` (418,387 B);
  `asset-dumps/INV-2026-002-evidence-2026-12-05.zip` (1,343,104 B),
  `ACQUISITION.md`, `installer.sha256`, `extracted-manifest.sha256`
  (392 files), and `GTA2INSTALLER.ZIP` (361,544,078 B, MD5
  4bf0b5f995d659090b681dd7b410499e — identical to the Internet
  Archive item's published metadata, so the artifact is now held in
  three places: this VM, Drive, and the Archive).
- Route corrections recorded: `~/workspace/bin/github-api-push.py`
  (file-PAT Contents push) is superseded by the vault-helper driver
  above; the 2026-12-02 note that the vault route could not reach
  GitHub from this sandbox is outdated — auth-check returned 200 and
  full write access on a fresh repo is proven by this run. The old
  diverged estate repos were not touched.

- **Run 2 — 2026-12-05 (M2 carry).** GitHub: full carry,
  66/67 blobs on the first pass; `wil-spawn-region.png` hit the
  same transient TLS EOF as Run 1 and landed on a targeted retry
  (HTTP 200). Post-push tree compare: 66 local files + driver
  README vs 67 remote blobs, zero mismatches — **MATCH**.
  Drive: release binary `gta2-rebuild` (1,196,672 B, md5
  `aa7078fdbfd5896a1adce93eb26c96f7`) to binaries/ — verified
  size + md5; `gta2-rfcs-receipts-2026-12-05-m2.zip` (443,738 B,
  md5 `fbf294aebe58ed5555658ef620f00b40`; both trees' receipts/,
  both CHARTER/PROVENANCE files, this BACKUP.md as of Run 1) to
  rfcs/ — verified size + md5.

- **Run 3 — 2026-12-05 (M3 carry).** GitHub: full carry,
  72/74 blobs on the first pass; `gta2/tests/edit_corpus.rs`
  (422 on first attempt) and `gta2/tests/sdt_corpus.rs`
  (connection closed) landed on a targeted retry (HTTP 200
  each). Post-push tree compare: 74 local files (incl. driver
  README) vs 74 remote blobs, zero missing/extra/mismatched —
  **MATCH**. Drive: release binary `gta2-rebuild` (1,269,304 B,
  md5 `5cd93c65f25cafceeb6d1887f33a6e3a`) to binaries/ —
  verified size + md5; `gta2-rfcs-receipts-2026-12-05-m3.zip`
  (459,283 B, md5 `15eed12c9936efefaef962c5df36c9fe`; both
  trees' receipts/, both CHARTER/PROVENANCE files, this
  BACKUP.md as of Run 2) to rfcs/ — verified size + md5. This
  entry was appended after the carry and pushed in a targeted
  follow-up so the GitHub copy of this file is current.

- **Run 4 — 2026-12-05 (M4 carry).** GitHub: full carry,
  115/115 pushed, zero failures. (The first attempt's exec
  session was reaped at ~12.5 min with the M4 PNG frames —
  21 × ~5 MB — still uploading; the carry was relaunched
  detached with setsid/nohup and completed. PUTs are
  idempotent, so the overlap is harmless.) Post-push tree
  compare: 115 local files (incl. driver README) vs 115
  remote blobs, zero missing/extra/mismatched — **MATCH**.
  Drive: release binary `gta2-rebuild` (1,273,400 B, md5
  `53104790f63a99b202f7db004d3d2ef0`) to binaries/ — verified
  size + md5; `gta2-rfcs-receipts-2026-12-05-m4.zip`
  (57,010,985 B, md5 `1c5ad1e893943c3e55cc023ac0b5c95b`;
  61 files: both trees' receipts/ incl. the M4 frame set,
  both CHARTER/PROVENANCE files, this BACKUP.md as of
  Run 3) to rfcs/ — verified size + md5. This entry was
  appended after the carry and pushed in a targeted
  follow-up so the GitHub copy of this file is current.

- **Run 5 — 2026-12-05 (M5 carry).** GitHub: full carry,
  **132/132 pushed, zero failures** (detached run; the M5
  sources — engine/src/audio.rs, the VM/world/district sound
  wiring, audio_verify + m5_probe5–10, receipts/M5-RECEIPT.md
  and receipts/m5/ — are in). Post-push tree compare: 132
  local files (incl. driver README) vs 132 remote blobs, zero
  missing/extra/mismatched — **MATCH**. Drive: release
  binary `gta2-rebuild-m5` (1,298,696 B, md5
  `ff14b4e330ec1a2a215e2e41c61d0eb4`) to binaries/ —
  verified size + md5; `gta2-rfcs-receipts-2026-12-05-m5.zip`
  (57,219,466 B, md5 `2b18eb15a5aff88fca3a6fec867284bc`;
  both trees' receipts/ incl. the M5 buffer WAVs, both
  CHARTER/PROVENANCE files, this BACKUP.md as of Run 4) to
  rfcs/ — verified size + md5. This entry was appended after
  the carry and pushed in a targeted follow-up so the GitHub
  copy of this file is current. Note: this run's builds used
  `CARGO_TARGET_DIR=/tmp/m5-target` (the estate home quota
  was exhausted by other lanes; the binary uploaded is that
  build's release binary) — an EXTRA STEP, recorded in
  receipts/M5-RECEIPT.md §6.

- **Run 6 — 2026-12-05 (M6 carry).** GitHub: full carry,
  153 files. The first attempt was interrupted mid-carry by
  a service restart (it had reached the M4 PNGs); the carry
  was relaunched detached and completed 152/153, with
  `README.md` hitting a transient connection close and
  landing on a targeted retry (HTTP 200). PUTs are
  idempotent, so the overlap is harmless. Post-push tree
  compare: 153 local files (incl. driver README) vs 153
  remote blobs, zero missing/extra/mismatched — **MATCH**.
  Drive: release binary `gta2-rebuild-m6` (1,304,664 B,
  md5 `41075fe151410c2aebb813e130b0bb51`) to binaries/ —
  verified size + md5; `gta2-rfcs-receipts-2026-12-05-m6.zip`
  (57,257,980 B, md5 `d1d22be9121d3f2c035a5be27bfde7dc`;
  82 files: both trees' receipts/ incl. receipts/m6/, both
  PROVENANCE files, CHARTER.md, this BACKUP.md as of
  Run 5) to rfcs/ — verified size + md5. This entry was
  appended after the carry and pushed in a targeted
  follow-up so the GitHub copy of this file is current.
  Note: this run's builds used the in-tree `target/`; the
  verifier's artifact staging used `M6_OUT=/tmp/m6-out3`
  with the artifacts copied verbatim into receipts/m6/ —
  an output redirect only, recorded in
  receipts/M6-RECEIPT.md §7.
- **Run 7 — 2026-12-05 (M7 carry; programme closure).**
  GitHub: full carry, 159 files + repo README. The first
  attempt was stopped before its carry list reached the
  receipts staging zip (built inside the tree for the
  Drive upload, then moved out — the driver snapshots its
  file list at launch and would have carried the 57 MB
  zip); the relaunched carry completed 153/159, with 5
  transient connection failures (render2.rs, scr_probe.rs,
  ste.json, wil-overview.png, M7-DISPOSITIONS.md) landing
  on single-file retries. A final 2-file follow-up carried
  the push log and the verification script itself.
  Post-push tree compare
  (`receipts/m7/verify_tree.py`: recursive tree vs locally
  computed git blob SHA-1s): 159 local files vs 160 remote
  blobs (incl. README), zero missing/extra/mismatched —
  **MATCH**. Drive: release binary `gta2-rebuild-m7`
  (1,304,808 B, md5 `8119d6f37a53e7e9ce79748fd9fc89cb`)
  to binaries/ — verified size + md5;
  `gta2-rfcs-receipts-2026-12-05-m7.zip` (57,283,377 B,
  md5 `36a9ce64c5524b0ebfa7086ea14273ef`; 89 files: both
  trees' receipts/ incl. receipts/m7/, both PROVENANCE
  files, CHARTER.md, this BACKUP.md as of Run 6) to rfcs/
  — verified size + md5. This entry was appended after
  the carry and pushed in a targeted follow-up so the
  GitHub copy of this file is current. With this run the
  programme is closed (receipts/M7-RECEIPT.md): GTA2 v1
  VERIFIED-DONE.

— Muse
