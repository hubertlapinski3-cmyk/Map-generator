# FantasyGenerator — UI/UX Design

**Status:** Design decision document, 2026-12-23. No code in this change.
**Product:** Hubert's Rust + egui fantasy map editor for macOS and Windows.
Editor-first, Azgaar `.map` compatible, ARE is the reference map.
**Look in one line:** dark modern editor chrome, atlas-parchment /
Islamabad-palette canvas, Cinzel-like serif map labels, pill controls,
flat panels, the map is the hero.

> **Verdict:** Take Azgaar's *brain* (cells, heightmap, climate, rivers,
> cultures, states, routes — and `.map` compatibility), Wonderdraft's
> *hands* (brush-first desktop editing, curated themes, label presets,
> trace-your-doodle), and Inkarnate's *chrome* (left tool rail, context
> panel that follows the selected tool, right layers panel, bottom status
> bar). Reject Azgaar's dialog sprawl, Wonderdraft's bitmap-only model,
> and Inkarnate's asset-store / subscription gravity.

This document is the spec the provisional egui shell in `src/app.rs`
should be rebuilt against. Where it says **Decision**, that is the
intended behaviour, not a suggestion list. Open questions for Hubert are
collected in §12; everything else should be implementable without asking.

---

## 1. The three reference editors

No swap: these three are the right triangle. Azgaar is the data model
FantasyGenerator must stay compatible with. Wonderdraft is the closest
desktop, brush-first, buy-once analogue. Inkarnate is the most polished
modern editor chrome of the three. A fourth (e.g. World Anvil, DungeonFog)
would teach publishing or battle maps, neither of which is this product.

### 1.1 Azgaar Fantasy Map Generator — the simulation

Free, browser-first (desktop builds exist), procedurally generates a
whole world on open; controls hide behind a top-left arrow / `Tab` [A1][A2].

**What it does well**

- **Map first, chrome second.** On open you see a finished political map,
  not an empty form. The menu is five tabs — Layers, Style, Options,
  Tools, About — over the canvas [A2].
- **Layer presets, not just layers.** Political / Cultural / Religions /
  Provinces / Biomes / Heightmap / Physical / Places of interest /
  Economy / Military / Pure landmass presets toggle a coherent set at
  once; individual layers can still be toggled, reordered by dragging,
  and saved as a custom preset. Every layer button's tooltip shows its
  shortcut [A1].
- **A real generation pipeline.** Heightmap → climate → rivers →
  cultures → burgs → states → routes, with per-step *Regenerate* (e.g.
  regenerate routes after moving burgs) and *Add* click-to-place tools
  (`Shift`+click to place several) [A1]. This is exactly the order ARE
  was built in, and the order in this repo's README roadmap.
- **Click the thing to edit the thing.** Clicking a river, route, label
  or burg opens its editor; right-click lists everything at that spot
  across layers. A status line at the bottom names what is under the
  pointer, or the current tool's hint [A2].
- **Heightmap brushes with honest modes.** Raise / Elevate / Lower /
  Depress / Align / Smooth / Disrupt / Fill / Line, plus Template Editor
  and Image Converter; editing an existing map forces a choice of
  Erase (regenerate everything), Keep (coastline locked, data kept) or
  Risk (coastline changes, data carried over, losses possible) [A1][A3].
- **Search as navigation.** The Omnibar (`Space`) searches names, notes
  and commands (`>` prefix) [A2][A4].
- **Save ≠ Export, stated plainly.** `.map` is the editable file;
  PNG/SVG/JPEG/GeoJSON/JSON are exports that cannot be loaded back [A1][A2].

**What hurts (see §3 for the full list)**

- Editors and overviews open as **floating dialogs** whose positions are
  remembered; with ~20 editors (Biomes, Burgs, Cultures, Diplomacy,
  Emblems, Goods, Markers, Markets, Military, Namesbase, Notes,
  Provinces, Religions, Rivers, Routes, States, Units, Zones…) the
  screen becomes a pile of windows [A1][A2].
- **No global undo.** Undo/redo exist only inside some editors
  (heightmap, paint, wrap, notes, routes, transform); the rest of the
  map has no safety net, which is why irreversible actions lean on
  confirmation dialogs (skippable with `Shift`+click) [A2][A4].
- **Save asks every time.** `Ctrl+S` asks for a name/location and makes
  a *new* file each time; overwriting the last file is the shifted
  variant (`Ctrl+Shift+S`). Browser saves/autosaves are explicitly
  "only a backup… can be purged", and the tutorial recommends saving
  every 30 minutes because FMG cannot restore a lost map [A1][A2][A4].
- **Colour entry was palette-first.** Azgaar's own update notes call the
  old picker "a fixed palette… clumsy to use"; the reworked picker and
  typed `#rrggbb` fields in Style rows are recent fixes, not the
  experience ARE was built with, where the exact Islamabad hex stops
  could not be entered through the native picker by automation [A2][A5].
- **Styling is indirect.** To see two full-map layers at once you must
  find Style → Select element → opacity slider, and it may not work with
  clipping on. The control is three levels away from the layer you are
  looking at [A1].
- **Performance is the user's problem.** The tutorial's tips are: turn
  layers off, shrink the window to ~900×560, use 10K points, close tabs,
  use Chrome [A1]. A native Rust app has no excuse to repeat this.

### 1.2 Wonderdraft — the brush

Paid-once, offline, DRM-free desktop app (Windows/Linux listed today;
legacy Mac build) for world/regional maps, 512–8192 px, pen-tablet
support [W1][W3].

**What it does well**

- **Brush land, get a coastline.** Landmass brushes with automatically
  beautified coastlines, generated landmasses as a starting point,
  rivers/roads "with a few clicks", mountains and trees painted in
  groups rather than placed one by one [W1][W3]. The tool does the
  artistic tidying; the human does the geography.
- **Category tabs → toolbar → options panel.** Top-left tabs (Water,
  Landmass, Symbols, Labels, Overlay) swap the left toolbar; the right
  **Tool Options** panel changes to match the selected tool. One tool,
  one options panel, always in the same place [W2].
