# FantasyGenerator roadmap

Editor first, generator later. Mac/Windows desktop, pure Rust + egui.
Azgaar `.map` load **and** save compatibility is a hard requirement,
verified by reloading edited files in Azgaar v1.163.2 (paint/rename/
delete, provinces+notes, biome, blank scaffold, pass-12 forms/groups,
pass-13 river/route/culture creation, pass-14 climate/transform,
pass-15 names/labels, pass-16 relief/labels, pass-17/18 Wellington palette; pass-19 submap Azgaar reload pending).
Skip forever: religions, markers, military, emblems, events/wars, zones (event/hazard layer).

## Azgaar tool audit (pass 12, vs Azgaar source controllers/)

Map/country-creation tools only. Status is honest: ✅ done,
🟡 partial, ❌ not built, 🚫 skipped by Hubert's spec.

| Azgaar area | FantasyGenerator | Notes |
|---|---|---|
| Heightmap editor / creator | ✅ | Blank ocean, Paint Coast height levels + raise/lower/smooth/flatten (crosses sea level, pack/feature rebuild, entities preserved where land survives), sculpt locked, 15-colour doodle import/scaffold |
| Biomes editor + paint | ✅ | Paint/erase, Azgaar-verified. Opt-in FG Whittaker re-derive (pass 14, not Azgaar rules) |
| Lakes / coastline / features overview | 🟡 | Lakes render + river-delete cleanup; no lake editor, no feature rename |
| World editor (climate, coordinates) | 🟡 | **Equator/pole temps, precipitation, winds, lat/lon frame, map size/shifts editable; optional temp/precip recompute + opt-in biome re-derive** (pass 14). Precip pattern rescaled, not regenerated; no seasonal climate |
| States overview + state editor | 🟡 | Create/delete/paint/fill, rename, colour hex, capital, note, **form/formName/fullName, type, expansionism** (pass 12). No diplomacy/economy/alert editing (economy ≈ events-adjacent, low value) |
| Provinces editor | ✅ | Create/paint/erase/delete/rename/hex, Azgaar-verified |
| Burgs editor + burg groups | 🟡 | Add/move/delete/rename/population/capital/note, **group city/town/village/fort/monastery** (pass 12). No citadel/walls/temple flags, no group style editor |
| Cultures editor | 🟡 | Paint/fill/rename/hex, type + expansionism + code, **create (centre+seed) / delete** (pass 13). No ancestry/development editing |
| Rivers editor | 🟡 | Select/rename/delete (cascade), group, discharge width, **create by waypoints + edit course** (pass 13, neighbour-path joined, parent/basin/flux synced). No widthFactor edit |
| Routes editor | 🟡 | Select/rename/delete, group, **create by points / between towns (cheapest path) + drag point editing** (pass 13, cell links rebuilt). No split/join |
| Notes editor | ✅ | Kingdom + town notes, Azgaar-verified |
| Units editor (distance scale) | 🟡 | **Scale + unit editable, saved to settings** (pass 12). No area/height/population units |
| Style editor / presets | 🟡 | Fixed Islamabad atlas + dark editor, layer toggles incl. grid + legend + **relief icons** (pass 15), kingdom wash. No per-layer style editing beyond label style |
| Labels | 🟡 | Collision-aware labels, inline rename, **per-group size/ink/halo saved to style record** (pass 15). No label paths/curved text |
| Measure / cell info | 🟡 | Measure in real units; hover readout. No elevation profile |
| Transform / submap / wrap tools | 🟡 | **Flip/rotate exact remap** (pass 14) + **submap crop / canvas resample** (pass 19: sampled grid, intersecting entities keep ids, capital promotion/founding, clipped rivers/routes, integrity+spike+save preflight, undo, Save-As prompt). No wrap/shift |
| Export PNG / SVG / GeoJSON / JSON | ✅ | Atlas PNG with **labelled legend band**; SVG **honours layer toggles** (pass 13); GeoJSON, JSON. No tiles/print tiling |
| Save/load .map, autosave, recent | ✅ | Atomic save, round-trip self-check, unknown lines preserved |
| Religions / markers / military / emblems / wars / chronicle / zones | 🚫 | Hubert: skip (zones are event/hazard-adjacent) |
| Generator (climate→rivers→cultures→states) | ❌ | Later, per spec. Heightmap scaffold is the seed |

