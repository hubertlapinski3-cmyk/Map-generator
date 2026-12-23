//! FantasyGenerator — Hubert's own fantasy map app (pure Rust + egui).
//!
//! Editor-first app: `.map` parser + geometry reconstruction, egui
//! shell (tool rail / inspector / presets), headless check/render/bench CLI.
// GUI subsystem on Windows (no console window behind the app);
// CLI invocations re-attach to the parent console in main().
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod bundle;
mod export_job;
mod icons;
mod delaunay_js;
mod earth;
mod labels;
mod map;
mod render;
mod view3d;

use std::path::PathBuf;
use std::process::ExitCode;

fn same_path(a: &str, b: &str) -> bool {
    let canon = |p: &str| std::fs::canonicalize(p)
        .unwrap_or_else(|_| PathBuf::from(p));
    canon(a) == canon(b)
}

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  fantasy-generator [file.map]                 open the app (optionally with a map)");
    eprintln!("  fantasy-generator --check <file.map>         parse and print a summary");
    eprintln!("  fantasy-generator --render <file.map> <out.png>  render a PNG headlessly");
    eprintln!("  fantasy-generator --bench <file.map>         profile load/atlas/relief/3D renders");
    eprintln!("  fantasy-generator --spikes <file.map>        outline spike metric per feature");
    eprintln!("  fantasy-generator --make-biome-test <in.map> <out.map>  paint Hot desert disc (Azgaar biome verify)");
    eprintln!("  fantasy-generator --make-test-edit <in.map> <out.map>  paint+rename, save (Azgaar reload test)");
    eprintln!("  fantasy-generator --heightmap <in.png> <out.png>  quantize doodle to 15-colour Azgaar heightmap");
    eprintln!("  fantasy-generator --apply-heightmap <in.map> <in.png> <out.map> [strength]  apply heights, coastline locked");
    eprintln!("  fantasy-generator --make-pass5-test <in.map> <out.map>  province+notes+biome+delete-province (Azgaar reload test)");
    eprintln!("  fantasy-generator --export-svg|--export-geojson|--export-json <in.map> <out>  vector/GIS/summary export");
    eprintln!("  fantasy-generator --export-bundle <in.map> <out.zip>  shareable zip: .map + decor sidecar + README");
    eprintln!("  fantasy-generator --make-pass13-test <in.map> <out.map>  new river+route+culture (Azgaar reload test)");
    eprintln!("  fantasy-generator --make-pass12-test <in.map> <out.map>  form/type/group/scale edits (Azgaar reload test)");
    eprintln!("  fantasy-generator --make-pass14-test <in.map> <out.map>  climate/coords edit + recompute (Azgaar reload test)");
    eprintln!("  fantasy-generator --make-pass16-test <in.map> <out.map>  regenerated relief + full kingdom labels + names (Azgaar reload test)");
    eprintln!("  fantasy-generator --make-pass15-test <in.map> <out.map>  generated names + label style (Azgaar reload test)");
    eprintln!("  fantasy-generator --generate-names <in.map> [seed]  preview culture-flavoured placeholder renames");
    eprintln!("  fantasy-generator --transform <in.map> <out.map> <flip-h|flip-v|rot90|rot180|rot270>  exact index-preserving transform");
    eprintln!("  fantasy-generator --render3d <file.map> <out.png> <atlas|true|globe> [palette-index]  3D snapshot PNG");
    eprintln!("  fantasy-generator --palette-sheet <file.map> <out.png>  ARE in every topography palette");
    eprintln!("  fantasy-generator --compare <file.map> <out.png> <europe|usa|africa|south-america|australia|greenland|uk|belgium|france|germany|spain|italy|japan|china|brazil|india> [are-over]  true-scale 50% overlay");
    eprintln!("  fantasy-generator --icons <file.map> <out.png>  hand-drawn icon contact sheet (original line work)");
    eprintln!("  fantasy-generator --make-pass17-test <in.map> <out.map>  Wellington palette scheme (Azgaar reload test)");
    eprintln!("  fantasy-generator --make-pass18-test <in.map> <out.map>  Wellington exact palette, no Ancient sepia/blur (Azgaar reload test)");
    eprintln!("  fantasy-generator --crop <in.map> <out.map> <x0> <y0> <x1> <y1> [scale]  submap: crop region, keep intersecting entities");
    eprintln!("  fantasy-generator --resample <in.map> <out.map> <scale>  resample whole canvas density (0.5/2)");
    eprintln!("  fantasy-generator --make-pass19-test <in.map> <out.map>  x2 northern submap crop (Azgaar reload test)");
    eprintln!("  fantasy-generator --new-from-heightmap <in.png> <out.map> [name] [preserve|portrait|landscape|square]  blank world scaffold");
    eprintln!("  fantasy-generator --new-blank <out.map> [name] [width] [height] [km-per-px]  blank ocean, paint coastlines in app");
    eprintln!("  fantasy-generator --make-germany-test <out.map> [out.png]  Germany from blank ocean via creator APIs (Azgaar reload test)");
}

/// FG_WINDOW=900x650 overrides the startup size (screenshot testing).
fn window_size() -> [f32; 2] {
    if let Ok(v) = std::env::var("FG_WINDOW") {
        let mut it = v.split('x');
        if let (Some(w), Some(h)) = (it.next(), it.next()) {
            if let (Ok(w), Ok(h)) = (w.parse::<f32>(), h.parse::<f32>()) {
                if w.is_finite() && h.is_finite() && w >= 320.0 && h >= 240.0 { return [w, h]; }
            }
        }
    }
    [1100.0, 800.0]
}