- **Curated themes + label presets.** Artistically curated default
  themes set the whole look; labels are created from presets (Town /
  City / Water / Region style tiers) instead of re-styling every label
  [W1][W3]. Consistency is the default, deviation is opt-in.
- **Trace layer.** A scanned sketch can be loaded as a trace/overlay
  image and the coastline drawn over it — precisely Hubert's
  pen-doodle → ARE workflow [W3].
- **Regions for politics.** A region tool shades political borders and
  compares areas; a measuring tool takes custom units (miles, days of
  travel) [W3].
- **Desktop manners.** `Ctrl+N/O/S/Shift+S/E` for new/open/save/save-as/
  export, `Ctrl+0` fit, `Ctrl+1` 100%, space/middle-drag pan,
  `Ctrl`+wheel zoom, `[`/`]` brush size, single-letter tool keys
  (`R` river, `L` label, `G` ground brush, `M` mountains, `T` trees,
  `P` path, `S` symbol), `Alt` reverses raise/lower [W4].
- **A suggested workflow, in order.** New → Landmass → Mountains →
  Rivers → Biomes → Trees → Settlements → Labels → Export. Onboarding
  is a sequence, not a feature tour [W2].

**What to reject**

- **Bitmap at heart.** It is, by its own guide, "like GIMP and
  Photoshop… a bitmap image processor" exporting JPEG/PNG [W2]. There
  is no cell graph, no climate, no state that *knows* its towns.
  FantasyGenerator's data is semantic; never flatten it to pixels
  except at export.
- **Resolution locked at creation** (512–8192 px chosen up front) and
  no automation for rivers/biomes/borders beyond styling [W1][W3].
  Our map size is data (cells, km), export size is a render choice.
- **Help lives elsewhere** (Discord/subreddit; no help centre) and Mac
  support has lapsed [W3]. FantasyGenerator is Mac-first for Hubert:
  in-app hints and shortcuts must carry the teaching.

### 1.3 Inkarnate — the chrome

Browser editor, freemium; brushes paint terrain textures, stamps place
objects, line/shape tools draw node-based roads/rivers, text adds
labels, layers organise it all; autosave plus high-resolution export
[I3][I2].

**What it does well**

- **The cleanest layout of the three.** Top panel (menu, export,
  undo/redo, current-tool settings), left tool panel, canvas centre,
  right side panels (Layers + Objects), bottom bar (save status,
  resolution, snap, zoom). Panels expand/collapse; the canvas stays
  the main focus [I1].
- **Context-sensitive controls.** Selecting a tool updates the top-panel
  settings *and* the shortcut bar, "keeping frequently used controls
  close at hand while reducing unnecessary clutter". Tooltips show
  shortcuts on hover [I1].
- **Layers with types and memory.** Object / Brush / Land / Filter /
  Grid / Mask / Color layers, drag to reorder, eye to hide, collapse to
  icon-only. Crucially, it **remembers the last active layer per tool
  type**, so switching brush → stamp → brush returns to the same brush
  layer instead of painting on the wrong one [I4]. (Its own help still
  warns to keep the panel expanded to avoid painting on the wrong
  layer, and has a "I can't access text" article for objects stranded
  on another layer — proof this needs a visible active-target readout,
  not just memory [I4].)
- **Brush settings that are complete but shallow.** Size (`W/S` or
  `Shift`+wheel), opacity (`E/D`), softness, shape/edge/grid modes,
  texture vs colour vs erase, Recently Used and Favorites that store
  the full configuration [I5].
- **A proper colour picker.** Colour field, hue slider, eyedropper from
  the map, exact HEX/RGB/HSL/HSV entry, presets — with the explicit tip
  "Enter HEX values when you need to use an exact color" [I7].
- **Text as cartography.** Font, bold, curve along an arc (coastlines,
  ranges), colour, outline, shadow for readability [I6].
- **Onboarding by making one small map.** Create → Land (Add/Subtract)
  → Brush terrain → Layers → Stamps → Labels → Export, with "start
  simple… build landscape before settlements" [I2]. Autosave means a
  beginner cannot lose the first map [I3].

**What to reject**

- **The asset store is the product.** Thousands of stamps, paid brush
  presets/favourites/colour mode, layer limits on free accounts (10)
  [I4][I5]. FantasyGenerator has no store, no tiers, no locked tools.
- **Freeform layer soup.** Arbitrary user layers are right for a
  painting app and wrong for a semantic map: a kingdom is not a layer
  you can accidentally paint above the labels. Our layer stack is
  fixed and meaningful (§6.3); user layers, if ever, are annotation-only.
- **Browser/account gravity.** Maps live in their cloud/gallery.
  Ours live in Hubert's files (`.map` + exports), offline, no account.

---

## 2. Lessons table

