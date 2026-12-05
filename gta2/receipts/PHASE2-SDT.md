# PHASE2-SDT — GTA2 SDT/RAW audio-bank format: recovery receipt

Investigation: INV-2026-002 Phase 2 · REA lab · static analysis only,
nothing executed. Data: the operator's own copy, on-machine only, at
`~/workspace/rea-lab/sandbox/targets/INV-2026-002/extracted/game/App_Executables/data/Audio/`.
No Rockstar assets are in the recreation tree; the WAV artifacts below
live in the lab evidence dir, not the recreation tree.

## Format spec (as proven)

An **SDT** file is a flat array of 24-byte little-endian records. No
header, no trailer, no padding: file length is always a multiple of
24 and the record array is the whole file. Each record describes one
sample in the paired **RAW** file (same stem, case-insensitive):

| Field | Type | Meaning |
|---|---|---|
| `raw_offset` | u32 | byte offset of the sample's PCM in the RAW file |
| `size` | u32 | byte length of the sample's PCM |
| `sample_rate` | u32 | playback rate in Hz |
| `field4` | u32 | UNKNOWN semantics (see below) |
| `field5` | u32 | UNKNOWN semantics (see below) |
| `sentinel` | u32 | `0xFFFFFFFF` in every record of every bank |

The records **tile the RAW file exactly**: `raw_offset[0] == 0`,
`raw_offset[n+1] == raw_offset[n] + size[n]`, and the last record's
`raw_offset + size` equals the RAW length. No gaps, no overlaps, no
unaccounted RAW bytes, in all 4 banks (978 records).

**PCM**: mono, in two encodings discriminated perfectly by rate:

- `sample_rate == 5500` → **8-bit unsigned PCM** (silence = `0x80`).
  204 records (68 per level bank). 36+34+34 records have odd byte
  sizes, impossible for any multi-byte sample format.
- all other rates → **16-bit signed little-endian PCM**.
  774 records (252 per level bank, all 18 FSTYLE records).

Classification method: per-record waveform-continuity statistics
(mean |Δ| under each interpretation) over all 978 records — the
winning interpretation is smooth, the loser is noise-scale; the 10
records where both statistics are 0.0 are 10-byte runs of `0x80`,
i.e. 8-bit silence, confirming the rule with no exceptions.
**Mono** was established by the interleave alternation test: mean |Δ|
at even sample positions equals mean |Δ| at odd positions (e.g.
FSTYLE rec 0: 238.4 vs 238.4; bil rec 0: 3358.0 vs 3347.0) — a stereo
interleave would make even-position diffs (within-frame L→R) far
smaller than odd-position diffs (frame-to-frame). Signedness: 16-bit
sample means ≈ 0 over full-scale ±32767 range; 8-bit means ≈ 127.6.

**`field4`**: corpus values {0, 300, 500, 600, 700, 800, 900, 1000,
1500, 2000, 2300, 2500, 3000} — always a multiple of 100, range
0..=3000, identical census in all three level banks, always 0 in
FSTYLE. Weak correlation with sample_rate (r ≈ 0.46), weak with size
(r ≈ 0.16). Semantics **UNKNOWN** — the multiples-of-100 shape is
consistent with a percentage-like or fixed-point parameter, but no
static evidence in the SDT/RAW pair distinguishes volume, pitch bend,
priority, or anything else.

**`field5`**: 0 in 951/978 records. Nonzero in exactly 9 records per
level bank — the same indices with the same values in all three
banks: idx 17→1848, 18→2452, 20→5568, 22→5378, 36→22270, 58→30206,
60→10624, 193→18006, 318→12544. Every nonzero value is even and
strictly less than its record's `size`. That shape is consistent
with a loop-start byte offset into the sample (even = sample-aligned
under 16-bit PCM; all 9 records are 16-bit), but semantics remain
**UNKNOWN**: nothing in static SDT/RAW evidence proves a loop point
over any other in-sample offset role.

**Cross-bank structure**: bil/STE/WIL share one 320-record table
shape — identical rate/field4/field5 censuses. Substantive record
differences are confined to the rate-5500 block at indices 122–136
(sizes differ per bank — per-level content), WIL idx 179 (size 14026
vs 30406), and STE idx 185 (rate 11025, size 26624 vs 5012/25544);
all later differences are cumulative-offset drift from those.

## Per-bank validation

