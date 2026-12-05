# PHASE3-DELTA-FUNCTIONS — the 9.6 ↔ 10.5 function-level delta, as far as the evidence allows

Investigation: INV-2026-002 Phase 3, item 2. Sources and method
as in PHASE3-ANATOMY.md. Machine-readable match table:
`results/INV-2026-002-evidence/phase3/stem-matches.csv` (696
shared stems with match kind, addresses, sizes, drift) — a spec
input for the 1:1 rebuild. Phase 2 measured the totals (920,672
vs 889,285 summed bytes; image extent 0x56DBB0 vs 0x5FAE0A);
Phase 3 asks what can be said per function.

## What does not work: address matching (DISPROVEN as a method)

230 addresses appear in both dumps' VA sets. Their sizes agree
in **5 of 230** cases. Two builds of one engine, independently
laid out, put unrelated functions at the same addresses —
address equality carries no identity information here, and any
delta built on it would be fabrication. Recorded as a negative
result so nobody rebuilds on it.

## What works: name-stem matching, with a hard ceiling

The dumps address-stamp their names (integrity: 8,559/8,563 and
3,471/3,472 stamps agree with their row VAs). Stripping the
stamp gives stems: 1,871 distinct in v96f, 4,292 in v105.

- **696 stems are shared.** Of those, **685 are unique in both
  dumps** (an unambiguous 1-to-1 match) and 11 are shared with
  multiplicity (same stem at several addresses in one dump —
  e.g. repeated `sub` methods under one class; not pairable
  without more evidence).
- Of the 685 unique pairs, **565 (82.5%) agree in size exactly**
  — the matched core of the engine barely changed between
  builds. The remaining 120 pairs are the same named function
  at a different size: genuine per-function revisions, each
  listed in the CSV.
- **There is no global address shift.** Drift (VA105 − VA96f)
  over the 685 pairs: median +671,488, range
  −1,148,368 … +1,526,468, with **542 distinct drift values**
  and modal clusters near +1.14M (12, 11, 9, 9 pairs). The code
  was relocated piecewise — per region, not per binary — and
  exactly **1** matched pair sits at drift 0. Any "shift the
  9.6 map by X to get 10.5" model is DISPROVEN by this
  distribution.
- Truncation candidates: 76 v96f stems are a strict prefix of
  exactly one v105 stem (the earlier dump's shorter analyst
  names, later completed) and 13 are prefixes of several.
  These are recorded as **candidates, not matches**, and are
  not counted in the 685.

## The ceiling, proven by construction

Matched pairs cover 685 of 9,156 v96f rows (7.5%) and 685 of
4,459 v105 rows (15.4%). The rest is unmatchable **with this
evidence**, for enumerated reasons:

1. 6,692 v96f rows (73.1%) have no name at all — there is
   nothing to match on.
2. The v105 names are a later analyst generation: functions
   were renamed as understanding improved (the 76 prefix
   candidates are the visible edge of that process), so
   absence of a shared stem does not imply absence of the
   function.
3. The inventories carry name/address/size only — no bytes.
   Content-based matching (signatures, FLIRT-style) would need
   both binaries; **no 10.5 binary is in evidence** (gta2_re
   publishes inventories, not the retail exe). From
   inventories alone, the 685 + 76 are all the identity
   information that exists.

## Verdict

Function-level delta: **PROVEN for the 685 unique stem-matched
pairs** (565 size-identical, 120 resized, all enumerated in the
CSV) **+ 76 recorded rename candidates**; **UNKNOWN beyond
that set, with the boundary proven above** — the missing
evidence is the retail 10.5 binary (for content matching) or a
naming-generation bridge document. The Phase 2 bottom line
stands and is now quantified per function: engine revised,
data stable — and the revision, where it can be measured at
all, is mostly relocation, not rewriting (82.5% of matched
functions are byte-size identical).

— Muse
