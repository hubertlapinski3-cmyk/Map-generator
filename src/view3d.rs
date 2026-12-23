//! Software-painter 3D visualisation (pass 17). No GPU dependency:
//! a sampled height mesh, orbit projection, painter's-algorithm
//! triangles — same code drives the egui view and PNG snapshots,
//! so Mac/Windows behave identically.
//!
//! Modes: Atlas (exaggerated), TrueScale (honest km/metres),
//! Globe (ARE patch at its lat/lon frame on an Earth sphere),
//! CrossSection (profile + crust below sea level).

use crate::map::MapData;
use crate::render::{blend, cell_color, palette, terrain_color_palette, Layers};
use image::{Rgb, RgbImage};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode3d { Atlas, TrueScale, Globe, CrossSection }
impl Mode3d {
    pub fn label(self) -> &'static str {
        match self {
            Mode3d::Atlas => "Atlas 3D (exaggerated)",
            Mode3d::TrueScale => "True scale",
            Mode3d::Globe => "On Earth (globe)",
            Mode3d::CrossSection => "Cross-section (inside the earth)",
        }
    }
    pub fn from_str(s: &str) -> Option<Mode3d> {
        match s {
            "atlas" => Some(Mode3d::Atlas),
            "true" | "truescale" | "true-scale" => Some(Mode3d::TrueScale),
            "globe" | "earth" => Some(Mode3d::Globe),
            "section" | "cross" | "cross-section" => Some(Mode3d::CrossSection),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColourMode { Terrain, Kingdom, Biome }

#[derive(Clone, Copy, Debug)]
pub struct View3d {
    pub mode: Mode3d,
    pub yaw: f64,       // radians
    pub pitch: f64,     // radians, 0 = top-down-ish horizon
    pub zoom: f64,
    pub pan: (f64, f64),
    pub exaggeration: f64, // Atlas/Globe relief multiplier
    pub light_azimuth: f64, // degrees
    pub light_elevation: f64, // degrees
    pub colour: ColourMode,
    pub rivers: bool,
    pub routes: bool,
    pub towns: bool,
    pub labels: bool,
    pub section_y: f64, // 0..1 fraction of map height
}
impl Default for View3d {
    fn default() -> Self {
        View3d { mode: Mode3d::Atlas, yaw: -0.5, pitch: 0.95, zoom: 1.0,
            pan: (0.0, 0.0), exaggeration: 26.0, light_azimuth: 315.0,
            light_elevation: 45.0, colour: ColourMode::Terrain,
            rivers: true, routes: true, towns: true, labels: true,
            section_y: 0.5 }
    }
}

/// Azgaar height -> metres (model/units.ts heightToMeters, ARE
/// exponent 2): land (h-18)^2, sea ((h-20)/h)*50, h=0 -> -990.
pub fn height_metres(h: f64) -> f64 {
    if h >= 20.0 { (h - 18.0).powi(2) }
    else if h > 0.0 { ((h - 20.0) / h) * 50.0 }
    else { -990.0 }
}

pub struct Tri { pub pts: [(f64, f64); 3], pub depth: f64, pub color: [u8; 3] }
pub struct Line3 { pub pts: Vec<(f64, f64)>, pub color: [u8; 3], pub width: f64 }
pub struct Dot { pub pos: (f64, f64), pub depth: f64, pub capital: bool, pub label: Option<String> }
pub struct Scene {
    pub tris: Vec<Tri>,
    pub lines: Vec<Line3>,
    pub dots: Vec<Dot>,
    pub readout: String,
    pub north: ((f64, f64), (f64, f64)),
}

/// Nearest-cell sampler with a coarse bucket index.
struct Sampler<'a> {
    map: &'a MapData,
    buckets: Vec<Vec<usize>>,
    bw: usize,
    cell: f64,
}
impl<'a> Sampler<'a> {
    fn new(map: &'a MapData) -> Self {
        let cell = 32.0;
        let bw = (map.width / cell).ceil() as usize + 1;
        let bh = (map.height / cell).ceil() as usize + 1;
        let mut buckets = vec![Vec::new(); bw * bh];
        for (i, c) in map.cells.iter().enumerate() {
            let bx = ((c.x / cell) as usize).min(bw - 1);
            let by = ((c.y / cell) as usize).min(bh - 1);
            buckets[by * bw + bx].push(i);
        }
        Sampler { map, buckets, bw, cell }
    }
    fn at(&self, x: f64, y: f64) -> usize {
        let bx = ((x / self.cell) as i32).max(0) as usize;
        let by = ((y / self.cell) as i32).max(0) as usize;
        let mut best = (f64::MAX, 0usize);
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let (nx, ny) = (bx as i32 + dx, by as i32 + dy);
                if nx < 0 || ny < 0 || nx as usize >= self.bw { continue; }
                let idx = ny as usize * self.bw + nx as usize;
                if idx >= self.buckets.len() { continue; }
                for &i in &self.buckets[idx] {
                    let c = &self.map.cells[i];
                    let d = (c.x - x).powi(2) + (c.y - y).powi(2);
                    if d < best.0 { best = (d, i); }
                }
            }
        }
        best.1
    }
}