| Bank | SDT bytes | Records | RAW bytes | Final end == RAW len | Cumulative | Sentinel breaks | Rates (distinct) | 8-bit / 16-bit |
|---|---|---|---|---|---|---|---|---|
| bil | 7,680 | 320 | 5,998,266 | yes | yes | 0 | 22 | 68 / 252 |
| STE | 7,680 | 320 | 5,995,716 | yes | yes | 0 | 22 | 68 / 252 |
| WIL | 7,680 | 320 | 5,976,182 | yes | yes | 0 | 22 | 68 / 252 |
| FSTYLE | 432 | 18 | 568,120 | yes | yes | 0 | 1 (22050 only) | 0 / 18 |
| **Total** | **23,472** | **978** | **18,538,284** | — | — | **0** | — | **204 / 774** |

Rate census (level banks, each): 8000×114, 5500×68, 22050×52,
11025×17–18, 5012×14–15, 16000×14, 20000×10, 6000×4, 13000×4,
15000×3, 18000×3, 19000×3, 12000×2, 14000×2, 7000×2, and 1 each of
4500, 5000, 12600, 15500, 16600, 16800, 12500 (STE/bil/WIL differ by
±1 between 11025 and 5012 only, at idx 185). FSTYLE: 22050×18.

Source-file SHA-256:
- bil.sdt `b3d0878c35347c00be592af2324b64fe8d376db3ad3095119cae3bc64493cabb` · bil.raw `658a2fd7cc3c1a224b99269e8cd52fd3a48e02d819585b47ea562ca4bcc6578a`
- STE.SDT `cba31dff29cc78f9717c8f485953734e3b852a1df80dac61a4765e312eb5558f` · STE.RAW `882c21f228f9b7b1724fab3f45142d70776a32ecb6515e5429603caf2a4b57d5`
- WIL.SDT `9f103b18ab347dfd3196c8ef071ee659d4d4a93ea9524999462e9081a58ada9c` · WIL.RAW `3baa4a3a4c5dcfdae07502062bc3826be282104871f1ceb6b5ac2f6c6c51aa1a`
- FSTYLE.SDT `907206286df94f89d15abe30dc17eaaa47605e4484791d29a86ff19bfb1865b5` · FSTYLE.RAW `9fcef87dce40cdba5edb1ce5d265360417dd013e189f920bb2d2cf7d876ef9c2`

Note on the brief's "STE lowercase variants": **DISPROVEN** — the
extracted tree contains exactly 4 SDT and 4 RAW files (find over the
whole extraction); STE/WIL/FSTYLE exist only in uppercase, bil only
in lowercase. There are no duplicate copies to be identical to.

## WAV validation artifacts

