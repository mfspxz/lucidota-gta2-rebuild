# M4 RECEIPT — Renderer completeness (CHARTER S7)

Milestone M4 of the GTA2 1-for-1 clean-room rebuild
(programme DEC-2026-D6). Scope per charter: sprites, animation,
lighting, HUD/text, camera. Acceptance shape: region renders at
SPRITE fidelity; animation and light state traces; the
rotation/orientation convention resolved against documented
behaviour or carried UNKNOWN — never guessed.

Status: **COMPLETE within the scope stated below.** All renders
are of the M3 engine's live world state (each district's main
script run to its fixed point), not static map dumps. The M3
fixed-point state hashes reproduce unchanged under the M4 code
(bil `0688ff88…`, ste `bd10541e…`, wil `7b08d475…`), `cargo
test` passes, and `m3_verify` still reports ALL PASS — the one
VM change (POINT_ONSCREEN) is inert until a camera exists.

Code: `engine/src/sprites.rs` (sprite bank), `engine/src/anim.rs`
(animation/light state machines), `engine/src/render2.rs`
(sprite-fidelity renderer + HUD), `engine/src/bin/render_m4.rs`
(driver), `engine/src/world.rs` (camera state),
`engine/src/vm.rs` (POINT_ONSCREEN). Research probes:
`engine/src/bin/m4_probe*.rs`. Artifacts: `receipts/m4/`
(18 PNG frames, 6 trace files, `m4-summary.json`,
`render-m4-run.log`).

## 1. Sprite layer — PROVEN

- **Layout.** Sprites live in 256-wide page space in SPRG:
  pixel (x, y) at `SPRG[ptr + y*256 + x]`. Corpus measurement
  over all 2,089 entries: 0 overlaps, 0 out-of-bounds, byte
  coverage exactly Σw×h = 1,779,223. Tight packing is
  DISPROVEN (1,037,310 collisions).
