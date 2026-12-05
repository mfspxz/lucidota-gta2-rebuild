# M5 RECEIPT — Audio: the playback model (CHARTER S8)

Milestone M5 of the GTA2 1-for-1 clean-room rebuild
(programme DEC-2026-D6). Scope per charter: sample-accurate
decode was already PROVEN at the format layer (Phase 2); this
milestone is the **playback model** — which record plays when,
at what rate/pitch/volume/pan, triggered by which engine
events — verified headless. **No device audio backend was
built**: device output is behind an operator decision that has
not been given. The rendered buffers in `receipts/m5/` are
offline verification artifacts, not device output.

Status: **COMPLETE within the scope stated below.**
`audio_verify` reports **ALL 17 CHECKS PASS**; the M1–M4
regression is total — the three district run receipts, the
missions report and the mains report regenerate
**byte-identical** to the committed M1–M4 artifacts, and
`m3_verify` still reports ALL PASS with the M4 summary
reproducing exactly.

Code: `engine/src/audio.rs` (bank decode, variation RNG,
positional model, offline mixer, announcer table, IMA-ADPCM
decoder), `engine/src/world.rs` (`SoundDef`, `world.sounds`,
`world.audio_log` — presentation-layer state, excluded from
`canonical()` like `tick` and `camera`), `engine/src/vm.rs`
(registration hooks in `apply_record_impl` / `apply_op_impl` /
the DISPLAY_MESSAGE arm), `engine/src/district.rs` (decoded
bank loading), `engine/src/bin/audio_verify.rs` (driver),
`engine/src/bin/m5_probe*.rs` (research probes). Artifacts:
`receipts/m5/` (`summary.txt`, `trace-bil_kh1.txt`,
`buffer-mechanics.wav`, `buffer-kh1.wav`).

## 1. The playback model, recovered

**Bank mechanics.** An SDT record's playback parameters are
its rate, its field4 and its field5 (resolved in §2). A play
draws a rate displacement bounded by ±field4, plays the PCM
at rate + displacement, and — for a looping sound — wraps at
the field5 loop-start point to the sample end (field6 is
uniformly −1 = no explicit loop end).

**Script emitters.** The SCR sound family (full-corpus census,
109 files, reproducing the Phase 2 totals exactly): SOUND
326 ×256, SOUND_DECSET 327 ×560, CREATE_SOUND 328 ×163,
PLAY_SOUND 172 ×0 (M2/M3 adjudication unchanged — it occurs
nowhere; its owning milestone stays M7 if a carrying corpus
is ever adjudicated). All three occurring commands share the
family's 20-byte shape (position, sound type at byte 16, play
type at byte 17), but their roles differ, and the differences
are measured, not assumed:

- **SOUND (326) is a name-only declaration placeholder.** Its
  identity is its own record index. Its payload area is
  compiler scratch, DISPROVEN as structured data by
  measurement: varname = 0 in 256/256, "coordinates" reach
  107,985 blocks on a 256-block map, and the bytes contain
  fragments of the mission's name strings — the same
  unused-payload phenomenon as the OBJ_DEC placeholders. (The
  record's 20 bytes are still preserved verbatim by the
  format layer; only the semantic-layout claim for code 326
  changes.)
- **SOUND_DECSET (327) is the fused declare+create form** used
  in the mains: identity = its own index; play type = 0 in
  560/560.
- **CREATE_SOUND (328) binds its object into the SOUND slot
  its varname names**: the varname equals the command index
  of the SOUND placeholder in 159/163 corpus cases (worked
  example: bil_kh2 slots 1192–1195, §4 check B4). The 4
  exceptions are all in bil_rh2, whose slots 1157–1160 hold
  OBJ_DEC-typed placeholders yet are bound by CREATE_SOUND
  #1242–1245 and referenced by FORCE_CLEANUP as items — slot
  semantics hold regardless of the placeholder's own type
  code (a compiler-side anomaly, recorded). At rest, bil_rh2
  registers exactly those four slots with sane defs
  (probe m5_probe8), corroborating the reading.
- **DELETE_ITEM on a sound slot removes the emitter** (the
  DMA manual documents removal of a PLAY_FOREVER object by
  DELETE_ITEM). No at-rest corpus run deletes a sound slot
  (0 deletions in the census, §4) — the path is implemented
  and the census is the evidence of its at-rest frequency.

