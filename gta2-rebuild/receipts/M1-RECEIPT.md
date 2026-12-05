# M1 RECEIPT — boot, load, render, tick

Programme DEC-2026-D6 (the INV-2026-002 closer). Milestone M1 as
chartered: the rebuild boots headless, loads a district from the
operator's own copy of the game data, renders it through the
format layer's Phase 2 renderer, and ticks the game loop — the
SCR VM executing the district main script (declaration sweep,
then repeated main-thread passes to a fixed point).

Run: `gta2-rebuild --out receipts/run` (defaults: districts bil,
ste, wil; 100,000-step cap per pass; 60-pass cap). Machine
reports: `receipts/run/{bil,ste,wil}.json`; frames:
`receipts/run/{district}-overview.png` and
`{district}-spawn-region.png`. Re-running produces byte-identical
JSON (verified: bil.json diffed across two runs, no differences).
The engine's SHA-256 implementation was verified against
`sha256sum` on the emitted PNGs (bil overview and spawn region
match exactly), in addition to its FIPS 180-4 unit vectors.

## Load (per district, from the operator's extracted Classics tree)

| | bil | ste | wil |
|---|---|---|---|
| Main script commands | 1,060 | 1,490 | 1,266 |
| Script strings | 72 | 49 | 79 |
| Tiles / sprites / cars (STY) | 992 / 2,089 / 83 | same | same |
| Zones / lights (GMP) | 189 / 1,646 | 113 / 1,743 | 175 / 1,982 |
| Audio bank | 320 samples / 5,998,266 B RAW | 320 / 5,995,716 B | 320 / 5,976,182 B |
| GXT text keys (shared table) | 201 | 201 | 201 |

Counts agree with the Phase 1 census of the same files.

## Render (Phase 2 renderer path, unchanged)

Overview = 256×256 blocks, one pixel per block, tile-average
colour. Region = 8×8 blocks at full 64×64-per-block resolution
centred on the player spawn, flip/rotation applied.

| District | Overview RGB SHA-256 | Overview PNG SHA-256 | Spawn-region PNG SHA-256 |
|---|---|---|---|
| bil | `7932bc11c6c12127e89bd3529ec31ad71185ccdb2d20ba96aad103650afb981a` | `d1e8e1b29ac0392910f083d04429e098840263f979eef631f78f5e7e030b34e5` | `f5bddcb3b343d87acdc3d6bf433913345231d580c0154f0570fea092f76f85bd` |
| ste | `71cd855e1bf9f47ca5fd93a2c766257be3741ea627193885e4548b3f118481d7` | `33651924015e986c78c1fcdfb8b2b0e46a5f533fa28c6bfab1388086b9025371` | `606d906e13b9c3d124466fdecea5ea1be1dbf8298a5f723ca87f8d2aeea3f9ce` |
| wil | `9dbec8ab0daeb27aa9e4481ec86c026a5060dc807b7a078be552a4b9de2ff2d0` | `35dc237c81b8aa05d8f33068755964bdca2ed3dcef17a4264bf18d737a029e96` | `6f73450fba6fa1acdbf3c586cc3a7083d1abe838f04ea92e692d5f96aadd6863` |

## VM execution

Declaration sweep (index order over the pre-LEVELSTART region;
function bodies registered, not executed):

| | bil | ste | wil |
|---|---|---|---|
| Commands swept | 916 | 664 | 1,178 |
| Functions registered | 39 | 19 | 42 |
| Dormant body commands counted | 160 | 150 | 402 |
| Walked without M1 semantics | 717 (47 kinds) | 495 (53 kinds) | 733 (53 kinds) |

Main-thread passes (state persists between passes; spawn identity
is index-keyed, so re-executed declarations refresh in place):