Extracted from FSTYLE (all-22050 Hz, 16-bit) with a standard RIFF
header (mono, 16-bit, record's own rate), then re-read and verified:
data-chunk length equals the SDT record size and the WAV samples
match the RAW slice byte-for-byte. Location:
`~/workspace/rea-lab/results/INV-2026-002-evidence/phase2-audio/`

| Artifact | Record | Size (B) | Frames | SHA-256 |
|---|---|---|---|---|
| `fstyle_sample00.wav` | FSTYLE #0 | 47,958 | 23,979 | `8a816f67748d27e7b192504f4e427ceabb9bb01ff04cf61c523ac4d8644256c2` |
| `fstyle_sample09.wav` | FSTYLE #9 (mid-bank) | 17,190 | 8,595 | `640b8a84cba68d5e95613533875ca4eb9d3a82f5ec15d6082658873eb9ae84a5` |

## Vocals/ catalogue

97 loose `.wav` files, 3,981,066 bytes total — announcer callouts,
**not** part of the SDT/RAW bank system. All are RIFF WAV, IMA ADPCM
(format tag 17), 4-bit, 22050 Hz: 43 mono, 54 stereo. Names:
120PeopleDown, 150PeopleDown, 2ndLap, 30PeopleDown, 60PeopleDown,
90PeopleDown, AccuracyB, Armour, Back2Front, BombArmed, Busted,
CarJacker, Choctastic, CopBribe, CopKilla, CrispyCritter,
DamnSundayDrivers, Damnation, DeathToICVans, DoubleDamage, DualPist,
EatLeadDeath, Electro, ElectroFingers, Elvis, Expiditious,
FastReload, FinalLap, FlameT, Freeze, FrenzyFail, FrenzyPassed,
FryingTonite, GTA, GameOver, Genocide, GetOutJail, Grenades,
Hallelujah, Health, InsaneStunt, InstantGang, Invisibility,
Invulnerability, JobComplete, JobFail, KillFrenzy, Laugh1–Laugh9,
LaughA–LaughD, Life, MacGun, MedicalEmer, Molotovs, Multiplyer,
NiceWork, OilSlick, OohDidThatHurt, Pistolp, RaceOn, RaceOver,
RaspberryRipple, Respect, RespectIs, RocketL, Shocking, Shotgun,
SilentMG, SomethingsCookin, SorryAboutThat, SorryDidThatHurt,
SuckItAndSee, TasteMyWrath, ThatsGottaHurt, TimeExtended, TimeOut,
TimesUp, Toasted, VehBomb, VehBomb2, VehMacgun, VehMines, Wasted,
Wipeout, XinLoiMyMan, YouShotYourLoad, YoureToastBuddy (all `.wav`).

## Verdicts

| Claim | Verdict |
|---|---|
| SDT = flat array of 24-byte records, no header/trailer | PROVEN (4/4 banks, len % 24 == 0, exact tiling) |
| Record layout {offset, size, rate, f4, f5, 0xFFFFFFFF} | PROVEN (978/978 records) |
| Offsets cumulative; final end == RAW length | PROVEN (4/4 banks) |
| Sixth field is constantly 0xFFFFFFFF | PROVEN (978/978) |
| PCM is mono | PROVEN (alternation test, tested records across banks) |
| 16-bit signed LE PCM for rate ≠ 5500 | PROVEN (continuity statistics, 774 records) |
| 8-bit unsigned PCM for rate == 5500 | PROVEN (continuity + odd sizes + 0x80 silence, 204 records) |
| "All records are 22050 Hz" (first-touch impression) | DISPROVEN (22 distinct rates per level bank) |
| "STE has lowercase duplicate variants" | DISPROVEN (4 SDT files total in the extraction) |
| field4 semantics | UNKNOWN (census + correlations only) |
| field5 semantics (loop-start hypothesis) | UNKNOWN (shape-consistent, unproven) |
| Bit depth is *caused* by the rate value (vs. a per-sample flag elsewhere) | UNKNOWN — the SDT has no other candidate field; the rate rule is the only discriminator in evidence and is implemented as `inferred_bits_per_sample` |
| Which sample index maps to which in-game sound | UNKNOWN (no string/name table exists in SDT/RAW) |

## Implementation

- `src/sdt.rs` (new): `parse_sdt(&[u8]) -> Result<SdtBank>` with
  `SampleEntry { index, raw_offset, size, sample_rate, field4,
  field5, sentinel }`, `SdtCoverage` enumerating offset breaks,
  sentinel mismatches, rate/depth censuses, field4 values and
  nonzero field5 records; `sample_pcm(&SampleEntry, &[u8]) ->
  Result<&[u8]>` bounds-checked. Total parser, no panics, crate style.
- `tests/sdt_corpus.rs` (new): asserts exact SDT and RAW accounting
  for all 4 banks (record array == whole SDT; cumulative tiling;
  final end == RAW length; PCM slices reassemble the RAW
  byte-for-byte) plus the pinned census facts above.
- **Parent integration required**: add `pub mod sdt;` to `src/lib.rs`
  (alphabetically after `pub mod scr;`). The lane temporarily added
  the line to test, then reverted it; lib.rs is byte-identical to
  its pre-lane state (sha256
  `a1bb5736bcaae32c410787e30f4b45e739f000f21af931b6b62d05a2cf9d4a0d`
  before and after).

Test run (in `~/workspace/rea-lab/recreation/gta2`, offline, with the
mod line temporarily in place, on the final formatted sources):

```text
running 2 tests
test corpus_sdt_known_bank_shapes ... ok
test corpus_sdt_exact_accounting ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s
```

## Proposed PROVENANCE.md entry (for the parent to append)

Add to the per-module table:

```markdown
| `src/sdt.rs` (SDT/RAW) | The lab's own static analysis of the extracted corpus (INV-2026-002 Phase 2): 24-byte records {u32 raw_offset, u32 size, u32 sample_rate, u32 field4 (semantics UNKNOWN), u32 field5 (semantics UNKNOWN), u32 0xFFFFFFFF}; records tile the paired RAW exactly; PCM mono — 16-bit signed LE, except 5500 Hz records which are 8-bit unsigned — established by per-record waveform-continuity statistics over all 978 records in 4 banks | Own analysis |
```

And add `SDT (audio)` to the lib.rs module list in the parent's
integration commit at its discretion (not proposed as provenance text).