/// Germany from scratch (pass 33 test): blank ocean -> creator
/// fill/strokes (outline, North/Baltic sea, low north, central
/// hills, Alps) -> kingdom, towns, rivers. Same APIs the app's
/// Paint Coast tool calls; coordinates are hand-approximated
/// lon/lat, so resemblance is outline-level, not survey-grade.
fn make_germany(out: &str, png: Option<&str>) -> Result<String, String> {
    use map::CreatorMode::*;
    let (w, h) = (900.0, 1150.0);
    let proj = |lon: f64, lat: f64| ((lon - 5.5) / 10.0 * w, (55.4 - lat) / 8.5 * h);
    let outline_ll: [(f64, f64); 48] = [
        (6.8,53.4),(7.2,53.7),(8.1,53.9),(8.7,53.9),(9.0,54.0),(8.9,54.9),
        (9.4,54.9),(10.0,54.9),(10.4,54.4),(10.9,54.1),(11.2,54.1),(12.1,54.2),
        (13.4,54.4),(14.2,53.9),(14.4,53.4),(14.6,52.8),(14.8,52.0),(15.0,51.8),
        (14.9,51.2),(14.6,50.9),(13.9,50.9),(13.2,50.6),(12.5,50.4),(12.0,50.0),
        (12.4,49.7),(12.7,49.0),(13.0,48.9),(13.4,48.6),(12.9,48.3),(12.2,47.9),
        (11.9,47.6),(11.0,47.4),(10.4,47.4),(9.7,47.6),(8.6,47.7),(7.6,47.6),
        (7.8,48.4),(8.2,48.9),(8.4,49.4),(6.9,49.6),(6.4,49.9),(6.1,50.2),
        (6.2,50.8),(6.0,51.2),(6.1,51.8),(6.6,52.2),(6.9,52.6),(7.0,53.0)];
    let outline: Vec<(f64, f64)> = outline_ll.iter().map(|&(lo, la)| proj(lo, la)).collect();
    let mut m = map::MapData::blank_ocean(w, h, "Germany (from scratch)", 0.82)
        .map_err(|e| e.to_string())?;
    let stroke = |m: &map::MapData, pts_ll: &[(f64, f64)], radius: f64,
                  mode: map::CreatorMode, target: f64, amount: f64|
        -> Result<map::MapData, String> {
        let pts: Vec<(f64, f64)> = pts_ll.iter().map(|&(lo, la)| proj(lo, la)).collect();
        Ok(m.creator_stroke(&pts, radius, mode, target, amount)
            .map_err(|e| e.to_string())?.0)
    };
    // Landmass, then sea depth north (North Sea west, Baltic east).
    m = m.creator_fill_polygon(&outline, 26.0).map_err(|e| e.to_string())?.0;
    m = stroke(&m, &[(6.0,55.3),(8.0,55.35),(9.3,55.35)], 70.0, SetLevel, 8.0, 0.0)?;
    m = stroke(&m, &[(10.8,55.35),(12.5,55.2),(14.5,55.0)], 65.0, SetLevel, 10.0, 0.0)?;
    m = stroke(&m, &[(7.0,54.3),(8.7,54.45)], 36.0, SetLevel, 15.0, 0.0)?;
    // North German Plain: flat lowland.
    m = stroke(&m, &[(6.8,52.6),(9.5,52.8),(12.5,52.9),(14.2,53.2)], 110.0, Flatten, 25.0, 0.0)?;
    // Central uplands: Eifel, Sauerland, Harz, Thuringian Forest,
    // Erzgebirge, Black Forest, Bavarian Forest, Swabian Alb.
    for (pts, r, t) in [
        (&[(6.6,50.2),(7.0,50.4)][..], 55.0, 42.0),
        (&[(7.8,51.2),(8.6,51.3)][..], 60.0, 44.0),
        (&[(10.3,51.8),(10.9,51.8)][..], 48.0, 48.0),
        (&[(10.5,50.6),(11.3,50.5)][..], 55.0, 46.0),
        (&[(12.6,50.5),(13.6,50.8)][..], 55.0, 48.0),
        (&[(8.0,48.3),(8.3,47.9)][..], 52.0, 50.0),
        (&[(12.6,49.1),(13.4,48.9)][..], 55.0, 46.0),
        (&[(9.0,48.4),(10.2,48.7)][..], 60.0, 42.0),
        (&[(9.6,51.0),(10.2,50.9)][..], 70.0, 40.0),
    ] { m = stroke(&m, pts, r, SetLevel, t, 0.0)?; }
    // Alps along the southern border + a peaks core.
    m = stroke(&m, &[(9.9,47.5),(11.0,47.45),(12.0,47.6),(12.8,47.8)], 46.0, SetLevel, 72.0, 0.0)?;
    m = stroke(&m, &[(10.6,47.45),(11.6,47.55)], 30.0, SetLevel, 84.0, 0.0)?;
    // Smooth the uplands so they read as ranges, not discs.
    m = stroke(&m, &[(7.0,50.8),(10.0,51.0),(13.0,50.6)], 150.0, Smooth, 0.0, 0.0)?;
    m = stroke(&m, &[(10.0,47.6),(12.0,47.8)], 70.0, Smooth, 0.0, 0.0)?;
    // One kingdom over all land.
    let gid = m.create_state("Germany".into(), [0xB9, 0xC4, 0x9A], None);
    if gid == 0 { return Err("Germany kingdom creation refused".into()); }
    for gx in [150.0, 450.0, 750.0] {
        for gy in [200.0, 575.0, 950.0] { m.paint(gx, gy, 420.0, gid); }
    }
    // Towns (lon, lat, population thousands-ish for label tiers).
    let towns = [("Berlin",13.40,52.52,3600.0),("Hamburg",10.00,53.55,1900.0),
        ("Munich",11.58,48.14,1500.0),("Cologne",6.96,50.94,1080.0),
        ("Frankfurt",8.68,50.11,760.0),("Stuttgart",9.19,48.78,630.0),
        ("Dresden",13.74,51.05,560.0),("Hanover",9.73,52.37,540.0),
        ("Leipzig",12.37,51.34,600.0),("Bremen",8.80,53.08,570.0),
        ("Nuremberg",11.08,49.45,520.0),("Freiburg",7.85,48.00,230.0)];
    let mut berlin = 0;
    for (name, lo, la, pop) in towns {
        let (x, y) = proj(lo, la);
        let id = m.add_burg(x, y, name.into())
            .ok_or_else(|| format!("town {name} refused (sea?)"))?;
        if let Some(b) = m.burgs.iter_mut().find(|b| b.id == id) {
            b.population = pop; // Azgaar units: thousands
            b.group = if pop >= 1000.0 { "city".into() } else { "town".into() };
        }
        if name == "Berlin" { berlin = id; }
    }
    if !m.set_capital(berlin) { return Err("Berlin capital refused".into()); }
    // Rivers: nearest-land waypoints joined through pack neighbours.
    let river = |m: &mut map::MapData, name: &str, pts_ll: &[(f64, f64)]|
        -> Result<(), String> {
        let mut cells: Vec<usize> = Vec::new();
        for &(lo, la) in pts_ll {
            let (x, y) = proj(lo, la);
            let target = m.nearest_land_cell(x, y)
                .ok_or_else(|| format!("river {name}: no land at {lo},{la}"))?;
            if let Some(&last) = cells.last() {
                if last == target { continue; }
                // BFS through neighbours.
                let mut prev = vec![usize::MAX; m.cells.len()];
                let mut q = std::collections::VecDeque::from([last]);
                prev[last] = last;
                while let Some(u) = q.pop_front() {
                    if u == target { break; }
                    for &v in &m.cells[u].neighbors {
                        if prev[v] == usize::MAX { prev[v] = u; q.push_back(v); }
                    }
                }
                if prev[target] == usize::MAX {
                    return Err(format!("river {name}: no path"));
                }
                let mut path = vec![target];
                let mut cur = target;
                while cur != last { cur = prev[cur]; path.push(cur); }
                path.reverse();
                for c in path.into_iter().skip(1) {
                    if cells.last() != Some(&c) && !cells.contains(&c) { cells.push(c); }
                }
            } else { cells.push(target); }
        }
        m.create_river(cells, name.into())
            .map(|_| ()).ok_or_else(|| format!("river {name} refused"))
    };
    river(&mut m, "Rhine", &[(7.6,47.6),(7.85,48.0),(8.4,49.0),(8.27,50.0),
        (7.6,50.36),(6.96,50.94),(6.77,51.23),(6.1,51.85)])?;
    river(&mut m, "Elbe", &[(13.9,50.9),(13.74,51.05),(12.6,51.9),
        (11.63,52.13),(10.9,53.0),(10.0,53.55),(8.9,53.85)])?;
    river(&mut m, "Danube", &[(8.5,47.95),(10.0,48.4),(11.4,48.8),
        (12.1,49.02),(13.43,48.57)])?;
    river(&mut m, "Weser", &[(9.7,51.4),(9.2,52.3),(8.8,53.08),(8.55,53.6)])?;
    river(&mut m, "Oder", &[(14.9,51.2),(14.6,52.3),(14.4,53.4)])?;
    // Real coordinates/climate frame for the test world.
    let mut world = m.world.clone();
    world.lat_n = 55.4; world.lat_s = 46.9;
    world.lon_w = 5.5; world.lon_e = 15.5;
    world.equator = 26.0; world.north_pole = -30.0; world.south_pole = -30.0;
    world.precipitation = 58.0;
    m.set_world(world, true, true);
    m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
    let re = map::MapData::load(&PathBuf::from(out)).map_err(|e| e.to_string())?;
    if let Some(png) = png {
        let mut layers = render::Layers::default();
        layers.label_style = re.label_style;
        render::render_png(&re, layers, 0.9, &PathBuf::from(png))
            .map_err(|e| e.to_string())?;
    }
    let spikes: Vec<String> = re.spike_report().iter()
        .map(|(fid, ty, n, seg, exc)| format!("{fid}:{ty} {n}v seg{seg:.0} exc{exc:.0}"))
        .collect();
    Ok(format!(
        "Germany from blank ocean: {} cells ({} land), {} kingdoms, {} towns, {} rivers, capital {}; outlines [{}]; saved {out}{} (reload-verified)",
        re.cells.len(), re.land_cells(), re.active_states().count(),
        re.active_burgs().count(), re.active_rivers().count(),
        re.capitals().iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(", "),
        spikes.join(", "),
        png.map(|p| format!(", atlas {p}")).unwrap_or_default()))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(windows)]
    if !args.is_empty() {
        // windows_subsystem="windows" detaches the console; attach
        // to the parent's so CLI output (--check/--bench/…) shows.
        extern "system" { fn AttachConsole(pid: u32) -> i32; }
        unsafe { AttachConsole(u32::MAX); } // ATTACH_PARENT_PROCESS
    }
    if let Some(flag) = args.first().filter(|a| a.starts_with("--"))
        .filter(|a| !matches!(a.as_str(),
            "--check" | "--render" | "--bench" | "--spikes" | "--help"
            | "--make-biome-test" | "--make-test-edit" | "--heightmap"
            | "--apply-heightmap" | "--make-pass5-test" | "--export-svg"
            | "--export-geojson" | "--export-json" | "--export-bundle" | "--make-pass13-test"
            | "--make-pass12-test" | "--make-pass14-test" | "--make-pass16-test"
            | "--make-pass15-test" | "--generate-names" | "--transform"
            | "--render3d" | "--palette-sheet" | "--icons" | "--compare" | "--make-pass17-test"
            | "--make-pass18-test" | "--crop" | "--resample"
            | "--make-pass19-test" | "--new-from-heightmap" | "--new-blank" | "--make-germany-test")) {
        eprintln!("error: unknown option {flag}");
        print_usage();
        return ExitCode::FAILURE;
    }
    match args.first().map(|s| s.as_str()) {
        Some("--check") => {
            let Some(path) = args.get(1) else {
                print_usage();
                return ExitCode::FAILURE;
            };
            match map::MapData::load(&PathBuf::from(path)) {
                Ok(map) => {
                    print!("{}", map.summary());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("--render") => {
            let (Some(path), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage();
                return ExitCode::FAILURE;
            };
            if same_path(path, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            match map::MapData::load(&PathBuf::from(path))
                .map_err(|e| e.to_string())
                .and_then(|m| {
                    render::render_png(&m, { let mut l = render::Layers::default(); l.label_style = m.label_style; l.palette = m.palette; l.relief_density = m.relief_density; l.relief_size = m.relief_size; l }, 0.75, &PathBuf::from(out))
                        .map_err(|e| e.to_string())
                }) {
                Ok(()) => {
                    println!("wrote {out}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("--bench") => {
            let Some(path) = args.get(1) else { print_usage(); return ExitCode::FAILURE; };
            let t_load = std::time::Instant::now();
            match map::MapData::load(&PathBuf::from(path)) {
                Ok(m) => {
                    println!("load: {:.1} ms ({} cells)", t_load.elapsed().as_secs_f64() * 1000.0, m.cells.len());
                    let layers = { let mut l = render::Layers::default();
                        l.label_style = m.label_style; l.palette = m.palette;
                        l.relief_density = m.relief_density; l.relief_size = m.relief_size; l };
                    fn bench(name: &str, n: usize, mut f: impl FnMut() -> usize) {
                        f(); // warm caches/fonts
                        let t = std::time::Instant::now();
                        let mut acc = 0usize;
                        for _ in 0..n { acc = acc.wrapping_add(f()); }
                        std::hint::black_box(acc);
                        println!("{name}: {:.1} ms/frame avg over {n}",
                            t.elapsed().as_secs_f64() * 1000.0 / n as f64);
                    }
                    bench("atlas render", 20, || {
                        render::render_image(&m, layers, 0.75, true).width() as usize });
                    let mut no_relief = layers; no_relief.relief = false;
                    bench("atlas no-relief", 20, || {
                        render::render_image(&m, no_relief, 0.75, true).width() as usize });
                    bench("atlas no-labels", 20, || {
                        render::render_image(&m, layers, 0.75, false).width() as usize });
                    {
                        // Orbit frame with cached grid (pass 22):
                        // yaw changes every call, grid sampled once.
                        let view = view3d::View3d::default();
                        let grid = view3d::sample_grid(&m, layers, &view);
                        let mut yaw = 0.0f64;
                        bench("3d orbit (cached grid)", 20, || {
                            yaw += 0.05;
                            let v = view3d::View3d { yaw, ..view };
                            view3d::build_scene_with_grid(&m, layers, &v, 1200.0, 900.0, &grid).tris.len() });
                    }
                    bench("relief icons", 50, || {
                        render::relief_icons_with(&m, layers.relief_density, layers.relief_size).len() });
                    for mode in [view3d::Mode3d::Atlas, view3d::Mode3d::TrueScale,
                                 view3d::Mode3d::Globe] {
                        let view = view3d::View3d { mode, ..Default::default() };
                        bench(&format!("3d scene {}", mode.label()), 20, || {
                            view3d::build_scene(&m, layers, &view, 1200.0, 900.0).tris.len() });
                        bench(&format!("3d png {}", mode.label()), 10, || {
                            view3d::render_scene_png(&m, layers, &view, 1200, 900).width() as usize });
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
            }
        }
        Some("--spikes") => {
            let Some(path) = args.get(1) else { print_usage(); return ExitCode::FAILURE; };
            match map::MapData::load(&PathBuf::from(path)) {
                Ok(m) => {
                    for (fid, ftype, n, seg, exc) in m.spike_report() {
                        println!("feature {fid} {ftype}: {n} vertices, max segment {seg:.1}px, max excursion {exc:.1}px");
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
            }
        }
        Some("--make-biome-test") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let run = || -> Result<String, String> {
                let mut m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let capital = m.capitals().into_iter().next().cloned()
                    .ok_or("no capital to anchor the test")?;
                let desert = m.biomes.iter().find(|b| b.id != 0 && b.name.to_lowercase().contains("hot desert"))
                    .cloned().ok_or("no Hot desert biome in map")?;
                let before = m.cells.iter().filter(|c| c.is_land() && c.biome == desert.id).count();
                let painted = m.paint_biome(capital.x, capital.y, 90.0, desert.id);
                if painted == 0 { return Err("biome paint ineffective".into()); }
                let after = m.cells.iter().filter(|c| c.is_land() && c.biome == desert.id).count();
                m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                // Reload-verify: counts must survive save/reparse.
                let re = map::MapData::load(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let re_after = re.cells.iter().filter(|c| c.is_land() && c.biome == desert.id).count();
                if re_after != after {
                    return Err(format!("biome reload mismatch: {after} in memory, {re_after} after reload"));
                }
                Ok(format!("biome '{}' (id {}) painted {painted} cells in r=90 disc on capital {} ({:.0},{:.0}); land cells with biome: {before} -> {after} (reload-verified); saved {out}",
                    desert.name, desert.id, capital.name, capital.x, capital.y))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }
        Some("--make-test-edit") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let run = || -> Result<String, String> {
                let mut m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                // Paint a visible border change: disc on the A/B frontier
                // (first land cell of the first kingdom touching another).
                let mut painted = 0;
                'outer: for i in 0..m.cells.len() {
                    let (st, x, y) = (m.cells[i].state, m.cells[i].x, m.cells[i].y);
                    if st == 0 || !m.cells[i].is_land() { continue; }
                    for &nb in &m.cells[i].neighbors.clone() {
                        let other = m.cells[nb].state;
                        if other != 0 && other != st {
                            painted = m.paint(x, y, 26.0, other);
                            break 'outer;
                        }
                    }
                }
                // Rename a capital + a river so reload shows text changes.
                if let Some(b) = m.burgs.iter_mut().find(|b| b.capital && !b.removed) {
                    b.name = format!("{}-Edited", b.name);
                }
                if let Some(r) = m.rivers.iter_mut().find(|r| !r.removed) {
                    r.name = format!("{}-Edited", r.name);
                }
                // Delete a leaf river (no tributaries) + a route: Azgaar
                // deletion filters entries out, so counts drop by exactly 1.
                let leaf = m.rivers.iter().filter(|r| !r.removed)
                    .find(|r| !m.rivers.iter().any(|t| t.id != r.id && (t.parent == r.id || t.basin == r.id)))
                    .map(|r| r.id);
                if let Some(id) = leaf { m.delete_river(id); }
                if let Some(r) = m.routes.iter_mut().find(|r| !r.removed) {
                    r.name = format!("{}-Edited", r.name);
                }
                if let Some(id) = m.routes.iter().filter(|r| !r.removed).nth(1).map(|r| r.id) {
                    m.delete_route(id);
                }
                m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                Ok(format!("painted {painted} cells, renamed capital+river+route, deleted 1 river + 1 route, saved {out}"))
            };
            match run() {
                Ok(msg) => { println!("{msg}"); ExitCode::SUCCESS }
                Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
            }
        }

        Some("--make-pass5-test") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let run = || -> Result<String, String> {
                let mut m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let capital = m.capitals().into_iter().next().cloned()
                    .ok_or("no capital to anchor the test")?;
                let (state, cx, cy) = (capital.state, capital.x, capital.y);
                // Create + paint a province inside the capital's kingdom.
                let pid = m.create_province("FG-Pass5 Province".into(), [0x7a, 0xb5, 0xd6], state);
                if pid == 0 { return Err("province creation refused (duplicate?)".into()); }
                // Doomed province first so its deletion cannot steal
                // cells from the surviving province count.
                let doomed = m.create_province("FG-Pass5 Doomed".into(), [0xd6, 0x7a, 0x9b], state);
                let doomed_cells = if doomed > 0 { m.paint_province(cx - 70.0, cy - 40.0, 40.0, doomed) } else { 0 };
                let deleted = doomed > 0 && m.delete_province(doomed);
                let prov_cells = m.paint_province(cx, cy, 55.0, pid);
                // Kingdom + town notes.
                if let Some(s) = m.states.iter_mut().find(|s| s.id == state) {
                    s.note = "FG-PASS5 kingdom note: created in FantasyGenerator.".into();
                }
                if let Some(b) = m.burgs.iter_mut().find(|b| b.id == capital.id) {
                    b.note = "FG-PASS5 town note: capital of the test kingdom.".into();
                }
                // Paint biome cells (Hot desert if present) offset from capital.
                let desert = m.biomes.iter().find(|b| b.name.to_lowercase().contains("hot desert"))
                    .map(|b| b.id).unwrap_or_else(|| m.default_land_biome());
                let biome_cells = m.paint_biome(cx + 70.0, cy + 40.0, 45.0, desert);
                if prov_cells == 0 || biome_cells == 0 || doomed_cells == 0 || !deleted {
                    return Err(format!("test edit ineffective: province {prov_cells}, biome {biome_cells}, doomed {doomed_cells}, deleted {deleted}"));
                }
                m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                Ok(format!("province FG-Pass5 Province painted {prov_cells} cells in kingdom {}, notes on kingdom+{}, biome painted {biome_cells} cells, doomed province {doomed_cells} cells deleted={deleted}, saved {out}",
                    m.states.iter().find(|s| s.id == state).map(|s| s.name.clone()).unwrap_or_default(), capital.name))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }
        Some(cmd @ ("--export-svg" | "--export-geojson" | "--export-json")) => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let run = || -> Result<String, String> {
                let m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let body = match cmd {
                    "--export-svg" => m.export_svg(),
                    "--export-geojson" => m.export_geojson(),
                    _ => m.export_json(),
                };
                std::fs::write(out, &body).map_err(|e| e.to_string())?;
                Ok(format!("wrote {out} ({} bytes)", body.len()))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }
        Some("--export-bundle") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let run = || -> Result<String, String> {
                let m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let stem = std::path::Path::new(inp).file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .filter(|s| !s.is_empty()).unwrap_or_else(|| "map".into());
                let (zip, icons, stem) = bundle::map_bundle(&m, &stem)?;
                std::fs::write(out, &zip).map_err(|e| e.to_string())?;
                Ok(if icons > 0 {
                    format!("wrote {out} ({} bytes, {stem}.map + {icons} decor icon(s) sidecar + README)", zip.len())
                } else {
                    format!("wrote {out} ({} bytes, {stem}.map + README; no decor icons)", zip.len())
                })
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }
        Some("--make-pass12-test") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let run = || -> Result<String, String> {
                let mut m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let sid = m.active_states().next().map(|s| s.id).ok_or("no kingdom")?;
                if !m.set_state_form(sid, "Empire") { return Err("set_state_form failed".into()); }
                if !m.set_state_props(sid, "Naval", 4.5) { return Err("set_state_props failed".into()); }
                let cid = m.active_cultures().next().map(|c| c.id).ok_or("no culture")?;
                let code = m.cultures.iter().find(|c| c.id == cid).map(|c| c.code.clone()).unwrap_or_default();
                if !m.set_culture_props(cid, "Highland", 2.5, &code) { return Err("set_culture_props failed".into()); }
                let bid = m.active_burgs().find(|b| !b.capital).map(|b| b.id).ok_or("no town")?;
                if !m.set_burg_group(bid, "fort") { return Err("set_burg_group failed".into()); }
                let rid = m.active_routes().next().map(|r| r.id).ok_or("no route")?;
                if !m.set_route_group(rid, "trails") { return Err("set_route_group failed".into()); }
                let wid = m.active_rivers().next().map(|r| r.id).ok_or("no river")?;
                if !m.set_river_group(wid, "frozen") { return Err("set_river_group failed".into()); }
                if !m.set_distance(1.25, "km") { return Err("set_distance failed".into()); }
                m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let re = map::MapData::load(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let st = re.states.iter().find(|s| s.id == sid).unwrap();
                if st.form_name != "Empire" || st.form != "Monarchy" || st.kind != "Naval"
                    || (st.expansionism - 4.5).abs() > 1e-9
                    || re.burgs.iter().find(|b| b.id == bid).map(|b| b.group.as_str()) != Some("fort")
                    || re.routes.iter().find(|r| r.id == rid).map(|r| r.group.as_str()) != Some("trails")
                    || re.rivers.iter().find(|r| r.id == wid).map(|r| r.group.as_str()) != Some("frozen")
                    || (re.distance_scale - 1.25).abs() > 1e-9 {
                    return Err("pass12 reload mismatch".into());
                }
                Ok(format!("kingdom {} -> Empire/Monarchy/Naval/4.5 fullName '{}', culture {} Highland/2.5, town {bid} fort, route {rid} trails, river {wid} frozen, scale 1.25 km/unit; saved {out} (reload-verified)",
                    st.name, st.full_name,
                    re.cultures.iter().find(|c| c.id == cid).map(|c| c.name.clone()).unwrap_or_default()))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }
        Some("--make-pass13-test") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let run = || -> Result<String, String> {
                let mut m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let aa = m.capitals().into_iter().find(|b| b.name == "Aa")
                    .or_else(|| m.capitals().into_iter().next()).ok_or("no capital")?.clone();
                let ab = m.active_burgs().find(|b| b.state == aa.state && !b.capital)
                    .ok_or("no second town")?.clone();
                let cells = m.chain_through(&[aa.cell, ab.cell], true).ok_or("no land chain")?;
                let rid = m.create_river(cells, "FG-Pass13 River".into()).ok_or("create_river failed")?;
                let route_id = m.create_route_between_burgs(aa.id, ab.id, "roads",
                    "FG-Pass13 Route".into()).ok_or("create_route failed")?;
                let center = m.nearest_land_cell(aa.x + 60.0, aa.y).ok_or("no land")?;
                let cid = m.create_culture("FG-Pass13 Culture".into(), [0xC0, 0x39, 0x2B], center)
                    .ok_or("create_culture failed")?;
                let (cx, cy) = (m.cells[center].x, m.cells[center].y);
                let painted = m.paint_culture(cx, cy, 45.0, cid);
                m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let re = map::MapData::load(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                if re.rivers.iter().find(|r| r.id == rid).map(|r| r.name.as_str()) != Some("FG-Pass13 River")
                    || re.routes.iter().find(|r| r.id == route_id).map(|r| r.name.as_str()) != Some("FG-Pass13 Route")
                    || re.cultures.iter().find(|c| c.id == cid).map(|c| c.name.as_str()) != Some("FG-Pass13 Culture") {
                    return Err("pass13 reload mismatch".into());
                }
                Ok(format!("new river {rid} FG-Pass13 River ({}->{}) , route {route_id} FG-Pass13 Route {}->{}, culture {cid} FG-Pass13 Culture centre {center} painted {painted} cells; counts rivers {} routes {} cultures {}; saved {out} (reload-verified)",
                    aa.name, ab.name, aa.name, ab.name,
                    re.active_rivers().count(), re.active_routes().count(), re.active_cultures().count()))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }
        Some("--make-pass14-test") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let run = || -> Result<String, String> {
                let mut m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let mut w = m.world.clone();
                w.equator = 30.0; w.north_pole = -30.0; w.precipitation = 80.0;
                w.lat_n = 60.0; w.lat_s = 35.0; w.winds = [90.0, 90.0, 270.0, 270.0, 90.0, 270.0];
                let (changed, lo, hi) = m.set_world(w, true, false).ok_or("set_world refused")?;
                m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let re = map::MapData::load(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                if re.world.equator != 30.0 || re.world.precipitation != 80.0
                    || re.world.lat_n != 60.0 || re.world.winds[0] != 90.0
                    || re.active_states().count() != m.active_states().count() {
                    return Err("pass14 reload mismatch".into());
                }
                Ok(format!("climate equator 30 northPole -30 precip 80 lat 60..35 winds E/W, temp recomputed {lo:.1}..{hi:.1}C biome-changed {changed}; counts {} kingdoms {} towns; saved {out} (reload-verified)",
                    re.active_states().count(), re.active_burgs().count()))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }

        Some("--generate-names") => {
            let Some(inp) = args.get(1) else { print_usage(); return ExitCode::FAILURE; };
            let seed: u64 = match args.get(2) {
                None => 15,
                Some(v) => match v.parse() {
                    Ok(n) => n,
                    Err(_) => { eprintln!("error: seed must be a number"); return ExitCode::FAILURE; }
                },
            };
            match map::MapData::load(&PathBuf::from(inp)) {
                Ok(m) => {
                    let proposals = m.propose_names(seed,
                        &["kingdom", "town", "culture", "river"], true);
                    for p in &proposals {
                        println!("{} {} -> {} ({})", p.kind, p.old, p.new, p.flavour);
                    }
                    println!("{} proposals (seed {seed}, placeholders only)", proposals.len());
                    ExitCode::SUCCESS
                }
                Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
            }
        }
        Some("--make-pass16-test") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let run = || -> Result<String, String> {
                let mut m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let proposals = m.propose_names(15,
                    &["kingdom", "town", "culture", "river"], true);
                let applied = m.apply_name_proposals(&proposals);
                if applied != proposals.len() {
                    return Err(format!("name apply {applied}/{}", proposals.len()));
                }
                if !m.set_relief(1.5, 1.2, true) { return Err("relief unchanged".into()); }
                if !m.set_kingdom_label_mode("full") { return Err("label mode unchanged".into()); }
                let derived = render::relief_icons(&m).len();
                m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let re = map::MapData::load(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                if re.relief_stored_count != derived
                    || re.kingdom_label_mode != "full"
                    || (re.relief_density - 1.5).abs() > 0.01
                    || re.active_states().any(|s| s.full_name != format!("Kingdom of {}", s.name)) {
                    return Err("pass16 reload mismatch".into());
                }
                let kingdoms: Vec<String> = re.active_states()
                    .map(|s| s.full_name.clone()).collect();
                Ok(format!("renamed {applied} placeholders (seed 15); kingdoms [{}]; relief regenerated {derived} icons (density x1.5, size x1.2, was {} stored); kingdom labels full; counts {} kingdoms {} towns {} rivers {} routes; saved {out} (reload-verified)",
                    kingdoms.join(", "), m.relief_stored_count,
                    re.active_states().count(), re.active_burgs().count(),
                    re.active_rivers().count(), re.active_routes().count()))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }
        Some("--make-pass15-test") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let run = || -> Result<String, String> {
                let mut m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let proposals = m.propose_names(15,
                    &["kingdom", "town", "culture", "river"], true);
                let applied = m.apply_name_proposals(&proposals);
                if applied == 0 || applied != proposals.len() {
                    return Err(format!("name apply {applied}/{}", proposals.len()));
                }
                let mut ls = m.label_style;
                ls.kingdom.scale = 1.25;
                ls.kingdom.color = [0x5b, 0x2a, 0x86];
                ls.capital.scale = 1.25;
                ls.town.scale = 0.8;
                ls.river.scale = 1.5;
                ls.river.color = [0x1d, 0x4e, 0x9e];
                ls.route.halo = false;
                if !m.set_label_style(ls) { return Err("label style unchanged".into()); }
                m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let re = map::MapData::load(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let placeholders = re.active_states()
                    .filter(|s| map::MapData::is_placeholder_name("kingdom", &s.name)).count()
                    + re.active_burgs()
                    .filter(|b| map::MapData::is_placeholder_name("town", &b.name)).count();
                if placeholders != 0
                    || (re.label_style.kingdom.scale - 1.25).abs() > 0.02
                    || re.label_style.kingdom.color != [0x5b, 0x2a, 0x86]
                    || re.label_style.route.halo
                    || re.active_states().count() != m.active_states().count()
                    || re.active_burgs().count() != m.active_burgs().count() {
                    return Err("pass15 reload mismatch".into());
                }
                let kingdoms: Vec<String> = re.active_states().map(|s| s.name.clone()).collect();
                let capitals: Vec<String> = re.capitals().iter().map(|b| b.name.clone()).collect();
                Ok(format!("renamed {applied} placeholders (seed 15); kingdoms [{}]; capitals [{}]; label style kingdom x1.25 #5b2a86 capital x1.25 town x0.8 river x1.5 #1d4e9e route halo off; counts {} kingdoms {} towns {} rivers {} routes; saved {out} (reload-verified)",
                    kingdoms.join(", "), capitals.join(", "),
                    re.active_states().count(), re.active_burgs().count(),
                    re.active_rivers().count(), re.active_routes().count()))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }
        Some("--transform") => {
            let (Some(inp), Some(out), Some(kind)) = (args.get(1), args.get(2), args.get(3)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let t = match kind.as_str() {
                "flip-h" => map::Transform::FlipH, "flip-v" => map::Transform::FlipV,
                "rot90" => map::Transform::Rotate90, "rot180" => map::Transform::Rotate180,
                "rot270" => map::Transform::Rotate270,
                _ => { eprintln!("error: transform must be flip-h|flip-v|rot90|rot180|rot270"); return ExitCode::FAILURE; }
            };
            let run = || -> Result<String, String> {
                let m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let tm = m.transformed(t).map_err(|e| e.to_string())?;
                tm.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let re = map::MapData::load(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let spikes: Vec<String> = re.spike_report().iter()
                    .map(|(fid, ty, n, seg, exc)| format!("{fid}:{ty} {n}v seg{seg:.0} exc{exc:.0}")).collect();
                Ok(format!("{} {}x{} -> {}x{}, {} cells {} kingdoms {} towns {} rivers {} routes; outlines [{}]; saved {out} (reload-verified)",
                    t.label(), m.width, m.height, re.width, re.height, re.cells.len(),
                    re.active_states().count(), re.active_burgs().count(),
                    re.active_rivers().count(), re.active_routes().count(), spikes.join(", ")))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }

        Some("--crop") | Some("--resample") | Some("--make-pass19-test") => {
            let mode = args[0].clone();
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let num = |i: usize| args.get(i).and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite());
            let run = || -> Result<String, String> {
                let m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let (cm, report) = match mode.as_str() {
                    "--resample" => {
                        let scale = num(3).ok_or("resample needs a numeric scale")?;
                        m.resampled(scale).map_err(|e| e.to_string())?
                    }
                    "--make-pass19-test" => m.cropped(
                        m.width * 0.25, m.height / 24.0,
                        m.width * 0.75, m.height * 0.375, 2.0)
                        .map_err(|e| e.to_string())?,
                    _ => {
                        let (x0, y0, x1, y1) = (num(3), num(4), num(5), num(6));
                        let (Some(x0), Some(y0), Some(x1), Some(y1)) = (x0, y0, x1, y1) else {
                            return Err("crop needs numeric x0 y0 x1 y1".into());
                        };
                        m.cropped(x0, y0, x1, y1, num(7).unwrap_or(1.0))
                            .map_err(|e| e.to_string())?
                    }
                };
                cm.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let re = map::MapData::load(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let spikes: Vec<String> = re.spike_report().iter()
                    .map(|(fid, ty, n, seg, exc)| format!("{fid}:{ty} {n}v seg{seg:.0} exc{exc:.0}")).collect();
                Ok(format!("{} {}x{} -> {}; kingdoms [{}]; capitals [{}]; outlines [{}]; saved {out} (reload-verified)",
                    mode, m.width, m.height, report.summary(),
                    re.active_states().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", "),
                    re.capitals().iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(", "),
                    spikes.join(", ")))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }
        Some("--new-from-heightmap") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the source doodle"); return ExitCode::FAILURE; }
            let name = args.get(3).map(|s| s.as_str()).unwrap_or("New World");
            let aspect = match args.get(4) {
                None => map::ScaffoldAspect::PreserveImage,
                Some(v) => match map::ScaffoldAspect::parse(v) {
                    Some(a) => a,
                    None => { eprintln!("error: aspect must be preserve|portrait|landscape|square (got {v})"); return ExitCode::FAILURE; }
                },
            };
            let run = || -> Result<String, String> {
                let hm = map::HeightmapImage::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let world = map::MapData::from_heightmap_aspect(&hm, name, aspect).map_err(|e| e.to_string())?;
                world.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                Ok(format!("{}; scaffolded '{}': {} pack cells, {} land, saved {out}",
                    hm.summary(), world.name, world.cells.len(), world.land_cells()))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }

        Some("--new-blank") => {
            let Some(out) = args.get(1) else { print_usage(); return ExitCode::FAILURE; };
            let name = args.get(2).map(|s| s.as_str()).unwrap_or("New World");
            let num = |i: usize, d: f64| -> Result<f64, String> {
                match args.get(i) { None => Ok(d),
                    Some(v) => v.parse::<f64>().map_err(|_| format!("not a number: {v}")) }
            };
            let run = || -> Result<String, String> {
                let m = map::MapData::blank_ocean(num(3, 960.0)?, num(4, 1200.0)?, name, num(5, 1.11)?)
                    .map_err(|e| e.to_string())?;
                m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let re = map::MapData::load(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                Ok(format!("blank ocean '{}' {:.0}x{:.0} at {:.2} km/px, {} cells, {} land; saved {out} (reload-verified)",
                    re.name, re.width, re.height, re.distance_scale, re.cells.len(), re.land_cells()))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }
        Some("--make-germany-test") => {
            let Some(out) = args.get(1) else { print_usage(); return ExitCode::FAILURE; };
            if args.get(2).map(|p| same_path(out, p)).unwrap_or(false) {
                eprintln!("error: out.map == out.png would clobber itself"); return ExitCode::FAILURE;
            }
            match make_germany(out, args.get(2).map(|s| s.as_str())) {
                Ok(m) => { println!("{m}"); ExitCode::SUCCESS }
                Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
            }
        }
        Some("--heightmap") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else { print_usage(); return ExitCode::FAILURE; };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the source doodle"); return ExitCode::FAILURE; }
            match map::HeightmapImage::load(&PathBuf::from(inp))
                .and_then(|hm| { let s = hm.summary(); hm.save_quantized_png(&PathBuf::from(out)).map(|_| s) }) {
                Ok(s) => { println!("{s}\nwrote {out} (15 greys, Azgaar Image Converter ready)"); ExitCode::SUCCESS }
                Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
            }
        }
        Some("--apply-heightmap") => {
            let (Some(inp), Some(png), Some(out)) = (args.get(1), args.get(2), args.get(3)) else { print_usage(); return ExitCode::FAILURE; };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let strength: f64 = match args.get(4) {
                None => 1.0,
                Some(v) => match v.parse::<f64>() {
                    Ok(x) if (0.0..=1.0).contains(&x) => x,
                    _ => { eprintln!("error: strength must be a number 0..1 (got {v})"); return ExitCode::FAILURE; }
                },
            };
            let run = || -> Result<String, String> {
                let mut m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let hm = map::HeightmapImage::load(&PathBuf::from(png)).map_err(|e| e.to_string())?;
                let (changed, clamped) = m.apply_heightmap(&hm, strength);
                m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                Ok(format!("{}; applied to {} grid points ({clamped} coastline crossings clamped), saved {out}", hm.summary(), changed))
            };
            match run() { Ok(m) => { println!("{m}"); ExitCode::SUCCESS } Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE } }
        }
        Some("--help" | "-h") => {
            print_usage();
            ExitCode::SUCCESS
        }
        Some("--render3d") => {
            let (Some(path), Some(out), Some(mode_s)) = (args.get(1), args.get(2), args.get(3)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(path, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let climate = mode_s == "climate";
            let Some(mode) = view3d::Mode3d::from_str(
                if climate { "globe" } else { mode_s }) else {
                eprintln!("error: mode must be atlas|true|globe|climate");
                return ExitCode::FAILURE;
            };
            match map::MapData::load(&PathBuf::from(path)) {
                Ok(m) => {
                    let mut layers = render::Layers::default();
                    layers.label_style = m.label_style;
                    layers.palette = args.get(4).and_then(|v| v.parse().ok()).unwrap_or(m.palette);
                    layers.relief_density = m.relief_density;
                    layers.relief_size = m.relief_size;
                    let zoom = args.get(5).and_then(|v| v.parse().ok()).unwrap_or(1.0);
                    let view = view3d::View3d { mode, zoom, climate_zones: climate, ..Default::default() };
                    let img = view3d::render_scene_png(&m, layers, &view, 1200, 900);
                    match img.save(out) {
                        Ok(()) => { println!("wrote {out} ({})", mode.label()); ExitCode::SUCCESS }
                        Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
                    }
                }
                Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
            }
        }
        Some("--compare") => {
            let (Some(path), Some(out), Some(slug)) = (args.get(1), args.get(2), args.get(3)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(path, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            match map::MapData::load(&PathBuf::from(path)) {
                Ok(m) => match render::render_compare(&m, slug, 0.5,
                    args.get(4).map(|v| v == "are-over").unwrap_or(false)) {
                    Some(img) => match img.save(out) {
                        Ok(()) => { println!("wrote {out} (compare {slug}, true scale, 50%)"); ExitCode::SUCCESS }
                        Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
                    },
                    None => { eprintln!("error: unknown region {slug}"); ExitCode::FAILURE }
                },
                Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
            }
        }
        Some("--icons") => {
            let (Some(path), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(path, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            match map::MapData::load(&PathBuf::from(path)) {
                Ok(m) => {
                    let img = icons::contact_sheet(&m.name,
                        m.width * m.distance_scale, m.height * m.distance_scale);
                    // Category sheets beside the main sheet.
                    for cat in icons::IconKind::CATEGORIES {
                        let sheet = icons::contact_sheet_category(&m.name,
                            m.width * m.distance_scale,
                            m.height * m.distance_scale, cat);
                        let p = std::path::Path::new(out);
                        let stem = p.file_stem().unwrap_or_default().to_string_lossy();
                        let cat_path = p.with_file_name(format!(
                            "{stem}-{}.png", cat.to_lowercase()));
                        if let Err(e) = sheet.save(&cat_path) { eprintln!("warning: category sheet {}: {e}", cat_path.display()); }
                    }
                    match img.save(out) {
                        Ok(()) => { println!("wrote {out} + 10 category sheets ({} icons)", icons::IconKind::ALL.len()); ExitCode::SUCCESS }
                        Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
                    }
                }
                Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
            }
        }
        Some("--palette-sheet") => {
            let (Some(path), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(path, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            match map::MapData::load(&PathBuf::from(path)) {
                Ok(m) => {
                    let (tw, th) = (420u32, 640u32);
                    let mut sheet = image::RgbImage::from_pixel(
                        tw * 3, th * 2, image::Rgb([16, 20, 26]));
                    for (i, pal) in render::PALETTES.iter().enumerate() {
                        let mut layers = render::Layers::default();
                        layers.label_style = m.label_style;
                        layers.palette = i;
                        layers.relief = false;
                        let img = render::render_image(&m, layers, 0.38, true); // scale bar inside tile
                        let (ox, oy) = ((i as u32 % 3) * tw, (i as u32 / 3) * th);
                        for y in 0..img.height().min(th - 40) {
                            for x in 0..img.width().min(tw) {
                                sheet.put_pixel(ox + x, oy + 40 + y, *img.get_pixel(x, y));
                            }
                        }
                        let _ = pal;
                    }
                    // Palette names row captions via 3D caption helper on strips:
                    for (i, pal) in render::PALETTES.iter().enumerate() {
                        let (ox, oy) = ((i as u32 % 3) * tw, (i as u32 / 3) * th);
                        let mut strip = image::RgbImage::from_pixel(tw, 80, image::Rgb([16, 20, 26]));
                        labels::draw_caption(&mut strip, pal.name, &format!("{} {:.0}×{:.0} km", m.name, m.width * m.distance_scale, m.height * m.distance_scale));
                        for y in 0..40u32 {
                            for x in 0..tw {
                                sheet.put_pixel(ox + x, oy + y, *strip.get_pixel(x, y));
                            }
                        }
                        // Swatch strip: land high->low then water shallow->deep.
                        let stops: Vec<[u8; 3]> = pal.land_high_low.iter().chain(pal.water_shallow_deep.iter()).copied().collect();
                        let sw = tw / stops.len() as u32;
                        for (j, c) in stops.iter().enumerate() {
                            for y in 0..14u32 {
                                for x in 0..sw {
                                    let px = ox + j as u32 * sw + x;
                                    if px < sheet.width() {
                                        sheet.put_pixel(px, oy + th - 14 + y, image::Rgb(*c));
                                    }
                                }
                            }
                        }
                    }
                    match sheet.save(out) {
                        Ok(()) => { println!("wrote {out} ({} palettes)", render::PALETTES.len()); ExitCode::SUCCESS }
                        Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
                    }
                }
                Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
            }
        }
        Some("--make-pass17-test") | Some("--make-pass18-test") => {
            let (Some(inp), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage(); return ExitCode::FAILURE;
            };
            if same_path(inp, out) { eprintln!("error: in == out would destroy the original"); return ExitCode::FAILURE; }
            let run = || -> Result<String, String> {
                let mut m = map::MapData::load(&PathBuf::from(inp)).map_err(|e| e.to_string())?;
                let idx = render::PALETTES.iter().position(|p| p.name == "Wellington").unwrap();
                if !m.set_palette(idx) { return Err("palette already Wellington".into()); }
                m.save(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                let re = map::MapData::load(&PathBuf::from(out)).map_err(|e| e.to_string())?;
                if re.palette != idx { return Err("palette did not round-trip".into()); }
                Ok(format!("palette Wellington scheme saved; counts {} kingdoms {} towns; saved {out} (reload-verified)",
                    re.active_states().count(), re.active_burgs().count()))
            };
            match run() {
                Ok(msg) => { println!("{msg}"); ExitCode::SUCCESS }
                Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
            }
        }

        _ => {
            let initial = args.first().map(PathBuf::from);
            let icon = image::load_from_memory(include_bytes!("../assets/icon/icon-256.png"))
                .map(|img| {
                    let rgba = img.to_rgba8();
                    let (width, height) = rgba.dimensions();
                    std::sync::Arc::new(egui::IconData {
                        rgba: rgba.into_raw(), width, height,
                    })
                })
                .ok();
            let mut viewport = egui::ViewportBuilder::default()
                .with_inner_size(window_size())
                .with_min_inner_size([760.0, 540.0])
                .with_title("FantasyGenerator");
            if let Some(icon) = icon {
                viewport = viewport.with_icon(icon);
            }
            let options = eframe::NativeOptions {
                viewport,
                ..Default::default()
            };
            match eframe::run_native(
                "FantasyGenerator",
                options,
                Box::new(move |_cc| Ok(Box::new(app::App::new(initial)))),
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