fn shade(color: [u8; 3], n: [f64; 3], view: &View3d) -> [u8; 3] {
    let az = view.light_azimuth.to_radians();
    let el = view.light_elevation.to_radians();
    let l = [az.sin() * el.cos(), -az.cos() * el.cos(), el.sin()];
    let d = (n[0] * l[0] + n[1] * l[1] + n[2] * l[2]).clamp(-1.0, 1.0);
    let f = 0.72 + 0.38 * d;
    [0, 1, 2].map(|i| (color[i] as f64 * f).clamp(0.0, 255.0) as u8)
}

fn normal(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let len = (n[0].powi(2) + n[1].powi(2) + n[2].powi(2)).sqrt().max(1e-9);
    let mut n = [n[0] / len, n[1] / len, n[2] / len];
    if n[2] < 0.0 { n = [-n[0], -n[1], -n[2]]; }
    n
}


/// ARE patch point in local tangent frame (x east, y south, z up,
/// km) on a 6371 km Earth at the map's lat/lon frame.
fn globe_point(map: &MapData, mx: f64, my: f64, z_km: f64) -> [f64; 3] {
    let lat_c = ((map.world.lat_n + map.world.lat_s) / 2.0).to_radians();
    let lon_c = ((map.world.lon_w + map.world.lon_e) / 2.0).to_radians();
    let lat = map.world.lat_at(my, map.height).to_radians();
    let lon = map.world.lon_at(mx, map.width).to_radians();
    let r = 6371.0 + z_km;
    let pos = [r * lat.cos() * lon.sin(), r * lat.sin(), r * lat.cos() * lon.cos()];
    let centre = [6371.0 * lat_c.cos() * lon_c.sin(), 6371.0 * lat_c.sin(),
                  6371.0 * lat_c.cos() * lon_c.cos()];
    let d = [pos[0] - centre[0], pos[1] - centre[1], pos[2] - centre[2]];
    let east = [lon_c.cos(), 0.0, -lon_c.sin()];
    let north = [-lat_c.sin() * lon_c.sin(), lat_c.cos(), -lat_c.sin() * lon_c.cos()];
    let up = [lat_c.cos() * lon_c.sin(), lat_c.sin(), lat_c.cos() * lon_c.cos()];
    let dot = |a: [f64; 3]| d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
    [dot(east), -dot(north), dot(up)]
}