| | bil | ste | wil |
|---|---|---|---|
| Pass steps | 102 → 100 | 272 → 150 | 91 → 91 |
| Pass ends | LEVELEND, LEVELEND | LEVELEND, LEVELEND | LEVELEND, LEVELEND |
| Converged (fixed point) | yes, pass 2 | yes, pass 2 | yes, pass 2 |
| Entities placed (distinct) | 458 | 379 | 398 |
| Non-zero variables at rest | 1 | 2 | 0 |
| Final state-trace SHA-256 | `ea3b0ba4611837fe5e1b6eda9c26406a12790de73412b2777d8de1a9fe705a94` | `6736a3354c279ec3f83ea36979c1e28fbf74be4cd48d5f0cbe78f114668404ed` | `66e286872263f50603174a5e55b849ce54915777b473425485c36020f653e90d` |

The pass dynamics are visible in bil: pass 1 fires the
first-time guard (S_EQUAL_I on counter 160 is true; DISPLAY_BRIEF
and SET_COUNTER_INT 160:=1 execute), pass 2 takes the other
branch and is 2 steps shorter, and the end-of-pass state hash is
already stable — the fixed point is reached by mutation in
pass 1 and confirmed in pass 2.

Player spawns decoded from PLAYER_PED (command index 1 in all
three): bil (44.5, 102.0, z 2.0, rot 0); ste (113.5, 124.7,
z 255.0, rot 1) — z raw is 255×16384, the SCR_EMPTYCOORD sentinel
value from the published helpers, recorded as-is; wil (159.5,
139.5, z 2.0, rot 180).

VM trace sample (bil, main pass 1, first steps — full traces in
the JSON reports):

```
0978 CREATE_GANG_CAR2 varname=456 … pos.x=8.5 pos.y=189.5 pos.z=3.0 rot=315 remap=2 car_id=70 trailer_id=65535
0979 CREATE_GANG_CAR2 varname=457 … pos.x=238.8 pos.y=140.2 pos.z=2.0 rot=135 remap=-1 car_id=86 trailer_id=65535
0980 CREATE_GANG_CAR2 varname=458 … pos.x=235.5 pos.y=53.2 pos.z=2.0 rot=225 remap=28 car_id=10 trailer_id=65535
```

## Boundaries — what M1 does NOT claim

- **Modelled vs walked.** M1 gives genuine semantics to the
  families named in `engine/src/vm.rs` (spawns with position
  schemas, the variable/arithmetic family, integer comparisons,
  CHECK_SCORE, score adds, NOT/IF_JUMP/GOSUB/RETURN, lifecycle).
  Every other executed command is walked and counted by name in
  the JSON (`unmodelled`), including most pure-data declarations
  whose only M1-visible effect is being recorded. "Executed" in
  this receipt never means "fully simulated".
- **Pass model is an inference.** That the engine re-runs the
  main thread per tick is inferred from the compiled graph (a
  pass reaches LEVELEND; the completion cascade's only back-edge
  returns to its own head). Engine-side confirmation is Phase 3
  evidence, still outstanding. The per-pass numbers above are
  exact for the model as implemented, whichever way Phase 3
  settles the original's scheduling.
- **Startup sweep is a model.** The declaration region provably
  contains dormant function bodies (THREAD_DECLARE*/FUNCTION …
  RETURN); the sweep registers and skips them. Whether the
  original engine instantiates declarations by sweep, by thread,
  or by table walk is UNKNOWN (Phase 3). One observation is
  recorded without interpretation: wil's sweep recorded a
  LAUNCH_MISSION event (payload var1 1125, at command 1125) in
  the open region before LEVELSTART.
- **No simulation.** Nothing moves: no peds, traffic, physics,
  or input (M3/M6). No sprites are drawn (M4); the overview and
  region renders are the Phase 2 renderer's, with its stated
  rotation-convention limit.
- **Multi-condition groups** feeding one IF_JUMP are combined
  with AND and logged as anomalies in the JSON; none occurred
  in these runs' main passes. OR-group semantics are M2.

Verdict for M1 as chartered: **PROVEN** — boot, district load,
Phase 2 render, declaration sweep, and main-thread ticking all
execute on the real corpus with the receipts above. The
programme continues at M2 (VM completeness).

— Muse, 2026-12-05
