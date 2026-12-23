//! Software-painter 3D visualisation (pass 17). No GPU dependency:
//! a sampled height mesh, orbit projection, painter's-algorithm
//! triangles — same code drives the egui view and PNG snapshots,
//! so Mac/Windows behave identically.
//!
//! Modes: Atlas (exaggerated), TrueScale (honest km/metres),
//! Globe (ARE patch at its lat/lon frame on an Earth sphere),
//! CrossSection (profile + crust below sea level).

use crate::map::MapData;
use crate::render::{blend, cell_color, format_distance, nice_distance, palette, terrain_color_palette, Layers};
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
    pub climate_zones: bool, // globe coloured by latitude biome belt
}
impl Default for View3d {
    fn default() -> Self {
        View3d { mode: Mode3d::Atlas, yaw: -0.5, pitch: 0.95, zoom: 1.0,
            pan: (0.0, 0.0), exaggeration: 26.0, light_azimuth: 315.0,
            light_elevation: 45.0, colour: ColourMode::Terrain, climate_zones: false,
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
/// One visible overlay segment (lines are split per segment so
/// far-side globe segments can be culled and depth-sorted).
pub struct Line3 { pub pts: Vec<(f64, f64)>, pub depth: f64, pub color: [u8; 3], pub width: f64 }
pub struct Dot { pub pos: (f64, f64), pub depth: f64, pub capital: bool, pub label: Option<String> }
/// Placed decorative icon projected into 3D (pass 28).
pub struct Decor3 { pub pos: (f64, f64), pub depth: f64,
    pub kind: crate::icons::IconKind, pub size_px: f64, pub seed: u64 }
pub struct Scene {
    pub tris: Vec<Tri>,
    pub lines: Vec<Line3>,
    pub dots: Vec<Dot>,
    pub decor: Vec<Decor3>,
    pub readout: String,
    pub north: ((f64, f64), (f64, f64)),
    /// Graticule / comparison labels (globe), screen space.
    pub labels: Vec<((f64, f64), String)>,
    /// Scale bar: (distance km, pixel length, label). Horizontal
    /// scale is exact in every mode (orthographic; tilt only
    /// foreshortens depth, never x).
    pub scale_bar: (f64, f64, String),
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
    /// Inverse-distance weighted sample of the 4 nearest cells:
    /// height + colour blend smoothly across cell borders, so
    /// coasts slope instead of stepping cell to cell (pass 18).
    fn smooth(&self, x: f64, y: f64) -> (f64, [(usize, f64); 4], usize) {
        let bx = ((x / self.cell) as i32).max(0) as usize;
        let by = ((y / self.cell) as i32).max(0) as usize;
        let mut near: [(f64, usize); 4] = [(f64::MAX, 0); 4];
        let mut near_n = 0usize;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let (nx, ny) = (bx as i32 + dx, by as i32 + dy);
                if nx < 0 || ny < 0 || nx as usize >= self.bw { continue; }
                let idx = ny as usize * self.bw + nx as usize;
                if idx >= self.buckets.len() { continue; }
                for &i in &self.buckets[idx] {
                    let c = &self.map.cells[i];
                    let d2 = (c.x - x).powi(2) + (c.y - y).powi(2);
                    // Insertion into a fixed 4-slot array: no
                    // allocation per sampled vertex (pass 21).
                    let mut pos = near_n;
                    while pos > 0 && d2 < near[pos - 1].0 { pos -= 1; }
                    if pos < 4 {
                        let mut k = near_n.min(3);
                        while k > pos { near[k] = near[k - 1]; k -= 1; }
                        near[pos] = (d2, i);
                        near_n = (near_n + 1).min(4);
                    }
                }
            }
        }
        if near_n == 0 { return (0.0, [(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)], 1); }
        // Sharp enough to keep kingdom/biome borders readable,
        // soft enough to smooth the coastline height step.
        let mut total = 0.0;
        let mut height = 0.0;
        let mut weights = [(0usize, 0.0f64); 4];
        for (slot, &(d2, i)) in near[..near_n].iter().enumerate() {
            let w = 1.0 / (d2 + 9.0);
            total += w;
            height += w * self.map.cells[i].height;
            weights[slot] = (i, w);
        }
        for w in &mut weights[..near_n] { w.1 /= total; }
        (height / total, weights, near_n)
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

fn light_dir(view: &View3d) -> [f64; 3] {
    let az = view.light_azimuth.to_radians();
    let el = view.light_elevation.to_radians();
    [az.sin() * el.cos(), -az.cos() * el.cos(), el.sin()]
}
fn shade(color: [u8; 3], n: [f64; 3], l: [f64; 3]) -> [u8; 3] {
    let d = (n[0] * l[0] + n[1] * l[1] + n[2] * l[2]).clamp(-1.0, 1.0);
    let f = 0.84 + 0.26 * d;
    [0, 1, 2].map(|i| (color[i] as f64 * f).clamp(0.0, 255.0) as u8)
}

fn raw_normal(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let len = (n[0].powi(2) + n[1].powi(2) + n[2].powi(2)).sqrt().max(1e-9);
    [n[0] / len, n[1] / len, n[2] / len]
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
    globe_point_latlon(map, map.world.lat_at(my, map.height),
                       map.world.lon_at(mx, map.width), z_km)
}
fn globe_point_latlon(map: &MapData, lat_deg: f64, lon_deg: f64, z_km: f64) -> [f64; 3] {
    let lat_c = ((map.world.lat_n + map.world.lat_s) / 2.0).to_radians();
    let lon_c = ((map.world.lon_w + map.world.lon_e) / 2.0).to_radians();
    let lat = lat_deg.to_radians();
    let lon = lon_deg.to_radians();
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

fn rot_x(p: [f64; 3], a: f64) -> [f64; 3] {
    let (s, c) = a.sin_cos();
    [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c]
}
fn rot_y(p: [f64; 3], a: f64) -> [f64; 3] {
    let (s, c) = a.sin_cos();
    [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c]
}
/// Globe camera transform (pass 18): tilt the patch for a 3D
/// read, then orbit around the Earth centre (0,0,-6371) — yaw
/// orbits longitude, pitch orbits latitude, so dragging can put
/// ARE on the far side where backface culling hides it. Default
/// yaw/pitch (-0.5/0.95) is the identity orbit.
fn globe_view(p: [f64; 3], view: &View3d) -> [f64; 3] {
    // One composed rotation about the true Earth centre:
    // translate, tilt+orbit, translate back (pass 18 critic —
    // tilting about the origin first moved the centre).
    let centre = [0.0, 0.0, -6371.0];
    let q = [p[0] - centre[0], p[1] - centre[1], p[2] - centre[2]];
    let q = globe_view_dir(q, view);
    [q[0] + centre[0], q[1] + centre[1], q[2] + centre[2]]
}
/// Exact lat/lon of a point on the visible Earth disc
/// (pass 28). Disc coords are normalised screen offsets from
/// disc centre (x east, y DOWN, radius 1 at the limb). The old
/// climate colouring used centre_lat + asin(-y), which is only
/// right at the patch centre: it ignored the orbit and the
/// cos(lat) squeeze, so biome belts drifted several degrees
/// and did not move when the globe was orbited. This inverts
/// the camera rotation and the tangent frame exactly.
pub fn disc_latlon(map: &MapData, view: &View3d, x: f64, y_down: f64)
    -> Option<(f64, f64)>
{
    let r2 = x * x + y_down * y_down;
    if r2 > 1.0 { return None; }
    let cam = [x, y_down, (1.0 - r2).sqrt()];
    // Inverse of globe_view_dir: rot_x(rot_y(v, yaw+.5), pitch-.95).
    let v = rot_y(rot_x(cam, -(view.pitch - 0.95)), -(view.yaw + 0.5));
    // Local tangent frame -> sphere frame (see globe_point_latlon).
    let lat_c = ((map.world.lat_n + map.world.lat_s) / 2.0).to_radians();
    let lon_c = ((map.world.lon_w + map.world.lon_e) / 2.0).to_radians();
    let east = [lon_c.cos(), 0.0, -lon_c.sin()];
    let north = [-lat_c.sin() * lon_c.sin(), lat_c.cos(), -lat_c.sin() * lon_c.cos()];
    let up = [lat_c.cos() * lon_c.sin(), lat_c.sin(), lat_c.cos() * lon_c.cos()];
    // v = [east, -north, up] components.
    let pos = [0, 1, 2].map(|k| v[0] * east[k] - v[1] * north[k] + v[2] * up[k]);
    Some((pos[1].clamp(-1.0, 1.0).asin().to_degrees(),
          pos[0].atan2(pos[2]).to_degrees()))
}
fn globe_view_dir(v: [f64; 3], view: &View3d) -> [f64; 3] {
    // Default yaw/pitch: tilt -0.55 only (patch read). Yaw orbits
    // longitude, pitch orbits latitude around the centre.
    // No fixed tilt (pass 24): the old -0.55 tilt pushed ARE
    // 3,330 km below disc centre. Patch faces viewer, north up;
    // yaw/pitch orbit from there.
    rot_x(rot_y(v, view.yaw + 0.5), view.pitch - 0.95)
}


/// Sampled terrain grid + overlay surface points (pass 22):
/// the orbit-invariant half of scene building. Sampling
/// (bucket index, per-cell colours, 141x~211 weighted samples,
/// overlay heights) used to rerun on every orbit drag frame;
/// now the GUI caches this and only projection/culling/shading/
/// sorting rerun per frame. Vertices stay in map space
/// (mx, my, raw height) — globe points are NOT pre-orbited,
/// so re-orbiting cannot double-rotate, and exaggeration /
/// light / pan / zoom changes do not invalidate the grid.
pub struct Grid3d {
    pub nx: usize,
    pub ny: usize,
    /// (mx, my, height, colour, land), row-major (ny+1) x (nx+1).
    pub verts: Vec<(f64, f64, f64, [u8; 3], bool)>,
    pub lines: Vec<GridLine>,
    pub dots: Vec<GridDot>,
    pub decor: Vec<GridDecor>,
    pub max_m: f64,
}
pub struct GridLine {
    /// (mx, my, surface height) per point.
    pub pts: Vec<(f64, f64, f64)>,
    pub color: [u8; 3],
    pub width: f64,
    pub river: bool,
}
pub struct GridDecor {
    pub mx: f64, pub my: f64, pub height: f64,
    pub kind: crate::icons::IconKind, pub size: f64, pub id: u32,
}
pub struct GridDot {
    pub mx: f64,
    pub my: f64,
    pub height: f64,
    pub capital: bool,
    pub label: Option<String>,
}

pub fn sample_grid(map: &MapData, layers: Layers, view: &View3d) -> Grid3d {
    let sampler = Sampler::new(map);
    let max_h = map.cells.iter().map(|c| c.height).fold(0.0f64, f64::max);
    let nx = 140usize;
    let ny = ((140.0 * map.height / map.width) as usize).clamp(50, 220);
    let mut l = layers;
    match view.colour {
        ColourMode::Terrain => { l.kingdoms = false; l.biomes = false; l.cultures = false; l.provinces = false; }
        ColourMode::Kingdom => { l.kingdoms = true; l.biomes = false; l.cultures = false; l.provinces = false; l.kingdom_alpha = 0.55; }
        ColourMode::Biome => { l.biomes = true; l.kingdoms = false; l.cultures = false; l.provinces = false; }
    }
    let water_of = |height: f64| blend(
        terrain_color_palette(palette(layers.palette), height),
        [62, 102, 142], 0.18);
    let cell_colors: Vec<[u8; 3]> = map.cells.iter().enumerate()
        .map(|(ci, cell)| if cell.is_land() { cell_color(map, ci, l) }
             else { water_of(cell.height) })
        .collect();
    let mut verts = Vec::with_capacity((nx + 1) * (ny + 1));
    for j in 0..=ny {
        for i in 0..=nx {
            let mx = map.width * i as f64 / nx as f64;
            let my = map.height * j as f64 / ny as f64;
            let (height, weights, weights_n) = sampler.smooth(mx, my);
            let land = height >= crate::map::SEA_LEVEL;
            let mut acc = [0.0f64; 3];
            for (ci, w) in &weights[..weights_n] {
                let c = cell_colors[*ci];
                for k in 0..3 { acc[k] += w * c[k] as f64; }
            }
            let color = [0, 1, 2].map(|k| acc[k].clamp(0.0, 255.0) as u8);
            verts.push((mx, my, height, color, land));
        }
    }
    // Overlay surface heights sampled once, all toggles stored;
    // view.rivers/routes/towns/labels filter at projection time.
    let height_at = |mx: f64, my: f64| sampler.smooth(mx, my).0;
    let mut lines = Vec::new();
    for river in map.active_rivers() {
        let pts: Vec<_> = river.cells.iter()
            .filter_map(|&c| map.cells.get(c))
            .map(|c| (c.x, c.y, height_at(c.x, c.y))).collect();
        lines.push(GridLine { pts, color: [52, 102, 186], width: 1.4, river: true });
    }
    for route in map.active_routes() {
        let mut map_pts: Vec<(f64, f64)> = Vec::new();
        for pair in route.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let steps = (((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt() / 18.0)
                .ceil().max(1.0) as usize;
            for i in 0..steps {
                let t = i as f64 / steps as f64;
                map_pts.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            }
        }
        if let Some(&last) = route.points.last() { map_pts.push(last); }
        let pts: Vec<_> = map_pts.iter()
            .map(|&(x, y)| (x, y, height_at(x, y))).collect();
        let color = if route.group == "searoutes" { [120, 160, 220] } else { [150, 105, 60] };
        lines.push(GridLine { pts, color, width: 1.1, river: false });
    }
    let dots = map.active_burgs().map(|burg| GridDot {
        mx: burg.x, my: burg.y, height: height_at(burg.x, burg.y),
        capital: burg.capital,
        label: if burg.capital { Some(burg.name.clone()) } else { None },
    }).collect();
    let decor = map.decor.iter().map(|i| GridDecor {
        mx: i.x, my: i.y, height: height_at(i.x, i.y),
        kind: i.kind, size: i.size, id: i.id,
    }).collect();
    Grid3d { nx, ny, verts, lines, dots, decor, max_m: height_metres(max_h) }
}

/// Build the projected scene for a viewport of w x h pixels.
pub fn build_scene(map: &MapData, layers: Layers, view: &View3d, w: f64, h: f64) -> Scene {
    if view.mode == Mode3d::CrossSection {
        return cross_section(map, layers, view, w, h, &Sampler::new(map));
    }
    let grid = sample_grid(map, layers, view);
    build_scene_with_grid(map, layers, view, w, h, &grid)
}

/// Project a cached grid (orbit/zoom/pan/light/exaggeration may
/// change freely; the grid only depends on map content, colour
/// mode, palette and terrain/hillshade layers).
pub fn build_scene_with_grid(map: &MapData, layers: Layers, view: &View3d,
                             w: f64, h: f64, grid3d: &Grid3d) -> Scene {
    let km_per_px = if map.distance_scale > 0.0 { map.distance_scale } else { 1.0 };
    let width_km = map.width * km_per_px;
    let height_km = map.height * km_per_px;
    let max_m = grid3d.max_m;
    if view.mode == Mode3d::CrossSection {
        return cross_section(map, layers, view, w, h, &Sampler::new(map));
    }
    let exagg = match view.mode {
        Mode3d::TrueScale => 1.0,
        _ => view.exaggeration.max(0.1),
    };
    let z_km = |height: f64| height_metres(height) / 1000.0 * exagg;
    let (nx, ny) = (grid3d.nx, grid3d.ny);
    // Map-space verts -> world coords for this orbit. Globe
    // points are computed pre-orbit here, never cached orbited.
    let grid: Vec<Vec<([f64; 3], [u8; 3], bool)>> = (0..=ny).map(|j| {
        (0..=nx).map(|i| {
            let (mx, my, height, color, land) = grid3d.verts[j * (nx + 1) + i];
            let z = z_km(height).clamp(-3.0 * exagg.max(1.0), f64::MAX);
            let p = match view.mode {
                Mode3d::Globe => globe_view(globe_point(map, mx, my, z), view),
                _ => [(mx - map.width / 2.0) * km_per_px,
                      (my - map.height / 2.0) * km_per_px, z],
            };
            (p, color, land)
        }).collect()
    }).collect();

    // Projection: yaw around z, pitch tilt, orthographic.
    let (sy, cy) = view.yaw.sin_cos();
    let (sp, cp) = view.pitch.sin_cos();
    let extent = match view.mode {
        Mode3d::Globe => 14300.0, // whole Earth (Ø12,742 km) fits; zoom to ARE
        _ => width_km.max(height_km),
    };
    let scale = (w.min(h) * 0.92 / extent.max(1.0)) * view.zoom;
    // Globe framing (pass 24): earth centre projects to viewport
    // centre (+pan). The old framing left ARE at the bottom edge
    // under a disc larger than the screen.
    let globe_centre = {
        let c = globe_view([0.0, 0.0, -6371.0], view);
        (c[0] * scale, c[1] * scale)
    };
    let project = |p: [f64; 3]| -> ((f64, f64), f64) {
        if view.mode == Mode3d::Globe {
            return ((w / 2.0 + view.pan.0 + p[0] * scale - globe_centre.0,
                     h / 2.0 + view.pan.1 + p[1] * scale - globe_centre.1), p[2]);
        }
        let x1 = p[0] * cy - p[1] * sy;
        let y1 = p[0] * sy + p[1] * cy;
        let y2 = y1 * cp - p[2] * sp;
        let depth = y1 * sp + p[2] * cp;
        ((w / 2.0 + view.pan.0 + x1 * scale,
          h / 2.0 + view.pan.1 + y2 * scale), depth)
    };

    let mut tris = Vec::with_capacity(nx * ny * 2 + 512);
    // Globe backdrop (pass 24 polish): shaded ocean sphere,
    // atmosphere rim, graticule. Disc centre = earth centre
    // projected; rings shaded as a sphere lit from upper-left.
    let mut globe_labels: Vec<((f64, f64), String)> = Vec::new();
    if view.mode == Mode3d::Globe {
        let (c, _) = project([0.0, 0.0, -6371.0]);
        let disc_r = 6371.0 * scale;
        let deep = palette(layers.palette).water_shallow_deep.last().copied()
            .unwrap_or([90, 140, 190]);
        let ocean = blend(deep, [14, 36, 72], 0.62);
        let seg = 96usize;
        // Atmosphere glow: gradient rings fading into the
        // backdrop (pass 26: hard 3-band rings read as a seam).
        let atmo: Vec<(f64, f64, [u8; 3])> = (0..10).map(|i| {
            let r0 = 1.0 + i as f64 * 0.011;
            let t = i as f64 / 9.0;
            (r0, r0 + 0.0115, blend([165, 200, 238], [16, 20, 26], t * t))
        }).collect();
        for (r0, r1, col) in atmo {
            for i in 0..seg {
                let a0 = i as f64 / seg as f64 * std::f64::consts::TAU;
                let a1 = (i + 1) as f64 / seg as f64 * std::f64::consts::TAU;
                let pt = |r: f64, a: f64| (c.0 + disc_r * r * a.cos(), c.1 + disc_r * r * a.sin());
                tris.push(Tri { pts: [pt(r0, a0), pt(r1, a0), pt(r1, a1)], depth: -1e9, color: col });
                tris.push(Tri { pts: [pt(r0, a0), pt(r1, a1), pt(r0, a1)], depth: -1e9, color: col });
            }
        }
        // Ocean sphere: concentric rings, fake sphere normal
        // shading (light upper-left) + limb darkening.
        let rings = 28usize;
        for ring in 0..rings {
            let r0 = ring as f64 / rings as f64;
            let r1 = (ring + 1) as f64 / rings as f64;
            for i in 0..seg {
                let a0 = i as f64 / seg as f64 * std::f64::consts::TAU;
                let a1 = (i + 1) as f64 / seg as f64 * std::f64::consts::TAU;
                let pt = |r: f64, a: f64| (c.0 + disc_r * r * a.cos(), c.1 + disc_r * r * a.sin());
                let rm = (r0 + r1) / 2.0;
                let am = (a0 + a1) / 2.0;
                let nz = (1.0 - rm * rm).max(0.0).sqrt();
                let n = [rm * am.cos(), rm * am.sin(), nz];
                let light = [-0.45, -0.55, 0.70];
                let d = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).clamp(-1.0, 1.0);
                let f = 0.55 + 0.55 * d.max(0.0) + 0.18 * nz;
                let base = ocean;
                let col = [0, 1, 2].map(|k| (base[k] as f64 * f).clamp(0.0, 255.0) as u8);
                if ring == 0 {
                    tris.push(Tri { pts: [c, pt(r1, a0), pt(r1, a1)], depth: -1e8, color: col });
                } else {
                    tris.push(Tri { pts: [pt(r0, a0), pt(r1, a0), pt(r1, a1)], depth: -1e8, color: col });
                    tris.push(Tri { pts: [pt(r0, a0), pt(r1, a1), pt(r0, a1)], depth: -1e8, color: col });
                }
            }
        }
        if view.climate_zones {
            // Climate belts as a lat/lon sphere mesh (pass 28
            // critic): band edges exactly at biome thresholds,
            // vertices on the sphere through the same orbit as
            // the graticule, triangles clipped at the limb
            // plane. Screen-space rings gave sawtooth edges and
            // bands glued to the screen while orbiting.
            let edges = [-90.0, -75.0, -65.0, -55.0, -40.0, -30.0,
                -20.0, -10.0, 10.0, 20.0, 30.0, 40.0, 55.0, 65.0,
                75.0, 90.0];
            let lon_steps = 180usize;
            let pt3 = |lat: f64, lon: f64| globe_view(
                globe_point_latlon(map, lat, lon, 4.0), view);
            for band in edges.windows(2) {
                let (la0, la1) = (band[0], band[1]);
                let base = blend(crate::earth::biome_color((la0 + la1) / 2.0),
                    ocean, 0.35);
                for i in 0..lon_steps {
                    let lo0 = -180.0 + i as f64 * 360.0 / lon_steps as f64;
                    let lo1 = lo0 + 360.0 / lon_steps as f64;
                    let quad = [pt3(la0, lo0), pt3(la0, lo1),
                                pt3(la1, lo1), pt3(la1, lo0)];
                    for tri in [[quad[0], quad[1], quad[2]],
                                [quad[0], quad[2], quad[3]]] {
                        // Clip against limb plane z + 6371 >= 0.
                        let mut poly: Vec<[f64; 3]> = tri.to_vec();
                        let mut clipped: Vec<[f64; 3]> = Vec::new();
                        for k in 0..poly.len() {
                            let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
                            let (da, db) = (a[2] + 6371.0, b[2] + 6371.0);
                            if da >= 0.0 { clipped.push(a); }
                            if (da >= 0.0) != (db >= 0.0) {
                                let t = da / (da - db);
                                clipped.push([0, 1, 2].map(|m|
                                    a[m] + (b[m] - a[m]) * t));
                            }
                        }
                        poly = clipped;
                        if poly.len() < 3 { continue; }
                        // Shade by facing (limb darkening).
                        let cz = poly.iter().map(|p| p[2] + 6371.0)
                            .sum::<f64>() / poly.len() as f64 / 6371.0;
                        let f = 0.62 + 0.45 * cz.clamp(0.0, 1.0);
                        let col = [0, 1, 2].map(|k|
                            (base[k] as f64 * f).clamp(0.0, 255.0) as u8);
                        for k in 1..poly.len() - 1 {
                            tris.push(Tri {
                                pts: [project(poly[0]).0,
                                      project(poly[k]).0,
                                      project(poly[k + 1]).0],
                                depth: -9e7, color: col });
                        }
                    }
                }
            }
        }
    }
    // Camera sits along +view_dir (depth axis); a triangle is
    // front-facing when its raw normal points toward the camera.
    // Culling backfaces stops the globe patch showing through the
    // Earth disc when orbited to the far side (pass 18).
    let light = light_dir(view);
    let view_dir = if view.mode == Mode3d::Globe { [0.0, 0.0, 1.0] }
        else { [sy * sp, cy * sp, cp] };
    for j in 0..ny {
        for i in 0..nx {
            let a = grid[j][i]; let b = grid[j][i + 1];
            let c = grid[j + 1][i]; let d = grid[j + 1][i + 1];
            for (p0, p1, p2) in [(a, b, d), (a, d, c)] {
                // Globe seam fix: all-water patch triangles are
                // skipped so the shaded ocean disc shows through
                // instead of a pasted light-blue rectangle.
                if view.mode == Mode3d::Globe && !p0.2 && !p1.2 && !p2.2 {
                    continue;
                }
                let rn = raw_normal(p0.0, p1.0, p2.0);
                if rn[0] * view_dir[0] + rn[1] * view_dir[1] + rn[2] * view_dir[2] <= 0.0 {
                    continue;
                }
                if view.mode == Mode3d::Globe {
                    // Steep far-side slopes can face the camera
                    // while the patch is behind the Earth; cull by
                    // radial facing of the triangle centre too.
                    let c = [(p0.0[0] + p1.0[0] + p2.0[0]) / 3.0,
                             (p0.0[1] + p1.0[1] + p2.0[1]) / 3.0,
                             (p0.0[2] + p1.0[2] + p2.0[2]) / 3.0 + 6371.0];
                    if c[2] <= 0.0 { continue; }
                }
                // Shading normal: orient toward camera (the z-flip
                // in normal() is wrong past the globe limb).
                let n = if rn[0] * view_dir[0] + rn[1] * view_dir[1]
                    + rn[2] * view_dir[2] < 0.0 {
                    [-rn[0], -rn[1], -rn[2]]
                } else { rn };
                let base = blend(blend(p0.1, p1.1, 0.5), p2.1, 0.33);
                let (s0, d0) = project(p0.0);
                let (s1, d1) = project(p1.0);
                let (s2, d2) = project(p2.0);
                tris.push(Tri { pts: [s0, s1, s2],
                    depth: (d0 + d1 + d2) / 3.0,
                    color: shade(base, n, light) });
            }
        }
    }
    tris.sort_unstable_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(std::cmp::Ordering::Equal));

    // Overlays projected on the surface. Each point carries
    // depth + facing: on the globe, far-side points (surface
    // normal away from camera) are culled instead of drawing
    // through the Earth; segments/dots depth-sort (pass 18).
    let surface = |mx: f64, my: f64, height: f64| -> ((f64, f64), f64, bool) {
        let z = z_km(height).max(0.0) + if view.mode == Mode3d::TrueScale { 0.05 } else { 1.0 };
        let p = match view.mode {
            Mode3d::Globe => globe_view(globe_point(map, mx, my, z), view),
            _ => [(mx - map.width / 2.0) * km_per_px,
                  (my - map.height / 2.0) * km_per_px, z],
        };
        let up = match view.mode {
            // Radial direction from sphere centre (0,0,-6371).
            Mode3d::Globe => {
                // Radial up, carried through the camera orbit.
                let raw = globe_point(map, mx, my, z);
                let r = [raw[0], raw[1], raw[2] + 6371.0];
                let len = (r[0].powi(2) + r[1].powi(2) + r[2].powi(2)).sqrt().max(1e-9);
                globe_view_dir([r[0] / len, r[1] / len, r[2] / len], view)
            }
            _ => [0.0, 0.0, 1.0],
        };
        let facing = up[0] * view_dir[0] + up[1] * view_dir[1] + up[2] * view_dir[2];
        let (pos, depth) = project(p);
        (pos, depth, facing > 0.02)
    };
    let mut lines: Vec<Line3> = Vec::new();
    let push_line = |pts: Vec<((f64, f64), f64, bool)>, color: [u8; 3], width: f64,
                         lines: &mut Vec<Line3>| {
        for pair in pts.windows(2) {
            if !pair[0].2 || !pair[1].2 { continue; }
            lines.push(Line3 { pts: vec![pair[0].0, pair[1].0],
                depth: (pair[0].1 + pair[1].1) / 2.0, color, width });
        }
    };
    for line in &grid3d.lines {
        if (line.river && !view.rivers) || (!line.river && !view.routes) { continue; }
        let pts: Vec<_> = line.pts.iter()
            .map(|&(x, y, height)| surface(x, y, height)).collect();
        push_line(pts, line.color, line.width, &mut lines);
    }
    lines.sort_unstable_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(std::cmp::Ordering::Equal));
    let mut dots = Vec::new();
    if view.towns {
        for dot in &grid3d.dots {
            if view.mode == Mode3d::Globe && (!dot.capital || view.zoom < 2.5) { continue; } // planet zoom: patch frame+label only
            let (pos, depth, visible) = surface(dot.mx, dot.my, dot.height);
            if !visible { continue; }
            dots.push(Dot { pos, depth, capital: dot.capital,
                label: if view.labels { dot.label.clone() } else { None } });
        }
    }
    dots.sort_unstable_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(std::cmp::Ordering::Equal));
    // Decorative icons in 3D (pass 28): same surface projection
    // + far-side culling as towns; size is true map size
    // (icon.size map px x km/px) through the scene scale,
    // clamped readable. Planet zoom hides them like capitals.
    let mut decor = Vec::new();
    if layers.decor && !(view.mode == Mode3d::Globe && view.zoom < 2.5) {
        for icon in &grid3d.decor {
            let (pos, depth, visible) = surface(icon.mx, icon.my, icon.height);
            if !visible { continue; }
            let size_px = (icon.size * km_per_px * scale).clamp(12.0, 110.0);
            decor.push(Decor3 { pos, depth, kind: icon.kind, size_px,
                seed: (icon.id as u64).wrapping_mul(2654435761) });
        }
        decor.sort_unstable_by(|a, b| a.depth.partial_cmp(&b.depth)
            .unwrap_or(std::cmp::Ordering::Equal));
    }
    // Graticule + patch frame + lat/lon labels (globe only).
    if view.mode == Mode3d::Globe {
        let grat = |pts: Vec<(f64, f64)>, color: [u8; 3], width: f64,
                    lines: &mut Vec<Line3>| {
            let mut run: Vec<(f64, f64)> = Vec::new();
            let mut prev: Option<([f64; 3], f64)> = None;
            for (lat, lon) in pts {
                let p = globe_view(globe_point_latlon(map, lat, lon, 8.0), view);
                let z = p[2] + 6371.0;
                if z > 60.0 {
                    // Interpolate the limb crossing so lines meet
                    // the disc edge instead of stopping short.
                    if run.is_empty() {
                        if let Some((pp, pz)) = prev {
                            if pz <= 60.0 {
                                let t = (60.0 - pz) / (z - pz).max(1e-9);
                                let q = [pp[0] + (p[0] - pp[0]) * t,
                                         pp[1] + (p[1] - pp[1]) * t,
                                         pp[2] + (p[2] - pp[2]) * t];
                                run.push(project(q).0);
                            }
                        }
                    }
                    run.push(project(p).0);
                } else {
                    if let Some((pp, pz)) = prev {
                        if pz > 60.0 && !run.is_empty() {
                            let t = (pz - 60.0) / (pz - z).max(1e-9);
                            let q = [pp[0] + (p[0] - pp[0]) * t,
                                     pp[1] + (p[1] - pp[1]) * t,
                                     pp[2] + (p[2] - pp[2]) * t];
                            run.push(project(q).0);
                        }
                    }
                    if run.len() >= 2 {
                        lines.push(Line3 { pts: std::mem::take(&mut run), depth: 5e5, color, width });
                    } else { run.clear(); }
                }
                prev = Some((p, z));
            }
            if run.len() >= 2 {
                lines.push(Line3 { pts: run, depth: 5e5, color, width });
            }
        };
        for lat in (-75..=75).step_by(15) {
            let pts: Vec<_> = (0..=72).map(|i| (lat as f64, -180.0 + i as f64 * 5.0)).collect();
            let (col, wd) = if lat == 0 { ([175, 205, 235], 1.0) } else { ([150, 185, 225], 0.8) };
            grat(pts, col, wd, &mut lines);
        }
        for lon in (-180..180).step_by(15) {
            let pts: Vec<_> = (0..=60).map(|i| (-90.0 + i as f64 * 3.0, lon as f64)).collect();
            let (col, wd) = if lon == 0 { ([175, 205, 235], 1.0) } else { ([150, 185, 225], 0.8) };
            grat(pts, col, wd, &mut lines);
        }
        let (la0, la1, lo0, lo1) = (map.world.lat_s, map.world.lat_n, map.world.lon_w, map.world.lon_e);
        let frame: Vec<(f64, f64)> = (0..=20).map(|i| (la1, lo0 + (lo1 - lo0) * i as f64 / 20.0))
            .chain((1..=20).map(|i| (la1 + (la0 - la1) * i as f64 / 20.0, lo1)))
            .chain((1..=20).map(|i| (la0, lo1 + (lo0 - lo1) * i as f64 / 20.0)))
            .chain((1..=20).map(|i| (la0 + (la1 - la0) * i as f64 / 20.0, lo0)))
            .collect();
        grat(frame, [240, 210, 120], 1.8, &mut lines);
        let label_at = |lat: f64, lon: f64, text: String,
                        labels: &mut Vec<((f64, f64), String)>| {
            let p = globe_view(globe_point_latlon(map, lat, lon, 8.0), view);
            if p[2] + 6371.0 <= 60.0 { return; }
            let pos = project(p).0;
            if pos.0 > 30.0 && pos.0 < w - 30.0 && pos.1 > 40.0 && pos.1 < h - 50.0 {
                labels.push((pos, text));
            }
        };
        // Priority order for declutter: patch name first.
        // Corner lat/lon labels only when zoomed enough that the
        // patch is wide on screen — at planet zoom they stack on
        // the patch itself (pass 26 readout/label overlap fix).
        let mid_lat = (la0 + la1) / 2.0;
        label_at(mid_lat, lo1 + 9.0, format!("{} {:.0}×{:.0} km", map.name,
            (lo1 - lo0).to_radians() * 6371.0 * mid_lat.to_radians().cos(),
            (la1 - la0).to_radians() * 6371.0), &mut globe_labels);
        if view.zoom >= 2.5 {
            label_at(la1, lo0, format!("{:.0}°N {:.0}°{}", la1, lo0.abs(), if lo0 < 0.0 { "W" } else { "E" }), &mut globe_labels);
            label_at(la0, lo1, format!("{:.0}°N {:.0}°{}", la0, lo1.abs(), if lo1 < 0.0 { "W" } else { "E" }), &mut globe_labels);
        }
        label_at(0.0, map.world.lon_w - 18.0, "0° equator".into(), &mut globe_labels);
        label_at(map.world.lat_n + 12.0, 0.0, "0°".into(), &mut globe_labels);
        // Declutter: estimated text boxes, shift down then drop.
        let mut kept: Vec<((f64, f64), String)> = Vec::new();
        for (pos, text) in globe_labels.drain(..) {
            let tw = text.chars().count() as f64 * 7.0 + 8.0;
            let mut placed = None;
            // First label (patch name) sits east of its anchor so
            // it never covers the patch itself at planet zoom.
            let x_off = if kept.is_empty() { tw / 2.0 + 16.0 } else { 0.0 };
            for dy in [0.0, 20.0, -20.0, 40.0] {
                let cand = ((pos.0 + x_off).clamp(tw / 2.0 + 4.0, (w - tw / 2.0 - 4.0).max(tw / 2.0 + 4.0)),
                            (pos.1 + dy).clamp(48.0, (h - 64.0).max(48.0)));
                let clash = kept.iter().any(|(kp, kt)| {
                    let kw = kt.chars().count() as f64 * 7.0 + 8.0;
                    (cand.0 - kp.0).abs() < (tw + kw) / 2.0
                        && (cand.1 - kp.1).abs() < 18.0
                });
                if !clash { placed = Some(cand); break; }
            }
            if let Some(cand) = placed { kept.push((cand, text)); }
        }
        globe_labels = kept;
    }
    let north = if view.mode == Mode3d::Globe {
        (project(globe_view([0.0, 0.0, 0.0], view)).0,
         project(globe_view([0.0, -height_km * 0.08, 0.0], view)).0)
    } else {
        (project([0.0, 0.0, 0.0]).0,
         project([0.0, -height_km * 0.08, 0.0]).0)
    };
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
            "{} on Earth · lat {:.1}°..{:.1}°, lon {:.1}°..{:.1}° · patch {:.0}×{:.0} km · Earth Ø 12,742 km, circumference 40,075 km — {} is {:.1}% of the diameter wide, {:.1}% tall · relief ×{:.0}, curvature true",
            map.name, map.world.lat_s, map.world.lat_n, map.world.lon_w, map.world.lon_e,
            patch_w, patch_h, map.name,
            patch_w / 12742.0 * 100.0, patch_h / 12742.0 * 100.0, exagg)
        }
        Mode3d::CrossSection => unreachable!(),
    };
    // Scale bar measured at map centre through the same
    // projection (critic pass 24): east offset projected, so
    // pitch/yaw/globe curvature foreshortening is honest.
    let px_per_km = {
        let (a, b) = if view.mode == Mode3d::Globe {
            let lat_c = (map.world.lat_n + map.world.lat_s) / 2.0;
            let lon_c = (map.world.lon_e + map.world.lon_w) / 2.0;
            let dlon = (100.0 / (111.32 * lat_c.to_radians().cos().max(0.2))).min(20.0);
            (project(globe_view(globe_point_latlon(map, lat_c, lon_c, 8.0), view)).0,
             project(globe_view(globe_point_latlon(map, lat_c, lon_c + dlon, 8.0), view)).0)
        } else {
            (project([0.0, 0.0, 0.0]).0, project([100.0, 0.0, 0.0]).0)
        };
        ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt() / 100.0
    }.max(1e-9);
    let scale_km = nice_distance(170.0 / px_per_km);
    let scale_bar = (scale_km, scale_km * px_per_km,
        format!("{} at centre", format_distance(scale_km, &map.distance_unit)));
    Scene { tris, lines, dots, decor, readout, north, labels: globe_labels, scale_bar }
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
        depth: 2.5, color: [90, 140, 200], width: 1.2 });
    lines.push(Line3 { pts: profile.iter().map(|&(mx, z, _, _)| (x_of(mx), y_of(z))).collect(),
        depth: 2.6, color: [40, 32, 24], width: 1.6 });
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
    let scale_km = nice_distance(170.0 / (plot_w / width_km.max(1.0)));
    Scene { tris, lines, dots, decor: Vec::new(), readout,
        north: ((w - 60.0, 60.0), (w - 60.0, 30.0)),
        labels: Vec::new(),
        scale_bar: (scale_km, scale_km / width_km.max(1.0) * plot_w,
                    format_distance(scale_km, &map.distance_unit)) }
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
    for icon in &scene.decor {
        disc(&mut img, icon.pos, icon.size_px * 0.52, [250, 247, 238]);
        let (segs, discs) = crate::icons::glyph(icon.kind);
        for (i, (a, b)) in segs.iter().enumerate() {
            let seed = icon.seed ^ (i as u64).wrapping_mul(0x9E37);
            for (p, q) in crate::icons::wobble(*a, *b, seed) {
                draw_line(&mut img,
                    (icon.pos.0 + p.0 * icon.size_px, icon.pos.1 + p.1 * icon.size_px),
                    (icon.pos.0 + q.0 * icon.size_px, icon.pos.1 + q.1 * icon.size_px),
                    icon.kind.ink(), (icon.size_px * 0.055).clamp(1.0, 3.2));
            }
        }
        for (c, rad) in &discs {
            disc(&mut img, (icon.pos.0 + c.0 * icon.size_px,
                icon.pos.1 + c.1 * icon.size_px), rad * icon.size_px, icon.kind.ink());
        }
    }
    for (pos, text) in &scene.labels {
        crate::labels::draw_scene_label(&mut img, text, *pos);
    }
    crate::labels::draw_scale_bar_dark(&mut img, scene.scale_bar.1, &scene.scale_bar.2);
    crate::labels::draw_caption(&mut img, &format!("{} — {}", map.name, view.mode.label()),
        &scene.readout);
    img
}