## Done so far (passes 1–22)

- [x] Exact pack geometry (JS Delaunator port, ARE outlines byte-exact)
- [x] Editor shell: docked panels, grouped verb tools, segmented views,
      search, inspector, layers, welcome modal, shortcuts
- [x] Paint/fill kingdoms, provinces, cultures, biomes, height
- [x] Towns, capitals, notes, rivers/routes rename+delete
- [x] Heightmap import (≤15 colours) + blank-world scaffold
- [x] Atlas PNG + SVG + GeoJSON + JSON export
- [x] River/route create + point editing, culture create/delete (pass 13)
- [x] World climate/coords editor + exact flip/rotate transform (pass 14)
- [x] Relief icons + label style editor + culture-flavoured name generator (pass 15)
- [x] Relief record write-back (preserve/regenerate), density/size, PNG river/route + SVG town labels, curated name stems, kingdom label mode (pass 16)
- [x] 3D visualisation (atlas/true-scale/globe/cross-section) + topography palettes (pass 17)
- [x] Exact palette rendering in Azgaar (no Ancient sepia/blur/opacity), globe backface culling + depth overlays, cached/smoother 3D mesh, dedicated palette/3D panel (pass 18)
- [x] Submap crop + canvas resample safe subset (pass 19)
- [x] Azgaar reload verification for edit classes through pass 19 (submap verified: 3 states/29 burgs/43 rivers/19 routes)
- [x] Docs/packaging: README install/run (Mac/Windows/Linux), CI macOS .app bundle zip + Windows zip + Linux tarball, v0.20.0 (pass 20; CI itself still never run)
- [x] Icon (SVG/PNG/.icns/.ico, window + mac bundle + Windows exe resource + Linux desktop/hicolor, universal2 mac), shortcut audit (Tab trap, modifier-blind keys, ?-close, Cmd/Ctrl labels, arrows/+/-/D/F11), AccessKit + named custom controls, atlas/3D perf (span fills, glyph/sampler/colour caches) + `--bench` profile, v0.21.0 (pass 21)
- [x] egui::Modal dialogs (backdrop, Tab focus trap, initial focus on open edge, Cancel focused on destructive dialogs, single-owner Esc, no backdrop-dismiss), background export worker (snapshot clone, phase progress, cooperative cancel, temp+rename, close/quit guard), label glyph raster+advance cache (explicit font id, one-pass halo), 3D grid/orbit cache split (map-space grid, corrected key: distance scale/route group/world frame), v0.22.0 (pass 22)