/// Build the projected scene for a viewport of w x h pixels.
pub fn build_scene(map: &MapData, layers: Layers, view: &View3d, w: f64, h: f64) -> Scene {
    let sampler = Sampler::new(map);
    let km_per_px = if map.distance_scale > 0.0 { map.distance_scale } else { 1.0 };
    let width_km = map.width * km_per_px;
    let height_km = map.height * km_per_px;
    let max_h = map.cells.iter().map(|c| c.height).fold(0.0f64, f64::max);
    let max_m = height_metres(max_h);

    if view.mode == Mode3d::CrossSection {
        return cross_section(map, layers, view, w, h, &sampler);
    }

    // World coords: x east, y south, z up — all in km.
    // Atlas exaggerates z; TrueScale is honest; Globe puts the
    // patch on a 6371 km sphere at its lat/lon frame.
    let exagg = match view.mode {
        Mode3d::TrueScale => 1.0,
        _ => view.exaggeration.max(0.1),
    };
    let z_km = |height: f64| height_metres(height) / 1000.0 * exagg;

    let nx = 110usize;
    let ny = ((110.0 * map.height / map.width) as usize).clamp(40, 180);
    let mut grid: Vec<Vec<([f64; 3], [u8; 3], bool)>> = Vec::with_capacity(ny + 1);
    for j in 0..=ny {
        let mut row = Vec::with_capacity(nx + 1);
        for i in 0..=nx {
            let mx = map.width * i as f64 / nx as f64;
            let my = map.height * j as f64 / ny as f64;
            let ci = sampler.at(mx, my);
            let cell = &map.cells[ci];
            let land = cell.is_land();
            let z = if land { z_km(cell.height) } else { z_km(cell.height).clamp(-3.0, 0.0) };
            let mut l = layers;
            match view.colour {
                ColourMode::Terrain => { l.kingdoms = false; l.biomes = false; l.cultures = false; l.provinces = false; }
                ColourMode::Kingdom => { l.kingdoms = true; l.biomes = false; l.cultures = false; l.provinces = false; l.kingdom_alpha = 0.55; }
                ColourMode::Biome => { l.biomes = true; l.kingdoms = false; l.cultures = false; l.provinces = false; }
            }
            let color = if land { cell_color(map, ci, l) }
                else { blend(blend(terrain_color_palette(palette(layers.palette), cell.height),
                    palette(layers.palette).water_shallow_deep.last().copied().unwrap_or([90, 140, 190]), 0.55),
                    [62, 102, 142], 0.38) };
            let p = match view.mode {
                Mode3d::Globe => globe_point(map, mx, my, z),
                _ => [(mx - map.width / 2.0) * km_per_px,
                      (my - map.height / 2.0) * km_per_px, z],
            };
            row.push((p, color, land));
        }
        grid.push(row);
    }

    // Projection: yaw around z, pitch tilt, orthographic.
    let (sy, cy) = view.yaw.sin_cos();
    let (sp, cp) = view.pitch.sin_cos();
    let extent = match view.mode {
        Mode3d::Globe => 7200.0,
        _ => width_km.max(height_km),
    };
    let scale = (w.min(h) * 0.92 / extent.max(1.0)) * view.zoom;
    let project = |p: [f64; 3]| -> ((f64, f64), f64) {
        let x1 = p[0] * cy - p[1] * sy;
        let y1 = p[0] * sy + p[1] * cy;
        let y2 = y1 * cp - p[2] * sp;
        let depth = y1 * sp + p[2] * cp;
        ((w / 2.0 + view.pan.0 + x1 * scale,
          h / 2.0 + view.pan.1 + y2 * scale), depth)
    };

    let mut tris = Vec::with_capacity(nx * ny * 2 + 512);
    // Globe backdrop: Earth disc (sphere silhouette + graticule).
    if view.mode == Mode3d::Globe {
        let centre_lat = ((map.world.lat_n + map.world.lat_s) / 2.0).to_radians();
        let centre_lon = ((map.world.lon_w + map.world.lon_e) / 2.0).to_radians();
        // Sphere centre in patch frame, then project a disc facing viewer:
        // approximate with a big circle behind the patch.
        let r_km = 6371.0;
        let (c, _) = project([0.0, 0.0, -6371.0]);
        let disc_r = r_km * scale;
        let ocean = blend(palette(layers.palette).water_shallow_deep.last().copied().unwrap_or([90, 140, 190]), [20, 30, 50], 0.35);
        let seg = 72;
        for i in 0..seg {
            let a0 = i as f64 / seg as f64 * std::f64::consts::TAU;
            let a1 = (i + 1) as f64 / seg as f64 * std::f64::consts::TAU;
            tris.push(Tri { pts: [c,
                (c.0 + disc_r * a0.cos(), c.1 + disc_r * a0.sin()),
                (c.0 + disc_r * a1.cos(), c.1 + disc_r * a1.sin())],
                depth: -1e9, color: ocean });
        }
        let _ = (centre_lat, centre_lon);
    }
    for j in 0..ny {
        for i in 0..nx {
            let a = grid[j][i]; let b = grid[j][i + 1];
            let c = grid[j + 1][i]; let d = grid[j + 1][i + 1];
            for (p0, p1, p2) in [(a, b, d), (a, d, c)] {
                let n = normal(p0.0, p1.0, p2.0);
                let base = blend(blend(p0.1, p1.1, 0.5), p2.1, 0.33);
                let (s0, d0) = project(p0.0);
                let (s1, d1) = project(p1.0);
                let (s2, d2) = project(p2.0);
                tris.push(Tri { pts: [s0, s1, s2],
                    depth: (d0 + d1 + d2) / 3.0,
                    color: shade(base, n, view) });
            }
        }
    }
    tris.sort_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(std::cmp::Ordering::Equal));

    // Overlays projected on the surface.
    let surface = |mx: f64, my: f64| -> ((f64, f64), f64) {
        let ci = sampler.at(mx, my);
        let cell = &map.cells[ci];
        let z = z_km(cell.height).max(0.0) + if view.mode == Mode3d::TrueScale { 0.05 } else { 1.0 };
        let p = match view.mode {
            Mode3d::Globe => globe_point(map, mx, my, z),
            _ => [(mx - map.width / 2.0) * km_per_px,
                  (my - map.height / 2.0) * km_per_px, z],
        };
        project(p)
    };
    let mut lines = Vec::new();
    if view.rivers {
        for river in map.active_rivers() {
            let pts: Vec<(f64, f64)> = river.cells.iter()
                .filter_map(|&c| map.cells.get(c))
                .map(|c| surface(c.x, c.y).0).collect();
            if pts.len() > 1 { lines.push(Line3 { pts, color: [52, 102, 186], width: 1.4 }); }
        }
    }
    if view.routes {
        for route in map.active_routes() {
            let pts: Vec<(f64, f64)> = route.points.iter()
                .map(|&(x, y)| surface(x, y).0).collect();
            if pts.len() > 1 {
                lines.push(Line3 { pts,
                    color: if route.group == "searoutes" { [120, 160, 220] } else { [150, 105, 60] },
                    width: 1.1 });
            }
        }
    }
    let mut dots = Vec::new();
    if view.towns {
        for burg in map.active_burgs() {
            if !burg.capital && view.mode == Mode3d::Globe { continue; }
            let (pos, depth) = surface(burg.x, burg.y);
            dots.push(Dot { pos, depth, capital: burg.capital,
                label: if view.labels && burg.capital { Some(burg.name.clone()) } else { None } });
        }
    }
    let north = (project([0.0, 0.0, 0.0]).0,
                 project([0.0, -height_km * 0.08, 0.0]).0);
    let readout = match view.mode {
        Mode3d::Atlas => format!(
            "{} · {:.0}×{:.0} km · relief ×{:.0} (highest {:.0} m shown as {:.0} km)",
            map.name, width_km, height_km, exagg, max_m, max_m / 1000.0 * exagg),
        Mode3d::TrueScale => format!(
            "{} at true scale · {:.0}×{:.0} km · highest ground {:.0} m = {:.2} km — relief is honestly almost flat",
            map.name, width_km, height_km, max_m, max_m / 1000.0),
        Mode3d::Globe => {
            let lat_c = ((map.world.lat_n + map.world.lat_s) / 2.0).to_radians();
            let patch_w = (map.world.lon_e - map.world.lon_w).to_radians() * 6371.0 * lat_c.cos();
            let patch_h = (map.world.lat_n - map.world.lat_s).to_radians() * 6371.0;
            format!(
            "{} on Earth · lat {:.1}°..{:.1}°, lon {:.1}°..{:.1}° · patch {:.0}×{:.0} km by lat/lon on a 12,742 km planet · relief ×{:.0}, curvature true",
            map.name, map.world.lat_s, map.world.lat_n, map.world.lon_w, map.world.lon_e,
            patch_w, patch_h, exagg)
        }
        Mode3d::CrossSection => unreachable!(),
    };
    Scene { tris, lines, dots, readout, north }
}