fn fill_tri(img: &mut RgbImage, pts: [(f64, f64); 3], color: [u8; 3]) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let min_y = (pts.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor() as i32).max(0);
    let max_y = (pts.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as i32).min(h - 1);
    let buf = img.as_mut();
    for y in min_y..=max_y {
        let mut xs = [0.0f64; 3];
        let mut n = 0usize;
        for i in 0..3 {
            let (x1, y1) = pts[i];
            let (x2, y2) = pts[(i + 1) % 3];
            if (y1 <= y as f64 && y2 > y as f64) || (y2 <= y as f64 && y1 > y as f64) {
                xs[n] = x1 + (y as f64 - y1) / (y2 - y1) * (x2 - x1);
                n += 1;
            }
        }
        if n >= 2 {
            xs[..n].sort_by(|a, b| a.partial_cmp(b).unwrap());
            let x0 = (xs[0].ceil() as i32).max(0);
            let x1 = (xs[n - 1].floor() as i32).min(w - 1);
            if x0 > x1 { continue; }
            let row = y as usize * w as usize * 3;
            for x in x0..=x1 {
                let i = row + x as usize * 3;
                buf[i] = color[0]; buf[i + 1] = color[1]; buf[i + 2] = color[2];
            }
        }
    }
}

fn disc(img: &mut RgbImage, c: (f64, f64), r: f64, color: [u8; 3]) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let y0 = ((c.1 - r).floor() as i32).max(0);
    let y1 = ((c.1 + r).ceil() as i32).min(h - 1);
    let buf = img.as_mut();
    for y in y0..=y1 {
        let dy = y as f64 - c.1;
        let dx_max = (r * r - dy * dy).max(0.0).sqrt();
        let x0 = ((c.0 - dx_max).ceil() as i32).max(0);
        let x1 = ((c.0 + dx_max).floor() as i32).min(w - 1);
        if x0 > x1 { continue; }
        let row = y as usize * w as usize * 3;
        for x in x0..=x1 {
            let i = row + x as usize * 3;
            buf[i] = color[0]; buf[i + 1] = color[1]; buf[i + 2] = color[2];
        }
    }
}