| Area | Azgaar | Wonderdraft | Inkarnate | **FantasyGenerator decision** |
|---|---|---|---|---|
| First screen | Random finished map, chrome hidden [A1] | Empty ocean, pick a theme [W2] | Dashboard → style/template [I2] | ARE sample + Open + New-from-doodle; never a blank grey void (§6.7) |
| Layout | Full-screen map, tab menu overlay, floating dialogs [A2] | Category tabs, left toolbar, right Tool Options [W2] | Top / left tools / canvas / right layers / bottom bar [I1] | Inkarnate skeleton, Wonderdraft categories, no floating editors (§5) |
| Tool organisation | Tools tab: Edit / Regenerate / Add / Show / Create, ~20 editors [A1] | Water / Landmass / Symbols / Labels / Overlay [W2] | Select / Land / Brush / Stamp / Line & Shape / Text [I1] | Workflow stages as left-rail groups; ≤12 tools total (§6.2) |
| Brush UX | Height/paint brushes, `+`/`-`/`[`/`]` size, mode gate (Erase/Keep/Risk) [A3][A4] | Beautified coastlines, group symbol painting, `Alt` invert [W1][W4] | Size/opacity/softness, `Shift`+wheel, Recently Used [I5] | Visible ring + live cell preview + stroke = one undo; `Alt` invert/erase (§6.4) |
| Layers | Presets + toggles + drag order + per-layer shortcut [A1] | Fixed categories, visibility toggles [W2] | Typed freeform layers, remembered active layer [I4] | Fixed semantic stack + presets (Political/Physical/Height/Culture/Land) (§6.3) |
| Labels | Label groups with zoom bounds, click-to-edit [A1][A2] | Preset tiers (Town/City/Water/Region), custom fonts [W1][W3] | Curve, outline, shadow, fantasy fonts [I6] | Preset tiers in Cinzel-like serif, zoom-gated, halo always (§6.5) |
| Colour picking | Palette-first historically; typed hex is a recent fix [A5] | Theme palettes, custom assets/fonts [W3] | Field + hue + eyedropper + exact HEX/RGB/HSL/HSV [I7] | Swatch + hex field always visible together; paste exact hex, eyedropper, palette import (§6.6) |
| Save | New file every `Ctrl+S`; overwrite is shifted; browser save is fragile [A2] | `Ctrl+S` / `Ctrl+Shift+S` desktop convention [W4] | Autosave to account [I3] | `Cmd/Ctrl+S` overwrites the open file silently; separate recovery autosave (§6.8) |
| Export | PNG/SVG/JPEG/GeoJSON/JSON, clearly not a save [A2] | PNG/JPEG, `Ctrl+E` [W2] | High-res image from top bar [I2] | `Cmd/Ctrl+E`, PNG scale presets now, SVG later; never conflated with save (§6.8) |
| Undo | Per-editor only, no global undo [A4] | Global `Ctrl+Z/Y` [W4] | Top-bar undo/redo [I1] | **Global undo for everything**, one stroke/action = one step (§4) |
| Onboarding | Quick Start wiki + video + Discord [A1] | 9-step suggested workflow [W2] | Make-one-small-map guide [I2] | In-app 6-stage checklist following the ARE build order (§6.7) |
| Search | Omnibar names/notes/commands [A2] | — | Catalog search | `Cmd/Ctrl+K` jump-to kingdom/town/tool (§7) |
| Data model | Semantic cells + simulation [A1] | Bitmap + symbols [W2] | Pixels + stamp objects [I3] | Semantic cells (Azgaar-compatible); pixels only at export |

---

## 3. What NOT to copy — the Azgaar pain points, named

These are the failures FantasyGenerator exists to fix. Each is a
regression test in §11.

1. **Paint that silently does nothing.** Building ARE hit the classic
   editor trap: click, nothing happens — wrong mode, wrong layer,
   dialog not actually in paint state, automation unable to paint at
   all. **Rule:** if a brush stroke would change zero cells, the canvas
   says why, in place, before the click: cursor badge + status line
   ("Sea — kingdoms paint on land", "Layer locked", "Select a kingdom
   first"). A stroke always shows its footprint (ring + highlighted
   cells + count) while dragging.
2. **Hex colours you cannot type.** The Islamabad palette is nine exact
   hex stops; a palette-grid picker that cannot accept `#AAC378` by
   typing/pasting is broken for this product, however pretty. Azgaar
   has since added typed hex and a reworked picker [A2][A5] — we start
   there and never go back: **every colour control is swatch + hex
   text field, side by side, always** (§6.6).
3. **Save that interrogates you.** A new filename/location prompt on
   every save, with overwrite as the hidden shifted variant, trains
   people to save rarely and hoard `map (37).map` files [A2][A4].
   **Rule:** Save overwrites the open file with no dialog and no
   confirmation; Save As is the only prompt; dirty state is a dot,
   saved state is a timestamp (§6.8).
4. **Cluttered, overlapping dialogs.** Twenty editors as floating
   windows with remembered positions is power-user archaeology, not
   design [A1][A2]. **Rule:** one right inspector that changes content
   with selection/tool; tables live in it; the only modal dialogs are
   Export, destructive-regenerate preview, and unsaved-changes on
   close/open. Nothing else floats.
5. **Confirmation instead of undo.** Confirming every irreversible
   action (with a secret `Shift` bypass) is what you do when there is
   no global undo [A2]. **Rule:** make it undoable, then don't ask.
   Confirm only when data would leave the undo history (regenerate a
   pipeline step, delete a kingdom with towns, overwrite via Save As).
6. **Hidden state.** Which layer is active, which mode (Erase/Keep/
   Risk) you are in, whether the map is saved — in Azgaar these live in
   dialogs, tooltips and memory. **Rule:** active tool, active target
   (kingdom/culture/height), active preset and save state are readable
   from the chrome at all times without hovering (§5).
7. **Regeneration as a leap of faith.** Erase mode deletes secondary
   data; Risk mode may lose what you sink [A1]. **Rule:** every
   regenerate/destructive step shows a preview diff first — "Rivers:
   155 → 141, 3 towns now in sea, 1 kingdom split" — with Apply /
   Cancel, and is one undo step after applying.
8. **Scope creep as UI.** Religions, military, emblems, goods, markets,
   journeys, trade animation… each adds an editor, a layer and a
   shortcut until the shortcut list needs its own wiki page [A1][A4].
   FantasyGenerator's out-of-scope list (religions, markers, military,
   emblems — README) is a UI decision as much as a feature one.
   **Rule:** a new tool must evict or merge an old one; the rail holds
   ≤12 tools.
9. **Performance tips as documentation.** "Shrink your window, close
   tabs, use Chrome" [A1] becomes, in native Rust: render only visible
   cells, cache terrain to a texture, redraw labels on zoom-end, and
   keep ARE (4,513 pack cells) at 60 fps pan/zoom on Hubert's Mac.
   If it is slow, that is a bug, not a tip.

Also rejected, briefly: Wonderdraft's creation-time resolution lock and
bitmap model [W2]; Inkarnate's paywalled brushes/layers and cloud
account [I4][I5]; any editor's "sign in to save".