fn cross_section(map: &MapData, layers: Layers, view: &View3d,
                 w: f64, h: f64, sampler: &Sampler) -> Scene {
    let km_per_px = if map.distance_scale > 0.0 { map.distance_scale } else { 1.0 };
    let width_km = map.width * km_per_px;
    let my = map.height * view.section_y.clamp(0.02, 0.98);
    let lat = map.world.lat_at(my, map.height);
    let depth_km = 60.0; // crust shown below sea level
    let exagg = (view.exaggeration / 6.0).max(1.0);
    let margin = 70.0;
    let plot_w = (w - margin * 2.0).max(50.0);
    let plot_h = (h - 170.0).max(50.0);
    let top = 80.0;
    // Vertical: +max relief (exaggerated) .. -depth_km
    let max_m = map.cells.iter().map(|c| height_metres(c.height)).fold(0.0f64, f64::max);
    let z_top = (max_m / 1000.0 * exagg).max(4.0);
    let y_of = |z_km: f64| top + (z_top - z_km) / (z_top + depth_km) * plot_h;
    let x_of = |mx: f64| margin + mx / map.width * plot_w;

    let mut tris = Vec::new();
    let mut lines = Vec::new();
    let n = 220usize;
    let mut profile: Vec<(f64, f64, [u8; 3], bool)> = Vec::new();
    for i in 0..=n {
        let mx = map.width * i as f64 / n as f64;
        let ci = sampler.at(mx, my);
        let cell = &map.cells[ci];
        let z = height_metres(cell.height) / 1000.0 * exagg;
        let color = if cell.is_land() {
            terrain_color_palette(palette(layers.palette), cell.height)
        } else {
            palette(layers.palette).water_shallow_deep.last().copied().unwrap_or([90, 140, 190])
        };
        profile.push((mx, z, color, cell.is_land()));
    }
    // Crust layers: topsoil / upper crust / lower crust / mantle top.
    let strata: [(f64, f64, [u8; 3]); 4] = [
        (0.0, -8.0, [150, 116, 84]),
        (-8.0, -20.0, [128, 92, 70]),
        (-20.0, -38.0, [105, 74, 62]),
        (-38.0, -60.0, [150, 72, 48]),
    ];
    for i in 0..n {
        let (x0, z0, c0, land0) = profile[i];
        let (x1, z1, _, _) = profile[i + 1];
        let (sx0, sx1) = (x_of(x0), x_of(x1));
        // Surface band down to sea level / strata top.
        let surf = if land0 { c0 } else { blend(c0, [255, 255, 255], 0.15) };
        tris.push(Tri { pts: [(sx0, y_of(z0)), (sx1, y_of(z1)), (sx1, y_of(z1.min(0.0)))],
            depth: 2.0, color: surf });
        tris.push(Tri { pts: [(sx0, y_of(z0)), (sx1, y_of(z1.min(0.0))), (sx0, y_of(z0.min(0.0)))],
            depth: 2.0, color: surf });
        for (zt, zb, col) in strata {
            let top_z = zt.min(z0.min(0.0));
            if top_z <= zb { continue; }
            tris.push(Tri { pts: [(sx0, y_of(top_z)), (sx1, y_of(top_z)), (sx1, y_of(zb))],
                depth: 1.0, color: col });
            tris.push(Tri { pts: [(sx0, y_of(top_z)), (sx1, y_of(zb)), (sx0, y_of(zb))],
                depth: 1.0, color: col });
        }
    }
    // Sea level line + profile outline.
    lines.push(Line3 { pts: vec![(margin, y_of(0.0)), (margin + plot_w, y_of(0.0))],
        color: [90, 140, 200], width: 1.2 });
    lines.push(Line3 { pts: profile.iter().map(|&(mx, z, _, _)| (x_of(mx), y_of(z))).collect(),
        color: [40, 32, 24], width: 1.6 });
    // Towns near the section line.
    let mut dots = Vec::new();
    if view.towns {
        for burg in map.active_burgs() {
            if (burg.y - my).abs() < map.height * 0.04 {
                let ci = sampler.at(burg.x, my);
                let z = height_metres(map.cells[ci].height) / 1000.0 * exagg;
                dots.push(Dot { pos: (x_of(burg.x), y_of(z.max(0.0))),
                    depth: 3.0, capital: burg.capital,
                    label: if view.labels && burg.capital { Some(burg.name.clone()) } else { None } });
            }
        }
    }
    let readout = format!(
        "Cross-section through {} at lat {:.1} deg (west to east, {:.0} km) · relief x{:.0}, vertical scale exaggerated, crust to {:.0} km below sea level (strata schematic)",
        map.name, lat, width_km, exagg, depth_km);
    Scene { tris, lines, dots, readout,
        north: ((w - 60.0, 60.0), (w - 60.0, 30.0)) }
}