fn draw_line(img: &mut RgbImage, a: (f64, f64), b: (f64, f64), color: [u8; 3], width: f64) {
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let steps = ((len / (width * 0.5).max(0.6)).ceil() as usize).max(1);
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
        // Pass 18: picked palette must not be tinted by the Ancient
        // preset in Azgaar (Wellington ocean was taupe): no sepia/
        // blur filters, full opacity, skip 0, palette ocean base,
        // terrain layers active.
        let text = std::fs::read_to_string(&out).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let grid = lines.iter().position(|l| l.starts_with("{\"spacing\"")).unwrap();
        let style: serde_json::Value =
            serde_json::from_str(lines[grid + 42]).unwrap();
        for group in ["landHeights", "oceanHeights"] {
            let g = &style["heightmap"]["groups"][group];
            assert_eq!(g["attrs"]["opacity"], 1, "{group} opacity");
            assert!(g["attrs"]["filter"].is_null(), "{group} filter");
            assert_eq!(g["options"]["skip"], 0, "{group} skip");
        }
        assert_eq!(style["heightmap"]["groups"]["oceanHeights"]["options"]["scheme"],
            "#c8e6eb,#82d2f5,#0a91eb");
        assert_eq!(style["ocean"]["groups"]["base"]["attrs"]["fill"], "#0a91eb");
        assert_eq!(style["ocean"]["options"]["bands"]["render"], false);
        assert_eq!(style["texture"]["attrs"]["opacity"], 0);
        let layers: serde_json::Value =
            serde_json::from_str(lines[grid + 44]).unwrap();
        let active: Vec<&str> = layers["active"].as_array().unwrap()
            .iter().filter_map(|v| v.as_str()).collect();
        for name in ["ocean", "landmass", "heightmap", "coastline"] {
            assert!(active.contains(&name), "layer {name} active");
        }
        assert!(text.contains("id=\"compass\" data-layer=\"compass\" style=\"display: none;\" opacity=\"0.5\" filter=\"url(#filter-sepia)\""),
            "compass sepia untouched by scoped patch");
        assert!(text.contains("id=\"religions\" data-layer=\"religions\" style=\"display: none;\" opacity=\"0.7\""),
            "religions opacity untouched");
        let settings: serde_json::Value =
            serde_json::from_str(lines[1]).unwrap();
        assert_eq!(settings["style"]["preset"], "default",
            "ancient preset cleared so Azgaar cannot re-apply sepia");
        // Untouched map: style/layers/settings bytes preserved.
        let plain = MapData::load(std::path::Path::new("assets/ARE.map")).unwrap();
        let out2 = std::env::temp_dir().join("fantasy-generator-untouched-test.map");
        plain.save(&out2).unwrap();
        let orig = std::fs::read_to_string("assets/ARE.map").unwrap();
        let saved = std::fs::read_to_string(&out2).unwrap();
        let (ol, sl): (Vec<&str>, Vec<&str>) =
            (orig.lines().collect(), saved.lines().collect());
        let g = ol.iter().position(|l| l.starts_with("{\"spacing\"")).unwrap();
        assert!(sl[1].contains("\"preset\":\"ancient\""), "preset untouched");
        assert_eq!(ol[g + 42], sl[g + 42], "style untouched");
        assert_eq!(ol[g + 44], sl[g + 44], "layers untouched");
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
            // Globe skips all-water patch tris (ocean disc shows
            // through), so it legitimately has fewer.
            let min = if mode == Mode3d::Globe { 400 } else { 1000 };
            assert!(scene.tris.len() > min, "{mode:?} tris {}", scene.tris.len());
            assert!(!scene.readout.is_empty());
            let img = render_scene_png(&map, Layers::default(), &view, 450, 350);
            assert_eq!(img.width(), 450);
        }
        // Globe orbited to the far side: patch triangles, lines
        // and dots are culled, only the Earth disc remains.
        let far = View3d { mode: Mode3d::Globe,
            yaw: std::f64::consts::PI - 0.5, ..Default::default() };
        let s = build_scene(&map, Layers::default(), &far, 900.0, 700.0);
        // Disc rings+atmosphere only (~5.9k tris); patch culled.
        // Graticule of the visible hemisphere remains, dots gone.
        assert!(s.tris.len() < 8000, "far globe tris {}", s.tris.len());
        assert!(s.dots.is_empty(), "far globe dots {}", s.dots.len());
        assert!(s.readout.contains("12,742") && s.readout.contains("40,075"));
        assert!(s.scale_bar.1 > 50.0 && s.scale_bar.2.contains("km"));
        let near = View3d { mode: Mode3d::Globe, ..Default::default() };
        let s = build_scene(&map, Layers::default(), &near, 900.0, 700.0);
        assert!(s.tris.len() > 5000 && !s.lines.is_empty());
        assert!(s.dots.is_empty(), "planet zoom hides capital dots");
        let zoomed = View3d { mode: Mode3d::Globe, zoom: 7.0, ..Default::default() };
        let s = build_scene(&map, Layers::default(), &zoomed, 900.0, 700.0);
        assert!(!s.dots.is_empty(), "zoomed globe shows capitals");
        assert!(s.lines.windows(2).all(|w| w[0].depth <= w[1].depth + 1e-9));
        assert!(s.dots.windows(2).all(|w| w[0].depth <= w[1].depth + 1e-9));
        // Limb orbit (yaw ~90 deg): partial patch, finite scene.
        let limb = View3d { mode: Mode3d::Globe,
            yaw: std::f64::consts::FRAC_PI_2 - 0.5, ..Default::default() };
        let s = build_scene(&map, Layers::default(), &limb, 900.0, 700.0);
        assert!(s.tris.len() > 7000 && s.tris.len() < 45000,
            "limb tris {}", s.tris.len());
        assert!(s.tris.iter().all(|t| t.pts.iter()
            .all(|p| p.0.is_finite() && p.1.is_finite())));
        // Cached grid re-orbited == fresh build (pass 22 split):
        // no double rotation on the globe, same tris/readout.
        for mode in [Mode3d::Atlas, Mode3d::Globe] {
            let v1 = View3d { mode, ..Default::default() };
            let grid = sample_grid(&map, Layers::default(), &v1);
            let v2 = View3d { mode, yaw: 0.7, pitch: 0.6, zoom: 1.4,
                exaggeration: 40.0, ..Default::default() };
            let cached = build_scene_with_grid(&map, Layers::default(), &v2, 900.0, 700.0, &grid);
            let fresh = build_scene(&map, Layers::default(), &v2, 900.0, 700.0);
            assert_eq!(cached.tris.len(), fresh.tris.len(), "{mode:?} tris");
            assert_eq!(cached.lines.len(), fresh.lines.len(), "{mode:?} lines");
            assert_eq!(cached.dots.len(), fresh.dots.len(), "{mode:?} dots");
            assert_eq!(cached.readout, fresh.readout);
            for (a, b) in cached.tris.iter().zip(&fresh.tris) {
                assert_eq!(a.color, b.color);
                for (pa, pb) in a.pts.iter().zip(&b.pts) {
                    assert!((pa.0 - pb.0).abs() < 1e-9 && (pa.1 - pb.1).abs() < 1e-9);
                }
            }
        }
        // Decor in 3D (pass 28): atlas + zoomed globe show it,
        // layer off / planet zoom / far side hide it.
        let mut dmap = MapData::load(std::path::Path::new("assets/ARE.map")).unwrap();
        dmap.decor = vec![crate::icons::PlacedIcon { id: 7,
            kind: crate::icons::IconKind::Dragon, x: 480.0, y: 720.0, size: 64.0 }];
        let atlas = build_scene(&dmap, Layers::default(), &View3d::default(), 900.0, 700.0);
        assert_eq!(atlas.decor.len(), 1, "atlas decor");
        assert!(atlas.decor[0].size_px >= 12.0);
        let mut off = Layers::default(); off.decor = false;
        assert!(build_scene(&dmap, off, &View3d::default(), 900.0, 700.0).decor.is_empty());
        let gz = View3d { mode: Mode3d::Globe, zoom: 7.0, ..Default::default() };
        assert_eq!(build_scene(&dmap, Layers::default(), &gz, 900.0, 700.0).decor.len(), 1);
        let gp = View3d { mode: Mode3d::Globe, ..Default::default() };
        assert!(build_scene(&dmap, Layers::default(), &gp, 900.0, 700.0).decor.is_empty(),
            "planet zoom hides decor");
        // Exact disc latitude (pass 28): centre = patch centre,
        // roundtrip lat/lon -> disc -> lat/lon under orbit.
        let (lat, lon) = disc_latlon(&map, &gp, 0.0, 0.0).unwrap();
        assert!((lat - 46.4).abs() < 1.0 && (lon - 3.5).abs() < 1.0, "{lat} {lon}");
        for (yaw, pitch) in [(-0.5, 0.95), (0.4, 0.6), (-1.2, 1.3)] {
            let v = View3d { mode: Mode3d::Globe, yaw, pitch, ..Default::default() };
            for (la, lo) in [(46.4, 3.5), (23.0, 3.5), (0.0, 20.0), (65.0, -10.0)] {
                let p = globe_view(globe_point_latlon(&map, la, lo, 0.0), &v);
                let c = globe_view([0.0, 0.0, -6371.0], &v);
                let (dx, dy) = ((p[0] - c[0]) / 6371.0, (p[1] - c[1]) / 6371.0);
                if dx * dx + dy * dy > 0.98 || p[2] + 6371.0 <= 0.0 { continue; }
                let (la2, lo2) = disc_latlon(&map, &v, dx, dy).unwrap();
                assert!((la2 - la).abs() < 0.05 && (lo2 - lo).abs() < 0.05,
                    "yaw{yaw} pitch{pitch} {la},{lo} -> {la2},{lo2}");
            }
        }
        assert!(disc_latlon(&map, &gp, 1.1, 0.0).is_none());
        // True scale relief must be tiny vs atlas.
        let true_view = View3d { mode: Mode3d::TrueScale, ..Default::default() };
        let s = build_scene(&map, Layers::default(), &true_view, 900.0, 700.0);
        assert!(s.readout.contains("true scale"));
    }

    #[test]
    fn globe_labels_decluttered_at_planet_zoom() {
        let map = MapData::load(std::path::Path::new("assets/ARE.map")).unwrap();
        let view = View3d { mode: Mode3d::Globe, ..Default::default() };
        let scene = build_scene(&map, Layers::default(), &view, 700.0, 700.0);
        // Corner lat/lon labels dropped at planet zoom.
        assert!(!scene.labels.iter().any(|(_, t)| t.contains("54°N")),
            "corner labels at planet zoom: {:?}", scene.labels);
        // No two label boxes overlap (estimated widths).
        for (i, (p, t)) in scene.labels.iter().enumerate() {
            for (q, u) in scene.labels.iter().skip(i + 1) {
                let (tw, uw) = (t.chars().count() as f64 * 7.0 + 8.0,
                                u.chars().count() as f64 * 7.0 + 8.0);
                assert!((p.0 - q.0).abs() >= (tw + uw) / 2.0
                    || (p.1 - q.1).abs() >= 18.0,
                    "labels overlap: {t:?} {p:?} vs {u:?} {q:?}");
            }
            assert!(p.0 > 0.0 && p.0 < 700.0 && p.1 > 0.0 && p.1 < 700.0);
        }
    }
}