---

## 4. Principles

1. **Editor-first, generator-assisted.** Generation proposes; Hubert
   disposes. Every generated thing (river, town, border) is editable,
   movable, deletable, and lockable against regeneration.
2. **The map is the hero.** Chrome is dark, flat and quiet so the
   parchment/Islamabad canvas carries all the colour. Panels collapse;
   `Tab` hides all chrome for a clean look at the map (Azgaar's one
   chrome idea worth keeping verbatim [A4]).
3. **One tool, one panel, one target.** Selecting a tool swaps the
   inspector; the inspector's header names the tool and what it will
   change ("Paint kingdom → B", "Raise height → land only").
4. **No silent failure, no silent destruction.** Zero-effect actions
   explain themselves; destructive actions preview their diff.
5. **Exact values are first-class.** Hex colours, brush radius in km,
   height in metres, label size in pt — typed numbers next to every
   slider, because ARE was specified in exact numbers.
6. **Undo everything.** Global history, stroke-granular, survives tool
   switches; redo until a new action branches.
7. **Files are boring and Hubert's.** `.map` in/out, PNG out, recovery
   autosave beside the file. No account, no cloud, no store.
8. **Placeholder-friendly.** ARE's A–J kingdoms and `Aa`/`Ba` towns are
   a valid state, not an error. Naming schemes, ranks and capitals are
   data the editor helps manage, not a form to complete before painting.

---

## 5. Layout

Inkarnate's skeleton [I1], Wonderdraft's category logic [W2], Azgaar's
status line [A2]. Fixed panels, flat, 1 px borders, no shadows except
on popovers (colour picker, preset menu).

```
┌──────────────────────────────────────────────────────────────────────┐
│ ●●●  ARE  •unsaved        [Political ▾]      ↩ ↪   [Export] [Save]  │ top bar 44
├────┬───────────────────────────────────────────────────┬─────────────┤
│ ◐  │                                                   │ INSPECTOR   │
│ ⛰  │                                                   │ Paint       │
│ ≋  │                 C A N V A S                       │ kingdom → B │
│ ⚑  │              (map is the hero)                    │ ─────────── │
│ ⌂  │                                                   │ [A][B][C]…  │
│ ─  │        ╭──────────────────────╮                   │ swatch #…   │
│ Aa │        │ brush ring + cells   │                   │ Brush 25 km │
│ ⤢  │        ╰──────────────────────╯                   │ [────●───]  │
│    │                                                   │ ─────────── │
│ ⚙  │  [−] 87% [+] [Fit]              N ↑   100 km ▬▬▬  │ LAYERS  👁 🔒│
├────┴───────────────────────────────────────────────────┴─────────────┤
│ B — 412 cells · 5 towns        pointer: 51.2°N · h 640 m · Aa (cap.) │ status 28
└──────────────────────────────────────────────────────────────────────┘
   56        flexible, min 480                    300 (240–380, drag)
```

**Top bar (44 px).** Left: app mark + map name (click to rename) +
dirty dot. Centre: layer-preset pill group (Political / Physical /
Height / Culture / Land) — Azgaar presets promoted out of a tab [A1].
Right: undo/redo, Export (ghost pill), Save (filled pill, disabled
when clean). No menu bar duplication: File actions live in a `☰` menu
at far left (New, Open, Save, Save As, Export, Recent) *and* on
shortcuts; on macOS also mirror them in the native menu if eframe
allows, but never *only* there.

**Left tool rail (56 px).** Icon + 9 px label under each tool, grouped
by workflow stage with hairline separators (§6.2). Active tool is a
filled pill; hover tooltip = name + shortcut + one-line hint. Bottom:
Measure, Settings. The rail never scrolls; if a tool doesn't fit, it
doesn't ship (Principle: ≤12).

**Right inspector (300 px, resizable 240–380, collapsible to 0).**
Two stacked sections: *Tool/Selection* (top, scrolls) and *Layers*
(bottom, fixed height, §6.3). Selecting a kingdom/town/river on the
canvas or in a list swaps the top section to that entity — Azgaar's
click-to-edit without the dialog [A2]. `Esc` returns to the tool panel.

**Canvas.** Pan: drag with Select/Hand, `Space`+drag or middle-drag
with any tool (Wonderdraft convention [W4] — note Azgaar uses `Space`
for its Omnibar [A4]; we use `Cmd/Ctrl+K` for search so `Space` can
pan, the universal editor gesture). Zoom: wheel/pinch to cursor,
`Cmd/Ctrl+0` fit, `Cmd/Ctrl+1` 100%, double-click zoom in,
`Shift`+double-click out [A1]. Bottom-left floating pill: zoom %,
−/+, Fit. Bottom-right: north arrow + scale bar (km, from map scale).
Brush cursor is a ring at true radius with centre dot; affected cells
highlight live.

**Status bar (28 px).** Left: active target summary ("B — 412 cells ·
5 towns · capital Ba") or tool hint. Right: pointer readout (lat/lon
or km, height, biome, kingdom, nearest town) — Azgaar's status line,
kept [A2] — plus save state ("Saved 09:41" / "Unsaved changes").

**Collapse behaviour.** `Tab` toggles all chrome (rail + inspector +
status; top bar stays at 44 px? No — everything goes, map only, `Tab`
or `Esc` returns). Inspector and rail also collapse individually via
edge chevrons. Window minimum 1024×640; below that the inspector
auto-collapses first, rail second, canvas never below 480 px wide.
Remember panel widths/collapsed state per user, not per map.

---

## 6. Concrete decisions

### 6.1 Modes vs tools

There are no Azgaar-style global modes (Erase/Keep/Risk as a gate you
must pass before touching the heightmap [A1]). Instead, **destructiveness
is a property of the action, shown at the action**: painting height
across the coastline just works, and the status line warns live
("3 towns would be in sea"); *Regenerate rivers* opens the diff
preview (§3.7). Lock toggles per entity/layer replace "Keep" mode:
lock towns, and no regeneration or coastline change moves them.

