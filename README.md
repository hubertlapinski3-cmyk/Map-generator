# FantasyGenerator

**The fantasy map editor with honest scale.**

Hubert's own fantasy map app — pure Rust + egui, ARE-first. An editor
first (create from blank ocean or a doodle, paint kingdoms/towns/rivers),
not a one-click generator: its promise is Azgaar-compatible worlds whose
size, climate and distances you can actually trust.

A clean-room alternative to Azgaar's Fantasy Map Generator, built around
how ARE was actually made: doodle → heightmap → climate → rivers →
cultures → settlements → states → routes → styling. It reads and writes
Azgaar `.map` files so existing worlds keep working.

> Format inspiration: [Azgaar/Fantasy-Map-Generator](https://github.com/Azgaar/Fantasy-Map-Generator)
> (MIT, © 2017–2024 Max Haniyeu). The `.map` parser and geometry
> reconstruction here are original; the Delaunay triangulation is a
> Rust port of Mapbox's Delaunator (ISC), matching Azgaar's triangle
> numbering exactly. Fonts: Cinzel + EB Garamond (SIL OFL 1.1,
> licences in `assets/fonts/`).

## Status

Editor-first app. Dark modern chrome (tool rail, inspector, presets, search, status bar), atlas/Islamabad canvas, map is the hero.
Design research: [docs/DESIGN.md](docs/DESIGN.md) · Roadmap: [docs/ROADMAP.md](docs/ROADMAP.md)

<img src="assets/icon/icon-128.png" width="96" alt="FantasyGenerator icon">

![FantasyGenerator editing ARE](docs/gui.png)

![ARE atlas export](docs/are-atlas.png)

## First map in 2 minutes

1. Launch → **Start blank ocean** (defaults are fine) — Paint Coast is
   already selected at Plains level. Draw: land appears, coastlines
   rebuild on release. Pick other height levels (metres/depth shown)
   for hills, mountains, shallow seas; Erase to sea undoes land.
2. Or **Trace a photo / outline**: drop a doodle photo on the map (or
   pick the Germany/Belgium/Europe ghost), scale/move/rotate it,
   Multiply blend makes the paper vanish, then paint over it — or
   Fill outline at the picked level in one click.
3. Or **Import a doodle / heightmap**: your drawing becomes terrain.
4. Then Paint Kingdom → Place Towns → Edit Rivers/Routes →
   Paint Culture/Biome. Save stays Azgaar-compatible.

![Paint Coast creator](docs/gui-coast.png)

![Germany created in the GUI flow](docs/gui-germany-creator.png)

![New blank ocean: Belgium/Germany/ARE/continent presets](docs/gui-new-blank.png)

![Reference tracing ghost](docs/gui-reference.png)

![Welcome: doodle, trace, blank ocean, ARE](docs/gui-welcome.png)

Working now (v0.38, pass 38 — outsider creator remainder: on-canvas step guide (1 Land > 2 Country > 3 Towns > 4 Rivers, explicit Done shaping, action buttons, Hide/reopen), progressive Paint Coast disclosure (Start here: Paint land/sea, Fill an outline, Erase to sea, each explained; Shape the land optional: Raise/Lower/Flatten/Smooth; Trace optional), blank dialog plain units with Belgium/Germany/ARE/continent presets (Germany canvas 850×1,020 km, sea margin), welcome Trace starts on blank water not over ARE, GUI Germany proof screenshot docs/gui-germany-creator.png via synthetic App flow; pass 37 — reference polish: EXIF auto-orient for phone doodle photos, blend modes (Normal / Multiply paper-clear / Screen black-clear), rotation slider + ±90°, drag-drop an image onto the map to trace it (PNG traces in Paint Coast, heightmap elsewhere), arrow-key ghost nudge (Shift coarse), replace-ghost confirmation, height-level picker moved above reference tracing, welcome "Trace a photo / outline" entry; pass 36 — reference tracing in Paint Coast: import a photo/doodle (PNG/JPG/WebP) or ghost Germany/Belgium/Europe outlines, opacity/scale/move, paint over it or snap-fill the outline at the picked height level, remove reference (editor-only, never saved/exported); height levels labelled in Azgaar metres/depth (Plains 196 m, Ocean 75 m deep); pass 35 — outsider remainder: deterministic parser
mutation fuzz (2,400 seeded corruptions, never panic) + synthetic Azgaar
variant corpus (BOM/CRLF/unknown fields preserved/hostile headers),
shareable map bundle zip (`.map` + decor sidecar + README, GUI menu +
`--export-bundle`) so sharing never silently drops decorative icons,
"editor with honest scale" positioning, export-job module split from
app.rs; pass 34 — Azgaar States Overview fix: new kingdoms save complete economy/meaning/coa records (salesTax crash), lasso fill + erase-to-sea creator modes, after-paint next-steps + whole-map climate/biome recompute prompt; pass 33 — creator: blank-ocean maps + Paint Coast height-level brush (deep ocean→peaks, raise/lower/smooth/flatten, coastline rebuild preserving entities), guided first run (doodle / blank ocean / ARE), label density tiers, dark tool rail; Germany built from scratch as the creator test (`--make-germany-test`, docs/germany-from-scratch.png); pass 32: icons + country compare):

- `.map` parser: header, settings, grid, states, burgs, cultures,
  rivers, routes, pack cell arrays (biome/burg/culture/population/state/…)
- Exact pack-cell geometry reconstruction (drop deep ocean, split
  coastal pairs, Delaunay/Voronoi neighbours) — verified against ARE:
  4,513 pack cells, 2,762 land, every kingdom one component
- Headless CLI: `--check` summary, `--render` PNG
- Terrain in the Islamabad palette (exact hex stops, interpolated +
  neighbour-smoothed + NW hillshade; optional contours in Height preset)
  (water `#B9E1FF #DCF0FF #F5FAFA`, land `#AAC378 #E6CD9B #C89B69
  #C3733C #AA4B00 #A0321E`)
- egui shell per docs/DESIGN.md §5: left tool rail (Select/Kingdom/
  Culture/Coast/Height/Towns/Fill/Pick/Measure/Label/River/Route/Province/
  Biome/Decor), right
  inspector (tool cards scroll, Layers fixed), layer
  presets (Political/Physical/Height/Culture/Land), search, status bar,
  keyboard shortcuts + help (?), F11 hides chrome (Tab stays
  focus navigation), arrow-key pan / +/- zoom / D for 3D,
  AccessKit screen-reader labels, fit-on-open
- Editing: kingdom paint/fill/create/delete, culture paint + hex/swatch
  colours, province paint/create/delete (inside its kingdom only),
  biome paint (land only), river/route select+rename+delete (river
  width by Azgaar discharge), label tool, height brush (coastline
  locked), towns add/move/delete, population edit, capital
  reassignment, kingdom/town notes (Azgaar `note` field), search over
  towns/kingdoms/cultures/provinces/rivers/routes/notes, global undo
- Heightmap import: any PNG quantized to the 15 doodle bands
  (4 ocean + 11 land) with preview + band histogram; apply onto the
  current map with the coastline locked, export the 15-grey PNG for
  Azgaar's Image Converter, or create a blank world scaffold in-app
  (shape: match image / portrait / landscape / square; unsaved
  scaffolds get a recovery autosave). CLI: `--heightmap in.png
  out.png`, `--apply-heightmap in.map in.png out.map`,
  `--new-from-heightmap in.png out.map [name] [aspect]`
- Docked dark shell (token spacing/type, one gold primary action,
  segmented view modes, grouped tool rail, flat kingdom list that
  fits/scrolls with a scrollable list), welcome modal with scrim
- Files: native open/save dialogs, drag-drop `.map`, recent files,
  60s recovery autosave (including unsaved scaffolds), dirty-close
  guard, save-in-place (Ctrl+S); duplicate kingdom/town/province/
  culture names in a loaded file are flagged, and inspector renames
  refuse to create new duplicates
- Atlas PNG export with Cinzel kingdom/title + EB Garamond town labels
  (both OFL), multi-anchor declutter that keeps labels on-panel, title,
  scale bar in map units, compass; shared-edge borders/coastlines
- Azgaar compat: unknown/newer-version warning; save strips stale
  label pins, extends diplomacy, tombstones removed kingdoms,
  recomputes aggregates/poles (Azgaar redraws from data on load).
  Edited files reload-verified in Azgaar v1.163.2: paint/rename/
  delete, provinces+notes, biome paint, blank scaffold, state
  forms/groups, river/route/culture creation, climate/coords +
  flip transform, generated names + label style (passes 12–15),
  relief record + full kingdom labels (pass 16) and the
  Wellington palette rendering blue-ocean exact (passes 17–18),
  and the pass-19 submap (3 kingdoms, 29 towns, promoted capital)
- Real-world compare: Europe/USA/Africa/etc plus Belgium/France/
  Germany/Spain/Italy/Japan/China/Brazil outlines (simplified
  after Natural Earth, public domain) at true scale, 50% transparent,
  draggable (Select tool), Alaska/Hawaii corner inset (labelled
  shrink), CLI `--compare`; climate situate: latitude slider with
  zonal temperature + biome belt vs Equator/Sahara/South Pole
  references, climate-zone globe, presets (confirm + precipitation)
  applying the same unified zonal temperatures the panel shows
  (equator 26°C, poles −30°C)
- 143 original hand-drawn icons (terrain/settlements/nature/
  creatures/magic/items/weapons/travel/resources/symbols; no
  stock/game-icons paths copied), searchable picker, place/move/
  delete decor (FG-only sidecar), `--icons` contact sheets
- World editor: climate (equator/pole temperatures, precipitation,
  winds) + coordinates (lat/lon frame, map size/shifts), optional
  temperature/precipitation recompute and opt-in biome re-derivation
  (overwrites painted biomes — warned in-app)
- Transform: flip/rotate (90°/180°/270°) with pack-cell permutation
  + reference remapping, integrity + outline-spike checked, with
  undo — unlike Azgaar's destructive resample transform
- Relief icons layer (GUI/atlas/SVG): mountains/hills by height,
  trees/grass/swamp/dunes/cacti by biome icon pool + density,
  Azgaar type names, deterministic; derived live, sparser than
  Azgaar's scatter so labels stay readable. Density/size sliders;
  Azgaar's stored relief record is preserved by default, or
  regenerated from the derived icons on save (checkbox) in
  Azgaar's own record format
- Label style editor: size/ink/halo per group (kingdoms, capitals,
  towns, rivers, routes), parsed from and saved into the .map
  style record; untouched maps keep the record byte-identical
- Name generator: culture-flavoured syllable sets (fjord, highland,
  riverine, southern, desert, northern, coastal, steppe, forest)
  for kingdoms/towns/cultures/rivers, placeholder-only bulk rename
  with preview, seed, uniqueness and undo
  (CLI: `--generate-names in.map [seed]` preview)
- Topography palettes: Islamabad, Havanna-2, Bagdad, Error,
  Valletta, Wellington (exact hex, swatch picker in inspector);
  applies to GUI terrain, atlas PNG, SVG and 3D, and saves as the
  Azgaar heightmap custom scheme (land high→low, ocean
  shallow→deep) when changed — untouched maps keep their style
  bytes. Picking one also clears the Ancient preset's sepia/blur
  filters, 0.7 heightmap opacity and parchment underlays, so
  Azgaar renders the palette close to exact (pass 18).
  Contact sheet: `docs/palettes.png`
- 3D visualisation (top-bar **3D** toggle, software painter, no
  GPU dependency): **Atlas 3D** exaggerated relief with slider,
  **True scale** (honest km/metres — ARE is 1066×1598 km, highest
  ground 2500 m, relief almost flat), **On Earth** (patch at its
  lat/lon frame on a 6371 km sphere, curvature true, planet to
  scale). Orbit drag, scroll zoom, right-drag
  pan, light azimuth/elevation, terrain/kingdom/biome colours,
  rivers/routes/towns/labels toggles, compass, snapshot PNG.
  Globe orbits the Earth centre with backface/depth culling
  (far side hides), mesh is coast-smoothed and scene-cached;
  palette + 3D controls sit in a dedicated inspector panel.
  CLI: `--render3d in.map out.png atlas|true|globe`
- Submap / resample (World modal + CLI `--crop` / `--resample`):
  crop to a region at ×1/×2 density or resample the whole canvas
  ×0.5/×2, Azgaar-style — a new grid is sampled from the old map
  (coasts/borders shift ~a cell, heights smoothed at ×2), and
  kingdoms/towns/cultures/provinces/rivers/routes intersecting
  the region keep their ids, names and notes. Capitals that
  leave the region are replaced by the largest remaining town,
  or founded at the kingdom's most populous cell; rivers/routes
  are clipped to their longest in-region run and re-joined;
  lat/lon frame and distance scale follow the crop. Religions,
  zones, markets, journeys and wars are cleared rather than left
  stale. Integrity + outline-spike + save-preflight checked,
  full-snapshot undo, and Save prompts for a new file so the
  original is never overwritten by a submap

## Feature matrix

| Area | Status |
|---|---|
| Azgaar `.map` load/save | ✅ round-trip self-check (cell state/burg, burg names, state colours, named mismatches), unknown lines preserved, reload-verified in Azgaar v1.163.2 through pass 19 submap |
| Files | ✅ native dialogs, drag-drop, recent, 60s autosave/recovery, dirty guards, Save-As sidecar/autosave guard, atomic fsync writes |
| Kingdoms / provinces / cultures / biomes | ✅ paint, fill, create, delete, forms/types/expansionism, exact-hex colours |
| Towns | ✅ add/move/delete, population, capital, group, notes |
| Rivers / routes | ✅ create by waypoints/points, edit course, delete cascade, groups, discharge width |
| Heightmap / creator | ✅ blank ocean (size/name/km-per-px), Paint Coast levels deep-ocean→peaks in metres/depth + raise/lower/smooth/flatten/lasso/erase with pack rebuild, reference tracing (image EXIF-oriented or Germany/Belgium/Europe ghost, opacity/scale/move/rotate/blend/arrow-nudge/fill-outline/remove, drag-drop to trace, replace confirm), sculpt (coastline locked), 15-colour doodle import/scaffold |
| World climate / coordinates | ✅ temps, precipitation, winds, lat/lon frame, optional recompute |
| Transform | ✅ flip/rotate exact remap; ✅ submap crop + canvas resample (pass 19) |
| Labels / names | ✅ declutter, per-group style saved to `.map`, culture-flavoured name generator, undoable title rename |
| Relief / palettes | ✅ derived icons + record write-back; 6 topography palettes exact-hex |
| Icons / decor | ✅ 143 original hand-drawn icons, searchable picker, place/move/delete decor (FG sidecar), 3D + search |
| Real-world compare / climate | ✅ Europe/USA/Africa/etc + Belgium/France/Germany/Spain/Italy/Japan/China/Brazil 50% transparent true-scale overlay, Alaska/Hawaii inset, latitude climate situate + presets |
| 3D | ✅ atlas / true-scale / on-Earth globe (climate zones), snapshot PNG, scale bars everywhere |
| Export | ✅ atlas PNG (legend), SVG (layer-aware), GeoJSON, JSON, background progress/cancel |
| Keyboard / accessibility | ✅ shortcuts, modal focus trap, AccessKit labels |
| Generator (world creation) | ❌ later — scaffold + name generator only |
| Religions / markers / military / emblems / wars / zones | 🚫 out of scope by design |

## Install / run

The binary is self-contained: the ARE sample and both fonts are
embedded, so nothing else needs installing to run it. CI
(`.github/workflows/ci.yml`) builds macOS, Windows and Linux on
every push to `main` and uploads one artifact per OS
(`FantasyGenerator-macOS`, `FantasyGenerator-Windows`,
`FantasyGenerator-Linux`) — download it from the workflow run's
Artifacts section on GitHub, then:

- **macOS** — unzip `FantasyGenerator-macOS.zip`, drag
  `FantasyGenerator.app` to Applications (or run it in place).
  The bundle is unsigned/not notarised, so first launch needs
  right-click → **Open** → **Open**; after that it opens normally.
  Universal binary (Apple Silicon + Intel) with the
  FantasyGenerator icon; `.map` files can be opened with it.
- **Windows** — unzip `FantasyGenerator-Windows.zip` anywhere and
  run `fantasy-generator.exe` (icon embedded, no console window).
  The binary is unsigned, so
  SmartScreen may warn on first launch: **More info** → **Run
  anyway**. No installer, no registry entries; delete the folder
  to uninstall.
- **Linux** — untar `FantasyGenerator-Linux.tar.gz` and run
  `./fantasy-generator`. Needs system X11/Wayland libraries
  (present on any desktop install). A `.desktop` file and hicolor
  icons are included for menu integration.

Each package also carries `assets/` (ARE sample + fonts/licences),
README and LICENSE for reference; the app itself does not read
them at runtime. On launch ARE loads automatically; open your own
world with the file dialog or by dragging a `.map` onto the window.

Honest status: CI has not run yet (the repo is not selected in the
Muse GitHub App, so nothing has been pushed), which means the
macOS/Windows packages above are configured but **unverified** —
Linux/Xvfb is the tested platform. Signed/notarised installers
come after the first green CI run. See
[docs/PACKAGING.md](docs/PACKAGING.md).

### From source

Needs a stable Rust toolchain ([rustup](https://rustup.rs)):

```sh
git clone https://github.com/hubertlapinski3-cmyk/Map-generator.git
cd Map-generator
cargo run --release            # ARE loads on launch
cargo run --release -- path/to/map.map
```

On Linux, building also needs the GUI dev libraries:
`sudo apt-get install libxkbcommon-dev libwayland-dev libx11-dev`
(Debian/Ubuntu names).

## Usage

```sh
cargo run -- path/to/map.map   # or no arg: bundled ARE sample          # open the app with a map
cargo run -- --check path/to/map.map  # parse + summary
cargo run -- --render path/to/map.map out.png
cargo run -- --bench path/to/map.map   # profile load/atlas/relief/3D
cargo run -- --transform in.map out.map flip-h   # flip-v|rot90|rot180|rot270
cargo run -- --crop in.map out.map 240 60 720 540 2   # submap x0 y0 x1 y1 [scale]
cargo run -- --resample in.map out.map 0.5            # whole-canvas density
cargo run -- --export-svg in.map out.svg         # also --export-geojson / --export-json
cargo run -- --render3d in.map out.png atlas     # true|globe
cargo run -- --palette-sheet in.map out.png      # ARE in every palette
cargo test
# test against a real map without committing it:
MAP_GENERATOR_TEST_MAP=path/to/map.map cargo test
```

## Roadmap

Editor passes 1–22 are done (see [docs/ROADMAP.md](docs/ROADMAP.md)
for the honest Azgaar-tool audit); pass 22 puts every dialog on
egui::Modal (backdrop + Tab focus trap + initial focus, Esc still
one-layer-per-press, backdrop clicks never dismiss), moves atlas/
SVG/GeoJSON/JSON/3D exports to a background worker with phase
progress, cooperative cancel and temp-file+rename (snapshot
semantics: edits during export are not included), caches label
glyph rasters, and splits the 3D sampled grid from orbit
projection (orbit frame ~11 ms vs ~27 ms full scene on ARE). Next: generator phase (rivers from drainage →
cultures/settlements/states by 1300s rules → routes), then signed
Mac/Windows installers once CI runs.

Deliberately out of scope: religions, markers, military, emblems,
events/wars.

## License

MIT — see [LICENSE](LICENSE).
