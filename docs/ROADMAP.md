# FantasyGenerator roadmap

Editor first, generator later. Mac/Windows desktop, pure Rust + egui.
Azgaar `.map` load **and** save compatibility is a hard requirement.
Skip forever: religions, markers, military, emblems, events/wars.

## Phase 1 — Editor MVP (first draft; critic pass applied, shell still provisional vs DESIGN §5)

- [x] Load Azgaar `.map` (ARE A–J + original), exact pack-cell geometry
- [~] Render (crisp Voronoi cells; labels-in-PNG and atlas furniture still weak): Islamabad terrain, kingdoms, borders, rivers,
      routes, towns, labels, scale, compass; pan/zoom; layer toggles
- [x] Paint kingdoms brush with undo/redo
- [x] Rename kingdoms/towns, add/move/delete towns
- [x] Kingdom colour by exact hex input
- [x] Height paint brush
- [x] Cultures view
- [~] Save `.map` round-trip preserving unknown lines, aggregates recomputed, self-checked; Azgaar reload not yet verified
- [x] Export PNG; ARE built-in sample; CI mac/windows/linux

## Phase 2 — Editor depth

- [ ] Voronoi polygon rendering (crisp cell borders, not discs)
- [ ] Cinzel serif label font embedded; label collision handling
- [ ] Native file dialogs; recent files; autosave + save confirmation
- [x] Province editing, culture painting, biome painting
- [~] River editing (delete + rename done, width by discharge; add still open)
- [ ] Route editing (roads/sea routes, main-route pruning)
- [ ] State creation/deletion, capital reassignment, diplomacy view
- [ ] SVG export; atlas print export with title/scale/compass furniture

## Phase 3 — Generator

- [~] Heightmap import (≤15-colour quantize + coastline-locked apply + scaffold export done; doodle trace / new-map generation still open)
- [ ] Climate (latitude bands, precipitation) + biomes
- [ ] Rivers from drainage simulation (trunk rivers, tributaries)
- [ ] Cultures by terrain/climate logic
- [ ] Settlements by 1300s rules (crossings, harbours, spacing)
- [ ] States, routes, placeholder naming schemes
- [ ] Own save format alongside `.map` compatibility

## Phase 4 — Polish

- [ ] Signed Mac/Windows installers, auto-update
- [ ] Performance: GPU canvas for large maps
- [ ] Accessibility, keyboard-first tools, localisation
