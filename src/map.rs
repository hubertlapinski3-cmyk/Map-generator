//! Azgaar `.map` parsing and pack-cell geometry reconstruction.
//!
//! Clean-room implementation written from the file format as observed in
//! Hubert's own ARE map files. A `.map` file does not store pack cell
//! points or neighbours; they are regenerated on load from the grid:
//! deep-ocean grid points are dropped, coastal pairs farther apart than
//! the grid spacing are split with a midpoint, and neighbours come from
//! the Delaunay triangulation (Voronoi adjacency) of the result.

use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

pub const SEA_LEVEL: f64 = 20.0;

#[derive(Debug)]
pub enum MapError {
    Io(std::io::Error),
    Format(String),
    Json(serde_json::Error),
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MapError::Io(e) => write!(f, "io error: {e}"),
            MapError::Format(m) => write!(f, "map format error: {m}"),
            MapError::Json(e) => write!(f, "json error: {e}"),
        }
    }
}
impl std::error::Error for MapError {}
impl From<std::io::Error> for MapError {
    fn from(e: std::io::Error) -> Self {
        MapError::Io(e)
    }
}
impl From<serde_json::Error> for MapError {
    fn from(e: serde_json::Error) -> Self {
        MapError::Json(e)
    }
}

pub type Result<T> = std::result::Result<T, MapError>;

#[derive(Clone, Debug, Default)]
pub struct State {
    pub id: u32,
    pub name: String,
    pub full_name: String,
    pub form_name: String,
    pub color: [u8; 3],
    pub capital_burg: u32,
    pub form: String,
    pub kind: String,
    pub expansionism: f64,
    pub removed: bool,
    /// Azgaar stores notes as a `note` field on the entity itself.
    pub note: String,
}

#[derive(Clone, Debug, Default)]
pub struct Burg {
    pub id: u32,
    pub name: String,
    pub cell: usize,
    pub x: f64,
    pub y: f64,
    pub state: u32,
    pub culture: u32,
    pub capital: bool,
    pub population: f64,
    pub group: String,
    pub removed: bool,
    pub note: String,
}

#[derive(Clone, Debug, Default)]
pub struct River {
    pub id: u32,
    pub name: String,
    pub cells: Vec<usize>,
    pub length: f64,
    pub parent: u32,
    pub basin: u32,
    pub removed: bool,
    /// Azgaar discharge (m3/s-ish) and mouth width; drive render width.
    pub discharge: f64,
    pub width: f64,
    pub group: String,
    pub kind: String,
    pub source: usize,
    pub mouth: usize,
    pub width_factor: f64,
    pub source_width: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Route {
    pub id: u32,
    pub group: String,
    pub name: String,
    pub points: Vec<(f64, f64)>,
    /// Azgaar route points are [x, y, cell]; cell per point, parallel.
    pub point_cells: Vec<usize>,
    pub feature: u32,
    pub length: f64,
    pub removed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Culture {
    pub id: u32,
    pub name: String,
    pub color: [u8; 3],
    pub kind: String,
    pub expansionism: f64,
    pub code: String,
    pub center: Option<usize>,
    pub base: String,
    pub origins: Vec<u32>,
    pub removed: bool,
}

/// Azgaar culture/state types (data/culture-types.ts).
pub const CULTURE_TYPES: [&str; 7] =
    ["Generic", "Hunting", "Highland", "River", "Lake", "Naval", "Nomadic"];
/// Azgaar STATE_FORMS (model/political/states-generator.ts), category -> formNames.
pub const STATE_FORMS: [(&str, &[&str]); 5] = [
    ("Monarchy", &["Beylik","Chiefdom","Despotate","Dominion","Duchy","Emirate","Empire","Horde","Grand Duchy","Heptarchy","Khaganate","Khanate","Kingdom","Marches","Paramount Chiefdom","Principality","Satrapy","Shogunate","Sultanate","Tsardom","Tribe","Ulus","Viceroyalty"]),
    ("Republic", &["Chancellery","City-state","Diarchy","Federation","Free City","Junta","Most Serene Republic","Oligarchy","Protectorate","Republic","Tetrarchy","Trade Company","Tribal Council","Triumvirate"]),
    ("Union", &["Clans Union","Confederacy","Confederation","Conglomerate","Commonwealth","League","Union","United Hordes","United Kingdom","United Provinces","United Republic","United States","United Tribes"]),
    ("Theocracy", &["Bishopric","Brotherhood","Caliphate","Diocese","Divine Duchy","Divine Grand Duchy","Divine Principality","Divine Kingdom","Divine Empire","Eparchy","Exarchate","Holy State","Imamah","Patriarchate","See","Shamanate","Thearchy","Theocracy","Priesthood"]),
    ("Anarchy", &["Commune","Community","Council","Free Territory","Tribes"]),
];
pub fn state_form_category(form_name: &str) -> Option<&'static str> {
    STATE_FORMS.iter().find(|(_, names)| names.contains(&form_name)).map(|(c, _)| *c)
}
pub const BURG_GROUPS: [&str; 9] = ["capital", "city", "town", "village", "hamlet", "fort", "monastery", "caravanserai", "trading_post"];
pub const ROUTE_GROUPS: [&str; 3] = ["roads", "trails", "searoutes"];
pub const RIVER_GROUPS: [&str; 3] = ["regular", "frozen", "lava"];

#[derive(Clone, Debug, Default)]
pub struct Province {
    pub id: u32,
    pub name: String,
    pub color: [u8; 3],
    pub state: u32,
    pub removed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Biome {
    pub id: u32,
    pub name: String,
    pub color: [u8; 3],
    /// Azgaar relief pool: (icon type, weight) + density.
    pub icons: Vec<(String, f64)>,
    pub icons_density: f64,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub x: f64,
    pub y: f64,
    pub grid: usize,
    pub height: f64,
    pub feature: u32,
    pub state: u32,
    pub culture: u32,
    pub biome: u32,
    pub province: u32,
    pub burg: u32,
    pub population: f64,
    /// Pack flux / river owner / confluence (Azgaar cells.fl/.r/.conf).
    pub flux: f64,
    pub river_owner: u32,
    pub confluence: f64,
    pub precip: f64,
    pub neighbors: Vec<usize>,
    /// Voronoi cell polygon (circumcentres of adjacent Delaunay triangles).
    pub polygon: Vec<(f64, f64)>,
}

impl Cell {
    pub fn is_land(&self) -> bool {
        self.height >= SEA_LEVEL
    }
}

/// World climate + coordinates (settings.geography / .climate,
/// the fields Azgaar's World editor writes).
#[derive(Clone, Debug, PartialEq)]
pub struct WorldSettings {
    pub map_size: f64,      // % of planet shown
    pub latitude: f64,      // % shift
    pub longitude: f64,     // % shift
    pub lat_n: f64, pub lat_s: f64, pub lon_w: f64, pub lon_e: f64,
    pub equator: f64, pub north_pole: f64, pub south_pole: f64, // °C
    pub precipitation: f64, // %
    pub winds: [f64; 6],    // degrees, Azgaar latitude bands
}
impl Default for WorldSettings {
    fn default() -> Self { Self { map_size: 8.0, latitude: 22.0, longitude: 49.0,
        lat_n: 53.6, lat_s: 39.2, lon_w: -1.3, lon_e: 8.3,
        equator: 39.0, north_pole: -20.0, south_pole: -17.0,
        precipitation: 58.0, winds: [225.0, 45.0, 225.0, 315.0, 135.0, 315.0] } }
}
impl WorldSettings {
    pub fn valid(&self) -> bool {
        [self.map_size, self.latitude, self.longitude, self.lat_n, self.lat_s,
         self.lon_w, self.lon_e, self.equator, self.north_pole, self.south_pole,
         self.precipitation].iter().all(|v| v.is_finite())
        && self.winds.iter().all(|v| v.is_finite())
        && (0.1..=100.0).contains(&self.map_size)
        && (-90.0..=90.0).contains(&self.lat_n) && (-90.0..=90.0).contains(&self.lat_s)
        && self.lat_n > self.lat_s
        && (-180.0..=180.0).contains(&self.lon_w) && (-180.0..=180.0).contains(&self.lon_e)
        && self.lon_e > self.lon_w
        && (-80.0..=80.0).contains(&self.equator)
        && (-100.0..=60.0).contains(&self.north_pole)
        && (-100.0..=60.0).contains(&self.south_pole)
        && (0.0..=500.0).contains(&self.precipitation)
        && (0.0..=100.0).contains(&self.latitude)
        && (0.0..=100.0).contains(&self.longitude)
        && self.winds.iter().all(|v| (0.0..=360.0).contains(v))
    }
    /// Latitude of a map y (top = lat_n).
    pub fn lat_at(&self, y: f64, height: f64) -> f64 {
        if height <= 0.0 { return self.lat_n; }
        self.lat_n - (y / height) * (self.lat_n - self.lat_s)
    }
    pub fn lon_at(&self, x: f64, width: f64) -> f64 {
        if width <= 0.0 { return self.lon_w; }
        self.lon_w + (x / width) * (self.lon_e - self.lon_w)
    }
}

/// Exact, index-preserving map transforms (Azgaar's Transform tool
/// resamples destructively; these keep every cell/entity index).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform { FlipH, FlipV, Rotate90, Rotate180, Rotate270 }
impl Transform {
    pub fn label(&self) -> &'static str {
        match self { Self::FlipH => "Flip horizontally", Self::FlipV => "Flip vertically",
            Self::Rotate90 => "Rotate 90°", Self::Rotate180 => "Rotate 180°", Self::Rotate270 => "Rotate 270°" }
    }
    fn swaps_axes(&self) -> bool { matches!(self, Self::Rotate90 | Self::Rotate270) }
    /// Transform a direction angle in degrees (winds, regiments).
    fn angle(&self, a: f64) -> f64 {
        let v = match self {
            Self::FlipH => 360.0 - a,
            Self::FlipV => 180.0 - a,
            Self::Rotate90 => a + 90.0,
            Self::Rotate180 => a + 180.0,
            Self::Rotate270 => a + 270.0,
        };
        v.rem_euclid(360.0)
    }
    fn apply(&self, x: f64, y: f64, w: f64, h: f64) -> (f64, f64) {
        match self {
            Self::FlipH => (w - x, y),
            Self::FlipV => (x, h - y),
            Self::Rotate90 => (h - y, x),
            Self::Rotate180 => (w - x, h - y),
            Self::Rotate270 => (y, w - x),
        }
    }
}

/// Creator brush modes (pass 33).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatorMode { SetLevel, Raise, Lower, Flatten, Smooth, LassoFill, Erase }
impl CreatorMode {
    pub fn label(self) -> &'static str {
        match self { Self::SetLevel => "Set level", Self::Raise => "Raise",
            Self::Lower => "Lower", Self::Flatten => "Flatten", Self::Smooth => "Smooth",
            Self::LassoFill => "Lasso fill", Self::Erase => "Erase to sea" }
    }
}

#[derive(Clone, Debug)]
pub struct MapData {
    pub name: String,
    pub version: String,
    pub width: f64,
    pub height: f64,
    pub seed: String,
    pub spacing: f64,
    pub states: Vec<State>,
    pub burgs: Vec<Burg>,
    pub cultures: Vec<Culture>,
    pub provinces: Vec<Province>,
    pub biomes: Vec<Biome>,
    pub distance_scale: f64,
    pub distance_unit: String,
    /// Per-group label style, parsed from / saved to the Azgaar
    /// style record (labels.groups.*.attrs).
    pub label_style: crate::render::LabelStyle,
    label_style_orig: crate::render::LabelStyle,
    /// Relief scatter multipliers, parsed from / saved to the
    /// style record relief.options (Azgaar density 0.4 / size 0.7
    /// = FG 1.0 / 1.0).
    pub relief_density: f64,
    pub relief_size: f64,
    relief_orig: (f64, f64),
    /// On save, rewrite the Azgaar relief record (grid+43) from
    /// FG's derived icons instead of preserving the stored one.
    pub relief_regenerate: bool,
    /// Icons in the stored relief record as loaded.
    pub relief_stored_count: usize,
    /// Azgaar state-label mode (settings labels.groups[state].mode):
    /// "auto" shortens small kingdoms to name only in Azgaar
    /// (fit-state-label MIN_FULL_NAME_SIZE), "full" always shows
    /// fullName ("Kingdom of X"), "short" always name.
    pub kingdom_label_mode: String,
    kingdom_label_mode_orig: String,
    /// Topography palette index (render::PALETTES), parsed from /
    /// saved to the Azgaar heightmap custom scheme when changed.
    pub palette: usize,
    palette_orig: usize,
    palette_dirty: bool,
    /// Original font-size % of burg subgroups (city/village/…), so
    /// a town-scale edit preserves their ratios instead of
    /// flattening them to hard-coded baselines.
    label_subgroup_pct: Vec<(String, f64)>,
    label_style_dirty: bool,
    pub world: WorldSettings,
    world_dirty: bool,
    climate_applied_precip: f64,
    /// Geometry was transformed: pack feature outline vertices
    /// (triangle ordinals) must be recomputed on save.
    geometry_dirty: bool,
    pub rivers: Vec<River>,
    pub routes: Vec<Route>,
    /// FG-only decorative icons (pass 26): never written into
    /// the Azgaar .map (Hubert skipped markers); persisted by
    /// the app in a `.fg-decor.json` sidecar, drawn in exports.
    pub decor: Vec<crate::icons::PlacedIcon>,
    /// Sidecar existed but could not be fully read: app must not
    /// overwrite it on save (would destroy the unread icons).
    pub decor_sidecar_error: Option<String>,
    pub cells: Vec<Cell>,
    /// Raw file lines, kept so saving can rewrite only what changed.
    lines: Vec<String>,
    raw_states: Vec<Value>,
    raw_burgs: Vec<Value>,
    raw_cultures: Vec<Value>,
    raw_provinces: Vec<Value>,
    raw_rivers: Vec<Value>,
    raw_routes: Vec<Value>,
    grid_line: usize,
    pub feature_types: Vec<String>,
    rivers_line: usize,
    routes_line: usize,
    culture_line: usize,
    grid_heights: Vec<f64>,
    grid_temp: Vec<f64>,
    grid_prec: Vec<f64>,
    grid_boundary: Vec<(f64, f64)>,
    grid_points: Vec<(f64, f64)>,
    grid_h_line: usize,
    state_line: usize,
    states_line: usize,
    burgs_line: usize,
}

fn round2(v: f64) -> f64 { (v * 100.0).round() / 100.0 }

/// Unique temp path beside `path` (pid + counter + nanos):
/// concurrent saves/exports in one process never share a temp.
pub(crate) fn unique_temp_path(path: &std::path::Path, suffix: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos()).unwrap_or(0);
    let name = path.file_name().map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    path.with_file_name(format!(".{name}.fg-tmp-{}-{n}-{nanos}{suffix}",
        std::process::id()))
}
/// fsync a file then rename over `path`, then fsync the parent
/// directory (unix) so the rename itself survives a crash.
pub(crate) fn rename_fsync(tmp: &std::path::Path, path: &std::path::Path)
    -> std::io::Result<()> {
    std::fs::File::open(tmp)?.sync_all()?;
    std::fs::rename(tmp, path)?;
    #[cfg(unix)]
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = std::fs::File::open(parent).and_then(|d| d.sync_all());
    }
    Ok(())
}
/// Atomic durable write: unique temp (create_new, retry on the
/// vanishingly unlikely collision), write + fsync, rename,
/// parent-dir fsync. A crash never truncates the good file.
pub(crate) fn write_atomic_bytes(path: &std::path::Path, bytes: &[u8])
    -> std::io::Result<()> {
    use std::io::Write;
    for _ in 0..16 {
        let tmp = unique_temp_path(path, "");
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(mut f) => {
                let r = f.write_all(bytes).and_then(|()| f.sync_all());
                drop(f);
                return match r.and_then(|()| rename_fsync(&tmp, path)) {
                    Ok(()) => Ok(()),
                    Err(e) => { let _ = std::fs::remove_file(&tmp); Err(e) }
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists,
        "could not allocate a unique temp file"))
}

fn parse_hex_color(s: &str) -> [u8; 3] {
    // Byte-wise: slicing &str at fixed offsets panics on
    // multibyte input like "aééx" (6 bytes, split char).
    let h = s.trim_start_matches('#').as_bytes();
    if h.len() == 6 {
        let v = |i: usize| std::str::from_utf8(&h[i..i + 2]).ok()
            .and_then(|t| u8::from_str_radix(t, 16).ok()).unwrap_or(128);
        [v(0), v(2), v(4)]
    } else {
        [160, 160, 160]
    }
}

fn csv_f64(line: &str) -> Vec<f64> {
    if line.trim().is_empty() {
        return Vec::new();
    }
    line.split(',').map(|x| x.trim().parse().unwrap_or(0.0)).collect()
}

fn csv_u32(line: &str) -> Vec<u32> {
    csv_f64(line).into_iter().map(|x| x.max(0.0) as u32).collect()
}

/// Delaunay (Voronoi) neighbours of `points`, with `boundary` points added
/// so edge cells are flagged as border cells. Returns (neighbours, border).
fn circumcenter(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Option<(f64, f64)> {
    let d = 2.0 * (a.0 * (b.1 - c.1) + b.0 * (c.1 - a.1) + c.0 * (a.1 - b.1));
    if d.abs() < 1e-9 {
        return None;
    }
    let ux = ((a.0.powi(2) + a.1.powi(2)) * (b.1 - c.1)
        + (b.0.powi(2) + b.1.powi(2)) * (c.1 - a.1)
        + (c.0.powi(2) + c.1.powi(2)) * (a.1 - b.1))
        / d;
    let uy = ((a.0.powi(2) + a.1.powi(2)) * (c.0 - b.0)
        + (b.0.powi(2) + b.1.powi(2)) * (a.0 - c.0)
        + (c.0.powi(2) + c.1.powi(2)) * (b.0 - a.0))
        / d;
    Some((ux, uy))
}

fn voronoi_neighbors(
    points: &[(f64, f64)],
    boundary: &[(f64, f64)],
) -> (Vec<Vec<usize>>, Vec<bool>, Vec<Vec<(f64, f64)>>) {
    let all: Vec<(f64, f64)> = points.iter().chain(boundary.iter()).copied().collect();
    let tri = crate::delaunay_js::triangulate(&all);
    let n = points.len();
    let mut neigh: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut border = vec![false; n];
    let mut polygons: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n];
    for t in tri.triangles.chunks_exact(3) {
        let pts = [all[t[0]], all[t[1]], all[t[2]]];
        if let Some(cc) = circumcenter(pts[0], pts[1], pts[2]) {
            for &v in t {
                if v < n {
                    polygons[v].push(cc);
                }
            }
        }
    }
    // Neighbour order exactly as Azgaar's Voronoi cells.c
    // (edgesAroundPoint): split-midpoint order depends on it, and
    // pack point order drives Delaunay triangle numbering.
    let next_halfedge = |e: usize| if e % 3 == 2 { e - 2 } else { e + 1 };
    let mut seen = vec![false; n];
    for e in 0..tri.triangles.len() {
        let p = tri.triangles[next_halfedge(e)];
        if p >= n || seen[p] { continue; }
        seen[p] = true;
        let mut edges = Vec::new();
        let mut incoming = e as i64;
        loop {
            edges.push(incoming as usize);
            let outgoing = next_halfedge(incoming as usize);
            incoming = tri.halfedges[outgoing];
            if incoming == -1 || incoming as usize == e || edges.len() >= 20 { break; }
        }
        let c: Vec<usize> = edges.iter().map(|&e| tri.triangles[e])
            .filter(|&c| c < n).collect();
        border[p] = edges.len() > c.len();
        neigh[p] = c;
    }
    for (i, poly) in polygons.iter_mut().enumerate() {
        let (cx, cy) = points[i];
        poly.sort_by(|a, b| {
            (a.1 - cy)
                .atan2(a.0 - cx)
                .partial_cmp(&(b.1 - cy).atan2(b.0 - cx))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        poly.dedup_by(|a, b| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01);
    }
    (
        neigh.into_iter().map(|s| s.into_iter().collect()).collect(),
        border,
        polygons,
    )
}

/// What a crop/resample kept (for GUI/CLI status + tests).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SubmapReport {
    pub width: f64, pub height: f64,
    pub cells: usize, pub land: usize,
    pub states: usize, pub burgs: usize, pub cultures: usize,
    pub provinces: usize, pub rivers: usize, pub routes: usize,
    pub founded_capitals: usize,
}
impl SubmapReport {
    pub fn summary(&self) -> String {
        format!("{:.0}×{:.0}, {} cells ({} land), {} kingdoms, {} towns, {} cultures, {} provinces, {} rivers, {} routes{}",
            self.width, self.height, self.cells, self.land, self.states,
            self.burgs, self.cultures, self.provinces, self.rivers, self.routes,
            if self.founded_capitals > 0 {
                format!(", {} founded capital(s)", self.founded_capitals)
            } else { String::new() })
    }
}

impl MapData {
    pub fn load(path: &Path) -> Result<MapData> {
        let text = std::fs::read_to_string(path)?;
        let mut map = Self::parse(&text)?;
        // FG decor sidecar (pass 26): CLI exports inherit it too.
        // Missing = none; broken = recorded, never bricks the map.
        let side = crate::icons::sidecar_path(path);
        if let Ok(text) = std::fs::read_to_string(&side) {
            match crate::icons::decor_from_json(&text, map.width, map.height) {
                Ok((icons, 0)) => map.decor = icons,
                Ok((icons, skipped)) => {
                    map.decor = icons;
                    map.decor_sidecar_error = Some(format!(
                        "{skipped} icon(s) in {} use unknown kinds (newer FG?)",
                        side.display()));
                }
                Err(e) => map.decor_sidecar_error = Some(e),
            }
        }
        Ok(map)
    }

    pub fn parse(text: &str) -> Result<MapData> {
        // Windows editors / Azgaar exports may carry a BOM.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
        if lines.len() < 10 {
            return Err(MapError::Format("file too short".into()));
        }
        // Header: version|note|date|seed|width|height|id
        let header: Vec<&str> = lines[0].split('|').collect();
        let version = header.first().copied().unwrap_or("").to_string();
        let seed = header.get(3).copied().unwrap_or("").to_string();
        let dim = |i: usize, fb: f64| header.get(i)
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v > 0.0 && *v <= 100_000.0).unwrap_or(fb);
        let width = dim(4, 960.0);
        let height = dim(5, 1440.0);

        // Settings JSON is record 1; the world name lives in lore.name.
        let settings: Value = serde_json::from_str(&lines[1])?;
        let name = settings
            .pointer("/lore/name")
            .and_then(|v| v.as_str())
            .unwrap_or("Unnamed")
            .to_string();

        // The grid record is the first line starting with {"spacing"
        // (everything before it after settings is the stored SVG).
        let grid_line = lines
            .iter()
            .position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\""))
            .ok_or_else(|| MapError::Format("grid record not found".into()))?;
        let at = |offset: usize| -> Result<&str> {
            lines
                .get(grid_line + offset)
                .map(|s| s.as_str())
                .ok_or_else(|| MapError::Format(format!("record +{offset} missing")))
        };

        let grid: Value = serde_json::from_str(at(0)?)?;
        let spacing = grid["spacing"].as_f64()
            .filter(|v| v.is_finite() && *v > 0.0 && *v <= 10_000.0).unwrap_or(10.0);
        let points: Vec<(f64, f64)> = grid["points"]
            .as_array()
            .ok_or_else(|| MapError::Format("grid points missing".into()))?
            .iter()
            .filter_map(|p| Some((p[0].as_f64()?, p[1].as_f64()?)))
            .collect();
        if points.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
            return Err(MapError::Format("grid points not finite".into()));
        }
        let boundary: Vec<(f64, f64)> = grid["boundary"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| Some((p[0].as_f64()?, p[1].as_f64()?)))
                    .collect()
            })
            .unwrap_or_default();
        let grid_features = grid["features"].as_array().cloned().unwrap_or_default();

        // Grid cell arrays.
        let grid_h = csv_f64(at(1)?);
        let grid_f = csv_f64(at(3)?);
        let grid_t = csv_f64(at(4)?);
        if grid_f.len() != points.len() || grid_t.len() != points.len() {
            return Err(MapError::Format("grid feature/type array length mismatch".into()));
        }
        if grid_h.len() != points.len() {
            return Err(MapError::Format(format!(
                "grid height array {} != points {}",
                grid_h.len(),
                points.len()
            )));
        }

        // Entities.
        let raw_cultures = json_array(at(7)?)?;
        let cultures = parse_cultures(at(7)?)?;
        let raw_provinces = json_array(at(24).unwrap_or("[0]"))?;
        let provinces = parse_provinces(at(24).unwrap_or("[0]"))?;
        let biomes = parse_biomes(lines.get(3).map(|s| s.as_str()).unwrap_or("[]"));
        let world = {
            let d = WorldSettings::default();
            let g = |ptr: &str, fb: f64| settings.pointer(ptr).and_then(|v| v.as_f64()).unwrap_or(fb);
            let mut winds = d.winds;
            if let Some(a) = settings.pointer("/climate/winds").and_then(|v| v.as_array()) {
                for (i, w) in a.iter().take(6).enumerate() {
                    if let Some(v) = w.as_f64() { winds[i] = v; }
                }
            }
            WorldSettings {
                map_size: g("/geography/mapSize", d.map_size),
                latitude: g("/geography/latitude", d.latitude),
                longitude: g("/geography/longitude", d.longitude),
                lat_n: g("/geography/coordinates/latN", d.lat_n),
                lat_s: g("/geography/coordinates/latS", d.lat_s),
                lon_w: g("/geography/coordinates/lonW", d.lon_w),
                lon_e: g("/geography/coordinates/lonE", d.lon_e),
                equator: g("/climate/temperature/equator", d.equator),
                north_pole: g("/climate/temperature/northPole", d.north_pole),
                south_pole: g("/climate/temperature/southPole", d.south_pole),
                precipitation: g("/climate/precipitation", d.precipitation),
                winds,
            }
        };
        let grid_prec_all = csv_f64(at(2).unwrap_or(""));
        let grid_temp_all = csv_f64(at(5).unwrap_or(""));
        let distance_scale = settings.pointer("/units/distance/scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
        let distance_unit = settings.pointer("/units/distance/unit").and_then(|v| v.as_str()).unwrap_or("km").to_string();
        let label_style = parse_label_style(lines.get(grid_line + 42).map(|s| s.as_str()));
        let (relief_density, relief_size) = parse_relief_options(
            lines.get(grid_line + 42).map(|s| s.as_str()));
        let kingdom_label_mode = settings.pointer("/labels/groups")
            .and_then(|v| v.as_array())
            .and_then(|a| a.iter().find(|g| g["type"] == "state" || g["name"] == "state"))
            .and_then(|g| g["mode"].as_str())
            .filter(|m| matches!(*m, "auto" | "short" | "full"))
            .unwrap_or("auto").to_string();
        let (palette, palette_orig) = parse_palette(lines.get(grid_line + 42).map(|s| s.as_str()));
        let relief_stored_count = lines.get(grid_line + 43)
            .and_then(|l| serde_json::from_str::<Value>(l).ok())
            .and_then(|v| v.as_array().map(|a| a.len())).unwrap_or(0);
        let label_subgroup_pct = parse_label_subgroup_pct(lines.get(grid_line + 42).map(|s| s.as_str()));
        let raw_states = json_array(at(8)?)?;
        let raw_burgs = json_array(at(9)?)?;
        let states = parse_states(at(8)?)?;
        let burgs = parse_burgs(at(9)?)?;
        let raw_rivers = json_array(at(26).unwrap_or("[]"))?;
        let raw_routes = json_array(at(31).unwrap_or("[]"))?;
        let rivers = parse_rivers(at(26).unwrap_or("[]"))?;
        let routes = parse_routes(at(31).unwrap_or("[]"))?;

        // Pack cell arrays.
        let biome = csv_u32(at(10)?);
        let burg_arr = csv_u32(at(11)?);
        let culture_arr = csv_u32(at(13)?);
        let pop = csv_f64(at(15)?);
        let conf_arr = csv_f64(at(12).unwrap_or(""));
        let prec_arr = csv_f64(at(2).unwrap_or(""));
        let flux_arr = csv_f64(at(14).unwrap_or(""));
        let river_arr = csv_u32(at(16).unwrap_or(""));
        let state_arr = csv_u32(at(19)?);
        let province_arr = csv_u32(at(21).unwrap_or(""));

        // Reconstruct pack cells from the grid (see module docs).
        let (grid_neigh, grid_border, _) = voronoi_neighbors(&points, &boundary);
        let split2 = spacing * spacing;
        let mut cells: Vec<Cell> = Vec::new();
        for i in 0..points.len() {
            let (h, t) = (grid_h[i], grid_t.get(i).copied().unwrap_or(0.0));
            if h < SEA_LEVEL && t != -1.0 && t != -2.0 {
                continue; // deep ocean
            }
            if t == -2.0 {
                let feat = grid_features.get(grid_f[i] as usize);
                let is_lake = feat.and_then(|f| f["type"].as_str()) == Some("lake");
                if i % 4 == 0 || is_lake {
                    continue;
                }
            }
            let (x, y) = points[i];
            cells.push(Cell {
                x,
                y,
                grid: i,
                height: h,
                feature: grid_f[i].max(0.0) as u32,
                state: 0,
                culture: 0,
                biome: 0,
                province: 0,
                burg: 0,
                population: 0.0,
                flux: 0.0,
                river_owner: 0,
                confluence: 0.0,
                precip: 0.0,
                neighbors: Vec::new(),
                polygon: Vec::new(),
            });
            // Split coastal pairs farther apart than the spacing.
            if (t == 1.0 || t == -1.0) && !grid_border[i] {
                for &e in &grid_neigh[i] {
                    if i > e || grid_t.get(e).copied().unwrap_or(0.0) != t {
                        continue;
                    }
                    let (ex, ey) = points[e];
                    if (y - ey).powi(2) + (x - ex).powi(2) < split2 {
                        continue;
                    }
                    cells.push(Cell {
                        x: ((x + ex) / 2.0 * 10.0).round() / 10.0,
                        y: ((y + ey) / 2.0 * 10.0).round() / 10.0,
                        grid: i,
                        height: h,
                        feature: grid_f[i].max(0.0) as u32,
                        state: 0,
                        culture: 0,
                        biome: 0,
                        province: 0,
                        burg: 0,
                        population: 0.0,
                        flux: 0.0,
                        river_owner: 0,
                        confluence: 0.0,
                        precip: 0.0,
                        neighbors: Vec::new(),
                        polygon: Vec::new(),
                    });
                }
            }
        }

        if cells.len() != state_arr.len() {
            return Err(MapError::Format(format!(
                "reconstructed {} pack cells, file has {} state entries",
                cells.len(),
                state_arr.len()
            )));
        }
        let pts: Vec<(f64, f64)> = cells.iter().map(|c| (c.x, c.y)).collect();
        let (neigh, _, polygons) = voronoi_neighbors(&pts, &boundary);
        for (i, cell) in cells.iter_mut().enumerate() {
            cell.state = state_arr[i];
            cell.biome = biome.get(i).copied().unwrap_or(0);
            cell.province = province_arr.get(i).copied().unwrap_or(0);
            cell.burg = burg_arr.get(i).copied().unwrap_or(0);
            cell.culture = culture_arr.get(i).copied().unwrap_or(0);
            cell.population = pop.get(i).copied().unwrap_or(0.0);
            cell.confluence = conf_arr.get(i).copied().unwrap_or(0.0);
            cell.flux = flux_arr.get(i).copied().unwrap_or(0.0);
            cell.river_owner = river_arr.get(i).copied().unwrap_or(0);
            cell.precip = prec_arr.get(cell.grid).copied().unwrap_or(0.0);
            cell.neighbors = neigh[i].clone();
            cell.polygon = polygons[i].clone();
        }

        let mut map = MapData {
            name,
            version,
            width,
            height,
            seed,
            spacing,
            states,
            burgs,
            cultures,
            provinces,
            biomes,
            distance_scale,
            distance_unit,
            label_style,
            label_style_orig: label_style,
            relief_density,
            relief_size,
            relief_orig: (relief_density, relief_size),
            relief_regenerate: false,
            relief_stored_count,
            kingdom_label_mode: kingdom_label_mode.clone(),
            kingdom_label_mode_orig: kingdom_label_mode,
            palette,
            palette_orig,
            palette_dirty: false,
            label_subgroup_pct,
            label_style_dirty: false,
            world: world.clone(),
            world_dirty: false,
            climate_applied_precip: world.precipitation,
            geometry_dirty: false,
            rivers,
            routes,
            decor: Vec::new(),
            decor_sidecar_error: None,
            cells,
            raw_states,
            raw_burgs,
            raw_cultures,
            raw_provinces,
            raw_rivers,
            raw_routes,
            grid_line,
            feature_types: json_array(at(6).unwrap_or("[]")).map(|a| a.iter()
                .map(|f| f["type"].as_str().unwrap_or("").to_string()).collect())
                .unwrap_or_default(),
            rivers_line: grid_line + 26,
            routes_line: grid_line + 31,
            culture_line: grid_line + 13,
            grid_heights: grid_h,
            grid_temp: if grid_temp_all.len() == points.len() { grid_temp_all } else { vec![10.0; points.len()] },
            grid_prec: if grid_prec_all.len() == points.len() { grid_prec_all } else { vec![4.0; points.len()] },
            grid_boundary: boundary,
            grid_points: points,
            grid_h_line: grid_line + 1,
            state_line: grid_line + 19,
            states_line: grid_line + 8,
            burgs_line: grid_line + 9,
            lines,
        };
        // Repair legacy desync instead of bricking save: dead/mismatched
        // province refs cleared, marine biome on land -> commonest land biome.
        map.reconcile_provinces();
        if !map.biomes.is_empty() {
            let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
            for c in map.cells.iter().filter(|c| c.is_land() && c.biome != 0) {
                *counts.entry(c.biome).or_default() += 1;
            }
            let fallback = counts.iter().max_by_key(|(_, &n)| n).map(|(&b, _)| b)
                .unwrap_or_else(|| map.biomes.iter().find(|b| b.id != 0).map(|b| b.id).unwrap_or(0));
            if fallback != 0 {
                for c in &mut map.cells {
                    if c.is_land() && c.biome == 0 { c.biome = fallback; }
                }
            }
        }
        Ok(map)
    }

    pub fn active_states(&self) -> impl Iterator<Item = &State> {
        self.states.iter().filter(|s| s.id != 0 && !s.removed)
    }

    pub fn active_burgs(&self) -> impl Iterator<Item = &Burg> {
        self.burgs.iter().filter(|b| b.id != 0 && !b.removed)
    }

    pub fn capitals(&self) -> Vec<&Burg> {
        let mut caps: Vec<&Burg> = self.active_burgs().filter(|b| b.capital).collect();
        caps.sort_by(|a, b| a.name.cmp(&b.name));
        caps
    }

    pub fn land_cells(&self) -> usize {
        self.cells.iter().filter(|c| c.is_land()).count()
    }

    /// Town and cell counts per state id.
    pub fn state_stats(&self) -> BTreeMap<u32, (usize, usize)> {
        let mut stats: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
        for c in &self.cells {
            if c.is_land() && c.state != 0 {
                stats.entry(c.state).or_default().0 += 1;
            }
        }
        for b in self.active_burgs() {
            stats.entry(b.state).or_default().1 += 1;
        }
        stats
    }

    /// Connected components of a state's land cells (1 = one territory).
    pub fn state_components(&self, state_id: u32) -> usize {
        let mine: std::collections::HashSet<usize> = self
            .cells
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_land() && c.state == state_id)
            .map(|(i, _)| i)
            .collect();
        let mut seen = std::collections::HashSet::new();
        let mut components = 0;
        for &start in &mine {
            if seen.contains(&start) {
                continue;
            }
            components += 1;
            let mut stack = vec![start];
            seen.insert(start);
            while let Some(u) = stack.pop() {
                for &v in &self.cells[u].neighbors {
                    if mine.contains(&v) && seen.insert(v) {
                        stack.push(v);
                    }
                }
            }
        }
        components
    }


    pub fn state_is_active(&self, id: u32) -> bool {
        id == 0 || self.states.iter().any(|s| s.id == id && !s.removed)
    }
    pub fn culture_is_active(&self, id: u32) -> bool {
        id == 0 || self.cultures.iter().any(|c| c.id == id && !c.removed)
    }
    /// Invariant: every active kingdom with towns has exactly one capital,
    /// and it sits in that kingdom. Called after every territory/burg edit.
    pub fn reconcile_capitals(&mut self) {
        self.sync_burg_states();
        let state_ids: Vec<u32> = self.active_states().map(|s| s.id).collect();
        for sid in state_ids {
            let towns: Vec<(u32, f64, bool)> = self.burgs.iter()
                .filter(|b| b.id != 0 && !b.removed && b.state == sid)
                .map(|b| (b.id, b.population, b.capital)).collect();
            if towns.is_empty() {
                if let Some(s) = self.states.iter_mut().find(|s| s.id == sid) { s.capital_burg = 0; }
                continue;
            }
            let claimed = self.states.iter().find(|s| s.id == sid).map(|s| s.capital_burg).unwrap_or(0);
            let keep = towns.iter().find(|(id, _, cap)| *cap && *id == claimed)
                .or_else(|| towns.iter().filter(|(_, _, cap)| *cap)
                    .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()))
                .or_else(|| towns.iter().max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()))
                .map(|(id, _, _)| *id).unwrap_or(0);
            for b in &mut self.burgs {
                if b.state == sid && b.id != 0 && !b.removed { b.capital = b.id == keep; }
            }
            if let Some(s) = self.states.iter_mut().find(|s| s.id == sid) { s.capital_burg = keep; }
        }
        for b in &mut self.burgs {
            if b.state == 0 { b.capital = false; }
            // Group mirrors capital status in memory too, so exports
            // and the GUI combo never lie between edit and save.
            if b.capital { b.group = "capital".into(); }
            else if b.group == "capital" || b.group.is_empty() { b.group = "town".into(); }
        }
    }
    /// Referential-integrity check used before writing a save.
    pub fn integrity_error(&self) -> Option<String> {
        for c in &self.cells {
            if !self.state_is_active(c.state) { return Some(format!("cell points at removed kingdom {}", c.state)); }
            if !self.culture_is_active(c.culture) { return Some(format!("cell points at removed culture {}", c.culture)); }
            if c.province != 0 && !self.provinces.iter().any(|p| p.id == c.province && !p.removed
                && p.state == c.state && p.state != 0) {
                return Some(format!("cell province {} does not belong to its kingdom", c.province));
            }
            if c.is_land() && c.biome == 0 && !self.biomes.is_empty() {
                // Marine biome on land renders as ocean in Azgaar.
                return Some("land cell has marine biome".into());
            }
        }
        for b in self.active_burgs() {
            if !self.state_is_active(b.state) { return Some(format!("town {} in removed kingdom", b.name)); }
            if b.cell >= self.cells.len() { return Some(format!("town {} cell out of range", b.name)); }
        }
        for s in self.active_states() {
            let caps: Vec<_> = self.active_burgs().filter(|b| b.state == s.id && b.capital).collect();
            let towns = self.active_burgs().filter(|b| b.state == s.id).count();
            if towns > 0 && caps.len() != 1 { return Some(format!("kingdom {} has {} capitals", s.name, caps.len())); }
            if caps.len() == 1 && s.capital_burg != caps[0].id { return Some(format!("kingdom {} capital mismatch", s.name)); }
        }
        for b in self.active_burgs() {
            if !self.culture_is_active(b.culture) { return Some(format!("town {} in removed culture", b.name)); }
        }
        for r in self.active_rivers() {
            if r.cells.is_empty() || r.cells.iter().any(|&c| c >= self.cells.len()) {
                return Some(format!("river {} course invalid", r.name));
            }
        }
        for r in self.active_routes() {
            if r.points.len() < 2 || r.point_cells.len() != r.points.len()
                || r.point_cells.iter().any(|&c| c >= self.cells.len()) {
                return Some(format!("route {} points invalid", r.name));
            }
        }
        let alive: std::collections::HashSet<u32> = self.active_rivers().map(|r| r.id).collect();
        for r in self.active_rivers() {
            // Neighbour-contiguous, allowing the diagonal of a
            // cocircular quad: mirroring/rotating flips Delaunay
            // diagonals, so a course cell pair can stop being
            // neighbours while staying one cell apart.
            if r.cells.windows(2).any(|w| w[0] < self.cells.len() && w[1] < self.cells.len()
                && !self.cells[w[0]].neighbors.contains(&w[1])
                && (self.cells[w[0]].x - self.cells[w[1]].x).hypot(
                    self.cells[w[0]].y - self.cells[w[1]].y) > self.spacing * 1.9) {
                return Some(format!("river {} course not neighbour-contiguous", r.name));
            }
            let mut cur = r.parent;
            for _ in 0..=self.rivers.len() {
                if cur == 0 || cur == r.id { break; }
                cur = self.rivers.iter().find(|x| x.id == cur).map(|x| x.parent).unwrap_or(0);
                if cur == r.id && r.parent != r.id {
                    return Some(format!("river {} parent cycle", r.name));
                }
            }
            if r.parent != 0 && !alive.contains(&r.parent) {
                return Some(format!("river {} parent {} missing", r.name, r.parent));
            }
            if r.basin != 0 && !alive.contains(&r.basin) {
                return Some(format!("river {} basin {} missing", r.name, r.basin));
            }
        }
        None
    }

    /// Paint land cells within `radius` (map units) of (x, y) into a state.
    /// Returns how many cells changed.
    /// Province invariant: a cell's province must belong to the cell's
    /// kingdom. Repair after any territory change (and on load, so
    /// legacy desync is fixed instead of bricking save).
    pub fn reconcile_provinces(&mut self) {
        let owners: std::collections::HashMap<u32, u32> = self.provinces.iter()
            .filter(|p| !p.removed).map(|p| (p.id, p.state)).collect();
        for cell in &mut self.cells {
            if cell.province != 0 {
                match owners.get(&cell.province) {
                    Some(&owner) if owner == cell.state && owner != 0 => {}
                    _ => cell.province = 0,
                }
            }
        }
    }

    pub fn paint(&mut self, x: f64, y: f64, radius: f64, state_id: u32) -> usize {
        if !self.state_is_active(state_id) { return 0; }
        let mut changed = 0;
        for cell in &mut self.cells {
            if cell.is_land()
                && cell.state != state_id
                && (cell.x - x).powi(2) + (cell.y - y).powi(2) <= radius * radius
            {
                cell.state = state_id;
                changed += 1;
            }
        }
        if changed > 0 { self.reconcile_provinces(); self.reconcile_capitals(); }
        changed
    }

    /// Save back to `.map`, rewriting only the state array and the
    /// states/burgs JSON (names, burg state) inside the original lines.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(e) = self.integrity_error() {
            return Err(MapError::Format(format!("save aborted: {e}")));
        }
        let mut lines = self.lines.clone();
        // Editable title persists as lore.name in settings record.
        if lines.len() > 1 {
            if let Ok(mut settings) = serde_json::from_str::<Value>(&lines[1]) {
                let mut dirty = false;
                if settings.pointer("/lore/name").and_then(|v| v.as_str()) != Some(self.name.as_str()) {
                    settings["lore"]["name"] = Value::String(self.name.clone()); dirty = true;
                }
                if settings.pointer("/units/distance/scale").and_then(|v| v.as_f64()) != Some(self.distance_scale)
                    || settings.pointer("/units/distance/unit").and_then(|v| v.as_str()) != Some(self.distance_unit.as_str()) {
                    settings["units"]["distance"]["scale"] = Value::from(self.distance_scale);
                    settings["units"]["distance"]["unit"] = Value::String(self.distance_unit.clone());
                    dirty = true;
                }
                // World climate/coords (Azgaar World editor fields).
                let w = &self.world;
                let want = [
                    ("/geography/mapSize", w.map_size), ("/geography/latitude", w.latitude),
                    ("/geography/longitude", w.longitude),
                    ("/geography/coordinates/latN", w.lat_n), ("/geography/coordinates/latS", w.lat_s),
                    ("/geography/coordinates/lonW", w.lon_w), ("/geography/coordinates/lonE", w.lon_e),
                    ("/climate/temperature/equator", w.equator),
                    ("/climate/temperature/northPole", w.north_pole),
                    ("/climate/temperature/southPole", w.south_pole),
                    ("/climate/precipitation", w.precipitation),
                ];
                for (ptr, v) in want {
                    if (self.world_dirty || settings.pointer(ptr).is_some())
                        && settings.pointer(ptr).and_then(|x| x.as_f64()) != Some(v) {
                        let mut cur = &mut settings;
                        for key in ptr.trim_start_matches('/').split('/') {
                            if !cur[key].is_object() && !cur[key].is_number() {
                                cur[key] = serde_json::json!({});
                            }
                            cur = &mut cur[key];
                        }
                        *cur = Value::from(v);
                        dirty = true;
                    }
                }
                // Derived coordinate spans Azgaar also stores.
                for (ptr, v) in [("/geography/coordinates/latT", (w.lat_n - w.lat_s).abs()),
                                 ("/geography/coordinates/lonT", (w.lon_e - w.lon_w).abs())] {
                    if settings.pointer(ptr).and_then(|x| x.as_f64()).map(|x| (x - v).abs() > 0.051).unwrap_or(true) {
                        let mut cur = &mut settings;
                        for key in ptr.trim_start_matches('/').split('/') { cur = &mut cur[key]; }
                        *cur = Value::from((v * 10.0).round() / 10.0);
                        dirty = true;
                    }
                }
                let winds: Vec<Value> = w.winds.iter().map(|v| Value::from(*v)).collect();
                if (self.world_dirty || settings.pointer("/climate/winds").is_some())
                    && settings.pointer("/climate/winds") != Some(&Value::Array(winds.clone())) {
                    settings["climate"]["winds"] = Value::Array(winds);
                    dirty = true;
                }
                if self.kingdom_label_mode != self.kingdom_label_mode_orig {
                    if !settings["labels"].is_object() { settings["labels"] = serde_json::json!({}); }
                    if !settings["labels"]["groups"].is_array() {
                        settings["labels"]["groups"] = serde_json::json!([]);
                    }
                    if let Some(groups) = settings.pointer_mut("/labels/groups")
                        .and_then(|v| v.as_array_mut()) {
                        if !groups.iter().any(|g| g["type"] == "state" || g["name"] == "state") {
                            groups.push(serde_json::json!({"name":"state","type":"state","isDefault":true}));
                        }
                        if let Some(g) = groups.iter_mut().find(|g| g["type"] == "state" || g["name"] == "state") {
                            if self.kingdom_label_mode == "auto" {
                                if let Some(o) = g.as_object_mut() { o.remove("mode"); }
                            } else {
                                g["mode"] = Value::String(self.kingdom_label_mode.clone());
                            }
                            dirty = true;
                        }
                    }
                }
                if dirty { lines[1] = settings.to_string(); }
            }
        }
        // Label style -> Azgaar style record (grid+42,
        // labels.groups.*.attrs). Only when edited, so untouched
        // maps keep their exact style bytes.
        if self.label_style_dirty {
            let idx = self.grid_line + 42;
            if lines.len() <= idx { lines.resize(idx + 1, String::new()); }
            let mut style: Value = serde_json::from_str(&lines[idx])
                .unwrap_or_else(|_| Value::Object(Default::default()));
            if !style.is_object() { style = Value::Object(Default::default()); }
            if !style["labels"].is_object() { style["labels"] = serde_json::json!({}); }
            if !style["labels"]["groups"].is_object() {
                style["labels"]["groups"] = serde_json::json!({});
            }
            let ls = self.label_style;
            let orig = self.label_style_orig;
            let fmt_pct = |pct: f64| -> Value {
                Value::String(if (pct.fract()).abs() < 0.001 {
                    format!("{}%", pct as i64)
                } else {
                    format!("{}%", format!("{pct:.2}").trim_end_matches('0').trim_end_matches('.'))
                })
            };
            // Only changed fields of changed groups are written;
            // other CSS declarations and untouched groups survive.
            let write_group = |groups: &mut serde_json::Map<String, Value>,
                               group: &str, pct: Option<f64>,
                               g: crate::render::LabelGroupStyle,
                               o: crate::render::LabelGroupStyle,
                               create: bool| {
                if create && !groups.contains_key(group) {
                    groups.insert(group.to_string(), serde_json::json!({"attrs": {}}));
                }
                let Some(attrs) = groups.get_mut(group)
                    .and_then(|v| v.get_mut("attrs"))
                    .and_then(|v| v.as_object_mut()) else { return };
                if let Some(pct) = pct {
                    attrs.insert("font-size".into(), fmt_pct(pct));
                }
                if g.color != o.color {
                    attrs.insert("fill".into(), Value::String(format!(
                        "#{:02x}{:02x}{:02x}", g.color[0], g.color[1], g.color[2])));
                }
                if g.halo != o.halo || (g.halo && g.halo_color != o.halo_color) {
                    let existing = attrs.get("style").and_then(|v| v.as_str()).unwrap_or("");
                    let mut decls: Vec<String> = existing.split(';')
                        .map(|d| d.trim().to_string())
                        .filter(|d| !d.is_empty()
                            && !d.to_lowercase().starts_with("text-shadow"))
                        .collect();
                    if g.halo {
                        decls.insert(0, format!(
                            "text-shadow: #{:02x}{:02x}{:02x} 0px 0px 4px",
                            g.halo_color[0], g.halo_color[1], g.halo_color[2]));
                    }
                    attrs.insert("style".into(), Value::String(
                        if decls.is_empty() { String::new() }
                        else { format!("{};", decls.join("; ")) }));
                }
            };
            let groups = style["labels"]["groups"].as_object_mut().unwrap();
            for (group, base, g, o) in [
                ("state", 13.0, ls.kingdom, orig.kingdom),
                ("capital", 9.0, ls.capital, orig.capital),
                ("town", 5.0, ls.town, orig.town),
                ("river", 1.6, ls.river, orig.river),
                ("route", 1.6, ls.route, orig.route),
            ] {
                if g == o { continue; }
                let pct = (g.scale != o.scale).then_some(base * g.scale);
                write_group(groups, group, pct, g, o, true);
            }
            // Burg subgroups follow town style, preserving each
            // subgroup's original size ratio; absent groups stay absent.
            if ls.town != orig.town {
                for (group, orig_pct) in &self.label_subgroup_pct {
                    let pct = (ls.town.scale != orig.town.scale && orig.town.scale > 0.0)
                        .then_some(orig_pct * ls.town.scale / orig.town.scale);
                    write_group(groups, group, pct, ls.town, orig.town, false);
                }
            }
            lines[idx] = style.to_string();
        }
        // Topography palette -> Azgaar heightmap custom scheme
        // (land stops high->low, ocean shallow->deep), only when
        // explicitly picked so untouched maps keep their exact
        // style bytes. A picked palette must render close to exact
        // in Azgaar, so also clear what tinted it before (pass 18:
        // Wellington ocean came out taupe): the Ancient preset's
        // sepia filter on oceanHeights, blur + 0.7 opacity + skip 2
        // on landHeights, parchment ocean base / coastal bands /
        // pattern / antique texture underneath, and inactive
        // ocean/landmass/coastline layers.
        if self.palette_dirty {
            let idx = self.grid_line + 42;
            if lines.len() <= idx + 2 { lines.resize(idx + 3, String::new()); }
            let mut style: Value = serde_json::from_str(&lines[idx])
                .unwrap_or_else(|_| Value::Object(Default::default()));
            if !style.is_object() { style = Value::Object(Default::default()); }
            let pal = crate::render::palette(self.palette);
            let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
            let deep = pal.water_shallow_deep.last().copied().unwrap_or([90, 140, 190]);
            let shallow = pal.water_shallow_deep.first().copied().unwrap_or(deep);
            let lowland = pal.land_high_low.last().copied().unwrap_or([170, 195, 120]);
            for (group, scheme) in [
                ("landHeights", crate::render::palette_scheme_land(pal)),
                ("oceanHeights", crate::render::palette_scheme_water(pal)),
            ] {
                let g = &mut style["heightmap"]["groups"][group];
                g["options"]["scheme"] = Value::String(scheme);
                g["options"]["skip"] = 0.into();
                g["options"]["terracing"] = 0.into();
                g["attrs"]["opacity"] = 1.into();
                g["attrs"]["filter"] = Value::Null;
            }
            style["heightmap"]["groups"]["landHeights"]["attrs"]["mask"] =
                "url(#land)".into();
            style["heightmap"]["groups"]["oceanHeights"]["options"]["render"] = true.into();
            // Underlays in palette colours, decorations off, so
            // nothing sepia/parchment shows through at the coast.
            style["ocean"]["groups"]["base"]["attrs"]["fill"] = hex(deep).into();
            style["ocean"]["groups"]["pattern"]["attrs"]["opacity"] = 0.into();
            style["ocean"]["groups"]["oceanLayers"]["attrs"]["filter"] = Value::Null;
            style["ocean"]["groups"]["oceanWaves"]["attrs"]["opacity"] = 0.into();
            style["ocean"]["options"]["bands"]["render"] = false.into();
            style["ocean"]["options"]["bands"]["color"] = hex(shallow).into();
            style["ocean"]["options"]["bands"]["shore"] = hex(deep).into();
            style["landmass"]["attrs"]["fill"] = hex(lowland).into();
            style["landmass"]["attrs"]["opacity"] = 1.into();
            style["landmass"]["attrs"]["filter"] = Value::Null;
            style["landmass"]["attrs"]["mask"] = "url(#land)".into();
            style["texture"]["attrs"]["opacity"] = 0.into();
            style["texture"]["attrs"]["filter"] = Value::Null;
            style["coastline"]["groups"]["sea_island"]["attrs"]["stroke"] = "#1f3846".into();
            style["coastline"]["groups"]["sea_island"]["attrs"]["stroke-width"] = 0.6.into();
            style["coastline"]["groups"]["sea_island"]["attrs"]["filter"] = Value::Null;
            lines[idx] = style.to_string();
            // Terrain layers must be active or Azgaar shows the
            // parchment base instead of the palette.
            if let Ok(mut layers) = serde_json::from_str::<Value>(&lines[idx + 2]) {
                if let Some(active) = layers["active"].as_array_mut() {
                    for name in ["ocean", "landmass", "heightmap", "coastline"] {
                        if !active.iter().any(|v| v.as_str() == Some(name)) {
                            active.push(Value::String(name.into()));
                        }
                    }
                    lines[idx + 2] = layers.to_string();
                }
            }
            // Stored SVG group attrs mirror the style record; patch
            // only the specific group tags (scoped by id — the SVG
            // lines are ~400 KB with dozens of groups; a whole-line
            // replace would strip the compass sepia and reset
            // religions/provinces opacity too, pass 18 critic).
            fn patch_tag(line: &mut String, id: &str, f: impl Fn(&str) -> String) {
                let needle = format!("id=\"{id}\"");
                if let Some(pos) = line.find(&needle) {
                    if let Some(start) = line[..pos].rfind('<') {
                        if let Some(rel_end) = line[pos..].find('>') {
                            let end = pos + rel_end + 1;
                            let tag = f(&line[start..end]);
                            line.replace_range(start..end, &tag);
                        }
                    }
                }
            }
            for line in lines.iter_mut() {
                patch_tag(line, "oceanBase", |t| t.replace(
                    "fill=\"#e1d0bc\"", &format!("fill=\"{}\"", hex(deep))));
                patch_tag(line, "landmass", |t| t.replace(
                    "fill=\"#e3dfce\"", &format!("fill=\"{}\"", hex(lowland))));
                patch_tag(line, "oceanHeights", |t| t.replace(
                    " filter=\"url(#filter-sepia)\"", ""));
                patch_tag(line, "landHeights", |t| t.replace(
                    "opacity=\"0.7\"", "opacity=\"1\"")
                    .replace(" filter=\"url(#blur1)\"", ""));
                patch_tag(line, "oceanWaves", |t| t.replace(
                    "opacity=\"0.5\"", "opacity=\"0\""));
                patch_tag(line, "texture", |t| t.replace(
                    "opacity=\"0.6\"", "opacity=\"0\""));
                // Coastal-bands rects (shade + lines) by mask name.
                for (mask, fill) in [("coastal-bands-shade", hex(shallow)),
                                     ("coastal-bands-lines", hex(shallow))] {
                    if let Some(pos) = line.find(mask) {
                        if let Some(start) = line[..pos].rfind("<rect") {
                            if let Some(rel_end) = line[pos..].find('>') {
                                let end = pos + rel_end + 1;
                                let tag = line[start..end]
                                    .replace("fill=\"#b9b6a1\"", &format!("fill=\"{fill}\""))
                                    .replace("fill=\"#b4b4af\"", &format!("fill=\"{fill}\""))
                                    .replace("fill-opacity=\"0.4\"", "fill-opacity=\"0\"");
                                line.replace_range(start..end, &tag);
                            }
                        }
                    }
                }
            }
            // Settings preset: "ancient" would re-apply sepia/blur
            // on any Azgaar style touch; scaffold precedent is
            // "default" when the style record is rewritten.
            if lines.len() > 1 {
                if let Ok(mut settings) = serde_json::from_str::<Value>(&lines[1]) {
                    if settings["style"]["preset"].as_str() == Some("ancient") {
                        settings["style"]["preset"] = "default".into();
                        lines[1] = settings.to_string();
                    }
                }
            }
        }
        // Relief: style options always follow the FG multipliers
        // when edited; the stored icon record (grid+43) is only
        // rewritten when regenerate is on, so a plain save keeps
        // Azgaar's own scatter byte-identical.
        let relief_edited = (self.relief_density, self.relief_size) != self.relief_orig;
        if relief_edited || self.relief_regenerate {
            let idx = self.grid_line + 42;
            if lines.len() <= idx + 1 { lines.resize(idx + 2, String::new()); }
            let mut style: Value = serde_json::from_str(&lines[idx])
                .unwrap_or_else(|_| Value::Object(Default::default()));
            if !style.is_object() { style = Value::Object(Default::default()); }
            if !style["relief"].is_object() { style["relief"] = serde_json::json!({}); }
            if !style["relief"]["options"].is_object() {
                style["relief"]["options"] = serde_json::json!({});
            }
            // Only fields the user actually changed; never invent
            // Azgaar's artwork set or rewrite untouched precision.
            if self.relief_density != self.relief_orig.0 {
                style["relief"]["options"]["density"] =
                    Value::from(round2(0.4 * self.relief_density));
            }
            if self.relief_size != self.relief_orig.1 {
                style["relief"]["options"]["size"] =
                    Value::from(round2(0.7 * self.relief_size));
            }
            if relief_edited { lines[idx] = style.to_string(); }
            if self.relief_regenerate {
                lines[idx + 1] = self.relief_record_json();
            }
        }
        // Pack burg array: cell -> burg id (0 = none).
        let burg_line = self.state_line - 8;
        let mut burg_arr = vec![0u32; self.cells.len()];
        for b in self.active_burgs() {
            if b.cell < burg_arr.len() {
                burg_arr[b.cell] = b.id;
            }
        }
        lines[burg_line] = burg_arr.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
        lines[self.culture_line] = self.cells.iter().map(|c| c.culture.to_string()).collect::<Vec<_>>().join(",");
        // Pack biome (+10) and province (+21) arrays, grid-relative.
        let biome_idx = self.grid_line + 10;
        let province_idx = self.grid_line + 21;
        if biome_idx >= lines.len() || province_idx >= lines.len() {
            return Err(MapError::Format("save aborted: biome/province record missing".into()));
        }
        for (name, idx) in [("biome", biome_idx), ("province", province_idx)] {
            if csv_f64(&lines[idx]).len() != self.cells.len() {
                return Err(MapError::Format(format!(
                    "save aborted: pack {name} record length mismatch (layout?)")));
            }
        }
        lines[biome_idx] = self.cells.iter().map(|c| c.biome.to_string()).collect::<Vec<_>>().join(",");
        lines[province_idx] = self.cells.iter().map(|c| c.province.to_string()).collect::<Vec<_>>().join(",");
        lines[self.state_line] = self
            .cells
            .iter()
            .map(|c| c.state.to_string())
            .collect::<Vec<_>>()
            .join(",");

        lines[self.grid_h_line] = self
            .grid_heights
            .iter()
            .map(|h| if h.fract() == 0.0 { format!("{}", *h as i64) } else { format!("{h}") })
            .collect::<Vec<_>>()
            .join(",");

        // Grid precipitation (+2) / temperature (+5) arrays.
        for (off, vals) in [(2usize, &self.grid_prec), (5, &self.grid_temp)] {
            let idx = self.grid_line + off;
            if idx >= lines.len() || vals.len() != self.grid_points.len() {
                return Err(MapError::Format(format!(
                    "save aborted: grid climate record +{off} length mismatch (layout?)")));
            }
            // Azgaar stores these as integer arrays; write integers.
            lines[idx] = vals.iter().map(|v| format!("{}", v.round() as i64))
                .collect::<Vec<_>>().join(",");
        }
        if self.geometry_dirty {
            // Pack feature outlines are Delaunay triangle ordinals:
            // after a transform the triangulation renumbers, so the
            // saved chains would spike across the ocean in Azgaar.
            // Recompute them from current geometry (pass-10 logic).
            let idx = self.grid_line + 6;
            let mut feats: Value = serde_json::from_str(&lines[idx])
                .map_err(|_| MapError::Format("save aborted: features record unparseable".into()))?;
            let pack_pts: Vec<(f64, f64)> = self.cells.iter().map(|c| (c.x, c.y)).collect();
            let pack_feature: Vec<u32> = self.cells.iter().map(|c| c.feature).collect();
            let tri = pack_triangulation(&pack_pts, &self.grid_boundary);
            if let Some(arr) = feats.as_array_mut() {
                for f in arr.iter_mut().skip(1) {
                    if f["type"].as_str() == Some("ocean") {
                        if let Some(o) = f.as_object_mut() { o.remove("shoreline"); }
                        continue;
                    }
                    let fid = f["i"].as_u64().unwrap_or(0) as u32;
                    match feature_outline_tri(&tri, &pack_pts, &pack_feature, fid) {
                        Some((_, raw)) => {
                            let chain = clean_outline(&raw, &tri, &pack_pts, &pack_feature, fid, self.spacing);
                            if chain.len() <= 2 {
                                return Err(MapError::Format(format!(
                                    "save aborted: feature {fid} outline too short after transform")));
                            }
                            f["vertices"] = serde_json::json!(chain);
                        }
                        None => return Err(MapError::Format(format!(
                            "save aborted: feature {fid} outline recompute failed after transform"))),
                    }
                    if let Some(o) = f.as_object_mut() { o.remove("shoreline"); }
                }
            }
            lines[idx] = serde_json::to_string(&feats)?;
        }

        let mut raw_states = self.raw_states.clone();
        let max_sid = self.states.iter().map(|s| s.id).max().unwrap_or(0) as usize;
        while raw_states.len() <= max_sid {
            let nid = raw_states.len();
            // Built from scratch: cloning a sibling would copy its coat of
            // arms, economy, meaning and tags into the new kingdom.
            raw_states.push(serde_json::json!({
                "i": nid, "name": "", "fullName": "", "formName": "Kingdom", "form": "Kingdom",
                "color": "#888888", "capital": 0, "center": 0, "culture": 0,
                "expansionism": 1, "type": "Generic",
                "coa": {"t1": "argent", "shield": "heater"}, "tags": [],
                "meaning": {"pattern": "root-land", "tokens": ["land", "realm"], "origin": "generic"},
                "economy": default_state_economy(), "pole": [0, 0],
                "diplomacy": vec!["Neutral"; max_sid + 1],
                "military": [], "provinces": [], "alert": 0,
                "neighbors": [], "urban": 0, "rural": 0, "burgs": 0, "area": 0, "cells": 0
            }));
        }
        for entry in raw_states.iter_mut() {
            if let Some(id) = entry["i"].as_u64() {
                if let Some(s) = self.states.iter().find(|s| s.id as u64 == id) {
                    if s.id == 0 {
                        // Neutrals sentinel: preserve original record as-is.
                        continue;
                    }
                    entry["name"] = Value::String(s.name.clone());
                    entry["fullName"] = Value::String(s.full_name.clone());
                    entry["color"] = Value::String(format!(
                        "#{:02x}{:02x}{:02x}",
                        s.color[0], s.color[1], s.color[2]
                    ));
                    entry["capital"] = Value::from(s.capital_burg);
                    let stats = self.state_stats();
                    let (cells, towns) = stats.get(&s.id).copied().unwrap_or((0, 0));
                    entry["cells"] = Value::from(cells);
                    entry["burgs"] = Value::from(towns);
                    let mut neighbors: Vec<u32> = Vec::new();
                    for cell in self.cells.iter().filter(|c| c.is_land() && c.state == s.id) {
                        for &n in &cell.neighbors {
                            let other = self.cells[n].state;
                            if other != 0 && other != s.id && !neighbors.contains(&other) {
                                neighbors.push(other);
                            }
                        }
                    }
                    neighbors.sort_unstable();
                    entry["neighbors"] = Value::Array(
                        neighbors.into_iter().map(Value::from).collect(),
                    );
                    entry["removed"] = Value::Bool(s.removed);
                    if s.note.trim().is_empty() {
                        if let Some(o) = entry.as_object_mut() { o.remove("note"); }
                    } else { entry["note"] = Value::String(s.note.clone()); }
                    entry["provinces"] = Value::Array(self.provinces.iter()
                        .filter(|p| !p.removed && p.state == s.id
                            && self.cells.iter().any(|c| c.province == p.id))
                        .map(|p| Value::from(p.id)).collect());
                    if let Some(obj) = entry.as_object_mut() { obj.remove("label"); }
                    entry["formName"] = Value::String(if s.form_name.is_empty() { "Kingdom".into() } else { s.form_name.clone() });
                    entry["form"] = Value::String(if s.form.is_empty() {
                        state_form_category(&s.form_name).unwrap_or("Monarchy").into()
                    } else { s.form.clone() });
                    entry["type"] = Value::String(if s.kind.is_empty() { "Generic".into() } else { s.kind.clone() });
                    entry["expansionism"] = Value::from(s.expansionism.clamp(0.0, 99.0));
                    let urban: f64 = self.active_burgs().filter(|b| b.state == s.id).map(|b| b.population).sum();
                    let rural: f64 = self.cells.iter().filter(|c| c.is_land() && c.state == s.id).map(|c| c.population).sum();
                    entry["urban"] = Value::from((urban * 1000.0).round() / 1000.0);
                    entry["rural"] = Value::from((rural * 1000.0).round() / 1000.0);
                    entry["area"] = Value::from((cells as f64 * self.spacing * self.spacing * self.distance_scale * self.distance_scale).round() as u64);
                    if let Some((px, py)) = self.state_centroid(s.id) {
                        entry["pole"] = Value::Array(vec![Value::from(px.round() as i64), Value::from(py.round() as i64)]);
                    }
                    if let Some(cap) = self.burgs.iter().find(|b| b.id == s.capital_burg) {
                        entry["center"] = Value::from(cap.cell);
                        entry["culture"] = Value::from(cap.culture);
                    }
                }
            }
        }
        for entry in raw_states.iter_mut() {
            let Some(obj) = entry.as_object_mut() else { continue };
            let id = obj.get("i").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let known = self.states.iter().any(|st| st.id == id);
            if id != 0 && !known && obj.get("name").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
                // Orphan stub: tombstone rather than crash-shaped.
                *obj = serde_json::json!({"i": id, "removed": true}).as_object().unwrap().clone();
                continue;
            }
            if self.states.iter().find(|st| st.id == id).map(|st| st.removed).unwrap_or(false) {
                continue; // tombstoned below
            }
            // Repair absent AND null/corrupt values; keep valid ones.
            if !obj.get("economy").map(|v| v.is_object()).unwrap_or(false) {
                obj.insert("economy".into(), if id == 0 {
                    let mut e = default_state_economy();
                    e["salesTax"] = serde_json::json!(0); e["pollTax"] = serde_json::json!(0);
                    e["marketFee"] = serde_json::json!(0); e["tariffs"] = serde_json::json!([]);
                    e
                } else { default_state_economy() });
            }
            if let Some(eco) = obj.get_mut("economy").and_then(|v| v.as_object_mut()) {
                let def = default_state_economy();
                for (k, v) in def.as_object().unwrap() {
                    let bad = match eco.get(k) {
                        None => true,
                        Some(slot) => (v.is_number() && !slot.is_number())
                            || (v.is_array() && !slot.is_array())
                            || (v.is_object() && !slot.is_object()),
                    };
                    if bad { eco.insert(k.clone(), v.clone()); }
                    if let (Some(slot), Some(dv)) = (eco.get_mut(k).and_then(|x| x.as_object_mut()), v.as_object()) {
                        for (k2, v2) in dv {
                            if !slot.get(k2).map(|x| x.is_number()).unwrap_or(false) {
                                slot.insert(k2.clone(), v2.clone());
                            }
                        }
                    }
                }
                if id == 0 && !eco.get("tariffs").map(|v| v.is_array()).unwrap_or(false) {
                    eco.insert("tariffs".into(), serde_json::json!([]));
                }
            }
            if id != 0 {
                if !obj.get("meaning").map(|v| v.is_object()).unwrap_or(false) {
                    obj.insert("meaning".into(), serde_json::json!(
                        {"pattern": "root-land", "tokens": ["land", "realm"], "origin": "generic"}));
                }
                if !obj.get("coa").map(|v| v.is_object()).unwrap_or(false) {
                    obj.insert("coa".into(), serde_json::json!({}));
                }
                if let Some(coa) = obj.get_mut("coa").and_then(|v| v.as_object_mut()) {
                    coa.entry("t1").or_insert_with(|| Value::String("argent".into()));
                    coa.entry("shield").or_insert_with(|| Value::String("heater".into()));
                }
                for (k, v) in [("alert", serde_json::json!(0)), ("tags", serde_json::json!([])),
                               ("military", serde_json::json!([])), ("provinces", serde_json::json!([])),
                               ("neighbors", serde_json::json!([])), ("pole", serde_json::json!([0, 0])),
                               ("culture", serde_json::json!(0)), ("center", serde_json::json!(0)),
                               ("capital", serde_json::json!(0)), ("expansionism", serde_json::json!(1))] {
                    if obj.get(k).map(|x| x.is_null()).unwrap_or(true) { obj.insert(k.into(), v); }
                }
            }
        }
        let n_states = raw_states.len();
        for (idx, entry) in raw_states.iter_mut().enumerate() {
            let removed = self.states.iter().find(|s| s.id as usize == idx).map(|s| s.removed).unwrap_or(false);
            if removed && idx != 0 {
                *entry = serde_json::json!({"i": idx, "removed": true});
                continue;
            }
            if entry.is_object() {
                let mut dip: Vec<Value> = entry["diplomacy"].as_array().cloned().unwrap_or_default();
                dip.resize(n_states, Value::String("Neutral".into()));
                if idx < dip.len() { dip[idx] = Value::String("x".into()); }
                entry["diplomacy"] = Value::Array(dip);
            }
        }
        lines[self.states_line] = serde_json::to_string(&Value::Array(raw_states))?;

        let mut raw_burgs = self.raw_burgs.clone();
        // Ensure array is indexable by burg id (Azgaar convention: index == i, 0 = null slot).
        let max_id = self.burgs.iter().map(|b| b.id).max().unwrap_or(0) as usize;
        while raw_burgs.len() <= max_id {
            raw_burgs.push(Value::Null);
        }
        for b in &self.burgs {
            let slot = &mut raw_burgs[b.id as usize];
            if slot.is_null() || !slot.is_object() {
                *slot = serde_json::json!({
                    "i": b.id, "name": b.name, "cell": b.cell, "x": b.x, "y": b.y,
                    "state": b.state, "culture": b.culture,
                    "capital": if b.capital {1} else {0},
"population": b.population, "group": if b.capital {"capital"} else if b.group.is_empty() {"town"} else {b.group.as_str()},
                    "note": b.note,
                    "feature": self.cells.get(b.cell).map(|c| c.feature).unwrap_or(0),
                    "type": "Generic", "citadel": 0, "walls": 0, "shanty": 0, "temple": 0
                });
            } else {
                slot["name"] = Value::String(b.name.clone());
                slot["state"] = Value::from(b.state);
                slot["cell"] = Value::from(b.cell);
                slot["x"] = Value::from(b.x);
                slot["y"] = Value::from(b.y);
                slot["capital"] = Value::from(if b.capital { 1 } else { 0 });
                slot["population"] = Value::from(b.population);
                slot["culture"] = Value::from(b.culture);
                slot["group"] = Value::String(if b.capital { "capital".into() }
                    else if b.group.is_empty() || b.group == "capital" { "town".into() }
                    else { b.group.clone() });
                if let Some(c) = self.cells.get(b.cell) { slot["feature"] = Value::from(c.feature); }
                if let Some(obj) = slot.as_object_mut() { obj.remove("label"); }
                if b.note.trim().is_empty() {
                    if let Some(o) = slot.as_object_mut() { o.remove("note"); }
                } else { slot["note"] = Value::String(b.note.clone()); }
                if b.removed {
                    slot["removed"] = Value::Bool(true);
                }
            }
        }
        lines[self.burgs_line] = serde_json::to_string(&Value::Array(raw_burgs))?;
        let mut raw_cultures = self.raw_cultures.clone();
        {
            let max_cid = self.cultures.iter().map(|c| c.id).max().unwrap_or(0) as usize;
            while raw_cultures.len() <= max_cid { raw_cultures.push(Value::Null); }
            let dead: std::collections::HashSet<u32> = self.cultures.iter()
                .filter(|c| c.removed).map(|c| c.id).collect();
            for c in &self.cultures {
                if c.id == 0 { continue; } // Wildlands sentinel untouched
                let slot = &mut raw_cultures[c.id as usize];
                if c.removed {
                    if slot.is_object() { slot["removed"] = Value::Bool(true); }
                    else { *slot = serde_json::json!({"i": c.id, "name": c.name, "removed": true}); }
                    continue;
                }
                if !slot.is_object() {
                    // Azgaar Cultures.add record shape.
                    *slot = serde_json::json!({
                        "name": c.name, "color": "#888888", "base": c.base,
                        "center": c.center.unwrap_or(0), "i": c.id,
                        "expansionism": 1, "development": 20, "type": "Generic",
                        "cells": 0, "area": 0, "rural": 0, "urban": 0,
                        "origins": c.origins, "code": c.code, "shield": "round", "tags": []
                    });
                }
                slot["name"] = Value::String(c.name.clone());
                slot["color"] = Value::String(format!("#{:02x}{:02x}{:02x}", c.color[0], c.color[1], c.color[2]));
                let cells = self.cells.iter().filter(|x| x.is_land() && x.culture == c.id).count();
                slot["cells"] = Value::from(cells);
                // Area: Azgaar's stored unit is not spacing^2*scale^2
                // (pass-12 critic); keep existing values, estimate new
                // cultures from the file's own area-per-cell ratio.
                if slot["area"].as_f64().unwrap_or(0.0) == 0.0 && cells > 0 {
                    let (mut ta, mut tc) = (0.0f64, 0.0f64);
                    for e in self.raw_cultures.iter().filter(|e| e.is_object()) {
                        ta += e["area"].as_f64().unwrap_or(0.0);
                        tc += e["cells"].as_f64().unwrap_or(0.0);
                    }
                    let per_cell = if tc > 0.0 { ta / tc } else { self.spacing * self.spacing };
                    slot["area"] = Value::from((cells as f64 * per_cell).round() as u64);
                }
                slot["rural"] = Value::from((self.cells.iter()
                    .filter(|x| x.is_land() && x.culture == c.id).map(|x| x.population).sum::<f64>()
                    * 1000.0).round() / 1000.0);
                slot["urban"] = Value::from((self.active_burgs().filter(|b| b.culture == c.id)
                    .map(|b| b.population).sum::<f64>() * 1000.0).round() / 1000.0);
                slot["type"] = Value::String(if c.kind.is_empty() { "Generic".into() } else { c.kind.clone() });
                slot["expansionism"] = Value::from(c.expansionism.clamp(0.0, 99.0));
                slot["code"] = Value::String(c.code.clone());
                if !c.base.is_empty() { slot["base"] = Value::String(c.base.clone()); }
                if let Some(center) = c.center { slot["center"] = Value::from(center); }
                let mut origins: Vec<u32> = c.origins.iter().copied()
                    .filter(|o| *o != c.id && !dead.contains(o)).collect();
                if origins.is_empty() { origins.push(0); }
                slot["origins"] = Value::Array(origins.into_iter().map(Value::from).collect());
                if let Some(o) = slot.as_object_mut() { o.remove("removed"); }
            }
        }
        lines[self.culture_line - 6] = serde_json::to_string(&Value::Array(raw_cultures))?;
        // Provinces record (+24): tombstones honoured by Azgaar
        // (provinces-editor filters !removed); index 0 is the null slot.
        {
            let mut raw_provinces = self.raw_provinces.clone();
            let max_pid = self.provinces.iter().map(|p| p.id).max().unwrap_or(0) as usize;
            while raw_provinces.len() <= max_pid { raw_provinces.push(Value::Null); }
            if raw_provinces.is_empty() { raw_provinces.push(Value::from(0)); }
            for prov in &self.provinces {
                if prov.id == 0 { continue; }
                let slot = &mut raw_provinces[prov.id as usize];
                if prov.removed {
                    *slot = serde_json::json!({"i": prov.id, "removed": true});
                    continue;
                }
                if !slot.is_object() {
                    *slot = serde_json::json!({"i": prov.id, "state": prov.state, "burg": 0,
                        "color": "#888888", "name": prov.name, "formName": "Province",
                        "fullName": prov.name, "cells": 0, "area": 0, "urban": 0, "rural": 0});
                }
                // Only touch fullName when the name actually changed:
                // untouched Azgaar provinces keep "Duchy of X" etc.
                if slot["name"].as_str() != Some(prov.name.as_str()) {
                    slot["fullName"] = Value::String(prov.name.clone());
                }
                slot["name"] = Value::String(prov.name.clone());
                slot["color"] = Value::String(format!("#{:02x}{:02x}{:02x}", prov.color[0], prov.color[1], prov.color[2]));
                slot["state"] = Value::from(prov.state);
                let cells = self.cells.iter().filter(|c| c.is_land() && c.province == prov.id).count();
                slot["cells"] = Value::from(cells);
                slot["area"] = Value::from((cells as f64 * self.spacing * self.spacing
                    * self.distance_scale * self.distance_scale).round() as u64);
                slot["urban"] = Value::from((self.active_burgs()
                    .filter(|b| self.cells.get(b.cell).map(|c| c.province) == Some(prov.id))
                    .map(|b| b.population).sum::<f64>() * 1000.0).round() / 1000.0);
                slot["rural"] = Value::from((self.cells.iter()
                    .filter(|c| c.is_land() && c.province == prov.id).map(|c| c.population).sum::<f64>()
                    * 1000.0).round() / 1000.0);
                let prov_burgs: Vec<u32> = self.active_burgs()
                    .filter(|b| self.cells.get(b.cell).map(|c| c.province) == Some(prov.id))
                    .map(|b| b.id).collect();
                slot["burgs"] = Value::Array(prov_burgs.iter().map(|&i| Value::from(i)).collect());
                match self.active_burgs()
                    .filter(|b| self.cells.get(b.cell).map(|c| c.province) == Some(prov.id))
                    .max_by(|a, b| a.population.partial_cmp(&b.population).unwrap()) {
                    Some(cap) => {
                        slot["burg"] = Value::from(cap.id);
                        slot["center"] = Value::from(cap.cell);
                    }
                    None => {
                        slot["burg"] = Value::from(0);
                        if let Some(o) = slot.as_object_mut() { o.remove("center"); }
                    }
                }
                let pcells: Vec<&Cell> = self.cells.iter()
                    .filter(|c| c.is_land() && c.province == prov.id).collect();
                if pcells.is_empty() {
                    if let Some(o) = slot.as_object_mut() { o.remove("pole"); }
                } else {
                    let px = pcells.iter().map(|c| c.x).sum::<f64>() / pcells.len() as f64;
                    let py = pcells.iter().map(|c| c.y).sum::<f64>() / pcells.len() as f64;
                    slot["pole"] = Value::Array(vec![Value::from(px.round() as i64), Value::from(py.round() as i64)]);
                }
                if let Some(o) = slot.as_object_mut() { o.remove("removed"); o.remove("label"); }
            }
            let pidx = self.grid_line + 24;
            if pidx >= lines.len() {
                return Err(MapError::Format("save aborted: provinces record missing".into()));
            }
            lines[pidx] = serde_json::to_string(&Value::Array(raw_provinces))?;
        }

        // Rivers/routes: Azgaar has no tombstone for these - deletion is
        // filtering the entry out of the array (ids keep their gaps, as in
        // ARE itself), clearing cell river/flux/confluence refs, lake
        // inlets/outlet, and rebuilding cell route links. Verified against
        // Azgaar source (Rivers.remove / Routes.remove / save.ts) and by
        // reloading an edited file in Azgaar v1.163.2: a `removed:true`
        // entry resurrects, a filtered entry stays deleted.
        let removed_rivers: std::collections::HashSet<u32> =
            self.rivers.iter().filter(|r| r.removed).map(|r| r.id).collect();
        let removed_routes: std::collections::HashSet<u32> =
            self.routes.iter().filter(|r| r.removed).map(|r| r.id).collect();
        let raw_river_ids: std::collections::HashSet<u32> = self.raw_rivers.iter()
            .filter_map(|e| e["i"].as_u64().map(|i| i as u32)).collect();
        let raw_route_ids: std::collections::HashSet<u32> = self.raw_routes.iter()
            .filter_map(|e| e["i"].as_u64().map(|i| i as u32)).collect();
        let mut raw_rivers: Vec<Value> = Vec::new();
        for mut entry in self.raw_rivers.clone() {
            if let Some(id) = entry["i"].as_u64() {
                if removed_rivers.contains(&(id as u32)) { continue; }
                if let Some(r) = self.rivers.iter().find(|r| r.id as u64 == id) {
                    entry["name"] = Value::String(r.name.clone());
                    if !r.group.is_empty() { entry["group"] = Value::String(r.group.clone()); }
                    if !r.kind.is_empty() { entry["type"] = Value::String(r.kind.clone()); }
                    // Only rewrite course fields when the course
                    // actually changed: untouched rivers keep Azgaar
                    // meander `points` and -1 edge terminals verbatim.
                    let raw_cells: Vec<i64> = entry["cells"].as_array()
                        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect()).unwrap_or_default();
                    let course_changed = raw_cells != r.cells.iter().map(|&c| c as i64).collect::<Vec<_>>()
                        || entry["parent"].as_u64() != Some(r.parent as u64)
                        || entry["basin"].as_u64() != Some(r.basin as u64);
                    if course_changed {
                        entry["cells"] = Value::Array(r.cells.iter().map(|&c| Value::from(c)).collect());
                        entry["source"] = Value::from(r.source);
                        entry["mouth"] = Value::from(r.mouth);
                        entry["parent"] = Value::from(r.parent);
                        entry["basin"] = Value::from(r.basin);
                        entry["discharge"] = Value::from(r.discharge);
                        entry["length"] = Value::from(r.length);
                        entry["width"] = Value::from(r.width);
                        if r.width_factor > 0.0 { entry["widthFactor"] = Value::from(r.width_factor); }
                        if r.source_width > 0.0 { entry["sourceWidth"] = Value::from(r.source_width); }
                        if let Some(o) = entry.as_object_mut() { o.remove("points"); }
                    }
                    if let Some(o) = entry.as_object_mut() { o.remove("removed"); }
                }
            }
            raw_rivers.push(entry);
        }
        for r in self.active_rivers().filter(|r| !raw_river_ids.contains(&r.id)) {
            // Azgaar Rivers.create record shape.
            raw_rivers.push(serde_json::json!({
                "i": r.id, "source": r.source, "mouth": r.mouth,
                "discharge": r.discharge, "length": r.length, "width": r.width,
                "widthFactor": r.width_factor, "sourceWidth": r.source_width,
                "parent": r.parent, "cells": r.cells, "basin": r.basin,
                "name": r.name, "type": r.kind, "group": r.group, "tags": []
            }));
        }
        if self.rivers_line < lines.len() {
            lines[self.rivers_line] = serde_json::to_string(&Value::Array(raw_rivers))?;
        }
        // Pack river arrays (conf +12, fl +14, r +16) from cell state.
        {
            let fmt = |vals: &[f64]| vals.iter().map(|v| {
                if v.fract() == 0.0 { format!("{}", *v as i64) } else { format!("{v}") }
            }).collect::<Vec<_>>().join(",");
            for (off, vals) in [
                (12usize, self.cells.iter().map(|c| c.confluence).collect::<Vec<_>>()),
                (14, self.cells.iter().map(|c| c.flux).collect()),
                (16, self.cells.iter().map(|c| c.river_owner as f64).collect()),
            ] {
                let idx = self.grid_line + off;
                if idx >= lines.len() || csv_f64(&lines[idx]).len() != self.cells.len() {
                    return Err(MapError::Format(format!(
                        "save aborted: pack river record +{off} length mismatch (layout?)")));
                }
                lines[idx] = fmt(&vals);
            }
        }
        let mut edited_routes: std::collections::HashSet<u32> = Default::default();
        let mut raw_routes: Vec<Value> = Vec::new();
        for mut entry in self.raw_routes.clone() {
            if let Some(id) = entry["i"].as_u64() {
                if removed_routes.contains(&(id as u32)) { continue; }
                if let Some(r) = self.routes.iter().find(|r| r.id as u64 == id) {
                    entry["name"] = Value::String(r.name.clone());
                    if !r.group.is_empty() { entry["group"] = Value::String(r.group.clone()); }
                    let pts: Vec<Value> = r.points.iter().zip(&r.point_cells)
                        .map(|(p, c)| serde_json::json!([round2(p.0), round2(p.1), c])).collect();
                    if entry["points"] != Value::Array(pts.clone()) { edited_routes.insert(r.id); }
                    entry["points"] = Value::Array(pts);
                    entry["feature"] = Value::from(r.feature);
                    entry["length"] = Value::from(r.length);
                    if let Some(o) = entry.as_object_mut() { o.remove("removed"); }
                }
            }
            raw_routes.push(entry);
        }
        for r in self.active_routes().filter(|r| !raw_route_ids.contains(&r.id)) {
            edited_routes.insert(r.id);
            // Azgaar Routes.create/add record shape.
            raw_routes.push(serde_json::json!({
                "i": r.id, "group": r.group, "feature": r.feature, "name": r.name,
                "points": r.points.iter().zip(&r.point_cells)
                    .map(|(p, c)| serde_json::json!([round2(p.0), round2(p.1), c]))
                    .collect::<Vec<_>>(),
                "length": r.length, "tags": []
            }));
        }
        if self.routes_line < lines.len() {
            lines[self.routes_line] = serde_json::to_string(&Value::Array(raw_routes.clone()))?;
        }
        if !removed_rivers.is_empty() {
            // Records are grid-relative; validate shapes and FAIL the save
            // rather than silently skipping (a layout shift must not
            // rewrite the wrong record and claim success).
            let (gl, nlines) = (self.grid_line, lines.len());
            let rec = |off: usize| -> Result<usize> {
                let idx = gl + off;
                if idx >= nlines {
                    return Err(MapError::Format(format!("save aborted: record +{off} missing")));
                }
                Ok(idx)
            };
            let alive_rivers: std::collections::HashSet<u32> =
                self.active_rivers().map(|r| r.id).collect();
            let grid_prec = csv_f64(&lines[rec(2)?]);
            let mut r_arr = csv_f64(&lines[rec(16)?]);
            let mut fl_arr = csv_f64(&lines[rec(14)?]);
            let mut conf_arr = csv_f64(&lines[rec(12)?]);
            for (name, arr) in [("r", &r_arr), ("fl", &fl_arr), ("conf", &conf_arr)] {
                if arr.len() != self.cells.len() {
                    return Err(MapError::Format(format!(
                        "save aborted: pack {name} record length {} != cells {}", arr.len(), self.cells.len())));
                }
            }
            if r_arr.iter().any(|&v| v != 0.0 && !alive_rivers.contains(&(v as u32))
                && !removed_rivers.contains(&(v as u32))) {
                return Err(MapError::Format(
                    "save aborted: pack r record references unknown rivers (layout mismatch?)".into()));
            }
            // Surviving owner per cell (confluences are shared).
            let mut owner: std::collections::HashMap<usize, u32> = Default::default();
            for r in self.active_rivers() {
                for &c in &r.cells { owner.entry(c).or_insert(r.id); }
            }
            for i in 0..self.cells.len() {
                let cur = r_arr[i] as u32;
                if cur == 0 || !removed_rivers.contains(&cur) { continue; }
                if let Some(&survivor) = owner.get(&i) {
                    // Hand the confluence to the surviving river; keep
                    // fl/conf (downstream flux already includes it).
                    r_arr[i] = survivor as f64;
                } else {
                    r_arr[i] = 0.0;
                    conf_arr[i] = 0.0;
                    fl_arr[i] = if self.cells[i].is_land() {
                        grid_prec.get(self.cells[i].grid).copied().unwrap_or(0.0)
                    } else { 0.0 };
                }
            }
            let fmt = |arr: &[f64]| arr.iter().map(|v| {
                if v.fract() == 0.0 { format!("{}", *v as i64) } else { format!("{v}") }
            }).collect::<Vec<_>>().join(",");
            lines[rec(16)?] = fmt(&r_arr);
            lines[rec(14)?] = fmt(&fl_arr);
            lines[rec(12)?] = fmt(&conf_arr);
            // Lakes forget removed rivers, exactly like Azgaar
            // Lakes.cleanupLakeData; only rewrite if something changed.
            let fidx = rec(6)?;
            let mut feats: Value = serde_json::from_str(&lines[fidx])
                .map_err(|_| MapError::Format("save aborted: features record unparseable".into()))?;
            let arr = feats.as_array_mut().ok_or_else(|| MapError::Format(
                "save aborted: features record is not an array".into()))?;
            let mut changed = false;
            for f in arr.iter_mut() {
                if f["type"].as_str() != Some("lake") { continue; }
                if let Some(obj) = f.as_object_mut() {
                    // Only strip lake data tied to a removed river; a
                    // lake whose outlet survives keeps its record.
                    let linked_dead = ["river", "outlet"].iter().any(|k|
                        obj.get(*k).and_then(|v| v.as_u64())
                            .map(|i| removed_rivers.contains(&(i as u32))).unwrap_or(false));
                    if linked_dead {
                        for k in ["river", "enteringFlux", "outCell", "closed"] {
                            if obj.remove(k).is_some() { changed = true; }
                        }
                    }
                    if let Some(inlets) = obj.get("inlets").and_then(|v| v.as_array()).cloned() {
                        let kept: Vec<Value> = inlets.into_iter()
                            .filter(|v| v.as_u64().map(|i| !removed_rivers.contains(&(i as u32))).unwrap_or(false))
                            .collect();
                        if kept.is_empty() { obj.remove("inlets"); } else { obj.insert("inlets".into(), Value::Array(kept)); }
                        changed = true;
                    }
                    let outlet_dead = obj.get("outlet").and_then(|v| v.as_u64())
                        .map(|o| removed_rivers.contains(&(o as u32))).unwrap_or(false);
                    if outlet_dead { obj.remove("outlet"); changed = true; }
                }
            }
            if changed { lines[fidx] = serde_json::to_string(&feats)?; }
        }
        if !removed_routes.is_empty() || !edited_routes.is_empty() {
            // Filter original cell-route links; never rebuild from scratch
            // (preserves links not derivable from points).
            let idx = self.grid_line + 30;
            if idx >= lines.len() {
                return Err(MapError::Format("save aborted: cell-routes record missing".into()));
            }
            let mut links: Value = serde_json::from_str(&lines[idx])
                .map_err(|_| MapError::Format("save aborted: cell-routes record unparseable".into()))?;
            let obj = links.as_object_mut().ok_or_else(|| MapError::Format(
                "save aborted: cell-routes record is not an object".into()))?;
            for (_, m) in obj.iter_mut() {
                let inner = m.as_object_mut().ok_or_else(|| MapError::Format(
                    "save aborted: cell-routes link is not an object".into()))?;
                inner.retain(|_, v| v.as_u64()
                    .map(|id| !removed_routes.contains(&(id as u32))
                        && !edited_routes.contains(&(id as u32))).unwrap_or(false));
            }
            obj.retain(|_, m| m.as_object().map(|i| !i.is_empty()).unwrap_or(false));
            // Azgaar Routes.link: consecutive point cells, both ways.
            for r in self.active_routes().filter(|r| edited_routes.contains(&r.id)) {
                for pair in r.point_cells.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    if a == b { continue; }
                    for (from, to) in [(a, b), (b, a)] {
                        obj.entry(from.to_string())
                            .or_insert_with(|| Value::Object(Default::default()))
                            .as_object_mut().unwrap()
                            .insert(to.to_string(), Value::from(r.id));
                    }
                }
            }
            lines[idx] = serde_json::to_string(&links)?;
        }

        let text = lines.join("\r\n") + "\r\n";
        // Self-check: never write a file we cannot reload.
        let check = MapData::parse(&text)?;
        if check.cells.len() != self.cells.len()
            || check.active_burgs().count() != self.active_burgs().count()
            || check.active_states().count() != self.active_states().count()
            || check.active_rivers().count() != self.active_rivers().count()
            || check.active_routes().count() != self.active_routes().count()
            || check.provinces.iter().filter(|p| p.id != 0 && !p.removed).count()
                != self.provinces.iter().filter(|p| p.id != 0 && !p.removed).count()
            || check.cells.iter().zip(&self.cells).any(|(a, b)|
                a.province != b.province || a.biome != b.biome
                || a.state != b.state || a.burg != b.burg)
            || check.name != self.name
            || check.burgs.iter().any(|b| self.burgs.iter().find(|o| o.id == b.id)
                .map(|o| o.name != b.name || o.removed != b.removed
                    || o.state != b.state || o.capital != b.capital
                    || o.group != b.group || o.cell != b.cell).unwrap_or(true))
            || check.states.iter().any(|st| self.states.iter().find(|o| o.id == st.id)
                // Removed states save as blank tombstones (Azgaar
                // format): name/colour/capital only compare live.
                .map(|o| o.removed != st.removed || (!st.removed
                    && (o.name != st.name || o.full_name != st.full_name
                        || o.color != st.color
                        || o.capital_burg != st.capital_burg))).unwrap_or(true))
            || check.burgs.iter().any(|b| self.burgs.iter().find(|o| o.id == b.id)
                .map(|o| o.note.trim() != b.note.trim()).unwrap_or(false))
            || check.states.iter().any(|st| self.states.iter().find(|o| o.id == st.id)
                .map(|o| o.note.trim() != st.note.trim()).unwrap_or(false))
            || check.rivers.iter().any(|r| self.rivers.iter().find(|o| o.id == r.id)
                .map(|o| o.name != r.name || o.removed).unwrap_or(true))
            || check.routes.iter().any(|r| self.routes.iter().find(|o| o.id == r.id)
                .map(|o| o.name != r.name || o.removed || o.points.len() != r.points.len()
                    || o.point_cells != r.point_cells).unwrap_or(true))
            || check.rivers.iter().any(|r| self.rivers.iter().find(|o| o.id == r.id)
                .map(|o| o.cells != r.cells || o.parent != r.parent).unwrap_or(true))
            || check.active_cultures().count() != self.active_cultures().count()
            || check.cultures.iter().any(|c| self.cultures.iter().find(|o| o.id == c.id)
                .map(|o| o.name != c.name || o.removed != c.removed).unwrap_or(true))
            || check.cells.iter().zip(&self.cells).any(|(a, b)|
                a.river_owner != b.river_owner || a.culture != b.culture)
            || check.world != self.world
            || check.width != self.width || check.height != self.height
            || check.grid_temp.len() != self.grid_temp.len()
            || check.grid_temp.iter().zip(&self.grid_temp).any(|(a, b)| (a - b).abs() > 0.051)
            || check.grid_prec.iter().zip(&self.grid_prec).any(|(a, b)| (a - b).abs() > 0.051)
            || check.cells.iter().zip(&self.cells).any(|(a, b)|
                (a.x - b.x).abs() > 0.51 || (a.y - b.y).abs() > 0.51)
            || check.integrity_error().is_some()
            || {
                // No removed river/route id may survive in any record.
                let gl = check.grid_line;
                let r_ok = csv_f64(&check.lines[gl + 16]).iter()
                    .all(|&v| !removed_rivers.contains(&(v as u32)));
                let links_ok = serde_json::from_str::<Value>(&check.lines[gl + 30])
                    .map(|v| v.as_object().map(|o| o.values().all(|m| m.as_object()
                        .map(|i| i.values().all(|x| x.as_u64()
                            .map(|id| !removed_routes.contains(&(id as u32))).unwrap_or(false)))
                        .unwrap_or(false))).unwrap_or(false))
                    .unwrap_or(removed_routes.is_empty());
                !(r_ok && links_ok)
            }
        {
            // Name the mismatching fields: a bare "round-trip
            // failed" is undebuggable for users and tests alike.
            let mut why: Vec<String> = Vec::new();
            if check.name != self.name { why.push(format!("map name {:?}!={:?}", check.name, self.name)); }
            for (i, (a, b)) in check.cells.iter().zip(&self.cells).enumerate() {
                if a.state != b.state { why.push(format!("cell {i} state {}!={}", a.state, b.state)); break; }
            }
            for (i, (a, b)) in check.cells.iter().zip(&self.cells).enumerate() {
                if a.burg != b.burg { why.push(format!("cell {i} burg {}!={}", a.burg, b.burg)); break; }
            }
            for b in &check.burgs {
                match self.burgs.iter().find(|o| o.id == b.id) {
                    None => { why.push(format!("burg {} unknown", b.id)); break; }
                    Some(o) if o.name != b.name || o.removed != b.removed
                        || o.state != b.state || o.capital != b.capital
                        || o.group != b.group || o.cell != b.cell => {
                        why.push(format!("burg {} {:?}/{}/st{}/cap{}/{}/cell{} != {:?}/{}/st{}/cap{}/{}/cell{}",
                            b.id, b.name, b.removed, b.state, b.capital, b.group, b.cell,
                            o.name, o.removed, o.state, o.capital, o.group, o.cell)); break;
                    }
                    _ => {}
                }
            }
            for st in &check.states {
                match self.states.iter().find(|o| o.id == st.id) {
                    None => { why.push(format!("state {} unknown", st.id)); break; }
                    Some(o) if o.removed != st.removed || (!st.removed
                        && (o.name != st.name || o.full_name != st.full_name
                            || o.color != st.color
                            || o.capital_burg != st.capital_burg)) => {
                        why.push(format!("state {} {:?}/{:?}/{:?}/{}/cap{} != {:?}/{:?}/{:?}/{}/cap{}",
                            st.id, st.name, st.full_name, st.color, st.removed, st.capital_burg,
                            o.name, o.full_name, o.color, o.removed, o.capital_burg)); break;
                    }
                    _ => {}
                }
            }
            if why.is_empty() { why.push("counts/records".into()); }
            return Err(MapError::Format(format!(
                "save aborted: round-trip check failed ({})", why.join("; "))));
        }
        // Atomic durable write: unique temp + fsync + rename.
        write_atomic_bytes(path, text.as_bytes())?;
        Ok(())
    }

    pub fn nearest_land_cell(&self, x: f64, y: f64) -> Option<usize> {
        self.cells
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_land())
            .min_by(|(_, a), (_, b)| {
                let da = (a.x - x).powi(2) + (a.y - y).powi(2);
                let db = (b.x - x).powi(2) + (b.y - y).powi(2);
                da.partial_cmp(&db).unwrap()
            })
            .map(|(i, _)| i)
    }

    /// cell.burg mirrors active burgs (last on a cell wins,
    /// exactly as the save burg array is rebuilt).
    pub fn sync_cell_burgs(&mut self) {
        for c in &mut self.cells { c.burg = 0; }
        for b in self.burgs.iter().filter(|b| !b.removed && b.id != 0) {
            if let Some(c) = self.cells.get_mut(b.cell) { c.burg = b.id; }
        }
    }

    pub fn add_burg(&mut self, x: f64, y: f64, name: String) -> Option<u32> {
        let cell = self.nearest_land_cell(x, y)?;
        // Town names are scoped by kingdom: two kingdoms may each
        // have a "Millford"; only a same-kingdom collision refuses.
        if self.town_name_taken(&name, self.cells[cell].state, 0) { return None; }
        let c = &self.cells[cell];
        if (c.x - x).powi(2) + (c.y - y).powi(2) > (self.spacing * 2.5).powi(2) {
            return None; // clicked sea: do not snap across the map
        }
        let id = self.burgs.iter().map(|b| b.id).max().unwrap_or(0) + 1;
        let (state, culture) = (self.cells[cell].state, self.cells[cell].culture);
        self.burgs.push(Burg {
            id,
            name,
            cell,
            x: self.cells[cell].x,
            y: self.cells[cell].y,
            state,
            culture,
            capital: false,
            population: 1.0,
            group: "town".into(),
            removed: false,
            note: String::new(),
        });
        self.sync_cell_burgs();
        Some(id)
    }

    pub fn move_burg(&mut self, id: u32, x: f64, y: f64) -> bool {
        let Some(cell) = self.nearest_land_cell(x, y) else { return false };
        let c0 = &self.cells[cell];
        if (c0.x - x).powi(2) + (c0.y - y).powi(2) > (self.spacing * 2.5).powi(2) {
            return false;
        }
        let (cx, cy, state, culture) = {
            let c = &self.cells[cell];
            (c.x, c.y, c.state, c.culture)
        };
        // Moving into a kingdom that already has a town with this
        // name would create a same-kingdom duplicate: refuse.
        if let Some(b) = self.burgs.iter().find(|b| b.id == id && !b.removed) {
            if b.state != state && self.town_name_taken(&b.name.clone(), state, id) {
                return false;
            }
        }
        let mut moved = false;
        if let Some(b) = self.burgs.iter_mut().find(|b| b.id == id && !b.removed) {
            b.cell = cell;
            b.x = cx;
            b.y = cy;
            b.state = state;
            b.culture = culture;
            moved = true;
        }
        if moved { self.sync_cell_burgs(); self.reconcile_capitals(); }
        moved
    }

    pub fn delete_burg(&mut self, id: u32) -> bool {
        if self.burgs.iter().any(|b| b.id == id && b.capital && !b.removed) {
            return false; // capitals must be reassigned first
        }
        if let Some(b) = self.burgs.iter_mut().find(|b| b.id == id && !b.removed) {
            b.removed = true;
            b.capital = false;
            if b.group == "capital" { b.group = "town".into(); }
            self.sync_cell_burgs();
            true
        } else {
            false
        }
    }

    pub fn set_state_color_hex(&mut self, id: u32, hex: &str) -> bool {
        if id == 0 { return false; }
        let h = hex.trim().trim_start_matches('#');
        if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return false;
        }
        if let Some(s) = self.states.iter_mut().find(|s| s.id == id && !s.removed) {
            let c = parse_hex_color(h);
            if s.color == c { return false; } // no-op: no undo/dirty churn
            s.color = c;
            true
        } else {
            false
        }
    }

    pub fn set_culture_color_hex(&mut self, id: u32, hex: &str) -> bool {
        if id == 0 { return false; }
        let h = hex.trim().trim_start_matches('#');
        if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) { return false; }
        if let Some(c) = self.cultures.iter_mut().find(|c| c.id == id && !c.removed) {
            let col = parse_hex_color(h);
            if c.color == col { return false; }
            c.color = col; true
        } else { false }
    }
    /// Azgaar Rivers.remove: river + tributaries (fixpoint over
    /// parent/basin). Returns how many rivers were removed.
    pub fn delete_river(&mut self, id: u32) -> usize {
        if !self.rivers.iter().any(|r| r.id == id && !r.removed) { return 0; }
        let mut dead: std::collections::HashSet<u32> = [id].into_iter().collect();
        loop {
            let before = dead.len();
            for r in &self.rivers {
                if !r.removed && (dead.contains(&r.parent) || dead.contains(&r.basin)) {
                    dead.insert(r.id);
                }
            }
            if dead.len() == before { break; }
        }
        let mut n = 0;
        for r in self.rivers.iter_mut() {
            if dead.contains(&r.id) && !r.removed { r.removed = true; n += 1; }
        }
        // Cells: hand confluences to a surviving river, else free them.
        let mut survivor: std::collections::HashMap<usize, u32> = Default::default();
        for r in self.rivers.iter().filter(|r| !r.removed) {
            for &c in &r.cells { survivor.entry(c).or_insert(r.id); }
        }
        for (i, cell) in self.cells.iter_mut().enumerate() {
            if dead.contains(&cell.river_owner) {
                match survivor.get(&i) {
                    Some(&owner) => cell.river_owner = owner,
                    None => { cell.river_owner = 0; cell.flux = cell.precip; cell.confluence = 0.0; }
                }
            }
        }
        n
    }
    pub fn delete_route(&mut self, id: u32) -> bool {
        if let Some(r) = self.routes.iter_mut().find(|r| r.id == id && !r.removed) {
            r.removed = true; true
        } else { false }
    }

    /// Shortest neighbour path between cells (Dijkstra over cell
    /// centres). `passable(cell)` gates intermediate cells; endpoints
    /// always allowed. Used to turn clicked waypoints into a legal
    /// river course / route cell chain.
    pub fn path_cells(&self, from: usize, to: usize, passable: impl Fn(&Cell) -> bool) -> Option<Vec<usize>> {
        if from >= self.cells.len() || to >= self.cells.len() { return None; }
        if from == to { return Some(vec![from]); }
        let mut dist = vec![f64::INFINITY; self.cells.len()];
        let mut prev = vec![usize::MAX; self.cells.len()];
        let mut heap = std::collections::BinaryHeap::new();
        dist[from] = 0.0;
        heap.push(std::cmp::Reverse((0u64, from)));
        while let Some(std::cmp::Reverse((_, u))) = heap.pop() {
            if u == to { break; }
            for &v in &self.cells[u].neighbors {
                if v != to && !passable(&self.cells[v]) { continue; }
                let w = ((self.cells[u].x - self.cells[v].x).powi(2)
                    + (self.cells[u].y - self.cells[v].y).powi(2)).sqrt();
                if dist[u] + w < dist[v] {
                    dist[v] = dist[u] + w;
                    prev[v] = u;
                    heap.push(std::cmp::Reverse(((dist[v] * 1000.0) as u64, v)));
                }
            }
        }
        if prev[to] == usize::MAX { return None; }
        let mut path = vec![to];
        let mut cur = to;
        while cur != from { cur = prev[cur]; path.push(cur); }
        path.reverse();
        Some(path)
    }

    pub fn path_cells_cost(&self, from: usize, to: usize,
        passable: impl Fn(&Cell) -> bool, cost: impl Fn(&Cell) -> f64) -> Option<Vec<usize>> {
        if from >= self.cells.len() || to >= self.cells.len() { return None; }
        if from == to { return Some(vec![from]); }
        let mut dist = vec![f64::INFINITY; self.cells.len()];
        let mut prev = vec![usize::MAX; self.cells.len()];
        let mut heap = std::collections::BinaryHeap::new();
        dist[from] = 0.0;
        heap.push(std::cmp::Reverse((0u64, from)));
        while let Some(std::cmp::Reverse((_, u))) = heap.pop() {
            if u == to { break; }
            for &v in &self.cells[u].neighbors {
                if v != to && !passable(&self.cells[v]) { continue; }
                let w = ((self.cells[u].x - self.cells[v].x).powi(2)
                    + (self.cells[u].y - self.cells[v].y).powi(2)).sqrt() * cost(&self.cells[v]);
                if dist[u] + w < dist[v] {
                    dist[v] = dist[u] + w;
                    prev[v] = u;
                    heap.push(std::cmp::Reverse(((dist[v] * 1000.0) as u64, v)));
                }
            }
        }
        if prev[to] == usize::MAX { return None; }
        let mut path = vec![to];
        let mut cur = to;
        while cur != from { cur = prev[cur]; path.push(cur); }
        path.reverse();
        Some(path)
    }

    /// Join clicked waypoints into one neighbour-contiguous cell chain.
    pub fn chain_through(&self, waypoints: &[usize], land_only: bool) -> Option<Vec<usize>> {
        if waypoints.len() < 2 { return None; }
        let mut out: Vec<usize> = Vec::new();
        for pair in waypoints.windows(2) {
            let seg = self.path_cells(pair[0], pair[1], |c| !land_only || c.is_land())?;
            for c in seg {
                if out.last() != Some(&c) { out.push(c); }
            }
        }
        // A river passes each cell once: truncate loops instead of
        // dropping repeats (dropping breaks neighbour contiguity).
        let mut dedup: Vec<usize> = Vec::new();
        for c in out {
            if let Some(pos) = dedup.iter().position(|&x| x == c) {
                dedup.truncate(pos + 1);
            } else { dedup.push(c); }
        }
        let out = dedup;
        if out.len() < 2 { None } else { Some(out) }
    }

    fn river_length(&self, cells: &[usize]) -> f64 {
        let units: f64 = cells.windows(2).map(|w| {
            let (a, b) = (&self.cells[w[0]], &self.cells[w[1]]);
            ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
        }).sum();
        round2(units) // Azgaar stores map units; UI scales for display
    }

    /// Azgaar Rivers.create: cells source->mouth, parent = river owning
    /// the last cell (else itself), basin follows parent, unowned land
    /// cells take ownership. Name required (Azgaar auto-names; we ask).
    pub fn create_river(&mut self, cells: Vec<usize>, name: String) -> Option<u32> {
        if cells.len() < 2 || name.trim().is_empty() { return None; }
        let mut seen = std::collections::HashSet::new();
        if cells.iter().any(|&c| c >= self.cells.len() || !seen.insert(c)) { return None; }
        if !self.cells[cells[0]].is_land() { return None; }
        if cells.windows(2).any(|w| !self.cells[w[0]].neighbors.contains(&w[1])) { return None; }
        let id = self.rivers.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        let last_owner = self.cells[*cells.last().unwrap()].river_owner;
        let parent = if last_owner != 0
            && self.rivers.iter().any(|r| r.id == last_owner && !r.removed) { last_owner } else { id };
        let basin = if parent == id { id } else {
            self.rivers.iter().find(|r| r.id == parent).map(|r| if r.basin == 0 { parent } else { r.basin }).unwrap_or(parent)
        };
        let mouth = if parent == id { *cells.last().unwrap() } else { cells[cells.len() - 2] };
        // Claim unowned land cells; flux carries downstream (syncCells).
        let mut upstream = 0.0f64;
        for &c in &cells {
            if !self.cells[c].is_land() { continue; }
            if self.cells[c].river_owner == 0 {
                self.cells[c].river_owner = id;
                self.cells[c].flux = self.cells[c].flux.max(upstream);
            }
            if self.cells[c].river_owner == id { upstream = self.cells[c].flux; }
        }
        let discharge = self.cells[mouth].flux;
        if parent != id {
            let last = *cells.last().unwrap();
            self.cells[last].confluence = self.cells[last].confluence.max(discharge);
        }
        let source_width = round2((self.cells[cells[0]].flux.max(1.0)).sqrt() / 250.0);
        let width_factor = 1.2;
        let width = round2((0.03 + discharge.max(0.0).sqrt() * 0.005) * width_factor / 1.2);
        let length = self.river_length(&cells);
        self.rivers.push(River {
            id, name: name.trim().to_string(), source: cells[0], mouth, cells,
            length, parent, basin, removed: false, discharge, width,
            group: "regular".into(), kind: "River".into(),
            width_factor, source_width: source_width.max(0.01),
        });
        Some(id)
    }

    /// Replace a river's course (point editing): cells it left are
    /// freed (flux reset to precipitation-ish 0/conf 0), cells it took
    /// carry its water — Azgaar Rivers.syncCells semantics.
    pub fn set_river_cells(&mut self, id: u32, cells: Vec<usize>) -> bool {
        if cells.len() < 2 { return false; }
        let mut seen = std::collections::HashSet::new();
        if cells.iter().any(|&c| c >= self.cells.len() || !seen.insert(c)) { return false; }
        if !self.cells[cells[0]].is_land() { return false; }
        if cells.windows(2).any(|w| !self.cells[w[0]].neighbors.contains(&w[1])) { return false; }
        if !self.rivers.iter().any(|r| r.id == id && !r.removed) { return false; }
        let course: std::collections::HashSet<usize> = cells.iter().copied().collect();
        for (i, cell) in self.cells.iter_mut().enumerate() {
            if cell.river_owner == id && !course.contains(&i) {
                cell.river_owner = 0;
                cell.flux = cell.precip;
                cell.confluence = 0.0;
            }
        }
        let mut upstream = 0.0f64;
        for &c in &cells {
            if !self.cells[c].is_land() { continue; }
            if self.cells[c].river_owner == 0 {
                self.cells[c].river_owner = id;
                self.cells[c].flux = self.cells[c].flux.max(upstream);
            }
            if self.cells[c].river_owner == id { upstream = self.cells[c].flux; }
        }
        let last_owner = self.cells[*cells.last().unwrap()].river_owner;
        // Refuse parent cycles: ending on own tributary would make
        // id -> tributary -> id (Azgaar getBasin recurses unguarded).
        let mut cycle = false;
        let mut cur = last_owner;
        for _ in 0..self.rivers.len() + 1 {
            if cur == 0 || cur == id { cycle = cur == id; break; }
            cur = self.rivers.iter().find(|r| r.id == cur).map(|r| r.parent).unwrap_or(0);
            if cur == last_owner { cycle = true; break; }
        }
        let parent = if last_owner != 0 && last_owner != id && !cycle { last_owner } else { id };
        let basin = if parent == id { id } else {
            self.rivers.iter().find(|r| r.id == parent).map(|r| if r.basin == 0 { parent } else { r.basin }).unwrap_or(parent)
        };
        let mouth = if parent == id { *cells.last().unwrap() } else { cells[cells.len() - 2] };
        let discharge = self.cells[mouth].flux;
        let length = self.river_length(&cells);
        if let Some(r) = self.rivers.iter_mut().find(|r| r.id == id) {
            r.source = cells[0];
            r.mouth = mouth;
            r.cells = cells;
            r.parent = parent;
            r.basin = basin;
            r.discharge = discharge;
            r.length = length;
            r.width = round2((0.03 + discharge.max(0.0).sqrt() * 0.005) * r.width_factor.max(0.1) / 1.2);
        }
        // Whole downstream chain follows the new basin (Azgaar setParent).
        loop {
            let mut changed = false;
            let basins: std::collections::HashMap<u32, u32> = self.rivers.iter()
                .filter(|r| !r.removed).map(|r| (r.id, r.basin)).collect();
            for r in self.rivers.iter_mut().filter(|r| !r.removed && r.parent != r.id && r.parent != 0) {
                if let Some(&b) = basins.get(&r.parent) {
                    if r.basin != b { r.basin = b; changed = true; }
                }
            }
            if !changed { break; }
        }
        true
    }

    fn route_length(points: &[(f64, f64)]) -> f64 {
        round2(points.windows(2).map(|w|
            ((w[0].0 - w[1].0).powi(2) + (w[0].1 - w[1].1).powi(2)).sqrt()).sum())
    }

    /// Azgaar Routes.create: points [x,y] each snapped to its cell.
    pub fn create_route(&mut self, points: Vec<(f64, f64)>, group: &str, name: String) -> Option<u32> {
        if points.len() < 2 || !ROUTE_GROUPS.contains(&group) { return None; }
        if points.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) { return None; }
        let point_cells: Vec<usize> = points.iter()
            .map(|p| self.cell_at(p.0, p.1)).collect::<Option<Vec<_>>>()?;
        let feature = self.cells[point_cells[0]].feature;
        let id = self.routes.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        let length = Self::route_length(&points);
        self.routes.push(Route {
            id, group: group.to_string(),
            name: if name.trim().is_empty() { format!("Route {id}") } else { name.trim().to_string() },
            points, point_cells, feature, length, removed: false,
        });
        Some(id)
    }

    /// Azgaar Routes.add: cheapest cell path between two towns —
    /// land for roads/trails, water for searoutes.
    pub fn create_route_between_burgs(&mut self, from: u32, to: u32, group: &str, name: String) -> Option<u32> {
        if from == to || !ROUTE_GROUPS.contains(&group) { return None; }
        let a = self.burgs.iter().find(|b| b.id == from && !b.removed)?.clone();
        let b = self.burgs.iter().find(|b| b.id == to && !b.removed)?.clone();
        let sea = group == "searoutes";
        let cells = if sea {
            self.path_cells(a.cell, b.cell, |c| !c.is_land())?
        } else {
            // Height-aware: roads avoid ranges (Azgaar getLandPathCost
            // spirit; impassable/habitability not modelled).
            self.path_cells_cost(a.cell, b.cell, |c| c.is_land(),
                |c| 1.0 + (c.height - SEA_LEVEL).max(0.0) / 18.0)?
        };
        if cells.len() < 2 { return None; }
        let mut points: Vec<(f64, f64)> = cells.iter().map(|&c| (self.cells[c].x, self.cells[c].y)).collect();
        points[0] = (a.x, a.y);
        *points.last_mut().unwrap() = (b.x, b.y);
        let feature = self.cells[a.cell].feature;
        let id = self.routes.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        let length = Self::route_length(&points);
        self.routes.push(Route {
            id, group: group.to_string(),
            name: if name.trim().is_empty() { format!("{}–{} {}", a.name, b.name,
                if sea { "sea route" } else if group == "roads" { "road" } else { "trail" }) }
                else { name.trim().to_string() },
            points, point_cells: cells, feature, length, removed: false,
        });
        Some(id)
    }

    /// Replace a route's points (point editing); cells re-derived.
    pub fn set_route_points(&mut self, id: u32, points: Vec<(f64, f64)>) -> bool {
        if points.len() < 2 || points.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) { return false; }
        let Some(point_cells) = points.iter().map(|p| self.cell_at(p.0, p.1)).collect::<Option<Vec<_>>>()
            else { return false };
        let feature = self.cells[point_cells[0]].feature;
        let length = Self::route_length(&points);
        if let Some(r) = self.routes.iter_mut().find(|r| r.id == id && !r.removed) {
            r.points = points;
            r.point_cells = point_cells;
            r.feature = feature;
            r.length = length;
            true
        } else { false }
    }

    /// Azgaar Cultures.add: new culture centred on a land cell,
    /// origins = culture it split from. Cells are painted afterwards.
    pub fn create_culture(&mut self, name: String, color: [u8; 3], center: usize) -> Option<u32> {
        if name.trim().is_empty() || center >= self.cells.len() || !self.cells[center].is_land() { return None; }
        if self.name_taken("culture", name.trim(), 0) { return None; }
        if self.cultures.iter().any(|c| !c.removed && c.center == Some(center)) { return None; }
        let id = (self.raw_cultures.len() as u32)
            .max(self.cultures.iter().map(|c| c.id + 1).max().unwrap_or(1));
        let origin = self.cells[center].culture;
        let base = self.cultures.iter().find(|c| c.id == origin && !c.removed)
            .map(|c| c.base.clone()).filter(|b| !b.is_empty()).unwrap_or_else(|| "english".into());
        // Unique 2-letter code, Azgaar abbreviate-style.
        let letters: Vec<char> = name.chars().filter(|c| c.is_alphabetic()).collect();
        let mut code = String::new();
        if let Some(f) = letters.first() { code.push(f.to_ascii_uppercase()); }
        for ch in letters.iter().skip(1) {
            let cand = format!("{code}{}", ch.to_ascii_lowercase());
            if !self.cultures.iter().any(|c| c.code == cand) { code = cand; break; }
        }
        if code.len() < 2 { code.push('x'); }
        self.cultures.push(Culture {
            id, name: name.trim().to_string(), color, kind: "Generic".into(),
            expansionism: 1.0, code, center: Some(center), base, origins: vec![origin], removed: false,
        });
        Some(id)
    }

    /// Azgaar Cultures.remove: cells/burgs fall back to Wildlands (0),
    /// record tombstoned. Wildlands itself cannot be removed.
    pub fn delete_culture(&mut self, id: u32) -> bool {
        if id == 0 || !self.cultures.iter().any(|c| c.id == id && !c.removed) { return false; }
        for cell in &mut self.cells {
            if cell.culture == id { cell.culture = 0; }
        }
        for b in &mut self.burgs {
            if b.culture == id { b.culture = 0; }
        }
        if let Some(c) = self.cultures.iter_mut().find(|c| c.id == id) { c.removed = true; }
        true
    }

    pub fn active_rivers(&self) -> impl Iterator<Item = &River> {
        self.rivers.iter().filter(|r| !r.removed)
    }
    pub fn active_routes(&self) -> impl Iterator<Item = &Route> {
        self.routes.iter().filter(|r| !r.removed)
    }

    /// Raise/lower terrain within radius; writes through to grid heights on save.
    pub fn paint_height(&mut self, x: f64, y: f64, radius: f64, delta: f64) -> usize {
        let mut changed = 0;
        for cell in &mut self.cells {
            if (cell.x - x).powi(2) + (cell.y - y).powi(2) <= radius * radius {
                // Never cross sea level: that would change pack-cell
                // reconstruction and corrupt every index in the file.
                let (lo, hi) = if cell.height >= SEA_LEVEL {
                    (SEA_LEVEL, 100.0)
                } else {
                    (0.0, SEA_LEVEL - 0.1)
                };
                let new_h = (cell.height + delta).clamp(lo, hi);
                if (new_h - cell.height).abs() > f64::EPSILON {
                    cell.height = new_h;
                    if let Some(gh) = self.grid_heights.get_mut(cell.grid) {
                        *gh = cell.height;
                    }
                    changed += 1;
                }
            }
        }
        changed
    }



    /// Creator height levels (pass 33): named sea/land bands the
    /// brush palette offers, Azgaar height units (sea level 20).
    pub const HEIGHT_LEVELS: [(&'static str, f64); 9] = [
        ("Deep ocean", 2.0), ("Ocean", 8.0), ("Shallow sea", 15.0),
        ("Lowland", 24.0), ("Plains", 32.0), ("Hills", 44.0),
        ("Highlands", 56.0), ("Mountains", 72.0), ("Peaks", 88.0),
    ];

    /// One creator stroke over grid points (pass 33). Modes:
    /// SetLevel (blend to target), Raise/Lower (delta = amount),
    /// Flatten (strong blend to target), Smooth (neighbour mean).
    /// Crossing sea level either way rebuilds pack/features via
    /// with_coastline, preserving entities where possible; a
    /// stroke that stays on one side edits heights in place.
    /// Returns (new map, grid points changed, rebuilt?).
    pub fn creator_stroke(&self, points: &[(f64, f64)], radius: f64,
                          mode: CreatorMode, target: f64, amount: f64)
        -> Result<(MapData, usize, bool)> {
        if mode == CreatorMode::LassoFill {
            return self.creator_fill_polygon(points, target);
        }
        if points.is_empty() || !radius.is_finite() || radius <= 0.0 {
            return Err(MapError::Format("creator stroke: no points or bad radius".into()));
        }
        let mut heights = self.grid_heights.clone();
        // Smooth needs grid neighbours; compute once per stroke.
        let neigh = if mode == CreatorMode::Smooth {
            voronoi_neighbors(&self.grid_points, &self.grid_boundary).0
        } else { Vec::new() };
        let orig = heights.clone();
        let mut changed = 0usize;
        for i in 0..self.grid_points.len() {
            let (gx, gy) = self.grid_points[i];
            // Distance to the stroke polyline (segments, not just
            // vertices, so fast strokes have no gaps).
            let mut dmin = f64::MAX;
            if points.len() == 1 {
                dmin = (gx - points[0].0).hypot(gy - points[0].1);
            }
            for w in points.windows(2) {
                let (ax, ay) = w[0]; let (bx, by) = w[1];
                let (dx, dy) = (bx - ax, by - ay);
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 {
                    (((gx - ax) * dx + (gy - ay) * dy) / len2).clamp(0.0, 1.0)
                } else { 0.0 };
                dmin = dmin.min((gx - (ax + dx * t)).hypot(gy - (ay + dy * t)));
            }
            if dmin > radius { continue; }
            // Smooth falloff: full strength inside 55% radius.
            let f = if dmin <= radius * 0.55 { 1.0 }
                else { 1.0 - (dmin - radius * 0.55) / (radius * 0.45) };
            let h = orig[i];
            let new_h = match mode {
                CreatorMode::SetLevel => h + (target.clamp(0.0, 100.0) - h) * f,
                CreatorMode::Flatten => h + (target.clamp(0.0, 100.0) - h) * (0.35 + 0.65 * f),
                CreatorMode::Erase => if h > 8.0 { h + (8.0 - h) * (f * 1.8).min(1.0) } else { h },
                CreatorMode::LassoFill => h, // handled above
                CreatorMode::Raise => h + amount.abs() * f,
                CreatorMode::Lower => h - amount.abs() * f,
                CreatorMode::Smooth => {
                    let ns = &neigh[i];
                    if ns.is_empty() { h } else {
                        let mean = (h + ns.iter().map(|&j| orig[j]).sum::<f64>())
                            / (ns.len() + 1) as f64;
                        h + (mean - h) * f
                    }
                }
            }.clamp(0.0, 100.0);
            if (new_h - h).abs() > 0.01 { heights[i] = new_h; changed += 1; }
        }
        if changed == 0 {
            return Ok((self.clone(), 0, false));
        }
        let crosses = heights.iter().zip(&orig)
            .any(|(n, o)| (*n >= SEA_LEVEL) != (*o >= SEA_LEVEL));
        if crosses {
            let (map, _) = self.with_coastline(&heights)?;
            Ok((map, changed, true))
        } else {
            let mut map = self.clone();
            map.grid_heights = heights;
            for cell in &mut map.cells {
                if let Some(&h) = map.grid_heights.get(cell.grid) { cell.height = h; }
            }
            Ok((map, changed, false))
        }
    }

    /// Fill a polygon (map coords) to a height level — the
    /// scripted-outline creator primitive (Germany test) and a
    /// future lasso fill. Rebuilds coastline if it crosses sea.
    pub fn creator_fill_polygon(&self, polygon: &[(f64, f64)], target: f64)
        -> Result<(MapData, usize, bool)> {
        self.creator_fill_polygons(&[polygon.to_vec()], target)
    }

    /// Fill the union of polygons in ONE rebuild (pass 36 critic:
    /// Europe template was 7 sequential pack rebuilds).
    pub fn creator_fill_polygons(&self, polygons: &[Vec<(f64, f64)>], target: f64)
        -> Result<(MapData, usize, bool)> {
        if polygons.iter().all(|p| p.len() < 3) {
            return Err(MapError::Format("creator fill: polygon needs 3+ points".into()));
        }
        let inside = |x: f64, y: f64| polygons.iter().filter(|p| p.len() >= 3).any(|polygon| {
            let mut c = false;
            let mut j = polygon.len() - 1;
            for i in 0..polygon.len() {
                let (xi, yi) = polygon[i]; let (xj, yj) = polygon[j];
                if (yi > y) != (yj > y)
                    && x < (xj - xi) * (y - yi) / (yj - yi) + xi { c = !c; }
                j = i;
            }
            c
        });
        let mut heights = self.grid_heights.clone();
        let mut changed = 0usize;
        for (i, &(gx, gy)) in self.grid_points.iter().enumerate() {
            if inside(gx, gy) && (heights[i] - target).abs() > 0.01 {
                heights[i] = target.clamp(0.0, 100.0);
                changed += 1;
            }
        }
        if changed == 0 { return Ok((self.clone(), 0, false)); }
        let crosses = heights.iter().zip(&self.grid_heights)
            .any(|(n, o)| (*n >= SEA_LEVEL) != (*o >= SEA_LEVEL));
        if crosses {
            let (map, _) = self.with_coastline(&heights)?;
            Ok((map, changed, true))
        } else {
            let mut map = self.clone();
            map.grid_heights = heights;
            for cell in &mut map.cells {
                if let Some(&h) = map.grid_heights.get(cell.grid) { cell.height = h; }
            }
            Ok((map, changed, false))
        }
    }

    /// Apply world climate/coordinate settings. Optionally recompute
    /// grid temperature/precipitation from latitude+height (precip
    /// pattern rescaled by the precipitation change, preserving the
    /// existing wind/coast pattern; winds themselves are stored for
    /// Azgaar) and optionally re-derive biomes from temp/precip —
    /// that overwrites painted biomes (e.g. a hand-painted desert),
    /// so it is opt-in. Returns (biome cells changed, temp range).
    pub fn set_world(&mut self, new: WorldSettings, recompute_climate: bool,
                     recompute_biomes: bool) -> Option<(usize, f64, f64)> {
        if !new.valid() { return None; }
        let old_precip = self.climate_applied_precip;
        self.world = new;
        // Azgaar derives mapSize from the latitude span (latT = 1.8 x
        // mapSize in ARE); keep them consistent instead of letting
        // the modal edit both independently.
        self.world.map_size = ((self.world.lat_n - self.world.lat_s).abs() / 1.8).clamp(0.1, 100.0);
        self.world_dirty = true;
        if !recompute_climate && !recompute_biomes {
            let (lo, hi) = self.grid_temp.iter().fold((f64::MAX, f64::MIN),
                |(lo, hi), &t| (lo.min(t), hi.max(t)));
            return Some((0, lo, hi));
        }
        if recompute_climate {
            let w = self.world.clone();
            let ratio = if old_precip > 0.5 { w.precipitation / old_precip } else { 1.0 };
            for i in 0..self.grid_points.len() {
                let (x, y) = self.grid_points[i];
                let _ = x;
                let lat = w.lat_at(y, self.height);
                // Unified zonal shape (pass 30): same table the
                // climate-situate panel shows, rescaled between
                // this map's equator/pole anchors.
                let sea = crate::earth::sea_level_temp_c(
                    lat, w.equator, w.north_pole, w.south_pole);
                let h = self.grid_heights.get(i).copied().unwrap_or(0.0);
                let lapse = if h > SEA_LEVEL { (h - SEA_LEVEL) * 0.22 } else { 0.0 };
                self.grid_temp[i] = (sea - lapse).round();
                // Ocean precipitation is Azgaar's evaporation source:
                // scale it too, never zero it.
                self.grid_prec[i] = (self.grid_prec[i] * ratio).clamp(0.0, 255.0).round();
            }
            for cell in &mut self.cells {
                cell.precip = self.grid_prec.get(cell.grid).copied().unwrap_or(0.0);
            }
            self.climate_applied_precip = self.world.precipitation;
        }
        let mut changed = 0;
        if recompute_biomes {
            for i in 0..self.cells.len() {
                let (h, grid) = (self.cells[i].height, self.cells[i].grid);
                let temp = self.grid_temp.get(grid).copied().unwrap_or(10.0);
                let prec = self.grid_prec.get(grid).copied().unwrap_or(0.0);
                if let Some(b) = self.biome_for(temp, prec, h) {
                    if self.cells[i].biome != b { self.cells[i].biome = b; changed += 1; }
                }
            }
        }
        let (lo, hi) = self.grid_temp.iter().fold((f64::MAX, f64::MIN),
            |(lo, hi), &t| (lo.min(t), hi.max(t)));
        Some((changed, lo, hi))
    }

    /// Whittaker-style biome from temperature/precipitation/height,
    /// matched by biome name so custom sets keep unknown cells.
    fn biome_for(&self, temp: f64, prec: f64, height: f64) -> Option<u32> {
        let name = if height < SEA_LEVEL { "Marine" }
            else if temp < -5.0 { "Glacier" }
            else if temp < 0.0 { "Tundra" }
            else if height <= 24.0 && prec >= 35.0 && temp > 5.0 { "Wetland" }
            else if temp >= 25.0 {
                if prec < 8.0 { "Hot desert" } else if prec < 20.0 { "Savanna" }
                else if prec < 35.0 { "Tropical seasonal forest" } else { "Tropical rainforest" }
            } else if temp >= 18.0 {
                if prec < 6.0 { "Hot desert" } else if prec < 15.0 { "Grassland" }
                else if prec < 30.0 { "Temperate deciduous forest" } else { "Temperate rainforest" }
            } else if temp >= 10.0 {
                if prec < 5.0 { "Cold desert" } else if prec < 12.0 { "Grassland" }
                else if prec < 25.0 { "Temperate deciduous forest" } else { "Temperate rainforest" }
            } else if prec < 5.0 { "Cold desert" }
            else if prec < 18.0 { "Taiga" } else { "Temperate deciduous forest" };
        self.biomes.iter().find(|b| b.name == name).map(|b| b.id)
    }

    pub fn grid_temp_range(&self) -> (f64, f64) {
        self.grid_temp.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &t| (lo.min(t), hi.max(t)))
    }

    /// Exact flip/rotate: every cell/entity index is preserved, only
    /// coordinates change. Coordinate-bearing records are rewritten,
    /// the result reparsed and integrity/spike-checked before it is
    /// returned; on any failure the original map is untouched.
    /// Climate/coordinate settings stay with the frame (content moves
    /// within it), matching a mirror/rotate of the map itself.
    /// Azgaar's own Transform resamples destructively instead.
    pub fn transformed(&self, t: Transform) -> Result<MapData> {
        let (w, h) = (self.width, self.height);
        let (nw, nh) = if t.swaps_axes() { (h, w) } else { (w, h) };
        let mut lines = self.lines.clone();
        let xy = |v: &mut Value| {
            if let (Some(x), Some(y)) = (v["x"].as_f64(), v["y"].as_f64()) {
                let (nx, ny) = t.apply(x, y, w, h);
                v["x"] = Value::from(round2(nx));
                v["y"] = Value::from(round2(ny));
            }
        };
        let pts = |v: &mut Value| {
            if let Some(a) = v.as_array_mut() {
                for p in a.iter_mut() {
                    if let Some(pa) = p.as_array_mut() {
                        if pa.len() >= 2 {
                            if let (Some(x), Some(y)) = (pa[0].as_f64(), pa[1].as_f64()) {
                                let (nx, ny) = t.apply(x, y, w, h);
                                pa[0] = Value::from(round2(nx));
                                pa[1] = Value::from(round2(ny));
                            }
                        }
                    }
                }
            }
        };
        // Flat [x, y] pair (state/province pole).
        let flat = |v: &mut Value| {
            if let Some(a) = v.as_array_mut() {
                if a.len() >= 2 {
                    if let (Some(x), Some(y)) = (a[0].as_f64(), a[1].as_f64()) {
                        let (nx, ny) = t.apply(x, y, w, h);
                        a[0] = Value::from(round2(nx));
                        a[1] = Value::from(round2(ny));
                    }
                }
            }
        };
        // JS-written records can contain lone-surrogate escapes
        // (ARE markers do) that serde_json rejects. Sanitize those
        // to U+FFFD so the record can be transformed at all; any
        // other parse failure aborts loudly instead of silently
        // leaving coordinates untransformed.
        let parse_rec = |line: &str, off: usize| -> Result<Value> {
            let mut clean = String::with_capacity(line.len());
            let bytes = line.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 5 < bytes.len() && bytes[i + 1] == b'u'
                    && bytes[i + 2..i + 6].iter().all(|b| b.is_ascii_hexdigit()) {
                    if let Ok(code) = u32::from_str_radix(&line[i + 2..i + 6], 16) {
                        if (0xD800..0xE000).contains(&code) {
                            // Keep a valid surrogate pair intact.
                            let paired = code < 0xDC00 && i + 11 < bytes.len()
                                && bytes[i + 6] == b'\\' && bytes[i + 7] == b'u'
                                && bytes[i + 8..i + 12].iter().all(|b| b.is_ascii_hexdigit())
                                && u32::from_str_radix(&line[i + 8..i + 12], 16)
                                    .map(|c| (0xDC00..0xE000).contains(&c)).unwrap_or(false);
                            if !paired {
                                clean.push_str("\\ufffd");
                                i += 6;
                                continue;
                            }
                        }
                    }
                }
                let ch_len = line[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                clean.push_str(&line[i..i + ch_len]);
                i += ch_len;
            }
            serde_json::from_str(&clean).map_err(|e| MapError::Format(format!(
                "transform aborted: record +{off} unparseable ({e})")))
        };
        // Header + settings graph size.
        {
            let mut parts: Vec<String> = lines[0].split('|').map(|s| s.to_string()).collect();
            if parts.len() > 5 {
                parts[4] = format!("{}", nw as i64);
                parts[5] = format!("{}", nh as i64);
                lines[0] = parts.join("|");
            }
            if let Ok(mut settings) = serde_json::from_str::<Value>(&lines[1]) {
                settings["graph"]["width"] = Value::from(nw as i64);
                settings["graph"]["height"] = Value::from(nh as i64);
                lines[1] = settings.to_string();
            }
            // Stored SVG is redrawn by Azgaar from data; keep its
            // declared size honest at least. Custom label/legend
            // placement inside the stored SVG stays stale until
            // Azgaar resaves (true of every FG edit).
            for l in lines.iter_mut().take(self.grid_line) {
                if l.contains("<svg") {
                    *l = l.replace(&format!("width=\"{}\"", w as i64), &format!("width=\"{}\"", nw as i64))
                          .replace(&format!("height=\"{}\"", h as i64), &format!("height=\"{}\"", nh as i64));
                }
            }
        }
        // Grid record: points, boundary, dimensions. Azgaar finds
        // this record by its {"spacing" prefix, so emit spacing
        // first instead of serde_json's sorted keys.
        {
            let mut grid: Value = parse_rec(&lines[self.grid_line].clone(), 0)?;
            pts(&mut grid["points"]);
            pts(&mut grid["boundary"]);
            if t.swaps_axes() {
                let (cx, cy) = (grid["cellsX"].clone(), grid["cellsY"].clone());
                grid["cellsX"] = cy; grid["cellsY"] = cx;
            }
            if let Some(feats) = grid["features"].as_array_mut() {
                for f in feats.iter_mut() {
                    if let Some(o) = f.as_object_mut() { o.remove("shoreline"); }
                }
            }
            let spacing = grid["spacing"].clone();
            if let Some(o) = grid.as_object_mut() { o.remove("spacing"); }
            let rest = grid.to_string();
            lines[self.grid_line] = format!(
                "{{\"spacing\":{},{}", spacing, &rest[1..]);
        }
        // Coordinate-bearing entity records (grid-relative offsets).
        for off in [8usize, 9, 24, 26, 29, 31, 40, 43, 46] {
            let idx = self.grid_line + off;
            if idx >= lines.len() || lines[idx].trim().is_empty() { continue; }
            let mut v = parse_rec(&lines[idx].clone(), off)?;
            match off {
                8 => if let Some(a) = v.as_array_mut() { // states: pole + regiments
                    for e in a.iter_mut() {
                        flat(&mut e["pole"]);
                        if let Some(regs) = e["military"].as_array_mut() {
                            for r in regs.iter_mut() {
                                xy(r);
                                if let (Some(bx), Some(by)) = (r["bx"].as_f64(), r["by"].as_f64()) {
                                    let (nx, ny) = t.apply(bx, by, w, h);
                                    r["bx"] = Value::from(round2(nx));
                                    r["by"] = Value::from(round2(ny));
                                }
                                if let Some(a) = r["a"].as_f64() {
                                    r["a"] = Value::from(round2(t.angle(a)));
                                }
                            }
                        }
                    }
                },
                9 | 29 | 43 => if let Some(a) = v.as_array_mut() { // burgs/markers/relief x,y
                    for e in a.iter_mut() { if e.is_object() { xy(e); } }
                },
                24 => if let Some(a) = v.as_array_mut() { // provinces: pole
                    for e in a.iter_mut() { if e.is_object() { flat(&mut e["pole"]); } }
                },
                26 | 31 => if let Some(a) = v.as_array_mut() { // rivers/routes points
                    for e in a.iter_mut() { pts(&mut e["points"]); }
                },
                40 => if let Some(a) = v.as_array_mut() { // rulers
                    for e in a.iter_mut() { pts(&mut e["points"]); }
                },
                46 => if let Some(a) = v.as_array_mut() { // journeys
                    for e in a.iter_mut() {
                        if let Some(segs) = e["segments"].as_array_mut() {
                            for seg in segs.iter_mut() { pts(&mut seg["points"]); }
                        }
                    }
                },
                _ => {}
            }
            lines[idx] = v.to_string();
        }
        // Pack-cell reconstruction order changes under mirror/rotate
        // (split-midpoint order follows angular neighbour order), so
        // ~200 pack indices swap with an adjacent split cell. Map
        // each original cell to the reconstructed cell at its
        // transformed position, then permute every pack-length CSV
        // record and remap cell-index references to match. Without
        // this, state/biome/etc. attach to the wrong neighbour.
        let text = lines.join("\r\n") + "\r\n";
        let probe = MapData::parse(&text)?;
        if probe.cells.len() != self.cells.len() {
            return Err(MapError::Format("transform aborted: cell count changed".into()));
        }
        let mapping: Vec<usize> = {
            let mut used = vec![false; probe.cells.len()];
            let mut map = vec![usize::MAX; self.cells.len()];
            // Greedy by ascending distance: exact matches first.
            let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
            for (i, c) in self.cells.iter().enumerate() {
                let (x, y) = t.apply(c.x, c.y, w, h);
                for (j, d) in probe.cells.iter().enumerate() {
                    let dist = (x - d.x).hypot(y - d.y);
                    if dist < self.spacing * 2.0 { pairs.push((dist, i, j)); }
                }
            }
            pairs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            for (_, i, j) in pairs {
                if map[i] == usize::MAX && !used[j] {
                    map[i] = j;
                    used[j] = true;
                }
            }
            if map.iter().any(|&j| j == usize::MAX) {
                return Err(MapError::Format(
                    "transform aborted: pack cells could not be matched after transform".into()));
            }
            map
        };
        let remap = |v: &mut Value| {
            if let Some(c) = v.as_u64() {
                if (c as usize) < mapping.len() {
                    *v = Value::from(mapping[c as usize]);
                }
            }
        };
        // Permute pack-length CSV records.
        for idx in (self.grid_line + 1)..lines.len() {
            let line = &lines[idx];
            if line.is_empty() || !line.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-')) {
                continue;
            }
            let vals: Vec<&str> = line.split(',').collect();
            if vals.len() != self.cells.len() { continue; }
            let mut out = vec![""; vals.len()];
            for (i, &j) in mapping.iter().enumerate() { out[j] = vals[i]; }
            lines[idx] = out.join(",");
        }
        // Remap cell-index references in JSON records.
        for off in [6usize, 7, 8, 9, 23, 24, 26, 29, 31, 32, 46] {
            let idx = self.grid_line + off;
            if idx >= lines.len() || lines[idx].trim().is_empty() { continue; }
            let mut v = parse_rec(&lines[idx].clone(), off)?;
            if let Some(a) = v.as_array_mut() {
                for e in a.iter_mut() {
                    if !e.is_object() { continue; }
                    for key in ["cell", "center", "source", "mouth", "firstCell", "outCell"] {
                        if e.get(key).is_some() { remap(&mut e[key]); }
                    }
                    if off == 32 { // zones: cells list
                        if let Some(cells) = e["cells"].as_array_mut() {
                            for c in cells.iter_mut() { remap(c); }
                        }
                    }
                    if off == 26 { // rivers: course cells (keep -1 terminals)
                        if let Some(cells) = e["cells"].as_array_mut() {
                            for c in cells.iter_mut() {
                                if c.as_i64().map(|n| n >= 0).unwrap_or(false) { remap(c); }
                            }
                        }
                    }
                    if off == 31 { // routes: point cells
                        if let Some(points) = e["points"].as_array_mut() {
                            for p in points.iter_mut() {
                                if let Some(pa) = p.as_array_mut() {
                                    if pa.len() >= 3 { remap(&mut pa[2]); }
                                }
                            }
                        }
                    }
                    if off == 46 { // journeys: segment from/to + point cells
                        if let Some(segs) = e["segments"].as_array_mut() {
                            for seg in segs.iter_mut() {
                                remap(&mut seg["from"]);
                                remap(&mut seg["to"]);
                                if let Some(points) = seg["points"].as_array_mut() {
                                    for p in points.iter_mut() {
                                        if let Some(pa) = p.as_array_mut() {
                                            if pa.len() >= 3 { remap(&mut pa[2]); }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            lines[idx] = v.to_string();
        }
        let text = lines.join("\r\n") + "\r\n";
        let mut map = MapData::parse(&text)?;
        // Winds rotate/mirror with the content.
        for wind in map.world.winds.iter_mut() { *wind = t.angle(*wind); }
        map.world_dirty = true;
        if map.cells.len() != self.cells.len()
            || map.active_burgs().count() != self.active_burgs().count()
            || map.active_states().count() != self.active_states().count()
            || map.active_rivers().count() != self.active_rivers().count()
            || map.active_routes().count() != self.active_routes().count()
            || map.width != nw || map.height != nh
            || map.integrity_error().is_some() {
            return Err(MapError::Format(format!(
                "transform aborted: integrity check failed ({:?})",
                map.integrity_error())));
        }
        // Outline spike check on the new geometry before committing.
        {
            let pack_pts: Vec<(f64, f64)> = map.cells.iter().map(|c| (c.x, c.y)).collect();
            let pack_feature: Vec<u32> = map.cells.iter().map(|c| c.feature).collect();
            let tri = pack_triangulation(&pack_pts, &map.grid_boundary);
            let mut fids: Vec<u32> = pack_feature.iter().copied().collect();
            fids.sort_unstable(); fids.dedup();
            for fid in fids {
                if fid == 0 { continue; }
                if map.feature_types.get(fid as usize).map(|t| t.as_str()) == Some("ocean") { continue; }
                if let Some((_, raw)) = feature_outline_tri(&tri, &pack_pts, &pack_feature, fid) {
                    let chain = clean_outline(&raw, &tri, &pack_pts, &pack_feature, fid, map.spacing);
                    let (seg, exc) = outline_spike_metric(&chain, &tri, &pack_pts, &pack_feature, fid);
                    if exc > map.spacing * 3.0 || seg > map.spacing * 6.0 {
                        return Err(MapError::Format(format!(
                            "transform aborted: feature {fid} outline seg {seg:.0}px excursion {exc:.0}px")));
                    }
                }
            }
        }
        map.geometry_dirty = true;
        // Decor follows the geometry (FG-only, re-parsed map has none).
        map.decor = self.decor.iter().map(|i| {
            let (x, y) = t.apply(i.x, i.y, w, h);
            crate::icons::PlacedIcon { x, y, ..*i }.clamped(nw, nh)
        }).collect();
        Ok(map)
    }


    /// Crop to a rectangle (map coordinates) at `scale` output px
    /// per input px (1 = same density, 2 = Azgaar-style ×2 submap).
    /// Entities intersecting the region are preserved with their
    /// ids; everything outside is tombstoned/filtered exactly as
    /// Azgaar deletion does. Undo is the caller's full snapshot.
    pub fn cropped(&self, x0: f64, y0: f64, x1: f64, y1: f64, scale: f64)
        -> Result<(MapData, SubmapReport)> {
        self.resample_region(x0, y0, x1, y1, scale, true, None)
    }

    /// Coastline rebuild (pass 33): new grid heights (aligned with
    /// the existing grid points, may cross sea level either way)
    /// -> types/features/pack rebuilt exactly as a submap, same
    /// canvas/grid/scale, entities remapped to nearest surviving
    /// land (burgs snap or drop, rivers/routes clip, kingdoms keep
    /// sampled territory). Undo is the caller's full snapshot.
    pub fn with_coastline(&self, heights: &[f64]) -> Result<(MapData, SubmapReport)> {
        if heights.len() != self.grid_points.len() {
            return Err(MapError::Format(format!(
                "coastline aborted: {} heights for {} grid points",
                heights.len(), self.grid_points.len())));
        }
        if heights.iter().any(|h| !h.is_finite()) {
            return Err(MapError::Format("coastline aborted: non-finite height".into()));
        }
        let clamped: Vec<f64> = heights.iter().map(|h| h.clamp(0.0, 100.0)).collect();
        self.resample_region(0.0, 0.0, self.width, self.height, 1.0, false, Some(&clamped))
    }

    /// Grid points + heights, for the coastline brush preview.
    pub fn grid_points_heights(&self) -> (&[(f64, f64)], &[f64]) {
        (&self.grid_points, &self.grid_heights)
    }

    /// Resample the whole canvas at `scale` (0.5 = half density,
    /// 2 = double density, same world extent and km scale).
    pub fn resampled(&self, scale: f64) -> Result<(MapData, SubmapReport)> {
        self.resample_region(0.0, 0.0, self.width, self.height, scale, false, None)
    }

    fn resample_region(&self, x0: f64, y0: f64, x1: f64, y1: f64,
                       scale: f64, submap: bool,
                       coast: Option<&[f64]>) -> Result<(MapData, SubmapReport)> {
        use std::collections::{HashMap, HashSet, VecDeque};
        let bad = |m: String| MapError::Format(m);
        if self.lines.len() <= self.grid_line + 50 {
            return Err(bad("submap aborted: map record layout too short".into()));
        }
        if ![x0, y0, x1, y1, scale].iter().all(|v| v.is_finite())
            || !(0.25..=4.0).contains(&scale) {
            return Err(bad("submap aborted: bad rectangle or scale (0.25–4)".into()));
        }
        let (x0, y0) = (x0.clamp(0.0, self.width), y0.clamp(0.0, self.height));
        let (x1, y1) = (x1.clamp(0.0, self.width), y1.clamp(0.0, self.height));
        if x1 - x0 < self.spacing * 4.0 || y1 - y0 < self.spacing * 4.0 {
            return Err(bad("submap aborted: region smaller than 4 cells".into()));
        }
        let out_w = ((x1 - x0) * scale).round();
        let out_h = ((y1 - y0) * scale).round();
        if out_w < 64.0 || out_h < 64.0 || out_w > 4000.0 || out_h > 4000.0 {
            return Err(bad(format!("submap aborted: output {out_w:.0}×{out_h:.0} out of range")));
        }
        let spacing = self.spacing;
        let (mut cells_x, mut cells_y) = (((out_w / spacing).round() as usize).max(4),
                                          ((out_h / spacing).round() as usize).max(4));
        if coast.is_some() {
            // Keep the exact grid: cellsX/Y from the saved record.
            if let Ok(g) = serde_json::from_str::<Value>(&self.lines[self.grid_line]) {
                cells_x = g["cellsX"].as_u64().unwrap_or(cells_x as u64) as usize;
                cells_y = g["cellsY"].as_u64().unwrap_or(cells_y as u64) as usize;
            }
        }
        if cells_x * cells_y > 60_000 {
            return Err(bad("submap aborted: over 60k grid points (lower the scale)".into()));
        }
        // Nearest original pack cell, bucketed by spacing.
        let mut buckets: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, c) in self.cells.iter().enumerate() {
            buckets.entry(((c.x / spacing).floor() as i32,
                           (c.y / spacing).floor() as i32)).or_default().push(i);
        }
        let nearest_pack = |sx: f64, sy: f64| -> usize {
            let (bx, by) = ((sx / spacing).floor() as i32, (sy / spacing).floor() as i32);
            let mut best = (f64::MAX, 0usize);
            for ring in 0..64i32 {
                for dx in -ring..=ring {
                    for dy in -ring..=ring {
                        if dx.abs() != ring && dy.abs() != ring { continue; }
                        if let Some(v) = buckets.get(&(bx + dx, by + dy)) {
                            for &i in v {
                                let c = &self.cells[i];
                                let d = (c.x - sx).powi(2) + (c.y - sy).powi(2);
                                if d < best.0 { best = (d, i); }
                            }
                        }
                    }
                }
                if best.0 < ((ring as f64) * spacing).powi(2) && ring > 0 { break; }
            }
            best.1
        };
        // New grid: deterministic jitter, Azgaar Grid.generate style.
        let mut rng: u64 = 0x9e3779b97f4a7c15u64
            ^ ((x0 * 100.0) as u64).wrapping_mul(0x100000001b3)
            ^ ((y0 * 100.0) as u64).rotate_left(17)
            ^ ((scale * 1000.0) as u64).rotate_left(31) | 1;
        let mut next = move || {
            rng ^= rng << 13; rng ^= rng >> 7; rng ^= rng << 17;
            (rng >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut points: Vec<(f64, f64)> = Vec::with_capacity(cells_x * cells_y);
        if coast.is_some() {
            points = self.grid_points.clone();
        } else {
        for row in 0..cells_y {
            for col in 0..cells_x {
                let x = ((col as f64 + 0.5) * out_w / cells_x as f64
                    + (next() - 0.5) * spacing * 0.9).clamp(1.0, out_w - 1.0);
                let y = ((row as f64 + 0.5) * out_h / cells_y as f64
                    + (next() - 0.5) * spacing * 0.9).clamp(1.0, out_h - 1.0);
                points.push((round2(x), round2(y)));
            }
        }
        }
        let mut boundary: Vec<(f64, f64)> = Vec::new();
        let step = spacing * 2.0;
        let mut bx = 0.0;
        while bx <= out_w { boundary.push((bx, -spacing)); boundary.push((bx, out_h + spacing)); bx += step; }
        let mut by = 0.0;
        while by <= out_h { boundary.push((-spacing, by)); boundary.push((out_w + spacing, by)); by += step; }
        if coast.is_some() && !self.grid_boundary.is_empty() {
            boundary = self.grid_boundary.clone();
        }
        let src = |x: f64, y: f64| (x0 + x / scale, y0 + y / scale);
        let n = points.len();
        let mut heights = vec![0.0f64; n];
        let mut temps = vec![10.0f64; n];
        let mut precs = vec![4.0f64; n];
        if let Some(coast_h) = coast {
            heights.copy_from_slice(coast_h);
            temps.copy_from_slice(&self.grid_temp[..n.min(self.grid_temp.len())]);
            precs.copy_from_slice(&self.grid_prec[..n.min(self.grid_prec.len())]);
        } else {
        for (i, &(x, y)) in points.iter().enumerate() {
            let (sx, sy) = src(x, y);
            let cell = &self.cells[nearest_pack(sx, sy)];
            heights[i] = self.grid_heights.get(cell.grid).copied().unwrap_or(cell.height);
            temps[i] = self.grid_temp.get(cell.grid).copied().unwrap_or(10.0);
            precs[i] = self.grid_prec.get(cell.grid).copied().unwrap_or(4.0);
        }
        }
        let (neigh, border, _) = voronoi_neighbors(&points, &boundary);
        if scale >= 2.0 {
            // Azgaar Resample.smoothHeightmap at scale >= 2.
            let old = heights.clone();
            for i in 0..n {
                let mut sum = old[i];
                for &j in &neigh[i] { sum += old[j]; }
                let mean = sum / (neigh[i].len() + 1) as f64;
                heights[i] = if old[i] < SEA_LEVEL { mean.min(SEA_LEVEL - 1.0) }
                    else { mean.max(SEA_LEVEL) };
            }
        }
        // Coast types + feature components (scaffold logic).
        let mut types = vec![0i64; n];
        let mut dist = vec![usize::MAX; n];
        let mut queue: VecDeque<usize> = Default::default();
        for i in 0..n {
            if heights[i] >= SEA_LEVEL {
                dist[i] = 0;
                if neigh[i].iter().any(|&j| heights[j] < SEA_LEVEL) { types[i] = 1; }
                queue.push_back(i);
            }
        }
        while let Some(u) = queue.pop_front() {
            for &v in &neigh[u] {
                if dist[v] == usize::MAX {
                    dist[v] = dist[u] + 1;
                    if heights[v] < SEA_LEVEL {
                        types[v] = if dist[v] <= 9 { -(dist[v] as i64) } else { 0 };
                    }
                    queue.push_back(v);
                }
            }
        }
        if coast.is_some() && heights.iter().all(|&h| h < SEA_LEVEL) {
            // Erased to open ocean: shallow types keep a pack
            // (deep-ocean-only grids reconstruct to zero cells).
            for t in types.iter_mut() { *t = -2; }
        }
        let mut feature_of = vec![0u32; n];
        let mut features: Vec<Value> = vec![Value::from(0)];
        for i in 0..n {
            if feature_of[i] != 0 { continue; }
            let land = heights[i] >= SEA_LEVEL;
            let id = features.len() as u32;
            let mut stack = vec![i];
            feature_of[i] = id;
            let mut cells = 0usize;
            let mut touches = false;
            while let Some(u) = stack.pop() {
                cells += 1;
                if border[u] { touches = true; }
                for &v in &neigh[u] {
                    if feature_of[v] == 0 && (heights[v] >= SEA_LEVEL) == land {
                        feature_of[v] = id;
                        stack.push(v);
                    }
                }
            }
            let (ftype, subtype) = if land { ("island", "continent") }
                else if touches { ("ocean", "ocean") } else { ("lake", "freshwater") };
            features.push(serde_json::json!({
                "i": id, "type": ftype, "land": land, "border": touches,
                "cells": cells, "firstCell": 0, "vertices": [], "area": 0,
                "shoreline": [], "height": 0, "tags": [], "subtype": subtype,
                "name": format!("{} {}", if land { "Landmass" }
                    else if ftype == "lake" { "Lake" } else { "Ocean" }, id)
            }));
        }
        if coast.is_some() {
            // Preserve Azgaar feature names (critic P0): match each
            // rebuilt feature to the nearest old feature of the
            // same type by centroid instead of "Landmass {id}".
            let old_feats: Vec<Value> = self.lines.get(self.grid_line + 6)
                .and_then(|l| serde_json::from_str::<Value>(l).ok())
                .and_then(|v| v.as_array().cloned()).unwrap_or_default();
            let old_centroid = |fid: u32| -> Option<(f64, f64)> {
                let cells: Vec<&Cell> = self.cells.iter().filter(|c| c.feature == fid).collect();
                if cells.is_empty() { return None; }
                Some((cells.iter().map(|c| c.x).sum::<f64>() / cells.len() as f64,
                      cells.iter().map(|c| c.y).sum::<f64>() / cells.len() as f64))
            };
            for f in features.iter_mut().skip(1) {
                let fid = f["i"].as_u64().unwrap_or(0) as u32;
                let ftype = f["type"].as_str().unwrap_or("").to_string();
                let mine: Vec<usize> = (0..n).filter(|&i| feature_of[i] == fid).collect();
                if mine.is_empty() { continue; }
                let (cx, cy) = (mine.iter().map(|&i| points[i].0).sum::<f64>() / mine.len() as f64,
                                mine.iter().map(|&i| points[i].1).sum::<f64>() / mine.len() as f64);
                let mut best: Option<(f64, String)> = None;
                for of in old_feats.iter().skip(1) {
                    if of["type"].as_str() != Some(ftype.as_str()) { continue; }
                    let Some(name) = of["name"].as_str() else { continue };
                    let ofid = of["i"].as_u64().unwrap_or(0) as u32;
                    if let Some((ox, oy)) = old_centroid(ofid) {
                        let d = (cx - ox).hypot(cy - oy);
                        if best.as_ref().map(|(bd, _)| d < *bd).unwrap_or(true) {
                            best = Some((d, name.to_string()));
                        }
                    }
                }
                if let Some((d, name)) = best {
                    if d < spacing * 12.0 { f["name"] = Value::String(name); }
                }
            }
        }
        // Pack reconstruction (parse rules) + sampled source cell.
        let split2 = spacing * spacing;
        let mut pack_grid: Vec<usize> = Vec::new();
        let mut pack_pts: Vec<(f64, f64)> = Vec::new();
        for i in 0..n {
            let (h, t) = (heights[i], types[i] as f64);
            if h < SEA_LEVEL && t != -1.0 && t != -2.0 { continue; }
            if t == -2.0 {
                let is_lake = features.get(feature_of[i] as usize)
                    .and_then(|f| f["type"].as_str()) == Some("lake");
                if i % 4 == 0 || is_lake { continue; }
            }
            pack_grid.push(i);
            pack_pts.push(points[i]);
            if (t == 1.0 || t == -1.0) && !border[i] {
                for &e in &neigh[i] {
                    if i > e || types[e] as f64 != t { continue; }
                    let (x, y) = points[i];
                    let (ex, ey) = points[e];
                    if (y - ey).powi(2) + (x - ex).powi(2) < split2 { continue; }
                    pack_grid.push(i);
                    pack_pts.push((((x + ex) / 2.0 * 10.0).round() / 10.0,
                                    ((y + ey) / 2.0 * 10.0).round() / 10.0));
                }
            }
        }
        let pack_n = pack_grid.len();
        let pack_src: Vec<usize> = pack_pts.iter().map(|&(x, y)| {
            let (sx, sy) = src(x, y);
            nearest_pack(sx, sy)
        }).collect();
        let pack_land: Vec<bool> = pack_grid.iter()
            .map(|&gi| heights[gi] >= SEA_LEVEL).collect();
        if coast.is_none() && pack_land.iter().filter(|&&l| l).count() < 10 {
            return Err(bad("submap aborted: region holds under 10 land cells".into()));
        }
        if pack_n == 0 {
            return Err(bad("rebuild aborted: no pack cells".into()));
        }
        for (pi, &gi) in pack_grid.iter().enumerate() {
            let fid = feature_of[gi] as usize;
            if let Some(f) = features.get_mut(fid) {
                let cur = f["packCells"].as_u64().unwrap_or(0);
                if cur == 0 { f["firstCell"] = Value::from(pi); }
                f["packCells"] = Value::from(cur + 1);
            }
        }
        for f in features.iter_mut().skip(1) {
            if let Some(o) = f.as_object_mut() {
                let pc = o.remove("packCells").and_then(|v| v.as_u64()).unwrap_or(0);
                o.insert("cells".into(), Value::from(pc));
                o.insert("area".into(), Value::from(
                    (pc as f64 * spacing * spacing / (scale * scale)) as u64));
            }
        }
        let mut pack_features = features.clone();
        {
            let pack_feature: Vec<u32> = pack_grid.iter().map(|&gi| feature_of[gi]).collect();
            let tri = pack_triangulation(&pack_pts, &boundary);
            for f in pack_features.iter_mut().skip(1) {
                let (fid, ftype) = (f["i"].as_u64().unwrap_or(0) as u32,
                                    f["type"].as_str().unwrap_or("").to_string());
                if ftype == "ocean" { continue; }
                f["group"] = Value::String(
                    if ftype == "lake" { "freshwater".into() } else { "sea_island".into() });
                match feature_outline_tri(&tri, &pack_pts, &pack_feature, fid) {
                    Some((start, raw)) => {
                        let mut chain = clean_outline(&raw, &tri, &pack_pts,
                                                      &pack_feature, fid, spacing);
                        if chain.len() < 3 {
                            return Err(bad(format!(
                                "submap aborted: feature {fid} outline too short")));
                        }
                        if ftype == "lake" { chain.reverse(); }
                        f["firstCell"] = Value::from(start);
                        f["vertices"] = serde_json::json!(chain);
                    }
                    None => return Err(bad(format!(
                        "submap aborted: feature {fid} outline failed"))),
                }
            }
        }
        // Sampled pack arrays.
        let area_ratio = 1.0 / (scale * scale);
        let sampled = |f: &dyn Fn(&Cell) -> f64| -> Vec<f64> {
            pack_src.iter().map(|&s| f(&self.cells[s])).collect()
        };
        let mut state_arr = sampled(&|c| c.state as f64);
        let mut culture_arr = sampled(&|c| c.culture as f64);
        let mut biome_arr = sampled(&|c| c.biome as f64);
        let mut province_arr = sampled(&|c| c.province as f64);
        let mut pop_arr = sampled(&|c| c.population * area_ratio);
        let flux_arr = sampled(&|c| c.flux);
        for i in 0..pack_n {
            if !pack_land[i] {
                state_arr[i] = 0.0; culture_arr[i] = 0.0;
                biome_arr[i] = 0.0; province_arr[i] = 0.0; pop_arr[i] = 0.0;
            } else if biome_arr[i] == 0.0 {
                biome_arr[i] = 6.0; // parse repair refines if needed
            }
            if province_arr[i] != 0.0 {
                let ok = self.provinces.iter().any(|p| p.id as f64 == province_arr[i]
                    && !p.removed && p.state as f64 == state_arr[i]);
                if !ok { province_arr[i] = 0.0; }
            }
        }
        let mut kept_states: HashSet<u32> = state_arr.iter()
            .map(|&v| v as u32).filter(|&v| v != 0).collect();
        let mut kept_cultures: HashSet<u32> = culture_arr.iter()
            .map(|&v| v as u32).filter(|&v| v != 0).collect();
        let kept_provinces: HashSet<u32> = province_arr.iter()
            .map(|&v| v as u32).filter(|&v| v != 0).collect();
        let inside = |x: f64, y: f64| x >= x0 && x <= x1 && y >= y0 && y <= y1;
        let proj = |x: f64, y: f64| (round2((x - x0) * scale), round2((y - y0) * scale));
        let nearest_new = |sx: f64, sy: f64| -> usize {
            let (px, py) = proj(sx, sy);
            pack_pts.iter().enumerate()
                .min_by(|(_, a), (_, b)| {
                    ((a.0 - px).powi(2) + (a.1 - py).powi(2))
                        .partial_cmp(&((b.0 - px).powi(2) + (b.1 - py).powi(2))).unwrap()
                }).map(|(i, _)| i).unwrap_or(0)
        };
        // Burgs: inside by position or by cell (port on the edge).
        let mut kept_burgs: HashSet<u32> = self.active_burgs()
            .filter(|b| inside(b.x, b.y)
                || self.cells.get(b.cell).map(|c| inside(c.x, c.y)).unwrap_or(false))
            .map(|b| b.id).collect();
        // Burg cells: nearest LAND cell (coastal burgs must not
        // land on water after resampling), collisions resolved
        // capital > population > id; losers relocate to a free
        // land cell nearby or are dropped from the submap.
        let mut burg_cells: HashMap<u32, usize> = HashMap::new();
        {
            let mut order: Vec<&Burg> = self.active_burgs()
                .filter(|b| kept_burgs.contains(&b.id)).collect();
            order.sort_by(|a, b| b.capital.cmp(&a.capital)
                .then(b.population.partial_cmp(&a.population).unwrap())
                .then(a.id.cmp(&b.id)));
            let mut claimed: HashSet<usize> = HashSet::new();
            let mut dropped: Vec<u32> = Vec::new();
            for b in order {
                let (px, py) = proj(b.x.clamp(x0, x1), b.y.clamp(y0, y1));
                let mut cands: Vec<(f64, usize)> = pack_pts.iter().enumerate()
                    .filter(|(i, _)| pack_land[*i])
                    .map(|(i, &(x, y))| ((x - px).powi(2) + (y - py).powi(2), i))
                    .filter(|(d, _)| *d <= (spacing * 3.0).powi(2))
                    .collect();
                cands.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                match cands.iter().find(|(_, i)| !claimed.contains(i)) {
                    Some(&(_, cell)) => { claimed.insert(cell); burg_cells.insert(b.id, cell); }
                    None => dropped.push(b.id),
                }
                // A burg keeps its kingdom/culture alive even if
                // sampling missed their cells.
                if b.state != 0 { kept_states.insert(b.state); }
                if b.culture != 0 { kept_cultures.insert(b.culture); }
            }
            for id in dropped { kept_burgs.remove(&id); }
            for b in self.active_burgs().filter(|b| kept_burgs.contains(&b.id)) {
                if let Some(&cell) = burg_cells.get(&b.id) {
                    if state_arr[cell] == 0.0 && b.state != 0 {
                        state_arr[cell] = b.state as f64;
                    }
                    if culture_arr[cell] == 0.0 && b.culture != 0 {
                        culture_arr[cell] = b.culture as f64;
                    }
                }
            }
        }
        // Rivers: longest contiguous in-region run, remapped and
        // neighbour-joined through the new pack graph.
        let (new_neigh, _, _) = voronoi_neighbors(&pack_pts, &boundary);
        let join_path = |a: usize, b: usize| -> Vec<usize> {
            if a == b { return vec![a]; }
            let mut prev = vec![usize::MAX; pack_n];
            let mut q: VecDeque<usize> = VecDeque::from([a]);
            prev[a] = a;
            while let Some(u) = q.pop_front() {
                if u == b { break; }
                for &v in &new_neigh[u] {
                    if prev[v] == usize::MAX { prev[v] = u; q.push_back(v); }
                }
            }
            if prev[b] == usize::MAX { return vec![a, b]; }
            let mut path = vec![b];
            let mut cur = b;
            while cur != a { cur = prev[cur]; path.push(cur); }
            path.reverse();
            path
        };
        let longest_run = |flags: &[bool]| -> (usize, usize) {
            let (mut best, mut cur) = ((0usize, 0usize), (0usize, 0usize));
            for (i, &f) in flags.iter().enumerate() {
                if f {
                    if cur.1 == 0 { cur.0 = i; }
                    cur.1 += 1;
                    if cur.1 > best.1 { best = cur; }
                } else { cur.1 = 0; }
            }
            best
        };
        let mut river_courses: HashMap<u32, Vec<usize>> = HashMap::new();
        for r in self.active_rivers() {
            let flags: Vec<bool> = r.cells.iter()
                .map(|&c| self.cells.get(c).map(|cell| inside(cell.x, cell.y))
                    .unwrap_or(false)).collect();
            let (start, len) = longest_run(&flags);
            if len < 2 { continue; }
            let mut course: Vec<usize> = Vec::new();
            for &c in &r.cells[start..start + len] {
                let cell = &self.cells[c];
                let mapped = nearest_new(cell.x, cell.y);
                if let Some(&last) = course.last() {
                    if last == mapped { continue; }
                    for step in join_path(last, mapped).into_iter().skip(1) {
                        if course.last() != Some(&step) { course.push(step); }
                    }
                } else { course.push(mapped); }
            }
            // Truncate loops (join paths can revisit cells).
            let mut dedup: Vec<usize> = Vec::new();
            for c in course {
                if let Some(pos) = dedup.iter().position(|&x| x == c) {
                    dedup.truncate(pos + 1);
                } else { dedup.push(c); }
            }
            if dedup.len() >= 2 { river_courses.insert(r.id, dedup); }
        }
        // Routes: longest contiguous in-region point run.
        let mut route_points: HashMap<u32, Vec<((f64, f64), usize)>> = HashMap::new();
        for r in self.active_routes() {
            let flags: Vec<bool> = r.points.iter().map(|&(x, y)| inside(x, y)).collect();
            let (start, len) = longest_run(&flags);
            if len < 2 { continue; }
            let mut pts: Vec<((f64, f64), usize)> = Vec::new();
            for &(x, y) in &r.points[start..start + len] {
                let cell = nearest_new(x, y);
                if pts.last().map(|&(_, c)| c) == Some(cell) { continue; }
                pts.push((proj(x, y), cell));
            }
            if pts.len() >= 2 { route_points.insert(r.id, pts); }
        }
        // Rewrite records.
        let mut lines = self.lines.clone();
        let gl = self.grid_line;
        let parse_rec = |line: &str| -> Option<Value> {
            // Sanitize lone surrogates (JS-written notes) like transform.
            let mut clean = String::with_capacity(line.len());
            let bytes = line.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 5 < bytes.len() && bytes[i + 1] == b'u'
                    && bytes[i + 2..i + 6].iter().all(|b| b.is_ascii_hexdigit()) {
                    if let Ok(code) = u32::from_str_radix(&line[i + 2..i + 6], 16) {
                        if (0xD800..0xE000).contains(&code) {
                            let paired = code < 0xDC00 && i + 11 < bytes.len()
                                && bytes[i + 6] == b'\\' && bytes[i + 7] == b'u'
                                && bytes[i + 8..i + 12].iter().all(|b| b.is_ascii_hexdigit())
                                && u32::from_str_radix(&line[i + 8..i + 12], 16)
                                    .map(|c| (0xDC00..0xE000).contains(&c)).unwrap_or(false);
                            if !paired { clean.push_str("\\ufffd"); i += 6; continue; }
                        }
                    }
                }
                let ch_len = line[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                clean.push_str(&line[i..i + ch_len]);
                i += ch_len;
            }
            serde_json::from_str(&clean).ok()
        };
        // Fail loud: a record we cannot parse must not survive
        // stale at full-map size in the cropped file.
        for off in [7usize, 8, 9, 23, 24, 26, 29, 31, 40] {
            let line = &lines[gl + off];
            if !line.trim().is_empty() && parse_rec(line).is_none() {
                return Err(bad(format!(
                    "submap aborted: entity record +{off} unparseable")));
            }
        }
        if parse_rec(&lines[1]).is_none() {
            return Err(bad("submap aborted: settings record unparseable".into()));
        }
        let new_name = if submap && !self.name.ends_with("(submap)") {
            format!("{} (submap)", self.name)
        } else { self.name.clone() };
        let lat_n = self.world.lat_at(y0, self.height);
        let lat_s = self.world.lat_at(y1, self.height);
        let lon_w = self.world.lon_at(x0, self.width);
        let lon_e = self.world.lon_at(x1, self.width);
        {
            let mut parts: Vec<String> = lines[0].split('|').map(|s| s.to_string()).collect();
            if parts.len() > 5 {
                parts[4] = format!("{}", out_w as i64);
                parts[5] = format!("{}", out_h as i64);
                lines[0] = parts.join("|");
            }
            if let Some(mut settings) = parse_rec(&lines[1].clone()) {
                settings["graph"]["width"] = Value::from(out_w as i64);
                settings["graph"]["height"] = Value::from(out_h as i64);
                settings["graph"]["points"] = Value::from(n);
                settings["lore"]["name"] = Value::String(new_name.clone());
                settings["units"]["distance"]["scale"] =
                    Value::from(self.distance_scale / scale);
                settings["geography"]["coordinates"]["latN"] = Value::from(round2(lat_n));
                settings["geography"]["coordinates"]["latS"] = Value::from(round2(lat_s));
                settings["geography"]["coordinates"]["lonW"] = Value::from(round2(lon_w));
                settings["geography"]["coordinates"]["lonE"] = Value::from(round2(lon_e));
                settings["geography"]["coordinates"]["latT"] =
                    Value::from(round2((lat_n - lat_s).abs()));
                settings["geography"]["coordinates"]["lonT"] =
                    Value::from(round2((lon_e - lon_w).abs()));
                settings["geography"]["mapSize"] =
                    Value::from(round2(((lat_n - lat_s).abs() / 1.8).clamp(0.1, 100.0)));
                lines[1] = settings.to_string();
            }
            for l in lines.iter_mut().take(gl) {
                if l.contains("<svg") {
                    *l = l.replace(&format!("width=\"{}\"", self.width as i64),
                                   &format!("width=\"{}\"", out_w as i64))
                          .replace(&format!("height=\"{}\"", self.height as i64),
                                   &format!("height=\"{}\"", out_h as i64));
                }
            }
        }
        let csv_f = |vals: &[f64]| vals.iter().map(|v| {
            if v.fract() == 0.0 { format!("{}", *v as i64) } else { format!("{v}") }
        }).collect::<Vec<_>>().join(",");
        let at = |lines: &mut Vec<String>, off: usize, val: String| {
            if gl + off < lines.len() { lines[gl + off] = val; }
        };
        at(&mut lines, 0, format!(
            "{{\"spacing\":{spacing},\"cellsX\":{cells_x},\"cellsY\":{cells_y},\"boundary\":{},\"points\":{},\"features\":{}}}",
            serde_json::to_string(&boundary).unwrap(),
            serde_json::to_string(&points).unwrap(),
            serde_json::to_string(&features).unwrap()));
        at(&mut lines, 1, csv_f(&heights));
        at(&mut lines, 2, csv_f(&precs));
        at(&mut lines, 3, feature_of.iter().map(|f| f.to_string())
            .collect::<Vec<_>>().join(","));
        at(&mut lines, 4, types.iter().map(|t| t.to_string())
            .collect::<Vec<_>>().join(","));
        at(&mut lines, 5, csv_f(&temps));
        at(&mut lines, 6, serde_json::to_string(&pack_features).unwrap());
        // Pack arrays (known + unknown sampled by source cell).
        at(&mut lines, 10, csv_f(&biome_arr));
        let mut burg_arr = vec![0.0f64; pack_n];
        for b in self.active_burgs().filter(|b| kept_burgs.contains(&b.id)) {
            if let Some(&cell) = burg_cells.get(&b.id) { burg_arr[cell] = b.id as f64; }
        }
        at(&mut lines, 11, csv_f(&burg_arr));
        at(&mut lines, 12, vec!["0".to_string(); pack_n].join(","));
        at(&mut lines, 13, csv_f(&culture_arr));
        at(&mut lines, 14, csv_f(&flux_arr));
        at(&mut lines, 15, csv_f(&pop_arr));
        let mut river_arr = vec![0.0f64; pack_n];
        for (&rid, course) in &river_courses {
            for &c in course { if river_arr[c] == 0.0 { river_arr[c] = rid as f64; } }
        }
        at(&mut lines, 16, csv_f(&river_arr));
        at(&mut lines, 19, csv_f(&state_arr));
        at(&mut lines, 21, csv_f(&province_arr));
        // Unknown/economy/religion pack arrays: scaffold defaults,
        // never sampled — religions/markets are cleared below, so
        // sampled ids would dangle. Same for untouched records.
        for off in [17usize, 18, 20, 34, 48, 49] {
            at(&mut lines, off, vec!["0".to_string(); pack_n].join(","));
        }
        at(&mut lines, 38, vec!["1".to_string(); pack_n].join(","));
        at(&mut lines, 22, String::new());
        at(&mut lines, 33, "[]".into());
        at(&mut lines, 35, String::new());
        at(&mut lines, 39, String::new());
        at(&mut lines, 41, "[]".into());
        at(&mut lines, 45, "{}".into());
        at(&mut lines, 47, "[]".into());
        // Entity records: shift/scale coordinates, filter outside.
        let shift_xy = |e: &mut Value| {
            if let (Some(x), Some(y)) = (e["x"].as_f64(), e["y"].as_f64()) {
                let (nx, ny) = proj(x, y);
                e["x"] = Value::from(nx);
                e["y"] = Value::from(ny);
            }
        };
        // Cultures (+7): centre remapped; non-intersecting tombstoned
        // after parse via removed flag.
        if let Some(mut v) = parse_rec(&lines[gl + 7].clone()) {
            if let Some(a) = v.as_array_mut() {
                for e in a.iter_mut() {
                    if !e.is_object() { continue; }
                    let id = e["i"].as_u64().unwrap_or(0) as u32;
                    e["area"] = Value::from(0);
                    if id != 0 && kept_cultures.contains(&id) {
                        // Centre = pack cell nearest the culture's
                        // centroid (was: first cell, often coastal).
                        let mine: Vec<usize> = (0..pack_n)
                            .filter(|&i| culture_arr[i] as u32 == id).collect();
                        let centre = if mine.is_empty() { 0 } else {
                            let (cx, cy) = (
                                mine.iter().map(|&i| pack_pts[i].0).sum::<f64>() / mine.len() as f64,
                                mine.iter().map(|&i| pack_pts[i].1).sum::<f64>() / mine.len() as f64);
                            *mine.iter().min_by(|&&a, &&b| {
                                (pack_pts[a].0 - cx).hypot(pack_pts[a].1 - cy)
                                    .partial_cmp(&(pack_pts[b].0 - cx).hypot(pack_pts[b].1 - cy))
                                    .unwrap()
                            }).unwrap()
                        };
                        e["center"] = Value::from(centre);
                    }
                }
            }
            lines[gl + 7] = v.to_string();
        }
        // States (+8): pole + regiments inside only (Azgaar drops
        // out-of-submap regiments rather than relocating them).
        if let Some(mut v) = parse_rec(&lines[gl + 8].clone()) {
            if let Some(a) = v.as_array_mut() {
                for e in a.iter_mut() {
                    if !e.is_object() { continue; }
                    if let Some(o) = e.as_object_mut() {
                        if let Some(econ) = o.get_mut("economy").and_then(|v| v.as_object_mut()) {
                            econ.remove("tariffs");
                        }
                    }
                    if let Some(pole) = e["pole"].as_array().cloned() {
                        if pole.len() >= 2 {
                            if let (Some(x), Some(y)) = (pole[0].as_f64(), pole[1].as_f64()) {
                                let (nx, ny) = proj(x.clamp(x0, x1), y.clamp(y0, y1));
                                e["pole"] = serde_json::json!([nx, ny]);
                            }
                        }
                    }
                    if let Some(regs) = e["military"].as_array_mut() {
                        regs.retain(|r| {
                            let (x, y) = (r["x"].as_f64().unwrap_or(-1.0),
                                          r["y"].as_f64().unwrap_or(-1.0));
                            inside(x, y)
                        });
                        for r in regs.iter_mut() {
                            shift_xy(r);
                            if let (Some(bx), Some(by)) = (r["bx"].as_f64(), r["by"].as_f64()) {
                                let (nx, ny) = proj(bx, by);
                                r["bx"] = Value::from(nx);
                                r["by"] = Value::from(ny);
                            }
                            if let (Some(x), Some(y)) = (r["x"].as_f64(), r["y"].as_f64()) {
                                r["cell"] = Value::from(nearest_new(
                                    x0 + x / scale, y0 + y / scale));
                            }
                        }
                    }
                }
            }
            lines[gl + 8] = v.to_string();
        }
        // Burgs (+9).
        if let Some(mut v) = parse_rec(&lines[gl + 9].clone()) {
            if let Some(a) = v.as_array_mut() {
                for e in a.iter_mut() {
                    if !e.is_object() { continue; }
                    let id = e["i"].as_u64().unwrap_or(0) as u32;
                    if let Some(o) = e.as_object_mut() {
                        o.remove("product");
                        o.remove("production");
                    }
                    if kept_burgs.contains(&id) {
                        if let Some(b) = self.burgs.iter().find(|b| b.id == id) {
                            let (nx, ny) = proj(b.x.clamp(x0, x1), b.y.clamp(y0, y1));
                            e["x"] = Value::from(nx);
                            e["y"] = Value::from(ny);
                            e["cell"] = Value::from(
                                burg_cells.get(&b.id).copied().unwrap_or(0));
                        }
                        if let Some(o) = e.as_object_mut() { o.remove("removed"); }
                    } else {
                        e["removed"] = Value::Bool(true);
                        e["capital"] = Value::from(0);
                    }
                }
            }
            lines[gl + 9] = v.to_string();
        }
        // Religions (+23): keep only the sentinel; aggregates of a
        // clipped religion would be stale (religions out of scope).
        if let Some(v) = parse_rec(&lines[gl + 23].clone()) {
            if let Some(mut first) = v.as_array().and_then(|a| a.first().cloned()) {
                if first.is_object() {
                    for k in ["cells", "area", "urban", "rural"] {
                        first[k] = Value::from(0);
                    }
                }
                lines[gl + 23] = format!("[{first}]");
            }
        }
        // Provinces (+24): pole clamped/shifted.
        if let Some(mut v) = parse_rec(&lines[gl + 24].clone()) {
            if let Some(a) = v.as_array_mut() {
                for e in a.iter_mut() {
                    if !e.is_object() { continue; }
                    if let Some(pole) = e["pole"].as_array().cloned() {
                        if pole.len() >= 2 {
                            if let (Some(x), Some(y)) = (pole[0].as_f64(), pole[1].as_f64()) {
                                let (nx, ny) = proj(x.clamp(x0, x1), y.clamp(y0, y1));
                                e["pole"] = serde_json::json!([nx, ny]);
                            }
                        }
                    }
                }
            }
            lines[gl + 24] = v.to_string();
        }
        // Rivers (+26): filtered to clipped courses.
        if let Some(mut v) = parse_rec(&lines[gl + 26].clone()) {
            if let Some(a) = v.as_array_mut() {
                a.retain(|e| e["i"].as_u64()
                    .map(|id| river_courses.contains_key(&(id as u32))).unwrap_or(false));
                for e in a.iter_mut() {
                    let id = e["i"].as_u64().unwrap_or(0) as u32;
                    let course = &river_courses[&id];
                    e["cells"] = serde_json::json!(course);
                    e["source"] = Value::from(course[0]);
                    e["mouth"] = Value::from(*course.last().unwrap());
                    let len: f64 = course.windows(2).map(|w| {
                        let (a, b) = (pack_pts[w[0]], pack_pts[w[1]]);
                        (a.0 - b.0).hypot(a.1 - b.1)
                    }).sum();
                    e["length"] = Value::from(round2(len));
                    if let Some(o) = e.as_object_mut() { o.remove("points"); }
                }
            }
            lines[gl + 26] = v.to_string();
        }
        // Markers (+29): inside only, shifted, cell remapped.
        if gl + 29 < lines.len() {
            if let Some(mut v) = parse_rec(&lines[gl + 29].clone()) {
                if let Some(a) = v.as_array_mut() {
                    a.retain(|e| {
                        let (x, y) = (e["x"].as_f64().unwrap_or(-1.0),
                                      e["y"].as_f64().unwrap_or(-1.0));
                        inside(x, y)
                    });
                    for e in a.iter_mut() {
                        if let (Some(x), Some(y)) = (e["x"].as_f64(), e["y"].as_f64()) {
                            e["cell"] = Value::from(nearest_new(x, y));
                        }
                        shift_xy(e);
                    }
                }
                lines[gl + 29] = v.to_string();
            }
        }
        // Routes (+31) + rebuilt cell links (+30).
        if let Some(mut v) = parse_rec(&lines[gl + 31].clone()) {
            if let Some(a) = v.as_array_mut() {
                a.retain(|e| e["i"].as_u64()
                    .map(|id| route_points.contains_key(&(id as u32))).unwrap_or(false));
                for e in a.iter_mut() {
                    let id = e["i"].as_u64().unwrap_or(0) as u32;
                    let pts = &route_points[&id];
                    e["points"] = Value::Array(pts.iter()
                        .map(|(p, c)| serde_json::json!([p.0, p.1, c])).collect());
                    e["feature"] = Value::from(feature_of[pack_grid[pts[0].1]]);
                    let len: f64 = pts.windows(2).map(|w| {
                        (w[0].0.0 - w[1].0.0).hypot(w[0].0.1 - w[1].0.1)
                    }).sum();
                    e["length"] = Value::from(round2(len));
                }
            }
            lines[gl + 31] = v.to_string();
        }
        {
            let mut links: serde_json::Map<String, Value> = Default::default();
            for (&rid, pts) in &route_points {
                for pair in pts.windows(2) {
                    let (a, b) = (pair[0].1, pair[1].1);
                    if a == b { continue; }
                    for (from, to) in [(a, b), (b, a)] {
                        links.entry(from.to_string())
                            .or_insert_with(|| Value::Object(Default::default()))
                            .as_object_mut().unwrap()
                            .insert(to.to_string(), Value::from(rid));
                    }
                }
            }
            at(&mut lines, 30, Value::Object(links).to_string());
        }
        // Records whose aggregates/paths cannot be clipped honestly:
        // zones, markets, deals, journeys, wars cleared; rulers
        // kept only when fully inside; relief regenerated on save.
        at(&mut lines, 32, "[]".into());
        at(&mut lines, 36, "[]".into());
        at(&mut lines, 37, "[]".into());
        at(&mut lines, 43, "[]".into());
        at(&mut lines, 46, "[]".into());
        at(&mut lines, 50, "[]".into());
        if gl + 40 < lines.len() {
            if let Some(mut v) = parse_rec(&lines[gl + 40].clone()) {
                if let Some(a) = v.as_array_mut() {
                    a.retain(|e| e["points"].as_array().map(|pts| {
                        pts.iter().all(|p| {
                            let (x, y) = (p[0].as_f64().unwrap_or(-1.0),
                                          p[1].as_f64().unwrap_or(-1.0));
                            inside(x, y)
                        })
                    }).unwrap_or(false));
                    for e in a.iter_mut() {
                        if let Some(pts) = e["points"].as_array_mut() {
                            for p in pts.iter_mut() {
                                if let Some(pa) = p.as_array_mut() {
                                    if pa.len() >= 2 {
                                        if let (Some(x), Some(y)) =
                                            (pa[0].as_f64(), pa[1].as_f64()) {
                                            let (nx, ny) = proj(x, y);
                                            pa[0] = Value::from(nx);
                                            pa[1] = Value::from(ny);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                lines[gl + 40] = v.to_string();
            }
        }
        let text = lines.join("\r\n") + "\r\n";
        let mut map = MapData::parse(&text)?;
        map.name = new_name;
        map.distance_scale = self.distance_scale / scale;
        map.world.lat_n = lat_n;
        map.world.lat_s = lat_s;
        map.world.lon_w = lon_w;
        map.world.lon_e = lon_e;
        map.world.map_size = ((lat_n - lat_s).abs() / 1.8).clamp(0.1, 100.0);
        map.world_dirty = true;
        map.geometry_dirty = true;
        map.relief_regenerate = true;
        map.relief_stored_count = 0;
        // Tombstone non-intersecting entities (ids preserved).
        for s in &mut map.states {
            if s.id != 0 && !kept_states.contains(&s.id) { s.removed = true; }
        }
        for c in &mut map.cultures {
            if c.id != 0 && !kept_cultures.contains(&c.id) { c.removed = true; }
        }
        for p in &mut map.provinces {
            if p.id != 0 && !kept_provinces.contains(&p.id) { p.removed = true; }
        }
        for b in &mut map.burgs {
            if b.id != 0 && !kept_burgs.contains(&b.id) {
                b.removed = true;
                b.capital = false;
            }
        }
        for r in &mut map.rivers {
            if !river_courses.contains_key(&r.id) { r.removed = true; }
        }
        for r in &mut map.routes {
            if !route_points.contains_key(&r.id) { r.removed = true; }
        }
        // River parent/basin: re-root clipped tributaries whose
        // parent left the region (Azgaar restore semantics).
        let alive_rivers: HashSet<u32> = river_courses.keys().copied().collect();
        for r in &mut map.rivers {
            if r.removed { continue; }
            if r.parent == 0 || !alive_rivers.contains(&r.parent) { r.parent = r.id; }
            if r.basin == 0 || !alive_rivers.contains(&r.basin) { r.basin = r.parent; }
            if let Some(course) = river_courses.get(&r.id) {
                r.cells = course.clone();
                r.source = course[0];
                r.mouth = *course.last().unwrap();
            }
        }
        // Cell river ownership/flux/confluence rebuilt from the
        // clipped courses: flux resets to precipitation, then
        // accumulates downstream; confluence stores discharge.
        for cell in &mut map.cells {
            cell.river_owner = 0;
            cell.confluence = 0.0;
            cell.flux = cell.precip;
        }
        let mut courses: Vec<(u32, Vec<usize>, f64)> = map.active_rivers()
            .map(|r| (r.id, r.cells.clone(), r.discharge)).collect();
        courses.sort_by_key(|(id, _, _)| *id);
        for (rid, course, discharge) in &courses {
            let mut upstream = 0.0f64;
            for &c in course {
                if !map.cells[c].is_land() { continue; }
                if map.cells[c].river_owner == 0 {
                    map.cells[c].river_owner = *rid;
                    map.cells[c].flux = map.cells[c].flux.max(upstream);
                } else if map.cells[c].river_owner != *rid {
                    map.cells[c].confluence =
                        map.cells[c].confluence.max(*discharge);
                }
                if map.cells[c].river_owner == *rid {
                    upstream = map.cells[c].flux;
                }
            }
        }
        // Founded capitals: a kingdom left with land but no burg
        // gets one at its most populous cell (Azgaar submap rule);
        // reconcile_capitals then promotes/fixes the rest.
        let mut founded = 0usize;
        let state_ids: Vec<u32> = map.active_states().map(|s| s.id).collect();
        for sid in state_ids {
            let has_burg = map.active_burgs().any(|b| b.state == sid);
            let has_land = map.cells.iter().any(|c| c.is_land() && c.state == sid);
            if has_land && !has_burg {
                let cell = map.cells.iter().enumerate()
                    .filter(|(_, c)| c.is_land() && c.state == sid)
                    .max_by(|(_, a), (_, b)| a.population.partial_cmp(&b.population).unwrap())
                    .map(|(i, _)| i).unwrap();
                let (cx, cy, culture, pop) = {
                    let c = &map.cells[cell];
                    (c.x, c.y, c.culture, c.population)
                };
                let state_name = map.states.iter().find(|s| s.id == sid)
                    .map(|s| s.name.clone()).unwrap_or_default();
                let nid = map.burgs.iter().map(|b| b.id).max().unwrap_or(0) + 1;
                map.burgs.push(Burg {
                    id: nid,
                    name: format!("{state_name} (new capital)"),
                    cell, x: cx, y: cy, state: sid, culture,
                    capital: true,
                    population: (pop * 10.0).max(0.1),
                    group: "capital".into(),
                    removed: false, note: String::new(),
                });
                map.cells[cell].burg = nid;
                founded += 1;
            }
        }
        map.reconcile_provinces();
        map.reconcile_capitals();
        if let Some(e) = map.integrity_error() {
            return Err(bad(format!("submap aborted: integrity check failed ({e})")));
        }
        // Outline spike gate, same as transform.
        {
            let pack_pts2: Vec<(f64, f64)> = map.cells.iter().map(|c| (c.x, c.y)).collect();
            let pack_feature: Vec<u32> = map.cells.iter().map(|c| c.feature).collect();
            let tri = pack_triangulation(&pack_pts2, &map.grid_boundary);
            let mut fids: Vec<u32> = pack_feature.iter().copied().collect();
            fids.sort_unstable(); fids.dedup();
            for fid in fids {
                if fid == 0 { continue; }
                if map.feature_types.get(fid as usize).map(|t| t.as_str()) == Some("ocean") {
                    continue;
                }
                match feature_outline_tri(&tri, &pack_pts2, &pack_feature, fid) {
                    None => return Err(bad(format!(
                        "submap aborted: feature {fid} outline missing"))),
                    Some((_, raw)) => {
                    let chain = clean_outline(&raw, &tri, &pack_pts2, &pack_feature, fid, spacing);
                    let (seg, exc) = outline_spike_metric(&chain, &tri, &pack_pts2, &pack_feature, fid);
                    if exc > spacing * 3.0 || seg > spacing * 6.0 {
                        return Err(bad(format!(
                            "submap aborted: feature {fid} outline seg {seg:.0}px excursion {exc:.0}px")));
                    }
                    }
                }
            }
        }
        // Preflight: the result must actually save + reload with
        // the same counts before the caller swaps it in.
        {
            let tmp = std::env::temp_dir().join(format!(
                "fantasy-generator-submap-preflight-{}.map", std::process::id()));
            let check = map.save(&tmp).and_then(|_| MapData::load(&tmp));
            let _ = std::fs::remove_file(&tmp);
            let re = check.map_err(|e| bad(format!(
                "submap aborted: save preflight failed ({e})")))?;
            if re.cells.len() != map.cells.len()
                || re.active_states().count() != map.active_states().count()
                || re.active_burgs().count() != map.active_burgs().count()
                || re.active_rivers().count() != map.active_rivers().count()
                || re.active_routes().count() != map.active_routes().count()
                || re.integrity_error().is_some() {
                return Err(bad("submap aborted: save preflight count drift".into()));
            }
        }
        // Decor inside the region follows, projected like towns;
        // outside icons drop with the rest of the cropped world.
        map.decor = self.decor.iter()
            .filter(|i| i.x >= x0 && i.x <= x1 && i.y >= y0 && i.y <= y1)
            .map(|i| {
                let (x, y) = proj(i.x, i.y);
                crate::icons::PlacedIcon { x, y, size: i.size * scale, ..*i }
                    .clamped(out_w, out_h)
            }).collect();
        let report = SubmapReport {
            width: out_w, height: out_h,
            cells: map.cells.len(), land: map.land_cells(),
            states: map.active_states().count(),
            burgs: map.active_burgs().count(),
            cultures: map.active_cultures().count(),
            provinces: map.provinces.iter().filter(|p| p.id != 0 && !p.removed).count(),
            rivers: map.active_rivers().count(),
            routes: map.active_routes().count(),
            founded_capitals: founded,
        };
        Ok((map, report))
    }

    /// Grid temperature at a pack cell (relief snow rules).
    pub fn cell_temp(&self, idx: usize) -> f64 {
        self.cells.get(idx)
            .and_then(|c| self.grid_temp.get(c.grid).copied())
            .unwrap_or(10.0)
    }

    /// Apply per-group label style; saved into the Azgaar style
    /// record on save. Returns false when unchanged/invalid.
    pub fn set_label_style(&mut self, style: crate::render::LabelStyle) -> bool {
        let style = style.clamped();
        if style == self.label_style { return false; }
        self.label_style = style;
        self.label_style_dirty = style != self.label_style_orig;
        true
    }

    /// Relief density/size multipliers + regenerate-on-save.
    /// Returns false when unchanged/invalid.
    pub fn set_relief(&mut self, density: f64, size: f64, regenerate: bool) -> bool {
        if !density.is_finite() || !size.is_finite() { return false; }
        let density = density.clamp(0.05, 6.0);
        let size = size.clamp(0.3, 2.5);
        if (density, size, regenerate)
            == (self.relief_density, self.relief_size, self.relief_regenerate) {
            return false;
        }
        self.relief_density = density;
        self.relief_size = size;
        self.relief_regenerate = regenerate;
        true
    }

    /// Azgaar relief record (grid+43): [{type, variant?, x, y, s}]
    /// from FG's derived icons, in Azgaar's own conventions
    /// (model/physical/relief-generator.ts).
    pub fn relief_record_json(&self) -> String {
        use crate::render::ReliefKind as K;
        let icons = crate::render::relief_icons(self);
        let arr: Vec<Value> = icons.iter().map(|icon| {
            // Azgaar draws s * style size option (0.7 * FG size
            // multiplier, written on save); store s so the drawn
            // size matches FG's icon size. x/y are the box's
            // top-left corner, not the centre (relief-generator
            // placePool: x = cx - s/2).
            let s = (icon.size / (0.7 * self.relief_size.max(0.05))).clamp(4.0, 48.0);
            let mut obj = serde_json::json!({
                "type": icon.kind.azgaar_type(),
                "x": round2(icon.x - s / 2.0), "y": round2(icon.y - s / 2.0),
                "s": round2(s),
            });
            // Variant absent = 1; only types with alternates in
            // Azgaar's TYPES carry 2+ (mount 6, hill 4, deciduous/
            // swamp/deadTree 2, cactus/vulcan 3).
            let max_variant = match icon.kind {
                K::Mount | K::MountSnow => 6,
                K::Hill => 4,
                K::Vulcan | K::Cactus => 3,
                K::Deciduous | K::Swamp | K::DeadTree => 2,
                _ => 1,
            };
            if icon.variant > 1 && icon.variant <= max_variant {
                obj["variant"] = Value::from(icon.variant);
            }
            obj
        }).collect();
        Value::Array(arr).to_string()
    }

    pub fn set_kingdom_label_mode(&mut self, mode: &str) -> bool {
        if !matches!(mode, "auto" | "short" | "full") || mode == self.kingdom_label_mode {
            return false;
        }
        self.kingdom_label_mode = mode.to_string();
        true
    }

    pub fn set_palette(&mut self, idx: usize) -> bool {
        if idx >= crate::render::PALETTES.len() { return false; }
        if idx == self.palette && self.palette_orig == idx { return false; }
        self.palette = idx;
        self.palette_dirty = true;
        true
    }
    /// True when the file on disk already carries this palette
    /// (false for unknown/custom Azgaar schemes shown as Islamabad).
    pub fn palette_is_saved(&self) -> bool { self.palette_orig == self.palette }
    /// After a successful save, orig trackers match disk again so
    /// reverting an edit in-session actually writes.
    pub fn mark_saved(&mut self) {
        self.palette_orig = self.palette;
        self.palette_dirty = false;
        self.relief_orig = (self.relief_density, self.relief_size);
        self.kingdom_label_mode_orig = self.kingdom_label_mode.clone();
        self.label_style_orig = self.label_style;
        self.label_style_dirty = false;
        self.world_dirty = false;
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            name: self.name.clone(),
            cells_state: self.cells.iter().map(|c| c.state).collect(),
            cells_height: self.cells.iter().map(|c| c.height).collect(),
            grid_heights: self.grid_heights.clone(),
            states: self.states.clone(),
            burgs: self.burgs.clone(),
            cultures: self.cultures.clone(),
            rivers: self.rivers.clone(),
            routes: self.routes.clone(),
            cells_culture: self.cells.iter().map(|c| c.culture).collect(),
            cells_province: self.cells.iter().map(|c| c.province).collect(),
            cells_biome: self.cells.iter().map(|c| c.biome).collect(),
            cells_flux: self.cells.iter().map(|c| c.flux).collect(),
            cells_river: self.cells.iter().map(|c| c.river_owner).collect(),
            cells_conf: self.cells.iter().map(|c| c.confluence).collect(),
            provinces: self.provinces.clone(),
            distance_scale: self.distance_scale,
            distance_unit: self.distance_unit.clone(),
            label_style: self.label_style,
            label_style_dirty: self.label_style_dirty,
            relief: (self.relief_density, self.relief_size, self.relief_regenerate),
            kingdom_label_mode: self.kingdom_label_mode.clone(),
            palette: (self.palette, self.palette_dirty),
            world: self.world.clone(),
            world_dirty: self.world_dirty,
            climate_applied_precip: self.climate_applied_precip,
            grid_temp: self.grid_temp.clone(),
            grid_prec: self.grid_prec.clone(),
            decor: self.decor.clone(),
            full: None,
        }
    }

    /// Snapshot that also captures geometry/raw lines, for undoing
    /// a transform (which replaces the whole map).
    pub fn snapshot_is_full(snap: &Snapshot) -> bool { snap.full.is_some() }

    pub fn snapshot_full(&self) -> Snapshot {
        let mut snap = self.snapshot();
        snap.full = Some(Box::new(self.clone()));
        snap
    }

    pub fn restore(&mut self, snap: &Snapshot) {
        if let Some(full) = &snap.full {
            *self = (**full).clone();
            return;
        }
        for (i, cell) in self.cells.iter_mut().enumerate() {
            if let Some(&v) = snap.cells_state.get(i) { cell.state = v; }
            if let Some(&v) = snap.cells_height.get(i) { cell.height = v; }
            if let Some(&v) = snap.cells_culture.get(i) { cell.culture = v; }
            if let Some(&v) = snap.cells_province.get(i) { cell.province = v; }
            if let Some(&v) = snap.cells_biome.get(i) { cell.biome = v; }
            if let Some(&v) = snap.cells_flux.get(i) { cell.flux = v; }
            if let Some(&v) = snap.cells_river.get(i) { cell.river_owner = v; }
            if let Some(&v) = snap.cells_conf.get(i) { cell.confluence = v; }
        }
        self.name = snap.name.clone();
        self.grid_heights = snap.grid_heights.clone();
        self.states = snap.states.clone();
        self.burgs = snap.burgs.clone();
        self.cultures = snap.cultures.clone();
        self.rivers = snap.rivers.clone();
        self.routes = snap.routes.clone();
        self.provinces = snap.provinces.clone();
        self.distance_scale = snap.distance_scale;
        self.distance_unit = snap.distance_unit.clone();
        self.label_style = snap.label_style;
        self.label_style_dirty = snap.label_style_dirty;
        (self.relief_density, self.relief_size, self.relief_regenerate) = snap.relief;
        self.kingdom_label_mode = snap.kingdom_label_mode.clone();
        (self.palette, self.palette_dirty) = snap.palette;
        self.world = snap.world.clone();
        self.world_dirty = snap.world_dirty;
        self.climate_applied_precip = snap.climate_applied_precip;
        self.grid_temp = snap.grid_temp.clone();
        self.grid_prec = snap.grid_prec.clone();
        self.decor = snap.decor.clone();
        for cell in &mut self.cells {
            cell.precip = self.grid_prec.get(cell.grid).copied().unwrap_or(0.0);
        }
        self.sync_cell_burgs();
    }


    /// Per-feature outline spike metric from the saved chain
    /// (max segment px, max vertex excursion px). Diagnostic for
    /// Azgaar-visible ocean spikes in scaffold outlines.
    pub fn spike_report(&self) -> Vec<(u32, String, usize, f64, f64)> {
        let Some(gi) = self.lines.iter().position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\""))
            else { return Vec::new() };
        let Ok(grid) = serde_json::from_str::<Value>(&self.lines[gi]) else { return Vec::new() };
        let boundary: Vec<(f64, f64)> = grid["boundary"].as_array().map(|a| a.iter()
            .filter_map(|p| Some((p[0].as_f64()?, p[1].as_f64()?))).collect()).unwrap_or_default();
        let pack_pts: Vec<(f64, f64)> = self.cells.iter().map(|c| (c.x, c.y)).collect();
        let pack_feature: Vec<u32> = self.cells.iter().map(|c| c.feature).collect();
        let tri = pack_triangulation(&pack_pts, &boundary);
        let Ok(feats) = serde_json::from_str::<Value>(&self.lines[gi + 6]) else { return Vec::new() };
        feats.as_array().map(|a| a.iter().skip(1)
            .filter(|f| f["type"] != "ocean")
            .map(|f| {
                let fid = f["i"].as_u64().unwrap_or(0) as u32;
                let chain: Vec<usize> = f["vertices"].as_array().map(|v| v.iter()
                    .filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default();
                let (seg, exc) = outline_spike_metric(&chain, &tri, &pack_pts, &pack_feature, fid);
                (fid, f["type"].as_str().unwrap_or("?").to_string(), chain.len(), seg, exc)
            }).collect()).unwrap_or_default()
    }
    pub fn version_warning(&self) -> Option<String> {
        // Known-good ceiling: 1.163.x (reload-verified in Azgaar
        // 1.163.2). Unparseable is distinct from ancient — garbage
        // headers used to read as (0,0,0) "ancient" (pass 23).
        let parts: Vec<Option<u32>> = self.version.split('.')
            .map(|x| x.parse().ok()).collect();
        if parts.len() < 2 || parts.iter().take(2).any(|p| p.is_none()) {
            return Some(format!("Map format version '{}' is unrecognised — loading best-effort, saving may drop fields.", self.version));
        }
        let v = (parts[0].unwrap(), parts[1].unwrap(),
                 parts.get(2).copied().flatten().unwrap_or(0));
        if v >= (1, 164, 0) {
            Some(format!("Map format {} is newer than this editor knows (1.163.x) — loading best-effort, saving may drop new fields.", self.version))
        } else if v < (0, 70, 0) {
            Some(format!("Map format {} is ancient (<0.70) — Azgaar itself needs an old version for these.", self.version))
        } else { None }
    }

    pub fn cell_at(&self, x: f64, y: f64) -> Option<usize> {
        self.cells.iter().enumerate()
            .min_by(|(_, a), (_, b)| ((a.x-x).powi(2)+(a.y-y).powi(2)).partial_cmp(&((b.x-x).powi(2)+(b.y-y).powi(2))).unwrap())
            .map(|(i, _)| i)
    }

    fn sync_burg_states(&mut self) {
        let cs: Vec<u32> = self.cells.iter().map(|c| c.state).collect();
        for b in &mut self.burgs {
            if b.id != 0 && !b.removed {
                if let Some(&st) = cs.get(b.cell) { b.state = st; }
            }
        }
    }

    /// Flood-fill the connected same-kingdom land component at (x,y).
    pub fn fill_state(&mut self, x: f64, y: f64, state_id: u32) -> usize {
        if !self.state_is_active(state_id) { return 0; }
        // Click must land on land itself: filling from mid-ocean would
        // hand a whole coastal kingdom to the paint target.
        let Some(start) = self.cell_at(x, y).filter(|&i| self.cells[i].is_land()) else { return 0 };
        let from = self.cells[start].state;
        if from == state_id { return 0; }
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![start]; seen.insert(start);
        let mut changed = 0;
        while let Some(u) = stack.pop() {
            if self.cells[u].is_land() && self.cells[u].state == from {
                self.cells[u].state = state_id; changed += 1;
                for &v in &self.cells[u].neighbors.clone() {
                    if seen.insert(v) { stack.push(v); }
                }
            }
        }
        if changed > 0 { self.reconcile_provinces(); self.reconcile_capitals(); }
        changed
    }

    pub fn paint_culture(&mut self, x: f64, y: f64, radius: f64, culture_id: u32) -> usize {
        if !self.culture_is_active(culture_id) { return 0; }
        let mut changed = 0;
        for cell in &mut self.cells {
            if cell.is_land() && cell.culture != culture_id
                && (cell.x-x).powi(2)+(cell.y-y).powi(2) <= radius*radius {
                cell.culture = culture_id; changed += 1;
            }
        }
        if changed > 0 {
            let cc: Vec<u32> = self.cells.iter().map(|c| c.culture).collect();
            for b in &mut self.burgs {
                if b.id != 0 && !b.removed {
                    if let Some(&cu) = cc.get(b.cell) { b.culture = cu; }
                }
            }
        }
        changed
    }

    pub fn fill_culture(&mut self, x: f64, y: f64, culture_id: u32) -> usize {
        if !self.culture_is_active(culture_id) { return 0; }
        let Some(start) = self.cell_at(x, y).filter(|&i| self.cells[i].is_land()) else { return 0 };
        let from = self.cells[start].culture;
        if from == culture_id { return 0; }
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![start]; seen.insert(start);
        let mut changed = 0;
        while let Some(u) = stack.pop() {
            if self.cells[u].is_land() && self.cells[u].culture == from {
                self.cells[u].culture = culture_id; changed += 1;
                for &v in &self.cells[u].neighbors.clone() {
                    if seen.insert(v) { stack.push(v); }
                }
            }
        }
        changed
    }

    pub fn active_cultures(&self) -> impl Iterator<Item = &Culture> {
        self.cultures.iter().filter(|c| c.id != 0 && !c.removed)
    }

    /// Create a kingdom, optionally seeded by painting a disc at (x,y).
    /// Capital: largest town inside the new territory, if any.
    pub fn create_state(&mut self, name: String, color: [u8; 3], seed: Option<(f64, f64, f64)>) -> u32 {
        if self.name_taken("kingdom", &name, 0) { return 0; }
        let id = self.states.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        self.states.push(State { id, name: name.clone(), full_name: name, form_name: "Kingdom".into(), color, capital_burg: 0, form: "Monarchy".into(), kind: "Generic".into(), expansionism: 1.0, removed: false, note: String::new() });
        if let Some((x, y, r)) = seed {
            self.paint(x, y, r, id);
            let cap = self.active_burgs().filter(|b| b.state == id)
                .max_by(|a, b| a.population.partial_cmp(&b.population).unwrap()).map(|b| b.id);
            if let Some(cap) = cap { self.set_capital(cap); }
        }
        id
    }

    /// Delete a kingdom: territory becomes Neutrals, towns keep existing,
    /// its capital stops being a capital. Undoable via snapshot.
    pub fn delete_state(&mut self, id: u32) -> bool {
        if id == 0 { return false; }
        let mut any = false;
        for cell in &mut self.cells {
            if cell.state == id { cell.state = 0; any = true; }
        }
        for b in &mut self.burgs {
            if b.state == id { b.state = 0; b.capital = false;
                if b.group == "capital" { b.group = "town".into(); } }
        }
        if let Some(s) = self.states.iter_mut().find(|s| s.id == id) {
            s.removed = true; s.capital_burg = 0; any = true;
        }
        for p in &mut self.provinces {
            if p.state == id && !p.removed { p.removed = true; }
        }
        self.reconcile_provinces();
        any
    }

    pub fn set_capital(&mut self, burg_id: u32) -> bool {
        let Some(burg) = self.burgs.iter().find(|b| b.id == burg_id && !b.removed).cloned() else { return false };
        if burg.state == 0 { return false; }
        for b in &mut self.burgs {
            if b.state == burg.state && b.capital { b.capital = false; }
        }
        if let Some(b) = self.burgs.iter_mut().find(|b| b.id == burg_id) { b.capital = true; }
        if let Some(s) = self.states.iter_mut().find(|s| s.id == burg.state) { s.capital_burg = burg_id; }
        self.reconcile_capitals();
        true
    }

    pub fn state_centroid(&self, id: u32) -> Option<(f64, f64)> {
        let cells: Vec<&Cell> = self.cells.iter().filter(|c| c.is_land() && c.state == id).collect();
        if cells.is_empty() { return None; }
        // Pole of inaccessibility approx, sampled so per-frame label
        // placement stays cheap on large kingdoms.
        let boundary: Vec<&Cell> = self.cells.iter()
            .filter(|o| !o.is_land() || o.state != id).step_by(3).collect();
        let stride = (cells.len() / 220).max(1);
        let mut best = None; let mut best_d = -1.0;
        for c in cells.iter().step_by(stride) {
            let d = boundary.iter()
                .map(|o| (o.x-c.x).powi(2)+(o.y-c.y).powi(2)).fold(f64::MAX, f64::min);
            if d > best_d { best_d = d; best = Some((c.x, c.y)); }
        }
        best
    }


    pub fn active_provinces(&self) -> impl Iterator<Item = &Province> {
        self.provinces.iter().filter(|p| p.id != 0 && !p.removed)
    }
    pub fn province_is_active(&self, id: u32) -> bool {
        id == 0 || self.provinces.iter().any(|p| p.id == id && !p.removed)
    }
    /// Paint province: only inside the province's own kingdom (Azgaar
    /// provinces never cross state borders). id 0 erases.
    pub fn paint_province(&mut self, x: f64, y: f64, radius: f64, province_id: u32) -> usize {
        // province_id 0 is the eraser: clears province assignment in
        // the brush (any kingdom; the province record itself survives).
        if province_id != 0 && !self.province_is_active(province_id) { return 0; }
        let owner = if province_id == 0 { 0 } else {
            self.provinces.iter().find(|p| p.id == province_id).map(|p| p.state).unwrap_or(0)
        };
        if province_id != 0 && (owner == 0 || !self.state_is_active(owner)) { return 0; }
        let mut changed = 0;
        for cell in &mut self.cells {
            if cell.is_land() && cell.province != province_id
                && (province_id == 0 || cell.state == owner)
                && (cell.x - x).powi(2) + (cell.y - y).powi(2) <= radius * radius {
                cell.province = province_id;
                changed += 1;
            }
        }
        changed
    }
    pub fn create_province(&mut self, name: String, color: [u8; 3], state: u32) -> u32 {
        if state == 0 || !self.state_is_active(state) || self.name_taken("province", &name, 0) { return 0; }
        let id = self.provinces.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        self.provinces.push(Province { id, name, color, state, removed: false });
        id
    }
    pub fn delete_province(&mut self, id: u32) -> bool {
        if id == 0 { return false; }
        let mut any = false;
        for cell in &mut self.cells {
            if cell.province == id { cell.province = 0; any = true; }
        }
        if let Some(p) = self.provinces.iter_mut().find(|p| p.id == id && !p.removed) {
            p.removed = true; any = true;
        }
        any
    }
    pub fn set_province_color_hex(&mut self, id: u32, hex: &str) -> bool {
        if id == 0 { return false; }
        let h = hex.trim().trim_start_matches('#');
        if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) { return false; }
        if let Some(p) = self.provinces.iter_mut().find(|p| p.id == id && !p.removed) {
            let col = parse_hex_color(h);
            if p.color == col { return false; }
            p.color = col; true
        } else { false }
    }
    /// Paint biome on land. Biome 0 is Marine: refused on land (it would
    /// render as ocean and fail integrity), so there is no erase-to-0;
    /// paint another biome instead.
    pub fn paint_biome(&mut self, x: f64, y: f64, radius: f64, biome_id: u32) -> usize {
        // biome_id 0 is the eraser: land cannot be Marine, so erase
        // resets to the default land biome (Temperate deciduous if
        // present, else the first land biome).
        let biome_id = if biome_id == 0 { self.default_land_biome() } else { biome_id };
        if biome_id == 0 || !self.biomes.iter().any(|b| b.id == biome_id) { return 0; }
        let mut changed = 0;
        for cell in &mut self.cells {
            if cell.is_land() && cell.biome != biome_id
                && (cell.x - x).powi(2) + (cell.y - y).powi(2) <= radius * radius {
                cell.biome = biome_id;
                changed += 1;
            }
        }
        changed
    }

    /// Apply an imported heightmap to this map's grid. Coastline is
    /// locked (same invariant as the height brush): a cell that is land
    /// stays land, water stays water, so pack reconstruction and every
    /// index survive. Returns (changed grid points, clamped crossings).
    pub fn apply_heightmap(&mut self, img: &HeightmapImage, strength: f64) -> (usize, usize) {
        let strength = strength.clamp(0.0, 1.0);
        let (mut changed, mut clamped) = (0, 0);
        for (i, &(gx, gy)) in self.grid_points.iter().enumerate() {
            let target = img.sample(gx / self.width.max(1.0), gy / self.height.max(1.0));
            let cur = self.grid_heights[i];
            let blended = cur + (target - cur) * strength;
            let (lo, hi) = if cur >= SEA_LEVEL { (SEA_LEVEL, 100.0) } else { (0.0, SEA_LEVEL - 0.1) };
            if blended < lo || blended > hi { clamped += 1; }
            let new_h = blended.clamp(lo, hi);
            if (new_h - cur).abs() > 0.01 {
                self.grid_heights[i] = new_h;
                changed += 1;
            }
        }
        for cell in &mut self.cells {
            if let Some(&h) = self.grid_heights.get(cell.grid) { cell.height = h; }
        }
        (changed, clamped)
    }

    pub fn default_land_biome(&self) -> u32 {
        self.biomes.iter().find(|b| b.name.to_lowercase().contains("temperate deciduous"))
            .or_else(|| self.biomes.iter().find(|b| b.id != 0))
            .map(|b| b.id).unwrap_or(0)
    }
    /// Duplicate-name guard (case/space-insensitive) within one kind:
    /// "kingdom" | "town" | "province" | "culture" | "river" | "route".
    /// Town duplicate check scoped to one kingdom (state 0 =
    /// Neutrals scope). Same name in another kingdom is fine.
    pub fn town_name_taken(&self, name: &str, state: u32, exclude_id: u32) -> bool {
        let norm = name.trim().to_lowercase();
        if norm.is_empty() { return false; }
        self.active_burgs().any(|b| b.id != exclude_id && b.state == state
            && b.name.trim().to_lowercase() == norm)
    }


    // ---- Name generator (culture-flavoured, deterministic) ----

    /// Placeholder names the bulk generator targets by default:
    /// ARE-style single letters (A, Aa), "New Kingdom", "River 12".
    pub fn is_placeholder_name(kind: &str, name: &str) -> bool {
        let n = name.trim();
        if n.is_empty() { return true; }
        let lower = n.to_lowercase();
        // "New Water" / "New Orleans" are real names; only exact
        // editor defaults count.
        let base = lower.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
        if matches!(base, "new town" | "new city" | "new kingdom" | "new culture"
            | "new river" | "new state" | "unnamed") { return true; }
        let letters: Vec<char> = n.chars().collect();
        match kind {
            "kingdom" | "culture" => {
                (letters.len() <= 2 && letters.iter().all(|c| c.is_ascii_uppercase()))
                    || lower.strip_prefix("kingdom ").map(|r| r.chars().all(|c| c.is_ascii_digit())).unwrap_or(false)
                    || lower.strip_prefix("culture ").map(|r| r.chars().all(|c| c.is_ascii_digit())).unwrap_or(false)
            }
            "town" => letters.len() == 2
                && letters[0].is_ascii_uppercase() && letters[1].is_ascii_lowercase(),
            "river" => lower.strip_prefix("river ")
                .map(|r| r.chars().all(|c| c.is_ascii_digit())).unwrap_or(false),
            _ => false,
        }
    }

    fn culture_flavour(culture: Option<&Culture>) -> &'static str {
        let Some(c) = culture else { return "Lowland" };
        let name = c.name.to_lowercase();
        let base = c.base.to_lowercase();
        // Name/type keywords first: ARE's cultures carry a template
        // base ("korean") that says nothing about Hubert's peoples.
        if name.contains("sorcer") || name.contains("desert") || name.contains("island") {
            return "Desert";
        }
        if name.contains("fjord") || name.contains("western") { return "Fjord"; }
        if name.contains("highland") || name.contains("mountain") || c.kind == "Highland" {
            return "Highland";
        }
        if name.contains("river") || c.kind == "River" || c.kind == "Lake" { return "Riverine"; }
        if name.contains("southern") || name.contains("south") { return "Southern"; }
        if name.contains("northern") || name.contains("north") { return "Northern"; }
        if c.kind == "Naval" { return "Coastal"; }
        if c.kind == "Nomadic" { return "Steppe"; }
        if c.kind == "Hunting" { return "Forest"; }
        match base.as_str() {
            "german" | "dutch" => "Northern",
            "french" | "spanish" | "italian" | "portuguese" | "romanian" => "Southern",
            "russian" | "polish" | "czech" | "ukrainian" | "bulgarian" | "serbian" => "Riverine",
            "arabic" | "persian" | "turkish" => "Desert",
            "norwegian" | "swedish" | "danish" | "icelandic" => "Fjord",
            "mongolian" | "kazakh" | "tatar" => "Steppe",
            _ => "Lowland",
        }
    }

    fn dominant_culture(&self, state: u32) -> Option<&Culture> {
        let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
        for c in self.cells.iter().filter(|c| c.is_land() && c.state == state && c.culture != 0) {
            *counts.entry(c.culture).or_default() += 1;
        }
        let id = counts.iter().max_by_key(|(_, &n)| n).map(|(&id, _)| id)?;
        self.cultures.iter().find(|c| c.id == id && !c.removed)
    }

    /// Deterministic bulk name proposals. Same seed + same map =
    /// same preview; regenerate bumps the seed. Names are unique
    /// within their kind (towns within their kingdom) and never
    /// collide with names that are staying.
    pub fn propose_names(&self, seed: u64, kinds: &[&str], placeholders_only: bool)
        -> Vec<NameProposal>
    {
        let mut taken: std::collections::HashSet<String> = Default::default();
        let mut out: Vec<NameProposal> = Vec::new();
        let gen = |kind: &str, id: u32, old: &str, flavour: &'static str,
                       scope: u32, out: &mut Vec<NameProposal>,
                       taken: &mut std::collections::HashSet<String>| {
            for attempt in 0..200u64 {
                let cand = generate_name(seed, kind, id, attempt, flavour);
                let _ = scope; let key = cand.to_lowercase(); // unique across kinds too
                if cand.eq_ignore_ascii_case(old) || taken.contains(&key) { continue; }
                if self.name_taken(kind, &cand, id) { continue; }
                // Towns must not collide with any staying town,
                // not just same-kingdom ones.
                if kind == "town" && self.active_burgs()
                    .any(|b| b.id != id && b.name.eq_ignore_ascii_case(&cand)) { continue; }
                taken.insert(key);
                out.push(NameProposal { kind: kind.to_string(), id,
                    old: old.to_string(), new: cand, flavour: flavour.to_string() });
                return;
            }
        };
        if kinds.contains(&"kingdom") {
            for st in self.active_states() {
                if placeholders_only && !Self::is_placeholder_name("kingdom", &st.name) { continue; }
                let flavour = Self::culture_flavour(self.dominant_culture(st.id));
                gen("kingdom", st.id, &st.name, flavour, 0, &mut out, &mut taken);
            }
        }
        if kinds.contains(&"town") {
            for b in self.active_burgs() {
                if placeholders_only && !Self::is_placeholder_name("town", &b.name) { continue; }
                let culture = self.cells.get(b.cell)
                    .and_then(|cell| self.cultures.iter()
                        .find(|c| c.id == cell.culture && !c.removed))
                    .or_else(|| self.cultures.iter()
                        .find(|c| c.id == b.culture && !c.removed));
                let flavour = Self::culture_flavour(culture);
                gen("town", b.id, &b.name, flavour, 0, &mut out, &mut taken); // globally unique, stricter than Azgaar
            }
        }
        if kinds.contains(&"culture") {
            for c in self.active_cultures() {
                if placeholders_only && !Self::is_placeholder_name("culture", &c.name) { continue; }
                let flavour = Self::culture_flavour(Some(c));
                gen("culture", c.id, &c.name, flavour, 0, &mut out, &mut taken);
            }
        }
        if kinds.contains(&"river") {
            for r in self.active_rivers() {
                if placeholders_only && !Self::is_placeholder_name("river", &r.name) { continue; }
                let culture = r.cells.get(r.cells.len() / 2)
                    .and_then(|&cell| self.cells.get(cell))
                    .and_then(|cell| self.cultures.iter()
                        .find(|c| c.id == cell.culture && !c.removed));
                let flavour = Self::culture_flavour(culture);
                gen("river", r.id, &r.name, flavour, 0, &mut out, &mut taken);
            }
        }
        out
    }

    /// Apply previewed proposals; stale entries (renamed since the
    /// preview) are skipped, never clobbered. Returns applied count.
    pub fn apply_name_proposals(&mut self, proposals: &[NameProposal]) -> usize {
        let mut applied = 0;
        for p in proposals {
            if p.new.trim().is_empty() || p.new == p.old { continue; }
            // Duplicate guard: never create a same-kind duplicate.
            let dup = match p.kind.as_str() {
                "kingdom" => self.active_states().any(|x| x.id != p.id && x.name == p.new),
                "town" => self.active_burgs().any(|x| x.id != p.id && x.name == p.new),
                "culture" => self.active_cultures().any(|x| x.id != p.id && x.name == p.new),
                _ => false, // rivers repeat names in Azgaar
            };
            if dup { continue; }
            let done = match p.kind.as_str() {
                "kingdom" => match self.states.iter_mut().find(|x| x.id == p.id && !x.removed) {
                    Some(x) if x.name == p.old => {
                        if x.full_name == p.old || x.full_name.is_empty() {
                            x.full_name = if x.form_name.is_empty() {
                                p.new.clone()
                            } else {
                                format!("{} of {}", x.form_name, p.new)
                            };
                        } else if let Some(prefix) = x.full_name.strip_suffix(&p.old) {
                            if prefix.ends_with(' ') {
                                x.full_name = format!("{prefix}{}", p.new);
                            }
                        }
                        x.name = p.new.clone();
                        true
                    }
                    _ => false,
                },
                "town" => match self.burgs.iter_mut().find(|x| x.id == p.id && !x.removed) {
                    Some(x) if x.name == p.old => { x.name = p.new.clone(); true }
                    _ => false,
                },
                "culture" => match self.cultures.iter_mut().find(|x| x.id == p.id && !x.removed) {
                    Some(x) if x.name == p.old => {
                        x.name = p.new.clone();
                        // Refresh Azgaar culture code from new initials.
                        let letters: Vec<char> = p.new.chars().filter(|c| c.is_alphabetic()).collect();
                        if letters.len() >= 2 {
                            x.code = format!("{}{}", letters[0], letters[1]).to_uppercase();
                        }
                        true
                    }
                    _ => false,
                },
                "river" => match self.rivers.iter_mut().find(|x| x.id == p.id && !x.removed) {
                    Some(x) if x.name == p.old => { x.name = p.new.clone(); true }
                    _ => false,
                },
                _ => false,
            };
            if done { applied += 1; }
        }
        applied
    }


    pub fn name_taken(&self, kind: &str, name: &str, exclude_id: u32) -> bool {
        let norm = name.trim().to_lowercase();
        if norm.is_empty() { return false; }
        let hit = |id: u32, n: &str| id != exclude_id && n.trim().to_lowercase() == norm;
        match kind {
            "kingdom" => self.active_states().any(|s| hit(s.id, &s.name)),
            // Towns scoped by kingdom: renaming burg X only collides
            // with towns in X's own kingdom. Unknown burg (creation
            // without a cell) cannot be scoped, so it does not block;
            // add_burg checks with the target cell's kingdom.
            "town" => match self.burgs.iter().find(|b| b.id == exclude_id && !b.removed) {
                Some(b) => self.town_name_taken(name, b.state, exclude_id),
                None => false,
            },
            "province" => self.active_provinces().any(|p| hit(p.id, &p.name)),
            "culture" => self.active_cultures().any(|c| hit(c.id, &c.name)),
            "river" => self.active_rivers().any(|r| hit(r.id, &r.name)),
            "route" => self.active_routes().any(|r| hit(r.id, &r.name)),
            _ => false,
        }
    }

    /// Names that already collide within their kind in a loaded file
    /// (case/space-insensitive). Flagged on load, never silently fixed:
    /// Azgaar files may legitimately carry them, but search/rename get
    /// ambiguous, so the editor surfaces them.
    pub fn duplicate_names(&self) -> Vec<String> {
        fn dups<'a>(kind: &str, names: impl Iterator<Item = &'a str>, out: &mut Vec<String>) {
            let mut seen: BTreeMap<String, (String, usize)> = BTreeMap::new();
            for n in names {
                let key = n.trim().to_lowercase();
                if key.is_empty() { continue; }
                let e = seen.entry(key).or_insert_with(|| (n.trim().to_string(), 0));
                e.1 += 1;
            }
            for (_, (name, count)) in seen {
                if count > 1 { out.push(format!("{kind} '{name}' x{count}")); }
            }
        }
        let mut out = Vec::new();
        dups("kingdom", self.active_states().map(|s| s.name.as_str()), &mut out);
        // Towns: duplicates only within the same kingdom.
        {
            let mut seen: BTreeMap<(u32, String), (String, usize)> = BTreeMap::new();
            for b in self.active_burgs() {
                let key = (b.state, b.name.trim().to_lowercase());
                if key.1.is_empty() { continue; }
                let e = seen.entry(key).or_insert_with(|| (b.name.trim().to_string(), 0));
                e.1 += 1;
            }
            for ((state, _), (name, count)) in seen {
                if count > 1 {
                    let kingdom = self.states.iter().find(|s| s.id == state)
                        .map(|s| s.name.as_str()).unwrap_or("Neutrals");
                    out.push(format!("town '{name}' x{count} in {kingdom}"));
                }
            }
        }
        dups("province", self.active_provinces().map(|p| p.name.as_str()), &mut out);
        dups("culture", self.active_cultures().map(|c| c.name.as_str()), &mut out);
        // Rivers/routes excluded: Azgaar legitimately repeats segment
        // names (ARE itself has Arpi x2), so flagging them is noise.
        out
    }

    /// Set a kingdom's formName (Kingdom/Empire/Republic/...); the
    /// government category and a derived fullName follow, Azgaar-style.
    /// A custom fullName that is neither the name nor "<form> of <name>"
    /// is left alone.
    pub fn set_state_form(&mut self, id: u32, form_name: &str) -> bool {
        let Some(cat) = state_form_category(form_name) else { return false };
        if id == 0 { return false; }
        let Some(s) = self.states.iter_mut().find(|s| s.id == id && !s.removed) else { return false };
        if s.form_name == form_name { return false; }
        let old = s.form_name.clone();
        s.form_name = form_name.to_string();
        s.form = cat.to_string();
        if s.full_name == s.name || s.full_name == format!("{old} of {}", s.name) {
            s.full_name = if form_name == "Kingdom" && s.name.len() == 1 {
                s.name.clone() // ARE convention: single-letter kingdoms stay bare
            } else {
                format!("{form_name} of {}", s.name)
            };
        }
        true
    }

    pub fn set_state_props(&mut self, id: u32, kind: &str, expansionism: f64) -> bool {
        if id == 0 || !CULTURE_TYPES.contains(&kind) || !expansionism.is_finite() { return false; }
        let Some(s) = self.states.iter_mut().find(|s| s.id == id && !s.removed) else { return false };
        s.kind = kind.to_string();
        s.expansionism = expansionism.clamp(0.0, 99.0);
        true
    }

    pub fn set_culture_props(&mut self, id: u32, kind: &str, expansionism: f64, code: &str) -> bool {
        if id == 0 || !CULTURE_TYPES.contains(&kind) || !expansionism.is_finite() { return false; }
        let Some(c) = self.cultures.iter_mut().find(|c| c.id == id && !c.removed) else { return false };
        c.kind = kind.to_string();
        c.expansionism = expansionism.clamp(0.0, 99.0);
        c.code = code.trim().chars().take(8).collect();
        true
    }

    /// Burg group (city/town/village/fort/monastery). Capitals stay
    /// "capital" — Azgaar derives icon/label class from it.
    pub fn set_burg_group(&mut self, id: u32, group: &str) -> bool {
        if !BURG_GROUPS.contains(&group) { return false; }
        let Some(b) = self.burgs.iter_mut().find(|b| b.id == id && !b.removed) else { return false };
        if b.capital && group != "capital" { return false; }
        if !b.capital && group == "capital" { return false; }
        b.group = group.to_string();
        true
    }

    pub fn set_route_group(&mut self, id: u32, group: &str) -> bool {
        if !ROUTE_GROUPS.contains(&group) { return false; }
        let Some(r) = self.routes.iter_mut().find(|r| r.id == id && !r.removed) else { return false };
        r.group = group.to_string();
        true
    }

    pub fn set_river_group(&mut self, id: u32, group: &str) -> bool {
        if !RIVER_GROUPS.contains(&group) { return false; }
        let Some(r) = self.rivers.iter_mut().find(|r| r.id == id && !r.removed) else { return false };
        r.group = group.to_string();
        true
    }

    /// Distance scale (map units -> real units) + unit label, saved to
    /// settings units.distance exactly where Azgaar reads it.
    pub fn set_distance(&mut self, scale: f64, unit: &str) -> bool {
        if !scale.is_finite() || scale <= 0.0 || scale > 1000.0 { return false; }
        let unit = unit.trim();
        if unit.is_empty() || unit.len() > 16 { return false; }
        self.distance_scale = scale;
        self.distance_unit = unit.to_string();
        true
    }

    fn esc(s: &str) -> String {
        s.chars().filter(|c| !c.is_control() || *c == '\t')
            .collect::<String>()
            .replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
            .replace('"', "&quot;")
    }

    /// Vector atlas: terrain cells, kingdom wash + borders, rivers,
    /// routes, towns, kingdom/capital labels, title, scale bar, legend.
    /// Coordinates are map units; print-ready at any size.
    pub fn export_svg(&self) -> String {
        let mut layers = crate::render::Layers::default();
        layers.legend = true;
        layers.label_style = self.label_style;
        layers.relief_density = self.relief_density;
        layers.relief_size = self.relief_size;
        layers.palette = self.palette;
        self.export_svg_layers(layers)
    }

    /// SVG honouring the editor's current layer toggles.
    pub fn export_svg_layers(&self, layers: crate::render::Layers) -> String {
        let (w, h) = (self.width, self.height);
        // Legend layout first so the canvas grows instead of dropping
        // kingdoms: wrap entries into rows under the panel.
        let legend_entries: Vec<(String, [u8; 3])> = if !layers.legend { Vec::new() }
            else if layers.biomes {
                self.biomes.iter().filter(|b| b.id != 0).map(|b| (b.name.clone(), b.color)).collect()
            } else if layers.cultures {
                self.active_cultures().map(|c| (c.name.clone(), c.color)).collect()
            } else {
                self.active_states().map(|s| (s.full_name.clone(), s.color)).collect()
            };
        let mut legend: Vec<(f64, f64, &(String, [u8; 3]))> = Vec::new();
        {
            let (mut lx, mut row) = (40.0f64, 0usize);
            for e in &legend_entries {
                let ew = 24.0 + 7.0 * e.0.chars().count() as f64;
                if lx + ew > w + 40.0 && lx > 40.0 { lx = 40.0; row += 1; }
                legend.push((lx, row as f64, e));
                lx += ew;
            }
        }
        let legend_rows = if legend.is_empty() { 0.0 }
            else { legend.iter().map(|e| e.1).fold(0.0, f64::max) + 1.0 };
        let extra = 96.0 + legend_rows * 18.0 + 34.0;
        let mut o = String::with_capacity(1 << 20);
        o.push_str(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\">\n",
            w + 80.0, h + extra, w + 80.0, h + extra));
        o.push_str(&format!("<rect width=\"100%\" height=\"100%\" fill=\"#f3eddc\"/>\n"));
        o.push_str(&format!(
            "<text x=\"{}\" y=\"42\" text-anchor=\"middle\" font-family=\"Cinzel,serif\" font-size=\"30\" letter-spacing=\"6\" fill=\"#2b261e\">{}</text>\n",
            (w + 80.0) / 2.0, Self::esc(&self.name.to_uppercase())));
        o.push_str("<g transform=\"translate(40,64)\">\n");
        let sea = crate::render::palette(layers.palette).water_shallow_deep
            .last().copied().unwrap_or([0xB9, 0xE1, 0xFF]);
        o.push_str(&format!("<rect width=\"{w}\" height=\"{h}\" fill=\"#{:02x}{:02x}{:02x}\"/>\n",
            sea[0], sea[1], sea[2]));
        for (i, cell) in self.cells.iter().enumerate() {
            if cell.polygon.len() < 3 { continue; }
            let c = crate::render::cell_color(self, i, layers);
            let pts: Vec<String> = cell.polygon.iter()
                .map(|p| format!("{:.1},{:.1}", p.0, p.1)).collect();
            o.push_str(&format!("<polygon points=\"{}\" fill=\"#{:02x}{:02x}{:02x}\"/>\n",
                pts.join(" "), c[0], c[1], c[2]));
        }
        // Borders + coast as shared edges.
        for (i, cell) in self.cells.iter().enumerate() {
            for &n in &cell.neighbors {
                if n <= i { continue; }
                let other = &self.cells[n];
                let coast = layers.terrain && cell.is_land() != other.is_land();
                let border = layers.borders && cell.is_land() && other.is_land()
                    && cell.state != 0 && other.state != 0 && cell.state != other.state;
                if !coast && !border { continue; }
                if let Some((a, b)) = crate::render::shared_edge(cell, other) {
                    let (stroke, sw) = if coast { ("#465a69", 1.1) } else { ("#342c24", 1.2) };
                    o.push_str(&format!(
                        "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{stroke}\" stroke-width=\"{sw}\"/>\n",
                        a.0, a.1, b.0, b.1));
                }
            }
        }
        if layers.relief && layers.terrain {
            for icon in crate::render::relief_icons_with(self, layers.relief_density, layers.relief_size) {
                let ink = icon.kind.ink();
                let (segs, discs) = crate::render::relief_glyph(icon.kind, icon.variant);
                o.push_str(&format!(
                    "<g data-relief=\"{}\" stroke=\"#{:02x}{:02x}{:02x}\" stroke-width=\"0.9\" fill=\"none\" stroke-linecap=\"round\">\n",
                    icon.kind.azgaar_type(), ink[0], ink[1], ink[2]));
                for (a, b) in &segs {
                    o.push_str(&format!(
                        "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\"/>\n",
                        icon.x + a.0 * icon.size, icon.y + a.1 * icon.size,
                        icon.x + b.0 * icon.size, icon.y + b.1 * icon.size));
                }
                for (c, rad) in &discs {
                    o.push_str(&format!(
                        "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"#{:02x}{:02x}{:02x}\" stroke=\"none\"/>\n",
                        icon.x + c.0 * icon.size, icon.y + c.1 * icon.size,
                        rad * icon.size, ink[0], ink[1], ink[2]));
                }
                o.push_str("</g>\n");
            }
        }
        for route in self.active_routes().filter(|_| layers.routes) {
            let sea = route.group == "searoutes";
            let pts: Vec<String> = route.points.iter()
                .map(|p| format!("{:.1},{:.1}", p.0, p.1)).collect();
            o.push_str(&format!(
                "<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"4 3\"/>\n",
                pts.join(" "), if sea { "#506eaa" } else { "#7a5430" }));
        }
        for river in self.active_rivers().filter(|_| layers.rivers) {
            let raw: Vec<(f64, f64)> = river.cells.iter()
                .filter_map(|&c| self.cells.get(c)).map(|c| (c.x, c.y)).collect();
            let pts = crate::render::chaikin(&raw, 2);
            if pts.len() < 2 { continue; }
            let sw = crate::render::river_width(river.discharge, river.width, river.length);
            let p: Vec<String> = pts.iter().map(|q| format!("{:.1},{:.1}", q.0, q.1)).collect();
            o.push_str(&format!(
                "<polyline points=\"{}\" fill=\"none\" stroke=\"#3466ba\" stroke-width=\"{:.2}\" stroke-linecap=\"round\"/>\n",
                p.join(" "), sw * 1.6));
        }
        if layers.grid {
            let mut gx = 100.0;
            while gx < w {
                o.push_str(&format!("<line x1=\"{gx}\" y1=\"0\" x2=\"{gx}\" y2=\"{h}\" stroke=\"#78828c\" stroke-width=\"0.5\"/>\n"));
                gx += 100.0;
            }
            let mut gy = 100.0;
            while gy < h {
                o.push_str(&format!("<line x1=\"0\" y1=\"{gy}\" x2=\"{w}\" y2=\"{gy}\" stroke=\"#78828c\" stroke-width=\"0.5\"/>\n"));
                gy += 100.0;
            }
        }
        let ls = layers.label_style;
        let halo_attrs = |g: crate::render::LabelGroupStyle| -> String {
            if g.halo {
                format!(" stroke=\"#{:02x}{:02x}{:02x}\" stroke-width=\"0.6\" paint-order=\"stroke\"",
                    g.halo_color[0], g.halo_color[1], g.halo_color[2])
            } else { String::new() }
        };
        for s in self.active_states().filter(|_| layers.labels && layers.kingdoms) {
            if let Some((x, y)) = self.state_centroid(s.id) {
                o.push_str(&format!(
                    "<text x=\"{x:.0}\" y=\"{y:.0}\" text-anchor=\"middle\" font-family=\"Cinzel,serif\" font-size=\"{:.1}\" letter-spacing=\"3\" fill=\"#{:02x}{:02x}{:02x}\"{}>{}</text>\n",
                    17.0 * ls.kingdom.scale,
                    ls.kingdom.color[0], ls.kingdom.color[1], ls.kingdom.color[2],
                    halo_attrs(ls.kingdom), Self::esc(&s.name.to_uppercase())));
            }
        }
        if layers.labels && layers.rivers {
            let mut rivers: Vec<_> = self.active_rivers().collect();
            rivers.sort_by(|a, b| b.length.partial_cmp(&a.length).unwrap());
            for river in rivers.into_iter().take(40) {
                if river.name.is_empty() || river.cells.len() < 3 { continue; }
                let mid = river.cells[river.cells.len() / 2];
                if let Some(c) = self.cells.get(mid) {
                    o.push_str(&format!(
                        "<text x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"middle\" font-family=\"Georgia,serif\" font-style=\"italic\" font-size=\"{:.1}\" fill=\"#{:02x}{:02x}{:02x}\"{}>{}</text>\n",
                        c.x, c.y - 4.0, 10.0 * ls.river.scale,
                        ls.river.color[0], ls.river.color[1], ls.river.color[2],
                        halo_attrs(ls.river), Self::esc(&river.name)));
                }
            }
        }
        if layers.labels && layers.routes {
            let mut routes: Vec<_> = self.active_routes()
                .filter(|r| !r.name.is_empty() && !r.name.to_lowercase().contains("unnamed") && r.points.len() >= 2).collect();
            routes.sort_by(|a, b| b.length.partial_cmp(&a.length).unwrap());
            for route in routes.into_iter().take(30) {
                let mid = route.points[route.points.len() / 2];
                o.push_str(&format!(
                    "<text data-route-label=\"{}\" x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"middle\" font-family=\"Georgia,serif\" font-size=\"{:.1}\" fill=\"#{:02x}{:02x}{:02x}\"{}>{}</text>\n",
                    Self::esc(&route.name), mid.0, mid.1 - 4.0, 10.0 * ls.route.scale,
                    ls.route.color[0], ls.route.color[1], ls.route.color[2],
                    halo_attrs(ls.route), Self::esc(&route.name)));
            }
        }
        if layers.decor {
            for icon in &self.decor {
                o.push_str(&crate::icons::svg_icon(icon));
            }
        }
        for b in self.active_burgs().filter(|_| layers.towns) {
            let r = if b.capital { 3.4 } else { 1.7 };
            o.push_str(&format!(
                "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{r}\" fill=\"#faf7ee\" stroke=\"#2b261e\" stroke-width=\"1.2\"/>\n",
                b.x, b.y));
            if layers.labels {
                // All towns labelled (vector scales): capitals
                // centred above the dot, towns right of it.
                let (g, anchor, dx, dy, base) = if b.capital {
                    (ls.capital, "middle", 0.0, -7.0, 12.0)
                } else {
                    (ls.town, "start", 4.0, 3.0, 9.0)
                };
                o.push_str(&format!(
                    "<text data-town-label=\"{}\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"{anchor}\" font-family=\"Georgia,serif\" font-size=\"{:.1}\" fill=\"#{:02x}{:02x}{:02x}\"{}>{}</text>\n",
                    Self::esc(&b.name), b.x + dx, b.y + dy, base * g.scale,
                    g.color[0], g.color[1], g.color[2],
                    halo_attrs(g), Self::esc(&b.name)));
            }
        }
        o.push_str(&format!("<rect width=\"{w}\" height=\"{h}\" fill=\"none\" stroke=\"#2b261e\" stroke-width=\"1.5\"/>\n"));
        o.push_str("</g>\n");
        // Legend (all kingdoms, wrapped) + scale bar under the panel.
        let ly0 = h + 92.0;
        for (lx, row, e) in &legend {
            let ly = ly0 + row * 18.0;
            o.push_str(&format!(
                "<rect x=\"{lx:.0}\" y=\"{:.0}\" width=\"12\" height=\"12\" fill=\"#{:02x}{:02x}{:02x}\" stroke=\"#2b261e\"/>\n",
                ly - 10.0, e.1[0], e.1[1], e.1[2]));
            o.push_str(&format!(
                "<text x=\"{:.0}\" y=\"{ly:.0}\" font-family=\"Georgia,serif\" font-size=\"12\" fill=\"#2b261e\">{}</text>\n",
                lx + 16.0, Self::esc(&e.0)));
        }
        let ly = ly0 + (legend_rows - 1.0).max(0.0) * 18.0;
        // Nice-number scale bar that fits the panel at any scale.
        let nice = crate::render::nice_distance(170.0 * self.distance_scale);
        let bar_units = nice / self.distance_scale.max(0.000_001);
        let bx = 40.0 + w - bar_units;
        o.push_str(&format!(
            "<g stroke=\"#2b261e\"><rect x=\"{bx:.0}\" y=\"{:.0}\" width=\"{:.0}\" height=\"5\" fill=\"#2b261e\"/><rect x=\"{:.0}\" y=\"{:.0}\" width=\"{:.0}\" height=\"5\" fill=\"#faf7ee\"/></g>\n",
            ly + 14.0, bar_units / 2.0, bx + bar_units / 2.0, ly + 14.0, bar_units / 2.0));
        o.push_str(&format!(
            "<text x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"middle\" font-family=\"Georgia,serif\" font-size=\"11\" fill=\"#2b261e\">{}{}</text>\n",
            bx + bar_units / 2.0, ly + 32.0,
            Self::esc(&crate::render::format_distance(nice, &self.distance_unit)), ""));
        o.push_str("</svg>\n");
        o
    }

    /// GeoJSON FeatureCollection in map-unit coordinates (y flipped so
    /// north is up in GIS tools): per-cell polygons grouped per
    /// kingdom as MultiPolygon (not dissolved), towns as Points, rivers/routes as
    /// LineStrings. Properties carry the editor fields.
    pub fn export_geojson(&self) -> String {
        let mut features: Vec<Value> = Vec::new();
        for s in self.active_states() {
            let polys: Vec<Value> = self.cells.iter()
                .filter(|c| c.is_land() && c.state == s.id && c.polygon.len() >= 3)
                .map(|c| {
                    // Reverse after y-flip: RFC 7946 exterior rings are
                    // counter-clockwise.
                    let mut ring: Vec<Value> = c.polygon.iter().rev()
                        .map(|p| serde_json::json!([round2(p.0), round2(self.height - p.1)])).collect();
                    if let Some(first) = ring.first().cloned() { ring.push(first); }
                    Value::Array(vec![Value::Array(ring)])
                }).collect();
            let capital = self.burgs.iter().find(|b| b.id == s.capital_burg)
                .map(|b| b.name.clone()).unwrap_or_default();
            features.push(serde_json::json!({
                "type": "Feature",
                "geometry": {"type": "MultiPolygon", "coordinates": polys},
                "properties": {"kind": "kingdom", "id": s.id, "name": s.name,
                    "fullName": s.full_name, "formName": s.form_name, "form": s.form,
                    "type": s.kind, "capital": capital,
                    "color": format!("#{:02x}{:02x}{:02x}", s.color[0], s.color[1], s.color[2])}
            }));
        }
        for b in self.active_burgs() {
            features.push(serde_json::json!({
                "type": "Feature",
                "geometry": {"type": "Point", "coordinates": [round2(b.x), round2(self.height - b.y)]},
                "properties": {"kind": "town", "id": b.id, "name": b.name,
                    "capital": b.capital, "group": b.group, "population": b.population,
                    "state": self.states.iter().find(|s| s.id == b.state).map(|s| s.name.clone()).unwrap_or_default()}
            }));
        }
        for r in self.active_rivers() {
            let coords: Vec<Value> = r.cells.iter().filter_map(|&c| self.cells.get(c))
                .map(|c| serde_json::json!([round2(c.x), round2(self.height - c.y)])).collect();
            if coords.len() < 2 { continue; }
            features.push(serde_json::json!({
                "type": "Feature",
                "geometry": {"type": "LineString", "coordinates": coords},
                "properties": {"kind": "river", "id": r.id, "name": r.name,
                    "group": r.group, "length": r.length, "discharge": r.discharge}
            }));
        }
        for r in self.active_routes() {
            let coords: Vec<Value> = r.points.iter()
                .map(|p| serde_json::json!([round2(p.0), round2(self.height - p.1)])).collect();
            if coords.len() < 2 { continue; }
            features.push(serde_json::json!({
                "type": "Feature",
                "geometry": {"type": "LineString", "coordinates": coords},
                "properties": {"kind": "route", "id": r.id, "name": r.name, "group": r.group}
            }));
        }
        for i in &self.decor {
            features.push(serde_json::json!({
                "type": "Feature",
                "geometry": {"type": "Point", "coordinates": [round2(i.x), round2(self.height - i.y)]},
                "properties": {"kind": "decor-icon", "id": i.id, "icon": i.kind.slug(), "size": i.size}
            }));
        }
        serde_json::json!({"type": "FeatureCollection", "name": self.name,
            "fantasyGenerator": {"units": "map units, y flipped (north up)",
                "distanceScale": self.distance_scale, "distanceUnit": self.distance_unit},
            "features": features}).to_string()
    }

    /// Plain JSON world summary: every editable entity, no geometry
    /// beyond town/centroid positions. For story notes / other tools.
    pub fn export_json(&self) -> String {
        let stats = self.state_stats();
        serde_json::json!({
            "name": self.name, "version": self.version, "seed": self.seed,
            "canvas": [self.width, self.height],
            "distance": {"scale": self.distance_scale, "unit": self.distance_unit},
            "decorIcons": self.decor.iter().map(|i| serde_json::json!({
                "id": i.id, "icon": i.kind.slug(), "x": round2(i.x), "y": round2(i.y),
                "size": i.size })).collect::<Vec<_>>(),
            "kingdoms": self.active_states().map(|s| {
                let (cells, towns) = stats.get(&s.id).copied().unwrap_or((0, 0));
                serde_json::json!({"id": s.id, "name": s.name, "fullName": s.full_name,
                    "formName": s.form_name, "form": s.form, "type": s.kind,
                    "expansionism": s.expansionism,
                    "color": format!("#{:02x}{:02x}{:02x}", s.color[0], s.color[1], s.color[2]),
                    "capital": self.burgs.iter().find(|b| b.id == s.capital_burg).map(|b| b.name.clone()),
                    "cells": cells, "towns": towns, "components": self.state_components(s.id),
                    "note": s.note})
            }).collect::<Vec<_>>(),
            "towns": self.active_burgs().map(|b| serde_json::json!({
                "id": b.id, "name": b.name, "capital": b.capital, "group": b.group,
                "population": b.population, "x": round2(b.x), "y": round2(b.y),
                "kingdom": self.states.iter().find(|s| s.id == b.state).map(|s| s.name.clone()),
                "culture": self.cultures.iter().find(|c| c.id == b.culture).map(|c| c.name.clone()),
                "note": b.note})).collect::<Vec<_>>(),
            "cultures": self.active_cultures().map(|c| serde_json::json!({
                "id": c.id, "name": c.name, "type": c.kind, "code": c.code,
                "expansionism": c.expansionism,
                "cells": self.cells.iter().filter(|x| x.is_land() && x.culture == c.id).count()})
            ).collect::<Vec<_>>(),
            "provinces": self.active_provinces().map(|p| serde_json::json!({
                "id": p.id, "name": p.name,
                "kingdom": self.states.iter().find(|s| s.id == p.state).map(|s| s.name.clone()),
                "cells": self.cells.iter().filter(|x| x.is_land() && x.province == p.id).count()})
            ).collect::<Vec<_>>(),
            "rivers": self.active_rivers().map(|r| serde_json::json!({
                "id": r.id, "name": r.name, "group": r.group, "length": r.length,
                "discharge": r.discharge, "parent": r.parent, "basin": r.basin})
            ).collect::<Vec<_>>(),
            "routes": self.active_routes().map(|r| serde_json::json!({
                "id": r.id, "name": r.name, "group": r.group,
                "points": r.points.len()})).collect::<Vec<_>>(),
            "biomes": self.biomes.iter().filter(|b| b.id != 0).map(|b| serde_json::json!({
                "id": b.id, "name": b.name,
                "landCells": self.cells.iter().filter(|x| x.is_land() && x.biome == b.id).count()})
            ).collect::<Vec<_>>(),
        }).to_string()
    }

    pub fn summary(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Map: {} (Azgaar format {}, seed {})\n", self.name, self.version, self.seed));
        out.push_str(&format!("Canvas: {}x{}  spacing {:.2}\n", self.width, self.height, self.spacing));
        out.push_str(&format!(
            "Cells: {} pack ({} land)\n",
            self.cells.len(),
            self.land_cells()
        ));
        out.push_str(&format!(
            "World: lat {:.1}..{:.1} lon {:.1}..{:.1} equator {:.0}C poles {:.0}/{:.0}C precip {:.0}% winds {:?}\n",
            self.world.lat_s, self.world.lat_n, self.world.lon_w, self.world.lon_e,
            self.world.equator, self.world.north_pole, self.world.south_pole,
            self.world.precipitation, self.world.winds));
        out.push_str(&format!("Kingdoms: {}\n", self.active_states().count()));
        let stats = self.state_stats();
        let mut states: Vec<&State> = self.active_states().collect();
        states.sort_by(|a, b| a.name.cmp(&b.name));
        for s in states {
            let (cells, towns) = stats.get(&s.id).copied().unwrap_or((0, 0));
            let capital = self
                .burgs
                .iter()
                .find(|b| b.id == s.capital_burg)
                .map(|b| b.name.as_str())
                .unwrap_or("-");
            out.push_str(&format!(
                "  {} ({}) capital {} — {} cells, {} towns, {} component(s)\n",
                s.name,
                s.form_name,
                capital,
                cells,
                towns,
                self.state_components(s.id)
            ));
        }
        out.push_str(&format!("Towns: {}\n", self.active_burgs().count()));
        out.push_str(&format!(
            "Capitals: {}\n",
            self.capitals().iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(" ")
        ));
        out.push_str(&format!("Palette: {}\n", crate::render::palette(self.palette).name));
        out.push_str(&format!("Cultures: {}\n", self.active_cultures().count()));
        out.push_str(&format!("Rivers: {}\n", self.active_rivers().count()));
        out.push_str(&format!("Routes: {}\n", self.active_routes().count()));
        out.push_str(&format!("Provinces: {}\n", self.active_provinces().count()));
        {
            let icons = crate::render::relief_icons(self);
            let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
            for i in &icons { *kinds.entry(i.kind.azgaar_type()).or_default() += 1; }
            out.push_str(&format!(
                "Relief icons: {} derived (density x{:.2}, size x{:.2}), {} stored{}, regenerate on save: {}\n",
                icons.len(), self.relief_density, self.relief_size,
                self.relief_stored_count, format!(" derived kinds {kinds:?}"),
                self.relief_regenerate));
            let ls = self.label_style;
            out.push_str(&format!(
                "Label style: kingdom x{:.2} #{:02x}{:02x}{:02x} halo {} · capital x{:.2} · town x{:.2} · river x{:.2} · route x{:.2}\n",
                ls.kingdom.scale, ls.kingdom.color[0], ls.kingdom.color[1], ls.kingdom.color[2],
                ls.kingdom.halo, ls.capital.scale, ls.town.scale, ls.river.scale, ls.route.scale));
        }
        for p in self.active_provinces() {
            let cells = self.cells.iter().filter(|c| c.province == p.id).count();
            let owner = self.states.iter().find(|s| s.id == p.state).map(|s| s.name.as_str()).unwrap_or("-");
            out.push_str(&format!("  province {} (in {}) — {} cells\n", p.name, owner, cells));
        }
        let biome_cells: Vec<String> = self.biomes.iter().filter(|b| b.id != 0)
            .map(|b| (b, self.cells.iter().filter(|c| c.is_land() && c.biome == b.id).count()))
            .filter(|(_, n)| *n > 0)
            .map(|(b, n)| format!("{} {}", b.name, n)).collect();
        out.push_str(&format!("Biomes (land cells): {}\n", biome_cells.join(", ")));
        let kingdom_notes: Vec<&str> = self.active_states().filter(|s| !s.note.trim().is_empty())
            .map(|s| s.name.as_str()).collect();
        let town_notes: Vec<&str> = self.active_burgs().filter(|b| !b.note.trim().is_empty())
            .map(|b| b.name.as_str()).collect();
        out.push_str(&format!("Notes: kingdoms [{}], towns [{}]\n",
            kingdom_notes.join(", "), town_notes.join(", ")));
        let dups = self.duplicate_names();
        if !dups.is_empty() {
            out.push_str(&format!("Duplicate names: {}\n", dups.join(", ")));
        }
        out
    }
}


/// The 15 height bands of Hubert's doodle route: 4 ocean + 11 land.
/// Azgaar's image converter understands at most 15 colours; we quantize
/// any PNG to exactly these heights by luminance.
pub const HEIGHT_BANDS: [f64; 15] = [0.0, 5.0, 10.0, 15.0, 24.0, 28.0, 32.0, 36.0, 40.0, 44.0, 48.0, 52.0, 56.0, 61.0, 66.0];

#[derive(Clone, Debug)]
pub struct HeightmapImage {
    pub width: u32,
    pub height: u32,
    /// Quantized height per pixel (one of HEIGHT_BANDS).
    pub heights: Vec<f64>,
    pub band_counts: [usize; 15],
    pub source_name: String,
}

impl HeightmapImage {
    pub fn from_png_bytes(bytes: &[u8], source_name: String) -> Result<HeightmapImage> {
        let img = image::load_from_memory(bytes)
            .map_err(|e| MapError::Format(format!("heightmap image: {e}")))?
            .to_luma8();
        let (width, height) = (img.width(), img.height());
        if width == 0 || height == 0 || width > 8192 || height > 8192 {
            return Err(MapError::Format("heightmap image empty or over 8192px".into()));
        }
        let mut heights = Vec::with_capacity((width * height) as usize);
        let mut band_counts = [0usize; 15];
        for px in img.pixels() {
            // One scale everywhere: grey = height/100*255 (Azgaar's
            // convention), nearest of the 15 bands. Export uses the
            // same mapping, so quantize->export->import is identity,
            // and Hubert's 15-colour files import band-for-band.
            let h = px[0] as f64 / 255.0 * 100.0;
            let band = HEIGHT_BANDS.iter().enumerate()
                .min_by(|a, b| (a.1 - h).abs().partial_cmp(&(b.1 - h).abs()).unwrap())
                .map(|(i, _)| i).unwrap_or(0);
            band_counts[band] += 1;
            heights.push(HEIGHT_BANDS[band]);
        }
        Ok(HeightmapImage { width, height, heights, band_counts, source_name })
    }
    pub fn load(path: &Path) -> Result<HeightmapImage> {
        let bytes = std::fs::read(path)?;
        Self::from_png_bytes(&bytes, path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
    }
    /// Bilinear sample at normalized (0..1, 0..1), y down like the map.
    pub fn sample(&self, u: f64, v: f64) -> f64 {
        let x = (u.clamp(0.0, 1.0) * (self.width - 1) as f64).clamp(0.0, (self.width - 1) as f64);
        let y = (v.clamp(0.0, 1.0) * (self.height - 1) as f64).clamp(0.0, (self.height - 1) as f64);
        let (x0, y0) = (x.floor() as u32, y.floor() as u32);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let (fx, fy) = (x - x0 as f64, y - y0 as f64);
        let at = |xx: u32, yy: u32| self.heights[(yy * self.width + xx) as usize];
        (at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx) * (1.0 - fy)
            + (at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx) * fy
    }
    pub fn land_fraction(&self) -> f64 {
        let land: usize = self.band_counts[4..].iter().sum();
        land as f64 / self.heights.len().max(1) as f64
    }
    /// Preview RGBA (downscaled to max 360px wide): Islamabad-ish tint
    /// per band so the import dialog shows land/sea at a glance.
    pub fn preview_rgba(&self) -> (u32, u32, Vec<u8>) {
        const TINT: [[u8; 3]; 15] = [
            [0x8F,0xC8,0xF2],[0xB9,0xE1,0xFF],[0xDC,0xF0,0xFF],[0xF5,0xFA,0xFA],
            [0xAA,0xC3,0x78],[0xB9,0xC4,0x7E],[0xC9,0xC2,0x85],[0xD9,0xC4,0x8E],
            [0xE6,0xCD,0x9B],[0xD8,0xB4,0x82],[0xC8,0x9B,0x69],[0xC3,0x73,0x3C],
            [0xB5,0x5A,0x22],[0xAA,0x4B,0x00],[0xA0,0x32,0x1E],
        ];
        let step = ((self.width as f64 / 360.0).ceil() as u32).max(1);
        let (w, h) = (self.width.div_ceil(step), self.height.div_ceil(step));
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for yy in 0..h {
            for xx in 0..w {
                let hv = self.heights[(((yy * step).min(self.height - 1)) * self.width
                    + (xx * step).min(self.width - 1)) as usize];
                let band = HEIGHT_BANDS.iter().position(|&b| b == hv).unwrap_or(0);
                rgba.extend_from_slice(&[TINT[band][0], TINT[band][1], TINT[band][2], 255]);
            }
        }
        (w, h, rgba)
    }
    /// Save the quantized 15-grey PNG (Azgaar Image Converter ready) —
    /// the new-map scaffold: doodle -> this file -> Azgaar, or apply
    /// straight onto an existing map in-app.
    /// Quantized 15-grey image; progress callback per row chunk,
    /// false cancels (async export worker, pass 23).
    pub fn quantized_image(&self, progress: &dyn Fn(f32) -> bool)
        -> Option<image::GrayImage> {
        let mut img = image::GrayImage::new(self.width, self.height);
        for y in 0..self.height {
            if y % 64 == 0 && !progress(y as f32 / self.height.max(1) as f32) {
                return None;
            }
            for x in 0..self.width {
                let hv = self.heights[(y * self.width + x) as usize];
                let grey = (hv / 100.0 * 255.0).round() as u8;
                img.put_pixel(x, y, image::Luma([grey]));
            }
        }
        Some(img)
    }
    pub fn save_quantized_png(&self, path: &Path) -> Result<()> {
        let img = self.quantized_image(&|_| true).expect("never cancels");
        img.save(path).map_err(|e| MapError::Format(format!("heightmap save: {e}")))?;
        Ok(())
    }
    pub fn summary(&self) -> String {
        format!("{}: {}x{}, {} of 15 bands used, {:.0}% land",
            self.source_name, self.width, self.height,
            self.band_counts.iter().filter(|&&c| c > 0).count(),
            self.land_fraction() * 100.0)
    }
}

/// Canvas shape for a blank-world scaffold. Preserve keeps the
/// doodle's own aspect (long side 1440) instead of stretching it
/// into the ARE portrait.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ScaffoldAspect {
    #[default]
    PreserveImage,
    Portrait,
    Landscape,
    Square,
}
impl ScaffoldAspect {
    pub fn label(self) -> &'static str {
        match self {
            ScaffoldAspect::PreserveImage => "Match image",
            ScaffoldAspect::Portrait => "Portrait 960x1440",
            ScaffoldAspect::Landscape => "Landscape 1440x960",
            ScaffoldAspect::Square => "Square 1200x1200",
        }
    }
    pub fn parse(v: &str) -> Option<ScaffoldAspect> {
        match v.to_lowercase().as_str() {
            "preserve" | "image" | "match" => Some(ScaffoldAspect::PreserveImage),
            "portrait" => Some(ScaffoldAspect::Portrait),
            "landscape" => Some(ScaffoldAspect::Landscape),
            "square" => Some(ScaffoldAspect::Square),
            _ => None,
        }
    }
    pub fn dimensions(self, img: &HeightmapImage) -> (f64, f64) {
        match self {
            ScaffoldAspect::Portrait => (960.0, 1440.0),
            ScaffoldAspect::Landscape => (1440.0, 960.0),
            ScaffoldAspect::Square => (1200.0, 1200.0),
            ScaffoldAspect::PreserveImage => {
                let a = img.width as f64 / img.height.max(1) as f64;
                // Long side 1440, short side clamped so extreme
                // doodles stay editable (aspect kept within 1:3..3:1).
                if a >= 1.0 { (1440.0, (1440.0 / a).clamp(480.0, 1440.0)) }
                else { ((1440.0 * a).clamp(480.0, 1440.0), 1440.0) }
            }
        }
    }
    /// Human preview of the scaffold canvas + a warning when the
    /// chosen shape distorts the doodle (clamped aspect or stretch).
    pub fn preview(self, img: &HeightmapImage) -> (f64, f64, Option<String>) {
        let (w, h) = self.dimensions(img);
        let img_a = img.width as f64 / img.height.max(1) as f64;
        let out_a = w / h;
        let warning = if !(0.01..=0.95).contains(&img.land_fraction()) {
            Some(format!("Land fraction {:.0}% — a new map needs 1-95% land; Create will refuse.", img.land_fraction() * 100.0))
        } else { match self {
            ScaffoldAspect::PreserveImage if !(1.0 / 3.0..=3.0).contains(&img_a) => Some(format!(
                "Image aspect {img_a:.2} is extreme — canvas clamped to {w:.0}x{h:.0} (max 3:1), so the doodle will stretch.")),
            ScaffoldAspect::PreserveImage => None,
            _ if (out_a / img_a - 1.0).abs() > 0.05 => Some(format!(
                "Image aspect {img_a:.2} stretched to {out_a:.2} for this shape — landforms will distort. Match image keeps proportions.")),
            _ => None,
        } };
        (w.trunc(), h.trunc(), warning)
    }
}

/// Pack triangulation shared by every feature outline (was rebuilt
/// per feature: 5x the Delaunay work on a scaffold).
struct PackTri {
    vc: Vec<[usize; 3]>,
    vv: Vec<[i64; 3]>,
    cell_tris: Vec<Vec<usize>>,
    centers: Vec<(f64, f64)>,
}
fn outline_center(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> (f64, f64) {
    let d = 2.0 * (a.0 * (b.1 - c.1) + b.0 * (c.1 - a.1) + c.0 * (a.1 - b.1));
    if d.abs() < 1e-12 { return ((a.0 + b.0 + c.0) / 3.0, (a.1 + b.1 + c.1) / 3.0); }
    let (a2, b2, c2) = (a.0 * a.0 + a.1 * a.1, b.0 * b.0 + b.1 * b.1, c.0 * c.0 + c.1 * c.1);
    ((a2 * (b.1 - c.1) + b2 * (c.1 - a.1) + c2 * (a.1 - b.1)) / d,
     (a2 * (c.0 - b.0) + b2 * (a.0 - c.0) + c2 * (b.0 - a.0)) / d)
}
fn pack_triangulation(pack_pts: &[(f64, f64)], boundary: &[(f64, f64)]) -> PackTri {
    let all: Vec<(f64, f64)> = pack_pts.iter().chain(boundary.iter()).copied().collect();
    let tri = crate::delaunay_js::triangulate(&all);
    let ntri = tri.triangles.len() / 3;
    let vc: Vec<[usize; 3]> = (0..ntri).map(|t| {
        [tri.triangles[3 * t], tri.triangles[3 * t + 1], tri.triangles[3 * t + 2]]
    }).collect();
    let vv: Vec<[i64; 3]> = (0..ntri).map(|t| {
        let mut a = [-1i64; 3];
        for e in 0..3 {
            let opp = tri.halfedges[3 * t + e];
            if opp != -1 { a[e] = opp / 3; }
        }
        a
    }).collect();
    let mut cell_tris: Vec<Vec<usize>> = vec![Vec::new(); pack_pts.len()];
    for (t, pts) in vc.iter().enumerate() {
        for &pt in pts { if pt < pack_pts.len() { cell_tris[pt].push(t); } }
    }
    let pts: Vec<(f64, f64)> = pack_pts.iter().chain(boundary.iter()).copied().collect();
    let centers = vc.iter().map(|t| outline_center(pts[t[0]], pts[t[1]], pts[t[2]])).collect();
    PackTri { vc, vv, cell_tris, centers }
}

/// Azgaar markupPack outline for one pack feature: Voronoi vertex
/// indices (Delaunay triangle ids) walked by connectVertices.
/// Returns (firstCell, chain). Golden-tested against ARE's saved
/// pack-feature vertices.
fn feature_outline(
    pack_pts: &[(f64, f64)],
    boundary: &[(f64, f64)],
    pack_feature: &[u32],
    fid: u32,
) -> Option<(usize, Vec<usize>)> {
    feature_outline_tri(&pack_triangulation(pack_pts, boundary), pack_pts, pack_feature, fid)
}
fn feature_outline_tri(
    tri: &PackTri,
    pack_pts: &[(f64, f64)],
    pack_feature: &[u32],
    fid: u32,
) -> Option<(usize, Vec<usize>)> {
    let (vc, vv, cell_tris) = (&tri.vc, &tri.vv, &tri.cell_tris);
    let ntri = vc.len();
    let same = |c: usize| c < pack_feature.len() && pack_feature[c] == fid;
    let start = (0..pack_pts.len()).find(|&c| same(c)
        && cell_tris[c].iter().any(|&t| vc[t].iter().any(|&p| !same(p))))?;
    let starting = *cell_tris[start].iter()
        .find(|&&t| vc[t].iter().any(|&p| !same(p)))?;
    let mut chain: Vec<usize> = Vec::new();
    let mut next = starting as i64;
    for _ in 0..=ntri {
        if next < 0 || next as usize >= ntri { return None; }
        let current = next as usize;
        if current == starting && !chain.is_empty() { return Some((start, chain)); }
        let previous = chain.last().copied().map(|v| v as i64).unwrap_or(-2);
        chain.push(current);
        let c = vc[current].map(same);
        let v = vv[current];
        if v[0] != previous && c[0] != c[1] { next = v[0]; }
        else if v[1] != previous && c[1] != c[2] { next = v[1]; }
        else if v[2] != previous && c[0] != c[2] { next = v[2]; }
        else { return None; }
        if next == current as i64 { return None; }
    }
    None
}

/// Spike metric for an outline chain: (max segment px, max excursion
/// px of a vertex circumcentre from the nearest same-feature pack
/// point). Normal coastal vertices sit within ~1.2 spacing; the
/// Azgaar-visible spikes were boundary/skinny triangles whose
/// circumcentres land 100+ px into the ocean.
fn outline_spike_metric(
    chain: &[usize], tri: &PackTri,
    pack_pts: &[(f64, f64)], pack_feature: &[u32], fid: u32,
) -> (f64, f64) {
    let feat: Vec<(f64, f64)> = pack_pts.iter().zip(pack_feature)
        .filter(|(_, &f)| f == fid).map(|(&p, _)| p).collect();
    let mut max_seg = 0.0f64;
    let mut max_exc = 0.0f64;
    if chain.iter().any(|&v| v >= tri.centers.len()) || feat.is_empty() {
        return (f64::INFINITY, f64::INFINITY); // stale/corrupt saved chain
    }
    for i in 0..chain.len() {
        let a = tri.centers[chain[i]];
        let b = tri.centers[chain[(i + 1) % chain.len()]];
        max_seg = max_seg.max(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt());
        let exc = feat.iter().map(|p| (a.0 - p.0).powi(2) + (a.1 - p.1).powi(2))
            .fold(f64::MAX, f64::min).sqrt();
        max_exc = max_exc.max(exc);
    }
    (max_seg, max_exc)
}

/// Remove spike vertices from an outline chain: iteratively drop the
/// vertex whose circumcentre excursions furthest past the threshold
/// (chord shortcuts it). Azgaar draws landmass/mask/coastline from
/// this saved chain, so cleaning here removes the ocean spikes
/// without touching cell data.
fn clean_outline(
    chain: &[usize], tri: &PackTri,
    pack_pts: &[(f64, f64)], pack_feature: &[u32], fid: u32, spacing: f64,
) -> Vec<usize> {
    let feat: Vec<(f64, f64)> = pack_pts.iter().zip(pack_feature)
        .filter(|(_, &f)| f == fid).map(|(&p, _)| p).collect();
    let exc = |v: usize| {
        let a = tri.centers[v];
        feat.iter().map(|p| (a.0 - p.0).powi(2) + (a.1 - p.1).powi(2))
            .fold(f64::MAX, f64::min).sqrt()
    };
    let limit = spacing * 2.55; // ~30px; legit border vertices <= ~24
    let mut out: Vec<usize> = chain.to_vec();
    out.dedup();
    if out.len() > 1 && out.first() == out.last() { out.pop(); }
    let excs: std::collections::HashMap<usize, f64> =
        out.iter().map(|&v| (v, exc(v))).collect();
    while out.len() > 3 {
        // Worst excursion whose removal chord stays sane. A vertex
        // >2.55 spacing from every same-feature point is an ocean
        // spike (mirroring flips Delaunay diagonals and can throw a
        // circumcentre 100+px out); its chord shortcuts the spike
        // base, so allow a long chord there.
        let cand = out.iter().enumerate()
            .filter(|(i, &v)| {
                if excs[&v] <= limit { return false; }
                let a = tri.centers[out[(i + out.len() - 1) % out.len()]];
                let b = tri.centers[out[(i + 1) % out.len()]];
                ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt() <= spacing * 5.0
            })
            .max_by(|a, b| excs[a.1].partial_cmp(&excs[b.1]).unwrap());
        let Some((worst_i, _)) = cand else { break };
        out.remove(worst_i);
    }
    out
}

/// from an imported heightmap — terrain only, no kingdoms/towns/
/// rivers yet (generator stays later; this is the editor's canvas).
/// Settings/biome/style records are templated from the bundled ARE
/// sample; every entity/data record is rebuilt blank.
impl MapData {
    pub fn from_heightmap(img: &HeightmapImage, name: &str) -> Result<MapData> {
        Self::from_heightmap_aspect(img, name, ScaffoldAspect::PreserveImage)
    }
    pub fn from_heightmap_aspect(img: &HeightmapImage, name: &str, aspect: ScaffoldAspect) -> Result<MapData> {
        Self::scaffold(img, name, aspect, None)
    }

    /// New blank ocean map (pass 33): no generator, no land —
    /// paint coastlines from scratch with the Coastline tool.
    /// `km_per_px` is the distance scale (map px -> km).
    pub fn blank_ocean(width: f64, height: f64, name: &str, km_per_px: f64) -> Result<MapData> {
        if !(240.0..=4000.0).contains(&width) || !(240.0..=4000.0).contains(&height)
            || !width.is_finite() || !height.is_finite() {
            return Err(MapError::Format(format!(
                "blank map size {width:.0}x{height:.0} out of range (240-4000 px)")));
        }
        if !km_per_px.is_finite() || !(0.01..=100.0).contains(&km_per_px) {
            return Err(MapError::Format(format!(
                "blank map scale {km_per_px} km/px out of range (0.01-100)")));
        }
        let (w, h) = (width.round() as u32, height.round() as u32);
        let mut band_counts = [0usize; 15];
        band_counts[2] = (w * h) as usize; // ocean band height 10
        let img = HeightmapImage { width: w, height: h,
            heights: vec![10.0; (w * h) as usize], band_counts,
            source_name: "blank ocean".into() };
        let mut map = Self::scaffold(&img, name, ScaffoldAspect::PreserveImage,
                                     Some((width.round(), height.round(), km_per_px)))?;
        map.distance_scale = km_per_px;
        Ok(map)
    }

    fn scaffold(img: &HeightmapImage, name: &str, aspect: ScaffoldAspect,
                blank: Option<(f64, f64, f64)>) -> Result<MapData> {
        if blank.is_none() && !(0.01..=0.95).contains(&img.land_fraction()) {
            return Err(MapError::Format(format!(
                "heightmap land fraction {:.1}% — need 1-95% land for a scaffold",
                img.land_fraction() * 100.0)));
        }
        let template = include_str!("../assets/ARE.map");
        let mut lines: Vec<String> = template.lines().map(|l| l.to_string()).collect();
        let grid_line = lines.iter().position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\""))
            .ok_or_else(|| MapError::Format("template grid record missing".into()))?;
        let (width, height) = blank.map(|(w, h, _)| (w, h))
            .unwrap_or_else(|| aspect.dimensions(img));
        let spacing = 11.76f64;
        let cells_x = (width / spacing).round() as usize;
        let cells_y = (height / spacing).round() as usize;
        // Deterministic jitter (xorshift seeded by image content).
        let mut rng: u64 = img.heights.iter().fold(0x9e3779b97f4a7c15u64, |a, h| {
            a ^ ((*h as u64).wrapping_mul(0x100000001b3)).rotate_left(7)
        }) | 1;
        let mut next = move || {
            rng ^= rng << 13; rng ^= rng >> 7; rng ^= rng << 17;
            (rng >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut points: Vec<(f64, f64)> = Vec::with_capacity(cells_x * cells_y);
        for row in 0..cells_y {
            for col in 0..cells_x {
                let x = ((col as f64 + 0.5) * spacing + (next() - 0.5) * spacing * 0.9)
                    .clamp(1.0, width - 1.0);
                let y = ((row as f64 + 0.5) * spacing + (next() - 0.5) * spacing * 0.9)
                    .clamp(1.0, height - 1.0);
                points.push(((x * 100.0).round() / 100.0, (y * 100.0).round() / 100.0));
            }
        }
        let mut boundary: Vec<(f64, f64)> = Vec::new();
        let step = spacing * 2.0;
        let mut bx = 0.0;
        while bx <= width { boundary.push((bx, -spacing)); boundary.push((bx, height + spacing)); bx += step; }
        let mut by = 0.0;
        while by <= height { boundary.push((-spacing, by)); boundary.push((width + spacing, by)); by += step; }
        let heights: Vec<f64> = points.iter()
            .map(|&(x, y)| img.sample(x / width, y / height)).collect();
        let (neigh, border, _) = voronoi_neighbors(&points, &boundary);
        // Coast type: land coast = 1, inland = 0, water = -distance
        // to land (BFS over grid neighbours), matching ARE's records.
        let n = points.len();
        let mut types = vec![0i64; n];
        let mut dist = vec![usize::MAX; n];
        let mut queue: std::collections::VecDeque<usize> = Default::default();
        for i in 0..n {
            if heights[i] >= SEA_LEVEL {
                dist[i] = 0;
                if neigh[i].iter().any(|&j| heights[j] < SEA_LEVEL) { types[i] = 1; }
                queue.push_back(i);
            }
        }
        while let Some(u) = queue.pop_front() {
            for &v in &neigh[u] {
                if dist[v] == usize::MAX {
                    dist[v] = dist[u] + 1;
                    if heights[v] < SEA_LEVEL { types[v] = if dist[v] <= 9 { -(dist[v] as i64) } else { 0 }; }
                    queue.push_back(v);
                }
            }
        }
        if blank.is_some() {
            // Open ocean: shallow types keep a pack (a deep-only
            // grid reconstructs to zero pack cells in Azgaar too).
            for t in types.iter_mut() { *t = -2; }
        }
        // Features: connected land / water components.
        let mut feature_of = vec![0u32; n];
        let mut features: Vec<Value> = vec![Value::from(0)];
        for i in 0..n {
            if feature_of[i] != 0 { continue; }
            let land = heights[i] >= SEA_LEVEL;
            let id = features.len() as u32;
            let mut stack = vec![i];
            feature_of[i] = id;
            let mut cells = 0usize;
            let mut touches_border = false;
            while let Some(u) = stack.pop() {
                cells += 1;
                if border[u] { touches_border = true; }
                for &v in &neigh[u] {
                    if feature_of[v] == 0 && (heights[v] >= SEA_LEVEL) == land {
                        feature_of[v] = id;
                        stack.push(v);
                    }
                }
            }
            let (ftype, subtype) = if land { ("island", "continent") }
                else if touches_border { ("ocean", "ocean") } else { ("lake", "freshwater") };
            features.push(serde_json::json!({
                "i": id, "type": ftype, "land": land, "border": touches_border,
                "cells": cells, "firstCell": 0, "vertices": [], "area": 0,
                "shoreline": [], "height": 0,
                "tags": [], "subtype": subtype,
                "name": format!("{} {}", if land { "Landmass" } else if ftype == "lake" { "Lake" } else { "Ocean" }, id)
            }));
        }
        // Pack reconstruction (same rules as parse) to size pack arrays
        // and fill feature pack-cell counts / firstCell.
        let split2 = spacing * spacing;
        let mut pack_grid: Vec<usize> = Vec::new();
        let mut pack_pts: Vec<(f64, f64)> = Vec::new();
        for i in 0..n {
            let (h, t) = (heights[i], types[i] as f64);
            if h < SEA_LEVEL && t != -1.0 && t != -2.0 { continue; }
            if t == -2.0 {
                let is_lake = features.get(feature_of[i] as usize)
                    .and_then(|f| f["type"].as_str()) == Some("lake");
                if i % 4 == 0 || is_lake { continue; }
            }
            pack_grid.push(i);
            pack_pts.push(points[i]);
            if (t == 1.0 || t == -1.0) && !border[i] {
                for &e in &neigh[i] {
                    if i > e || types[e] as f64 != t { continue; }
                    let (x, y) = points[i];
                    let (ex, ey) = points[e];
                    if (y - ey).powi(2) + (x - ex).powi(2) < split2 { continue; }
                    pack_grid.push(i);
                    pack_pts.push((((x + ex) / 2.0 * 10.0).round() / 10.0,
                                    ((y + ey) / 2.0 * 10.0).round() / 10.0));
                }
            }
        }
        let pack_n = pack_grid.len();
        for (pi, &gi) in pack_grid.iter().enumerate() {
            let fid = feature_of[gi] as usize;
            if let Some(f) = features.get_mut(fid) {
                if f["firstCell"].as_u64() == Some(0) && pi > 0 {
                    // keep 0 only for the feature owning pack cell 0
                }
                let cur = f["packCells"].as_u64().unwrap_or(0);
                if cur == 0 { f["firstCell"] = Value::from(pi); }
                f["packCells"] = Value::from(cur + 1);
            }
        }
        for f in features.iter_mut().skip(1) {
            if let Some(o) = f.as_object_mut() {
                let pc = o.remove("packCells").and_then(|v| v.as_u64()).unwrap_or(0);
                o.insert("cells".into(), Value::from(pc));
                o.insert("area".into(), Value::from((pc as f64 * spacing * spacing) as u64));
            }
        }
        // Pack feature outlines: Azgaar load runs markupPack() then
        // OVERWRITES pack.features with the saved record, and the
        // landmass rect, land mask (heightmap), lakes and coastline
        // all draw from feature.vertices (pack Voronoi vertex =
        // Delaunay triangle indices). Empty vertices = no land at
        // all in Azgaar, just ocean blue. Replicate Azgaar's
        // markupPack/connectVertices exactly.
        let mut pack_features = features.clone();
        {
            let pack_feature: Vec<u32> = pack_grid.iter().map(|&gi| feature_of[gi]).collect();
            let tri = pack_triangulation(&pack_pts, &boundary);
            for f in pack_features.iter_mut().skip(1) {
                let (fid, ftype) = (f["i"].as_u64().unwrap_or(0) as u32,
                                    f["type"].as_str().unwrap_or("").to_string());
                if ftype == "ocean" { continue; }
                f["group"] = Value::String(
                    if ftype == "lake" { "freshwater".into() } else { "sea_island".into() });
                let (start, raw_chain) = feature_outline_tri(&tri, &pack_pts, &pack_feature, fid)
                    .ok_or_else(|| MapError::Format(format!(
                        "scaffold feature {fid} outline failed")))?;
                let mut chain = clean_outline(&raw_chain, &tri, &pack_pts, &pack_feature, fid, spacing);
                if chain.len() < 3 {
                    return Err(MapError::Format(format!(
                        "scaffold feature {fid} outline too short")));
                }
                if ftype == "lake" { chain.reverse(); }
                f["firstCell"] = Value::from(start);
                f["vertices"] = serde_json::json!(chain);
            }
        }
        let csv = |vals: &[String]| vals.join(",");
        let zeros = |len: usize| vec!["0".to_string(); len].join(",");
        let seed = format!("{}", rng_seed(img));
        let world_name = if name.trim().is_empty() { "New World" } else { name.trim() };
        lines[0] = format!("1.162.0|File can be loaded in azgaar.github.io/Fantasy-Map-Generator|2026-12-23|{seed}|{}|{}|{seed}", width as i64, height as i64);
        let mut settings: Value = serde_json::from_str(&lines[1])?;
        settings["seed"] = Value::String(seed.clone());
        settings["graph"]["width"] = Value::from(width as i64);
        settings["graph"]["height"] = Value::from(height as i64);
        settings["graph"]["points"] = Value::from(n);
        settings["geography"]["coordinates"]["latT"] = Value::from(height / 100.0);
        settings["geography"]["coordinates"]["lonT"] = Value::from(width / 100.0);
        if let Some((_, _, km)) = blank {
            settings["units"]["distance"]["scale"] = Value::from(km);
            settings["units"]["distance"]["unit"] = Value::String("km".into());
        }
        settings["lore"]["name"] = Value::String(world_name.to_string());
        settings["lore"]["description"] = Value::String(
            if blank.is_some() { "Blank ocean started in FantasyGenerator — coastlines painted by hand.".into() }
            else { "Blank world scaffolded in FantasyGenerator from a heightmap.".into() });
        lines[1] = settings.to_string();
        let at = |lines: &mut Vec<String>, off: usize, val: String| {
            if grid_line + off < lines.len() { lines[grid_line + off] = val; }
        };
        // Parser (and Azgaar) find the grid record by its {"spacing" prefix.
        at(&mut lines, 0, format!(
            "{{\"spacing\":{spacing},\"cellsX\":{cells_x},\"cellsY\":{cells_y},\"boundary\":{},\"points\":{},\"features\":{}}}",
            serde_json::to_string(&boundary).unwrap(),
            serde_json::to_string(&points).unwrap(),
            serde_json::to_string(&features).unwrap()));
        at(&mut lines, 1, csv(&heights.iter().map(|h| format!("{}", *h as i64)).collect::<Vec<_>>()));
        at(&mut lines, 2, vec!["4".to_string(); n].join(",")); // precipitation default
        at(&mut lines, 3, csv(&feature_of.iter().map(|f| f.to_string()).collect::<Vec<_>>()));
        at(&mut lines, 4, csv(&types.iter().map(|t| t.to_string()).collect::<Vec<_>>()));
        at(&mut lines, 5, csv(&points.iter().map(|&(_, y)| {
            format!("{}", (18.0 - y / height * 10.0).round() as i64)
        }).collect::<Vec<_>>())); // temperature by latitude
        // Pack features record (+6): with outline vertices + group;
        // grid features inside the grid record keep empty vertices,
        // exactly like ARE.
        at(&mut lines, 6, serde_json::to_string(&pack_features).unwrap());
        // Blank entities: Wildlands culture, Neutrals state, no burgs.
        let first_of = |off: usize| -> String {
            serde_json::from_str::<Value>(&lines[grid_line + off])
                .ok().and_then(|v| v.as_array().and_then(|a| a.first().cloned()))
                .map(|v| format!("[{v}]")).unwrap_or_else(|| "[0]".into())
        };
        let wildlands = first_of(7);
        let neutrals = first_of(8);
        let no_religion = first_of(23);
        at(&mut lines, 7, wildlands);
        at(&mut lines, 8, neutrals);
        at(&mut lines, 9, "[0]".into());
        // Pack arrays: biome land=default(6)/sea=0, everything else 0.
        let biome: Vec<String> = pack_grid.iter()
            .map(|&gi| if heights[gi] >= SEA_LEVEL { "6".into() } else { "0".into() }).collect();
        at(&mut lines, 10, csv(&biome));
        for off in [11usize, 12, 13, 14, 15, 16, 18, 19, 20, 21, 34] {
            at(&mut lines, off, zeros(pack_n));
        }
        at(&mut lines, 38, vec!["1".to_string(); pack_n].join(","));
        at(&mut lines, 23, no_religion);
        at(&mut lines, 24, "[0]".into()); // provinces
        at(&mut lines, 26, "[]".into());  // rivers
        at(&mut lines, 29, "[]".into());  // markers
        at(&mut lines, 30, "{}".into());  // route links
        at(&mut lines, 31, "[]".into());  // routes
        at(&mut lines, 32, "[]".into());  // zones
        at(&mut lines, 33, "[]".into());
        at(&mut lines, 36, "[]".into());  // markets
        at(&mut lines, 37, "[]".into());  // deals
        at(&mut lines, 40, "[]".into());  // rulers
        at(&mut lines, 43, "[]".into());  // relief icons
        at(&mut lines, 46, "[]".into());  // journeys
        at(&mut lines, 48, zeros(pack_n));
        at(&mut lines, 49, zeros(pack_n));
        at(&mut lines, 50, "[]".into());  // wars/events
        if pack_n == 0 {
            return Err(MapError::Format("heightmap land missed the grid — no pack cells".into()));
        }
        // Scaffold style: the ARE template is the pale Ancient preset
        // (parchment ocean #e1d0bc, landmass #e3dfce, heightmap at
        // 0.7 opacity blurred with skip 2) — with no states wash a
        // blank world renders near-white in Azgaar, coastlines
        // invisible. Rewrite the style record (grid+42) and layer
        // record (grid+44) for clear terrain: blue ocean, green
        // landmass base, full-opacity unblurred heightmap, dark
        // coastline stroke, ocean/landmass/coastline layers active.
        let mut style_ok = false;
        if grid_line + 44 < lines.len() {
        if let Ok(mut style) = serde_json::from_str::<Value>(&lines[grid_line + 42]) {
            if style.get("heightmap").is_some() && style.get("ocean").is_some() {
            style["ocean"]["groups"]["base"]["attrs"]["fill"] = "#7fb0d8".into();
            style["ocean"]["groups"]["pattern"]["attrs"]["opacity"] = 0.into();
            style["ocean"]["options"]["bands"]["color"] = "#7fb0d8".into();
            style["ocean"]["options"]["bands"]["shore"] = "#5d8fb8".into();
            style["landmass"]["attrs"]["fill"] = "#aac378".into();
            style["landmass"]["attrs"]["opacity"] = 1.into();
            style["landmass"]["attrs"]["mask"] = "url(#land)".into();
            style["texture"]["attrs"]["opacity"] = 0.into();
            style["heightmap"]["groups"]["landHeights"]["attrs"]["opacity"] = 1.into();
            style["heightmap"]["groups"]["landHeights"]["attrs"]["filter"] = Value::Null;
            style["heightmap"]["groups"]["landHeights"]["attrs"]["mask"] = "url(#land)".into();
            style["heightmap"]["groups"]["landHeights"]["options"]["skip"] = 0.into();
            // Custom scheme = comma hex stops high->low altitude
            // (Azgaar HeightmapColorSchemes.add); Islamabad palette.
            // Inherited "olive" reads pale/washed at scaffold heights.
            style["heightmap"]["groups"]["landHeights"]["options"]["scheme"] =
                "#a0321e,#a0321e,#aa4b00,#c3733c,#c89b69,#e6cd9b,#aac378,#aac378".into();
            style["heightmap"]["groups"]["oceanHeights"]["attrs"]["opacity"] = 1.into();
            style["heightmap"]["groups"]["oceanHeights"]["attrs"]["filter"] = Value::Null;
            style["heightmap"]["groups"]["oceanHeights"]["options"]["scheme"] =
                "#f5fafa,#f5fafa,#dcf0ff,#b9e1ff,#7fb0d8,#5d8fb8".into();
            style["heightmap"]["groups"]["oceanHeights"]["options"]["render"] = true.into();
            style["heightmap"]["groups"]["oceanHeights"]["options"]["skip"] = 0.into();
            style["coastline"]["groups"]["sea_island"]["attrs"]["stroke"] = "#1f3846".into();
            style["coastline"]["groups"]["sea_island"]["attrs"]["stroke-width"] = 1.0.into();
            style["coastline"]["groups"]["lake_island"]["attrs"]["stroke"] = "#3d5a74".into();
            style["coastline"]["groups"]["lake_island"]["attrs"]["stroke-width"] = 0.8.into();
            lines[grid_line + 42] = style.to_string();
            style_ok = true;
            }
        }
        if let Ok(mut layers) = serde_json::from_str::<Value>(&lines[grid_line + 44]) {
            layers["active"] = serde_json::json!(["ocean", "landmass", "heightmap",
                "lakes", "coastline", "rivers", "routes",
                "burgIcons", "labels", "scaleBar"]);
            lines[grid_line + 44] = layers.to_string();
            if style_ok {
                settings["style"]["preset"] = "default".into();
                lines[1] = settings.to_string();
            }
        }
        }
        // Stored SVG group attrs mirror the style record; patch the
        // pale fills so even a non-redrawing load shows terrain.
        for line in lines.iter_mut() {
            if line.contains("id=\"landmass\"") {
                *line = line.replace("fill=\"#e3dfce\"", "fill=\"#aac378\"");
            }
            if line.contains("fill=\"#e1d0bc\"") {
                *line = line.replace("fill=\"#e1d0bc\"", "fill=\"#7fb0d8\"");
            }
            if line.contains("fill=\"#b4b4af\"") {
                *line = line.replace("fill=\"#b4b4af\"", "fill=\"#7fb0d8\"");
            }
            if line.contains("id=\"landHeights\"") {
                *line = line.replace("opacity=\"0.7\"", "opacity=\"1\"")
                    .replace(" filter=\"url(#blur1)\"", "");
            }
            if line.contains("id=\"oceanHeights\"") {
                *line = line.replace(" filter=\"url(#filter-sepia)\"", "");
            }
        }
        // Templated SVG records still declare ARE's 960x1440 canvas;
        // rewrite them to the scaffold shape so Azgaar does not clip.
        for line in lines.iter_mut() {
            if line.contains("width=\"960\" height=\"1440\"") {
                *line = line.replace("width=\"960\" height=\"1440\"",
                    &format!("width=\"{}\" height=\"{}\"", width as i64, height as i64));
            }
        }
        let mut world = MapData::parse(&lines.join("\r\n"))?;
        // Scaffold stored relief is empty: regenerate from the
        // derived scatter on save so Azgaar shows relief too.
        world.relief_regenerate = true;
        if blank.is_none() && world.land_cells() < 10 {
            return Err(MapError::Format("heightmap produced under 10 land cells".into()));
        }
        Ok(world)
    }
}

fn rng_seed(img: &HeightmapImage) -> u64 {
    img.heights.iter().fold(1469598103934665603u64, |a, h| {
        (a ^ (*h as u64)).wrapping_mul(1099511628211)
    }) % 1_000_000_000
}


/// One previewed bulk rename (name generator).
#[derive(Clone, Debug, PartialEq)]
pub struct NameProposal {
    pub kind: String,
    pub id: u32,
    pub old: String,
    pub new: String,
    pub flavour: String,
}

/// Invented syllable sets per culture flavour — flavour, not a
/// claim about any real language. (onsets, vowels, codas,
/// kingdom endings, town endings, river endings, culture endings)
fn flavour_set(flavour: &str) -> (&'static [&'static str], &'static [&'static str],
    &'static [&'static str], &'static [&'static str], &'static [&'static str],
    &'static [&'static str], &'static [&'static str]) {
    match flavour {
        "Fjord" => (&["sk", "br", "gr", "h", "k", "n", "r", "s", "t", "v", "th", "dr"],
            &["a", "e", "i", "o", "u", "ei", "au"],
            &["rn", "rd", "nd", "g", "k", "m", "n", "r", "s", "v", "lf"],
            &["fjord", "gard", "land", "mark", "rike"],
            &["vik", "havn", "strand", "nes", "oy", "by"],
            &["elv", "bekk", "foss", "aa"],
            &["folk", "menn", "ar"]),
        "Highland" => (&["br", "c", "d", "gl", "k", "m", "r", "t", "th", "dr", "f"],
            &["a", "e", "i", "o", "u", "ae"],
            &["g", "n", "r", "rn", "ch", "m", "th", "ll"],
            &["gar", "more", "fell", "land", "shire"],
            &["dun", "cairn", "ford", "glen", "brae"],
            &["burn", "water", "beck"],
            &["folk", "clans", "ach"]),
        "Riverine" => (&["v", "m", "t", "z", "br", "d", "k", "l", "n", "r", "s", "vel", "mir"],
            &["a", "e", "i", "o", "u"],
            &["n", "r", "v", "m", "s", "k", "t"],
            &["ovia", "ava", "ograd", "ia", "land"],
            &["grad", "port", "brod", "most", "polje"],
            &["ava", "ica", "ek", "a"],
            &["ovians", "ans", "ici"]),
        "Southern" => (&["v", "m", "s", "t", "l", "r", "c", "d", "f", "p", "val", "sol"],
            &["a", "e", "i", "o", "u"],
            &["n", "r", "l", "m", "s", "nt", "rd"],
            &["oria", "terra", "ia", "ana", "doria"],
            &["dora", "terra", "porto", "alta", "rocca", "villa"],
            &["aro", "ino", "ella", "o"],
            &["orians", "ani", "esi"]),
        "Desert" => (&["q", "s", "z", "kh", "sh", "m", "n", "r", "t", "as", "sol"],
            &["a", "i", "u", "aa", "ai"],
            &["r", "m", "n", "s", "th", "q", "l"],
            &["qasr", "mir", "stan", "ara", "shar"],
            &["qasr", "sahra", "mir", "abad", "nur"],
            &["wadi", "ain", "sail"],
            &["ali", "ari", "im"]),
        "Coastal" => (&["h", "m", "s", "t", "v", "br", "k", "l", "n", "hav"],
            &["a", "e", "i", "o", "u"],
            &["n", "r", "m", "s", "nd", "v"],
            &["strand", "haven", "land", "mere"],
            &["haven", "strand", "port", "mouth", "wick"],
            &["mouth", "water", "fleet"],
            &["folk", "ers", "ans"]),
        "Steppe" => (&["k", "t", "s", "m", "n", "kh", "b", "d", "or", "ak"],
            &["a", "e", "i", "o", "u"],
            &["n", "r", "m", "k", "t", "gh"],
            &["khanate", "stan", "orda", "land"],
            &["orda", "khan", "su", "tau"],
            &["su", "gol", "mur"],
            &["lar", "tai", "i"]),
        "Forest" => (&["f", "h", "w", "br", "d", "g", "l", "m", "r", "th"],
            &["a", "e", "i", "o", "u", "y"],
            &["n", "r", "m", "nd", "th", "w"],
            &["wood", "mere", "land", "holt"],
            &["holt", "wood", "ley", "thorpe", "den"],
            &["brook", "beck", "water"],
            &["folk", "ings", "ers"]),
        "Northern" => (&["al", "br", "d", "h", "k", "m", "n", "r", "t", "th", "w"],
            &["a", "e", "i", "o", "u"],
            &["n", "r", "m", "nd", "rd", "st", "ld"],
            &["mere", "land", "mark", "wick", "shire"],
            &["ford", "wick", "mere", "ton", "ham", "bury"],
            &["water", "bourne", "beck"],
            &["folk", "ings", "ers"]),
        _ => (&["al", "br", "d", "h", "k", "l", "m", "n", "r", "t", "v", "w"],
            &["a", "e", "i", "o", "u"],
            &["n", "r", "m", "nd", "st", "ld", "th"],
            &["mere", "land", "ia", "mark", "dore"],
            &["ford", "ton", "ham", "wick", "ley", "bury"],
            &["water", "brook", "bourne"],
            &["folk", "ans", "ers"]),
    }
}

/// Curated stems per flavour: hand-picked roots that sound like
/// places, so joins with endings read well (Alden+ford, Skar+vik)
/// instead of random syllable soup (Memland, Velaland).
fn flavour_stems(flavour: &str) -> &'static [&'static str] {
    match flavour {
        "Fjord" => &["skar", "brann", "grim", "hav", "kald", "nord", "ragn", "stein",
            "tor", "vald", "brand", "frost", "gunn", "hald", "is", "jor",
            "kell", "lind", "mar", "oss", "rann", "sig", "tarn", "ulf"],
        "Highland" => &["brae", "cairn", "dun", "glen", "kerr", "loch", "mor", "rath",
            "tarn", "brack", "corrie", "drum", "fell", "gar", "inver", "kel",
            "laggan", "mun", "ness", "ord", "ross", "strath", "tor", "usk"],
        "Riverine" => &["vel", "mir", "tarn", "zelen", "brod", "duna", "kamen", "lipa",
            "morava", "nov", "ostrov", "rad", "slav", "treb", "ust", "voda",
            "yar", "zora", "bel", "chern", "drag", "gora", "hrast", "ilmen"],
        "Southern" => &["val", "sol", "mar", "terra", "alta", "bella", "campo", "dora",
            "fior", "lago", "monte", "oliva", "pietra", "riva", "serra", "torre",
            "villa", "aurelia", "calda", "fontana", "lucca", "mira", "ondina", "palma"],
        "Desert" => &["qasr", "sahr", "amir", "badia", "dinar", "farah", "habib", "jabal",
            "karim", "layla", "masr", "nur", "omar", "ramla", "safra", "tamar",
            "wahat", "yasin", "zahra", "anbar", "bir", "dahab", "fajr", "ghadir"],
        "Coastal" => &["hav", "mar", "strand", "vik", "holm", "nes", "sand", "tide",
            "brine", "cape", "dune", "ebb", "firth", "gull", "harbour", "isle",
            "keel", "lagoon", "mist", "north", "oyster", "port", "reef", "salt"],
        "Steppe" => &["ak", "batu", "chagan", "erden", "gobi", "khan", "mongke", "naran",
            "ordos", "saran", "temur", "ulaan", "yurt", "altan", "bor", "chuluun",
            "davaa", "gerel", "khulan", "mergen", "nomgon", "oyun", "sukh", "tenger"],
        "Forest" => &["ash", "birch", "briar", "elder", "fern", "grove", "hazel", "holly",
            "linden", "moss", "oak", "rowan", "thorn", "willow", "alder", "beech",
            "cedar", "elm", "fennel", "hart", "ivy", "juniper", "kestrel", "laurel"],
        "Northern" => &["alden", "bren", "calden", "dunmore", "east", "fenn", "garrick", "hart",
            "ingle", "kings", "lang", "mill", "north", "oak", "penn", "ravens",
            "stan", "thorn", "ull", "west", "yar", "ashford", "belmont", "corbridge"],
        _ => &["alden", "bel", "calden", "dun", "elm", "fenn", "gar", "hart",
            "ingle", "kel", "lang", "mill", "nor", "oak", "penn", "ravens",
            "stan", "thorn", "ull", "west", "yar", "ash", "belmont", "cor"],
    }
}

fn generate_name(seed: u64, kind: &str, id: u32, attempt: u64, flavour: &str) -> String {
    let mut state = seed ^ ((id as u64) << 32) ^ attempt.wrapping_mul(0x9E37_79B9)
        ^ (kind.len() as u64 * 0x2545_F491);
    let mut next = move || {
        state ^= state << 13; state ^= state >> 7; state ^= state << 17;
        state
    };
    let pick = |next: &mut dyn FnMut() -> u64, set: &'static [&'static str]| {
        set[(next() % set.len() as u64) as usize]
    };
    let (_, _, _, k_end, t_end, r_end, c_end) = flavour_set(flavour);
    let ending = match kind {
        "kingdom" => pick(&mut next, k_end),
        "town" => pick(&mut next, t_end),
        "river" => pick(&mut next, r_end),
        "culture" => pick(&mut next, c_end),
        _ => "",
    };
    let stem = pick(&mut next, flavour_stems(flavour));
    // Join rules: drop a stem-final vowel before a vowel ending
    // (terra+ana -> terrana, not terraana), avoid doubling the
    // ending when the stem already carries it (qasr+qasr), and
    // sometimes let a long stem stand alone as a kingdom name.
    let vowel = |c: char| "aeiou".contains(c);
    let mut name = if ending.is_empty()
        || stem.ends_with(ending)
        || (kind == "kingdom" && stem.len() >= 6 && next() % 3 == 0) {
        stem.to_string()
    } else if stem.chars().last().map(vowel).unwrap_or(false)
        && ending.chars().next().map(vowel).unwrap_or(false) {
        format!("{}{}", &stem[..stem.len() - 1], ending)
    } else if stem.chars().last() == ending.chars().next() {
        // Shared boundary letter reads as one (tarn+nes -> tarnes
        // would stutter; keep both only for ss/ll style doubles).
        format!("{stem}{ending}")
    } else {
        format!("{stem}{ending}")
    };
    // Collapse triple letters from joins.
    let mut cleaned = String::new();
    for ch in name.chars() {
        if cleaned.chars().rev().take(2).filter(|&c| c == ch).count() < 2 {
            cleaned.push(ch);
        }
    }
    name = cleaned;
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => "Nameless".to_string(),
    }
}

#[derive(Clone)]
pub struct Snapshot {
    name: String,
    cells_state: Vec<u32>,
    cells_height: Vec<f64>,
    grid_heights: Vec<f64>,
    states: Vec<State>,
    burgs: Vec<Burg>,
    cultures: Vec<Culture>,
    rivers: Vec<River>,
    routes: Vec<Route>,
    cells_culture: Vec<u32>,
    cells_province: Vec<u32>,
    cells_biome: Vec<u32>,
    cells_flux: Vec<f64>,
    cells_river: Vec<u32>,
    cells_conf: Vec<f64>,
    provinces: Vec<Province>,
    distance_scale: f64,
    distance_unit: String,
    label_style: crate::render::LabelStyle,
    label_style_dirty: bool,
    relief: (f64, f64, bool),
    kingdom_label_mode: String,
    palette: (usize, bool),
    world: WorldSettings,
    world_dirty: bool,
    climate_applied_precip: f64,
    grid_temp: Vec<f64>,
    grid_prec: Vec<f64>,
    decor: Vec<crate::icons::PlacedIcon>,
    /// Full-map snapshot (transform undo: geometry/lines change).
    full: Option<Box<MapData>>,
}

fn json_array(line: &str) -> Result<Vec<Value>> {
    let v: Value = serde_json::from_str(line)?;
    Ok(v.as_array().cloned().unwrap_or_default())
}

/// Label style from the Azgaar style record: font-size % relative
/// to each group's baseline, fill colour, text-shadow halo.
/// Missing/unparseable record -> editor defaults (never bricks load).
/// Style record relief.options -> FG multipliers
/// (Azgaar density 0.4 / size 0.7 are the FG 1.0 defaults).
/// (display index, saved index). Unknown/custom schemes display
/// as Islamabad (0) but saved = usize::MAX, so explicitly picking
/// Islamabad writes its scheme instead of silently keeping e.g.
/// Azgaar's "olive".
fn parse_palette(style_line: Option<&str>) -> (usize, usize) {
    let Some(line) = style_line else { return (0, usize::MAX) };
    let Ok(style) = serde_json::from_str::<Value>(line) else { return (0, usize::MAX) };
    let scheme = style["heightmap"]["groups"]["landHeights"]["options"]["scheme"]
        .as_str().unwrap_or("").to_lowercase();
    if scheme.is_empty() { return (0, usize::MAX); }
    // Tolerate duplicated consecutive stops (scaffold scheme).
    let mut dedup: Vec<&str> = Vec::new();
    for stop in scheme.split(',') {
        if dedup.last() != Some(&stop) { dedup.push(stop); }
    }
    let dedup = dedup.join(",");
    match crate::render::PALETTES.iter().position(|pal| {
        let want = crate::render::palette_scheme_land(pal);
        want == scheme || want == dedup
    }) {
        Some(i) => (i, i),
        None => (0, usize::MAX),
    }
}

fn parse_relief_options(style_line: Option<&str>) -> (f64, f64) {
    let Some(line) = style_line else { return (1.0, 1.0) };
    let Ok(style) = serde_json::from_str::<Value>(line) else { return (1.0, 1.0) };
    let opt = &style["relief"]["options"];
    let density = opt["density"].as_f64().filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| (v / 0.4).clamp(0.05, 6.0)).unwrap_or(1.0);
    let size = opt["size"].as_f64().filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| (v / 0.7).clamp(0.3, 2.5)).unwrap_or(1.0);
    (density, size)
}

fn parse_label_style(line: Option<&str>) -> crate::render::LabelStyle {
    let mut out = crate::render::LabelStyle::default();
    let Some(style) = line.and_then(|l| serde_json::from_str::<Value>(l).ok()) else {
        return out;
    };
    let read = |group: &str, base: f64, slot: &mut crate::render::LabelGroupStyle| {
        let attrs = &style["labels"]["groups"][group]["attrs"];
        if !attrs.is_object() { return; }
        if let Some(fs) = attrs["font-size"].as_str() {
            if let Ok(pct) = fs.trim_end_matches('%').trim().parse::<f64>() {
                if pct > 0.0 { slot.scale = (pct / base).clamp(0.4, 2.5); }
            }
        } else if let Some(pct) = attrs["font-size"].as_f64() {
            if pct > 0.0 { slot.scale = (pct / base).clamp(0.4, 2.5); }
        }
        if let Some(fill) = attrs["fill"].as_str() {
            if fill.starts_with('#') && fill.len() == 7 {
                slot.color = parse_hex_color(fill);
            }
        }
        if let Some(css) = attrs["style"].as_str() {
            slot.halo = css.contains("text-shadow");
            if let Some(rest) = css.split("text-shadow:").nth(1) {
                let tok = rest.trim().split_whitespace().next().unwrap_or("");
                if tok.starts_with('#') && tok.len() == 7 {
                    slot.halo_color = parse_hex_color(tok);
                } else if tok == "white" {
                    slot.halo_color = [255, 255, 255];
                } else if tok == "black" {
                    slot.halo_color = [0, 0, 0];
                }
            }
        }
    };
    read("state", 13.0, &mut out.kingdom);
    read("capital", 9.0, &mut out.capital);
    read("town", 5.0, &mut out.town);
    read("river", 1.6, &mut out.river);
    read("route", 1.6, &mut out.route);
    out
}

fn parse_label_subgroup_pct(line: Option<&str>) -> Vec<(String, f64)> {
    let Some(line) = line else { return Vec::new() };
    let Ok(style) = serde_json::from_str::<serde_json::Value>(line) else { return Vec::new() };
    ["city", "village", "hamlet", "fort", "monastery", "caravanserai", "trading_post"]
        .iter()
        .filter_map(|g| {
            let fs = style.pointer(&format!("/labels/groups/{g}/attrs/font-size"))?;
            let pct = fs.as_str()
                .and_then(|t| t.trim().trim_end_matches('%').trim().parse::<f64>().ok())
                .or_else(|| fs.as_f64())?;
            (pct > 0.0).then_some((g.to_string(), pct))
        })
        .collect()
}

/// Azgaar state economy defaults (shape copied from ARE records;
/// values are modest defaults in ARE's observed range — Azgaar recomputes on its own edits,
/// but States Overview crashes if the object is absent).
fn default_state_economy() -> Value {
    serde_json::json!({
        "salesTax": 0.05, "pollTax": 0.05, "marketFee": 10,
        "adjustments": [],
        "budget": {"court": 10, "administration": 25, "infrastructure": 10,
                   "military": 40, "corruption": 25},
        "collected": 0,
        "spent": {"court": 0, "administration": 0, "infrastructure": 0, "military": 0},
        "pocketed": 0, "treasury": 0,
        "tariffs": [{"states": "all", "goods": "all", "rate": 0.05}]
    })
}

fn parse_states(line: &str) -> Result<Vec<State>> {
    Ok(json_array(line)?
        .iter()
        .filter(|s| !s.is_null())
        .map(|s| State {
            id: s["i"].as_u64().unwrap_or(0) as u32,
            name: s["name"].as_str().unwrap_or("").to_string(),
            full_name: s["fullName"].as_str().unwrap_or("").to_string(),
            form_name: s["formName"].as_str().unwrap_or("").to_string(),
            color: parse_hex_color(s["color"].as_str().unwrap_or("#a0a0a0")),
            capital_burg: s["capital"].as_u64().unwrap_or(0) as u32,
            form: s["form"].as_str().unwrap_or("").to_string(),
            kind: s["type"].as_str().unwrap_or("Generic").to_string(),
            expansionism: s["expansionism"].as_f64().unwrap_or(1.0),
            removed: s["removed"].as_bool().unwrap_or(false),
            note: s["note"].as_str().unwrap_or("").to_string(),
        })
        .collect())
}

fn parse_burgs(line: &str) -> Result<Vec<Burg>> {
    Ok(json_array(line)?
        .iter()
        .filter(|b| !b.is_null() && b.is_object())
        .map(|b| Burg {
            id: b["i"].as_u64().unwrap_or(0) as u32,
            name: b["name"].as_str().unwrap_or("").to_string(),
            cell: b["cell"].as_u64().unwrap_or(0) as usize,
            x: b["x"].as_f64().unwrap_or(0.0),
            y: b["y"].as_f64().unwrap_or(0.0),
            state: b["state"].as_u64().unwrap_or(0) as u32,
            culture: b["culture"].as_u64().unwrap_or(0) as u32,
            capital: b["capital"].as_u64().unwrap_or(0) == 1,
            population: b["population"].as_f64().unwrap_or(0.0),
            // Group mirrors capital status (save writes it that
            // way; ARE itself stores capitals as group "town").
            group: if b["capital"].as_u64().unwrap_or(0) == 1 { "capital".into() }
                else { match b["group"].as_str().unwrap_or("town") {
                    "capital" | "" => "town".into(), g => g.to_string() } },
            removed: b["removed"].as_bool().unwrap_or(false),
            note: b["note"].as_str().unwrap_or("").to_string(),
        })
        .collect())
}

fn parse_cultures(line: &str) -> Result<Vec<Culture>> {
    Ok(json_array(line)?
        .iter()
        .filter(|c| !c.is_null() && c.is_object())
        .map(|c| Culture {
            id: c["i"].as_u64().unwrap_or(0) as u32,
            name: c["name"].as_str().unwrap_or("").to_string(),
            color: parse_hex_color(c["color"].as_str().unwrap_or("#c0c0c0")),
            kind: c["type"].as_str().unwrap_or("Generic").to_string(),
            expansionism: c["expansionism"].as_f64().unwrap_or(1.0),
            code: c["code"].as_str().unwrap_or("").to_string(),
            center: c["center"].as_u64().map(|v| v as usize),
            base: c["base"].as_str().unwrap_or("english").to_string(),
            origins: c["origins"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as u32)).collect()).unwrap_or_default(),
            removed: c["removed"].as_bool().unwrap_or(false),
        })
        .collect())
}

fn parse_provinces(line: &str) -> Result<Vec<Province>> {
    Ok(json_array(line)?
        .iter()
        .filter(|c| !c.is_null() && c.is_object())
        .map(|c| Province {
            id: c["i"].as_u64().unwrap_or(0) as u32,
            name: c["name"].as_str().unwrap_or("").to_string(),
            color: parse_hex_color(c["color"].as_str().unwrap_or("#c0c0c0")),
            state: c["state"].as_u64().unwrap_or(0) as u32,
            removed: c["removed"].as_bool().unwrap_or(false),
        })
        .collect())
}

fn parse_biomes(line: &str) -> Vec<Biome> {
    json_array(line).unwrap_or_default().iter().filter(|c| c.is_object()).map(|c| Biome {
        id: c["i"].as_u64().unwrap_or(0) as u32,
        name: c["name"].as_str().unwrap_or("").to_string(),
        color: parse_hex_color(c["color"].as_str().unwrap_or("#c0c0c0")),
        icons: c["icons"].as_object().map(|o| {
            let mut v: Vec<(String, f64)> = o.iter()
                .map(|(k, v)| (k.clone(), v["weight"].as_f64().unwrap_or(1.0))).collect();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            v
        }).unwrap_or_default(),
        icons_density: c["iconsDensity"].as_f64().unwrap_or(0.0),
    }).collect()
}

fn parse_rivers(line: &str) -> Result<Vec<River>> {
    Ok(json_array(line)?
        .iter()
        .filter(|r| !r.is_null())
        .map(|r| River {
            id: r["i"].as_u64().unwrap_or(0) as u32,
            name: r["name"].as_str().unwrap_or("").to_string(),
            cells: r["cells"]
                .as_array()
                .map(|a| a.iter().filter_map(|c| c.as_u64().map(|c| c as usize)).collect())
                .unwrap_or_default(),
            length: r["length"].as_f64().unwrap_or(0.0),
            parent: r["parent"].as_u64().unwrap_or(0) as u32,
            basin: r["basin"].as_u64().unwrap_or(0) as u32,
            removed: r["removed"].as_bool().unwrap_or(false),
            discharge: r["discharge"].as_f64().unwrap_or(0.0),
            width: r["width"].as_f64().unwrap_or(0.0),
            group: r["group"].as_str().unwrap_or("regular").to_string(),
            kind: r["type"].as_str().unwrap_or("River").to_string(),
            source: r["source"].as_u64().unwrap_or(0) as usize,
            mouth: r["mouth"].as_u64().unwrap_or(0) as usize,
            width_factor: r["widthFactor"].as_f64().unwrap_or(1.0),
            source_width: r["sourceWidth"].as_f64().unwrap_or(0.0),
        })
        .collect())
}

fn parse_routes(line: &str) -> Result<Vec<Route>> {
    Ok(json_array(line)?
        .iter()
        .filter(|r| !r.is_null())
        .map(|r| Route {
            id: r["i"].as_u64().unwrap_or(0) as u32,
            group: r["group"].as_str().unwrap_or("").to_string(),
            name: r["name"].as_str().unwrap_or("").to_string(),
            points: r["points"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|p| Some((p[0].as_f64()?, p[1].as_f64()?)))
                        .collect()
                })
                .unwrap_or_default(),
            point_cells: r["points"].as_array()
                .map(|a| a.iter().map(|p| p[2].as_u64().unwrap_or(0) as usize).collect())
                .unwrap_or_default(),
            feature: r["feature"].as_u64().unwrap_or(0) as u32,
            length: r["length"].as_f64().unwrap_or(0.0),
            removed: r["removed"].as_bool().unwrap_or(false),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal synthetic .map: 3x3 grid, centre land, one kingdom/town.
    fn synthetic() -> String {
        let mut points = Vec::new();
        for y in 0..3 {
            for x in 0..3 {
                points.push(format!("[{},{}]", x * 10 + 5, y * 10 + 5));
            }
        }
        let grid = format!(
            "{{\"spacing\":10,\"cellsX\":3,\"cellsY\":3,\"boundary\":[[0,-5],[30,-5],[0,35],[30,35]],\"points\":[{}],\"features\":[{{\"i\":1,\"type\":\"ocean\"}},{{\"i\":2,\"type\":\"island\",\"land\":true,\"cells\":1}}]}}",
            points.join(",")
        );
        let mut lines = vec![
            "1.0|test|2026-01-01|42|30|30|1".to_string(),
            "{\"lore\":{\"name\":\"Testland\"}}".to_string(),
            String::new(),
            String::new(),
            "<svg></svg>".to_string(),
            grid,
            "0,0,0,0,30,0,0,0,0".into(), // grid h
            "0,0,0,0,0,0,0,0,0".into(),  // prec
            "1,1,1,1,2,1,1,1,1".into(),  // grid f
            "0,0,0,0,1,0,0,0,0".into(),  // grid t
            "10,10,10,10,10,10,10,10,10".into(), // temp
            "[0,{\"i\":1,\"type\":\"ocean\"},{\"i\":2,\"type\":\"island\",\"land\":true}]".into(),
            "[{\"i\":0,\"name\":\"Wildlands\"},{\"i\":1,\"name\":\"Testers\"}]".into(),
            "[{\"i\":0,\"name\":\"Neutrals\"},{\"i\":1,\"name\":\"A\",\"fullName\":\"A\",\"formName\":\"Kingdom\",\"color\":\"#ff0000\",\"capital\":1}]".into(),
            "[0,{\"i\":1,\"name\":\"Aa\",\"cell\":0,\"x\":15,\"y\":15,\"state\":1,\"culture\":1,\"capital\":1,\"population\":5}]".into(),
        ];
        // pack arrays: biome burg conf culture fl pop r road s state religion province
        // Only the centre land cell survives reconstruction (coastal split may add
        // midpoints); pad arrays generously and trim via parse error path is not
        // acceptable, so compute: centre type 1, neighbours type 0 -> no splits.
        for arr in ["1", "1", "0", "1", "0", "1.5", "0", "", "0", "1", "0", "0"] {
            lines.push(arr.to_string());
        }
        lines.push(String::new()); // deprecated crossroad array
        lines.push("[{\"i\":0,\"name\":\"No religion\"}]".into());
        lines.push("[0]".into());
        lines.push(String::new());
        lines.push("[{\"i\":1,\"name\":\"Test River\",\"cells\":[0],\"length\":10}]".into());
        lines.push(String::new());
        lines.push("[]".into());
        lines.push("[]".into());
        lines.push("{}".into());
        lines.push("[{\"i\":0,\"group\":\"roads\",\"name\":\"Test road\",\"points\":[[15,15],[20,20]]}]".into());
        lines.join("\r\n")
    }

    #[test]
    fn parses_synthetic_map() {
        let map = MapData::parse(&synthetic()).expect("synthetic map parses");
        assert_eq!(map.name, "Testland");
        assert_eq!(map.active_states().count(), 1);
        assert_eq!(map.active_burgs().count(), 1);
        assert_eq!(map.capitals()[0].name, "Aa");
        assert_eq!(map.rivers.len(), 1);
        assert_eq!(map.routes.len(), 1);
        assert_eq!(map.land_cells(), 1);
        assert_eq!(map.state_components(1), 1);
    }

    #[test]
    fn paint_and_save_roundtrip() {
        let mut map = MapData::parse(&synthetic()).unwrap();
        assert_eq!(map.paint(15.0, 15.0, 5.0, 1), 0); // already state 1
        let dir = std::env::temp_dir().join("map-generator-test.map");
        map.save(&dir).unwrap();
        let reloaded = MapData::load(&dir).unwrap();
        assert_eq!(reloaded.name, "Testland");
        assert_eq!(reloaded.cells.len(), map.cells.len());
    }

    #[test]
    fn town_ops_and_undo_snapshot() {
        let mut map = MapData::parse(&synthetic()).unwrap();
        let snap = map.snapshot();
        let id = map.add_burg(15.0, 15.0, "Ab".into()).expect("add town");
        assert_eq!(map.active_burgs().count(), 2);
        assert!(map.move_burg(id, 16.0, 16.0));
        assert!(map.delete_burg(id));
        assert_eq!(map.active_burgs().count(), 1);
        assert!(map.set_state_color_hex(1, "#00ff88"));
        assert!(!map.set_state_color_hex(1, "not-a-color"));
        map.restore(&snap);
        assert_eq!(map.active_burgs().count(), 1);
        assert_eq!(map.states[1].color, [255, 0, 0]);
    }

    #[test]
    fn bundled_are_sample_roundtrip() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).expect("bundled ARE loads");
        assert_eq!(map.name, "ARE");
        assert_eq!(map.active_states().count(), 10);
        assert_eq!(map.active_burgs().count(), 98);
        assert_eq!(map.cells.len(), 4513);
        assert_eq!(map.land_cells(), 2762);
        // Paint a border cell into a neighbour kingdom, rename, recolour.
        let g = map.active_states().find(|s| s.name == "G").unwrap().id;
        let ga = map.capitals().into_iter().find(|b| b.name == "Ga").unwrap();
        let (gx, gy) = (ga.x, ga.y);
        let changed = map.paint(gx, gy, 90.0, g);
        assert!(changed > 0);
        assert!(map.set_state_color_hex(g, "#123abc"));
        let out = std::env::temp_dir().join("fantasy-generator-are-roundtrip.map");
        map.save(&out).unwrap();
        let reloaded = MapData::load(&out).unwrap();
        assert_eq!(reloaded.active_states().count(), 10);
        assert_eq!(reloaded.active_burgs().count(), 98);
        assert_eq!(reloaded.rivers.len(), 155);
        assert_eq!(reloaded.routes.len(), 48);
        assert_eq!(
            reloaded.states.iter().find(|s| s.id == g).unwrap().color,
            [0x12, 0x3a, 0xbc]
        );
        // Unknown lines preserved: same line count as original.
        let orig = std::fs::read_to_string(&path).unwrap();
        let saved = std::fs::read_to_string(&out).unwrap();
        assert_eq!(orig.lines().count(), saved.lines().count());
    }


    #[test]
    fn pass12_props_and_exports_roundtrip() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        let sid = map.active_states().next().unwrap().id;
        assert!(map.set_state_form(sid, "Republic"));
        assert!(!map.set_state_form(sid, "Banana"));
        let st = map.states.iter().find(|s| s.id == sid).unwrap();
        assert_eq!((st.form_name.as_str(), st.form.as_str()), ("Republic", "Republic"));
        assert!(st.full_name.starts_with("Republic of "));
        assert!(map.set_state_props(sid, "Naval", 4.5));
        assert!(!map.set_state_props(sid, "Banana", 1.0));
        let cid = map.active_cultures().next().unwrap().id;
        assert!(map.set_culture_props(cid, "Highland", 2.5, "XX"));
        let cap = map.capitals()[0].id;
        assert!(!map.set_burg_group(cap, "fort"), "capital group locked");
        let town = map.active_burgs().find(|b| !b.capital).unwrap().id;
        assert!(map.set_burg_group(town, "fort"));
        assert!(!map.set_burg_group(town, "capital"));
        let rid = map.active_routes().next().unwrap().id;
        assert!(map.set_route_group(rid, "trails"));
        let wid = map.active_rivers().next().unwrap().id;
        assert!(map.set_river_group(wid, "frozen"));
        assert!(map.set_distance(1.25, "km"));
        assert!(!map.set_distance(0.0, "km"));
        assert!(!map.set_distance(1.0, "  "));
        // Undo snapshot restores scale + props.
        let snap = map.snapshot();
        assert!(map.set_distance(2.0, "mi"));
        map.restore(&snap);
        assert_eq!(map.distance_scale, 1.25);
        assert_eq!(map.distance_unit, "km");
        let out = std::env::temp_dir().join("fantasy-generator-pass12.map");
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        let st = re.states.iter().find(|s| s.id == sid).unwrap();
        assert_eq!((st.form_name.as_str(), st.kind.as_str()), ("Republic", "Naval"));
        assert_eq!(st.expansionism, 4.5);
        let cu = re.cultures.iter().find(|c| c.id == cid).unwrap();
        assert_eq!((cu.kind.as_str(), cu.code.as_str()), ("Highland", "XX"));
        assert_eq!(re.burgs.iter().find(|b| b.id == town).unwrap().group, "fort");
        assert_eq!(re.routes.iter().find(|r| r.id == rid).unwrap().group, "trails");
        assert_eq!(re.rivers.iter().find(|r| r.id == wid).unwrap().group, "frozen");
        assert_eq!(re.distance_scale, 1.25);
        // Exports parse and carry the entities.
        let svg = re.export_svg();
        assert!(svg.starts_with("<svg") && svg.contains("ARE") && svg.contains("km</text>"));
        let gj: Value = serde_json::from_str(&re.export_geojson()).unwrap();
        let feats = gj["features"].as_array().unwrap();
        assert_eq!(feats.iter().filter(|f| f["properties"]["kind"] == "kingdom").count(), 10);
        assert_eq!(feats.iter().filter(|f| f["properties"]["kind"] == "town").count(), 98);
        assert!(feats.iter().any(|f| f["properties"]["kind"] == "river"));
        assert!(feats.iter().any(|f| f["properties"]["kind"] == "route"));
        let js: Value = serde_json::from_str(&re.export_json()).unwrap();
        assert_eq!(js["kingdoms"].as_array().unwrap().len(), 10);
        assert_eq!(js["towns"].as_array().unwrap().len(), 98);
        assert_eq!(js["distance"]["scale"], 1.25);
    }

    #[test]
    fn river_route_culture_edits_roundtrip() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        let river_id = map.active_rivers().next().unwrap().id;
        let route_id = map.active_routes().next().unwrap().id;
        let culture_id = map.active_cultures().next().unwrap().id;
        map.rivers.iter_mut().find(|r| r.id == river_id).unwrap().name = "Testwater".into();
        assert!(map.delete_route(route_id));
        assert!(map.set_culture_color_hex(culture_id, "#0a1b2c"));
        assert!(!map.set_culture_color_hex(culture_id, "nope"));
        // Undo snapshot restores route.
        let snap = map.snapshot();
        assert!(map.delete_river(river_id) > 0);
        map.restore(&snap);
        assert!(map.active_rivers().any(|r| r.id == river_id));
        let out = std::env::temp_dir().join("fantasy-generator-river-route.map");
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.rivers.iter().find(|r| r.id == river_id).unwrap().name, "Testwater");
        // Azgaar deletion = entry filtered out, id gap kept, no tombstone.
        assert!(re.routes.iter().all(|r| r.id != route_id));
        assert_eq!(re.routes.len(), 47);
        assert_eq!(re.active_routes().count(), 47);
        let saved = std::fs::read_to_string(&out).unwrap();
        // Parsed-JSON check: no river/route entry carries a tombstone.
        let gl0 = saved.lines().position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\"")) .unwrap();
        for off in [26usize, 31] {
            let arr: Value = serde_json::from_str(saved.lines().nth(gl0 + off).unwrap()).unwrap();
            assert!(arr.as_array().unwrap().iter().all(|e| e.get("removed").is_none()));
        }
        // Cell route links no longer reference the deleted route.
        let gl = saved.lines().position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\"")) .unwrap();
        let links: Value = serde_json::from_str(saved.lines().nth(gl + 30).unwrap()).unwrap();
        assert!(links.as_object().unwrap().values()
            .all(|m| m.as_object().unwrap().values().all(|v| v.as_u64() != Some(route_id as u64))));
        assert_eq!(re.cultures.iter().find(|c| c.id == culture_id).unwrap().color, [0x0a, 0x1b, 0x2c]);
        // River deletion cascades to tributaries and filters entries out.
        let mut map2 = MapData::load(&path).unwrap();
        let main = map2.rivers.iter().find(|r| r.parent == r.id
            && map2.rivers.iter().any(|t| t.parent == r.id && t.id != r.id)).unwrap().id;
        let before = map2.rivers.len();
        assert!(map2.delete_river(main) > 1);
        let gone = map2.rivers.iter().filter(|r| r.removed).count();
        assert!(gone > 1, "tributaries cascade");
        let out2 = std::env::temp_dir().join("fantasy-generator-river-delete.map");
        map2.save(&out2).unwrap();
        let re2 = MapData::load(&out2).unwrap();
        assert_eq!(re2.rivers.len(), before - gone);
        assert!(re2.rivers.iter().all(|r| r.id != main && r.parent != main && r.basin != main));
        let saved2 = std::fs::read_to_string(&out2).unwrap();
        let gl2 = saved2.lines().position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\"")) .unwrap();
        let rarr: Vec<u32> = saved2.lines().nth(gl2 + 16).unwrap()
            .split(',').map(|v| v.parse().unwrap_or(0)).collect();
        assert!(rarr.iter().all(|&v| v != main), "cell river refs cleared");
        // Tributary deletion must not stomp the parent confluence.
        let mut map3 = MapData::load(&path).unwrap();
        let trib = map3.rivers.iter().find(|r| r.parent != r.id && r.parent != 0
            && map3.rivers.iter().any(|p| p.id == r.parent
                && p.cells.iter().any(|c| r.cells.contains(c)))).unwrap().clone();
        let shared = *trib.cells.iter().find(|c| map3.rivers.iter()
            .any(|p| p.id == trib.parent && p.cells.contains(c))).unwrap();
        assert_eq!(map3.delete_river(trib.id), 1);
        let out3 = std::env::temp_dir().join("fantasy-generator-trib-delete.map");
        map3.save(&out3).unwrap();
        let saved3 = std::fs::read_to_string(&out3).unwrap();
        let gl3 = saved3.lines().position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\"")) .unwrap();
        let r3: Vec<u32> = saved3.lines().nth(gl3 + 16).unwrap()
            .split(',').map(|v| v.parse().unwrap_or(0)).collect();
        assert!(r3[shared] == trib.parent || r3[shared] != trib.id,
            "confluence handed to surviving parent, got {}", r3[shared]);
        assert!(r3.iter().all(|&v| v != trib.id));
    }

    #[test]
    fn height_paint_never_crosses_sea_level() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        let fa = map.capitals().into_iter().find(|b| b.name == "Fa").unwrap();
        let (x, y) = (fa.x, fa.y);
        map.paint_height(x, y, 60.0, -500.0);
        assert!(map.cells.iter().filter(|c| c.is_land()).count() == 2762);
        let out = std::env::temp_dir().join("fantasy-generator-height.map");
        map.save(&out).unwrap();
        let reloaded = MapData::load(&out).unwrap();
        assert_eq!(reloaded.cells.len(), 4513);
    }


    #[test]
    fn create_fill_delete_kingdom_and_capital() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        let ga = map.capitals().into_iter().find(|b| b.name == "Ga").unwrap().clone();
        let id = map.create_state("Testland".into(), [10, 20, 30], Some((ga.x, ga.y, 30.0)));
        assert!(map.active_states().any(|s| s.id == id));
        assert_eq!(map.state_components(id), 1);
        let out = std::env::temp_dir().join("fantasy-generator-create.map");
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.active_states().count(), 11);
        // Fill whole component back to H, then delete test kingdom.
        let h = re.active_states().find(|s| s.name == "H").unwrap().id;
        let mut map = re;
        assert!(map.fill_state(ga.x, ga.y, h) > 0);
        assert!(map.delete_state(id));
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.active_states().count(), 10);
        // Capital reassignment + culture paint round-trip.
        let mut map = re;
        let hb = map.active_burgs().find(|b| b.name == "Hb").unwrap().id;
        assert!(map.set_capital(hb));
        let cult = map.active_cultures().next().unwrap().id;
        assert!(map.paint_culture(ga.x, ga.y, 40.0, cult) > 0);
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert!(re.burgs.iter().find(|b| b.id == hb).unwrap().capital);
        assert!(re.cells.iter().any(|c| c.culture == cult));
    }

    /// Real ARE files, only when MAP_GENERATOR_TEST_MAP is set (not committed).
    #[test]
    fn parses_are_when_provided() {
        let Ok(path) = std::env::var("MAP_GENERATOR_TEST_MAP") else {
            return;
        };
        let map = MapData::load(Path::new(&path)).expect("ARE map parses");
        assert_eq!(map.name, "ARE");
        assert_eq!(map.active_burgs().count(), 98);
        assert_eq!(map.rivers.len(), 155);
        assert_eq!(map.routes.len(), 48);
        for s in map.active_states() {
            assert_eq!(map.state_components(s.id), 1, "state {} fragmented", s.name);
        }
    }


    #[test]
    fn province_biome_notes_roundtrip() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        let aa = map.capitals().into_iter().find(|b| b.name == "Aa").unwrap().clone();
        let state = aa.state;
        let pid = map.create_province("Testshire".into(), [0x33, 0x66, 0x99], state);
        assert!(map.paint_province(aa.x, aa.y, 40.0, pid) > 0);
        // Province paint refuses other kingdoms' land.
        let other = map.capitals().into_iter().find(|b| b.state != state).unwrap().clone();
        assert_eq!(map.paint_province(other.x, other.y, 12.0, pid), 0);
        // Biome paint: land biome ok, marine refused.
        let desert = map.biomes.iter().find(|b| b.name.contains("desert")).unwrap().id;
        assert!(map.paint_biome(aa.x, aa.y, 30.0, desert) > 0);
        // Biome erase (0) resets to default land biome, never Marine.
        assert!(map.paint_biome(aa.x, aa.y, 30.0, 0) > 0);
        assert!(map.cells.iter().filter(|c| c.is_land()).all(|c| c.biome != 0));
        assert!(map.paint_biome(aa.x, aa.y, 30.0, desert) > 0);
        // Province erase (0) clears assignment, record survives.
        assert!(map.paint_province(aa.x, aa.y, 15.0, 0) > 0);
        assert!(map.cells.iter().any(|c| c.province == pid));
        assert!(map.paint_province(aa.x, aa.y, 40.0, pid) > 0);
        // Notes on kingdom + town.
        map.states.iter_mut().find(|s| s.id == state).unwrap().note = "Old kingdom.".into();
        map.burgs.iter_mut().find(|b| b.id == aa.id).unwrap().note = "River port.".into();
        let snap = map.snapshot();
        let out = std::env::temp_dir().join("fantasy-generator-province.map");
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        let prov = re.provinces.iter().find(|p| p.id == pid).unwrap();
        assert_eq!(prov.name, "Testshire");
        assert_eq!(prov.color, [0x33, 0x66, 0x99]);
        assert!(re.cells.iter().any(|c| c.province == pid));
        assert!(re.cells.iter().any(|c| c.biome == desert && c.is_land()));
        assert_eq!(re.states.iter().find(|s| s.id == state).unwrap().note, "Old kingdom.");
        assert_eq!(re.burgs.iter().find(|b| b.id == aa.id).unwrap().note, "River port.");
        // Delete province -> tombstone + cells cleared, undo restores.
        let mut map = re;
        assert!(map.delete_province(pid));
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert!(re.provinces.iter().find(|p| p.id == pid).map(|p| p.removed).unwrap_or(true));
        assert!(re.cells.iter().all(|c| c.province != pid));
        map.restore(&snap);
        assert!(map.provinces.iter().any(|p| p.id == pid && !p.removed));
        assert!(map.cells.iter().any(|c| c.province == pid));
    }


    #[test]
    fn blank_ocean_creator_strokes_round_trip() {
        // Pass 33: empty water -> paint an island -> hills ->
        // erase part back to sea -> save/reload counts hold.
        let m = MapData::blank_ocean(720.0, 900.0, "Scratch", 1.0).unwrap();
        assert_eq!(m.land_cells(), 0);
        assert_eq!(m.active_states().count(), 0);
        assert!(!m.cells.is_empty(), "ocean pack must exist");
        let (m, changed, rebuilt) = m.creator_stroke(
            &[(300.0, 450.0), (420.0, 450.0)], 130.0,
            CreatorMode::SetLevel, 32.0, 0.0).unwrap();
        assert!(changed > 50 && rebuilt);
        assert!(m.land_cells() > 100, "island land {}", m.land_cells());
        let (m, _, rebuilt2) = m.creator_stroke(
            &[(360.0, 450.0)], 60.0, CreatorMode::SetLevel, 56.0, 0.0).unwrap();
        assert!(!rebuilt2, "land->land level needs no rebuild");
        assert!(m.cells.iter().any(|c| c.height > 50.0));
        // Raise/lower/smooth/flatten all run.
        let (m, _, _) = m.creator_stroke(&[(360.0,450.0)], 80.0,
            CreatorMode::Raise, 0.0, 10.0).unwrap();
        let (m, _, _) = m.creator_stroke(&[(360.0,450.0)], 90.0,
            CreatorMode::Smooth, 0.0, 0.0).unwrap();
        let (m, _, _) = m.creator_stroke(&[(300.0,450.0)], 60.0,
            CreatorMode::Flatten, 30.0, 0.0).unwrap();
        // Erase the east half back to sea.
        let land_before = m.land_cells();
        let (m, _, rebuilt3) = m.creator_stroke(
            &[(470.0, 450.0)], 110.0, CreatorMode::SetLevel, 8.0, 0.0).unwrap();
        assert!(rebuilt3 && m.land_cells() < land_before);
        assert!(m.integrity_error().is_none(), "{:?}", m.integrity_error());
        let out = std::env::temp_dir().join("fantasy-generator-blank-creator.map");
        m.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.land_cells(), m.land_cells());
        assert_eq!(re.cells.len(), m.cells.len());
        assert_eq!(re.name, "Scratch");
        // Bad inputs refuse loudly.
        assert!(MapData::blank_ocean(10.0, 900.0, "x", 1.0).is_err());
        assert!(MapData::blank_ocean(720.0, 900.0, "x", 0.0).is_err());
        assert!(m.creator_stroke(&[], 10.0, CreatorMode::Raise, 0.0, 1.0).is_err());
    }

    #[test]
    fn new_kingdom_record_complete_for_azgaar() {
        // Pass 34: Germany-from-scratch crashed Azgaar States
        // Overview (economy.salesTax undefined). A kingdom created
        // in FG must save with every field ARE kingdoms carry.
        let m = MapData::blank_ocean(720.0, 900.0, "Scratch", 1.0).unwrap();
        // Lasso fill a continent, erase a bite back to sea.
        let (mut m, changed, rebuilt) = m.creator_stroke(
            &[(200.0,300.0),(520.0,300.0),(520.0,620.0),(200.0,620.0)],
            10.0, CreatorMode::LassoFill, 32.0, 0.0).unwrap();
        assert!(changed > 50 && rebuilt && m.land_cells() > 100);
        let land = m.land_cells();
        let (m2, _, rebuilt) = m.creator_stroke(&[(520.0,460.0)], 90.0,
            CreatorMode::Erase, 0.0, 0.0).unwrap();
        assert!(rebuilt && m2.land_cells() < land);
        m = m2;
        let gid = m.create_state("Testland".into(), [0x88,0x99,0x66], None);
        assert!(gid != 0);
        m.paint(360.0, 460.0, 400.0, gid);
        let burg = m.add_burg(360.0, 460.0, "Capital".into()).unwrap();
        assert!(m.set_capital(burg));
        let out = std::env::temp_dir().join("fantasy-generator-new-kingdom.map");
        m.save(&out).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        let states: Value = text.lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .find(|v| v.as_array().map(|a| a.iter().any(|e|
                e.get("fullName").is_some())).unwrap_or(false))
            .expect("states record");
        let are_keys = ["alert","area","burgs","capital","cells","center","coa",
            "color","culture","diplomacy","economy","expansionism","form",
            "formName","fullName","i","meaning","military","name","neighbors",
            "pole","provinces","rural","tags","type","urban"];
        for e in states.as_array().unwrap() {
            let eco = &e["economy"];
            assert!(eco["salesTax"].is_number(), "salesTax missing: {e}");
            for k in ["pollTax","marketFee","adjustments","budget","collected",
                      "spent","pocketed","treasury","tariffs"] {
                assert!(!eco[k].is_null(), "economy.{k} missing");
            }
            for k in ["court","administration","infrastructure","military","corruption"] {
                assert!(eco["budget"][k].is_number(), "budget.{k}");
            }
            if e["i"].as_u64() != Some(0) {
                for k in are_keys { assert!(!e[k].is_null(), "state field {k} missing"); }
                assert!(e["coa"]["shield"].is_string());
            }
        }
    }

    #[test]
    fn creator_stroke_on_are_preserves_entities() {
        // Raising a new island in ARE's sea keeps towns/kingdoms.
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let map = MapData::load(&path).unwrap();
        let (towns, kingdoms) = (map.active_burgs().count(), map.active_states().count());
        // Open sea west of the western landmass.
        let (m, changed, rebuilt) = map.creator_stroke(
            &[(90.0, 700.0)], 55.0, CreatorMode::SetLevel, 36.0, 0.0).unwrap();
        assert!(changed > 0 && rebuilt);
        assert!(m.land_cells() > map.land_cells());
        assert_eq!(m.active_burgs().count(), towns);
        assert_eq!(m.active_states().count(), kingdoms);
        assert!(m.integrity_error().is_none(), "{:?}", m.integrity_error());
        let out = std::env::temp_dir().join("fantasy-generator-are-coast.map");
        m.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.active_burgs().count(), towns);
        assert_eq!(re.land_cells(), m.land_cells());
    }

    #[test]
    fn heightmap_import_quantizes_and_locks_coast() {
        // Synthetic doodle: black sea, white peak, mid-grey land.
        let mut img = image::GrayImage::new(60, 90);
        for y in 0..90 { for x in 0..60 {
            let v = if x < 20 { 0 } else if x < 40 { 140 } else { 255 };
            img.put_pixel(x, y, image::Luma([v]));
        } }
        let mut bytes = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
        let hm = HeightmapImage::from_png_bytes(&bytes, "doodle.png".into()).unwrap();
        assert_eq!(hm.band_counts.iter().filter(|&&c| c > 0).count(), 3);
        assert!(hm.heights.iter().all(|h| HEIGHT_BANDS.contains(h)));
        // Quantized scaffold PNG has <=15 greys.
        let out_png = std::env::temp_dir().join("fantasy-generator-heightmap15.png");
        hm.save_quantized_png(&out_png).unwrap();
        let re = HeightmapImage::load(&out_png).unwrap();
        assert_eq!(re.heights, hm.heights, "quantize->export->import must be identity");
        assert_eq!(re.band_counts, hm.band_counts);
        // Apply to ARE at full strength: heights move, coastline locked.
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        let land_before = map.land_cells();
        let (changed, clamped) = map.apply_heightmap(&hm, 1.0);
        assert!(changed > 0 && clamped > 0, "changed {changed} clamped {clamped}");
        assert_eq!(map.land_cells(), land_before);
        assert!(map.integrity_error().is_none());
        let out = std::env::temp_dir().join("fantasy-generator-heightmap-apply.map");
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.cells.len(), 4513);
        assert_eq!(re.land_cells(), land_before);
    }

    #[test]
    fn lake_river_deletion_cleans_lake_record() {
        // Synthetic map + a lake feature whose inlet/outlet is river 1.
        let mut map = MapData::parse(&synthetic()).unwrap();
        let gl = map.grid_line;
        map.lines[gl + 6] = "[0,{\"i\":1,\"type\":\"ocean\"},\
            {\"i\":2,\"type\":\"lake\",\"land\":false,\"inlets\":[1],\"outlet\":1,\
            \"river\":1,\"enteringFlux\":42,\"outCell\":0,\"closed\":false},\
            {\"i\":3,\"type\":\"lake\",\"land\":false,\"inlets\":[99],\"outlet\":99,\
            \"river\":99,\"enteringFlux\":7,\"outCell\":0,\"closed\":true}]".into();
        assert_eq!(map.delete_river(1), 1);
        let out = std::env::temp_dir().join("fantasy-generator-lake-delete.map");
        map.save(&out).unwrap();
        let saved = std::fs::read_to_string(&out).unwrap();
        let gl2 = saved.lines().position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\"")) .unwrap();
        let feats: Value = serde_json::from_str(saved.lines().nth(gl2 + 6).unwrap()).unwrap();
        let lake = &feats[2];
        assert_eq!(lake["type"], "lake");
        for k in ["inlets", "outlet", "river", "enteringFlux", "outCell", "closed"] {
            assert!(lake.get(k).is_none(), "lake still carries {k}");
        }
        // Second lake (outlet river 99, not deleted) keeps its record.
        assert_eq!(feats[3]["river"], 99);
        assert_eq!(feats[3]["enteringFlux"], 7);
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.rivers.len(), 0);
    }

    #[test]
    fn critic_pass5_regressions() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        let aa = map.capitals().into_iter().find(|b| b.name == "Aa").unwrap().clone();
        let pid = map.create_province("Testshire".into(), [1, 2, 3], aa.state);
        assert!(map.paint_province(aa.x, aa.y, 40.0, pid) > 0);
        // Kingdom paint over the province must clear desynced cells.
        let other = map.active_states().find(|s| s.id != aa.state).unwrap().id;
        assert!(map.paint(aa.x, aa.y, 40.0, other) > 0);
        assert!(map.cells.iter().all(|c| c.province != pid || c.state == aa.state));
        assert!(map.integrity_error().is_none(), "{:?}", map.integrity_error());
        // Deleting a kingdom deletes its provinces.
        let bb = map.capitals().into_iter().find(|b| b.name == "Ba").unwrap().clone();
        let pid2 = map.create_province("Bshire".into(), [4, 5, 6], bb.state);
        assert!(map.paint_province(bb.x, bb.y, 30.0, pid2) > 0);
        assert!(map.delete_state(bb.state));
        assert!(map.provinces.iter().find(|p| p.id == pid2).unwrap().removed);
        assert!(map.cells.iter().all(|c| c.province != pid2));
        // Province target 0 / owner 0 refused.
        assert_eq!(map.paint_province(aa.x, aa.y, 30.0, 0), 0);
        assert_eq!(map.create_province("Nowhere".into(), [0, 0, 0], 0), 0);
        // New town with a note + whitespace-only kingdom note save fine.
        let tid = map.add_burg(aa.x, aa.y, "Noteville".into()).unwrap();
        map.burgs.iter_mut().find(|b| b.id == tid).unwrap().note = "Has a note.".into();
        map.states.iter_mut().find(|s| s.id == aa.state).unwrap().note = " ".into();
        let out = std::env::temp_dir().join("fantasy-generator-critic5.map");
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.burgs.iter().find(|b| b.id == tid).unwrap().note, "Has a note.");
        assert!(re.integrity_error().is_none());
    }


    #[test]
    fn duplicate_name_guard_and_scaffold() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        assert_eq!(map.create_state("a".into(), [1,2,3], None), 0); // dup kingdom
        let aa_state = map.active_states().next().unwrap().id;
        assert_eq!(map.create_province("New".into(), [1,2,3], aa_state) > 0, true);
        assert_eq!(map.create_province(" new ".into(), [1,2,3], aa_state), 0);
        let aa = map.capitals()[0].clone();
        assert!(map.add_burg(aa.x, aa.y, aa.name.clone()).is_none());
        // Town names scoped by kingdom: same name elsewhere is fine.
        assert!(map.town_name_taken(&aa.name.to_lowercase(), aa.state, 0));
        assert!(!map.name_taken("town", &aa.name, aa.id));
        let other_cap = map.capitals().into_iter().find(|b| b.state != aa.state).unwrap().clone();
        assert!(!map.town_name_taken(&aa.name, other_cap.state, 0));
        assert!(map.add_burg(other_cap.x, other_cap.y, aa.name.clone()).is_some(),
            "same town name in another kingdom must be allowed");
        assert!(map.duplicate_names().is_empty(),
            "cross-kingdom same-name towns are not duplicates: {:?}", map.duplicate_names());
        // Same-kingdom duplicate in a loaded file IS flagged, scoped.
        let mut scoped = MapData::load(&path).unwrap();
        let cap0 = scoped.capitals()[0].clone();
        let same_state_town = scoped.active_burgs()
            .find(|b| b.state == cap0.state && b.id != cap0.id).unwrap().id;
        scoped.burgs.iter_mut().find(|b| b.id == same_state_town).unwrap().name = cap0.name.clone();
        let d = scoped.duplicate_names();
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(d[0].contains("in "), "scoped label names the kingdom: {d:?}");
        // Scaffold: synthetic heightmap -> blank world -> save -> reparse.
        let mut img = image::GrayImage::new(80, 120);
        for y in 0..120 { for x in 0..80 {
            let v = if (20..60).contains(&x) && (30..90).contains(&y) { 170 } else { 10 };
            img.put_pixel(x, y, image::Luma([v]));
        } }
        let mut bytes = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
        let hm = HeightmapImage::from_png_bytes(&bytes, "doodle.png".into()).unwrap();
        let mut world = MapData::from_heightmap(&hm, "Scaffoldia").unwrap();
        assert_eq!(world.name, "Scaffoldia");
        assert_eq!(world.active_states().count(), 0);
        assert_eq!(world.active_burgs().count(), 0);
        assert!(world.land_cells() > 100);
        assert!(world.cells.iter().filter(|c| c.is_land()).all(|c| c.biome != 0));
        // Editor works on the blank canvas: create + paint a kingdom.
        let land = world.cells.iter().find(|c| c.is_land()).unwrap().clone();
        let kid = world.create_state("First".into(), [200, 80, 80], Some((land.x, land.y, 60.0)));
        assert!(kid > 0 && world.state_components(kid) >= 1);
        let out = std::env::temp_dir().join("fantasy-generator-scaffold.map");
        world.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.name, "Scaffoldia");
        assert_eq!(re.active_states().count(), 1);
        assert_eq!(re.cells.len(), world.cells.len());
        assert_eq!(re.land_cells(), world.land_cells());
        // Scaffold style must not be the pale Ancient template:
        // Azgaar showed near-white terrain/coastlines for blanks.
        let saved = std::fs::read_to_string(&out).unwrap();
        assert!(saved.contains("\"fill\":\"#7fb0d8\""), "blue ocean base");
        assert!(saved.contains("\"fill\":\"#aac378\""), "green landmass base");
        assert!(!saved.contains("#e1d0bc") && !saved.contains("#e3dfce"),
            "no parchment fills left");
        let style_line = saved.lines().find(|l| l.starts_with("{\"biomes\"")).unwrap();
        let style: Value = serde_json::from_str(style_line).unwrap();
        assert_eq!(style["heightmap"]["groups"]["landHeights"]["attrs"]["opacity"], 1);
        assert_eq!(style["heightmap"]["groups"]["landHeights"]["options"]["skip"], 0);
        // Exact schemes Azgaar expects: custom stops high->low.
        assert_eq!(style["heightmap"]["groups"]["landHeights"]["options"]["scheme"],
            "#a0321e,#a0321e,#aa4b00,#c3733c,#c89b69,#e6cd9b,#aac378,#aac378");
        assert_eq!(style["heightmap"]["groups"]["landHeights"]["attrs"]["mask"], "url(#land)");
        assert_eq!(style["heightmap"]["groups"]["oceanHeights"]["options"]["scheme"],
            "#f5fafa,#f5fafa,#dcf0ff,#b9e1ff,#7fb0d8,#5d8fb8");
        assert_eq!(style["heightmap"]["groups"]["oceanHeights"]["options"]["render"], true);
        assert_eq!(style["coastline"]["groups"]["sea_island"]["attrs"]["stroke"], "#1f3846");
        assert_eq!(style["coastline"]["groups"]["sea_island"]["attrs"]["stroke-width"], 1.0);
        // Pack features must carry outline vertices + group: Azgaar
        // landmass/mask/coastline draw only from these.
        let grid_idx = saved.lines().position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\"")) .unwrap();
        let pack_features: Value =
            serde_json::from_str(saved.lines().nth(grid_idx + 6).unwrap()).unwrap();
        let islands: Vec<_> = pack_features.as_array().unwrap().iter()
            .filter(|f| f["type"] == "island").collect();
        assert!(!islands.is_empty());
        for f in islands {
            assert_eq!(f["group"], "sea_island");
            assert!(f["vertices"].as_array().map(|v| v.len()).unwrap_or(0) > 20,
                "island outline vertices present: {f}");
        }
        let layers_line = saved.lines().find(|l| l.starts_with("{\"active\":[")).unwrap();
        for layer in ["ocean", "landmass", "heightmap", "coastline"] {
            assert!(layers_line.contains(&format!("\"{layer}\"")), "{layer} active");
        }
        // Golden test: outline algorithm vs ARE's saved pack-feature
        // vertices (proves Delaunator triangle ordinals match Azgaar).
        {
            let are_text = include_str!("../assets/ARE.map");
            let are = MapData::parse(are_text).unwrap();
            let lines: Vec<&str> = are_text.lines().collect();
            let gi = lines.iter().position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\"")) .unwrap();
            let grid: Value = serde_json::from_str(lines[gi]).unwrap();
            let boundary: Vec<(f64, f64)> = grid["boundary"].as_array().unwrap().iter()
                .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect();
            let pack_pts: Vec<(f64, f64)> = are.cells.iter().map(|c| (c.x, c.y)).collect();
            let pack_feature: Vec<u32> = are.cells.iter().map(|c| c.feature).collect();
            let saved_features: Value = serde_json::from_str(lines[gi + 6]).unwrap();
            for f in saved_features.as_array().unwrap().iter().skip(1) {
                if f["type"] == "ocean" { continue; }
                let fid = f["i"].as_u64().unwrap() as u32;
                let expected: Vec<usize> = f["vertices"].as_array().unwrap().iter()
                    .map(|v| v.as_u64().unwrap() as usize).collect();
                let (_, chain) = feature_outline(&pack_pts, &boundary, &pack_feature, fid)
                    .expect("ARE outline");
                assert_eq!(chain.len(), expected.len(), "feature {fid} outline length");
                // Exact cyclic equality: JS Delaunator port must
                // number triangles identically to Azgaar, or saved
                // vertex ordinals draw spikes in Azgaar.
                let n = chain.len();
                let exact = (0..n).any(|shift| (0..n).all(|i| chain[(i + shift) % n] == expected[i]));
                assert!(exact, "feature {fid} outline must match ARE saved vertices exactly (cyclic)");
            }
        }
        // Spike metric: cleaned scaffold outlines must have no
        // vertex excursion past ~2.55 spacing (Azgaar ocean spikes),
        // (golden ARE chain exactness asserted above).
        {
            let check_spikes = |world: &MapData, label: &str| {
                let gi = world.lines.iter().position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\"")) .unwrap();
                let grid: Value = serde_json::from_str(&world.lines[gi]).unwrap();
                let boundary: Vec<(f64, f64)> = grid["boundary"].as_array().unwrap().iter()
                    .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect();
                let pack_pts: Vec<(f64, f64)> = world.cells.iter().map(|c| (c.x, c.y)).collect();
                let pack_feature: Vec<u32> = world.cells.iter().map(|c| c.feature).collect();
                let tri = pack_triangulation(&pack_pts, &boundary);
                let feats: Value = serde_json::from_str(&world.lines[gi + 6]).unwrap();
                let mut checked = 0;
                for f in feats.as_array().unwrap().iter().skip(1) {
                    if f["type"] == "ocean" { continue; }
                    let fid = f["i"].as_u64().unwrap() as u32;
                    let chain: Vec<usize> = f["vertices"].as_array().unwrap().iter()
                        .map(|v| v.as_u64().unwrap() as usize).collect();
                    let (seg, exc) = outline_spike_metric(&chain, &tri, &pack_pts, &pack_feature, fid);
                    assert!(exc <= world.spacing * 2.6 && seg <= world.spacing * 3.5,
                        "{label} feature {fid} spike excursion {exc:.1}px seg {seg:.1}px");
                    checked += 1;
                }
                assert!(checked > 0, "{label} features checked");
            };
            check_spikes(&world, "scaffold");
            // Lake + border-touching fixtures.
            let fixture = |w: u32, h: u32, land: &dyn Fn(u32, u32) -> bool, name: &str| {
                let mut im = image::GrayImage::new(w, h);
                for y in 0..h { for x in 0..w {
                    im.put_pixel(x, y, image::Luma([if land(x, y) { 170 } else { 10 }]));
                } }
                let mut b = Vec::new();
                im.write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png).unwrap();
                let hm = HeightmapImage::from_png_bytes(&b, "fixture.png".into()).unwrap();
                MapData::from_heightmap(&hm, name).unwrap()
            };
            // Land ring with a water hole = lake feature.
            let lake_world = fixture(100, 100, &|x, y| {
                (15..85).contains(&x) && (15..85).contains(&y)
                    && !((40..60).contains(&x) && (40..60).contains(&y))
            }, "Lakeworld");
            let gi = lake_world.lines.iter().position(|l| l.starts_with('{') && l.contains("\"spacing\"") && l.contains("\"points\"")) .unwrap();
            let feats: Value = serde_json::from_str(&lake_world.lines[gi + 6]).unwrap();
            let lake = feats.as_array().unwrap().iter().find(|f| f["type"] == "lake")
                .expect("lake feature present");
            assert_eq!(lake["group"], "freshwater");
            assert!(lake["vertices"].as_array().map(|v| v.len()).unwrap_or(0) > 10,
                "lake outline vertices: {lake}");
            check_spikes(&lake_world, "lake");
            let out = std::env::temp_dir().join("fantasy-generator-lake.map");
            lake_world.save(&out).unwrap();
            assert_eq!(MapData::load(&out).unwrap().land_cells(), lake_world.land_cells());
            // Land touching every border (continent cut by canvas edge).
            let border_world = fixture(100, 80, &|x, _y| x < 70, "Borderworld");
            assert!(border_world.land_cells() > 100);
            check_spikes(&border_world, "border");
            let out = std::env::temp_dir().join("fantasy-generator-border.map");
            border_world.save(&out).unwrap();
            let re = MapData::load(&out).unwrap();
            assert_eq!(re.land_cells(), border_world.land_cells());
            assert_eq!(re.active_states().count(), 0);
        }
        // Aspect options: landscape doodle keeps its shape by default,
        // explicit shapes are honoured exactly.
        let mut img2 = image::GrayImage::new(160, 80);
        for y in 0..80 { for x in 0..160 {
            let v = if (30..130).contains(&x) && (15..65).contains(&y) { 170 } else { 10 };
            img2.put_pixel(x, y, image::Luma([v]));
        } }
        let mut bytes2 = Vec::new();
        img2.write_to(&mut std::io::Cursor::new(&mut bytes2), image::ImageFormat::Png).unwrap();
        let hm2 = HeightmapImage::from_png_bytes(&bytes2, "wide.png".into()).unwrap();
        let wide = MapData::from_heightmap(&hm2, "Wide").unwrap();
        assert_eq!((wide.width, wide.height), (1440.0, 720.0));
        let square = MapData::from_heightmap_aspect(&hm2, "Sq", ScaffoldAspect::Square).unwrap();
        assert_eq!((square.width, square.height), (1200.0, 1200.0));
        // Scaffold dims preview + clamp/stretch warnings.
        let (pw, ph, warn) = ScaffoldAspect::Landscape.preview(&hm2);
        assert_eq!((pw, ph), (1440.0, 960.0));
        assert!(warn.is_some(), "2:1 image into 3:2 landscape stretches");
        let (_, _, warn) = ScaffoldAspect::PreserveImage.preview(&hm2);
        assert!(warn.is_none(), "match-image within 3:1 needs no warning");
        let mut img3 = image::GrayImage::new(400, 40);
        for y in 0..40 { for x in 0..400 {
            img3.put_pixel(x, y, image::Luma([if (50..350).contains(&x) && (10..30).contains(&y) { 170 } else { 10 }]));
        } }
        let mut bytes3 = Vec::new();
        img3.write_to(&mut std::io::Cursor::new(&mut bytes3), image::ImageFormat::Png).unwrap();
        let hm3 = HeightmapImage::from_png_bytes(&bytes3, "strip.png".into()).unwrap();
        let (pw, ph, warn) = ScaffoldAspect::PreserveImage.preview(&hm3);
        assert_eq!((pw, ph), (1440.0, 480.0), "extreme aspect clamps short side");
        assert!(warn.map(|w| w.contains("clamped")).unwrap_or(false));
        // Other Azgaar format versions: header variants parse and
        // warn appropriately (no real old/new fixture files exist).
        for (ver, warn) in [("1.162.0", false), ("1.163.2", false), ("1.164.0", true), ("1.200.0", true), ("0.70.0", false), ("0.60.0", true), ("garbage", true), ("", true)] {
            let text = include_str!("../assets/ARE.map").replacen("1.162.0", ver, 1);
            // ARE header may carry a different version; force first field.
            let mut lines: Vec<&str> = text.lines().collect();
            let header = format!("{ver}|{}", lines[0].splitn(2, '|').nth(1).unwrap_or(""));
            lines[0] = &header;
            let m = MapData::parse(&lines.join("\n")).unwrap();
            assert_eq!(m.version, ver);
            assert_eq!(m.version_warning().is_some(), warn, "version {ver}");
            assert_eq!(m.cells.len(), 4513);
        }
        // Loaded duplicates are flagged, not hidden.
        let mut dup_map = MapData::load(&path).unwrap();
        assert!(dup_map.duplicate_names().is_empty());
        let first = dup_map.active_states().next().unwrap().name.clone();
        let second = dup_map.active_states().nth(1).unwrap().id;
        dup_map.states.iter_mut().find(|s| s.id == second).unwrap().name = first;
        assert_eq!(dup_map.duplicate_names().len(), 1);
        assert!(dup_map.summary().contains("Duplicate names:"));
    }

    #[test]
    fn critic_regressions() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        // Burg groups preserved on no-op save.
        let out = std::env::temp_dir().join("fantasy-generator-groups.map");
        map.save(&out).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.contains("\"group\":\"city\"") || text.contains("\"group\": \"city\""),
            "city burg group must survive a no-op save");
        // Fill from mid-ocean is a no-op.
        let a = map.active_states().find(|s| s.name == "A").unwrap().id;
        assert_eq!(map.fill_state(20.0, 20.0, a), 0);
        // Painting a capital into another kingdom keeps exactly one
        // capital per kingdom with towns.
        let aa = map.capitals().into_iter().find(|b| b.name == "Aa").unwrap().clone();
        let b_id = map.active_states().find(|s| s.name == "B").unwrap().id;
        assert!(map.paint(aa.x, aa.y, 12.0, b_id) > 0);
        assert!(map.integrity_error().is_none(), "{:?}", map.integrity_error());
        // Painting into a deleted kingdom is refused.
        assert!(map.delete_state(b_id));
        assert_eq!(map.paint(aa.x, aa.y, 30.0, b_id), 0);
        assert!(map.integrity_error().is_none());
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert!(re.integrity_error().is_none());
    }
        #[test]
    fn pass14_world_climate_transform_roundtrip() {
        let are = MapData::parse(include_str!("../assets/ARE.map")).unwrap();
        assert_eq!(are.world.equator, 39.0);
        assert_eq!(are.world.lat_n, 53.6);
        assert_eq!(are.world.winds.len(), 6);
        // Climate edit + recompute, biomes untouched unless asked.
        let mut m = are.clone();
        let biomes_before: Vec<u32> = m.cells.iter().map(|c| c.biome).collect();
        let mut w = m.world.clone();
        w.equator = 30.0; w.precipitation = 80.0; w.lat_n = 60.0; w.lat_s = 35.0;
        w.winds = [90.0; 6];
        let (changed, lo, hi) = m.set_world(w, true, false).unwrap();
        assert_eq!(changed, 0);
        assert_eq!(biomes_before, m.cells.iter().map(|c| c.biome).collect::<Vec<_>>());
        assert!(hi < 24.0 && lo < 5.0, "colder world {lo}..{hi}"); // unified zonal shape (pass 30)
        // Invalid coords refused, world unchanged.
        let mut bad = m.world.clone(); bad.lat_n = 10.0;
        assert!(m.set_world(bad, false, false).is_none());
        assert_eq!(m.world.lat_n, 60.0);
        // Biome re-derive is opt-in and changes cells.
        let w2 = m.world.clone();
        let (changed2, _, _) = m.set_world(w2, false, true).unwrap();
        assert!(changed2 > 0, "biome recompute changes cells");
        assert!(m.integrity_error().is_none());
        // Save/reload preserves world + climate arrays.
        let out = std::env::temp_dir().join("fantasy-generator-pass14.map");
        m.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.world, m.world);
        assert_eq!(re.grid_temp.len(), m.grid_temp.len());
        // Transforms: counts/dims/integrity, double flip restores towns.
        for t in [Transform::FlipH, Transform::FlipV, Transform::Rotate90,
                  Transform::Rotate180, Transform::Rotate270] {
            let tm = are.transformed(t).unwrap();
            assert_eq!(tm.cells.len(), are.cells.len());
            assert_eq!(tm.active_burgs().count(), are.active_burgs().count());
            assert!(tm.integrity_error().is_none(), "{t:?}");
            let out = std::env::temp_dir().join("fantasy-generator-transform.map");
            tm.save(&out).unwrap();
            let re = MapData::load(&out).unwrap();
            assert_eq!((re.width, re.height), (tm.width, tm.height));
            for (_, _, _, seg, exc) in re.spike_report() {
                assert!(exc < 35.0 && seg < 60.0, "{t:?} outline seg {seg} exc {exc}");
            }
        }
        // Grid record keeps Azgaar's {"spacing" prefix; markers and
        // regiments move with the flip; precip ocean not zeroed.
        let flipped = are.transformed(Transform::FlipH).unwrap();
        let out = std::env::temp_dir().join("fantasy-generator-flip.map");
        flipped.save(&out).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.lines().any(|l| l.starts_with("{\"spacing\"")),
            "grid record prefix preserved");
        let gl = text.lines().position(|l| l.starts_with("{\"spacing\"")).unwrap();
        let markers: Value = serde_json::from_str(text.lines().nth(gl + 29).unwrap()).unwrap();
        assert_eq!(markers.as_array().unwrap().len(), 23);
        assert!((markers[0]["x"].as_f64().unwrap() - (960.0 - 311.42)).abs() < 0.1,
            "marker mirrored: {}", markers[0]["x"]);
        let states: Value = serde_json::from_str(text.lines().nth(gl + 8).unwrap()).unwrap();
        let regs: Vec<&Value> = states.as_array().unwrap().iter()
            .filter_map(|st| st["military"].as_array()).flatten().collect();
        assert_eq!(regs.len(), 30);
        assert!(regs.iter().all(|r| r["x"].as_f64().unwrap() > 0.0));
        // State attachment: every capital sits in its own kingdom.
        for b in flipped.capitals() {
            assert_eq!(flipped.cells[b.cell].state, b.state, "capital {} cell state", b.name);
        }
        let mut wet = are.clone();
        let mut w = wet.world.clone(); w.precipitation = 80.0;
        wet.set_world(w, true, false).unwrap();
        let ocean_prec: f64 = wet.grid_prec.iter().zip(&wet.grid_heights)
            .filter(|(_, &h)| h < SEA_LEVEL).map(|(&p, _)| p).sum();
        assert!(ocean_prec > 0.0, "ocean precipitation preserved");
        let twice = are.transformed(Transform::FlipH).unwrap()
            .transformed(Transform::FlipH).unwrap();
        for (a, b) in are.burgs.iter().zip(&twice.burgs) {
            assert!((a.x - b.x).abs() < 0.1 && (a.y - b.y).abs() < 0.1);
        }
        // Full snapshot undo of a transform.
        let snap = are.snapshot_full();
        let mut flipped = are.transformed(Transform::Rotate90).unwrap();
        assert_eq!(flipped.width, are.height);
        flipped.restore(&snap);
        assert_eq!(flipped.width, are.width);
        assert_eq!(flipped.cells.len(), are.cells.len());
    }


    #[test]
    fn pass19_submap_crop_resample_roundtrip() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let are = MapData::load(&path).unwrap();
        // Northern crop x2 (Azgaar submap style): several kingdoms.
        let (crop, report) = are.cropped(240.0, 60.0, 720.0, 540.0, 2.0).unwrap();
        assert_eq!((crop.width, crop.height), (960.0, 960.0));
        assert!(report.land > 500 && report.states >= 3 && report.burgs >= 10,
            "crop keeps intersecting entities: {}", report.summary());
        assert!(report.rivers > 0 && report.routes > 0);
        assert!(crop.name.ends_with("(submap)"));
        assert!((crop.distance_scale - are.distance_scale / 2.0).abs() < 1e-9);
        assert!(crop.world.lat_n < are.world.lat_n && crop.world.lat_s > are.world.lat_s,
            "lat frame narrowed");
        assert!(crop.integrity_error().is_none());
        for b in crop.capitals() {
            assert_eq!(crop.cells[b.cell].state, b.state, "capital {} in own kingdom", b.name);
            assert!(crop.cells[b.cell].is_land());
        }
        // No two burgs share a cell; every burg on land.
        let mut seen = std::collections::HashSet::new();
        for b in crop.active_burgs() {
            assert!(seen.insert(b.cell), "burg cell collision {}", b.name);
            assert!(crop.cells[b.cell].is_land(), "burg {} on water", b.name);
        }
        // Rivers neighbour-contiguous, parents alive.
        for r in crop.active_rivers() {
            assert!(r.cells.windows(2).all(|w| crop.cells[w[0]].neighbors.contains(&w[1])),
                "river {} course contiguous", r.name);
            assert!(crop.rivers.iter().any(|p| p.id == r.parent && !p.removed));
            assert!(crop.rivers.iter().any(|p| p.id == r.basin && !p.removed));
        }
        // Save/reload + record-length scan (no stale full-size arrays).
        let out = std::env::temp_dir().join("fantasy-generator-pass19.map");
        crop.save(&out).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        let gl = text.lines().position(|l| l.starts_with("{\"spacing\"")).unwrap();
        for off in [10usize, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 34, 38, 48, 49] {
            let line = text.lines().nth(gl + off).unwrap_or("");
            if line.trim().is_empty() { continue; }
            assert_eq!(line.split(',').count(), crop.cells.len(),
                "pack record +{off} length");
        }
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.active_states().count(), crop.active_states().count());
        assert_eq!(re.active_burgs().count(), crop.active_burgs().count());
        assert_eq!(re.active_rivers().count(), crop.active_rivers().count());
        assert_eq!(re.active_routes().count(), crop.active_routes().count());
        assert!(re.integrity_error().is_none());
        for (_, _, _, seg, exc) in re.spike_report() {
            assert!(exc < 35.0 && seg < 60.0, "crop outline seg {seg} exc {exc}");
        }
        // Determinism.
        let (crop2, report2) = are.cropped(240.0, 60.0, 720.0, 540.0, 2.0).unwrap();
        assert_eq!(report, report2);
        assert_eq!(crop2.cells.len(), crop.cells.len());
        // Resample whole canvas 0.5 and 2: extent/km preserved.
        for scale in [0.5, 2.0] {
            let (rs, rep) = are.resampled(scale).unwrap();
            assert_eq!((rs.width, rs.height), (960.0 * scale, 1440.0 * scale));
            assert_eq!(rep.states, are.active_states().count(), "resample {scale} kingdoms");
            assert!(rep.burgs >= are.active_burgs().count() - 2,
                "resample {scale} towns {} vs {}", rep.burgs, are.active_burgs().count());
            assert!((rs.distance_scale * scale - are.distance_scale).abs() < 1e-9);
            assert_eq!(rs.name, are.name);
            assert!(rs.integrity_error().is_none());
            rs.save(&out).unwrap();
            let re = MapData::load(&out).unwrap();
            assert_eq!(re.active_burgs().count(), rs.active_burgs().count());
        }
        // Invalid inputs refused, original untouched.
        assert!(are.cropped(0.0, 0.0, 20.0, 20.0, 1.0).is_err(), "tiny crop");
        assert!(are.cropped(0.0, 0.0, 960.0, 1440.0, 9.0).is_err(), "bad scale");
        assert!(are.resampled(f64::NAN).is_err());
        assert_eq!(are.active_burgs().count(), 98);
        // Undo via full snapshot restores original dims/counts.
        let snap = are.snapshot_full();
        let (mut crop, _) = are.cropped(240.0, 60.0, 720.0, 540.0, 1.0).unwrap();
        assert_eq!((crop.width, crop.height), (480.0, 480.0));
        crop.restore(&snap);
        assert_eq!((crop.width, crop.height), (are.width, are.height));
        assert_eq!(crop.cells.len(), are.cells.len());
        assert_eq!(crop.active_burgs().count(), 98);
    }

    #[test]
    fn pass13_create_edit_delete_roundtrip() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        let (rivers0, routes0, cultures0) = (
            map.active_rivers().count(), map.active_routes().count(),
            map.active_cultures().count());
        let aa = map.capitals().into_iter().find(|b| b.name == "Aa").unwrap().clone();
        let ab = map.active_burgs().find(|b| b.name == "Ab").unwrap().clone();

        // New river: waypoint chain Aa -> Ab (land path), named.
        let cells = map.chain_through(&[aa.cell, ab.cell], true).expect("land chain");
        assert!(cells.len() >= 2);
        assert!(cells.windows(2).all(|w| map.cells[w[0]].neighbors.contains(&w[1])),
            "river course must be neighbour-contiguous");
        let rid = map.create_river(cells.clone(), "FG Test River".into()).expect("create river");
        assert!(map.create_river(cells.clone(), "  ".into()).is_none(), "unnamed river refused");
        assert!(map.create_river(vec![aa.cell, aa.cell], "Dup".into()).is_none());

        // Edit its course shorter, then route between towns + point edit.
        let shorter = map.chain_through(&[aa.cell, cells[cells.len() / 2]], true).unwrap();
        assert!(map.set_river_cells(rid, shorter));
        let route_id = map.create_route_between_burgs(aa.id, ab.id, "roads", "FG Test Route".into())
            .expect("route between towns");
        let mut pts = map.routes.iter().find(|r| r.id == route_id).unwrap().points.clone();
        pts.insert(1, ((pts[0].0 + pts[1].0) / 2.0, (pts[0].1 + pts[1].1) / 2.0 + 5.0));
        assert!(map.set_route_points(route_id, pts.clone()));
        assert!(map.create_route(vec![(aa.x, aa.y)], "roads", "x".into()).is_none());
        assert!(map.create_route_between_burgs(aa.id, aa.id, "roads", "x".into()).is_none());

        // Culture create (centre offset from Aa so not an existing
        // centre), paint, duplicate refused, delete another culture.
        let center = map.nearest_land_cell(aa.x + 60.0, aa.y).unwrap();
        let cid = map.create_culture("FG Test Culture".into(), [0xC0, 0x39, 0x2B], center)
            .expect("create culture");
        assert!(map.create_culture("FG Test Culture".into(), [0, 0, 0], center).is_none());
        let (cx, cy) = (map.cells[center].x, map.cells[center].y);
        assert!(map.paint_culture(cx, cy, 45.0, cid) > 0);
        assert!(!map.delete_culture(0), "Wildlands cannot be deleted");

        let out = std::env::temp_dir().join("fantasy-generator-pass13.map");
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.active_rivers().count(), rivers0 + 1);
        assert_eq!(re.active_routes().count(), routes0 + 1);
        assert_eq!(re.active_cultures().count(), cultures0 + 1);
        let river = re.rivers.iter().find(|r| r.id == rid).unwrap();
        assert_eq!(river.name, "FG Test River");
        assert_eq!(river.source, aa.cell);
        assert!(re.cells.iter().any(|c| c.river_owner == rid), "cell r record carries new river");
        let route = re.routes.iter().find(|r| r.id == route_id).unwrap();
        assert_eq!(route.points.len(), pts.len());
        assert_eq!(route.point_cells.len(), pts.len());
        let culture = re.cultures.iter().find(|c| c.id == cid).unwrap();
        assert_eq!(culture.name, "FG Test Culture");
        assert_eq!(culture.center, Some(center));
        assert!(re.cells.iter().any(|c| c.culture == cid));

        // Delete culture + river + route: counts return, no dangling refs.
        let mut map2 = re;
        assert!(map2.delete_culture(cid));
        assert_eq!(map2.delete_river(rid), 1);
        assert!(map2.delete_route(route_id));
        assert!(map2.integrity_error().is_none());
        map2.save(&out).unwrap();
        let re2 = MapData::load(&out).unwrap();
        assert_eq!(re2.active_rivers().count(), rivers0);
        assert_eq!(re2.active_routes().count(), routes0);
        assert_eq!(re2.active_cultures().count(), cultures0);
        assert!(re2.cells.iter().all(|c| c.culture != cid && c.river_owner != rid));
    }

    #[test]
    fn svg_respects_layers_and_png_legend_labelled() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let map = MapData::load(&path).unwrap();
        let mut layers = crate::render::Layers::default();
        layers.legend = true;
        layers.label_style = map.label_style;
        let full = map.export_svg_layers(layers);
        assert!(full.contains(">A<") || full.contains("A</text>"), "kingdom legend/label present");
        layers.rivers = false;
        layers.routes = false;
        layers.towns = false;
        layers.labels = false;
        layers.legend = false;
        layers.grid = true;
        let bare = map.export_svg_layers(layers);
        assert!(bare.len() < full.len(), "hidden layers shrink SVG");
        assert!(!bare.contains("stroke-dasharray"), "no routes when routes off");
        assert!(bare.contains("#78828c"), "grid drawn when on");
        // PNG legend band adds height vs no legend.
        let mut l2 = crate::render::Layers::default();
        let no_legend = crate::render::render_image(&map, l2, 0.5, true);
        l2.legend = true;
        let with_legend = crate::render::render_image(&map, l2, 0.5, true);
        assert!(with_legend.height() > no_legend.height() + 20);
    }

    #[test]
    fn decor_sidecar_exports_snapshot_transform() {
        use crate::icons::{IconKind, PlacedIcon};
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        map.decor = vec![
            PlacedIcon { id: 1, kind: IconKind::Dragon, x: 700.0, y: 980.0, size: 90.0 },
            PlacedIcon { id: 2, kind: IconKind::Ship, x: 180.0, y: 620.0, size: 56.0 },
            PlacedIcon { id: 3, kind: IconKind::Castle, x: 430.0, y: 300.0, size: 48.0 },
        ];
        // SVG + GeoJSON + JSON carry decor; layer off hides SVG.
        let svg = map.export_svg_layers(crate::render::Layers::default());
        assert!(svg.contains("data-decor=\"dragon\"") && svg.contains("data-decor=\"ship\""));
        let mut off = crate::render::Layers::default();
        off.decor = false;
        assert!(!map.export_svg_layers(off).contains("data-decor"));
        assert!(map.export_geojson().contains("decor-icon"));
        assert!(map.export_json().contains("decorIcons"));
        // .map save does NOT embed decor; sidecar beside it loads.
        let dir = std::env::temp_dir().join("fg-decor-test");
        let _ = std::fs::create_dir_all(&dir);
        let out = dir.join("ARE.map");
        map.save(&out).unwrap();
        assert!(!std::fs::read_to_string(&out).unwrap().contains("fg-decor"));
        assert!(MapData::load(&out).unwrap().decor.is_empty(),
            "no sidecar yet, no decor");
        std::fs::write(crate::icons::sidecar_path(&out),
            crate::icons::decor_to_json(&map.name, &map.decor)).unwrap();
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.decor, map.decor);
        assert!(re.decor_sidecar_error.is_none());
        // Broken sidecar: recorded, map still loads.
        std::fs::write(crate::icons::sidecar_path(&out), "{broken").unwrap();
        let re = MapData::load(&out).unwrap();
        assert!(re.decor.is_empty() && re.decor_sidecar_error.is_some());
        // Undo snapshot carries decor.
        let snap = map.snapshot();
        map.decor.clear();
        map.restore(&snap);
        assert_eq!(map.decor.len(), 3);
        // Transform mirrors decor; crop keeps only in-region.
        let flipped = map.transformed(Transform::FlipH).unwrap();
        assert_eq!(flipped.decor.len(), 3);
        assert!((flipped.decor[0].x - (map.width - 700.0)).abs() < 0.01);
        let (sub, _) = map.cropped(240.0, 60.0, 720.0, 540.0, 2.0).unwrap();
        assert_eq!(sub.decor.len(), 1);
        assert_eq!(sub.decor[0].kind, IconKind::Castle);
        assert!((sub.decor[0].x - 380.0).abs() < 0.01
            && (sub.decor[0].size - 96.0).abs() < 0.01);
    }

    #[test]
    fn relief_label_style_and_name_generator() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        // Relief: deterministic, land-only, off river/burg cells.
        let icons = crate::render::relief_icons(&map);
        assert_eq!(icons, crate::render::relief_icons(&map));
        assert!(icons.len() > 400 && icons.len() < 1600, "{}", icons.len());
        let kinds: std::collections::HashSet<&str> =
            icons.iter().map(|i| i.kind.azgaar_type()).collect();
        assert!(kinds.contains("hill") && kinds.contains("deciduous"), "{kinds:?}");
        for icon in &icons {
            assert!(map.cells.iter().any(|c| c.is_land()
                && (c.x - icon.x).abs() < 8.0 && (c.y - icon.y).abs() < 8.0));
        }
        // Mountain threshold: raise a cold land cell.
        let idx = map.cells.iter().position(|c| c.is_land() && c.burg == 0
            && c.river_owner == 0).unwrap();
        map.cells[idx].height = 85.0;
        let icons2 = crate::render::relief_icons(&map);
        assert!(icons2.iter().any(|i| matches!(i.kind,
            crate::render::ReliefKind::Mount | crate::render::ReliefKind::MountSnow)));
        map.cells[idx].height = 30.0;
        // Glyphs all non-empty.
        for kind in [crate::render::ReliefKind::Mount, crate::render::ReliefKind::Hill,
                     crate::render::ReliefKind::Deciduous, crate::render::ReliefKind::Cactus,
                     crate::render::ReliefKind::Swamp, crate::render::ReliefKind::Vulcan] {
            let (segs, discs) = crate::render::relief_glyph(kind, 1);
            assert!(!segs.is_empty() || !discs.is_empty());
        }

        // Label style parsed from ARE style record.
        assert!((map.label_style.kingdom.scale - 1.0).abs() < 0.02);
        assert_eq!(map.label_style.kingdom.color, [0x3e, 0x3e, 0x4b]);
        assert!(map.label_style.kingdom.halo);
        // Untouched save keeps style record byte-identical.
        let orig = std::fs::read_to_string(&path).unwrap();
        let style_line = |t: &str| t.lines().nth(174).unwrap_or("").to_string();
        let out = std::env::temp_dir().join("fantasy-generator-pass15.map");
        map.save(&out).unwrap();
        assert_eq!(style_line(&std::fs::read_to_string(&out).unwrap()), style_line(&orig));
        // Edited style round-trips.
        let snap = map.snapshot();
        let mut ls = map.label_style;
        ls.kingdom.scale = 1.25;
        ls.kingdom.color = [0x5b, 0x2a, 0x86];
        ls.town.halo = false;
        ls.river.scale = 1.5;
        assert!(map.set_label_style(ls));
        assert!(!map.set_label_style(ls), "no-op refused");
        map.save(&out).unwrap();
        let re = MapData::load(&out).unwrap();
        assert!((re.label_style.kingdom.scale - 1.25).abs() < 0.01);
        assert_eq!(re.label_style.kingdom.color, [0x5b, 0x2a, 0x86]);
        assert!(!re.label_style.town.halo);
        assert!((re.label_style.river.scale - 1.5).abs() < 0.02);
        map.restore(&snap);
        assert!((map.label_style.kingdom.scale - 1.0).abs() < 0.02);

        // Name generator: placeholders, determinism, uniqueness, flavours.
        assert!(MapData::is_placeholder_name("kingdom", "A"));
        assert!(MapData::is_placeholder_name("town", "Aa"));
        assert!(MapData::is_placeholder_name("river", "River 12"));
        assert!(!MapData::is_placeholder_name("kingdom", "Aldenmere"));
        assert!(!MapData::is_placeholder_name("culture", "Northern Lowlanders"));
        let p1 = map.propose_names(15, &["kingdom", "town", "culture", "river"], true);
        let p2 = map.propose_names(15, &["kingdom", "town", "culture", "river"], true);
        assert_eq!(p1, p2, "deterministic");
        let count = |k: &str| p1.iter().filter(|p| p.kind == k).count();
        assert_eq!(count("kingdom"), 10);
        assert_eq!(count("town"), 98);
        assert_eq!(count("culture"), 0, "working labels are not placeholders");
        let town_names: std::collections::HashSet<&str> =
            p1.iter().filter(|p| p.kind == "town").map(|p| p.new.as_str()).collect();
        assert_eq!(town_names.len(), 98, "town names unique");
        assert!(p1.iter().all(|p| p.new.len() >= 4 && p.new.len() <= 13));
        // Island kingdom H + its towns get Desert flavour.
        assert!(p1.iter().any(|p| p.old == "H" && p.flavour == "Desert"));
        assert!(p1.iter().any(|p| p.old == "Hb" && p.flavour == "Desert"));
        assert!(p1.iter().any(|p| p.old == "C" && p.flavour == "Fjord"));
        let p3 = map.propose_names(16, &["kingdom"], true);
        assert_ne!(p1.iter().filter(|p| p.kind == "kingdom").map(|p| &p.new).collect::<Vec<_>>(),
                   p3.iter().map(|p| &p.new).collect::<Vec<_>>());
        // Apply + stale skip + fullName.
        let snap = map.snapshot();
        assert_eq!(map.apply_name_proposals(&p1), p1.len());
        assert!(map.active_states().all(|s| !MapData::is_placeholder_name("kingdom", &s.name)));
        assert!(map.active_burgs().all(|b| !MapData::is_placeholder_name("town", &b.name)));
        assert_eq!(map.apply_name_proposals(&p1), 0, "stale proposals skipped");
        map.restore(&snap);
        assert!(map.active_states().any(|s| s.name == "A"));
        // Non-placeholder mode includes cultures/rivers.
        let all = map.propose_names(7, &["culture", "river"], false);
        assert_eq!(all.iter().filter(|p| p.kind == "culture").count(), 8);
        assert!(all.iter().filter(|p| p.kind == "river").count() > 100);

        // SVG relief + styled labels.
        let svg = map.export_svg_layers(crate::render::Layers::default());
        assert!(svg.contains("data-relief=\"hill\""));
        let mut layers = crate::render::Layers::default();
        layers.relief = false;
        assert!(!map.export_svg_layers(layers).contains("data-relief"));
        // PNG relief changes pixels.
        let mut l_on = crate::render::Layers::default();
        let on = crate::render::render_image(&map, l_on, 0.5, true);
        l_on.relief = false;
        let off = crate::render::render_image(&map, l_on, 0.5, true);
        assert_ne!(on.as_raw(), off.as_raw());

        // Critic fixes: seed overflow, duplicate apply, fullName suffix.
        let big = map.propose_names(u64::MAX, &["kingdom", "town"], true);
        assert_eq!(big.len(), 108);
        let mut map3 = MapData::load(&path).unwrap();
        let a_id = map3.active_states().find(|x| x.name == "A").unwrap().id;
        map3.states.iter_mut().find(|x| x.id == a_id).unwrap().full_name = "Empire of A".into();
        let dup_prop = vec![
            NameProposal { kind: "kingdom".into(), id: a_id, old: "A".into(), new: "B".into(), flavour: "Northern".into() },
            NameProposal { kind: "kingdom".into(), id: a_id, old: "A".into(), new: "Aldenmere".into(), flavour: "Northern".into() },
        ];
        assert_eq!(map3.apply_name_proposals(&dup_prop), 1, "duplicate B refused, Aldenmere applied");
        let a = map3.states.iter().find(|x| x.id == a_id).unwrap();
        assert_eq!(a.name, "Aldenmere");
        assert_eq!(a.full_name, "Empire of Aldenmere");
        // Style record injection: synthetic map has no style record.
        let mut syn = MapData::parse(&synthetic()).unwrap();
        let mut ls2 = syn.label_style;
        ls2.kingdom.scale = 1.4;
        assert!(syn.set_label_style(ls2));
        let out2 = std::env::temp_dir().join("fantasy-generator-style-inject.map");
        syn.save(&out2).unwrap();
        let re3 = MapData::load(&out2).unwrap();
        assert!((re3.label_style.kingdom.scale - 1.4).abs() < 0.02);
    }

    #[test]
    fn pass16_relief_record_labels_names() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ARE.map");
        let mut map = MapData::load(&path).unwrap();
        assert_eq!(map.relief_stored_count, 8610);
        assert_eq!((map.relief_density, map.relief_size), (1.0, 1.0));
        assert_eq!(map.kingdom_label_mode, "auto");
        // Preserve: plain save keeps stored relief byte-identical.
        let orig = std::fs::read_to_string(&path).unwrap();
        let relief_line = |t: &str| t.lines().nth(175).unwrap_or("").to_string();
        let out = std::env::temp_dir().join("fantasy-generator-pass16.map");
        map.save(&out).unwrap();
        assert_eq!(relief_line(&std::fs::read_to_string(&out).unwrap()),
                   relief_line(&orig), "stored relief preserved");
        // Density/size scale the scatter.
        let base = crate::render::relief_icons(&map).len();
        let sparse = crate::render::relief_icons_with(&map, 0.25, 1.0).len();
        let dense = crate::render::relief_icons_with(&map, 3.0, 1.0).len();
        assert!(sparse < base && dense > base * 2, "{sparse} {base} {dense}");
        let big = crate::render::relief_icons_with(&map, 1.0, 1.6);
        assert!(big.iter().map(|i| i.size).sum::<f64>()
            > crate::render::relief_icons(&map).iter().map(|i| i.size).sum::<f64>() * 1.3);
        // Regenerate: record rewritten in Azgaar conventions.
        assert!(map.set_relief(1.5, 1.2, true));
        assert!(!map.set_relief(1.5, 1.2, true), "no-op refused");
        assert!(map.set_kingdom_label_mode("full"));
        assert!(!map.set_kingdom_label_mode("bogus"));
        map.save(&out).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        let gl = text.lines().position(|l| l.starts_with("{\"spacing\"")).unwrap();
        let rec: Value = serde_json::from_str(text.lines().nth(gl + 43).unwrap()).unwrap();
        let arr = rec.as_array().unwrap();
        assert_eq!(arr.len(), crate::render::relief_icons(&map).len());
        assert!(arr.len() > base, "density 1.5 grows record");
        for icon in arr {
            let (x, y, sz) = (icon["x"].as_f64().unwrap(), icon["y"].as_f64().unwrap(),
                              icon["s"].as_f64().unwrap());
            assert!(sz >= 4.0 && sz <= 48.0);
            // Centre (x+s/2) sits on/near land.
            assert!(map.cells.iter().any(|c| c.is_land()
                && (c.x - (x + sz / 2.0)).abs() < 9.0
                && (c.y - (y + sz / 2.0)).abs() < 9.0), "icon centre on land {icon}");
            if let Some(v) = icon["variant"].as_u64() {
                assert!((2..=6).contains(&v));
                assert!(matches!(icon["type"].as_str().unwrap(),
                    "mount" | "mountSnow" | "hill" | "vulcan" | "cactus"
                    | "deciduous" | "swamp" | "deadTree"));
            }
        }
        let style: Value = serde_json::from_str(text.lines().nth(gl + 42).unwrap()).unwrap();
        assert_eq!(style["relief"]["options"]["density"], 0.6);
        assert_eq!(style["relief"]["options"]["size"], 0.84);
        assert_eq!(style["relief"]["options"]["set"], "illustrated");
        let settings: Value = serde_json::from_str(text.lines().nth(1).unwrap()).unwrap();
        let state_group = settings["labels"]["groups"].as_array().unwrap()
            .iter().find(|g| g["name"] == "state").unwrap();
        assert_eq!(state_group["mode"], "full");
        let re = MapData::load(&out).unwrap();
        assert_eq!(re.relief_stored_count, arr.len());
        assert!((re.relief_density - 1.5).abs() < 0.01);
        assert!((re.relief_size - 1.2).abs() < 0.01);
        assert_eq!(re.kingdom_label_mode, "full");
        assert!(!re.relief_regenerate, "reload defaults to preserve");
        // SVG: every town + route labelled.
        let svg = map.export_svg();
        assert_eq!(svg.matches("data-town-label=").count(), 98);
        assert!(svg.matches("data-route-label=").count() >= 10);
        // Names: curated stems, no soup joins, fullName prefix.
        let props = map.propose_names(15, &["kingdom", "town"], true);
        for p in &props {
            assert!(!p.new.contains("landland") && !p.new.contains("aa")
                || p.new == "Aurelia", "awkward join {}", p.new);
            assert!(p.new.len() >= 4 && p.new.len() <= 14, "{}", p.new);
        }
        let mut named = MapData::load(&path).unwrap();
        assert_eq!(named.apply_name_proposals(&props), props.len());
        assert!(named.active_states().all(|s|
            s.full_name == format!("Kingdom of {}", s.name)),
            "every kingdom fullName carries the prefix: {:?}",
            named.active_states().map(|s| &s.full_name).collect::<Vec<_>>());
    }
    /// Corpus of synthetic Azgaar variants (pass 35, outsider P2):
    /// no foreign fixture files exist, so variants are built by
    /// mutating the synthetic map along axes real files vary on —
    /// line endings, BOM, unknown fields/lines, unicode, missing
    /// optional tail records, hostile header numbers.
    #[test]
    fn corpus_synthetic_azgaar_variants() {
        let base = synthetic();
        // LF, CRLF (synthetic is CRLF), BOM, trailing blank lines.
        for variant in [
            base.replace("\r\n", "\n"),
            format!("\u{feff}{base}"),
            format!("{base}\r\n\r\n\r\n"),
        ] {
            let m = MapData::parse(&variant).expect("variant parses");
            assert_eq!(m.name, "Testland");
            assert_eq!(m.active_states().count(), 1);
        }
        // Unknown JSON fields (newer Azgaar) survive a save, and
        // unknown SVG-region lines before the grid are preserved.
        let mut lines: Vec<String> = base.lines().map(|l| l.to_string()).collect();
        lines[1] = r#"{"lore":{"name":"Téstland ☃"},"futureField":{"x":1}}"#.into();
        lines.insert(4, "<!-- future azgaar layer -->".into());
        let m = MapData::parse(&lines.join("\n")).expect("unknown fields parse");
        assert_eq!(m.name, "Téstland ☃");
        let out = std::env::temp_dir().join("fantasy-generator-corpus.map");
        m.save(&out).unwrap();
        let saved = std::fs::read_to_string(&out).unwrap();
        assert!(saved.contains("futureField"), "unknown settings field kept");
        assert!(saved.contains("future azgaar layer"), "unknown line kept");
        assert_eq!(MapData::load(&out).unwrap().name, "Téstland ☃");
        // Hostile header dims fall back instead of poisoning geometry.
        for hdr in ["1.0|t|d|1|inf|NaN|1", "1.0|t|d|1|-5|0|1",
                    "1.0|t|d|1|1e999|999999999|1", "||||||"] {
            let mut l: Vec<String> = base.lines().map(|x| x.to_string()).collect();
            l[0] = hdr.into();
            let m = MapData::parse(&l.join("\n")).expect("hostile header parses");
            assert!(m.width.is_finite() && m.width > 0.0, "{hdr}");
            assert!(m.height.is_finite() && m.height > 0.0, "{hdr}");
        }
        // Multibyte colour garbage must not panic the hex parser.
        assert_eq!(parse_hex_color("#aééx"), [128, 128, 128]);
        assert_eq!(parse_hex_color("#ff8000"), [255, 128, 0]);
        // Truncated tails: error or parse, never panic.
        let all: Vec<&str> = base.lines().collect();
        for cut in 0..all.len() {
            let _ = MapData::parse(&all[..cut].join("\n"));
        }
    }

    /// Deterministic mutation fuzz (pass 35): thousands of seeded
    /// corruptions of the synthetic map plus a slice of ARE. The
    /// contract is only "never panic, never hang" — Ok or Err are
    /// both fine, and anything that parses must survive the
    /// read-only queries the GUI runs on load.
    #[test]
    fn parser_fuzz_mutations_never_panic() {
        fn rng(state: &mut u64) -> u64 {
            // xorshift64*, fixed seed: failures reproduce exactly.
            let mut x = *state;
            x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
            *state = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        let base = synthetic();
        let are = include_str!("../assets/ARE.map");
        let mut state = 0x5EED_2026_1223u64;
        let mut parsed_ok = 0usize;
        let mut saved_ok = 0usize;
        for round in 0..2400 {
            // Mostly synthetic (fast); every 40th round mutates ARE.
            let src = if round % 80 == 79 { are } else { &base };
            let mut lines: Vec<String> =
                src.lines().map(|l| l.to_string()).collect();
            for _ in 0..1 + (rng(&mut state) % 4) {
                if lines.is_empty() { break; }
                let i = (rng(&mut state) as usize) % lines.len();
                match rng(&mut state) % 6 {
                    0 => { lines.remove(i); }
                    1 => { let dup = lines[i].clone(); lines.insert(i, dup); }
                    2 => {
                        // Byte-level corruption at a char boundary.
                        let mut chars: Vec<char> = lines[i].chars().collect();
                        if !chars.is_empty() {
                            let j = (rng(&mut state) as usize) % chars.len();
                            chars[j] = ['{', '}', '[', ']', ',', '|', '"',
                                        '9', '-', '.', 'e', 'é', '\u{0}']
                                [(rng(&mut state) as usize) % 13];
                            lines[i] = chars.into_iter().collect();
                        }
                    }
                    3 => lines[i] = ["", "[]", "{}", "null", "1e999",
                                     "NaN,inf,-inf", "[[[[", "\"unterminated"]
                        [(rng(&mut state) as usize) % 8].into(),
                    4 => {
                        let j = (rng(&mut state) as usize) % lines.len();
                        lines.swap(i, j);
                    }
                    _ => lines.truncate(i),
                }
            }
            if let Ok(m) = MapData::parse(&lines.join("\n")) {
                parsed_ok += 1;
                // GUI-on-load queries must not panic on mutant data.
                let _ = m.summary();
                let _ = m.integrity_error();
                let _ = m.version_warning();
                let _ = m.land_cells();
                let _ = m.duplicate_names();
                if saved_ok < 12 && round % 80 != 79 {
                    let out = std::env::temp_dir()
                        .join("fantasy-generator-fuzz.map");
                    if m.save(&out).is_ok() {
                        saved_ok += 1;
                        let _ = MapData::load(&out);
                    }
                }
            }
        }
        // Pure garbage inputs.
        for junk in ["", "\n\n\n", "not a map", "{", "||||", "\u{0}\u{1}\u{2}"] {
            assert!(MapData::parse(junk).is_err(), "junk {junk:?} must err");
        }
        assert!(parsed_ok > 100, "fuzz should reach parseable mutants, got {parsed_ok}");
        assert!(saved_ok > 0, "fuzz save path must actually be exercised");
    }

}