**Play types** are the manual's PLAY_FOREVER ("continually
play the sound forever") and PLAY_INSTANT ("plays once and
then switches off"). The byte mapping **0 = PLAY_FOREVER,
1 = PLAY_INSTANT is INFERENCE**: the manual lists FOREVER
first, and DECSETs — level dressing created at declaration
time with no trigger — are play type 0 in 560/560, which a
play-once reading would make pointless. CREATE_SOUND splits
112 ×0 / 51 ×1. Deciding evidence: the miss2 compiler's enum
table, or the GTAMP Sounds Tutorial's worked examples.

**Announcer vocals.** The manual's "Messages which Play a
Sound" table maps 30 DISPLAY_MESSAGE ids to named files in
the loose Vocals set (1124 → JobComplete.wav, 1125 →
JobFail.wav, 5000/5015/5031/5032, 5050–5063, 5501–5510; the
manual's 5532 rows are an editing artifact and are excluded,
the duplicated 5015 row is one entry). The VM logs a vocal
event when a displayed message carries a mapped id. Corpus
census: 901 DISPLAY_MESSAGE records, 150 distinct ids, 25 of
the 30 mapped ids occur. **No at-rest or staged run in this
milestone displayed a mapped id** (0 vocal events in the
corpus census; wil_zm3's five 1125 sites sit in gameplay fail
branches its at-rest thread never reaches, and a staged
kill-the-chars attempt found no chars to kill — the mission's
waits are not char-death waits). The trigger is therefore
implemented and its inputs proven, but the vocal event line
itself is **not observed in a trace**; deciding evidence is a
playthrough trace or the host's ProcessType10_Vocals code.
The other ~67 Vocals files are triggered by simulation events
(pickups, deaths, wanted level) whose mapping is likewise
UNKNOWN (same deciding evidence).

**Engine-event SFX** (engines, horns, sirens, collisions,
weapons, cranes, trains, ped voices, police radio) exist in
the host as named subsystems (Phase 3 census: sound_obj
methods ProcessType7_Weapon, HandleCarEngineSound,
HandleSirenActivationSound, PoliceRadioMessageGeneration,
…; cSampleManager::PlayAtIdx / PlaySampleRange / PlayVocal,
SetChannelVolume/Pan/Frequency, the 3D-position family,
FadeOut, the stream family). Their **sample-selection tables
(InitSampleForType / samp_idx_for_model / GetSirenSampleIdx)
live in the binary and were not recovered** — event → record
selection for simulation events is UNKNOWN (deciding
evidence: Phase 3-grade RE of those functions). The audio
subsystem is 272 of the v10.5 host's functions; the import
surface is mss32.dll (Miles Sound System), 52 imports.