### 6.2 Tool list

Grouped in ARE build order. Phase: **Now** = next build, **Next** =
roadmap steps 3–5, **Later** = only if Hubert asks.

| # | Tool | Key | Inspector contents | Canvas behaviour | Phase |
|---|---|---|---|---|---|
| 1 | Select / Inspect | `V` | Entity card or map summary | Click entity → inspector; drag = pan; right-click = "what's here" list | Now |
| 2 | Height brush | `H` | Raise/Lower/Smooth/Align/Set-height pills, radius, power, target height (m) | Drag paints height; `Alt` inverts; coastline updates live | Next |
| 3 | Kingdom paint | `B` | Kingdom chips (swatch+name+cell count), radius, Fill, lock-others toggle | Drag reassigns cells; preview count; split/orphan warning | Now |
| 4 | Culture paint | `C` | As kingdom paint, culture list | As above | Next |
| 5 | Town | `T` | Rank pills (capital/town/village), naming scheme, list of towns | Click add, drag move, click select; `Shift`+click add several [A1] | Now |
| 6 | River | `R` | Regenerate (diff preview), width/flow, lock | Click river select; drag source handle to re-route | Next |
| 7 | Route | `U` | Main-routes toggle, regenerate, prune | Click route select; click two towns to connect | Next |
| 8 | Label | `L` | Tier presets, text, size, tracking, curve, halo | Click label edit in place; drag move; `Alt`+drag rotate [W4] | Now |
| 9 | Doodle / Trace | `D` | Import image, opacity, scale/rotate, ≤15-colour converter, Apply as heightmap (diff preview) | Trace image under canvas, never exported [W3] | Next |
| 10 | Measure | `M` | Distance/area, unit (km, days) | Click points; `Esc` clears [W3] | Later |
| — | Eyedropper | `I` / `Alt`+click in paint tools | — | Picks kingdom/culture/colour under cursor | Now |
| — | Hand (temporary) | hold `Space` | — | Pan with any tool | Now |

Deliberately absent: stamp/symbol library (Inkarnate/Wonderdraft
gravity), freeform shape tool, religion/military/emblem editors,
3D globe. Relief (mountains/forest) is a *render style* derived from
height/biome, not placed symbols, until Hubert asks otherwise.

**Regenerate** is not a tool; it is a button inside the relevant
inspector (Rivers, Routes, Towns, Cultures) and in the `☰` menu,
always with diff preview and lock respect. This keeps Azgaar's
pipeline power [A1] without a Regenerate tab.

### 6.3 Layers and presets

Fixed semantic stack, top to bottom, rendered in this order; the panel
lists them in the same order with eye (show) and lock (protect from
paint/regenerate) per row, and an opacity slider on the three
full-map layers only (Terrain, Kingdoms, Cultures) — the slider lives
*on the layer row*, fixing Azgaar's Style-tab detour [A1].

```
Labels · Towns · Routes · Rivers · Borders · Kingdoms · Cultures ·
Relief · Terrain (Islamabad) · Trace image (never exported)
```

Presets (top-bar pills) set visibility+opacity as a group, Azgaar-style
[A1]; touching any eye afterwards marks the preset "Custom" rather
than fighting the user:

| Preset | On |
|---|---|
| **Political** (default) | Terrain, Kingdoms 45%, Borders, Rivers, Routes, Towns, Labels |
| **Physical** | Terrain, Relief, Rivers, Towns, Labels |
| **Height** | Terrain (height ramp + contour labels), Rivers, Labels |
| **Culture** | Terrain, Cultures 45%, Borders, Towns, Labels |
| **Land** | Terrain only (+ Trace if present) — the doodle-check view |

Layer shortcuts are *not* single letters (Azgaar spends the whole
alphabet on layer toggles, forcing `Shift`+letter for tools [A4]).
Tools get the letters; layers get `1`–`5` for presets and clicks for
eyes. The active paint target is always named in the inspector header
and status bar, so "painted on the wrong layer" (Inkarnate's known
trap [I4]) is visible before the stroke, not after.

### 6.4 Brush UX (height, kingdom, culture)

- **Cursor:** ring at true brush radius (map units), centre dot,
  affected cells tinted, live count in status bar ("+23 cells → B").
  Zero-effect states show a badge and reason (§3.1).
- **Size:** slider + numeric field in km (and px at current zoom),
  `[` / `]` step, `Shift`+wheel resize (Inkarnate [I5]; plain wheel
  stays zoom, unlike Wonderdraft [W4], because zoom-to-cursor is
  sacred). Size persists per tool.
- **Stroke = one undo step**, however long the drag; `Esc` mid-stroke
  cancels the whole stroke. Painting is interpolated between pointer
  samples so fast drags leave no gaps (the automation-paint failure
  must be impossible by construction).
- **Modifiers:** `Alt` = invert (lower/erase-to-neutral), `Alt`+click
  without drag = eyedropper pick of kingdom/culture/height,
  `Shift`+drag = straight line of stamps (ridges, borders).
- **Fill:** click enclosed region (same kingdom / same height band /
  sea) to flood, with preview highlight on hover and cell count.