- [x] Polished globe (shaded ocean sphere, atmosphere rim, 15° graticule, equator/prime meridian, lat/lon + patch labels, Earth Ø 12,742 km / circumference 40,075 km comparison, Whole Earth / Zoom to ARE), cross-section hidden (surface only), scale bars everywhere (dynamic 2D, atlas PNG/SVG, 3D at-centre, palettes, submap, measure segment labels, exaggeration labelled), v0.24.0 (pass 24)
- [x] Icon library expansion (Hubert: game-icons.net breadth, drawn style): 143 original hand-drawn icons (no game-icons/stock SVG paths copied — composed in-code from lines/arcs/discs, wobbled ink) across Terrain 16 / Settlements 21 / Nature 16 / Creatures 16 / Magic 12 / Items 13 / Weapons 12 / Travel 13 / Resources 12 / Symbols 12; searchable categorized picker (name/slug/category filter, scroll grid), contact sheet + 10 category sheets (`--icons`), place/move/delete + PNG/SVG/GeoJSON/JSON/3D/search all carry new kinds via stable slugs, tests: >=100, unique slugs, >=8/category, glyph bounds, v0.29.0 (pass 29)
- [x] Pass 28 critic fixes: Lambert azimuthal equal-area compare projection (was equirectangular stretching Scandinavia/Alaska ~2x), denser Europe (Britain/Ireland/Iceland/Sicily/Sardinia/Corsica, Italy/Greece integrated, no double-blend) / USA (Great Lakes, Florida, Maine, Alaska panhandle, Hawaii) / Africa (+Madagascar) outlines with area/landmark/self-intersection tests, cached triangulation + bbox drag/fit, scanline compare fill; decor icons in 3D (atlas/true/zoomed globe, far-side culled, layer toggle + cache key, GUI + PNG) and in search (kind/slug, jump exits 3D); climate globe as lat/lon sphere mesh (band edges exactly at biome thresholds, limb-clipped, orbits with globe) + exact disc_latlon inverse test, climate slider clamped by span + Map centre sync, v0.28.0 (pass 28)
- [x] Real-world compare (Compare top-bar toggle: Europe/USA/Africa/South America/Australia/Greenland/UK+Ireland/India simplified outlines after Natural Earth public domain, true-scale 50%-transparent overlay, draggable, outline-over vs map-over silhouette, opacity slider, extent/land-area readout, fit-to-overlay, CLI `--compare`) + climate situate (centre-latitude slider, north/centre/south zonal temp + biome belt, reference nature Equator/Sahara/Mediterranean/Central Europe/Siberia/Arctic/South Pole, globe coloured by latitude climate zones, climate presets Equatorial/Desert/Temperate/Boreal applying lat frame + recompute undoably), v0.27.0 (pass 27)
- [x] Decorative icon placement (Place Icons tool G: palette of the 20 hand-drawn icons, click place / drag move / right-click or Delete remove, size slider, ghost preview, label-declutter obstacles; FG-only `.map.fg-decor.json` sidecar — never in the Azgaar file, markers untouched — loaded on open/recovery/CLI, written on save/autosave, broken/newer sidecar never overwritten, undo/transform/submap carry decor; drawn in editor, atlas PNG, SVG `data-decor`, GeoJSON/JSON), globe seam fix (all-water patch tris skipped so ocean disc shows through, atmosphere gradient, graticule limb interpolation) + readout/label overlap fix (ellipsized readout strip, no status-bar duplication, corner labels only when zoomed, label declutter), v0.26.0 (pass 26)
- [x] Original hand-drawn icon set (20 icons: mountain/snow/hills/conifer/deciduous/cactus/dune/swamp/castle/town/village/port/tower/monastery/compass/ship/dragon/anchor/bridge/ruin — no stock assets), wobbled ink strokes, burg icons by group/coast, Layers toggle, `--icons` contact sheet, v0.25.0 (pass 25)
- [x] Map generation counter keying terrain/relief/label-grid/3D caches (per-frame O(cells) checksums gone; mark_dirty! macro at every mutation site), async 15-colour heightmap export (Arc snapshot, worker, cancel-before-rename), synthetic keyboard/modal focus test driving ui_inner (found+fixed ?-close under focused button), Azgaar version ceiling 1.163.x + unrecognised-version warning + save re-warn, v0.23.0 (pass 23)

- [x] Final critic tear-apart + fixes (pass 30): compare overlay drag only in Select tool (was painting while dragging outline), CLI `--render/--render3d/--compare/--icons/--palette-sheet` in==out guards, Alaska/Hawaii corner inset in GUI + CLI compare (own-centre projection, labelled shrink; Ireland back in UK fit), unified climate temperatures (one zonal table: panel = globe zones = preset-applied, presets set equator 26°C/poles −30°C + precipitation + confirm step before biome re-derive), icon picker parchment tiles/full labels/search-all-categories/count+brush readout, final screenshots, v0.30.0

## Next candidates (in value order)

- [ ] Burg citadel/walls flags; river widthFactor; route split/join
- [ ] Wrap/shift transform
- [ ] Generator phase: rivers from drainage, then cultures/settlements/states
- [ ] Signed Mac/Windows installers (needs push + CI first)

## Blocked

- Push to GitHub: Map-generator not selected in the Muse GitHub App,
  so CI (mac/windows/linux) has never run; Mac/Windows runtime unverified.