- **Palettes.** Virtual bases are the cumulative sums of the
  PALB counts (992, 2089, 37, 53, 6, 1, 15, 9): tile 0, sprite
  992, car_remap 3081, ped_remap 3118, code_obj_remap 3171,
  map_obj_remap 3177, user_remap 3178, font_remap 3193. Sprite
  bases from SPRB (77, 474, 552, 90, 173, 723): car 0, ped 77,
  code_obj 551, map_obj 1103, user 1193, font 1366. A sprite's
  default palette is PALX[992 + n]; index 0 is transparent.
  Font glyphs through this path reproduce the orange GTA2
  font (Phase 2 contact-sheet method), and font 0's first
  character is measured = 33 ('!') by a four-point fit
  (offsets 0/1/16/24/32/57 = !,",1,9,A,Z); space has no glyph.
- **Cars.** Sequential assignment in CARI order (GBH Style
  Format §10 note) is proven numerically: the `sprite` fields
  sum to exactly the SPRB car count, 77; every car has 0 or 1
  sprites (6 share a predecessor's). Entity model → CARI entry
  by model number; the CARI model set is sparse (83 entries,
  models up to 86).
- **Remap palettes — INFERENCE (numeric fit).** The script
  remap word is not an index into the car's CARI remap list:
  8 of the 23 live cars carry words (25, 28, 29) beyond their
  car's list length (max 20). Read as a direct remap-area
  number, every live word lands inside its area (car area 37
  palettes, words 0..=29; ped area 53, words 0..=25; −1 = no
  remap also occurs). The renderer uses area_base + word,
  falling back to the default palette outside the area. The
  CARI lists then read as the set a car may take. Labelled
  inference; the deciding evidence would be the game's own
  remap application code (Phase 3 territory).
- **Code objects.** Script-object models (25..=294 live) all
  fall inside the code-object sprite area (552 sprites) and
  are drawn by direct indexing, sprite = 551 + model — a
  range fit, labelled inference. Two live "car" entities have
  out-of-CARI models (bil 266, ste 234) and are drawn through
  the same fallback (census key `cars_drawn_codeobj_fallback`);
  what those models are in the original is UNKNOWN.
- **Map objects.** OBJI cumulative assignment in file order;
  ste's 10 MOBJ (all type 3, rotation 0) render at their
  Fix16 (1.8.7) positions — all 10 drawn in the dedicated
  `ste-mobj-t0.png` frame (window (50, 145), PNG `ce1a7c73…`).
  Rotation→view selection within a model's sprite run is
  undocumented; the corpus exercises only rotation 0 and
  view 0 is drawn.
- **Deltas — mechanism PROVEN, selection UNKNOWN.** DELX sizes
  sum to exactly the DELS length (202,947). Record offsets are
  RELATIVE in page space (cursor += offset, write, cursor +=
  len): all 819 non-empty sets consume exactly and stay in
  bounds (819/819); absolute-tight (258/819), absolute-page
  (10/819) and relative-tight (90/819) are DISPROVEN.
  Applying set 0 changes 246–702 pixels on sprites 0–4. Which
  set a damage/wreck state selects is not documented — the
  renderer does not apply deltas to live cars; the wreck →
  delta mapping stays UNKNOWN.
- **Peds — position/palette PROVEN, glyph identity UNKNOWN.**
  No evidence anywhere (style document, Phase 3 host account,
  corpus) maps a char's occupation to a ped sprite. Chars are
  drawn at their live positions with the first ped-area
  sprite through the ped-remap palette mechanism. The
  occupation→sprite mapping is carried UNKNOWN, with the
  deciding evidence named: the game's char-creation table
  (Phase 3-grade RE) or a documented occupation table.

## 2. Animation — PROVEN (documented semantics, traced)

GBH Map Format §8: `frame_rate` = game frames per animation
frame; `repeat` = plays, 0 = forever; `base` marks the tile.
Implemented as a pure function of tick in `anim.rs`; traces
over ticks [0, 600) for every animation of every district are
in `receipts/m4/{bil,ste,wil}-anim-trace.txt` (SHA-256
`4ac88ddf…`, `9d6fce67…`, `275ad801…`). Census: bil 16, ste 14,
wil 11 animations — **all with repeat = 0**; the finite-repeat
path is implemented from the document alone and is
uncorroborated by the corpus, and its end state (base tile
reshown) is a stated choice the document does not cover.
Frame advance is visible in renders: wil downtown differs
between tick 0 and tick 2 (frame_rate-2 animations), and the
bil downtown pair differs at tick 20 through light state
(below). The tick = game-frame identification is the
documents' own vocabulary (the scripting manual counts DELAY
in "game cycles", the same unit M3 proved tick-exact); the
tick's wall-clock duration remains UNKNOWN (M3).

## 3. Lighting — model documented, blend INFERENCE

GBH Map Format §9 implemented in `anim.rs`: on_time = 0 →
steady on; otherwise on/off phases of on_time/off_time game
cycles; ARGB colour (alpha unused), radius in Fix16 blocks,
intensity 0–255, spherical only. Traces:
`receipts/m4/{bil,ste,wil}-light-trace.txt` (SHA-256
`cb02ec0c…`, `cbe415f2…`, `e1476a25…`). Census: bil 1,646
lights (1,606 steady, 40 animated: 32× (40,40), 8× (20,20));
ste 1,743 (1,729 steady, 14 animated); wil 1,982 (all
steady). The bil on-count over time cycles 1646 → 1638 →
1614 → 1606 with period 80, exactly the two animated classes
phasing. Per-parameter UNKNOWNs, carried explicitly:

- `shape` variance: the original's RNG is undocumented. The
  module models it with a per-light LCG (deterministic, so
  traces are reproducible); **no shipped light exercises it**
  — the only shape ≠ 0 light (bil, shape 51) has on_time 0
  and is steady by the document's own rule.
- Falloff/blend: how a light's colour and intensity combine
  with the ground is not documented. Renders apply a stated
  model — additive, intensity/255, linear falloff to the
  radius — labelled INFERENCE.
- Lid lighting levels (face bits 10–11; 0 normal, 1–3 darker)
  are documented as levels; the darkening curve is not. The
  renderer applies factors 1.00 / 0.78 / 0.58 / 0.40 — a
  stated model, INFERENCE.
- Initial phase: lights start ON at tick 0 (stated choice).

## 4. Camera + onscreen conditions — PROVEN (state machinery)

`World::set_camera` stores the camera rectangle (SCR_f,
half-open) and populates `onscreen_items` with the entities
inside it — the population M3 left to M4. Camera frames:
bil `{1}`, ste `{1, 457, 458, 459, 20278}`, wil `{1}`
(player + whoever is in frame; ste's frame genuinely catches
three gang chars and an object). POINT_ONSCREEN, hardcoded
false at M3, now evaluates genuinely over the rectangle; its
payload is three SCR_f i32s (x, y, z), measured on all 12
corpus sites (e.g. bil_kh2 #1503 = (232.5, 61.5, 3.0)); the
z operand is carried untested (which z-planes the original
camera tests is UNKNOWN). End-to-end mission proof is
**inconclusive, honestly recorded**: bil_kh2 standalone runs
with and without a camera over its two points produce
identical outcomes because the thread stalls at #1299, before
any POINT_ONSCREEN gate — the deciding run would need the
mission progressed past #1299, which needs gameplay inputs
the headless model does not have. The camera is renderer
state and, like `tick`, is excluded from `canonical()`; the
M3 hashes above prove the simulation is untouched by it.

## 5. HUD + text — PROVEN (path), layout stated

- **Brief resolution — PROVEN.** DISPLAY_BRIEF's operand is a
  `brief_id` (payload schema), and brief ids are numeric GXT
  keys: bil's live brief 3230 → e.gxt["3230"] = "So you made
  it to the Industrial District…", ste's 6146 → the
  Residential District welcome, 3724/2900 likewise. (The main
  string table is a red herring for briefs — it holds
  filenames, zone keys and gang names.) e.gxt carries 2,595
  keys; the four shipped tables total 5,592.
- **HUD content is live state**: score and multiplier from
  the world (0 and 1 at every district's fixed point — the
  mains award neither), gang respect with names resolved
  through the main string table (respect keys are the gang
  name string ids: bil 45–48 = krisgang/zaibgang/russgang/
  islagang, values {1, 1, 1, −5} exactly as M3 left them),
  the navigation zone at the player resolved through the GXT
  (zone names are keys: "m14" → "Tedium", "m28" → "Morton",
  "m42" → "Avalon"; smallest containing zone wins, per the
  map document §5), and the active brief text. wil's main
  emits no brief, so wil's HUD honestly shows none.
- **Text rendering** uses font 0 glyphs (the measured display
  font) decoded through the sprite path. GXT values carry a
  leading non-ASCII control char (stripped; its semantics are
  UNKNOWN) and '#' highlight markers (stripped; which colour
  a highlighted span takes is UNKNOWN). HUD placement,
  glyph tracking (2px), space width (8px) and line height
  are presentation choices — the original's HUD layout and
  text metrics are not in the format evidence.

## 6. Rotation — convention RESOLVED, sprite front UNKNOWN

- **Angle system — PROVEN (DMA's own text).** The DMA
  scripting manual §2.3: 0° = S, 90° = E, 180° = N, 270° = W
  (degrees). The live-state census fits degrees and no Ang
  scaling: all 50 live entity rots lie in [0, 360) and
  cluster at 45° multiples ±2° (0, 90, 92, 133–137, 180,
  181, 223–225, 270, 314–316). Map-object rotation is Ang8
  (256 per circle, GBH Map Format §6) — a different, also
  documented, unit for a different field. Cars are rotated
  by (180 − rot)° clockwise in screen space under the
  front-up assumption below; multiples of 90° take an exact
  integer path.
- **Stored-sprite front edge — UNKNOWN.** Whether a car
  sprite's front points at the top or the bottom of its
  stored image is stated nowhere found. The CARI window
  offsets put the front window consistently on the
  positive-offset side (fw > rw for all 83 cars) but do not
  say which image edge that is. The natural discriminator —
  traffic-arrow flow on the car's own block — was measured
  and does not discriminate: 10 bil cars sit on
  single-arrow blocks (all red arrows; ste/wil cars sit on
  none) and **0 of the 10** lie within ±15° of the arrow
  heading *or* its opposite under either hypothesis (the
  arrows belong to route networks, not to these cars'
  headings). Renders therefore draw front-up as a stated
  assumption; a 180° error would flip every car and nothing
  else. Deciding evidence: the game's sprite-blit/rotation
  code (Phase 3-grade RE of gta2.exe) or a reference capture
  of a known-heading car.
- Tile face rotation keeps the format layer's convention
  (clockwise per step, stated not verified at Phase 2) —
  unchanged, and the base check below pins everything else
  about the tile layer.

## 7. Renders and verification

Per district (all at the M3 fixed-point world state):
spawn region 8×8 (the M1 window), downtown 24×18 at tick 0
and at the first tick whose frame provably differs (or 240),
entity region 24×18 (densest live population), car region
24×18 (centred on the lowest-slot live car), camera frame
24×18 with HUD. Downtown rule: max(lights + 16·entities)
over interior windows (16-block edge margin), ties to the
smallest (y0, x0) → bil (22, 88) score 122, ste (98, 110)
score 98, wil (118, 126) score 45. Rejected rules, measured:
unrestricted light argmax → map-edge depots; any
animation-weighted score → open water (the large animations
are lakes/rivers); filled/tall fabric scores saturate (the
city is uniformly built; the border is a solid wall).

**Determinism — PROVEN.** Two full driver runs produce
byte-identical logs and byte-identical artifact trees
(`diff -r` clean). Frame hashes (PNG SHA-256; RGB hashes and
full table in `receipts/m4/m4-summary.json`):

| frame | bil | ste | wil |
|---|---|---|---|
| spawn 8×8 t0 | e0250aee… | 952fecec… | 777150b5… |
| downtown t0 | 76bc62e5… | 74f95fdd… | 4f50f5e9… |
| downtown t2nd | 85875212… (t20) | 74f95fdd… (t240, unchanged) | 4f50f5e9… (t240, unchanged) |
| entities t0 | 6fed65d0… | 74f95fdd… | 5df50658… |
| car t0 | 927d9b16… | a4db5401… | d7ff0140… |
| car t240 | 0cad6edf… | a4db5401… (unchanged) | da94a6e9… |
| mobj t0 | — | ce1a7c73… | — |
| camera+HUD t0 | f75894d3… | 56ac0089… | fa2d2e01… |

Frame change across ticks, where a window has animated
content: bil downtown differs at t20 (animated lights
toggle: 17 → 14 applied), and both bil's and wil's car
regions differ at t240 (animated tiles: 27 and 118 cells).
In the final downtown windows of ste and wil nothing
animates, so those pairs are identical, as are ste's car
frames; the animation proof for those districts rests on
the traces (§2), which cover every animation and every
light in every district. Draw censuses are in the run log:
cars drawn bil 5 + 1, ste 1 (code-object fallback), wil 1;
chars bil 1, ste 4, wil 1; script objects bil 1, ste 1,
wil 2; map objects ste 10/10.

**Base check — PROVEN.** With every M4 layer off, the new
renderer reproduces the format layer's Phase 2 region render
byte-for-byte over all three spawn windows (bil `036a17a0…`,
ste `a1e84a84…`, wil `4dff2de7…`, MATCH ×3). The M4 tile
layer is the Phase 2 layer, extended — not a re-implementation
that could drift from it.

**Visual-diff narrative vs M1.** M1's spawn regions
(bil PNG `f5bddcb3…`, ste `606d906e…`, wil `6f73450f…`) are
the same tiles with nothing on them: no entities, no light,
no shade, no animation state. M4's spawn frames (different
hashes, as they must be) add the player ped standing at the
spawn point through the ped-remap palette, light pools from
the LGHT model (6/11/9 lights applied), lid shading levels,
and animated tiles at their tick-0 frames. The overview
renders are unchanged M1 products; what sprite fidelity
adds, region by region, is exactly the world: cars with
their remap colours parked on the roads the overview only
averages (bil downtown: five cars, a code object, the player,
on streets the M1 overview shows as flat colour), peds on
pavements, light glow pooling on the ground at night-side
blocks, and water/neon tiles mid-animation instead of frozen
at their base frame.

## 8. Verdicts carried forward

- S7's acceptance is met as scoped above; the row in
  CHARTER.md is re-verdicted **PROVEN at M4 scope** on the
  strength of: sprite fidelity PROVEN for tiles/cars/objects/
  map objects, animation and light state machines PROVEN
  against the documents with traces, HUD/text path PROVEN,
  camera state machinery PROVEN.
- Carried UNKNOWN, each with its deciding evidence named:
  stored-sprite front edge (180° ambiguity); ped
  occupation→sprite identity; wreck/damage→delta-set
  selection; remap-area reading (inference, numeric fit);
  code-object direct indexing (inference, range fit);
  light falloff/blend curve and lid shading curve
  (inferences, stated factors); shape-variance RNG; GXT
  control-char and highlight semantics; HUD layout/metrics;
  POINT_ONSCREEN z test and its mission-level end-to-end;
  tick wall-clock duration (from M3).

— Muse