- **Guards, as warnings not blocks:** painting a kingdom into two
  components, orphaning a capital, sinking a town, painting over a
  locked layer/entity. Warnings appear in the status bar and as a
  small list in the inspector after the stroke, each with "Undo" and
  "Keep". Hubert decides; the editor informs. (ARE's rule "each
  kingdom one component" is checked continuously, not just in tests.)
- **Power/opacity:** height brush has Power (m per stroke-second);
  kingdom/culture paint is binary per cell — no soft edges, because
  cells are the truth. Softness belongs to terrain *rendering*.

### 6.5 Labels

Preset tiers, Wonderdraft-style [W1], rendered in a Cinzel-like serif
(bundled font file, licence checked before shipping; fallback serif
if unavailable). Every tier: size, tracking, colour, halo. Halo is
always on (parchment-coloured, ~35% of font size) — Inkarnate's
outline/shadow lesson [I6] applied as a default, not an option hunt.

| Tier | Use | Style | Shown at zoom |
|---|---|---|---|
| Realm | Kingdom names (A–J today, real names later) | Serif caps, wide tracking, placed at territory centroid, slight arc allowed | Always (fit view) |
| Capital | Capital towns (`Aa`…) | Serif, medium, dot + name right | Always |
| Town | Other towns | Serif, small | ≥ 60% |
| Water | Seas, lakes, island sea | Serif italic, blue-grey, curved along feature | ≥ 40% |
| Feature | Ranges, desert island, rivers | Serif italic, brown-grey, curved | ≥ 80% |
| Title | Map title / cartouche (export only) | Large serif caps | Export |

Rules: labels are data (attached to kingdom/town/feature), not free
text, so renaming a kingdom renames its label and vice versa; free
annotation labels exist via Label tool → "Add note label" and are
marked as such. Zoom-gating follows Azgaar's label groups [A1] but the
thresholds live in one Labels section of the inspector, not a groups
dialog. Collision: capital > realm > town; a hidden-by-collision label
fades to 35% instead of vanishing, so Hubert can see what is being
suppressed. Placeholder names (`Aa`, `Fg`) render exactly like real
names — no "unnamed" styling.

### 6.6 Colour picking

One component, used everywhere a colour appears (kingdom, culture,
border, label, palette stop):

```
[■ #AAC378]  ← swatch button + hex field, always both visible
  popover: colour field + hue slider + eyedropper
           HEX / RGB / HSL fields · Recent (12) · Map palette
           [Islamabad] [Kingdoms] [Parchment] preset rows
```

- Type or paste `#AAC378`, `AAC378`, or `rgb(170,195,120)`; `Enter`
  applies, invalid input reverts and shakes with a reason tooltip
  (never silently). This is the direct fix for the ARE palette pain.
- Eyedropper picks from the canvas (Inkarnate [I7]); `Alt`+click in a
  paint tool picks the *entity*, the popover eyedropper picks the
  *pixel colour* — both labelled, never ambiguous.
- **Palette import:** paste up to 15 hex values (space/comma/newline
  separated) or drop an image → quantise to ≤15 colours → assign to
  height stops / kingdom colours in one previewed step. This is the
  doodle-converter path from the README roadmap, surfaced in the
  colour UI where Hubert will look for it.
- Kingdom colours are checked live for neighbour contrast: if two
  adjacent kingdoms are within a small colour distance, both chips get
  a warning dot. Suggestion, not enforcement.
- Colour is semantic in chrome (one accent, §8); the canvas palette
  is the map's, never recoloured by chrome state.

### 6.7 Onboarding and empty state

No account, no tour carousel, no sample-gallery. First launch and
"no map open" show a centred card on a dimmed parchment canvas:

```
        FantasyGenerator
   [ Open .map… ]  [ Open ARE sample ]
   [ New from doodle… ]  [ New blank map ]
        Recent: ARE-A-J-10-kingdoms.map · …
```

Opening ARE (or any map) shows the **build checklist** in the
inspector until dismissed — the ARE order, doubling as the workflow
Wonderdraft/Inkarnate teach by sequence [W2][I2]:

`1 Heightmap ✓ · 2 Climate · 3 Rivers ✓ · 4 Cultures · 5 Towns ✓ ·
6 Kingdoms ✓ · 7 Routes ✓ · 8 Style & export`

Each item is a button that selects the relevant tool/preset. Checks
are derived from data (has rivers, has towns…), not clicked off.
Tooltips everywhere carry shortcut + one-line hint (Azgaar/Inkarnate
convention [A1][I1]); a `?` button opens a one-page shortcut sheet
(§7) as an overlay, `Esc` closes. That is the entire help system
until Hubert asks for more.

### 6.8 Save and export

| Action | Shortcut | Behaviour |
|---|---|---|
| Save | `Cmd/Ctrl+S` | Overwrite the open `.map` in place. No dialog, no confirmation, ever. Status bar: "Saved 09:41". |
| Save As | `Cmd/Ctrl+Shift+S` | File picker; becomes the new open file. Overwrite prompt only if the *chosen* file exists (OS dialog handles it). |
| Recovery autosave | — | Every 60 s if dirty, write `<name>.autosave.map` beside the file (or app-data if unsaved). On open, if autosave is newer than the file, offer Restore / Discard once. Deleted on clean save+close. Never replaces the real file silently. |
| Export image | `Cmd/Ctrl+E` | Modal: PNG (now) / SVG (later), scale 1×/2×/4× or width px, preset/layers as shown vs Political, title cartouche on/off, transparent sea on/off. Remembers last settings. |
| Export data | menu | JSON summary (kingdoms/towns/rivers) later; GeoJSON only if asked. |

Save and Export are separate buttons, separate shortcuts, separate
words — Azgaar's clarity here is correct [A1][A2]. Closing or opening
another map with unsaved changes is the *only* save confirmation in
the app ("Save / Discard / Cancel", `Enter` = Save). A `.map` written
by FantasyGenerator must reload in FantasyGenerator losslessly and
open in Azgaar; if a field cannot round-trip, Save still succeeds and
the status bar notes what was dropped — honesty over blocking.

---

## 7. Shortcuts

`Cmd` on macOS, `Ctrl` on Windows, shown correctly per platform in
tooltips. Shortcuts are inactive while a text field has focus
(Azgaar's rule [A4]), except `Esc` (blur/cancel) and `Cmd/Ctrl+S`.

| Keys | Action |
|---|---|
| `V H B C T R U L D M` | Tools: Select, Height, Kingdom paint, Culture, Town, River, Route, Label, Doodle, Measure |
| `I` / `Alt`+click | Eyedropper |
| `Space`+drag, middle-drag | Pan (any tool) |
| Wheel / pinch, double-click, `Shift`+double-click | Zoom to cursor / in / out |
| `Cmd/Ctrl+0` · `Cmd/Ctrl+1` | Fit map · 100% |
| `[` `]` · `Shift`+wheel | Brush size down/up |
| `Alt` (while painting) | Invert brush (lower / erase to neutral) |
| `Shift`+drag (brush) | Straight-line stroke |
| `1`–`5` | Layer presets Political/Physical/Height/Culture/Land |
| `Tab` | Hide/show all chrome |
| `Cmd/Ctrl+K` | Search: jump to kingdom, town, river, tool, command |
| `Cmd/Ctrl+Z` · `Cmd/Ctrl+Shift+Z` / `Ctrl+Y` | Undo · Redo (global) |
| `Cmd/Ctrl+S` · `Cmd/Ctrl+Shift+S` · `Cmd/Ctrl+E` | Save · Save As · Export |
| `Cmd/Ctrl+O` · `Cmd/Ctrl+N` | Open · New |
| `Delete` | Delete selected entity (undoable, no confirmation) |
| `Esc` | Cancel stroke/dialog → deselect → show chrome |
| `?` | Shortcut sheet overlay |

---

## 8. Visual system

Two worlds, deliberately: **chrome is a modern dark editor; canvas is
an atlas.** They share only the accent and the pill shape.

### 8.1 Chrome (dark, flat, pill)

| Token | Value | Use |
|---|---|---|
| `chrome-bg` | `#14161A` | Top bar, rail, inspector, status bar |
| `chrome-panel` | `#1B1E24` | Cards/sections inside panels |
| `chrome-border` | `#2A2E36` | 1 px hairlines, panel edges |
| `chrome-text` | `#E8E6E1` | Primary text (warm white, echoes parchment) |
| `chrome-muted` | `#9A978F` | Secondary text, labels, hints |
| `accent` | `#C8A24A` | Active tool/preset pill fill (black text on it), focus ring, dirty dot — *one* accent, used semantically |
| `danger` | `#C0392B` | Destructive buttons, error text only |
| `ok` | `#7BA05B` | Saved state, checklist ticks only |

- **Shape:** pills (full radius) for buttons, chips, preset/tool
  toggles, zoom control; 8 px radius for cards/inputs; flat fills,
  1 px borders, no gradients, no drop shadows except popovers.
- **Type (chrome):** system sans (SF Pro / Segoe UI via egui default
  or bundled Inter), 13 px body, 11 px uppercase muted section labels
  with tracking, 15 px inspector titles. Tabular numbers for counts,
  coordinates, hex.
- **Icons:** single-weight line icons, 18 px in rail, drawn or from
  one bundled set; every icon has a text label or tooltip — no
  Azgaar-style icon-only archaeology.
- **States:** hover = panel lighten; active = accent pill; disabled =
  40% opacity + tooltip reason; focus = 2 px accent ring (keyboard
  navigation must be visible).
- **Density:** 28–32 px rows, 8 px spacing grid, inspector sections
  separated by hairlines, not boxes-in-boxes.

### 8.2 Canvas (atlas-parchment / Islamabad)

Terrain is the exact Islamabad palette already in `src/render.rs` —
this document does not change it:

- Water: `#B9E1FF` deep · `#DCF0FF` mid · `#F5FAFA` shallow/coast
- Land ascending: `#AAC378` `#E6CD9B` `#C89B69` `#C3733C` `#AA4B00`
  `#A0321E`
- Kingdom fill: kingdom colour at 45% over terrain (Political preset);
  borders: kingdom colour darkened, 1.5 px at 100%, white halo line
  beneath at 40% so borders survive busy terrain.
- Rivers `#3C6EBE`-family blue, width by flow; routes warm brown
  dashed (land) / blue-grey dashed (sea); towns near-black dots,
  capitals ringed.
- Parchment feel comes from the palette + label serif + subtle paper
  tint on export, **not** from texture noise over data. A vignette /
  grain toggle may exist under Style, default off, never exported
  unless chosen.
- Selection: accent outline + soft white halo; hover: 10% white lift.
  Brush ring: white with dark outline (visible on every terrain stop).

### 8.3 egui implementation notes

- Panels: `TopBottomPanel` (top/status), `SidePanel` left rail
  (fixed 56) and right inspector (resizable), `CentralPanel` canvas
  with custom `Painter`. No `Window` dialogs except Export,
  regenerate-diff, and unsaved-changes — those are centred modals
  with a dimmed canvas.
- Terrain rendering: cache cell fills to a texture, invalidate on
  height/kingdom/culture change or preset change; draw rivers/routes/
  towns/labels as vector each frame; cull to viewport. Labels redraw
  at zoom-end if needed for 60 fps (Azgaar's redraw-on-zoom lesson,
  applied silently [A1]).
- Fonts: bundle the Cinzel-like serif for canvas labels only; chrome
  stays sans. Verify font licence before bundling; subset to Latin +
  Hubert's needed diacritics.
- Theme: set egui `Visuals` from §8.1 tokens in one place; pill
  buttons are a helper (`pill_button`) so radius/padding cannot drift.
- Platform: `Cmd` vs `Ctrl` labels from `cfg(target_os)`; file
  dialogs native; window title = `ARE — FantasyGenerator` (+ `•` when
  dirty).

---

## 9. Worked example — repainting ARE's G/F border

The task that hurt in Azgaar, as it should feel here:

1. Open `ARE-A-J-10-kingdoms.map` → Political preset, checklist shows
   Kingdoms ✓. Press `B` (kingdom paint). Inspector: chips A–J with
   swatches and cell counts; header "Paint kingdom → —".
2. Click chip **G**, or `Alt`+click G's territory to pick it. Header:
   "Paint kingdom → G". Brush ring appears at 25 km; `[` shrinks it.
3. Drag along the F/G border. Cells tint live, status bar counts
   "+18 cells → G", F's chip count drops in real time. Drag over sea:
   badge "Sea — kingdoms paint on land", zero cells claimed, no
   mystery. Release: one undo step. If G is now two components, a
   warning row appears with Undo / Keep.
4. `Cmd/Ctrl+S`. No dialog. Status bar: "Saved 09:41". `Cmd/Ctrl+E`,
   PNG 2×, Export. Done — four shortcuts, zero windows opened.

## 10. Build order implied by this design

1. **Chrome shell:** layout §5, tokens §8, presets, status bar,
   global undo skeleton, save/save-as/export-PNG done right (§6.8).
2. **Now tools:** Select/inspector, Kingdom paint (§6.4), Town,
   Label tiers (§6.5), colour component (§6.6), search `Cmd/Ctrl+K`.
3. **Next tools:** Height brush + Doodle/trace + palette import,
   Culture paint, Rivers/Routes regenerate-with-diff.
4. **Later:** Measure, SVG export, relief styling, annotation layers.

Each step ships usable on ARE; no step requires the next.

## 11. Acceptance checklist (verify, don't assume)

- [ ] Empty state: no map → §6.7 card, ARE sample opens in one click.
- [ ] ARE at fit view: 10 kingdoms, capitals labelled, Political
      preset, 60 fps pan/zoom on Hubert's Mac; screenshot checked.
- [ ] Paint stroke: preview ring + count, sea badge, one `Cmd+Z`
      undoes the whole stroke, split-kingdom warning fires.
- [ ] Hex: paste `#AAC378` into a kingdom colour → exact colour,
      invalid hex reverts with reason, eyedropper matches canvas.
- [ ] Save: edit → dirty dot → `Cmd+S` → no dialog → reload file →
      edit present; autosave recovery offered after a forced quit.
- [ ] Export: PNG 2× matches canvas preset; `.map` still opens in
      Azgaar; export never overwrites the `.map`.
- [ ] Chrome: `Tab` hides all, `?` sheet matches §7, every tooltip
      shows its shortcut, inspector collapses and is remembered.
- [ ] Labels: realm names readable at fit, town names appear ≥60%,
      halo keeps text legible over `#A0321E` highland.

## 12. Open questions for Hubert

1. Accent colour: atlas gold `#C8A24A` (proposed) or keep a
   BVB/DataHub-style lime accent for family resemblance?
2. Label serif: bundle Cinzel itself (licence permitting) or a
   Cinzel-like alternative? Any diacritics needed beyond Latin?
3. Default preset on open: Political (Azgaar/ARE habit) or Physical
   (terrain-first, kingdoms on demand)?
4. Kingdom paint over sea: hard-block (proposed) or allow painting
   sea cells as claimed waters later?
5. Export title cartouche: wanted for book-cover-style exports, or
   keep exports clean map-only?

---

## Sources

Accessed 2026-12-23. Primary docs preferred; one independent review
for Wonderdraft details its own site does not document.

**Azgaar Fantasy Map Generator**
- [A1] Quick Start Tutorial — https://github.com/Azgaar/Fantasy-Map-Generator/wiki/Quick-Start-Tutorial
- [A2] User Interface — https://github.com/Azgaar/Fantasy-Map-Generator/wiki/User-Interface
- [A3] Heightmap customization — https://github.com/Azgaar/Fantasy-Map-Generator/wiki/Heightmap-customization
- [A4] Hotkeys — https://github.com/Azgaar/Fantasy-Map-Generator/wiki/Hotkeys
- [A5] Azgaar update notes v1.155.0 (colour picker rework) — https://www.patreon.com/azgaar/posts/update-v1-155-0-173171714
- Q&A (save/export, performance) — https://github.com/Azgaar/Fantasy-Map-Generator/wiki/Q&A

**Wonderdraft**
- [W1] Official site / features — https://wonderdraft.net/sitemap.html
- [W2] Quick Guide (Megasploot wiki) — https://github-wiki-see.page/m/Megasploot/Wonderdraft/wiki/Quick-Guide
- [W3] Independent review (trace layer, regions, themes, Mac status) — https://authortoolstack.com/listings/wonderdraft/
- [W4] Shortcuts (Megasploot wiki) — https://github-wiki-see.page/m/Megasploot/Wonderdraft/wiki/Shortcuts

**Inkarnate**
- [I1] Editor Overview — https://help.inkarnate.com/articles/6452044-editor-overview
- [I2] Create your First Map — https://help.inkarnate.com/articles/5374358-create-your-first-map
- [I3] What is Inkarnate — https://help.inkarnate.com/articles/2068557-what-is-inkarnate
- [I4] Layer Panel — https://help.inkarnate.com/articles/4641701-layer-panel
- [I5] Brush Tool — https://help.inkarnate.com/articles/4018103-brush-tool
- [I6] Text Tool — https://help.inkarnate.com/articles/5385303-text-tool
- [I7] Color Picker — https://help.inkarnate.com/articles/6227909-color-picker
- Line & Shape Tools — https://help.inkarnate.com/articles/3822773-line-and-shape-tools

**This repo**
- `README.md` (roadmap, scope, Islamabad palette), `src/render.rs`
  (exact palette stops), `src/app.rs` (provisional shell this design
  replaces).

## RapidGems-dark shell (Hubert direction, 2026-12-23)

Reference: [RapidGems on Dribbble](https://dribbble.com/RapidGems) —
Quyara AI Fitness Dashboard, Finova BFSI Light & Dark, Modern
Productivity Dashboard, Smart Task Manager Dark UI, PulseMate.
(Profile reviewed; individual shot pages returned empty bodies to the
fetcher, so the language below is from the profile + Hubert's brief.)

Extracted language, applied dark: near-black ground (#0B0C0E),
charcoal floating cards (#17191E / #20232A) with 10px gaps and large
22px corner radius, pill navigation/chips (18px radius), soft
gold→sage accent gradient (#D9B45C → #9DB380) as strip + selected
pill fill, stat chips (kingdoms/towns/rivers/routes) at the inspector
top, rounded kingdom list rows with selected pill, rounded search,
generous padding/spacing, calm minimal chrome. The map canvas stays
the atlas, now itself a rounded floating card. Functionality and
keyboard model unchanged.
