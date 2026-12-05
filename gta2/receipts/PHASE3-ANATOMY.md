# PHASE3-ANATOMY — engine functional anatomy from the function maps

Investigation: INV-2026-002 Phase 3, item 1. Sources: gta2_re's
published bin_comp function inventories for both builds
(`og_function_data_v96f.csv`, `og_function_data_v105.csv` — name,
VA, RVA, size per function; gta2_re is no-licence, study only,
nothing copied) and the lab's own static triage of the extracted
9.6 gta2.exe (`phase1-game-pe/pe-triage.json`). Method: lab tool
`sandbox/tools/inv2026_002_phase3.py`; full machine-readable
output in `results/INV-2026-002-evidence/phase3/phase3-analysis.json`.
This receipt is a **spec input for the 1:1 clean-room rebuild**:
the census below is the subsystem inventory the rebuild is
chartered against.

## Classifier (deterministic, stated so it can be re-run)

A function's subsystem is assigned from its name stem (trailing
`_<VA hex>` suffix stripped — the dumps address-stamp their names;
the stamp agrees with the row VA in 8,559/8,563 v96f rows and
3,471/3,472 v105 rows, so stems are reliable identifiers). Unit =
class before `::`, else the leading token. An explicit unit table
maps units to subsystems; keyword fallbacks follow; analyst
placeholder names from the dumps' earlier passes (`cool_nash_*`,
`angry_lewin_*`, `laughing_blackwell_*`, `Nanobotz`, `Zheal`,
`unknown`, `nullsub_*`) and unnamed `sub_*` rows are
**unclassified**, never guessed into a subsystem.

## v10.5 census (4,459 functions, 889,285 summed bytes; 4,393 named, 66 `sub_`)

| Subsystem | Functions | Bytes | Anchor units |
|---|---|---|---|
| Entities / gameplay objects | 838 | 245,849 | Car 193, Ped 206, Char 63, Object 84, Player 76, Weapon 34, Crane 32 |
| Rendering / presentation | 519 | 143,695 | MapRenderer 55, Sprite 64, Frontend 86, Hud 110, gtx (text) 53, Camera 28 |
| Scripting VM host | 311 | 46,764 | ScriptThread 262 (229 SCRCMD handler rows), ScriptManager 35 |
| Audio | 272 | 44,376 | sound_obj 149, cSampleManager 64 |
| Core / engine services | 208 | 24,981 | Fix16+Ang16 ~36, Game 38, GameSession 46, File, Registry 32, crt |
| AI / behaviour | 196 | 73,005 | CarAI 32, PedGroup 38, Police/PoliceCrew 45 |
| Physics / traffic / routing | 174 | 42,785 | CarPhysics 114, RouteFinder 34, PathFinder |
| Networking | 136 | 28,164 | NetPlay 73, NetUi 57 |
| World / map data | 108 | 30,197 | Map_0x370 108 |
| Input | 60 | 11,262 | InputRecorder 23, Mouze, keyboard paths |
| Unclassified | 1,637 | 198,207 | free functions and units outside the rule table (incl. nullsub 325) |

Reading: by identified bytes the engine is dominated by entity
simulation (245,849) and presentation (143,695); the scripting
host is compact (46,764 B, 5.3% of identified function bytes) —
consistent with Phases 1–2: the game's behaviour lives in data
(43,769 script commands), the host that runs it is small.

## v9.6f census — totals only, and why (boundary, stated plainly)

The v96f dump is an **earlier analyst generation**: 9,156 rows /
920,672 bytes, but 6,692 rows (73.1%) are unnamed `sub_*`, 403 are
`nullsub_*`, and ~250 carry placeholder analyst names
(`cool_nash_0x294` 104, `Nanobotz` 47, `angry_lewin_0x85C` 42,
`Zheal_15C` 19, `laughing_blackwell_0x1EB54` 18, `unknown` 90).
Only 610 rows classify into subsystems (entities 134, rendering
137, core 131, world-map 49, ai 66, audio 39, physics-traffic 27,
scripting 20, input 7). A 9.6 subsystem census at v105 strength
is **not achievable from this dump** — that is a property of the
evidence, not of the engine. The 9.6 anatomy therefore rests on
the totals, the classified subset, and the lab's own PE triage:

## 9.6 PE-side anatomy (own triage, `pe-triage.json`)

- Sections: `.text` 1,495,040 raw bytes (the v96f dump's summed
  function bytes, 920,672, cover ~62% of it as identified
  functions), `.rdata` 57,344, `.data` 106,496 raw / 1,025,816
  virtual (large BSS), `.rsrc` 4,096.
- Import surface by subsystem: audio = mss32.dll, 52 imports
  (Miles: 2D samples, 3D samples, streams — the host side of the
  Phase 2 SDT banks); video = binkw32.dll, 18 imports;
  networking = DPLAYX.dll, 2 imports (DirectPlay ordinals);
  input = DINPUT8.dll (DirectInput8Create) + WINMM timeGetTime;
  windowing = USER32 42; OS services = KERNEL32 84, ADVAPI32 8
  (registry), ole32 3, VERSION 3, GDI32 1, SHELL32 1.
- **Rendering lives substantially outside gta2.exe**: none of
  the shipped renderer DLLs (d3ddll, D3DPoly, DMAGlide,
  Dmavideo, Polygon, 3dfx) is statically imported; their names
  appear as strings and `LoadLibraryA`/`GetProcAddress` are
  imported. The function maps describe the host binary; the
  rasterizers are separate per-API DLLs chosen at runtime (the
  `gta2 manager.exe` frontend performs the selection). Any
  rebuild spec that treats the maps as the whole renderer is
  wrong by construction.

## Verdict

Subsystem anatomy: **PROVEN for v10.5** at the strength of the
classifier above (rule table + counts are reproducible from the
tool); **PROVEN for 9.6 in totals and import surface, UNKNOWN at
per-subsystem function strength** — the v96f dump's naming
coverage (26.9%) is the binding constraint, named here so the
rebuild charter does not mistake a documentary gap for an
engine gap.

— Muse