**Positional playback.** That distance volume and pan exist
is PROVEN (the manual: sound objects "have volume, get
loud/quiet as the player approaches"; the host:
ComputeEmitterDistanceSquared, CalcVolume/VolCalc,
ComputePan, SetChannel3DPosition/Volume/Frequency/
Distances). The **curves are not in the evidence**. Following
the M4 light-blend precedent, the renderer applies a stated
model, labelled INFERENCE: gain = 100 / (100 + d²) over
distance² in blocks (the input ComputeEmitterDistanceSquared
names), pan = lateral offset clamped at 16 blocks, linear pan
law. The trace carries the proven inputs (positions,
distances); the original's CalcVolume/ComputePan curves stay
UNKNOWN (deciding evidence: those functions' code).

## 2. field4 / field5 — RESOLVED (Phase 2's UNKNOWNs)

opengta2 (MIT; a charter-approved cross-check source) defines
its SDT struct over the same 24 bytes as {Offset, Size,
SampleRate, **VariationSampleRate**, **LoopStart**,
**LoopEnd**}, and its SoundLibrary applies the variation per
play as `rate += random.Next(-Variation, +Variation)`. The
host census names the matching manager methods
(GetLoopStart/GetLoopEnd/SetChannelLoopPoints;
GetRandomDisplacement/ConvertToPlayBackRate/
AdjustPlaybackRate). The identifications were then tested
against the record census (all 978 records, 4 banks):

- **field4 = playback-rate variation range (Hz).** Necessary
  condition holds: field4 ≥ sample_rate in **0/978** records
  (a ±Hz variation ≥ the rate could drive the rate
  nonpositive). field4 = 0 in 447/978; **all 204 8-bit
  radio-chatter records have field4 = 0** (pitch variation
  would garble speech — consistent); 531/774 16-bit records
  have field4 > 0; the FSTYLE frontend bank is all-zero
  (fixed pitch — consistent). The bound and the per-play draw
  are PROVEN-grade triangulated; the exact distribution shape
  (uniform over ±field4) rests on opengta2's usage and is
  **INFERENCE** — the model draws uniformly from a seeded LCG
  (a deterministic substitute; the original's RNG is not
  recoverable, and no sequence claim is made).
- **field5 = loop-start byte offset.** Wrap-continuity test:
  for all 27 nonzero-field5 records, the wrap jump
  |x[last] − x[field5]| is far smaller than the median
  random-alignment jump |x[last] − x[j]| in **27/27** records
  (e.g. bil #20: 51 vs median 7,192) and ≤ the median
  adjacent-sample difference in 18/27 — the authored-loop
  signature; a cue-point or other-offset role would not show
  end→offset join smoothness in 27/27. All nonzero field5 are
  even (sample-aligned under 16-bit PCM), < size, and the 9
  loop records per district bank are identical content across
  banks. **PROVEN** (triangulated).
- **field6 = loop end, stored −1 in 978/978** — reframed from
  Phase 2's "sentinel": under the same layout it is the
  LoopEnd field whose corpus value is uniformly −1 = "no
  explicit end" (the loop region runs to the sample end).

**Type → bank index remains UNKNOWN.** Script sound types
span 3..49. Type == index is neither proven nor excluded
(short bank samples looped forever are plausible machinery
hums; the banks' shared 320-slot shape with per-district
content swaps fits a fixed sample map; script types never
reference the 8-bit radio block ≈ indices 68–136 — also
consistent). Deciding evidence: InitSampleForType's table in
gta2.exe, or gta2_re published sound-type data. The scheduler
therefore takes the bank index as a parameter; scenario B's
buffer renders pass `sound_id` as the index **under that
labelled hypothesis only**, and no type==index render is
presented as proven anywhere in this milestone.

## 3. Implementation

- `audio.rs`: `Bank::from_bytes` decodes a whole bank through
  the format layer (8-bit → (b−128)<<8; 16-bit LE direct;
  field5 → loop-start samples). `Rng` (LCG, Numerical Recipes
  constants — the M4 generator family) draws displacements in
  [−v, +v). `Mixer` starts voices from script defs (bank index
  supplied by the caller) or raw PCM (vocals), positions them
  against a listener under the stated gain/pan model, and
  renders stereo at 22050 Hz (the modal bank rate and the
  Vocals rate — a renderer convention, not a claim about the
  Miles mixing rate) with an integer phase accumulator,
  loop wrap at the loop-start point, per-voice event records
  (start/end frames, effective rate, displacement, gain, pan),
  and a hard-clamped sum. `vocal_for_message` carries the
  30-id announcer table; `decode_vocal_wav` is a from-spec
  MS IMA-ADPCM decoder (mono + the documented stereo group
  interleave), trimming to the fact chunk's frame count.
- VM wiring: SOUND_DECSET registers in `apply_record_impl`
  (key = own index); CREATE_SOUND and DELETE_ITEM act in
  `apply_op_impl` (key = varname / operand); DISPLAY_MESSAGE
  logs mapped vocal events in `state_effect_impl`.
  Registrations log on transition only (a re-executed
  identical declaration is a refresh, not a new creation —
  the M1 spawn rule). Sound state is presentation-layer
  state: `world.sounds` / `world.audio_log` are excluded from
  `canonical()` like `tick` and `camera` — and the regression
  below proves that choice byte-for-byte.
- `district.rs` now also carries the decoded bank
  (`District.audio`); a bank that fails to decode leaves the
  M1-era counts standing, never a load failure.

## 4. Verification — `audio_verify`, 17/17 PASS

- **V (vocals).** All 97 Vocals WAVs decode; **97/97 files
  carrying a fact chunk match its frame count exactly**
  (4,584,556 frames total) — the decoder, including the
  stereo block layout, is verified against the files' own
  accounting. All 30 announcer-table files exist.
- **A (bank mechanics, by index — no hypothesis).** A1: the
  loop record bil idx20 (rate 15000, loop_start 2784, 7,315
  samples) renders **sample-exact against an independent
  phase/loop simulation** written in the driver, wrap at the
  field5 point included. A2: the variation record idx41
  (rate 22050, field4 2000) draws displacement −836 under the
  seeded RNG (independently recomputed in the driver), plays
  at eff_rate 21214, and its INSTANT voice ends at frame
  6318 — exactly the predicted ⌈len·R/eff⌉. A3: a three-voice
  positional mix equals the clamped sum of its solos to
  within ±1 LSB (per-voice rounding; max |diff| measured 1).
- **B (mission slice).** B1: bil main's 78 DECSET records
  register exactly — every def in `world.sounds` matches a
  recount from the program itself. B2: bil_kh1's three
  CREATE_SOUND emitters register in an at-rest run with exact
  defs (slots 1201–1203, type 5, play_type 0, at
  (104,196,6), (101,202,6), (107,202,6)) and their creation
  events are in the trace. B3: their buffer render (bank
  index = type, labelled hypothesis) is non-silent with the
  predicted rates (bank[5]: rate 22050, variation 0). Note:
  the kh1 buffer peaks at full scale — three same-sample
  voices at gains 0.85–0.92 sum past i16 and the stated clamp
  applies; the artifact is a verification buffer, not a
  master. B4: bil_kh2's four CREATE_SOUND records are
  censused from its program (slots 1192–1195, type 33,
  play_type 0, the four phone-booth positions at z 6.0); its
  at-rest thread waits in its LOCATE loop (#1300) and never
  reaches them (probes m5_probe6/7) — which is why the
  registration proof runs on kh1/km3/rh2/zm2 instead.
- **C (corpus census).** All three districts' mains + all 67
  missions at rest: **147 emitter creations** — reconciling
  exactly as 133 DECSET (bil 78 + ste 33 + wil 22) + 14
  mission CREATE_SOUND (bil_kh1 3, bil_km3 3, bil_rh2 4,
  bil_zm2 2, ste_rm3 1, ste_ze1 1) — **0 deletions, 0 vocal
  events** (see §1 for the vocal reading).
- **D (determinism).** Two fresh bil+kh1 runs produce
  identical traces; both buffers reproduce their SHA-256
  (kh1 `dcf2f93c…`, mechanics `2ad706b8…`).

**Regression (M1–M4).** The engine's district runs
regenerate `receipts/run/{bil,ste,wil,missions,mains}.json`
**byte-identical** to the committed artifacts — the fixed
point hashes stand (bil `0688ff88…`, ste `bd10541e…`, wil
`7b08d475…`), so the M5 VM changes are provably inert with
respect to canonical simulation state. `m3_verify`: ALL
PASS. `render_m4` summary: identical. `cargo test`: pass.

## 5. Carried UNKNOWN (deciding evidence named)

1. **Type → bank index** — InitSampleForType's table in
   gta2.exe, or gta2_re sound-type data.
2. **Gain/pan curves** — the host's CalcVolume / VolCalc /
   ComputePan code (Phase 3-grade RE).
3. **Play-type byte mapping** (INFERENCE, §1) — the miss2
   compiler's enum table or the Sounds Tutorial's examples.
4. **Variation distribution shape** (INFERENCE; the bound is
   proven) — the host's RandomDisplacement code.
5. **Announcer trigger in a live trace** and the
   event→vocal mapping for the ~67 non-table files — a
   playthrough trace, or ProcessType10_Vocals /
   HandleVocalStreamSwitching code.
6. **Simulation-event sample selection** (engines, sirens,
   weapons, radio, …) — InitSampleForType /
   samp_idx_for_model tables.
7. **Tick wall-clock duration** (carried from M3) — no timing
   function exists in the Phase 3 host account.
8. **Device output** — operator-gated by charter; not
   attempted.

## 6. Operational notes

- The estate home quota (EDQUOT, os error 122) exhausted
  repeatedly during this milestone while `df` showed 34 GB
  free — other lanes' writes, not this programme's (its whole
  tree is ~104 MB). Work continued by freeing this
  programme's own regenerable build caches (the format
  layer's `target/`, 142 MB, and the rebuild `target/`,
  100 MB — both regenerated since) and by building with
  `CARGO_TARGET_DIR=/tmp/m5-target` (EXTRA STEP, labelled:
  a quota workaround, not the standard path). No other
  programme's data was touched.
- Probes m5_probe.rs–m5_probe4.rs are the pre-compaction
  research trail (sound-family census, linkage, the rh2
  anomaly); m5_probe5.rs the DISPLAY_MESSAGE census;
  m5_probe6–10 the kh2/kh1 staging and tick investigations
  cited above.

— Muse