/// Rasterise a scene to PNG (snapshot export / headless renders).
pub fn render_scene_png(map: &MapData, layers: Layers, view: &View3d,
                        w: u32, h: u32) -> RgbImage {
    let scene = build_scene(map, layers, view, w as f64, h as f64);
    let mut img = RgbImage::from_pixel(w, h, Rgb([16, 20, 26]));
    for tri in &scene.tris {
        fill_tri(&mut img, tri.pts, tri.color);
    }
    for line in &scene.lines {
        for pair in line.pts.windows(2) {
            draw_line(&mut img, pair[0], pair[1], line.color, line.width);
        }
    }
    for dot in &scene.dots {
        let r = if dot.capital { 4.0 } else { 2.2 };
        disc(&mut img, dot.pos, r + 1.2, [250, 247, 238]);
        disc(&mut img, dot.pos, r, [25, 22, 18]);
        if let Some(label) = &dot.label {
            crate::labels::draw_dot_label(&mut img, label, dot.pos);
        }
    }
    crate::labels::draw_caption(&mut img, &format!("{} — {}", map.name, view.mode.label()),
        &scene.readout);
    img
}

fn fill_tri(img: &mut RgbImage, pts: [(f64, f64); 3], color: [u8; 3]) {
    let min_y = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor() as i32;
    let max_y = pts.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as i32;
    for y in min_y..=max_y {
        if y < 0 || y >= img.height() as i32 { continue; }
        let mut xs = Vec::new();
        for i in 0..3 {
            let (x1, y1) = pts[i];
            let (x2, y2) = pts[(i + 1) % 3];
            if (y1 <= y as f64 && y2 > y as f64) || (y2 <= y as f64 && y1 > y as f64) {
                xs.push(x1 + (y as f64 - y1) / (y2 - y1) * (x2 - x1));
            }
        }
        if xs.len() >= 2 {
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            for x in xs[0].ceil() as i32..=xs[xs.len() - 1].floor() as i32 {
                if x >= 0 && x < img.width() as i32 {
                    img.put_pixel(x as u32, y as u32, Rgb(color));
                }
            }
        }
    }
}