- [x] Pass 31 critic weak-point fixes: save self-check compares cell.state/burg + burg names/state colours with named mismatch reasons (fixed capital-group parse normalisation, delete_state group, cell.burg sync on add/move/delete/restore), Save-As sidecar guard + foreign autosave preserved, unique-temp + fsync atomic writes (map/export/image), undoable title rename (snapshot carries map name), README matrix complete, compare panel capped/scrollable at 800px, v0.31.0

- [x] Pass 32: weakest icons redrawn (canyon mesa/strata/river, cliff plateau/face/talus, dragon side-profile, two-legged wyvern, eagle/lion griffin — simplified after screenshot critic so they read at map size), country compare regions Belgium/France (metropolitan)/Germany/Spain (mainland+Balearics)/Italy/Japan/China (mainland)/Brazil with area/landmark/self-intersection tests, compare PNG caption (region, true scale, transparency, land area), screenshots icons-terrain/creatures + compare-belgium/france/japan/brazil, v0.32.0

- [x] Pass 33: creator inside — blank ocean (name/size/km-per-px), Paint Coast (K) height-level palette deep ocean 2 / ocean 8 / shallow 15 / lowland 24 / plains 32 / hills 44 / highlands 56 / mountains 72 / peaks 88, modes set-level/raise/lower/flatten/smooth, stroke ghost preview, rebuild on release + full-snapshot undo; guided welcome (Import doodle / Start blank ocean / Open ARE); label density Minimal/Standard/Full (atlas+GUI, standard default); outsider UI fixes (dark tool rail, readable top modes, Layers above palette, beige pill removed); Germany-from-scratch test via creator APIs (`--make-germany-test`: outline fill, North/Baltic sea, low north, central uplands, Alps, Rhine/Elbe/Danube/Weser/Oder, 12 towns, Berlin capital — recognisable, blobby, land 113% of real), v0.33.0

- [x] Pass 34: Germany Azgaar States Overview `salesTax undefined` fix — save backfills/repairs complete state records (economy incl. budget/spent/tariffs, meaning, coa shield, pole; null/corrupt repaired, orphan stubs tombstoned, Neutrals zero economy), Germany test regenerated; creator lasso fill (flatten inside outline) + erase-to-sea modes, after-paint next-steps guidance + whole-map climate/biome recompute prompt (cleared on undo/load), v0.34.0
- [x] Pass 35: outsider remainder — parser mutation fuzz + synthetic variant corpus, map bundle zip export (decor sidecar embed + warning), editor-with-honest-scale subtitle, export_job module split, v0.35.0
- [x] Pass 36: creator reference tracing — Paint Coast ghost overlay: import image (PNG/JPG/WebP, downscaled, editor-only never saved/exported) or Germany/Belgium/Europe outline templates, opacity + width scale + explicit Move-drag + centre/fit/show/remove, paint over it (ghost under stroke preview), snap "Fill outline at picked level" (all polygons, one undo, ghost stays); height-level legend in Azgaar metres/depth (sea 20=0 m, Plains 196 m, Mountains 2,916 m, Ocean 75 m deep, Deep ocean 450 m deep); reference cleared on map load; screenshot docs/gui-reference.png, v0.36.0
- [x] Pass 37 (final polish): reference EXIF auto-orient, blend Normal/Multiply/Screen, rotation (slider/±90°/reset, fill respects it), drag-drop image to trace, arrow-key ghost nudge, replace-ghost confirm modal, height picker above reference block, welcome Trace entry; fresh outsider creator-flow recheck (blank→land <2 min yes; tracing discoverability + buried height picker were top frictions, both addressed); screenshots gui-reference/gui-coast/gui-welcome recaptured, v0.37.0

- [x] Pass 38: outsider creator remainder — on-canvas step guide with explicit Done shaping + painted-territory/capital checks + action buttons, progressive mode disclosure with plain explanations, blank dialog Belgium/Germany/ARE/continent presets in km (fine-tune optional, custom marked), welcome Trace on blank water, GUI Germany proof (docs/gui-germany-creator.png, synthetic App-call flow + step-table test), v0.38.0
