# FantasyGenerator

Hubert's own fantasy map app — pure Rust + egui, ARE-first.

A clean-room alternative to Azgaar's Fantasy Map Generator, built around
how ARE was actually made: doodle → heightmap → climate → rivers →
cultures → settlements → states → routes → styling. It reads and writes
Azgaar `.map` files so existing worlds keep working.

> Format inspiration: [Azgaar/Fantasy-Map-Generator](https://github.com/Azgaar/Fantasy-Map-Generator)
> (MIT, © 2017–2024 Max Haniyeu). No Azgaar code is used in this project;
> the `.map` parser and geometry reconstruction here are original.

## Status

Editor MVP. Dark modern chrome, atlas/Islamabad canvas, map is the hero.
Design research: [docs/DESIGN.md](docs/DESIGN.md) · Roadmap: [docs/ROADMAP.md](docs/ROADMAP.md)

Working now:

- `.map` parser: header, settings, grid, states, burgs, cultures,
  rivers, routes, pack cell arrays (biome/burg/culture/population/state/…)
- Exact pack-cell geometry reconstruction (drop deep ocean, split
  coastal pairs, Delaunay/Voronoi neighbours) — verified against ARE:
  4,513 pack cells, 2,762 land, every kingdom one component
- Headless CLI: `--check` summary, `--render` PNG
- Terrain in the Islamabad palette with exact hex values
  (water `#B9E1FF #DCF0FF #F5FAFA`, land `#AAC378 #E6CD9B #C89B69
  #C3733C #AA4B00 #A0321E`)
- Provisional egui shell: pan/zoom canvas, layer toggles, kingdom
  paint brush, rename, save copy back to `.map`

## Usage

```sh
cargo run -- path/to/map.map   # or no arg: bundled ARE sample          # open the app with a map
cargo run -- --check path/to/map.map  # parse + summary
cargo run -- --render path/to/map.map out.png
cargo test
# test against a real map without committing it:
MAP_GENERATOR_TEST_MAP=path/to/map.map cargo test
```

## Roadmap

1. **Load / render** — `.map` in, atlas-quality canvas out (groundwork done)
2. **Paint / rename / save** — state brush, town/kingdom editing, `.map` out
3. **Heightmap import** — doodle tracing, ≤15-colour converter, basin design
4. **Rivers** — drainage simulation, trunk rivers with tributaries
5. **Cultures / settlements / states / routes** — 1300s placement rules,
   placeholder naming schemes, main-routes pruning
6. **Styling** — exact-hex palettes, label rules, atlas export

Deliberately out of scope: religions, markers, military, emblems.

## License

MIT — see [LICENSE](LICENSE).