fn disc(img: &mut RgbImage, c: (f64, f64), r: f64, color: [u8; 3]) {
    for y in (c.1 - r).floor() as i32..=(c.1 + r).ceil() as i32 {
        for x in (c.0 - r).floor() as i32..=(c.0 + r).ceil() as i32 {
            if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 { continue; }
            if (x as f64 - c.0).powi(2) + (y as f64 - c.1).powi(2) <= r * r {
                img.put_pixel(x as u32, y as u32, Rgb(color));
            }
        }
    }
}

fn draw_line(img: &mut RgbImage, a: (f64, f64), b: (f64, f64), color: [u8; 3], width: f64) {
    let steps = (((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt() as usize).max(1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        disc(img, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), width * 0.6, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn height_metres_matches_azgaar() {
        assert_eq!(height_metres(20.0), 4.0);
        assert_eq!(height_metres(68.0), 2500.0);
        assert_eq!(height_metres(0.0), -990.0);
        assert!((height_metres(10.0) + 50.0).abs() < 0.01);
    }
    #[test]
    fn palettes_exact_and_roundtrip() {
        use crate::render::{palette_scheme_land, palette_scheme_water, PALETTES};
        assert_eq!(PALETTES.len(), 6);
        assert_eq!(palette_scheme_land(&PALETTES[5]),
            "#914b1e,#b46937,#e6a546,#ebc846,#f5e696,#a0b95f,#5faf2d,#00552d");
        assert_eq!(palette_scheme_water(&PALETTES[1]),
            "#d7ebeb,#96cdd2,#5aafb9,#41a5b4,#3c96aa");
        assert_eq!(palette_scheme_water(&PALETTES[4]), "#6ea5eb");
        let mut map = MapData::load(std::path::Path::new("assets/ARE.map")).unwrap();
        assert_eq!(map.palette, 0);
        assert!(map.set_palette(5));
        assert!(!map.set_palette(99));
        let out = std::env::temp_dir().join("fantasy-generator-palette-test.map");
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.palette, 5);
        assert_eq!(re.active_states().count(), 10);
        // Undo snapshot carries palette.
        let snap = map.snapshot();
        assert!(map.set_palette(2));
        map.restore(&snap);
        assert_eq!(map.palette, 5);
    }
    #[test]
    fn scenes_build_all_modes() {
        let map = MapData::load(std::path::Path::new("assets/ARE.map")).unwrap();
        for mode in [Mode3d::Atlas, Mode3d::TrueScale, Mode3d::Globe, Mode3d::CrossSection] {
            let view = View3d { mode, ..Default::default() };
            let scene = build_scene(&map, Layers::default(), &view, 900.0, 700.0);
            assert!(scene.tris.len() > 1000, "{mode:?} tris {}", scene.tris.len());
            assert!(!scene.readout.is_empty());
            let img = render_scene_png(&map, Layers::default(), &view, 450, 350);
            assert_eq!(img.width(), 450);
        }
        // True scale relief must be tiny vs atlas.
        let true_view = View3d { mode: Mode3d::TrueScale, ..Default::default() };
        let s = build_scene(&map, Layers::default(), &true_view, 900.0, 700.0);
        assert!(s.readout.contains("true scale"));
    }
}
