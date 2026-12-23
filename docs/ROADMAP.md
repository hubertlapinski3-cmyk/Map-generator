# FantasyGenerator roadmap

Editor first, generator later. Mac/Windows desktop, pure Rust + egui.
Azgaar `.map` load **and** save compatibility is a hard requirement,
verified by reloading edited files in Azgaar v1.163.2 (paint/rename/
delete, provinces+notes, biome, blank scaffold; pass-12/13 pending).
Skip forever: religions, markers, military, emblems, events/wars.

## Azgaar tool audit (pass 12, vs Azgaar source controllers/)

Map/country-creation tools only. Status is honest: ✅ done,
🟡 partial, ❌ not built, 🚫 skipped by Hubert's spec.

| Azgaar area | FantasyGenerator | Notes |
|---|---|---|
| Heightmap editor (paint, image converter) | 🟡 | Height brush (coastline locked), 15-colour doodle import + apply + blank scaffold. No erase-to-ocean / resample / transform |
| Biomes editor + paint | ✅ | Paint/erase, Azgaar-verified. No biome-rules regeneration |
| Lakes / coastline / features overview | 🟡 | Lakes render + river-delete cleanup; no lake editor, no feature rename |
| World editor (climate, coordinates) | ❌ | Climate/coords preserved, not editable |
| States overview + state editor | 🟡 | Create/delete/paint/fill, rename, colour hex, capital, note, **form/formName/fullName, type, expansionism** (pass 12). No diplomacy/economy/alert editing (economy ≈ events-adjacent, low value) |
| Provinces editor | ✅ | Create/paint/erase/delete/rename/hex, Azgaar-verified |
| Burgs editor + burg groups | 🟡 | Add/move/delete/rename/population/capital/note, **group city/town/village/fort/monastery** (pass 12). No citadel/walls/temple flags, no group style editor |
| Cultures editor | 🟡 | Paint/fill/rename/hex, type + expansionism + code, **create (centre+seed) / delete** (pass 13). No ancestry/development editing |
| Rivers editor | 🟡 | Select/rename/delete (cascade), group, discharge width, **create by waypoints + edit course** (pass 13, neighbour-path joined, parent/basin/flux synced). No widthFactor edit |
| Routes editor | 🟡 | Select/rename/delete, group, **create by points / between towns (cheapest path) + drag point editing** (pass 13, cell links rebuilt). No split/join |
| Notes editor | ✅ | Kingdom + town notes, Azgaar-verified |
| Units editor (distance scale) | 🟡 | **Scale + unit editable, saved to settings** (pass 12). No area/height/population units |
| Style editor / presets | 🟡 | Fixed Islamabad atlas + dark editor, layer toggles incl. **grid + legend** (pass 12), kingdom wash. No per-layer style editing |
| Labels | 🟡 | Collision-aware kingdom/capital/town labels, inline rename. No label groups/paths |
| Measure / cell info | 🟡 | Measure in real units; hover readout. No elevation profile |
| Transform / submap / wrap tools | ❌ | Deliberately not yet: resampling breaks pack indices; needs its own pass |
| Export PNG / SVG / GeoJSON / JSON | ✅ | Atlas PNG with **labelled legend band**; SVG **honours layer toggles** (pass 13); GeoJSON, JSON. No tiles/print tiling |
| Save/load .map, autosave, recent | ✅ | Atomic save, round-trip self-check, unknown lines preserved |
| Religions / markers / military / emblems / wars / chronicle | 🚫 | Hubert: skip |
| Generator (climate→rivers→cultures→states) | ❌ | Later, per spec. Heightmap scaffold is the seed |

## Done so far (passes 1–13)

- [x] Exact pack geometry (JS Delaunator port, ARE outlines byte-exact)
- [x] Editor shell: docked panels, grouped verb tools, segmented views,
      search, inspector, layers, welcome modal, shortcuts
- [x] Paint/fill kingdoms, provinces, cultures, biomes, height
- [x] Towns, capitals, notes, rivers/routes rename+delete
- [x] Heightmap import (≤15 colours) + blank-world scaffold
- [x] Atlas PNG + SVG + GeoJSON + JSON export
- [x] River/route create + point editing, culture create/delete (pass 13)
- [x] Azgaar reload verification for edit classes through pass 11 (pass 12/13 pending)

## Next candidates (in value order)

- [ ] Burg citadel/walls flags; river widthFactor; route split/join
- [ ] World settings: climate + coordinates editing
- [ ] Transform/resample map (own careful pass)
- [ ] Generator phase: rivers from drainage, then cultures/settlements/states
- [ ] Signed Mac/Windows installers (needs push + CI first)

## Blocked

- Push to GitHub: Map-generator not selected in the Muse GitHub App,
  so CI (mac/windows/linux) has never run; Mac/Windows runtime unverified.
