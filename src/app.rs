//! FantasyGenerator editor shell (docs/DESIGN.md §5):
//! dark modern chrome, atlas canvas, left tool rail, right inspector,
//! status bar. Map is the hero; colour is semantic; no floating editors.

use crate::map::{CreatorMode, HeightmapImage, MapData, NameProposal, ScaffoldAspect, Snapshot, Transform, WorldSettings,
    BURG_GROUPS, CULTURE_TYPES, RIVER_GROUPS, ROUTE_GROUPS, STATE_FORMS};
use crate::render::{cell_color, relief_glyph, shared_edge, LabelStyle, Layers, ReliefIcon, PALETTES};
use crate::export_job::{same_file, save_as_sidecar_guard,
    save_image_atomic, write_atomic, ExportJob, ExportProgress};
#[cfg(test)]
use crate::export_job::export_temp_path;
use crate::view3d::{build_scene_with_grid, render_scene_png, sample_grid, ColourMode, Grid3d, Mode3d, Scene, View3d};
use egui::{Color32, CornerRadius, Pos2, Sense, Stroke, Vec2};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

const SAMPLE_ARE: &[u8] = include_bytes!("../assets/ARE.map");
const CINZEL: &[u8] = include_bytes!("../assets/fonts/Cinzel-Bold.ttf");
const GARAMOND: &[u8] = include_bytes!("../assets/fonts/EBGaramond-SemiBold.ttf");

// Design tokens (Hubert UI critique): spacing 4/8/12/16/24/32,
// type 12/13/15/18, weights 400-600, ONE primary accent (gold,
// Save / modal CTA only), surfaces over borders, docked flush
// panels, semantic shapes — no pills/floating cards.
const CHROME: Color32 = Color32::from_rgb(0x0B, 0x0C, 0x0E);
const PANEL: Color32 = Color32::from_rgb(0x14, 0x16, 0x1A);
const CARD2: Color32 = Color32::from_rgb(0x1E, 0x21, 0x27);
const ACTIVE_BG: Color32 = Color32::from_rgb(0x2A, 0x2E, 0x36);
const BORDER: Color32 = Color32::from_rgb(0x26, 0x2A, 0x31);
const ACCENT: Color32 = Color32::from_rgb(0xD9, 0xB4, 0x5C);
const ACCENT2: Color32 = Color32::from_rgb(0x9D, 0xB3, 0x80);
const TEXT: Color32 = Color32::from_rgb(0xE8, 0xE6, 0xE1);
const MUTED: Color32 = Color32::from_rgb(0x9A, 0x97, 0x8F);
#[allow(dead_code)]
const DANGER: Color32 = Color32::from_rgb(0xC0, 0x39, 0x2B);
const OK: Color32 = Color32::from_rgb(0x7B, 0xA0, 0x5B);
/// Platform command-key label (shortcuts use modifiers.command,
/// which is Cmd on macOS and Ctrl elsewhere).
const MOD: &str = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };

/// Mark the map edited AND bump the generation counter that keys
/// every render cache (terrain/relief/label-grid/3D). A macro, not
/// a method: call sites hold `&mut self.map`, and disjoint-field
/// writes compile where `&mut self` would not. Every map mutation
/// must go through this (or bump in after_load) — pass 23 replaced
/// per-frame O(cells) checksums with this counter.
macro_rules! mark_dirty {
    ($app:expr) => {{
        $app.map_generation = $app.map_generation.wrapping_add(1);
        $app.dirty = true;
    }};
}
fn safe_file_stem(name: &str) -> String {
    let stem: String = name.chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '-' })
        .collect();
    let stem = stem.trim().trim_matches('-').trim().to_string();
    if stem.is_empty() { "map".into() } else { stem }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Select,
    Kingdom,
    Culture,
    Height,
    Towns,
    Fill,
    Eyedropper,
    Measure,
    Label,
    River,
    Route,
    Province,
    Biome,
    Decor,
    Coastline,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Preset {
    Political,
    Physical,
    Height,
    Culture,
    Land,
    Custom,
}

enum LabelTarget { Burg(u32), State(u32) }
struct LabelEdit {
    target: LabelTarget, // captured at click time, never re-resolved
    text: String,
    pos: egui::Pos2,
    focus: bool,
}

/// Reference tracing overlay (pass 36): a ghost image or real
/// outline template the creator paints over. Editor-only — never
/// saved into the .map, never exported.
enum ReferenceKind { Image, Template(&'static str) }
/// Ghost blend (pass 37): Normal = plain alpha; Multiply makes
/// white paper transparent (ink lines stay, for doodle scans);
/// Screen makes black transparent (bright lines on dark maps).
#[derive(Clone, Copy, PartialEq)]
enum RefBlend { Normal, Multiply, Screen }
impl RefBlend {
    fn label(self) -> &'static str {
        match self { Self::Normal => "Normal", Self::Multiply => "Multiply (paper clear)",
                     Self::Screen => "Screen (black clear)" }
    }
}
/// A reference replacement awaiting confirmation (pass 37).
enum PendingReference { Image(PathBuf), Template(&'static str) }
fn rotate_point(pt: (f64, f64), centre: (f64, f64), deg: f32) -> (f64, f64) {
    let (sin, cos) = (deg as f64).to_radians().sin_cos();
    let (dx, dy) = (pt.0 - centre.0, pt.1 - centre.1);
    (centre.0 + dx * cos - dy * sin, centre.1 + dx * sin + dy * cos)
}
/// Blend transform on RGBA pixels (alpha-composited tracing):
/// Multiply keeps darkness as ink, Screen keeps brightness.
fn blend_rgba(src: &[u8], blend: RefBlend) -> Vec<u8> {
    if blend == RefBlend::Normal { return src.to_vec(); }
    let mut out = Vec::with_capacity(src.len());
    for px in src.chunks_exact(4) {
        let lum = (0.299 * px[0] as f32 + 0.587 * px[1] as f32
            + 0.114 * px[2] as f32) / 255.0;
        let a = px[3] as f32 / 255.0;
        match blend {
            RefBlend::Multiply => out.extend_from_slice(
                &[px[0], px[1], px[2], ((1.0 - lum) * a * 255.0) as u8]),
            RefBlend::Screen => out.extend_from_slice(
                &[255, 255, 255, (lum * a * 255.0) as u8]),
            RefBlend::Normal => unreachable!(),
        }
    }
    out
}
/// Arrow-key nudge for the ghost (pass 37): 2 map units, Shift
/// = 20. Returns (dx, dy) in map coords (y down).
fn reference_nudge(left: bool, right: bool, up: bool, down: bool, shift: bool)
    -> (f64, f64) {
    let step = if shift { 20.0 } else { 2.0 };
    ((right as i32 - left as i32) as f64 * step,
     (down as i32 - up as i32) as f64 * step)
}
struct ReferenceOverlay {
    label: String,
    kind: ReferenceKind,
    centre: (f64, f64),
    /// Width in map units (height follows image/outline aspect).
    width: f64,
    opacity: f32,
    visible: bool,
    move_mode: bool,
    aspect: f64, // width / height
    texture: Option<egui::TextureHandle>,
    rotation_deg: f32,
    blend: RefBlend,
    /// Downscaled source RGBA (image kind) so blend changes can
    /// re-render the texture without re-reading the file.
    source: Option<(usize, usize, Vec<u8>)>,
}
/// Template outline polygons transformed into map coords: bbox
/// centred on `centre`, bbox width = `width` map units.
fn reference_template_polys(slug: &str, centre: (f64, f64), width: f64)
    -> Vec<Vec<(f64, f64)>> {
    let Some(region) = crate::earth::region(slug) else { return Vec::new() };
    let polys: Vec<&Vec<(f64, f64)>> = crate::earth::region_tris(region)
        .iter().map(|(poly, _)| poly).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in polys.iter().flat_map(|p| p.iter()) {
        x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y);
    }
    let scale = width / (x1 - x0).max(1.0);
    let (bcx, bcy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    polys.iter().map(|poly| poly.iter()
        .map(|&(x, y)| (centre.0 + (x - bcx) * scale, centre.1 - (y - bcy) * scale))
        .collect()).collect()
}
fn reference_template_aspect(slug: &str) -> f64 {
    let polys = reference_template_polys(slug, (0.0, 0.0), 1000.0);
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in polys.iter().flatten() {
        x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y);
    }
    if polys.is_empty() { 1.0 } else { ((x1 - x0) / (y1 - y0).max(1.0)).clamp(0.1, 10.0) }
}
/// Width fitting inside 80% of both map dimensions.
fn reference_fit_width(map_w: f64, map_h: f64, aspect: f64, frac: f64) -> f64 {
    (map_w * frac).min(map_h * frac * aspect.max(0.01))
}
/// Height legend label: Azgaar metres, depth below sea.
fn height_level_label(name: &str, h: f64) -> String {
    let m = crate::view3d::height_metres(h);
    if h >= 20.0 {
        let v = m.round() as i64;
        let txt = if v >= 1000 { format!("{},{}", v / 1000, format!("{:03}", v % 1000)) }
            else { v.to_string() };
        format!("{name} · {txt} m")
    }
    else { format!("{name} · {:.0} m deep", -m) }
}

/// Plain-language creator mode explanation (pass 38). The mode
/// names alone ("Set level", "Flatten") meant nothing to a first
/// user; every mode now says what dragging does and when to use it.
fn creator_mode_help(mode: CreatorMode) -> (&'static str, &'static str) {
    match mode {
        CreatorMode::SetLevel => ("Paint land / sea",
            "Drag to paint the picked height. Pick Plains or higher to make land; pick Ocean to carve sea, bays and lakes."),
        CreatorMode::LassoFill => ("Fill an outline",
            "Draw a closed loop and release: everything inside becomes the picked height. Fastest way to make a whole continent or island."),
        CreatorMode::Erase => ("Erase to sea",
            "Drag over land to sink it back under water. Use it to cut straits, fix blobs, or remove an island."),
        CreatorMode::Raise => ("Raise ground",
            "Each drag lifts the ground a little. Build hills and mountains gradually on land you already painted."),
        CreatorMode::Lower => ("Lower ground",
            "Each drag sinks the ground a little. Carve valleys and lowlands; keep dragging to go under the sea."),
        CreatorMode::Flatten => ("Flatten to a height",
            "Drag to level an area toward the picked height — a plateau, a plain, or a flat sea floor."),
        CreatorMode::Smooth => ("Smooth edges",
            "Drag to soften jagged coasts and steep steps by averaging heights with their neighbours."),
    }
}

/// On-canvas creator journey (pass 38): where am I, what next?
/// Pure so tests pin the step logic. Returns (step 1-4, title, body).
/// Critic-hardened: shaping is explicit (no jump after one stroke),
/// a kingdom must actually cover land, a capital must exist, and
/// image ghosts get different copy from outline templates.
#[allow(clippy::too_many_arguments)]
fn creator_prompt(land_cells: usize, shaping_done: bool, kingdoms: usize,
                  painted_cells: usize, towns: usize, has_capital: bool,
                  reference: Option<(&str, bool)>, mode: CreatorMode,
                  level_label: &str, level_is_land: bool)
                  -> (usize, String, String) {
    if land_cells == 0 || !shaping_done {
        if land_cells > 0 {
            return (1, "Shape your land".into(),
                "Keep painting coast, hills and mountains until the land looks right. When you are happy, press “Done shaping” — then we add a country.".into());
        }
        if !level_is_land || mode == CreatorMode::Erase {
            return (1, "Pick a land height first".into(),
                format!("{level_label} is under water, so dragging would only make more sea. Pick Lowland, Plains or higher in the right panel, then drag on the water."));
        }
        if let Some((name, is_template)) = reference {
            if is_template {
                return (1, format!("Trace {name}"),
                    format!("Paint inside the {name} outline with {level_label}, or open “Trace a photo / real outline” in the right panel and use Fill outline. Extra land outside is easy to erase."));
            }
            return (1, "Trace your image".into(),
                format!("Paint over the land in your ghost image with {level_label}. Move/scale the ghost in the right panel if it sits wrong; it is never saved into the map."));
        }
        return (1, "Draw your first land".into(),
            format!("Drag on the water to paint {level_label}. A few broad strokes make a continent; pick Hills or Mountains afterwards for high ground. Nothing is final — Undo and Erase to sea fix anything."));
    }
    if kingdoms == 0 {
        return (2, "Give the land a country".into(),
            "Create a kingdom, name it, and paint its territory over your land. The button below switches to the right tool.".into());
    }
    if painted_cells < (land_cells / 2).max(10) {
        return (2, "Paint the country's territory".into(),
            "The kingdom exists but covers little of your land. Paint Kingdom over the land so towns and borders know where they belong.".into());
    }
    if towns == 0 {
        return (3, "Add the first town".into(),
            "Click on land to place a town — river mouths and coasts make believable first towns.".into());
    }
    if !has_capital {
        return (3, "Choose a capital".into(),
            "Place Towns, select your main town, and make it the capital so the country has a seat.".into());
    }
    (4, "Make it yours".into(),
        "The basics exist. Add rivers and roads, paint cultures and biomes, place icons, then Save. Paint Coast (K) can still reshape the coastline any time.".into())
}

/// Blank-map size presets in plain units (pass 38): people think
/// "about Belgium / about Germany", not "960 px at 1.11 km/px".
/// (label, plain description, width px, height px, km per px)
const BLANK_PRESETS: [(&str, &str, f32, f32, f32); 4] = [
    ("Belgium-sized", "a small country with sea around it · world 400 × 325 km", 800.0, 650.0, 0.5),
    ("Germany-sized", "a large country with sea around it · world 850 × 1,020 km", 1000.0, 1200.0, 0.85),
    ("ARE-sized region", "several kingdoms, like the sample world · world 1,066 × 1,598 km", 960.0, 1440.0, 1.11),
    ("Continent", "many countries across a whole continent · world 4,000 × 3,000 km", 1600.0, 1200.0, 2.5),
];

pub struct App {
    map: Option<MapData>,
    path: Option<PathBuf>,
    status: String,
    layers: Layers,
    preset: Preset,
    offset: Vec2,
    zoom: f32,
    fit_pending: bool,
    tool: Tool,
    paint_state: u32,
    paint_culture: u32,
    paint_province: u32,
    paint_biome: u32,
    new_province_name: String,
    province_hex_text: String,
    heightmap: Option<std::sync::Arc<HeightmapImage>>,
    heightmap_strength: f32,
    heightmap_texture: Option<egui::TextureHandle>,
    show_welcome: bool,
    brush: f32,
    height_delta: f32,
    creator_mode: CreatorMode,
    creator_level: usize,
    creator_amount: f32,
    coast_stroke: Vec<(f64, f64)>,
    /// New land painted: offer climate/biome recompute (pass 34).
    creator_climate_prompt: bool,
    /// On-canvas creator step card visible (pass 38).
    creator_guide: bool,
    /// Optional shaping modes disclosed in the inspector.
    creator_shaping_done: bool,
    pending_trace: bool,
    reference: Option<ReferenceOverlay>,
    reference_scroll_pending: bool,
    pending_reference: Option<PendingReference>,
    show_new_blank: bool,
    pending_blank: bool,
    blank_name: String,
    blank_w: f32,
    blank_h: f32,
    blank_km: f32,
    hex_text: String,
    culture_hex_text: String,
    selected_river: Option<u32>,
    selected_route: Option<u32>,
    terrain_cache: Option<(u64, egui::Mesh)>,
    relief_cache: Option<(u64, Vec<ReliefIcon>)>,
    relief_undo_taken: bool,
    /// Cached coarse land/state grid for label scoring (keyed by
    /// cell state+height hash); was rebuilt every frame.
    label_grid_cache: Option<(u64, std::rc::Rc<Vec<bool>>, std::rc::Rc<Vec<u32>>)>,
    frame_ms: f32,
    selected_burg: Option<u32>,
    new_town_name: String,
    new_kingdom_name: String,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    stroke_snapshot_taken: bool,
    pending_stroke_snapshot: Option<Snapshot>,
    pending_scaffold: bool,
    scaffold_aspect: ScaffoldAspect,
    /// Recovery autosave for an unsaved scaffold (path is None, so the
    /// beside-the-file autosave never fires without this).
    autosave_path: Option<PathBuf>,
    pending_untitled_recovery: Option<PathBuf>,
    erase_province_mode: bool,
    dirty: bool,
    /// Bumped on every map mutation/load (mark_dirty!); keys all
    /// render caches so idle frames hash nothing (pass 23).
    map_generation: u64,
    last_paint_pos: Option<(f64, f64)>,
    search: String,
    search_focus: bool,
    show_help: bool,
    show_chrome: bool,
    confirm_delete_kingdom: Option<u32>,
    confirm_close: bool,
    allow_close: bool,
    pending_open: Option<Option<PathBuf>>, // Some(None)=sample
    pending_recovery: Option<(PathBuf, PathBuf)>,
    last_canvas: egui::Rect,
    text_undo_armed: bool,
    recent: Vec<PathBuf>,
    last_autosave: Instant,
    saved_at: Option<String>,
    measure: Vec<(f64, f64)>,
    pointer_info: String,
    fonts_installed: bool,
    label_edit: Option<LabelEdit>,
    /// (kind, id, original, buffer) for the inspector rename in
    /// progress: typing edits only the buffer; commit on blur/Enter,
    /// duplicate/empty/Esc restore the original.
    rename_session: Option<(String, u32, String, String)>,
    /// Top-bar title edit: (original, snapshot) taken on focus;
    /// commit on blur/Enter pushes undo, Esc/empty reverts.
    title_session: Option<(String, Snapshot)>,
    duplicate_cache: Vec<String>,
    duplicates_dismissed: bool,
    /// River/route point editing drafts. River: waypoint cells
    /// (joined by neighbour paths on finish). Route: raw points,
    /// draggable. `draft_edit_*` = existing id being re-coursed,
    /// None = creating new.
    draft_river: Option<Vec<usize>>,
    draft_edit_river: Option<u32>,
    draft_route: Option<Vec<(f64, f64)>>,
    draft_edit_route: Option<u32>,
    new_river_name: String,
    new_route_name: String,
    new_route_group: String,
    new_culture_name: String,
    placing_culture: bool,
    /// World climate/coords + transform modal draft.
    world_draft: Option<WorldDraft>,
    /// Label-style modal draft (applied to map + layers on Apply).
    label_draft: Option<LabelStyle>,
    label_mode_draft: String,
    /// Name-generator modal draft + preview.
    names_draft: Option<NamesDraft>,
    view3d_on: bool,
    view3d: View3d,
    /// Cached 3D scene keyed by view/layers/map generation, so idle
    /// frames don't rebuild the mesh + sampler (pass 18).
    scene3d_cache: Option<(u64, std::rc::Rc<Scene>)>,
    /// Orbit-invariant sampled grid (pass 22): yaw/pitch/zoom/
    /// pan/light/exaggeration changes reuse it.
    grid3d_cache: Option<(u64, std::rc::Rc<Grid3d>)>,
    /// Background export worker (pass 22), if running.
    export_job: Option<ExportJob>,
    /// Topmost modal last frame + one-shot initial-focus flag:
    /// focus is requested once on the open edge, never per frame
    /// (that would fight Tab inside the dialog).
    /// Decorative icon tool (pass 26): kind to place, size in
    /// map units, selected placed icon id.
    decor_kind: crate::icons::IconKind,
    decor_size: f32,
    decor_search: String,
    decor_category: String,
    selected_decor: Option<u32>,
    decor_resize_undo_taken: bool,
    /// Real-world compare (pass 27): overlay region slug, centre
    /// in map coords (draggable), outline-over vs ARE-over,
    /// opacity (default 50%), climate-situate centre latitude.
    compare_on: bool,
    compare_slug: String,
    compare_centre: (f64, f64),
    compare_are_over: bool,
    compare_opacity: f32,
    climate_lat: f32,
    pending_climate_preset: Option<(&'static str, f32, f64)>,
    fit_compare_pending: bool,
    modal_prev_key: Option<&'static str>,
    modal_focus_pending: bool,
}

struct NamesDraft {
    seed: u64,
    kingdoms: bool,
    towns: bool,
    cultures: bool,
    rivers: bool,
    placeholders_only: bool,
    proposals: Vec<NameProposal>,
}

struct WorldDraft {
    settings: WorldSettings,
    recompute_climate: bool,
    recompute_biomes: bool,
    /// Submap rectangle as % of canvas + output density scale.
    crop: [f64; 4],
    crop_scale: f64,
}

fn recent_file() -> PathBuf {
    #[cfg(target_os = "macos")]
    let dir = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
        .join("Library/Application Support/FantasyGenerator");
    #[cfg(target_os = "windows")]
    let dir = std::env::var_os("APPDATA").map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir())
        .join("FantasyGenerator");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let dir = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
        .unwrap_or_else(|| std::env::var_os("HOME").map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(".")).join(".config"))
        .join("fantasy-generator");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("recent.txt")
}

fn welcome_dismissed() -> bool {
    recent_file().with_file_name("welcome-dismissed").exists()
}
fn untitled_autosave_path() -> PathBuf {
    recent_file().with_file_name("untitled.autosave.map")
}
fn dismiss_welcome() {
    let _ = std::fs::write(recent_file().with_file_name("welcome-dismissed"), "1");
}

fn load_recent() -> Vec<PathBuf> {
    std::fs::read_to_string(recent_file())
        .map(|t| t.lines().map(PathBuf::from).filter(|p| p.exists()).collect())
        .unwrap_or_default()
}

impl App {
    pub fn new(initial: Option<PathBuf>) -> App {
        let had_initial = initial.is_some();
        let mut app = App {
            map: None,
            path: None,
            status: String::new(),
            layers: Layers::default(),
            preset: Preset::Political,
            offset: Vec2::ZERO,
            zoom: 0.5,
            fit_pending: true,
            tool: Tool::Select,
            paint_state: 0,
            paint_culture: 0,
            paint_province: 0,
            paint_biome: 1,
            new_province_name: String::new(),
            province_hex_text: String::new(),
            heightmap: None,
            heightmap_strength: 1.0,
            heightmap_texture: None,
            show_welcome: std::env::var_os("FG_NO_WELCOME").is_none() && !welcome_dismissed(),
            brush: 28.0,
            height_delta: 4.0,
            creator_mode: CreatorMode::SetLevel,
            creator_level: 4, // Plains
            creator_amount: 6.0,
            coast_stroke: Vec::new(),
            creator_climate_prompt: std::env::var_os("FG_COAST_PROMPT").is_some(),
            creator_guide: std::env::var_os("FG_CREATOR_GUIDE").is_some(),
            creator_shaping_done: false,
            pending_trace: false,
            reference: None,
            reference_scroll_pending: false,
            pending_reference: None,
            show_new_blank: std::env::var_os("FG_NEW_BLANK").is_some(),
            pending_blank: false,
            blank_name: "New World".into(),
            blank_w: 1000.0,
            blank_h: 1200.0,
            blank_km: 0.85, // Germany-sized preset (pass 38)
            hex_text: String::new(),
            culture_hex_text: String::new(),
            selected_river: None,
            selected_route: None,
            terrain_cache: None,
            relief_cache: None,
            relief_undo_taken: false,
            label_grid_cache: None,
            frame_ms: 0.0,
            selected_burg: None,
            new_town_name: String::new(),
            new_kingdom_name: String::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            stroke_snapshot_taken: false,
            pending_stroke_snapshot: None,
            pending_scaffold: false,
            scaffold_aspect: ScaffoldAspect::PreserveImage,
            autosave_path: None,
            pending_untitled_recovery: None,
            erase_province_mode: false,
            dirty: false,
            map_generation: 0,
            last_paint_pos: None,
            search: String::new(),
            search_focus: false,
            show_help: false,
            show_chrome: true,
            confirm_delete_kingdom: None,
            confirm_close: false,
            allow_close: false,
            pending_open: None,
            pending_recovery: None,
            last_canvas: egui::Rect::NOTHING,
            text_undo_armed: false,
            recent: load_recent(),
            last_autosave: Instant::now(),
            saved_at: None,
            measure: Vec::new(),
            pointer_info: String::new(),
            fonts_installed: false,
            label_edit: None,
            rename_session: None,
            title_session: None,
            duplicate_cache: Vec::new(),
            duplicates_dismissed: false,
            draft_river: None,
            draft_edit_river: None,
            draft_route: None,
            draft_edit_route: None,
            new_river_name: String::new(),
            new_route_name: String::new(),
            new_route_group: "roads".into(),
            new_culture_name: String::new(),
            placing_culture: false,
            world_draft: None, // FG_OPEN_WORLD=1 opens it (screenshots)
            label_draft: None,
            label_mode_draft: "auto".into(),
            names_draft: None,
            view3d_on: std::env::var("FG_3D").is_ok(),
            view3d: View3d { mode: std::env::var("FG_3D").ok()
                .and_then(|v| Mode3d::from_str(&v)).unwrap_or(Mode3d::Atlas),
                ..Default::default() },
            scene3d_cache: None,
            grid3d_cache: None,
            export_job: None,
            decor_kind: crate::icons::IconKind::Dragon,
            decor_size: 44.0,
            decor_search: String::new(),
            decor_category: "All".into(),
            selected_decor: None,
            decor_resize_undo_taken: false,
            compare_on: std::env::var("FG_COMPARE").is_ok()
                || std::env::var("FG_CLIMATE").is_ok(),
            compare_slug: std::env::var("FG_COMPARE").ok()
                .filter(|v| crate::earth::region(v).is_some())
                .unwrap_or_else(|| "europe".into()),
            compare_centre: (480.0, 720.0),
            compare_are_over: false,
            compare_opacity: 0.5,
            climate_lat: 46.0,
            pending_climate_preset: None,
            fit_compare_pending: std::env::var("FG_COMPARE").is_ok(),
            modal_prev_key: None,
            modal_focus_pending: false,
        };
        match initial {
            Some(path) => app.open(path),
            None => app.load_sample(),
        }
        // Unsaved-scaffold recovery from a previous session? Only on
        // a plain launch — never interrupt an explicit file open.
        if !had_initial {
            let auto = untitled_autosave_path();
            if auto.exists() {
                app.pending_untitled_recovery = Some(auto);
                app.show_welcome = false;
            }
        }
        if std::env::var("FG_DECOR").is_ok() {
            app.tool = Tool::Decor;
            if let Some(map) = &mut app.map {
                use crate::icons::{IconKind, PlacedIcon};
                map.decor = vec![
                    PlacedIcon { id: 1, kind: IconKind::Dragon, x: 700.0, y: 980.0, size: 90.0 },
                    PlacedIcon { id: 2, kind: IconKind::Ship, x: 180.0, y: 620.0, size: 56.0 },
                    PlacedIcon { id: 3, kind: IconKind::Compass, x: 820.0, y: 180.0, size: 72.0 },
                    PlacedIcon { id: 4, kind: IconKind::Castle, x: 430.0, y: 300.0, size: 48.0 },
                ];
            }
            app.selected_decor = Some(1);
        }
        if std::env::var("FG_CLIMATE").is_ok() {
            app.view3d_on = true;
            app.view3d.mode = Mode3d::Globe;
            app.view3d.climate_zones = true;
            app.climate_lat = 0.0;
        }
        if std::env::var("FG_COAST").is_ok() {
            app.tool = Tool::Coastline;
            app.creator_guide = true;
            app.creator_shaping_done = true;
            app.show_welcome = false;
        }
        if std::env::var("FG_GERMANY_GUI").is_ok() {
            // GUI-flow proof (pass 38): same App calls the buttons
            // make — Germany-sized blank, Germany ghost, Fill outline.
            app.show_welcome = false;
            app.pending_untitled_recovery = None;
            app.blank_name = "Germany (from scratch)".into();
            let (_, _, w, h, km) = BLANK_PRESETS[1];
            app.blank_w = w; app.blank_h = h; app.blank_km = km;
            app.dirty = false;
            app.create_blank();
            app.place_reference_template("germany");
            app.fill_reference_outline();
            app.creator_guide = true;
            app.reference_scroll_pending = false;
            app.tool = Tool::Coastline;
        }
        if let Ok(slug) = std::env::var("FG_REFERENCE") {
            // Screenshot hook: ghost template over the sample.
            let slug: &'static str = match slug.as_str() {
                "belgium" => "belgium", "europe" => "europe", _ => "germany",
            };
            app.tool = Tool::Coastline;
            app.show_welcome = false;
            app.reference_scroll_pending = true;
            if let Some(map) = &app.map {
                app.reference = Some(ReferenceOverlay {
                    label: crate::earth::region(slug).map(|r| r.name.into())
                        .unwrap_or_else(|| slug.into()),
                    kind: ReferenceKind::Template(slug),
                    centre: (map.width / 2.0, map.height / 2.0),
                    width: reference_fit_width(map.width, map.height, reference_template_aspect(slug), 0.8), opacity: 0.45, visible: true,
                    move_mode: false, aspect: reference_template_aspect(slug),
                    texture: None,
                    rotation_deg: std::env::var("FG_REFERENCE_ROT").ok()
                        .and_then(|v| v.parse().ok()).unwrap_or(0.0),
                    blend: match std::env::var("FG_REFERENCE_BLEND").as_deref() {
                        Ok("multiply") => RefBlend::Multiply,
                        Ok("screen") => RefBlend::Screen, _ => RefBlend::Normal },
                    source: None,
                });
            }
        }
        if std::env::var("FG_MEASURE").is_ok() {
            app.measure = vec![(300.0, 300.0), (620.0, 520.0), (430.0, 900.0)];
            app.tool = Tool::Measure;
        }
        app
    }

    fn after_load(&mut self) {
        self.map_generation = self.map_generation.wrapping_add(1);
        self.label_edit = None;
        self.rename_session = None;
        self.reference = None; // ghost belonged to previous map
        // A newly loaded map does not own the untitled recovery file;
        // saving it must not delete another world's autosave.
        self.autosave_path = None;
        self.duplicate_cache = self.map.as_ref()
            .map(|m| m.duplicate_names()).unwrap_or_default();
        self.duplicates_dismissed = false;
        if let Some(map) = &self.map {
            self.paint_state = map.active_states().min_by(|a, b| a.name.cmp(&b.name)).map(|s| s.id).unwrap_or(0);
            self.paint_culture = map.active_cultures().next().map(|c| c.id).unwrap_or(0);
            self.paint_province = map.active_provinces().next().map(|p| p.id).unwrap_or(0);
            self.paint_biome = map.biomes.iter().find(|b| b.id != 0).map(|b| b.id).unwrap_or(1);
            if let Some(w) = map.version_warning() {
                self.status = format!("{} — {w}", self.status);
            }
            let dups = &self.duplicate_cache;
            if !dups.is_empty() {
                self.status = format!(
                    "{} — duplicate names in file: {} (flagged, not changed)",
                    self.status, dups.join(", "));
            }
        }
        self.sync_hex();
        self.undo.clear();
        self.redo.clear();
        self.dirty = false;
        self.fit_pending = true;
        self.selected_burg = None;
        self.selected_decor = None;
        self.selected_river = None;
        self.selected_route = None;
        self.terrain_cache = None; self.scene3d_cache = None; self.relief_cache = None;
        self.relief_cache = None;
        self.label_grid_cache = None;
        self.scene3d_cache = None;
        self.pending_stroke_snapshot = None;
        self.stroke_snapshot_taken = false;
        self.last_paint_pos = None;
        self.erase_province_mode = false;
        self.saved_at = None;
        self.measure.clear();
        self.draft_river = None;
        self.draft_route = None;
        self.draft_edit_river = None;
        self.draft_edit_route = None;
        self.placing_culture = false;
        self.label_draft = None;
        self.names_draft = None;
        if let Some(map) = &self.map {
            self.layers.label_style = map.label_style;
            self.layers.relief_density = map.relief_density;
            self.layers.relief_size = map.relief_size;
            self.layers.palette = std::env::var("FG_PALETTE").ok()
                .and_then(|v| v.parse::<usize>().ok())
                .filter(|&i| i < PALETTES.len()).unwrap_or(map.palette);
        }
        if let Some(map) = &self.map {
            if let Some(c) = map.cultures.iter().find(|c| c.id == self.paint_culture) {
                self.culture_hex_text = format!("#{:02x}{:02x}{:02x}", c.color[0], c.color[1], c.color[2]);
            }
        }
    }

    fn load_sample(&mut self) {
        match std::str::from_utf8(SAMPLE_ARE)
            .map_err(|e| e.to_string())
            .and_then(|t| MapData::parse(t).map_err(|e| e.to_string()))
        {
            Ok(map) => {
                self.status = format!("Sample loaded: {} — paint a border, then Save.", map.name);
                self.map = Some(map);
                self.creator_climate_prompt = false;
                self.path = None;
                self.after_load();
            }
            Err(e) => self.status = format!("sample error: {e}"),
        }
    }

    fn request_open(&mut self, target: Option<PathBuf>) {
        if self.dirty {
            self.pending_open = Some(target);
        } else {
            match target.clone() { Some(p) => self.open(p), None => self.load_sample() }
        }
    }
    fn open(&mut self, path: PathBuf) {
        // Recovery: autosave newer than the file?
        let auto = path.with_extension("autosave.map");
        let newer = match (
            std::fs::metadata(&auto).and_then(|m| m.modified()),
            std::fs::metadata(&path).and_then(|m| m.modified()),
        ) {
            (Ok(a), Ok(b)) => a > b,
            _ => false,
        };
        if newer {
            // Never silently resurrect autosaved (possibly discarded) work.
            self.pending_recovery = Some((path, auto));
            return;
        }
        let load_path = path.clone();
        let newer = false;
        match MapData::load(&load_path) {
            Ok(map) => {
                self.status = if newer {
                    format!("Recovered autosave for {} (newer than the file) — Save to keep it.", path.display())
                } else {
                    format!(
                        "{}: {} kingdoms, {} towns, {} rivers, {} routes",
                        map.name,
                        map.active_states().count(),
                        map.active_burgs().count(),
                        map.active_rivers().count(),
                        map.active_routes().count()
                    )
                };
                self.map = Some(map);
                self.creator_climate_prompt = false;
                self.path = Some(path.clone());
                self.after_load();
                self.load_decor_sidecar(&path);
                if newer {
                    mark_dirty!(self);
                }
                self.recent.retain(|p| p != &path);
                self.recent.insert(0, path);
                self.recent.truncate(8);
                let _ = std::fs::write(
                    recent_file(),
                    self.recent.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"),
                );
            }
            Err(e) => self.status = format!("error opening {}: {e}", path.display()),
        }
    }

    /// Load the FG decor sidecar for a map path, if present.
    /// Returns whether the file existed (recovery fallback must
    /// distinguish deleted-all from missing). Broken sidecar is
    /// recorded on the map and never overwritten on save.
    fn load_decor_sidecar(&mut self, map_path: &std::path::Path) -> bool {
        let side = crate::icons::sidecar_path(map_path);
        let Ok(text) = std::fs::read_to_string(&side) else { return false };
        if let Some(map) = &mut self.map {
            match crate::icons::decor_from_json(&text, map.width, map.height) {
                Ok((icons, skipped)) => {
                    let n = icons.len();
                    map.decor = icons;
                    if skipped > 0 {
                        map.decor_sidecar_error = Some(format!(
                            "{skipped} icon(s) use unknown kinds (newer FG?)"));
                    }
                    if n > 0 {
                        self.status = format!("{} · {n} decorative icon(s) from sidecar", self.status);
                    }
                }
                Err(e) => {
                    map.decor_sidecar_error = Some(e.clone());
                    self.status = format!("{} — {e} (icons not loaded, sidecar kept)", self.status);
                }
            }
        }
        true
    }
    /// Write decor sidecar beside a saved/autosaved map. Empty
    /// decor only writes when a sidecar already exists (so
    /// deleting the last icon persists instead of resurrecting).
    /// Refuses when the loaded sidecar was unreadable.
    fn write_decor_sidecar(map: &MapData, map_path: &std::path::Path) -> Result<(), String> {
        if let Some(e) = &map.decor_sidecar_error {
            return Err(format!("sidecar not overwritten ({e}); move it aside to save icons"));
        }
        let side = crate::icons::sidecar_path(map_path);
        if map.decor.is_empty() && !side.exists() { return Ok(()); }
        write_atomic(&side, crate::icons::decor_to_json(&map.name, &map.decor).as_bytes())
    }

    fn save_to(&mut self, path: PathBuf) {
        self.commit_title_session();
        let own_path = self.path.as_ref().map(|c| same_file(c, &path)).unwrap_or(false);
        if let Some(map) = &self.map {
            if let Err(e) = save_as_sidecar_guard(map, self.path.as_deref(), &path) {
                self.status = format!("Save refused: {e}");
                return;
            }
        }
        if let Some(map) = &mut self.map {
            match map.save(&path) {
                Ok(()) => {
                    map.mark_saved();
                    self.dirty = false;
                    self.path = Some(path.clone());
                    let secs = SystemTime::now()
                        .duration_since(SystemTime::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    self.saved_at = Some(format!("{:02}:{:02} UTC", (secs / 3600) % 24, (secs / 60) % 60));
                    self.status = format!("Saved {} (round-trip verified)", path.display());
                    match Self::write_decor_sidecar(map, &path) {
                        Ok(()) if !map.decor.is_empty() => {
                            self.status = format!("{} · decor sidecar {}", self.status,
                                crate::icons::sidecar_path(&path).display());
                        }
                        Ok(()) => {}
                        Err(e) => { self.dirty = true; self.status = format!("{} — decor sidecar failed: {e}", self.status); }
                    }
                    if let Some(w) = map.version_warning() {
                        self.status = format!("{} — {w}", self.status);
                    }
                    // Only clear the autosave that belongs to the
                    // file we were already editing; a Save-As
                    // target's autosave is another world's
                    // recovery file and is preserved.
                    if own_path {
                        let _ = std::fs::remove_file(crate::icons::sidecar_path(
                            &path.with_extension("autosave.map")));
                        let _ = std::fs::remove_file(path.with_extension("autosave.map"));
                    }
                    if let Some(auto) = self.autosave_path.take() {
                        let _ = std::fs::remove_file(crate::icons::sidecar_path(&auto));
                        let _ = std::fs::remove_file(auto);
                    }
                }
                Err(e) => self.status = format!("save error: {e}"),
            }
        }
    }

    /// Commit top-bar title edit: one undo entry per edit
    /// session, empty reverts to the original name.
    fn commit_title_session(&mut self) {
        let Some((original, snap)) = self.title_session.take() else { return };
        let Some(map) = &mut self.map else { return };
        if map.name.trim().is_empty() { map.name = original; return; }
        if map.name != original {
            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
            mark_dirty!(self);
        }
    }
    fn cancel_title_session(&mut self) {
        if let Some((original, _)) = self.title_session.take() {
            if let Some(map) = &mut self.map { map.name = original; }
        }
    }

    /// Commit an in-progress inspector rename before Save/Undo so
    /// the file/undo stack never races the buffer. Duplicate/empty
    /// buffers are dropped (old name kept), matching blur refusal.
    fn commit_pending_rename(&mut self) {
        let Some((kind, id, _original, buffer)) = self.rename_session.take() else { return };
        let name = buffer.trim().to_string();
        if name.is_empty() { return; }
        let Some(map) = &mut self.map else { return };
        if map.name_taken(&kind, &name, id) {
            self.status = format!("Rename refused (duplicate) — kept old name");
            return;
        }
        let snap = map.snapshot();
        let mut changed = false;
        match kind.as_str() {
            "kingdom" => if let Some(x) = map.states.iter_mut().find(|x| x.id == id) {
                if x.full_name == x.name { x.full_name = name.clone(); } else if let Some(prefix) = x.full_name.strip_suffix(&x.name.clone()) { x.full_name = format!("{prefix}{name}"); }
                changed = x.name != name; x.name = name;
            },
            "town" => if let Some(x) = map.burgs.iter_mut().find(|x| x.id == id) { changed = x.name != name; x.name = name; },
            "province" => if let Some(x) = map.provinces.iter_mut().find(|x| x.id == id) { changed = x.name != name; x.name = name; },
            "culture" => if let Some(x) = map.cultures.iter_mut().find(|x| x.id == id) { changed = x.name != name; x.name = name; },
            "river" => if let Some(x) = map.rivers.iter_mut().find(|x| x.id == id) { changed = x.name != name; x.name = name; },
            "route" => if let Some(x) = map.routes.iter_mut().find(|x| x.id == id) { changed = x.name != name; x.name = name; },
            _ => {}
        }
        if changed {
            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
            mark_dirty!(self);
            self.duplicate_cache = map.duplicate_names();
        }
    }

    fn save(&mut self) {
        self.commit_pending_rename();
        match self.path.clone() {
            Some(p) => self.save_to(p),
            None => self.save_as(),
        }
    }

    fn save_as(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Azgaar map", &["map"])
            .set_file_name(format!("{}.map", safe_file_stem(&self.map.as_ref().map(|m| m.name.clone()).unwrap_or_else(|| "map".into()))))
            .save_file()
        {
            self.save_to(p);
        }
    }

    fn open_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new().add_filter("Azgaar map", &["map"]).pick_file() {
            self.request_open(Some(p));
        }
    }

    /// Start a background export; refuses while one is running
    /// (same-target races). Work receives progress/cancel.
    fn start_export(&mut self, ctx: &egui::Context, label: String,
                    work: impl FnOnce(&ExportProgress) -> Result<String, String> + Send + 'static) {
        if self.export_job.is_some() {
            self.status = "An export is already running — cancel it first".into();
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let progress = ExportProgress {
            cancel: Default::default(),
            progress: Default::default(),
            phase: std::sync::Arc::new(std::sync::Mutex::new("starting".into())),
            ctx: ctx.clone(),
        };
        let job = ExportJob {
            label: label.clone(),
            rx,
            cancel: progress.cancel.clone(),
            progress: progress.progress.clone(),
            phase: progress.phase.clone(),
        };
        self.status = format!("Exporting {label}… (snapshot; edits now are not included)");
        self.export_job = Some(job);
        std::thread::spawn(move || {
            let result = work(&progress);
            let _ = tx.send(result);
            progress.ctx.request_repaint();
        });
    }

    /// Poll the export worker; called every frame.
    fn poll_export(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.export_job else { return };
        match job.rx.try_recv() {
            Ok(Ok(msg)) => {
                self.status = msg;
                self.export_job = None;
            }
            Ok(Err(e)) => {
                self.status = if e == "cancelled" {
                    "Export cancelled — no file written".into()
                } else {
                    format!("export error: {e}")
                };
                self.export_job = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.status = "export error: worker stopped".into();
                self.export_job = None;
            }
        }
    }

    fn export_png(&mut self, ctx: &egui::Context) {
        self.commit_pending_rename();
        let Some(map) = &self.map else { return };
        let Some(p) = rfd::FileDialog::new()
            .add_filter("PNG image", &["png"])
            .set_file_name(format!("{}-atlas.png", safe_file_stem(&map.name)))
            .save_file()
        else { return };
        // Snapshot semantics: clone now; later edits excluded.
        let (map, layers) = (map.clone(), self.layers);
        self.start_export(ctx, "atlas PNG".into(), move |prog| {
            let img = crate::render::render_image_progress(
                &map, layers, 1.5, true,
                &|frac| prog.report(frac * 0.85, "rendering atlas"))
                .ok_or_else(|| "cancelled".to_string())?;
            if !prog.report(0.88, "encoding PNG") { return Err("cancelled".into()); }
            save_image_atomic(&img, &p)?;
            if prog.cancelled() {
                // Rename already landed; report honestly.
                return Ok(format!("Exported atlas PNG {} (cancel arrived too late)", p.display()));
            }
            prog.report(1.0, "done");
            Ok(format!("Exported atlas PNG {}", p.display()))
        });
    }

    fn export_text(&mut self, ctx: &egui::Context, kind: &str) {
        self.commit_pending_rename();
        let Some(map) = &self.map else { return };
        let (ext, label) = match kind {
            "svg" => ("svg", "SVG atlas"),
            "geojson" => ("geojson", "GeoJSON"),
            _ => ("json", "JSON summary"),
        };
        // Path first, generation in the worker (was: full SVG
        // built before the dialog, paid even on cancel).
        let Some(p) = rfd::FileDialog::new().add_filter(label, &[ext])
            .set_file_name(format!("{}-atlas.{ext}", safe_file_stem(&map.name))).save_file()
        else { return };
        let (map, layers, kind) = (map.clone(), self.layers, kind.to_string());
        self.start_export(ctx, label.into(), move |prog| {
            if !prog.report(0.1, "generating") { return Err("cancelled".into()); }
            let body = match kind.as_str() {
                "svg" => map.export_svg_layers(layers),
                "geojson" => map.export_geojson(),
                _ => map.export_json(),
            };
            if !prog.report(0.85, "writing") { return Err("cancelled".into()); }
            write_atomic(&p, body.as_bytes())?;
            prog.report(1.0, "done");
            Ok(format!("Exported {label} {}", p.display()))
        });
    }

    /// Shareable bundle (pass 35): .map + decor sidecar + README
    /// in one zip, so sharing never silently drops the icons.
    fn export_bundle(&mut self, ctx: &egui::Context) {
        self.commit_pending_rename();
        let Some(map) = &self.map else { return };
        let stem = safe_file_stem(&map.name);
        let Some(p) = rfd::FileDialog::new()
            .add_filter("Map bundle (zip)", &["zip"])
            .set_file_name(format!("{stem}-bundle.zip"))
            .save_file()
        else { return };
        let map = map.clone();
        self.start_export(ctx, "map bundle".into(), move |prog| {
            if !prog.report(0.1, "saving map into bundle") {
                return Err("cancelled".into());
            }
            let (zip, icons, _stem) = crate::bundle::map_bundle(&map, &stem)?;
            if !prog.report(0.85, "writing zip") { return Err("cancelled".into()); }
            write_atomic(&p, &zip)?;
            prog.report(1.0, "done");
            Ok(if icons > 0 {
                format!("Exported bundle {} (.map + {icons} decor icon(s) in sidecar + README — share the zip, not the bare .map)", p.display())
            } else {
                format!("Exported bundle {} (.map + README; no decor icons)", p.display())
            })
        });
    }

    fn import_heightmap_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Heightmap PNG", &["png"])
            .pick_file()
        {
            match HeightmapImage::load(&p) {
                Ok(hm) => {
                    self.status = format!("Heightmap ready: {}", hm.summary());
                    self.heightmap = Some(std::sync::Arc::new(hm));
                    self.heightmap_texture = None;
                }
                Err(e) => self.status = format!("heightmap error: {e}"),
            }
        }
    }


    /// Pick a reference image (pass 36); replacing an existing
    /// ghost asks first (pass 37).
    fn import_reference_image(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Reference image", &["png", "jpg", "jpeg", "webp"])
            .pick_file() else { return };
        self.request_reference_image(ctx, path);
    }
    fn request_reference_image(&mut self, ctx: &egui::Context, path: PathBuf) {
        if self.reference.is_some() {
            self.pending_reference = Some(PendingReference::Image(path));
        } else {
            self.load_reference_image(ctx, &path);
        }
    }
    fn request_reference_template(&mut self, slug: &'static str) {
        if self.reference.is_some() {
            self.pending_reference = Some(PendingReference::Template(slug));
        } else {
            self.place_reference_template(slug);
        }
    }
    fn place_reference_template(&mut self, slug: &'static str) {
        if let Some(map) = &self.map {
            self.reference = Some(ReferenceOverlay {
                label: crate::earth::region(slug)
                    .map(|r| r.name.into()).unwrap_or_else(|| slug.into()),
                kind: ReferenceKind::Template(slug),
                centre: (map.width / 2.0, map.height / 2.0),
                width: reference_fit_width(map.width, map.height,
                    reference_template_aspect(slug), 0.8), opacity: 0.45,
                visible: true, move_mode: false,
                aspect: reference_template_aspect(slug),
                texture: None, rotation_deg: 0.0,
                blend: RefBlend::Normal, source: None,
            });
            self.reference_scroll_pending = true;
            self.creator_guide = true;
            self.tool = Tool::Coastline;
            self.status = format!(
                "{slug} ghost placed — scale/move/rotate it, paint over it, or Fill outline at picked level");
        }
    }
    /// Decode a reference image locally (EXIF orientation applied
    /// so phone photos of doodles stand upright), downscaled for
    /// the GPU; never saved/exported.
    fn load_reference_image(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        // Header check + decode limits first (critic: hostile/huge
        // image must not freeze/OOM the UI thread).
        let dims = image::ImageReader::open(path)
            .map_err(image::ImageError::from)
            .and_then(|r| r.with_guessed_format().map_err(image::ImageError::from))
            .and_then(|r| r.into_dimensions());
        match dims {
            Ok((w, h)) if w > 12_000 || h > 12_000
                || (w as u64) * (h as u64) > 60_000_000 => {
                self.status = format!(
                    "reference image too large ({w}x{h}) — resize under 12000px / 60MP");
                return;
            }
            Ok(_) => {}
            Err(e) => { self.status = format!("reference image error: {e}"); return; }
        }
        let mut reader = match image::ImageReader::open(path)
            .and_then(|r| r.with_guessed_format()) {
            Ok(r) => r,
            Err(e) => { self.status = format!("reference image error: {e}"); return; }
        };
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(12_000);
        limits.max_image_height = Some(12_000);
        limits.max_alloc = Some(256 * 1024 * 1024);
        reader.limits(limits);
        let mut decoder = match reader.into_decoder() {
            Ok(d) => d,
            Err(e) => { self.status = format!("reference image error: {e}"); return; }
        };
        use image::ImageDecoder as _;
        let orientation = decoder.orientation().ok();
        let mut img = match image::DynamicImage::from_decoder(decoder) {
            Ok(i) => i,
            Err(e) => { self.status = format!("reference image error: {e}"); return; }
        };
        if let Some(o) = orientation { img.apply_orientation(o); }
        let img = img.thumbnail(1600, 1600).to_rgba8();
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 { self.status = "reference image is empty".into(); return; }
        let source = (w as usize, h as usize, img.as_raw().clone());
        let color = egui::ColorImage::from_rgba_unmultiplied(
            [w as usize, h as usize], img.as_raw());
        let texture = ctx.load_texture("reference-tracing", color,
            egui::TextureOptions::LINEAR);
        let label = path.file_name().map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "reference image".into());
        if let Some(map) = &self.map {
            self.reference = Some(ReferenceOverlay {
                label: label.clone(), kind: ReferenceKind::Image,
                centre: (map.width / 2.0, map.height / 2.0),
                width: reference_fit_width(map.width, map.height, w as f64 / h as f64, 0.85), opacity: 0.45, visible: true,
                move_mode: false, aspect: w as f64 / h as f64,
                texture: Some(texture), rotation_deg: 0.0,
                blend: RefBlend::Normal, source: Some(source),
            });
            self.tool = Tool::Coastline;
            self.creator_guide = true;
            self.reference_scroll_pending = true;
            self.status = format!(
                "Reference '{label}' ghosted — scale/move/rotate it, then paint over it (never saved/exported)");
        }
    }
    /// Re-render the ghost texture after a blend change.
    fn refresh_reference_texture(&mut self, ctx: &egui::Context) {
        if let Some(r) = &mut self.reference {
            if let Some((w, h, src)) = &r.source {
                let pixels = blend_rgba(src, r.blend);
                let color = egui::ColorImage::from_rgba_unmultiplied([*w, *h], &pixels);
                r.texture = Some(ctx.load_texture("reference-tracing", color,
                    egui::TextureOptions::LINEAR));
            }
        }
    }

    /// Snap-fill a template ghost at the picked height level:
    /// every polygon filled via creator_fill_polygon, one undo.
    fn fill_reference_outline(&mut self) {
        let Some(r) = &self.reference else { return };
        let ReferenceKind::Template(slug) = r.kind else { return };
        let polys: Vec<Vec<(f64, f64)>> = reference_template_polys(slug, r.centre, r.width)
            .iter().map(|poly| poly.iter()
                .map(|&pt| rotate_point(pt, r.centre, r.rotation_deg)).collect()).collect();
        let level = MapData::HEIGHT_LEVELS[self.creator_level].1;
        let Some(map) = &mut self.map else { return };
        let snap = map.snapshot_full();
        let (old_land, old_towns, old_rivers, old_routes) = (
            map.land_cells(), map.active_burgs().count(),
            map.active_rivers().count(), map.active_routes().count());
        let (current, total, _) = match map.creator_fill_polygons(&polys, level) {
            Ok(v) => v,
            Err(e) => {
                self.status = format!("Fill outline refused: {e} (map unchanged)");
                return;
            }
        };
        if total == 0 {
            self.status = "Fill outline changed nothing (already at that level?)".into();
            return;
        }
        push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
        let land = current.land_cells();
        let dropped = (old_towns as i64 - current.active_burgs().count() as i64).max(0)
            + (old_rivers as i64 - current.active_rivers().count() as i64).max(0)
            + (old_routes as i64 - current.active_routes().count() as i64).max(0);
        *map = current;
        mark_dirty!(self);
        self.terrain_cache = None; self.relief_cache = None;
        self.label_grid_cache = None; self.scene3d_cache = None;
        self.grid3d_cache = None;
        if land > old_land { self.creator_climate_prompt = true; }
        self.creator_guide = true;
        let label = self.reference.as_ref().map(|r| r.label.clone())
            .unwrap_or_else(|| slug.into());
        self.status = format!(
            "Filled {label} outline to {} ({total} grid points flattened inside, {land} land cells{}{}) — land outside ghost unchanged, Undo restores",
            height_level_label(MapData::HEIGHT_LEVELS[self.creator_level].0, level),
            if dropped > 0 { format!(", {dropped} town/river/route dropped") } else { String::new() },
            if level < 20.0 { ", carved to sea" } else { "" });
    }

    fn create_scaffold(&mut self) {
        let Some(hm) = self.heightmap.clone() else { return };
        let name = hm.source_name.trim_end_matches(".png").trim_end_matches(".PNG");
        let name = if name.is_empty() { "New World" } else { name };
        match MapData::from_heightmap_aspect(&hm, name, self.scaffold_aspect) {
            Ok(map) => {
                self.status = format!("New blank world '{}' — {} land cells. Create a kingdom and paint.", map.name, map.land_cells());
                self.map = Some(map);
                self.creator_climate_prompt = false;
                self.path = None;
                self.heightmap = None;
                self.heightmap_texture = None;
                self.show_welcome = false;
                self.after_load();
                mark_dirty!(self); // unsaved scaffold
                self.tool = Tool::Kingdom;
                self.creator_guide = true;
                self.creator_shaping_done = true;
                // Immediate recovery copy: an unsaved scaffold has no
                // file for the beside-the-file autosave to sit next to.
                let auto = untitled_autosave_path();
                if auto.exists() && self.autosave_path.as_ref() != Some(&auto) {
                    // Keep the previous session's recovery aside.
                    let _ = std::fs::rename(&auto, auto.with_extension("bak.map"));
                    self.pending_untitled_recovery = None;
                }
                if let Some(map) = &self.map {
                    if map.save(&auto).is_ok() {
                        self.autosave_path = Some(auto.clone());
                        // First edits land in recovery within ~10s.
                        self.last_autosave = Instant::now() - Duration::from_secs(50);
                        self.status = format!("{} Recovery autosave on.", self.status);
                    }
                }
            }
            Err(e) => self.status = format!("scaffold error: {e}"),
        }
    }

    fn create_blank(&mut self) {
        if self.dirty && self.map.is_some() {
            self.pending_blank = true;
            self.pending_scaffold = true;
            self.show_new_blank = false;
            return;
        }
        match MapData::blank_ocean(self.blank_w as f64, self.blank_h as f64,
                                   &self.blank_name, self.blank_km as f64) {
            Ok(map) => {
                self.status = format!(
                    "Blank ocean '{}' — {:.0} × {:.0} km of water. Drag to draw your first land.",
                    map.name, map.width * map.distance_scale,
                    map.height * map.distance_scale);
                self.map = Some(map);
                self.creator_climate_prompt = false;
                self.path = None;
                self.show_welcome = false;
                self.show_new_blank = false;
                self.after_load();
                mark_dirty!(self);
                self.tool = Tool::Coastline;
                self.creator_guide = true;
                self.creator_shaping_done = false;
                if self.pending_trace {
                    self.pending_trace = false;
                    self.reference_scroll_pending = true;
                    self.status = "Blank ocean ready — pick Germany, Belgium, Europe or Import image in Trace (right panel), then paint over the ghost.".into();
                }
                self.creator_mode = CreatorMode::SetLevel;
                self.creator_level = 4;
                let auto = untitled_autosave_path();
                if auto.exists() && self.autosave_path.as_ref() != Some(&auto) {
                    let _ = std::fs::rename(&auto, auto.with_extension("bak.map"));
                    self.pending_untitled_recovery = None;
                }
                if let Some(map) = &self.map {
                    if map.save(&auto).is_ok() {
                        self.autosave_path = Some(auto);
                        self.last_autosave = Instant::now() - Duration::from_secs(50);
                    }
                }
            }
            Err(e) => self.status = format!("blank map error: {e}"),
        }
    }

    fn sync_hex(&mut self) {
        if let Some(map) = &self.map {
            if let Some(s) = map.states.iter().find(|s| s.id == self.paint_state) {
                self.hex_text = format!("#{:02x}{:02x}{:02x}", s.color[0], s.color[1], s.color[2]);
            }
        }
    }

    fn push_undo(&mut self) {
        if let Some(map) = &self.map {
            self.undo.push(map.snapshot());
            if self.undo.len() > 80 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    fn revalidate_targets(&mut self) {
        let (state_ok, first_state, prov_ok, prov_hex) = match &self.map {
            Some(map) => (
                self.paint_state != 0 && map.state_is_active(self.paint_state),
                map.active_states().next().map(|s| s.id).unwrap_or(0),
                map.province_is_active(self.paint_province),
                map.provinces.iter().find(|p| p.id == self.paint_province)
                    .map(|pr| format!("#{:02x}{:02x}{:02x}", pr.color[0], pr.color[1], pr.color[2])),
            ),
            None => return,
        };
        if !state_ok {
            self.paint_state = first_state;
            self.sync_hex();
        }
        if !prov_ok { self.paint_province = 0; }
        if let Some(hex) = prov_hex { self.province_hex_text = hex; }
    }

    fn open_world(&mut self) {
        if let Some(map) = &self.map {
            self.world_draft = Some(WorldDraft {
                settings: map.world.clone(),
                recompute_climate: false,
                recompute_biomes: false,
                crop: [25.0, 25.0, 75.0, 75.0],
                crop_scale: 2.0,
            });
        }
    }

    fn open_labels(&mut self) {
        if let Some(map) = &self.map {
            self.label_draft = Some(map.label_style);
            self.label_mode_draft = map.kingdom_label_mode.clone();
        }
    }

    fn apply_labels(&mut self) {
        let Some(draft) = self.label_draft.take() else { return };
        if let Some(map) = &mut self.map {
            let snap = map.snapshot();
            let mode = self.label_mode_draft.clone();
            let mode_changed = map.set_kingdom_label_mode(&mode);
            if map.set_label_style(draft) || mode_changed {
                push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                self.layers.label_style = map.label_style;
            self.layers.relief_density = map.relief_density;
            self.layers.relief_size = map.relief_size;
                mark_dirty!(self);
                self.status = "Label style applied — saved into the .map style record".into();
            } else {
                self.status = "Label style unchanged".into();
            }
        }
    }

    fn open_names(&mut self) {
        let mut draft = NamesDraft {
            seed: 15, kingdoms: true, towns: true, cultures: true,
            rivers: true, placeholders_only: true, proposals: Vec::new(),
        };
        if let Some(map) = &self.map {
            draft.proposals = map.propose_names(draft.seed,
                &["kingdom", "town", "culture", "river"], true);
        }
        self.names_draft = Some(draft);
    }

    fn refresh_names(&mut self) {
        if let (Some(map), Some(d)) = (&self.map, &mut self.names_draft) {
            let mut kinds: Vec<&str> = Vec::new();
            if d.kingdoms { kinds.push("kingdom"); }
            if d.towns { kinds.push("town"); }
            if d.cultures { kinds.push("culture"); }
            if d.rivers { kinds.push("river"); }
            d.proposals = map.propose_names(d.seed, &kinds, d.placeholders_only);
        }
    }

    fn apply_names(&mut self) {
        let Some(draft) = self.names_draft.take() else { return };
        if draft.proposals.is_empty() {
            self.status = "No names to apply".into();
            return;
        }
        if let Some(map) = &mut self.map {
            let snap = map.snapshot();
            let applied = map.apply_name_proposals(&draft.proposals);
            if applied > 0 {
                push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                mark_dirty!(self);
                self.duplicate_cache = map.duplicate_names();
                self.status = format!("Renamed {applied} places (undo available)");
            } else {
                self.status = "Names already changed — preview was stale, nothing applied".into();
            }
        }
    }

    fn apply_world(&mut self) {
        let Some(draft) = self.world_draft.take() else { return };
        if let Some(map) = &mut self.map {
            if !draft.settings.valid() {
                self.status = "World settings refused: check latitude/longitude ranges".into();
                self.world_draft = Some(draft);
                return;
            }
            let snap = map.snapshot();
            match map.set_world(draft.settings,
                draft.recompute_climate || draft.recompute_biomes, draft.recompute_biomes) {
                Some((changed, lo, hi)) => {
                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                    mark_dirty!(self);
                    self.terrain_cache = None; self.scene3d_cache = None; self.relief_cache = None;
                    self.status = if draft.recompute_biomes {
                        format!("World applied · temp {lo:.0}–{hi:.0}°C · {changed} biome cells re-derived")
                    } else if draft.recompute_climate {
                        format!("World applied · temperature/precipitation recomputed ({lo:.0}–{hi:.0}°C)")
                    } else {
                        "World settings saved into the map (climate arrays untouched)".into()
                    };
                }
                None => self.status = "World settings refused (out of range)".into(),
            }
        }
    }

    fn apply_transform(&mut self, t: Transform) {
        let Some(map) = &self.map else { return };
        match map.transformed(t) {
            Ok(new_map) => {
                let snap = map.snapshot_full();
                push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                self.map = Some(new_map);
                self.creator_climate_prompt = false;
                // Keep any unapplied climate draft open on the
                // transformed map instead of discarding it silently.
                mark_dirty!(self);
                self.terrain_cache = None; self.scene3d_cache = None; self.relief_cache = None;
                self.label_grid_cache = None;
                self.fit_pending = true;
                self.reference = None; // geometry changed: ghost would misalign
                self.reference = None; // geometry changed: ghost would misalign
                self.draft_river = None;
                self.draft_route = None;
                self.measure.clear();
                self.status = format!("{} done — cells/towns/kingdoms remapped exactly (undo available). Climate arrays moved with the land; recompute if the frame should drive them.", t.label());
            }
            Err(e) => self.status = format!("Transform refused: {e}"),
        }
    }

    /// Submap crop / canvas resample (pass 19). Destructive
    /// resampling like Azgaar's: new grid sampled from the old,
    /// entities outside clipped/tombstoned. Full-snapshot undo;
    /// path reset so Ctrl+S prompts Save As instead of
    /// overwriting the original file with the submap.
    fn apply_submap(&mut self, crop: Option<[f64; 4]>, scale: f64) {
        let Some(map) = &self.map else { return };
        let result = match crop {
            Some([x0, y0, x1, y1]) => map.cropped(
                map.width * x0 / 100.0, map.height * y0 / 100.0,
                map.width * x1 / 100.0, map.height * y1 / 100.0, scale),
            None => map.resampled(scale),
        };
        match result {
            Ok((new_map, report)) => {
                let snap = map.snapshot_full();
                push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                self.map = Some(new_map);
                self.creator_climate_prompt = false;
                self.path = None;
                self.world_draft = None;
                mark_dirty!(self);
                self.terrain_cache = None; self.scene3d_cache = None; self.relief_cache = None;
                self.label_grid_cache = None;
                self.fit_pending = true;
                self.draft_river = None;
                self.draft_route = None;
                self.draft_edit_river = None;
                self.draft_edit_route = None;
                self.selected_burg = None;
                self.selected_river = None;
                self.selected_route = None;
                self.label_edit = None;
                self.placing_culture = false;
                self.measure.clear();
                self.revalidate_targets();
                self.status = format!(
                    "{} done — {} (undo available). Save prompts for a new file; the original is untouched.",
                    if crop.is_some() { "Submap crop" } else { "Resample" },
                    report.summary());
            }
            Err(e) => self.status = format!("Submap refused: {e}"),
        }
    }

    fn do_undo(&mut self) {
        self.creator_climate_prompt = false;
        self.commit_title_session();
        self.commit_pending_rename();
        if let (Some(map), Some(snap)) = (&mut self.map, self.undo.pop()) {
            let redo_snap = if MapData::snapshot_is_full(&snap) { map.snapshot_full() } else { map.snapshot() };
            self.redo.push(redo_snap);
            let (ow, oh) = (map.width, map.height);
            map.restore(&snap);
            self.layers.label_style = map.label_style;
            self.layers.relief_density = map.relief_density;
            self.layers.relief_size = map.relief_size;
            self.layers.palette = map.palette;
            if (map.width, map.height) != (ow, oh) { self.fit_pending = true; }
            self.terrain_cache = None; self.scene3d_cache = None; self.relief_cache = None;
            self.label_grid_cache = None;
            mark_dirty!(self);
            self.status = "Undo".into();
            self.revalidate_targets();
        }
    }

    fn do_redo(&mut self) {
        self.creator_climate_prompt = false;
        self.commit_title_session();
        self.commit_pending_rename();
        if let (Some(map), Some(snap)) = (&mut self.map, self.redo.pop()) {
            let undo_snap = if MapData::snapshot_is_full(&snap) { map.snapshot_full() } else { map.snapshot() };
            self.undo.push(undo_snap);
            let (ow, oh) = (map.width, map.height);
            map.restore(&snap);
            self.layers.label_style = map.label_style;
            self.layers.relief_density = map.relief_density;
            self.layers.relief_size = map.relief_size;
            self.layers.palette = map.palette;
            if (map.width, map.height) != (ow, oh) { self.fit_pending = true; }
            self.terrain_cache = None; self.scene3d_cache = None; self.relief_cache = None;
            self.label_grid_cache = None;
            mark_dirty!(self);
            self.status = "Redo".into();
            self.revalidate_targets();
        }
    }

    fn apply_preset(&mut self, preset: Preset) {
        self.preset = preset;
        let alpha = self.layers.kingdom_alpha;
        let label_style = self.layers.label_style;
        let (rd, rs) = (self.layers.relief_density, self.layers.relief_size);
        let pal = self.layers.palette;
        let l = &mut self.layers;
        *l = Layers { labels: true, towns: true, kingdom_alpha: alpha,
                      label_style, relief_density: rd, relief_size: rs, palette: pal,
                      ..Layers::default() };
        match preset {
            Preset::Political => {}
            Preset::Physical => {
                l.kingdoms = false;
                l.borders = false;
                l.routes = false;
            }
            Preset::Height => {
                l.relief = false;
                l.contours = true;
                l.kingdoms = false;
                l.borders = false;
                l.routes = false;
                l.towns = false;
            }
            Preset::Culture => {
                l.cultures = true;
                l.kingdoms = false;
            }
            Preset::Land => {
                l.kingdoms = false;
                l.borders = false;
                l.rivers = false;
                l.routes = false;
                l.towns = false;
                l.labels = false;
            }
            Preset::Custom => {}
        }
    }

    fn jump_to(&mut self, x: f64, y: f64, canvas: egui::Rect) {
        self.zoom = self.zoom.max(0.9);
        self.offset = Vec2::new(
            canvas.width() / 2.0 - x as f32 * self.zoom,
            canvas.height() / 2.0 - y as f32 * self.zoom,
        );
    }
}

fn push_snapshot_raw(undo: &mut Vec<Snapshot>, redo: &mut Vec<Snapshot>, snap: Snapshot) {
    undo.push(snap);
    if undo.len() > 80 { undo.remove(0); }
    // Full-map (transform) snapshots clone every record; cap them
    // by count so repeated flips can't hold hundreds of MB.
    while undo.iter().filter(|s| MapData::snapshot_is_full(s)).count() > 12 {
        if let Some(i) = undo.iter().position(|s| MapData::snapshot_is_full(s)) {
            undo.remove(i);
        } else { break; }
    }
    redo.clear();
}
fn push_snapshot(undo: &mut Vec<Snapshot>, redo: &mut Vec<Snapshot>, map: &MapData) {
    push_snapshot_raw(undo, redo, map.snapshot());
}
fn point_segment_dist2(p: (f64,f64), a: (f64,f64), b: (f64,f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2 } else { 0.0 }.clamp(0.0, 1.0);
    (p.0 - (a.0 + t * dx)).powi(2) + (p.1 - (a.1 + t * dy)).powi(2)
}
fn c32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn theme(ctx: &egui::Context) {
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = PANEL;
    style.visuals.window_fill = PANEL;
    style.visuals.override_text_color = Some(TEXT);
    for w in [&mut style.visuals.widgets.inactive, &mut style.visuals.widgets.hovered,
              &mut style.visuals.widgets.active, &mut style.visuals.widgets.open] {
        w.corner_radius = CornerRadius::same(6);
        w.bg_stroke = Stroke::new(1.0, BORDER);
    }
    style.visuals.widgets.inactive.bg_fill = CARD2;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.5, MUTED);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT);
    style.visuals.widgets.hovered.bg_fill = BORDER;
    style.visuals.widgets.active.bg_fill = ACTIVE_BG;
    style.visuals.extreme_bg_color = CHROME;
    style.visuals.faint_bg_color = CARD2;
    style.visuals.window_corner_radius = CornerRadius::same(8);
    style.visuals.menu_corner_radius = CornerRadius::same(6);
    style.visuals.selection.bg_fill = ACTIVE_BG;
    style.visuals.selection.stroke.color = MUTED;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.interact_size.y = 28.0;
    for (id, size) in [(egui::TextStyle::Small, 12.0), (egui::TextStyle::Body, 13.0),
                       (egui::TextStyle::Button, 13.0), (egui::TextStyle::Heading, 18.0)] {
        style.text_styles.insert(id, egui::FontId::proportional(size));
    }
    ctx.set_style_of(egui::Theme::Dark, style);
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "cinzel".to_owned(),
        egui::FontData::from_static(CINZEL).into(),
    );
    fonts.families.insert(egui::FontFamily::Name("cinzel".into()), vec!["cinzel".to_owned()]);
    fonts.font_data.insert("garamond".to_owned(), egui::FontData::from_static(GARAMOND).into());
    fonts.families.insert(egui::FontFamily::Name("garamond".into()), vec!["garamond".to_owned()]);
    ctx.set_fonts(fonts);
}

/// Docked flat surface: no radius, no shadow, hairline only.
fn card() -> egui::Frame {
    egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::same(12))
}
fn panel_frame() -> egui::Frame {
    egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::ZERO)
}
fn gradient_strip(ui: &mut egui::Ui, width: f32) {
    // Subtraction: a single hairline, not a gradient.
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, BORDER);
}
/// Neutral action button. `active` = muted tint + accent text,
/// never gold fill (gold is reserved for the primary action).
fn pill(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let btn = egui::Button::new(egui::RichText::new(label).size(13.0)
            .color(TEXT))
        .corner_radius(CornerRadius::same(6))
        .fill(if active { ACTIVE_BG } else { CARD2 })
        .stroke(Stroke::new(1.0, BORDER));
    ui.add(btn)
}
/// THE primary action (Save / modal CTA): the only gold fill.
/// While a modal is open its CTA is the one primary, so Save dims
/// to a neutral button instead of competing in gold.
fn primary(ui: &mut egui::Ui, label: &str) -> egui::Response {
    primary_maybe(ui, label, true)
}
fn primary_maybe(ui: &mut egui::Ui, label: &str, gold: bool) -> egui::Response {
    if gold {
        ui.add(egui::Button::new(egui::RichText::new(label).size(13.0).strong().color(Color32::BLACK))
            .corner_radius(CornerRadius::same(6)).fill(ACCENT).stroke(Stroke::NONE))
    } else {
        ui.add(egui::Button::new(egui::RichText::new(label).size(13.0).color(MUTED))
            .corner_radius(CornerRadius::same(6)).fill(CARD2).stroke(Stroke::NONE))
    }
}
/// Modal dialog via egui::Modal (pass 22): backdrop blocks
/// pointer input and egui limits Tab focus to the top modal
/// layer, so focus cannot escape into the chrome. Esc stays
/// single-owner: the hand-ordered chain in ui() handles it and
/// ModalResponse::should_close() is never called — backdrop
/// clicks therefore do NOT dismiss (wrong for unsaved-changes,
/// delete and draft dialogs).
fn modal<R>(ctx: &egui::Context, id: &'static str, title: &str,
            content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let frame = egui::Frame::new().fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(16));
    egui::Modal::new(egui::Id::unique(id))
        .backdrop_color(Color32::from_black_alpha(110))
        .frame(frame)
        .show(ctx, |ui| {
            if !title.is_empty() {
                ui.label(egui::RichText::new(title).strong().size(15.0));
                ui.add_space(8.0);
            }
            content(ui)
        })
        .inner
}
/// Primary button that takes initial focus on the modal's
/// opening frame only (`focus` true for exactly one frame).
fn primary_focus(ui: &mut egui::Ui, label: &str, focus: bool) -> egui::Response {
    let resp = primary(ui, label);
    if focus { resp.request_focus(); }
    resp
}
fn button_focus(ui: &mut egui::Ui, label: &str, focus: bool) -> egui::Response {
    let resp = ui.button(label);
    if focus { resp.request_focus(); }
    resp
}

fn section(ui: &mut egui::Ui, label: &str) {
    ui.add_space(16.0);
    ui.label(egui::RichText::new(label).color(MUTED).size(12.0).strong());
    ui.add_space(4.0);
}

const SWATCHES: [[u8;3]; 12] = [
    [0xC2,0xA5,0xCF],[0x8F,0xC8,0x9B],[0xE0,0xB0,0x7A],[0x7A,0xB5,0xD6],
    [0xD6,0x7A,0x9B],[0xE6,0xCD,0x9B],[0xAA,0xC3,0x78],[0xC3,0x73,0x3C],
    [0x5B,0x8C,0x5A],[0x4A,0x6F,0xA5],[0xB0,0x3A,0x3A],[0x8A,0x7D,0x6B],
];
/// Clickable colour swatches; returns chosen colour.
fn swatches(ui: &mut egui::Ui, current: [u8;3]) -> Option<[u8;3]> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for c in SWATCHES {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
            ui.painter().rect_filled(rect, 4.0, c32(c));
            if c == current {
                ui.painter().rect_stroke(rect, 4.0, Stroke::new(2.0, TEXT), egui::StrokeKind::Outside);
            }
            resp.widget_info(|| egui::WidgetInfo::selected(
                egui::accesskit::Role::Button, true, c == current,
                format!("Colour #{:02x}{:02x}{:02x}", c[0], c[1], c[2])));
            if resp.has_focus() {
                ui.painter().rect_stroke(rect, 4.0,
                    Stroke::new(2.0, ACCENT), egui::StrokeKind::Outside);
            }
            let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if resp.on_hover_text(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])).clicked() || enter {
                picked = Some(c);
            }
        }
    });
    picked
}

enum RenameOutcome { Unchanged, Accepted(String), Duplicate(String), Cancelled }
/// Inspector rename field: commit-on-blur/Enter, never per-keystroke
/// (the map, search and labels keep the old name while typing).
/// Buffer+original live in egui temp data keyed by (kind, id), so
/// switching directly between fields commits the first and never
/// kills the second. A colliding name (towns: same kingdom) is
/// refused and the original restored. Esc cancels.
/// Returns (gained_focus, outcome).
fn rename_field(ui: &mut egui::Ui, map: &MapData, kind: &str, id: u32, current: &str,
                session: &mut Option<(String, u32, String, String)>)
    -> (bool, RenameOutcome) {
    let key = egui::Id::unique(("rename-buffer", kind, id));
    let stored: Option<(String, String)> = ui.ctx().data(|d| d.get_temp(key));
    let (original, mut buffer) = stored.unwrap_or_else(|| (current.to_string(), current.to_string()));
    let resp = ui.text_edit_singleline(&mut buffer);
    if resp.gained_focus() {
        ui.ctx().data_mut(|d| d.insert_temp(key, (current.to_string(), buffer.clone())));
        *session = Some((kind.to_string(), id, current.to_string(), buffer.clone()));
    } else if resp.has_focus() {
        ui.ctx().data_mut(|d| d.insert_temp(key, (original.clone(), buffer.clone())));
        *session = Some((kind.to_string(), id, original.clone(), buffer.clone()));
    }
    if !resp.lost_focus() {
        return (resp.gained_focus(), RenameOutcome::Unchanged);
    }
    // Blur or Enter: commit point. Clear only OUR stored buffer and
    // only a session that matches this field.
    ui.ctx().data_mut(|d| d.remove::<(String, String)>(key));
    if session.as_ref().map(|(k, i, _, _)| k == kind && *i == id).unwrap_or(false) {
        *session = None;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        return (false, RenameOutcome::Cancelled);
    }
    let name = buffer.trim().to_string();
    if name == current.trim() {
        // Already committed externally (Save/Undo clicked while
        // editing): do not commit twice.
        (false, RenameOutcome::Unchanged)
    } else if name == original.trim() {
        (false, RenameOutcome::Unchanged)
    } else if name.is_empty() || map.name_taken(kind, &name, id) {
        (false, RenameOutcome::Duplicate(original))
    } else {
        (false, RenameOutcome::Accepted(name))
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ui_inner(ui);
    }
}

impl App {
    /// Whole UI, Frame-free so synthetic keyboard/modal tests can
    /// drive it through egui::Context::run_ui (pass 23).
    fn ui_inner(&mut self, ui: &mut egui::Ui) {
        theme(ui.ctx());
        if !self.fonts_installed {
            install_fonts(ui.ctx());
            self.fonts_installed = true;
        }
        let ctx = ui.ctx().clone();
        self.poll_export(&ctx);

        // Any modal blocks input to everything beneath it: pointer
        // via the scrim below, keyboard (incl. Ctrl+S) gated here,
        // drag & drop ignored. Esc still cancels the topmost modal.
        {
            static HOOKS: std::sync::Once = std::sync::Once::new();
            let mut open_hook = false;
            HOOKS.call_once(|| open_hook = true);
            if open_hook && self.map.is_some() {
                if let Ok(img) = std::env::var("FG_REFERENCE_IMAGE") {
                    self.show_welcome = false;
                    self.load_reference_image(&ctx, std::path::Path::new(&img));
                    if let Some(r) = &mut self.reference {
                        r.rotation_deg = std::env::var("FG_REFERENCE_ROT").ok()
                            .and_then(|v| v.parse().ok()).unwrap_or(0.0);
                        r.blend = match std::env::var("FG_REFERENCE_BLEND").as_deref() {
                            Ok("multiply") => RefBlend::Multiply,
                            Ok("screen") => RefBlend::Screen, _ => RefBlend::Normal };
                    }
                    self.refresh_reference_texture(&ctx);
                }
                if std::env::var_os("FG_OPEN_NAMES").is_some() {
                    self.show_welcome = false;
                    self.open_names();
                } else if std::env::var_os("FG_OPEN_LABELS").is_some() {
                    self.show_welcome = false;
                    self.open_labels();
                }
            }
        }
        if std::env::var_os("FG_OPEN_WORLD").is_some() && self.world_draft.is_none()
            && self.map.is_some() {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| {});
            // Screenshot hook: open once at startup.
            if self.undo.is_empty() && !self.dirty { self.show_welcome = false; self.open_world(); }
        }
        let modal_open = self.show_welcome || self.show_new_blank || self.heightmap.is_some()
            || self.confirm_close || self.pending_open.is_some()
            || self.pending_scaffold || self.confirm_delete_kingdom.is_some() || self.pending_reference.is_some()
            || self.pending_recovery.is_some() || self.pending_untitled_recovery.is_some()
            || self.world_draft.is_some()
            || self.label_draft.is_some()
            || self.names_draft.is_some()
            || self.show_help;
        // Drag & drop .map
        let dropped: Vec<PathBuf> = if modal_open { Vec::new() } else { ctx.input(|i| {
            i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect()
        }) };
        if let Some(p) = dropped.into_iter().next() {
            let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if ["jpg", "jpeg", "webp"].contains(&ext.as_str())
                || (ext == "png" && self.tool == Tool::Coastline) {
                // Image dropped on the creator: trace it (pass 37).
                // PNG elsewhere keeps the heightmap-import meaning.
                self.request_reference_image(&ctx, p);
            } else if ext == "png" {
                match HeightmapImage::load(&p) {
                    Ok(hm) => { self.heightmap = Some(std::sync::Arc::new(hm)); self.heightmap_texture = None; }
                    Err(e) => self.status = format!("heightmap error: {e}"),
                }
            } else {
                self.request_open(Some(p));
            }
        }

        // Autosave every 60s when dirty.
        if self.dirty && self.last_autosave.elapsed() > Duration::from_secs(60) {
            self.last_autosave = Instant::now();
            let target = self.path.as_ref().map(|p| p.with_extension("autosave.map"))
                .or_else(|| self.autosave_path.clone());
            if let (Some(map), Some(auto)) = (&self.map, target) {
                if map.save(&auto).is_ok() {
                    let _ = Self::write_decor_sidecar(map, &auto);
                    self.status = format!("Autosaved recovery copy {}", auto.display());
                }
            }
        }

        // Dirty-close guard.
        if ctx.input(|i| i.viewport().close_requested()) && self.export_job.is_some()
            && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.status = "Export running — cancel it before closing".into();
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // Don't stack the close dialog (second gold CTA) over
            // another modal; Esc/close that first, then close again.
            if !modal_open { self.confirm_close = true; }
        }

        // Shortcuts: inactive only while a text field wants the
        // keyboard (pass 21 — was: any focused widget, so Tab
        // focus-navigation killed every shortcut incl. Tab itself).
        let typing = ctx.egui_wants_keyboard_input();
        let keys = ctx.input(|i| {
            (
                i.modifiers.command && i.key_pressed(egui::Key::Z) && !i.modifiers.shift,
                i.modifiers.command && (i.key_pressed(egui::Key::Y) || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
                i.modifiers.command && i.key_pressed(egui::Key::S) && !i.modifiers.shift,
                i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::S),
                i.modifiers.command && !i.modifiers.shift && !i.modifiers.alt && i.key_pressed(egui::Key::O),
                i.modifiers.command && !i.modifiers.shift && !i.modifiers.alt && i.key_pressed(egui::Key::E),
                i.modifiers.command && !i.modifiers.shift && !i.modifiers.alt && i.key_pressed(egui::Key::K),
                i.modifiers.command && !i.modifiers.alt && i.key_pressed(egui::Key::Num0),
                i.key_pressed(egui::Key::Escape),
                // Chrome toggle moved off Tab (focus navigation).
                i.key_pressed(egui::Key::F11)
                    || (i.modifiers.command && i.key_pressed(egui::Key::Backslash)),
                i.modifiers.command && !i.modifiers.alt && i.key_pressed(egui::Key::Q),
                i.modifiers.command && !i.modifiers.shift && !i.modifiers.alt
                    && i.key_pressed(egui::Key::N),
            )
        });
        if keys.0 && !typing && !modal_open { self.do_undo(); }
        if keys.1 && !typing && !modal_open { self.do_redo(); }
        if keys.2 && !modal_open { self.save(); }
        if keys.3 && !typing && !modal_open { self.save_as(); }
        if keys.4 && !typing && !modal_open { self.open_dialog(); }
        if keys.5 && !typing && !modal_open { self.export_png(&ctx); }
        if keys.6 && !typing && !modal_open { self.search_focus = true; }
        if keys.7 && !typing && !modal_open { self.fit_pending = true; }
        if keys.8 {
            // Esc stacking: exactly ONE layer per press, topmost
            // first — rename session, inline label edit, help,
            // dialogs (innermost first), welcome, then transient
            // measure/search. Was: one Esc cancelled everything.
            if self.rename_session.is_some() && ctx.memory(|m| m.focused().is_none()) {
                // Stale session (inspector section switched before
                // blur-commit): drop it, never revert a later rename.
                self.rename_session = None;
                self.status = "Rename cancelled".into();
            } else if let Some((kind, id, original, _buffer)) = self.rename_session.take() {
                if let Some(map) = &mut self.map {
                    match kind.as_str() {
                        "kingdom" => if let Some(x) = map.states.iter_mut().find(|x| x.id == id) { x.name = original; },
                        "town" => if let Some(x) = map.burgs.iter_mut().find(|x| x.id == id) { x.name = original; },
                        "province" => if let Some(x) = map.provinces.iter_mut().find(|x| x.id == id) { x.name = original; },
                        "culture" => if let Some(x) = map.cultures.iter_mut().find(|x| x.id == id) { x.name = original; },
                        "river" => if let Some(x) = map.rivers.iter_mut().find(|x| x.id == id) { x.name = original; },
                        "route" => if let Some(x) = map.routes.iter_mut().find(|x| x.id == id) { x.name = original; },
                        _ => {}
                    }
                    self.duplicate_cache = map.duplicate_names();
                }
                self.status = "Rename cancelled".into();
                if let Some(id) = ctx.memory(|m| m.focused()) {
                    ctx.memory_mut(|m| m.surrender_focus(id));
                }
            } else if self.label_edit.is_some() {
                self.label_edit = None;
                self.status = "Rename cancelled".into();
                if let Some(id) = ctx.memory(|m| m.focused()) {
                    ctx.memory_mut(|m| m.surrender_focus(id));
                }
            } else if self.names_draft.is_some() {
                self.names_draft = None;
                self.status = "Name generator cancelled".into();
            } else if self.label_draft.is_some() {
                self.label_draft = None;
                self.status = "Label style cancelled".into();
            } else if self.world_draft.is_some() {
                self.world_draft = None;
                self.status = "World settings cancelled".into();
            } else if !self.coast_stroke.is_empty() {
                self.coast_stroke.clear();
                self.status = "Coastline stroke cancelled".into();
            } else if self.show_new_blank {
                self.show_new_blank = false;
            } else if self.show_help {
                self.show_help = false;
            } else if self.heightmap.is_some() && !self.pending_scaffold {
                self.heightmap = None;
                self.heightmap_texture = None;
                self.status = "Heightmap import cancelled".into();
            } else if self.pending_reference.is_some() {
                self.pending_reference = None;
                self.status = "Reference kept".into();
            } else if self.confirm_delete_kingdom.is_some() {
                self.confirm_delete_kingdom = None;
            } else if self.pending_open.is_some() {
                self.pending_open = None;
                self.status = "Open cancelled".into();
            } else if self.pending_scaffold {
                self.pending_scaffold = false;
            } else if self.pending_recovery.is_some() {
                self.pending_recovery = None;
                self.status = "Open cancelled — recovery copy kept".into();
            } else if self.pending_untitled_recovery.is_some() {
                self.pending_untitled_recovery = None;
                self.status = "Recovery kept aside — creating a new world will back it up".into();
            } else if self.confirm_close {
                self.confirm_close = false;
            } else if self.show_welcome {
                self.show_welcome = false;
            } else if !self.search.is_empty() {
                self.search.clear();
                if let Some(id) = ctx.memory(|m| m.focused()) {
                    ctx.memory_mut(|m| m.surrender_focus(id));
                }
            } else if self.draft_river.is_some() || self.draft_route.is_some() || self.placing_culture {
                self.draft_river = None;
                self.draft_route = None;
                self.draft_edit_river = None;
                self.draft_edit_route = None;
                self.placing_culture = false;
                self.status = "Draft cancelled".into();
            } else if !self.measure.is_empty() {
                self.measure.clear();
            }
        }
        if keys.9 && !typing && !modal_open {
            self.show_chrome = !self.show_chrome;
        }
        if keys.10 && !typing && !modal_open {
            if self.export_job.is_some() {
                self.status = "Export running — cancel it before quitting".into();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if keys.11 && !typing && !modal_open {
            self.import_heightmap_dialog();
        }
        // ? / F1 toggles help even while help is open (modal gate
        // used to make ? unable to close its own window).
        // While help is open the modal trap means no text field
        // can receive the ?, even though the focused Close button
        // makes egui_wants_keyboard_input true (synthetic test).
        if (!typing || self.show_help) && ctx.input(|i| !i.modifiers.command && !i.modifiers.alt
            && (i.key_pressed(egui::Key::Questionmark) || i.key_pressed(egui::Key::F1))) {
            if self.show_help || !modal_open { self.show_help = !self.show_help; }
        }
        if !typing && !modal_open {
            let tool_key = ctx.input(|i| {
                if i.modifiers.command || i.modifiers.alt || i.modifiers.shift {
                    return None;
                }
                [
                    (egui::Key::V, Tool::Select),
                    (egui::Key::B, Tool::Kingdom),
                    (egui::Key::C, Tool::Culture),
                    (egui::Key::H, Tool::Height),
                    (egui::Key::T, Tool::Towns),
                    (egui::Key::F, Tool::Fill),
                    (egui::Key::I, Tool::Eyedropper),
                    (egui::Key::M, Tool::Measure),
                    (egui::Key::L, Tool::Label),
                    (egui::Key::R, Tool::River),
                    (egui::Key::U, Tool::Route),
                    (egui::Key::P, Tool::Province),
                    (egui::Key::E, Tool::Biome),
                    (egui::Key::G, Tool::Decor),
                    (egui::Key::K, Tool::Coastline),
                ]
                .into_iter()
                .find(|(k, _)| i.key_pressed(*k))
                .map(|(_, t)| t)
            });
            if let Some(t) = tool_key {
                self.tool = t;
            }
            if self.tool == Tool::Decor && self.selected_decor.is_some()
                && ctx.input(|i| i.key_pressed(egui::Key::Delete)
                    || i.key_pressed(egui::Key::Backspace))
            {
                if let Some(map) = &mut self.map {
                    let snap = map.snapshot();
                    let before = map.decor.len();
                    map.decor.retain(|i| Some(i.id) != self.selected_decor);
                    if map.decor.len() != before {
                        push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                        mark_dirty!(self);
                        self.selected_decor = None;
                        self.status = "Decor icon deleted — sidecar written on Save".into();
                    }
                }
            }
            let (smaller, bigger, preset_key) = ctx.input(|i| {
                if i.modifiers.command || i.modifiers.alt || i.modifiers.shift {
                    return (false, false, None);
                }
                (
                    i.key_pressed(egui::Key::OpenBracket),
                    i.key_pressed(egui::Key::CloseBracket),
                    [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5]
                        .into_iter()
                        .position(|k| i.key_pressed(k)),
                )
            });
            if smaller { self.brush = (self.brush * 0.8).clamp(4.0, 140.0); }
            if bigger { self.brush = (self.brush * 1.25).clamp(4.0, 140.0); }
            if let Some(idx) = preset_key {
                self.apply_preset([Preset::Political, Preset::Physical, Preset::Height, Preset::Culture, Preset::Land][idx]);
            }
            // Keyboard canvas navigation (accessibility): arrows
            // pan (Shift = faster, handled above guard so read
            // separately), +/- zoom about centre, Home fits,
            // D toggles 3D.
            let nav = ctx.input(|i| {
                if i.modifiers.command || i.modifiers.alt { return (Vec2::ZERO, 1.0f32, false, false); }
                let step = if i.modifiers.shift { 160.0 } else { 48.0 };
                let mut pan = Vec2::ZERO;
                if i.key_pressed(egui::Key::ArrowLeft) { pan.x += step; }
                if i.key_pressed(egui::Key::ArrowRight) { pan.x -= step; }
                if i.key_pressed(egui::Key::ArrowUp) { pan.y += step; }
                if i.key_pressed(egui::Key::ArrowDown) { pan.y -= step; }
                let zoom = if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                    1.2
                } else if i.key_pressed(egui::Key::Minus) { 1.0 / 1.2 } else { 1.0 };
                (pan, zoom, i.key_pressed(egui::Key::Home),
                 !i.modifiers.shift && i.key_pressed(egui::Key::D))
            });
            let nudge_ghost = !self.view3d_on && self.tool == Tool::Coastline
                && self.reference.as_ref().map(|r| r.visible).unwrap_or(false)
                && !typing;
            if nudge_ghost && nav.0 != Vec2::ZERO {
                // nav pan is screen-space inverted; ghost moves with
                // the arrow direction in map coords.
                let shift = ctx.input(|i| i.modifiers.shift);
                let (dx, dy) = reference_nudge(
                    nav.0.x > 0.0, nav.0.x < 0.0, nav.0.y > 0.0, nav.0.y < 0.0, shift);
                if let Some(r) = &mut self.reference {
                    r.centre.0 += dx; r.centre.1 += dy;
                }
                self.status = "Ghost nudged (arrows; Shift = coarse)".into();
            } else if self.view3d_on {
                if nav.0 != Vec2::ZERO {
                    self.view3d.yaw -= nav.0.x as f64 * 0.002;
                    self.view3d.pitch = (self.view3d.pitch - nav.0.y as f64 * 0.002).clamp(0.05, 1.45);
                }
                if nav.1 != 1.0 {
                    self.view3d.zoom = (self.view3d.zoom * nav.1 as f64).clamp(0.2, 8.0);
                }
            } else {
                self.offset += nav.0;
                if nav.1 != 1.0 {
                    let centre = self.last_canvas.center() - self.last_canvas.min;
                    let rel = centre - self.offset;
                    self.zoom = (self.zoom * nav.1).clamp(0.05, 6.0);
                    self.offset = centre - rel * nav.1;
                }
            }
            if nav.2 { self.fit_pending = true; }
            if nav.3 { self.view3d_on = !self.view3d_on; }
        }

        // Title reflects dirty state.
        let title = match &self.map {
            Some(m) => format!("{}{} — FantasyGenerator", m.name, if self.dirty { " •" } else { "" }),
            None => "FantasyGenerator".into(),
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));

        let mut canvas_rect = egui::Rect::NOTHING;

        if self.show_chrome {
            // ---- Top bar ----
            egui::Panel::top("top").exact_size(48.0).frame(panel_frame()).show(ui, |ui| { card().show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.menu_button("Menu", |ui| {
                        if ui.button(&format!("Open .map…  ({MOD}+O)")).clicked() { self.open_dialog(); ui.close(); }
                        if ui.button("Open ARE sample").clicked() { self.request_open(None); ui.close(); }
                        if ui.button(&format!("Save  ({MOD}+S)")).clicked() { self.save(); ui.close(); }
                        if ui.button(&format!("Save as…  ({MOD}+Shift+S)")).clicked() { self.save_as(); ui.close(); }
                        if ui.button(&format!("Export atlas PNG  ({MOD}+E)")).clicked() { self.export_png(&ctx); ui.close(); }
                        if ui.button("Export atlas SVG…").clicked() { self.export_text(&ctx, "svg"); ui.close(); }
                        if ui.button("Export GeoJSON…").clicked() { self.export_text(&ctx, "geojson"); ui.close(); }
                        if ui.button("Export JSON summary…").clicked() { self.export_text(&ctx, "json"); ui.close(); }
                        if ui.button("Export map bundle (.zip: .map + decor)…").clicked() { self.export_bundle(&ctx); ui.close(); }
                        if ui.button("New blank ocean map…").clicked() { self.show_new_blank = true; ui.close(); }
                        if ui.button("Import heightmap PNG…").clicked() { self.import_heightmap_dialog(); ui.close(); }
                        if ui.button("New map from heightmap…").clicked() { self.import_heightmap_dialog(); ui.close(); }
                        if ui.button("World climate & coordinates…").clicked() { self.open_world(); ui.close(); }
                        if ui.button("Label style…").clicked() { self.open_labels(); ui.close(); }
                        if ui.button("Generate names…").clicked() { self.open_names(); ui.close(); }
                        if ui.button("Welcome / sample card").clicked() { self.show_welcome = true; ui.close(); }
                        if !self.recent.is_empty() {
                            ui.separator();
                            ui.label(egui::RichText::new("RECENT").color(MUTED).small());
                            for p in self.recent.clone() {
                                if ui.button(p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).clicked() {
                                    self.request_open(Some(p));
                                    ui.close();
                                }
                            }
                        }
                    });
                    // Editable map title (saved into the .map lore name
                    // via settings rewrite on save is pending; edits
                    // mark dirty and show in window title/atlas).
                    if self.map.is_some() {
                        // Buffer is map.name itself; snapshot on
                        // focus, one undo entry on commit
                        // (blur/Enter), Esc/empty reverts.
                        let mut resp_opt = None;
                        if let Some(map) = &mut self.map {
                            resp_opt = Some(ui.add(egui::TextEdit::singleline(&mut map.name)
                                .desired_width(if ui.ctx().content_rect().width() < 1020.0 { 64.0 } else { 96.0 }).font(egui::FontId::proportional(15.0))));
                        }
                        if let Some(resp) = resp_opt {
                            if resp.gained_focus() && self.title_session.is_none() {
                                if let Some(map) = &self.map {
                                    self.title_session =
                                        Some((map.name.clone(), map.snapshot()));
                                }
                            }
                            if resp.changed() { mark_dirty!(self); }
                            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                            if esc && resp.has_focus() {
                                self.cancel_title_session();
                                resp.surrender_focus();
                            } else if resp.lost_focus() {
                                self.commit_title_session();
                            }
                        }
                    }
                    if self.dirty {
                        ui.label(egui::RichText::new("●").color(MUTED).size(12.0))
                            .on_hover_text("Unsaved changes");
                    } else if let Some(t) = &self.saved_at {
                        ui.label(egui::RichText::new(format!("saved {t}")).color(MUTED).size(12.0));
                    }
                    ui.separator();
                    // Narrow window: presets collapse to a menu so Save
                    // never clips off the right edge (900px check).
                    let narrow = ui.ctx().content_rect().width() < 1020.0;
                    if narrow {
                        ui.menu_button("View", |ui| {
                            for (preset, label) in [
                                (Preset::Political, "Political"),
                                (Preset::Physical, "Physical"),
                                (Preset::Height, "Height"),
                                (Preset::Culture, "Culture"),
                                (Preset::Land, "Land"),
                            ] {
                                if ui.selectable_label(self.preset == preset, label).clicked() {
                                    self.apply_preset(preset);
                                    ui.close();
                                }
                            }
                        });
                    }
                    if !narrow {
                        // Compact segmented switch, one surface.
                        egui::Frame::new().fill(CARD2).corner_radius(CornerRadius::same(6))
                            .inner_margin(egui::Margin::same(2)).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                for (preset, label) in [
                                    (Preset::Political, "Political"),
                                    (Preset::Physical, "Physical"),
                                    (Preset::Height, "Height"),
                                    (Preset::Culture, "Culture"),
                                    (Preset::Land, "Land"),
                                ] {
                                    let active = self.preset == preset;
                                    let btn = egui::Button::new(egui::RichText::new(label).size(12.0)
                                            .color(if active { TEXT } else { MUTED }))
                                        .corner_radius(CornerRadius::same(4))
                                        .fill(if active { ACTIVE_BG } else { Color32::TRANSPARENT })
                                        .stroke(Stroke::NONE);
                                    if ui.add(btn).clicked() { self.apply_preset(preset); }
                                }
                                if self.preset == Preset::Custom {
                                    ui.label(egui::RichText::new("Custom").size(12.0).color(TEXT));
                                }
                            });
                        });
                    }
                    if ui.selectable_label(self.compare_on, "Compare")
                        .on_hover_text("Real-world size overlay + climate situating")
                        .clicked() {
                        self.compare_on = !self.compare_on;
                    }
                    if ui.selectable_label(self.view3d_on, "3D")
                        .on_hover_text("3D visualisation: atlas / true scale / globe")
                        .clicked() {
                        self.view3d_on = !self.view3d_on;
                    }
                    let search_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text(if narrow { format!("Search ({MOD}+K)") } else { format!("Search map ({MOD}+K)") })
                            .desired_width(if narrow { 128.0 } else { 190.0 }),
                    );
                    if self.search_focus {
                        search_resp.request_focus();
                        self.search_focus = false;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("?").on_hover_text("Keyboard shortcuts (?)").clicked() { self.show_help = !self.show_help; }
                        if primary_maybe(ui, "Save", !modal_open).clicked() { self.save(); }
                        if pill(ui, "Export", false).clicked() { self.export_png(&ctx); }
                        ui.separator();
                        if ui.button("Redo").on_hover_text(&format!("Redo ({MOD}+Shift+Z)")).clicked() { self.do_redo(); }
                        if ui.button("Undo").on_hover_text(&format!("Undo ({MOD}+Z)")).clicked() { self.do_undo(); }
                    });
                });
            }); });

            // ---- Status bar ----
            egui::Panel::bottom("status").exact_size(32.0).frame(panel_frame()).show(ui, |ui| { card().show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(egui::RichText::new(&self.status).color(MUTED).small());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(format!("{:.0}%", self.zoom * 100.0)).color(MUTED).small());
                        ui.separator();
                        ui.label(egui::RichText::new(&self.pointer_info).color(MUTED).small());
                    });
                });
            }); });

            // ---- Left tool rail: grouped, two-column, square ----
            egui::Panel::left("rail").exact_size(204.0).frame(panel_frame()).show(ui, |ui| { card().show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let groups: [(&str, &[(Tool, &str, &str, &str)]); 3] = [
                        ("SELECTION", &[
                            (Tool::Select, "Select", "V", "Select / inspect — drag pans"),
                            (Tool::Eyedropper, "Pick", "I", "Pick kingdom/culture/province/biome"),
                            (Tool::Measure, "Measure", "M", "Measure distance"),
                            (Tool::Label, "Rename", "L", "Click town/kingdom to rename"),
                        ]),
                        ("TERRAIN & REGIONS", &[
                            (Tool::Coastline, "Paint\nCoast", "K", "Create land/sea: height levels, raise/lower/smooth/flatten"),
                            (Tool::Height, "Sculpt\nHeight", "H", "Raise / lower terrain (coastline locked)"),
                            (Tool::Kingdom, "Paint\nKingdom", "B", "Paint kingdom territory"),
                            (Tool::Province, "Paint\nProvince", "P", "Paint province inside its kingdom"),
                            (Tool::Culture, "Paint\nCulture", "C", "Paint culture"),
                            (Tool::Biome, "Paint\nBiome", "E", "Paint biome on land"),
                            (Tool::Fill, "Fill\nKingdom", "F", "Flood-fill kingdom"),
                        ]),
                        ("FEATURES", &[
                            (Tool::Towns, "Place\nTowns", "T", "Add / move towns"),
                            (Tool::River, "Edit\nRivers", "R", "Click river to select"),
                            (Tool::Route, "Edit\nRoutes", "U", "Click route to select"),
                            (Tool::Decor, "Place\nIcons", "G", "Place / move decorative icons (FG sidecar)"),
                        ]),
                    ];
                    for (gi, (group, tools)) in groups.iter().enumerate() {
                        if gi > 0 { ui.separator(); }
                        ui.label(egui::RichText::new(*group).color(MUTED).size(12.0).strong());
                        ui.add_space(4.0);
                        for pair in tools.chunks(2) {
                            ui.horizontal(|ui| {
                                for (tool, label, key, hint) in pair {
                                    let active = self.tool == *tool;
                                    let btn = egui::Button::new(
                                        egui::RichText::new(format!("{label}
{key}")).size(12.0)
                                            .color(if active { TEXT } else { MUTED }))
                                        .corner_radius(CornerRadius::same(6))
                                        .fill(if active { ACTIVE_BG } else { CARD2 })
                                        .stroke(if active { Stroke::new(1.5, ACCENT) } else { Stroke::new(1.0, BORDER) })
                                        .min_size(Vec2::new(84.0, 44.0));
                                    if ui.add(btn).on_hover_text(*hint).clicked() {
                                        self.tool = *tool;
                                    }
                                }
                            });
                            ui.add_space(4.0);
                        }
                        ui.add_space(8.0);
                    }
                });
            }); });

            // ---- Right inspector ----
            egui::Panel::right("inspector").default_size(300.0).size_range(260.0..=380.0).frame(panel_frame()).show(ui, |ui| { card().show(ui, |ui| { self.inspector(ui); }); });
        }

        // ---- Canvas ----
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(CHROME).inner_margin(egui::Margin::ZERO))
            .show(ui, |ui| {
                canvas_rect = ui.available_rect_before_wrap();
                if self.view3d_on { self.canvas3d(ui); } else { self.canvas(ui); }
            });
        let _ = canvas_rect;

        // ---- Modals (egui::Modal: backdrop + Tab focus trap;
        // Esc single-owner in the chain above) ----
        // Topmost = last rendered active modal; initial focus
        // is requested once when it changes (open edge).
        let modal_top: Option<&'static str> =
            if self.pending_untitled_recovery.is_some() { Some("untitled-recovery") }
            else if self.pending_recovery.is_some() { Some("recovery") }
            else if self.heightmap.is_some() && !self.pending_scaffold { Some("heightmap") }
            else if self.show_new_blank { Some("new-blank") }
            else if self.show_welcome && self.map.is_some() { Some("welcome") }
            else if self.names_draft.is_some() { Some("names") }
            else if self.label_draft.is_some() { Some("labels") }
            else if self.world_draft.is_some() { Some("world") }
            else if self.pending_scaffold { Some("unsaved-scaffold") }
            else if self.pending_open.is_some() { Some("unsaved-open") }
            else if self.confirm_close { Some("unsaved-close") }
            else if self.pending_reference.is_some() { Some("replace-reference") }
            else if self.confirm_delete_kingdom.is_some() { Some("delete-kingdom") }
            else if self.show_help { Some("help") }
            else { None };
        if modal_top != self.modal_prev_key {
            self.modal_prev_key = modal_top;
            self.modal_focus_pending = modal_top.is_some();
        }
        let pending = self.modal_focus_pending;
        let (f_help, f_delete, f_close, f_open, f_scaffold, f_world,
             f_welcome, f_heightmap, f_recovery) = (
            pending && modal_top == Some("help"),
            pending && modal_top == Some("delete-kingdom"),
            pending && modal_top == Some("unsaved-close"),
            pending && modal_top == Some("unsaved-open"),
            pending && modal_top == Some("unsaved-scaffold"),
            pending && modal_top == Some("world"),
            pending && modal_top == Some("welcome"),
            pending && modal_top == Some("heightmap"),
            pending && modal_top == Some("recovery"),
        );
        let (f_labels, f_names) = (pending && modal_top == Some("labels"),
                                   pending && modal_top == Some("names"));
        let _ = (f_labels, f_names, f_help, f_delete, f_close, f_open, f_scaffold, f_world,
                 f_welcome, f_heightmap, f_recovery);
        if self.show_help {
            modal(&ctx, "modal-help", "Shortcuts", |ui| {
                for (k, v) in [
                    ("V B C H K T F I M L R U P E G".to_string(), "Tools: Select, Kingdom, Culture, Height, Coast (create land/sea), Towns, Fill, Pick, Measure, Label, River, Route, Province, Biome, Decor icons"),
                    ("Delete (Decor tool)".into(), "Delete selected decorative icon; right-click icon also deletes"),
                    ("D".into(), "Toggle 3D visualisation"),
                    ("Arrows / Shift+Arrows".into(), "Pan map (orbit in 3D); with Paint Coast + reference ghost, nudge ghost; Shift = coarse"),
                    ("+ / −".into(), "Zoom in / out"),
                    ("Space+drag / middle-drag".into(), "Pan"),
                    ("Wheel".into(), "Zoom to cursor"),
                    (format!("{MOD}+0 / Home"), "Fit map"),
                    ("[ ]".into(), "Brush size"),
                    ("1–5".into(), "Layer presets"),
                    (format!("{MOD}+K"), "Search"),
                    (format!("{MOD}+Z / {MOD}+Shift+Z"), "Undo / redo"),
                    (format!("{MOD}+S / {MOD}+Shift+S"), "Save / Save as"),
                    (format!("{MOD}+O / {MOD}+E / {MOD}+N"), "Open / Export PNG / New from heightmap"),
                    (format!("F11 / {MOD}+\\"), "Hide chrome (Tab stays focus navigation)"),
                    (format!("{MOD}+Q"), "Quit"),
                    ("? / F1".into(), "This shortcut sheet"),
                    ("Esc".into(), "Cancel / clear measure"),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(k).strong().monospace());
                        ui.label(v);
                    });
                }
                if button_focus(ui, "Close", f_help).clicked() { self.show_help = false; }
            });
        }
        if let Some(id) = self.confirm_delete_kingdom {
            modal(&ctx, "modal-delete-kingdom", "Delete kingdom?", |ui| {
                ui.label("Territory becomes Neutrals, towns stay. Undo can bring it back.");
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(egui::RichText::new("Delete").color(Color32::WHITE))
                        .corner_radius(CornerRadius::same(6)).fill(DANGER)).clicked() {
                        self.push_undo();
                        if let Some(map) = &mut self.map {
                            map.delete_state(id);
                        }
                        mark_dirty!(self);
                        if self.paint_state == id {
                            self.paint_state = self.map.as_ref()
                                .and_then(|m| m.active_states().next().map(|s| s.id)).unwrap_or(0);
                            self.sync_hex();
                        }
                        self.confirm_delete_kingdom = None;
                        self.status = "Kingdom deleted (undo available)".into();
                    }
                    if button_focus(ui, "Cancel", f_delete).clicked() {
                        self.confirm_delete_kingdom = None;
                    }
                });
            });
        }
        if self.pending_reference.is_some() {
            let old = self.reference.as_ref().map(|r| r.label.clone())
                .unwrap_or_default();
            let new = match &self.pending_reference {
                Some(PendingReference::Image(p)) => p.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "image".into()),
                Some(PendingReference::Template(slug)) => (*slug).into(),
                None => String::new(),
            };
            modal(&ctx, "modal-replace-reference", "Replace reference ghost?", |ui| {
                ui.label(format!(
                    "Replace ghost '{old}' with '{new}'? Its position, scale, rotation and blend are lost. The map itself is unchanged."));
                ui.horizontal(|ui| {
                    if primary(ui, "Replace ghost").clicked() {
                        match self.pending_reference.take() {
                            Some(PendingReference::Image(p)) =>
                                self.load_reference_image(&ctx, &p),
                            Some(PendingReference::Template(slug)) =>
                                self.place_reference_template(slug),
                            None => {}
                        }
                    }
                    if ui.button("Keep current").clicked() {
                        self.pending_reference = None;
                        self.status = "Reference kept".into();
                    }
                });
            });
        }
        if self.confirm_close {
            modal(&ctx, "modal-unsaved-close", "Unsaved changes", |ui| {
                ui.label("Save before closing?");
                ui.horizontal(|ui| {
                    if primary(ui, "Save").clicked() {
                        self.save();
                        if !self.dirty {
                            self.allow_close = true;
                            self.confirm_close = false;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        } else {
                            self.status = "Save did not complete — still open".into();
                        }
                    }
                    if ui.button("Discard").clicked() {
                        if let Some(path) = &self.path {
                            let _ = std::fs::remove_file(crate::icons::sidecar_path(
                        &path.with_extension("autosave.map")));
                    let _ = std::fs::remove_file(path.with_extension("autosave.map"));
                        }
                        if let Some(auto) = self.autosave_path.take() {
                            let _ = std::fs::remove_file(auto);
                        }
                        self.allow_close = true;
                        self.confirm_close = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if button_focus(ui, "Cancel", f_close).clicked() {
                        self.confirm_close = false;
                    }
                });
            });
        }
        if let Some(target) = self.pending_open.clone() {
            modal(&ctx, "modal-unsaved-open", "Unsaved changes", |ui| {
                ui.label("Save current map before opening another?");
                ui.horizontal(|ui| {
                    if primary(ui, "Save").clicked() {
                        self.save();
                        if !self.dirty {
                            self.pending_open = None;
                            match target.clone() { Some(p) => self.open(p), None => self.load_sample() }
                        }
                    }
                    if ui.button("Discard").clicked() {
                        if let Some(path) = &self.path {
                            let _ = std::fs::remove_file(crate::icons::sidecar_path(
                        &path.with_extension("autosave.map")));
                    let _ = std::fs::remove_file(path.with_extension("autosave.map"));
                        }
                        if let Some(auto) = self.autosave_path.take() {
                            let _ = std::fs::remove_file(auto);
                        }
                        self.dirty = false;
                        self.pending_open = None;
                        match target.clone() { Some(p) => self.open(p), None => self.load_sample() }
                    }
                    if button_focus(ui, "Cancel", f_open).clicked() { self.pending_open = None; }
                });
            });
        }
        if self.pending_scaffold {
            modal(&ctx, "modal-unsaved-scaffold", "Unsaved changes", |ui| {
                ui.label(if self.pending_blank { "Save current map before starting a blank ocean?" } else { "Save current map before creating a new one from the heightmap?" });
                ui.horizontal(|ui| {
                    if primary(ui, "Save").clicked() {
                        self.save();
                        if !self.dirty { self.pending_scaffold = false;
                            if self.pending_blank { self.pending_blank = false; self.create_blank(); }
                            else { self.create_scaffold(); } }
                    }
                    if ui.button("Discard").clicked() {
                        self.dirty = false;
                        self.pending_scaffold = false;
                        if let Some(auto) = self.autosave_path.take() {
                            let _ = std::fs::remove_file(auto);
                        }
                        if self.pending_blank { self.pending_blank = false; self.create_blank(); }
                        else { self.create_scaffold(); }
                    }
                    if button_focus(ui, "Cancel", f_scaffold).clicked() {
                        self.pending_scaffold = false; self.pending_blank = false;
                    }
                });
            });
        }
        if self.world_draft.is_some() {
            let mut apply = false;
            let mut cancel = false;
            let mut transform: Option<Transform> = None;
            let mut submap: Option<(Option<[f64; 4]>, f64)> = None;
            let screen = ctx.content_rect();
            modal(&ctx, "modal-world", "World climate & coordinates", |ui| {
                    ui.set_width((screen.width() - 64.0).clamp(300.0, 460.0));
                    egui::ScrollArea::vertical()
                        .max_height(screen.height() - 80.0)
                        .show(ui, |ui| {
                    if let Some(d) = &mut self.world_draft {
                        let w = &mut d.settings;
                        ui.label(egui::RichText::new("COORDINATES").color(MUTED).size(12.0).strong());
                        egui::Grid::new("world-coords").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
                            ui.label("North lat"); let r = ui.add(egui::DragValue::new(&mut w.lat_n).range(-90.0..=90.0).speed(0.1).suffix("°"));
                            if f_world { r.request_focus(); }
                            ui.label("South lat"); ui.add(egui::DragValue::new(&mut w.lat_s).range(-90.0..=90.0).speed(0.1).suffix("°")); ui.end_row();
                            ui.label("West lon"); ui.add(egui::DragValue::new(&mut w.lon_w).range(-180.0..=180.0).speed(0.1).suffix("°"));
                            ui.label("East lon"); ui.add(egui::DragValue::new(&mut w.lon_e).range(-180.0..=180.0).speed(0.1).suffix("°")); ui.end_row();
                            ui.label("Map size"); ui.label(format!("{:.1}% (from lat span)", (w.lat_n - w.lat_s).abs() / 1.8));
                            ui.label("Lat shift"); ui.add(egui::DragValue::new(&mut w.latitude).range(0.0..=100.0).speed(0.5).suffix("%")); ui.end_row();
                            ui.label("Lon shift"); ui.add(egui::DragValue::new(&mut w.longitude).range(0.0..=100.0).speed(0.5).suffix("%"));
                            ui.label(""); ui.label(""); ui.end_row();
                        });
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("CLIMATE").color(MUTED).size(12.0).strong());
                        egui::Grid::new("world-climate").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
                            ui.label("Equator"); ui.add(egui::DragValue::new(&mut w.equator).range(-80.0..=80.0).speed(0.5).suffix("°C"));
                            ui.label("Precipitation"); ui.add(egui::DragValue::new(&mut w.precipitation).range(0.0..=500.0).speed(1.0).suffix("%")); ui.end_row();
                            ui.label("North pole"); ui.add(egui::DragValue::new(&mut w.north_pole).range(-100.0..=60.0).speed(0.5).suffix("°C"));
                            ui.label("South pole"); ui.add(egui::DragValue::new(&mut w.south_pole).range(-100.0..=60.0).speed(0.5).suffix("°C")); ui.end_row();
                        });
                        ui.label(egui::RichText::new("Winds by latitude band (°, saved for Azgaar)").color(MUTED).small());
                        ui.horizontal_wrapped(|ui| {
                            for wind in w.winds.iter_mut() {
                                ui.add(egui::DragValue::new(wind).range(0.0..=360.0).speed(5.0));
                            }
                        });
                        ui.add_space(8.0);
                        ui.checkbox(&mut d.recompute_climate,
                            "Recompute temperature + precipitation arrays");
                        ui.label(egui::RichText::new(
                            "Temperature from latitude + height lapse; precipitation pattern rescaled, not regenerated.")
                            .color(MUTED).small());
                        ui.checkbox(&mut d.recompute_biomes,
                            "Also re-derive biomes from temp/precip");
                        ui.label(egui::RichText::new(
                            "Warning: overwrites painted biomes (incl. hand-painted deserts) using FG's Whittaker table, not Azgaar's biome rules. Relief icons and population are not updated.")
                            .color(MUTED).small());
                        if !w.valid() {
                            ui.label(egui::RichText::new("North must be above south, east right of west.")
                                .color(DANGER).small());
                        }
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new("TRANSFORM MAP (exact remap)").color(MUTED).size(12.0).strong());
                        ui.horizontal_wrapped(|ui| {
                            for t in [Transform::FlipH, Transform::FlipV, Transform::Rotate90,
                                      Transform::Rotate180, Transform::Rotate270] {
                                if ui.button(t.label()).clicked() { transform = Some(t); }
                            }
                        });
                        ui.label(egui::RichText::new(
                            "Unlike Azgaar's destructive resample, flip/rotate remap every cell/town/kingdom exactly. Climate arrays move with the land and winds rotate; recompute climate afterwards if the lat/lon frame should drive temperature.")
                            .color(MUTED).small());
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new("SUBMAP / RESAMPLE (destructive)").color(MUTED).size(12.0).strong());
                        egui::Grid::new("world-crop").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
                            ui.label("Left %"); ui.add(egui::DragValue::new(&mut d.crop[0]).range(0.0..=95.0).speed(0.5).suffix("%"));
                            ui.label("Top %"); ui.add(egui::DragValue::new(&mut d.crop[1]).range(0.0..=95.0).speed(0.5).suffix("%")); ui.end_row();
                            ui.label("Right %"); ui.add(egui::DragValue::new(&mut d.crop[2]).range(5.0..=100.0).speed(0.5).suffix("%"));
                            ui.label("Bottom %"); ui.add(egui::DragValue::new(&mut d.crop[3]).range(5.0..=100.0).speed(0.5).suffix("%")); ui.end_row();
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Density");
                            for scale in [1.0, 2.0] {
                                if ui.selectable_label(d.crop_scale == scale,
                                    format!("×{scale:.0}")).clicked() {
                                    d.crop_scale = scale;
                                }
                            }
                            if ui.button("Crop to region").clicked() {
                                submap = Some((Some(d.crop), d.crop_scale));
                            }
                            if ui.button("Resample ×0.5").clicked() {
                                submap = Some((None, 0.5));
                            }
                            if ui.button("Resample ×2").clicked() {
                                submap = Some((None, 2.0));
                            }
                        });
                        ui.label(egui::RichText::new(
                            "Like Azgaar's submap: a new grid is sampled from this map, so coasts/borders shift by about a cell. Kingdoms/towns/cultures/rivers/routes intersecting the region keep their ids; capitals that leave are replaced by the largest remaining town (or founded). Religions/zones/markets/journeys/wars are cleared. Undo restores the full map; Save then prompts for a new file.")
                            .color(MUTED).small());
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if primary(ui, "Apply world settings").clicked() { apply = true; }
                            if ui.button("Cancel").clicked() { cancel = true; }
                        });
                    }
                        });
                });
            if cancel { self.world_draft = None; }
            if apply { self.apply_world(); }
            if let Some(t) = transform { self.apply_transform(t); }
            if let Some((crop, scale)) = submap { self.apply_submap(crop, scale); }
        }

        if self.label_draft.is_some() {
            let mut apply = false;
            let mut cancel = false;
            let mut reset = false;
            let screen = ctx.content_rect();
            modal(&ctx, "modal-labels", "Label style", |ui| {
                    ui.set_width((screen.width() - 64.0).clamp(320.0, 520.0));
                    ui.label(egui::RichText::new(
                        "Size, ink and halo per label group. Saved into the .map style record, so Azgaar shows the same styling.")
                        .color(MUTED).small());
                    ui.add_space(8.0);
                    if let Some(d) = &mut self.label_draft {
                        egui::Grid::new("label-style").num_columns(5)
                            .spacing([12.0, 8.0]).show(ui, |ui| {
                            ui.label(egui::RichText::new("GROUP").color(MUTED).size(12.0).strong());
                            ui.label(egui::RichText::new("SIZE").color(MUTED).size(12.0).strong());
                            ui.label(egui::RichText::new("INK").color(MUTED).size(12.0).strong());
                            ui.label(egui::RichText::new("HALO").color(MUTED).size(12.0).strong());
                            ui.label(egui::RichText::new("HALO COLOUR").color(MUTED).size(12.0).strong());
                            ui.end_row();
                            for (gi, (name, g)) in d.groups_mut().into_iter().enumerate() {
                                ui.label(name);
                                let mut scale = g.scale as f32;
                                let slider = ui.add(egui::Slider::new(&mut scale, 0.6..=1.8)
                                    .fixed_decimals(2));
                                if gi == 0 && f_labels { slider.request_focus(); }
                                if slider.changed() {
                                    g.scale = scale as f64;
                                }
                                ui.color_edit_button_srgb(&mut g.color);
                                ui.checkbox(&mut g.halo, "");
                                ui.color_edit_button_srgb(&mut g.halo_color);
                                ui.end_row();
                            }
                        });
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("Kingdom labels");
                        for (mode, label) in [("auto", "Auto"), ("short", "Short name"),
                                              ("full", "Full name")] {
                            if ui.selectable_label(self.label_mode_draft == mode, label).clicked() {
                                self.label_mode_draft = mode.to_string();
                            }
                        }
                    });
                    ui.label(egui::RichText::new(
                        "In Azgaar: Auto shortens small kingdoms; Full always shows \"Kingdom of …\"; Short always the short name.")
                        .color(MUTED).small());
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if primary(ui, "Apply label style").clicked() { apply = true; }
                        if ui.button("Reset defaults").clicked() { reset = true; }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                });
            if reset { self.label_draft = Some(LabelStyle::default()); self.label_mode_draft = "auto".into(); }
            if cancel { self.label_draft = None; }
            if apply { self.apply_labels(); }
        }
        if self.names_draft.is_some() {
            let mut apply = false;
            let mut cancel = false;
            let mut refresh = false;
            let screen = ctx.content_rect();
            modal(&ctx, "modal-names", "Generate names", |ui| {
                    ui.set_width((screen.width() - 64.0).clamp(340.0, 560.0));
                    ui.label(egui::RichText::new(
                        "Culture-flavoured names from each place's own culture (fjord, highland, riverine, southern, desert…). Preview first — nothing changes until Apply, and Apply is undoable.")
                        .color(MUTED).small());
                    ui.add_space(8.0);
                    if let Some(d) = &mut self.names_draft {
                        ui.horizontal_wrapped(|ui| {
                            let first = ui.checkbox(&mut d.kingdoms, "Kingdoms");
                            if f_names { first.request_focus(); }
                            refresh |= first.changed();
                            refresh |= ui.checkbox(&mut d.towns, "Towns").changed();
                            refresh |= ui.checkbox(&mut d.cultures, "Cultures").changed();
                            refresh |= ui.checkbox(&mut d.rivers, "Rivers").changed();
                        });
                        refresh |= ui.checkbox(&mut d.placeholders_only,
                            "Placeholders only (A, Aa, River 12…)").changed();
                        ui.horizontal(|ui| {
                            ui.label("Seed");
                            let resp = ui.add(egui::DragValue::new(&mut d.seed).range(0..=999_999));
                            if resp.changed() { refresh = true; }
                            if ui.button("Regenerate").clicked() {
                                d.seed = d.seed.wrapping_add(1);
                                refresh = true;
                            }
                            ui.label(egui::RichText::new(format!(
                                "{} proposals", d.proposals.len())).color(MUTED).small());
                        });
                        ui.add_space(8.0);
                        egui::ScrollArea::vertical().id_salt("names-preview")
                            .max_height(240.0)
                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                            .show(ui, |ui| {
                                if d.proposals.is_empty() {
                                    ui.label(egui::RichText::new(
                                        "No placeholders found for the selected kinds. Untick \"Placeholders only\" to rename everything.")
                                        .color(MUTED).small());
                                }
                                for p in &d.proposals {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(format!(
                                            "{}  {} -> {}", p.kind, p.old, p.new)).size(13.0));
                                        ui.label(egui::RichText::new(&p.flavour)
                                            .color(MUTED).small());
                                    });
                                }
                            });
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let n = self.names_draft.as_ref().map(|d| d.proposals.len()).unwrap_or(0);
                        if primary(ui, &format!("Apply {n} names")).clicked() { apply = true; }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                });
            if refresh && !apply && !cancel { self.refresh_names(); }
            if cancel { self.names_draft = None; }
            if apply { self.apply_names(); }
        }
        if self.show_welcome && self.map.is_some() {
            let name = self.map.as_ref().map(|m| m.name.clone()).unwrap_or_default();
            // Guided first run (pass 33): three ways in, no metrics.
            let screen = ctx.content_rect();
            modal(&ctx, "modal-welcome", "", |ui| {
                    ui.set_width((screen.width() - 64.0).clamp(300.0, 430.0));
                    ui.label(egui::RichText::new("FantasyGenerator").strong().size(18.0));
                    ui.label(egui::RichText::new("The fantasy map editor with honest scale.")
                        .color(ACCENT2).size(13.0));
                    ui.label(egui::RichText::new(
                        "Create a world from scratch, or edit an Azgaar map. Everything you save stays Azgaar-compatible.")
                        .color(MUTED).size(13.0));
                    ui.add_space(16.0);
                    let choice = |ui: &mut egui::Ui, title: &str, desc: &str| -> bool {
                        let btn = egui::Button::new(egui::RichText::new(
                            format!("{title}\n{desc}")).size(13.0).color(TEXT))
                            .corner_radius(CornerRadius::same(6))
                            .fill(CARD2).stroke(Stroke::new(1.0, BORDER))
                            .min_size(Vec2::new(ui.available_width(), 52.0));
                        ui.add(btn).clicked()
                    };
                    if choice(ui, "Import a doodle / heightmap",
                              "Your drawing becomes terrain: 15-colour heightmap turns into land") {
                        self.show_welcome = false; dismiss_welcome();
                        self.import_heightmap_dialog();
                    }
                    ui.add_space(8.0);
                    if choice(ui, "Trace a photo / outline",
                              "Start on blank water, ghost an image or Germany/Belgium/Europe outline, paint over it") {
                        self.show_welcome = false; dismiss_welcome();
                        let (_, _, w, h, km) = BLANK_PRESETS[1];
                        self.blank_w = w; self.blank_h = h; self.blank_km = km;
                        self.pending_trace = true;
                        self.show_new_blank = true;
                    }
                    ui.add_space(8.0);
                    if choice(ui, "Start blank ocean",
                              "Empty water — paint coastlines, hills and mountains yourself") {
                        self.show_welcome = false; dismiss_welcome();
                        self.show_new_blank = true;
                    }
                    ui.add_space(8.0);
                    if choice(ui, &format!("Open {name} (sample)"),
                              "Edit the built-in world: borders, towns, rivers, labels") {
                        self.tool = Tool::Kingdom;
                        self.show_welcome = false; dismiss_welcome();
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if pill(ui, "Open .map…", false).clicked() {
                            self.show_welcome = false; dismiss_welcome();
                            self.open_dialog();
                        }
                        if ui.button("Dismiss").clicked() { self.show_welcome = false; dismiss_welcome(); }
                    });
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(&format!("? shortcuts · F11 hides chrome · {MOD}+K searches everything."))
                        .color(MUTED).size(12.0));
                });
        }
        if self.show_new_blank {
            let screen = ctx.content_rect();
            let mut create = false;
            let mut cancel = false;
            modal(&ctx, "modal-new-blank", "New blank ocean map", |ui| {
                ui.set_width((screen.width() - 64.0).clamp(320.0, 460.0));
                ui.label(egui::RichText::new(
                    "Empty water, no generator. You paint the coastlines and height levels; kingdoms, towns and rivers come after.")
                    .color(MUTED).size(13.0));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut self.blank_name).desired_width(240.0));
                });
                ui.add_space(12.0);
                ui.label(egui::RichText::new("HOW BIG IS YOUR WORLD?")
                    .color(MUTED).size(12.0).strong());
                ui.label(egui::RichText::new(
                    "Pick by real-world feel. The whole canvas (land + sea) is the size shown; your country sits inside it.")
                    .color(MUTED).size(12.0));
                ui.add_space(4.0);
                for (label, desc, w, h, km) in BLANK_PRESETS {
                    let active = self.blank_w == w && self.blank_h == h
                        && (self.blank_km - km).abs() < 0.001;
                    let btn = egui::Button::new(egui::RichText::new(
                        format!("{label}\n{desc}")).size(13.0)
                        .color(if active { TEXT } else { MUTED }))
                        .corner_radius(CornerRadius::same(6))
                        .fill(if active { ACTIVE_BG } else { CARD2 })
                        .stroke(Stroke::new(1.0, if active { ACCENT2 } else { BORDER }))
                        .min_size(Vec2::new(ui.available_width(), 44.0));
                    if ui.add(btn).clicked() {
                        self.blank_w = w; self.blank_h = h; self.blank_km = km;
                    }
                    ui.add_space(4.0);
                }
                let world_w = self.blank_w * self.blank_km;
                let world_h = self.blank_h * self.blank_km;
                let custom = !BLANK_PRESETS.iter().any(|&(_, _, w, h, km)|
                    self.blank_w == w && self.blank_h == h
                    && (self.blank_km - km).abs() < 0.001);
                ui.label(egui::RichText::new(format!(
                    "{}Your canvas: {world_w:.0} × {world_h:.0} km. For scale: Belgium is about 280 km wide, Germany about 640 km wide and 880 km tall, ARE 1,066 × 1,598 km.",
                    if custom { "Custom size. " } else { "" }))
                    .color(TEXT).size(12.0));
                ui.add_space(8.0);
                egui::CollapsingHeader::new("Fine-tune size (optional)")
                    .default_open(false).show(ui, |ui| {
                    ui.label(egui::RichText::new(
                        "Pixels are drawing detail: more pixels = finer coastlines, slower painting. Kilometres per pixel set real size: the brush slider is a radius, so brush 28 at 0.85 km/pixel paints about 48 km across. Smaller worlds above also have fewer pixels, so their coasts are a little coarser.")
                        .color(MUTED).size(12.0));
                    ui.add(egui::Slider::new(&mut self.blank_w, 480.0..=2400.0)
                        .text("Detail across (pixels)"));
                    ui.add(egui::Slider::new(&mut self.blank_h, 480.0..=2400.0)
                        .text("Detail down (pixels)"));
                    ui.add(egui::Slider::new(&mut self.blank_km, 0.1..=10.0)
                        .logarithmic(true).text("Each pixel = km"));
                    ui.label(egui::RichText::new(format!(
                        "Result: {world_w:.0} × {world_h:.0} km of world."))
                        .color(MUTED).size(12.0));
                });
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if primary(ui, &format!("Create {world_w:.0} × {world_h:.0} km ocean")).clicked() { create = true; }
                    if ui.button("Cancel").clicked() { cancel = true; }
                });
            });
            if cancel { self.show_new_blank = false; self.pending_trace = false; }
            if create { self.create_blank(); }
        }
        if self.heightmap.is_some() && !self.pending_scaffold {
            let mut apply = false;
            let mut cancel = false;
            let mut export15 = false;
            let mut scaffold = false;
            if self.heightmap_texture.is_none() {
                if let Some(hm) = &self.heightmap {
                    let (w, h, rgba) = hm.preview_rgba();
                    let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                    self.heightmap_texture = Some(ctx.load_texture("heightmap-preview", image, egui::TextureOptions::LINEAR));
                }
            }
            modal(&ctx, "modal-heightmap", "Import heightmap", |ui| {
                if let Some(hm) = &self.heightmap {
                    ui.label(egui::RichText::new(hm.summary()).strong());
                    ui.label(egui::RichText::new(
                        "Quantized to the 15 doodle bands (4 ocean + 11 land). Applying keeps the current coastline locked — land stays land, sea stays sea — so towns, kingdoms and rivers keep their cells."
                    ).color(MUTED).small());
                    ui.horizontal(|ui| {
                        for (i, &count) in hm.band_counts.iter().enumerate() {
                            let frac = count as f32 / hm.heights.len().max(1) as f32;
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 44.0), Sense::hover());
                            let hgt = (frac * 160.0).clamp(1.0, 44.0);
                            let bar = egui::Rect::from_min_max(
                                Pos2::new(rect.min.x, rect.max.y - hgt), rect.max);
                            ui.painter().rect_filled(bar, 3.0, if i >= 4 { Color32::from_rgb(0xAA,0xC3,0x78) } else { Color32::from_rgb(0x5E,0x86,0xA6) });
                        }
                    });
                    ui.label(egui::RichText::new("Ocean bands ← → land bands").color(MUTED).small());
                    if let Some(map) = &self.map {
                        let img_aspect = hm.width as f64 / hm.height.max(1) as f64;
                        let map_aspect = map.width / map.height.max(1.0);
                        let map_land = map.land_cells() as f64 / map.cells.len().max(1) as f64;
                        ui.label(egui::RichText::new(format!(
                            "Image aspect {img_aspect:.2} vs map {map_aspect:.2} (stretched to fit) · image {:.0}% land vs map {:.0}% land. Colour/transparent doodles quantize by brightness — pale ocean can invert.",
                            hm.land_fraction() * 100.0, map_land * 100.0)).color(MUTED).small());
                    }
                }
                if let Some(tex) = &self.heightmap_texture {
                    let size = tex.size_vec2();
                    let scale = (300.0 / size.x).min(340.0 / size.y).min(1.5);
                    ui.image((tex.id(), size * scale));
                }
                ui.add(egui::Slider::new(&mut self.heightmap_strength, 0.05..=1.0).text("Strength"));
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("New map shape:").color(MUTED).size(12.0));
                    for aspect in [ScaffoldAspect::PreserveImage, ScaffoldAspect::Portrait,
                                   ScaffoldAspect::Landscape, ScaffoldAspect::Square] {
                        let active = self.scaffold_aspect == aspect;
                        let btn = egui::Button::new(egui::RichText::new(aspect.label()).size(12.0)
                                .color(Color32::from_rgb(0x3A,0x30,0x26)))
                            .corner_radius(CornerRadius::same(4))
                            .fill(if active { Color32::from_rgb(0xE8,0xDF,0xC8) } else { Color32::from_rgb(0xDD,0xD3,0xBC) })
                            .stroke(Stroke::NONE);
                        if ui.add(btn).clicked() { self.scaffold_aspect = aspect; }
                    }
                });
                if let Some(hm) = &self.heightmap {
                    let (sw, sh, warn) = self.scaffold_aspect.preview(hm);
                    ui.label(egui::RichText::new(format!(
                        "New map canvas: {sw:.0} x {sh:.0}")).color(MUTED).size(12.0));
                    if let Some(w) = warn {
                        ui.label(egui::RichText::new(format!("⚠ {w}"))
                            .color(Color32::from_rgb(0xC9, 0x8A, 0x6B)).size(12.0));
                    }
                }
                ui.horizontal(|ui| {
                    if primary_focus(ui, "Apply to map", f_heightmap).clicked() { apply = true; }
                    if pill(ui, "Create new map", false).clicked() { scaffold = true; }
                    if pill(ui, if self.export_job.is_some() { "Export running…" } else { "Export 15-colour PNG" }, false).clicked()
                        && self.export_job.is_none() { export15 = true; }
                    if ui.button("Cancel").clicked() { cancel = true; }
                });
            });
            if cancel { self.heightmap = None; self.heightmap_texture = None; }
            if scaffold {
                if self.dirty { self.pending_scaffold = true; }
                else { self.create_scaffold(); }
            }
            // Confirmation replaces the import dialog (no stacking);
            // heightmap stays stored for create_scaffold.
            if self.pending_scaffold && self.heightmap.is_some() && !scaffold {
                // keep stored, dialog hidden below via pending check
            }
            if export15 {
                // Async (pass 23): Arc snapshot into the export
                // worker — a huge doodle no longer encodes on the
                // UI thread or clones its height array.
                if let Some(hm) = self.heightmap.clone() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("PNG image", &["png"])
                        .set_file_name("heightmap-15colours.png").save_file() {
                        self.start_export(&ctx, "15-colour heightmap PNG".into(), move |prog| {
                            let img = hm.quantized_image(&|frac| prog.report(frac * 0.8, "quantizing"))
                                .ok_or_else(|| "cancelled".to_string())?;
                            if !prog.report(0.85, "encoding PNG") { return Err("cancelled".into()); }
                            let tmp = p.with_extension("fg-tmp.png");
                            img.save(&tmp).map_err(|e| e.to_string())?;
                            if prog.cancelled() {
                                let _ = std::fs::remove_file(&tmp);
                                return Err("cancelled".into());
                            }
                            std::fs::rename(&tmp, &p).map_err(|e| {
                                let _ = std::fs::remove_file(&tmp);
                                e.to_string()
                            })?;
                            prog.report(1.0, "done");
                            Ok(format!("Exported {} — load it in Azgaar via Heightmap → Image Converter", p.display()))
                        });
                    }
                }
            }
            if apply {
                if let (Some(hm), Some(map)) = (self.heightmap.clone(), &mut self.map) {
                    let snap = map.snapshot();
                    let (changed, clamped) = map.apply_heightmap(&hm, self.heightmap_strength as f64);
                    if changed > 0 {
                        push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                        mark_dirty!(self);
                    }
                    self.terrain_cache = None; self.scene3d_cache = None; self.relief_cache = None;
                    self.status = format!(
                        "Heightmap applied: {changed} grid points moved, {clamped} coastline crossings clamped. Dialog stays open to tweak strength; Cancel closes. Note: climate/biomes/rivers are not recomputed.");
                }
            }
        }
        if let Some((path, auto)) = self.pending_recovery.clone() {
            modal(&ctx, "modal-recovery", "Recovery autosave found", |ui| {
                ui.label(format!("An autosave newer than {} exists.", path.display()));
                ui.horizontal(|ui| {
                    if primary_focus(ui, "Restore autosave", f_recovery).clicked() {
                        self.pending_recovery = None;
                        // Load autosave content but keep saving to the real file.
                        match MapData::load(&auto) {
                            Ok(map) => {
                                self.map = Some(map);
                self.creator_climate_prompt = false;
                                self.path = Some(path.clone());
                                self.after_load();
                                if !self.load_decor_sidecar(&auto) {
                                    self.load_decor_sidecar(&path);
                                }
                                mark_dirty!(self);
                                self.status = "Autosave restored — Save to keep it".into();
                            }
                            Err(e) => self.status = format!("recovery error: {e}"),
                        }
                    }
                    if ui.button("Discard autosave").clicked() {
                        let _ = std::fs::remove_file(&auto);
                        self.pending_recovery = None;
                        self.open(path);
                    }
                });
            });
        }
        self.untitled_recovery_modal(&ctx);
        self.modal_focus_pending = false;
        self.export_overlay(&ctx);
    }
}

impl App {
    /// Export progress overlay (bottom-left, above canvas):
    /// phase + bar + Cancel. Not a modal — editing continues
    /// on the live map while the snapshot exports.
    fn export_overlay(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.export_job else { return };
        let frac = job.progress.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.0;
        let phase = job.phase.lock().map(|p| p.clone()).unwrap_or_default();
        let label = job.label.clone();
        let mut cancel = false;
        egui::Area::new(egui::Id::unique("export-progress"))
            .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(16.0, -48.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new().fill(PANEL)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(280.0);
                        ui.label(egui::RichText::new(format!("Exporting {label}"))
                            .strong().size(13.0));
                        ui.label(egui::RichText::new(format!(
                            "{phase} · {:.0}% · snapshot, edits not included",
                            frac * 100.0)).color(MUTED).size(12.0));
                        ui.add(egui::ProgressBar::new(frac).desired_width(280.0));
                        if ui.button("Cancel export").clicked() { cancel = true; }
                    });
            });
        if cancel {
            if let Some(job) = &self.export_job {
                job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                job.set_phase(frac, "cancelling");
            }
            self.status = "Cancelling export…".into();
        }
    }

    fn untitled_recovery_modal(&mut self, ctx: &egui::Context) {
        if let Some(auto) = self.pending_untitled_recovery.clone() {
            modal(ctx, "modal-untitled-recovery", "Unsaved world found", |ui| {
                ui.label("A previous session left an unsaved scaffold world. Restore it?");
                ui.horizontal(|ui| {
                    if primary_focus(ui, "Restore", self.modal_focus_pending).clicked() {
                        self.pending_untitled_recovery = None;
                        match MapData::load(&auto) {
                            Ok(map) => {
                                self.map = Some(map);
                self.creator_climate_prompt = false;
                                self.path = None;
                                self.after_load();
                                self.load_decor_sidecar(&auto);
                                mark_dirty!(self);
                                self.autosave_path = Some(auto.clone());
                                self.show_welcome = false;
                                self.status = "Unsaved world restored — Save to keep it".into();
                            }
                            Err(e) => {
                                let _ = std::fs::rename(&auto, auto.with_extension("bad.map"));
                                self.status = format!("recovery error: {e} (moved aside)");
                            }
                        }
                    }
                    if ui.button("Discard").clicked() {
                        let _ = std::fs::remove_file(&auto);
                        self.pending_untitled_recovery = None;
                    }
                });
            });
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        // Duplicate banner stays live: painting/moving can create a
        // same-kingdom duplicate after load. A changed set re-shows
        // a dismissed banner.
        if let Some(map) = &self.map {
            let now = map.duplicate_names();
            if now != self.duplicate_cache {
                self.duplicate_cache = now;
                self.duplicates_dismissed = false;
            }
        }
        // Tool/selection cards scroll; Layers stays fixed at the bottom.
        // Short windows: layers shrink and scroll internally instead of
        // pushing the inspector content under/over them.
        let avail = ui.available_height();
        // Dedicated palette/3D panel above the fold in 3D mode
        // (pass 18); layers shrink to make room.
        let mut panel3d_h = if self.view3d_on {
            let before = ui.available_height();
            self.palette_3d_panel(ui);
            (before - ui.available_height()).max(0.0)
        } else { 0.0 };
        if self.compare_on {
            // Cap + scroll: at 800px-wide / short windows the
            // compare+climate panel alone is taller than the
            // inspector; uncapped it pushed Layers off-screen.
            let cap = (avail * 0.62).clamp(180.0, 560.0);
            let before = ui.available_height();
            egui::ScrollArea::vertical()
                .id_salt("compare-scroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .max_height(cap)
                .show(ui, |ui| self.compare_panel(ui));
            panel3d_h += (before - ui.available_height()).max(0.0);
        }
        let layers_h = ((avail - panel3d_h) * 0.38).clamp(120.0, 240.0);
        let mut open_world_pending = false;
        let mut open_labels_pending = false;
        let mut open_names_pending = false;
        let mut inspector_scroll = egui::ScrollArea::vertical()
            .id_salt("inspector-scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .max_height((avail - panel3d_h - layers_h).max(100.0));
        if self.reference_scroll_pending {
            // Ghost just placed: bring Fill/height controls into view.
            inspector_scroll = inspector_scroll.vertical_scroll_offset(540.0);
            self.reference_scroll_pending = false;
        }
        inspector_scroll.show(ui, |ui| {
            // Search results
            if !self.search.trim().is_empty() {
                section(ui, "SEARCH");
                let q = self.search.trim().to_lowercase();
                let mut jump: Option<(f64, f64)> = None;
                if let Some(map) = &self.map {
                    for b in map.active_burgs().filter(|b| b.name.to_lowercase().contains(&q)).take(8) {
                        let kingdom = map.states.iter().find(|s| s.id == b.state).map(|s| s.name.as_str()).unwrap_or("Neutrals");
                        if ui.button(format!("⌂ {} ({}){}", b.name, kingdom, if b.capital { " · capital" } else { "" })).clicked() {
                            self.selected_burg = Some(b.id);
                            jump = Some((b.x, b.y));
                        }
                    }
                    for s in map.active_states().filter(|s| s.name.to_lowercase().contains(&q)
                        || s.note.to_lowercase().contains(&q)).take(6) {
                        if ui.button(format!("⚑ Kingdom {}{}", s.name,
                            if s.name.to_lowercase().contains(&q) { "" } else { " — note match" })).clicked() {
                            self.paint_state = s.id;
                            self.tool = Tool::Kingdom;
                            if let Some((x, y)) = map.state_centroid(s.id) { jump = Some((x, y)); }
                        }
                    }
                    for b in map.active_burgs().filter(|b| b.note.to_lowercase().contains(&q)
                        && !b.name.to_lowercase().contains(&q)).take(4) {
                        if ui.button(format!("✎ {} — note match", b.name)).clicked() {
                            self.selected_burg = Some(b.id);
                            jump = Some((b.x, b.y));
                        }
                    }
                    for c in map.active_cultures().filter(|c| c.name.to_lowercase().contains(&q)).take(6) {
                        if ui.button(format!("◍ Culture {}", c.name)).clicked() {
                            self.paint_culture = c.id;
                            self.tool = Tool::Culture;
                            self.layers.cultures = true; self.layers.kingdoms = false;
                            self.preset = Preset::Custom;
                            if let Some(cell) = map.cells.iter().find(|x| x.is_land() && x.culture == c.id) {
                                jump = Some((cell.x, cell.y));
                            }
                        }
                    }
                    for pr in map.active_provinces().filter(|p| p.name.to_lowercase().contains(&q)).take(6) {
                        if ui.button(format!("▦ Province {}", pr.name)).clicked() {
                            self.paint_province = pr.id;
                            self.tool = Tool::Province;
                            self.layers.provinces = true; self.layers.biomes = false; self.layers.cultures = false; self.preset = Preset::Custom;
                            self.province_hex_text = format!("#{:02x}{:02x}{:02x}", pr.color[0], pr.color[1], pr.color[2]);
                            if let Some(cell) = map.cells.iter().find(|x| x.province == pr.id) {
                                jump = Some((cell.x, cell.y));
                            }
                        }
                    }
                    for r in map.active_rivers().filter(|r| r.name.to_lowercase().contains(&q)).take(4) {
                        if ui.button(format!("≈ River {}", r.name)).clicked() {
                            self.selected_river = Some(r.id);
                            self.tool = Tool::River; self.layers.rivers = true;
                            if let Some(c) = r.cells.get(r.cells.len() / 2).and_then(|&i| map.cells.get(i)) {
                                jump = Some((c.x, c.y));
                            }
                        }
                    }
                    for r in map.active_routes().filter(|r| r.name.to_lowercase().contains(&q)).take(4) {
                        if ui.button(format!("⋯ Route {}", r.name)).clicked() {
                            self.selected_route = Some(r.id);
                            self.tool = Tool::Route; self.layers.routes = true;
                            if let Some(&(x, y)) = r.points.get(r.points.len() / 2) { jump = Some((x, y)); }
                        }
                    }
                    // Decor icons are searchable by kind (pass 28).
                    for icon in map.decor.iter().filter(|i| {
                        i.kind.name().to_lowercase().contains(&q)
                            || i.kind.slug().contains(&q)
                    }).take(6) {
                        if ui.button(format!("✦ {} icon #{}", icon.kind.name(), icon.id)).clicked() {
                            self.selected_decor = Some(icon.id);
                            self.decor_kind = icon.kind;
                            self.tool = Tool::Decor;
                            self.layers.decor = true;
                            self.view3d_on = false;
                            jump = Some((icon.x, icon.y));
                        }
                    }
                    ui.label(egui::RichText::new("Searches towns, kingdoms, cultures, provinces, rivers, routes, notes and decor icons.").color(MUTED).small());
                }
                if let Some((x, y)) = jump {
                    self.view3d_on = false; // jump is 2D; don't hide it behind 3D
                    let rect = if self.last_canvas.is_positive() { self.last_canvas }
                        else { ui.ctx().input(|i| i.viewport_rect()) };
                    self.jump_to(x, y, rect);
                    self.search.clear();
                }
            }

            let tool_name = match self.tool {
                Tool::Select => "INSPECT",
                Tool::Kingdom => "PAINT KINGDOM",
                Tool::Culture => "PAINT CULTURE",
                Tool::Height => "HEIGHT BRUSH",
                Tool::Towns => "TOWNS",
                Tool::Fill => "FILL KINGDOM",
                Tool::Eyedropper => "EYEDROPPER",
                Tool::Measure => "MEASURE",
                Tool::Label => "LABEL",
                Tool::River => "RIVER",
                Tool::Route => "ROUTE",
                Tool::Province => "PAINT PROVINCE",
                Tool::Biome => "PAINT BIOME",
                Tool::Decor => "DECORATIVE ICONS",
                Tool::Coastline => "CREATE LAND / SEA",
            };
            section(ui, tool_name);
            if matches!(self.tool, Tool::Kingdom | Tool::Culture | Tool::Height | Tool::Province | Tool::Biome | Tool::Coastline) {
                ui.add(egui::Slider::new(&mut self.brush, 4.0..=140.0).text("Brush size"));
            }
            if self.tool == Tool::Height {
                ui.add(egui::Slider::new(&mut self.height_delta, -12.0..=12.0).text("Raise / lower"));
                ui.label(egui::RichText::new("Coastline is locked here — use Paint Coast (K) to create or erase land.").color(MUTED).small());
            }
            if self.tool == Tool::Coastline {
                let brush_km = self.brush as f64 * 2.0
                    * self.map.as_ref().map(|m| m.distance_scale).unwrap_or(1.0);
                ui.label(egui::RichText::new(format!(
                    "Brush is about {brush_km:.0} km wide. Land rebuilds when you release; Undo restores. New land joins the nearest kingdom/culture."))
                    .color(MUTED).small());
                ui.checkbox(&mut self.creator_guide, "Show step guide on the map");
                ui.add_space(8.0);
                ui.label(egui::RichText::new("START HERE")
                    .color(MUTED).size(12.0).strong());
                for mode in [CreatorMode::SetLevel, CreatorMode::LassoFill,
                             CreatorMode::Erase] {
                    let (title, _) = creator_mode_help(mode);
                    if ui.selectable_label(self.creator_mode == mode, title).clicked() {
                        self.creator_mode = mode;
                    }
                }
                let (_, help) = creator_mode_help(self.creator_mode);
                ui.label(egui::RichText::new(help).color(TEXT).small());
                ui.add_space(4.0);
                let advanced = matches!(self.creator_mode,
                    CreatorMode::Raise | CreatorMode::Lower
                    | CreatorMode::Flatten | CreatorMode::Smooth);
                egui::CollapsingHeader::new("Shape the land (optional)")
                    .default_open(advanced)
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(
                            "For after the coastline exists: hills, valleys, plateaus, softer edges.")
                            .color(MUTED).small());
                        for mode in [CreatorMode::Raise, CreatorMode::Lower,
                                     CreatorMode::Flatten, CreatorMode::Smooth] {
                            let (title, _) = creator_mode_help(mode);
                            if ui.selectable_label(self.creator_mode == mode, title).clicked() {
                                self.creator_mode = mode;
                            }
                        }
                    });
                if matches!(self.creator_mode, CreatorMode::SetLevel | CreatorMode::Flatten | CreatorMode::LassoFill) {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("HEIGHT LEVEL").color(MUTED).size(12.0).strong());
                    for pair in MapData::HEIGHT_LEVELS.iter().enumerate()
                        .collect::<Vec<_>>().chunks(2) {
                        ui.horizontal(|ui| {
                            for &(i, (name, h)) in pair {
                                let active = self.creator_level == i;
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(148.0, 20.0), Sense::click());
                                if active || resp.hovered() {
                                    ui.painter().rect_filled(rect, 4.0,
                                        if active { ACTIVE_BG } else { CARD2 });
                                }
                                let sw = egui::Rect::from_min_size(
                                    rect.min + Vec2::new(4.0, 3.0), Vec2::new(24.0, 14.0));
                                ui.painter().rect_filled(sw, 3.0,
                                    c32(crate::render::terrain_color(*h)));
                                if active {
                                    ui.painter().rect_stroke(sw, 3.0,
                                        Stroke::new(1.5, ACCENT), egui::StrokeKind::Inside);
                                }
                                ui.painter().text(rect.min + Vec2::new(34.0, 10.0),
                                    egui::Align2::LEFT_CENTER,
                                    *name,
                                    egui::FontId::proportional(12.0),
                                    if active { TEXT } else { MUTED });
                                if resp.clicked() { self.creator_level = i; }
                            }
                        });
                    }
                    let (lname, lh) = MapData::HEIGHT_LEVELS[self.creator_level];
                    ui.label(egui::RichText::new(format!(
                        "Picked: {}. Brush blends at edges; fill/lasso exact. Azgaar metres, depth compressed vs real ocean.",
                        height_level_label(lname, lh)))
                        .color(MUTED).small());
                }
                if matches!(self.creator_mode, CreatorMode::Raise | CreatorMode::Lower) {
                    ui.add(egui::Slider::new(&mut self.creator_amount, 1.0..=30.0)
                        .text("Amount per stroke"));
                }
            if self.tool == Tool::Coastline {
                // Reference tracing (pass 36): ghost image/template
                ui.add_space(12.0);
                egui::CollapsingHeader::new("Trace a photo / real outline (optional)")
                    .default_open(self.reference.is_some())
                    .show(ui, |ui| {
                    ui.label(egui::RichText::new("REFERENCE TRACING").color(MUTED).size(12.0).strong());
                    ui.label(egui::RichText::new(
                        "Ghost a photo/doodle or real outline, scale + move, paint over it. Never saved/exported.")
                        .color(MUTED).small());
                    let mut ref_action: Option<&'static str> = None;
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Import image…").clicked() { ref_action = Some("import"); }
                        for (slug, label) in [("germany", "Germany"), ("belgium", "Belgium"),
                                              ("europe", "Europe")] {
                            if ui.button(label).clicked() {
                                ref_action = Some(match slug {
                                    "germany" => "germany", "belgium" => "belgium",
                                    _ => "europe" });
                            }
                        }
                    });
                    if let Some(r) = &mut self.reference {
                        let km_w = r.width * self.map.as_ref().map(|m| m.distance_scale).unwrap_or(1.0);
                        ui.label(egui::RichText::new(format!(
                            "Ghost: {} · {:.0} km wide", r.label, km_w)).strong().small());
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut r.visible, "Show");
                            ui.checkbox(&mut r.move_mode, "Move (drag map)");
                        });
                        ui.add(egui::Slider::new(&mut r.opacity, 0.05..=0.95).text("Opacity"));
                        ui.add(egui::Slider::new(&mut r.rotation_deg, -180.0..=180.0)
                            .text("Rotation (deg)"));
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("-90 deg").clicked() {
                                r.rotation_deg = (r.rotation_deg - 90.0).rem_euclid(360.0);
                                if r.rotation_deg > 180.0 { r.rotation_deg -= 360.0; }
                            }
                            if ui.button("+90 deg").clicked() {
                                r.rotation_deg = (r.rotation_deg + 90.0).rem_euclid(360.0);
                                if r.rotation_deg > 180.0 { r.rotation_deg -= 360.0; }
                            }
                            if ui.button("Reset rotation").clicked() { r.rotation_deg = 0.0; }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("Blend:").color(MUTED).small());
                            for b in [RefBlend::Normal, RefBlend::Multiply, RefBlend::Screen] {
                                if ui.selectable_label(r.blend == b, b.label()).clicked()
                                    && r.blend != b {
                                    r.blend = b; ref_action = Some("blend");
                                }
                            }
                        });
                        ui.label(egui::RichText::new(
                            "Move: drag with Move on, or arrow keys nudge ghost (Shift = coarse). Drop an image file on the map to trace it.")
                            .color(MUTED).small());
                        let max_w = self.map.as_ref().map(|m| (m.width * 2.0) as f32).unwrap_or(2000.0);
                        let mut w = r.width as f32;
                        if ui.add(egui::Slider::new(&mut w, 40.0..=max_w).text("Ghost width")).changed() {
                            r.width = w as f64;
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Centre").clicked() { ref_action = Some("centre"); }
                            if ui.button("Fit width").clicked() { ref_action = Some("fit"); }
                            if matches!(r.kind, ReferenceKind::Template(_)) {
                                let (lname, lh) = MapData::HEIGHT_LEVELS[self.creator_level];
                                let verb = if lh >= 20.0 { "Fill" } else { "Carve" };
                                if ui.add_enabled(r.visible, egui::Button::new(format!(
                                    "{verb} outline to {}", height_level_label(lname, lh)))).clicked() {
                                    ref_action = Some("fill");
                                }
                                if ui.button("True scale").clicked() { ref_action = Some("true"); }
                            }
                            if ui.button("Remove reference").clicked() { ref_action = Some("remove"); }
                        });
                        if matches!(r.kind, ReferenceKind::Template(_)) {
                            ui.label(egui::RichText::new(
                                "Fill flattens EVERYTHING inside the ghost to the picked level (existing terrain/towns inside may drop); land outside stays. Undoable. Or paint over it by hand.")
                                .color(MUTED).small());
                        }
                    }
                    match ref_action {
                        Some("import") => self.import_reference_image(ui.ctx()),
                        Some(slug @ ("germany" | "belgium" | "europe")) =>
                            self.request_reference_template(slug),
                        Some("blend") => self.refresh_reference_texture(ui.ctx()),
                        Some("centre") => {
                            if let (Some(r), Some(map)) = (&mut self.reference, &self.map) {
                                r.centre = (map.width / 2.0, map.height / 2.0);
                            }
                        }
                        Some("fit") => {
                            if let (Some(r), Some(map)) = (&mut self.reference, &self.map) {
                                r.width = reference_fit_width(map.width, map.height, r.aspect, 0.92);
                                r.centre = (map.width / 2.0, map.height / 2.0);
                            }
                        }
                        Some("remove") => {
                            self.reference = None;
                            self.status = "Reference removed (map unchanged)".into();
                        }
                        Some("fill") => self.fill_reference_outline(),
                        Some("true") => {
                            if let (Some(r), Some(map)) = (&mut self.reference, &self.map) {
                                if let ReferenceKind::Template(slug) = r.kind {
                                    if let Some(region) = crate::earth::region(slug) {
                                        let (bw, _) = crate::earth::region_extent_km(region);
                                        // bbox width incl. islands:
                                        let polys = crate::earth::region_tris(region);
                                        let (mut x0, mut x1) = (f64::MAX, f64::MIN);
                                        for &(x, _) in polys.iter().flat_map(|(p, _)| p.iter()) {
                                            x0 = x0.min(x); x1 = x1.max(x);
                                        }
                                        let _ = bw;
                                        r.width = (x1 - x0) / map.distance_scale.max(0.01);
                                        self.status = format!(
                                            "Ghost at true scale: {:.0} km wide on this map", x1 - x0);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                    });
            }
            if self.tool == Tool::Coastline {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(
                    "The step guide on the map shows what comes next: country, towns, then rivers and roads.")
                    .color(MUTED).small());
                if self.creator_climate_prompt {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(
                        "New land has the old climate/biomes. Recompute temperature, precipitation and biomes for the WHOLE map? (Overwrites painted biomes everywhere; undoable.)")
                        .strong().small());
                    ui.horizontal(|ui| {
                        if ui.button("Recompute climate + biomes").clicked() {
                            if let Some(map) = &mut self.map {
                                let snap = map.snapshot();
                                let world = map.world.clone();
                                if let Some((changed, lo, hi)) = map.set_world(world, true, true) {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                    mark_dirty!(self);
                                    self.terrain_cache = None;
                                    self.relief_cache = None;
                                    self.scene3d_cache = None;
                                    self.grid3d_cache = None;
                                    self.status = format!(
                                        "Climate recomputed ({lo:.0}–{hi:.0}°C), {changed} biome cells re-derived — next: Paint Kingdom, then Place Towns");
                                }
                            }
                            self.creator_climate_prompt = false;
                        }
                        if ui.button("Later").clicked() {
                            self.creator_climate_prompt = false;
                        }
                    });
                }
            }
            }
            if self.tool == Tool::Measure {
                ui.label("Click points on the map. Esc clears.");
                if self.measure.len() >= 2 {
                    if let Some(map) = &self.map {
                        let mut total = 0.0;
                        for pair in self.measure.windows(2) {
                            total += ((pair[1].0 - pair[0].0).powi(2) + (pair[1].1 - pair[0].1).powi(2)).sqrt();
                        }
                        ui.label(egui::RichText::new(format!(
                            "{:.0} {}",
                            total * map.distance_scale,
                            map.distance_unit
                        )).strong().size(18.0));
                    }
                }
            }

            if self.tool == Tool::Decor {
                ui.label(egui::RichText::new(
                    "Click map to place · drag icon to move · right-click / Delete removes. FG-only: saved in a .fg-decor.json sidecar beside the .map, drawn in PNG/SVG exports, never in the Azgaar file. Sharing the bare .map drops them — use Menu → Export map bundle (.zip) to share map + icons together.")
                    .color(MUTED).small());
                // Searchable categorized picker (pass 29: 143 icons).
                ui.label(egui::RichText::new(format!(
                    "{} original hand-drawn icons — search or pick a category",
                    crate::icons::IconKind::ALL.len())).color(MUTED).small());
                ui.add(egui::TextEdit::singleline(&mut self.decor_search)
                    .hint_text("Search 143 icons (all categories)"))
                    .on_hover_text("Filter icons by name, slug or category");
                ui.horizontal_wrapped(|ui| {
                    for cat in std::iter::once("All")
                        .chain(crate::icons::IconKind::CATEGORIES) {
                        if ui.selectable_label(self.decor_category == cat, cat).clicked() {
                            self.decor_category = cat.into();
                        }
                    }
                });
                let q = self.decor_search.trim().to_lowercase();
                let kinds: Vec<crate::icons::IconKind> =
                    crate::icons::IconKind::ALL.into_iter().filter(|k| {
                        // Search spans all categories (pass 30:
                        // "dragon" under Terrain used to find none).
                        (!q.is_empty() || self.decor_category == "All"
                            || k.category() == self.decor_category)
                        && (q.is_empty() || k.name().to_lowercase().contains(&q)
                            || k.slug().contains(&q)
                            || k.category().to_lowercase().contains(&q))
                    }).collect();
                ui.label(egui::RichText::new(format!(
                    "{} shown · brush: {}", kinds.len(), self.decor_kind.name()))
                    .color(MUTED).small());
                if kinds.is_empty() {
                    ui.label(egui::RichText::new("No icons match.").color(MUTED).small());
                }
                egui::ScrollArea::vertical().max_height(300.0)
                    .id_salt("decor-picker").show(ui, |ui| {
                for row in kinds.chunks(4) {
                    ui.horizontal(|ui| {
                        for kind in row {
                            let active = self.decor_kind == *kind;
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(58.0, 46.0), Sense::click());
                            let painter = ui.painter();
                            painter.rect_filled(rect, 6.0,
                                if active { Color32::from_rgb(0xE8,0xDF,0xC8) } else { Color32::from_rgb(0xDD,0xD3,0xBC) });
                            if active {
                                painter.rect_stroke(rect, 6.0,
                                    Stroke::new(1.5, Color32::from_rgb(0x8A, 0x91, 0x9C)),
                                    egui::StrokeKind::Inside);
                            }
                            let centre = rect.center() + Vec2::new(0.0, -4.0);
                            let (segs, discs) = crate::icons::glyph(*kind);
                            for (i, (a, b)) in segs.iter().enumerate() {
                                for (p, q) in crate::icons::wobble(*a, *b,
                                    (i as u64).wrapping_mul(0x9E37)) {
                                    painter.line_segment([
                                        centre + Vec2::new(p.0 as f32 * 30.0, p.1 as f32 * 30.0),
                                        centre + Vec2::new(q.0 as f32 * 30.0, q.1 as f32 * 30.0)],
                                        Stroke::new(1.3, c32(kind.ink())));
                                }
                            }
                            for (c, rad) in &discs {
                                painter.circle_filled(
                                    centre + Vec2::new(c.0 as f32 * 30.0, c.1 as f32 * 30.0),
                                    *rad as f32 * 30.0, c32(kind.ink()));
                            }
                            painter.text(rect.center() + Vec2::new(0.0, 16.0),
                                egui::Align2::CENTER_CENTER,
                                kind.name(),
                                egui::FontId::proportional(if kind.name().len() > 11 { 8.0 } else { 10.0 }),
                                Color32::from_rgb(0x3A,0x30,0x26));
                            resp.widget_info(|| egui::WidgetInfo::selected(
                                egui::accesskit::Role::Button, true, active,
                                format!("Decor icon {}", kind.name())));
                            let enter = resp.has_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if resp.on_hover_text(kind.name()).clicked() || enter {
                                self.decor_kind = *kind;
                            }
                        }
                    });
                }
                });
                ui.add(egui::Slider::new(&mut self.decor_size, 12.0..=160.0)
                    .text("New icon size (map units)"));
                if let Some(map) = &self.map {
                    ui.label(egui::RichText::new(format!(
                        "{} placed icon(s){}", map.decor.len(),
                        self.selected_decor
                            .and_then(|id| map.decor.iter().find(|i| i.id == id))
                            .map(|i| format!(" · selected {} at {:.0},{:.0}",
                                i.kind.name(), i.x, i.y))
                            .unwrap_or_default())).color(MUTED).small());
                }
                // Selected icon size / delete (undoable).
                let mut resize: Option<f32> = None;
                let mut delete = false;
                if let Some(sel) = self.selected_decor
                    .and_then(|id| self.map.as_ref()
                        .and_then(|m| m.decor.iter().find(|i| i.id == id).copied()))
                {
                    let mut sz = sel.size as f32;
                    if ui.add(egui::Slider::new(&mut sz, 8.0..=220.0)
                        .text("Selected size")).changed() {
                        resize = Some(sz);
                    }
                    if ui.button("Delete selected icon").clicked() { delete = true; }
                }
                if resize.is_some() || delete {
                    if let Some(map) = &mut self.map {
                        let snap = map.snapshot();
                        let mut changed = false;
                        if let Some(sz) = resize {
                            if let Some(i) = map.decor.iter_mut()
                                .find(|i| Some(i.id) == self.selected_decor) {
                                changed = (i.size - sz as f64).abs() > 0.01;
                                i.size = sz as f64;
                            }
                        }
                        if delete {
                            let before = map.decor.len();
                            map.decor.retain(|i| Some(i.id) != self.selected_decor);
                            changed = map.decor.len() != before;
                            if changed { self.selected_decor = None; }
                        }
                        if changed {
                            // One undo entry per slider burst.
                            if delete || !self.decor_resize_undo_taken {
                                push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                self.decor_resize_undo_taken = true;
                            }
                            mark_dirty!(self);
                            self.status = "Decor updated — sidecar written on Save".into();
                        }
                    }
                }
                if ui.input(|i| i.pointer.any_released()) {
                    self.decor_resize_undo_taken = false;
                }
                ui.checkbox(&mut self.layers.decor, "Show decorative icons");
            }

            if let Some(map) = &mut self.map {
                ui.label(egui::RichText::new(format!(
                    "{} kingdoms · {} towns · {} rivers · {} routes",
                    map.active_states().count(), map.active_burgs().count(),
                    map.active_rivers().count(), map.active_routes().count()))
                    .color(MUTED).size(12.0));
                ui.horizontal(|ui| {
                    if ui.small_button("World…").on_hover_text("World climate / coordinates / transform").clicked() { open_world_pending = true; }
                    if ui.small_button("Label style…").clicked() { open_labels_pending = true; }
                    if ui.small_button("Generate names…").clicked() { open_names_pending = true; }
                });
                if !self.duplicate_cache.is_empty() && !self.duplicates_dismissed {
                    let text = format!("Duplicate names: {}", self.duplicate_cache.join(", "));
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(text)
                            .color(Color32::from_rgb(0xC9, 0x8A, 0x6B)).size(12.0));
                        if ui.small_button("✕").on_hover_text("Dismiss").clicked() {
                            self.duplicates_dismissed = true;
                        }
                    });
                }
                // Kingdoms
                section(ui, &format!("KINGDOMS — {}", map.name.to_uppercase()));
                let stats = map.state_stats();
                let mut states: Vec<_> = map.active_states().cloned().collect();
                states.sort_by(|a, b| a.name.cmp(&b.name));
                egui::ScrollArea::vertical()
                    .id_salt("kingdom-list")
                    .max_height(252.0)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for s in &states {
                    let (cells, towns) = stats.get(&s.id).copied().unwrap_or((0, 0));
                    let selected = self.paint_state == s.id;
                    let (rect, resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width() - 12.0, 24.0), Sense::click());
                    if selected || resp.hovered() {
                        ui.painter().rect_filled(rect, 4.0, if selected { ACTIVE_BG } else { CARD2 });
                    }
                    if selected {
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height())), 0.0, TEXT);
                    }
                    let sw = egui::Rect::from_min_size(rect.min + Vec2::new(8.0, 3.5), Vec2::splat(14.0));
                    ui.painter().rect_filled(sw, 3.0, c32(s.color));
                    ui.painter().with_clip_rect(rect).text(rect.min + Vec2::new(32.0, 10.5), egui::Align2::LEFT_CENTER,
                        format!("{} — {cells} cells · {towns} towns", s.name),
                        egui::FontId::proportional(13.0), TEXT);
                    resp.widget_info(|| egui::WidgetInfo::selected(
                        egui::accesskit::Role::Button, true, selected,
                        format!("Kingdom {} — {cells} cells, {towns} towns", s.name)));
                    if resp.has_focus() {
                        ui.painter().rect_stroke(rect, 4.0,
                            Stroke::new(1.5, ACCENT), egui::StrokeKind::Inside);
                    }
                    if resp.clicked()
                        || (resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                        self.paint_state = s.id;
                        self.hex_text = format!("#{:02x}{:02x}{:02x}", s.color[0], s.color[1], s.color[2]);
                        if self.tool == Tool::Select { self.tool = Tool::Kingdom; }
                    }
                }
                });
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_kingdom_name).hint_text("New kingdom name").desired_width(150.0));
                    if ui.button("+ Create").clicked() {
                        let name = if self.new_kingdom_name.trim().is_empty() {
                            "New Kingdom".to_string()
                        } else {
                            self.new_kingdom_name.trim().to_string()
                        };
                        if map.name_taken("kingdom", &name, 0) {
                            self.status = format!("Kingdom '{name}' already exists — pick another name");
                        } else {
                            let snap = map.snapshot();
                            let palette = [[0xC2,0xA5,0xCF],[0x8F,0xC8,0x9B],[0xE0,0xB0,0x7A],[0x7A,0xB5,0xD6],[0xD6,0x7A,0x9B]];
                            let color = palette[(map.states.len()) % palette.len()];
                            // Empty kingdom: seeding a disc would steal land
                            // (and maybe a capital) as a side effect.
                            self.paint_state = map.create_state(name, color, None);
                            if self.paint_state != 0 {
                                push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                self.tool = Tool::Kingdom;
                                mark_dirty!(self);
                                self.status = "Kingdom created empty — paint its territory".into();
                                self.hex_text = format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]);
                            }
                        }
                    }
                });
                ui.label("Selected kingdom name:");
                {
                    let snap = map.snapshot();
                    let cur = map.states.iter().find(|s| s.id == self.paint_state)
                        .map(|s| (s.id, s.name.clone()));
                    if let Some((sid, cur_name)) = cur {
                        let (gained, outcome) = rename_field(ui, map, "kingdom", sid, &cur_name, &mut self.rename_session);
                        if gained { self.text_undo_armed = true; }
                        match outcome {
                            RenameOutcome::Accepted(name) => {
                                if self.text_undo_armed {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                    self.text_undo_armed = false;
                                }
                                if let Some(s) = map.states.iter_mut().find(|s| s.id == sid) {
                                    // Keep "Kingdom of X" full names in sync.
                                    if s.full_name == s.name {
                                        s.full_name = name.clone();
                                    } else if let Some(prefix) = s.full_name.strip_suffix(&s.name.clone()) {
                                        s.full_name = format!("{prefix}{name}");
                                    }
                                    s.name = name;
                                }
                                mark_dirty!(self);
                            }
                            RenameOutcome::Duplicate(name) => {
                                self.duplicate_cache = map.duplicate_names();
                                if let Some(s) = map.states.iter_mut().find(|s| s.id == sid) { s.name = name.clone(); }
                                self.rename_session = None;
                                self.status = format!("Kingdom name refused (duplicate or empty) — restored '{name}'");
                            }
                            RenameOutcome::Unchanged | RenameOutcome::Cancelled => {}
                        }
                    }
                }
                ui.label("Colour (hex, exact):");
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    if let Some(s) = map.states.iter().find(|s| s.id == self.paint_state) {
                        ui.painter().rect_filled(rect, 4.0, c32(s.color));
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.hex_text).desired_width(90.0));
                    if ui.button("Apply").clicked() {
                        let snap = map.snapshot();
                        let ok = map.set_state_color_hex(self.paint_state, &self.hex_text.clone());
                        if ok { push_snapshot_raw(&mut self.undo, &mut self.redo, snap); }
                        if ok { mark_dirty!(self); }
                        self.status = if ok {
                            format!("Colour set to {}", self.hex_text)
                        } else {
                            "Invalid hex — use #rrggbb".into()
                        };
                    }
                    if ui.button("Delete").clicked() {
                        self.confirm_delete_kingdom = Some(self.paint_state);
                    }
                });

                if let Some(cur) = map.states.iter().find(|s| s.id == self.paint_state).map(|s| s.color) {
                    if let Some(c) = swatches(ui, cur) {
                        let snap = map.snapshot();
                        if map.set_state_color_hex(self.paint_state, &format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])) {
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                            mark_dirty!(self);
                            self.hex_text = format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
                        }
                    }
                }

                {
                    let snap = map.snapshot();
                    if let Some(st) = map.states.iter_mut().find(|s| s.id == self.paint_state) {
                        ui.label("Kingdom note:");
                        let resp = ui.add(egui::TextEdit::multiline(&mut st.note)
                            .hint_text("Lore, history… (saved in .map)").desired_rows(2));
                        if resp.gained_focus() { self.text_undo_armed = true; }
                        if resp.changed() {
                            if self.text_undo_armed {
                                push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                self.text_undo_armed = false;
                            }
                            mark_dirty!(self);
                        }
                    }
                }

                // Kingdom form / type / expansionism (Azgaar state editor)
                if let Some(st) = map.states.iter().find(|x| x.id == self.paint_state && !x.removed).cloned() {
                    ui.horizontal(|ui| {
                        ui.label("Form:");
                        let mut chosen: Option<&str> = None;
                        egui::ComboBox::from_id_salt("state-form").width(150.0)
                            .selected_text(format!("{} ({})", st.form_name, st.form))
                            .show_ui(ui, |ui| {
                                for (cat, names) in STATE_FORMS {
                                    ui.label(egui::RichText::new(cat).color(MUTED).small());
                                    for n in names {
                                        if ui.selectable_label(st.form_name == *n, *n).clicked() { chosen = Some(n); }
                                    }
                                }
                            });
                        if let Some(f) = chosen {
                            let snap = map.snapshot();
                            if map.set_state_form(st.id, f) {
                                push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                mark_dirty!(self);
                                self.status = format!("{} is now a {f}", st.name);
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Type:");
                        let mut kind = st.kind.clone();
                        egui::ComboBox::from_id_salt("state-type").width(110.0)
                            .selected_text(kind.clone()).show_ui(ui, |ui| {
                                for t in CULTURE_TYPES {
                                    ui.selectable_value(&mut kind, t.to_string(), t);
                                }
                            });
                        let mut exp = st.expansionism;
                        let resp = ui.add(egui::DragValue::new(&mut exp).speed(0.1)
                            .range(0.0..=99.0).prefix("expansion "));
                        if kind != st.kind || resp.drag_stopped() || resp.lost_focus() {
                            if kind != st.kind || (exp - st.expansionism).abs() > f64::EPSILON {
                                let snap = map.snapshot();
                                if map.set_state_props(st.id, &kind, exp) {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                    mark_dirty!(self);
                                }
                            }
                        }
                    });
                    ui.label(egui::RichText::new(format!("Full name: {}", st.full_name)).color(MUTED).small());
                }

                // Provinces + biomes
                section(ui, "PROVINCES");
                ui.label(egui::RichText::new("Province tool (P) paints inside the province's kingdom only.").color(MUTED).small());
                let provinces: Vec<_> = map.active_provinces().cloned().collect();
                if provinces.is_empty() {
                    ui.label(egui::RichText::new("No provinces yet — create one for the selected kingdom.").color(MUTED).small());
                }
                let prov_counts: std::collections::BTreeMap<u32, usize> = {
                    let mut m: std::collections::BTreeMap<u32, usize> = Default::default();
                    for c in &map.cells { if c.province != 0 { *m.entry(c.province).or_default() += 1; } }
                    m
                };
                if ui.selectable_label(self.erase_province_mode, "⌫ Erase province").clicked() {
                    self.erase_province_mode = true;
                    self.paint_province = 0;
                    self.tool = Tool::Province;
                    self.layers.provinces = true; self.preset = Preset::Custom;
                }
                for pr in &provinces {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        ui.painter().rect_filled(rect, 3.0, c32(pr.color));
                        let cells = prov_counts.get(&pr.id).copied().unwrap_or(0);
                        if ui.selectable_label(self.paint_province == pr.id,
                            format!("{} — {cells} cells", pr.name)).clicked() {
                            self.erase_province_mode = false;
                            self.paint_province = pr.id;
                            self.province_hex_text = format!("#{:02x}{:02x}{:02x}", pr.color[0], pr.color[1], pr.color[2]);
                            self.tool = Tool::Province;
                            self.layers.provinces = true; self.preset = Preset::Custom;
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_province_name)
                        .hint_text("New province").desired_width(130.0));
                    if ui.button("+ Create").clicked() {
                        if self.paint_state == 0 {
                            self.status = "Select a kingdom first — provinces belong to one".into();
                        } else {
                        let name = if self.new_province_name.trim().is_empty() {
                            "New Province".to_string()
                        } else { self.new_province_name.trim().to_string() };
                        if map.name_taken("province", &name, 0) {
                            self.status = format!("Province '{name}' already exists — pick another name");
                        } else {
                        let snap = map.snapshot();
                        let palette = [[0xE0,0xB0,0x7A],[0x8F,0xC8,0x9B],[0x7A,0xB5,0xD6],[0xC2,0xA5,0xCF]];
                        let color = palette[map.provinces.len() % palette.len()];
                        let created = map.create_province(name, color, self.paint_state);
                        if created != 0 {
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                        self.paint_province = created;
                        self.province_hex_text = format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]);
                        self.tool = Tool::Province;
                        self.layers.provinces = true; self.preset = Preset::Custom;
                        mark_dirty!(self);
                        self.status = "Province created — paint it inside its kingdom".into();
                        }
                        }
                        }
                    }
                });
                if self.paint_province != 0 {
                    let snap = map.snapshot();
                    let mut delete_prov = false;
                    if let Some(cur_name) = map.provinces.iter()
                        .find(|p| p.id == self.paint_province && !p.removed).map(|p| p.name.clone()) {
                        ui.label("Province name:");
                        let (gained, outcome) = rename_field(ui, map, "province", self.paint_province, &cur_name, &mut self.rename_session);
                        if gained { self.text_undo_armed = true; }
                        match outcome {
                            RenameOutcome::Accepted(name) => {
                                if self.text_undo_armed {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap.clone());
                                    self.text_undo_armed = false;
                                }
                                if let Some(pr) = map.provinces.iter_mut().find(|p| p.id == self.paint_province) {
                                    pr.name = name;
                                }
                                mark_dirty!(self);
                            }
                            RenameOutcome::Duplicate(name) => {
                                self.duplicate_cache = map.duplicate_names();
                                if let Some(pr) = map.provinces.iter_mut().find(|p| p.id == self.paint_province) { pr.name = name.clone(); }
                                self.rename_session = None;
                                self.status = format!("Province name refused (duplicate or empty) — restored '{name}'");
                            }
                            RenameOutcome::Unchanged | RenameOutcome::Cancelled => {}
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.province_hex_text).desired_width(90.0));
                        if ui.button("Apply hex").clicked() {
                            let snap = map.snapshot();
                            let ok = map.set_province_color_hex(self.paint_province, &self.province_hex_text.clone());
                            if ok { push_snapshot_raw(&mut self.undo, &mut self.redo, snap); }
                            if ok { mark_dirty!(self); }
                            self.status = if ok { "Province colour set".into() } else { "Invalid hex — use #rrggbb".into() };
                        }
                        if ui.button("Delete").clicked() { delete_prov = true; }
                    });
                    if delete_prov {
                        let snap = map.snapshot();
                        if map.delete_province(self.paint_province) {
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                            self.paint_province = 0;
                            mark_dirty!(self);
                            self.status = "Province deleted (undo available)".into();
                        }
                    }
                }
                section(ui, "BIOMES");
                ui.label(egui::RichText::new("Biome tool (E) paints land only; Marine is refused on land.").color(MUTED).small());
                let biomes: Vec<_> = map.biomes.iter().filter(|b| b.id != 0).cloned().collect();
                ui.horizontal_wrapped(|ui| {
                    let erase_active = self.paint_biome == 0;
                    let erase_btn = egui::Button::new(egui::RichText::new(format!("⌫ Erase → {}", map.biomes.iter().find(|b| b.id == map.default_land_biome()).map(|b| b.name.clone()).unwrap_or_default())).size(11.0)
                            .color(TEXT))
                        .corner_radius(CornerRadius::same(6))
                        .fill(if erase_active { ACTIVE_BG } else { CARD2 });
                    if ui.add(erase_btn).clicked() {
                        self.paint_biome = 0;
                        self.tool = Tool::Biome;
                        self.layers.biomes = true; self.preset = Preset::Custom;
                    }
                    for b in &biomes {
                        let active = self.paint_biome == b.id;
                        let btn = egui::Button::new(egui::RichText::new(&b.name).size(11.0)
                                .color(TEXT))
                            .corner_radius(CornerRadius::same(6))
                            .fill(if active { Color32::from_rgb(0xE8,0xDF,0xC8) } else { Color32::from_rgb(0xDD,0xD3,0xBC) })
                            .stroke(Stroke::new(1.0, c32(b.color)));
                        if ui.add(btn).clicked() {
                            self.paint_biome = b.id;
                            self.tool = Tool::Biome;
                            self.layers.biomes = true; self.preset = Preset::Custom;
                        }
                    }
                });

                // Cultures
                section(ui, "CULTURES");
                let cultures: Vec<_> = map.active_cultures().cloned().collect();
                for c in &cultures {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        ui.painter().rect_filled(rect, 3.0, c32(c.color));
                        if ui.selectable_label(self.paint_culture == c.id, &c.name).clicked() {
                            self.paint_culture = c.id;
                            self.culture_hex_text = format!("#{:02x}{:02x}{:02x}", c.color[0], c.color[1], c.color[2]);
                            self.tool = Tool::Culture;
                            self.layers.cultures = true;
                            self.layers.kingdoms = false;
                            self.preset = Preset::Custom;
                        }
                    });
                }
                {
                    let snap = map.snapshot();
                    if let Some(cur_name) = map.cultures.iter()
                        .find(|c| c.id == self.paint_culture).map(|c| c.name.clone()) {
                        ui.label("Culture name:");
                        let (gained, outcome) = rename_field(ui, map, "culture", self.paint_culture, &cur_name, &mut self.rename_session);
                        if gained { self.text_undo_armed = true; }
                        match outcome {
                            RenameOutcome::Accepted(name) => {
                                if self.text_undo_armed {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                    self.text_undo_armed = false;
                                }
                                if let Some(c) = map.cultures.iter_mut().find(|c| c.id == self.paint_culture) {
                                    c.name = name;
                                }
                                mark_dirty!(self);
                            }
                            RenameOutcome::Duplicate(name) => {
                                self.duplicate_cache = map.duplicate_names();
                                if let Some(c) = map.cultures.iter_mut().find(|c| c.id == self.paint_culture) { c.name = name.clone(); }
                                self.rename_session = None;
                                self.status = format!("Culture name refused (duplicate or empty) — restored '{name}'");
                            }
                            RenameOutcome::Unchanged | RenameOutcome::Cancelled => {}
                        }
                    }
                }

                ui.label("Culture colour (hex, exact):");
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    if let Some(c) = map.cultures.iter().find(|c| c.id == self.paint_culture) {
                        ui.painter().rect_filled(rect, 4.0, c32(c.color));
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.culture_hex_text).desired_width(90.0));
                    if ui.button("Apply").clicked() {
                        let snap = map.snapshot();
                        let ok = map.set_culture_color_hex(self.paint_culture, &self.culture_hex_text.clone());
                        if ok { push_snapshot_raw(&mut self.undo, &mut self.redo, snap); }
                        if ok { mark_dirty!(self); }
                        self.status = if ok { format!("Culture colour {}", self.culture_hex_text) }
                            else { "Invalid hex — use #rrggbb".into() };
                    }
                });
                if let Some(cur) = map.cultures.iter().find(|c| c.id == self.paint_culture).map(|c| c.color) {
                    if let Some(c) = swatches(ui, cur) {
                        let snap = map.snapshot();
                        if map.set_culture_color_hex(self.paint_culture, &format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])) {
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                            mark_dirty!(self);
                            self.culture_hex_text = format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
                        }
                    }
                }

                if let Some(cu) = map.cultures.iter().find(|x| x.id == self.paint_culture && !x.removed).cloned() {
                    ui.horizontal(|ui| {
                        ui.label("Type:");
                        let mut kind = cu.kind.clone();
                        egui::ComboBox::from_id_salt("culture-type").width(110.0)
                            .selected_text(kind.clone()).show_ui(ui, |ui| {
                                for t in CULTURE_TYPES {
                                    ui.selectable_value(&mut kind, t.to_string(), t);
                                }
                            });
                        let mut exp = cu.expansionism;
                        let resp = ui.add(egui::DragValue::new(&mut exp).speed(0.1)
                            .range(0.0..=99.0).prefix("expansion "));
                        if kind != cu.kind || resp.drag_stopped() || resp.lost_focus() {
                            if kind != cu.kind || (exp - cu.expansionism).abs() > f64::EPSILON {
                                let snap = map.snapshot();
                                if map.set_culture_props(cu.id, &kind, exp, &cu.code) {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                    mark_dirty!(self);
                                }
                            }
                        }
                    });
                }

                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_culture_name)
                        .hint_text("New culture name").desired_width(120.0));
                    if ui.button(if self.placing_culture { "Click land…" } else { "New culture" }).clicked() {
                        if self.new_culture_name.trim().is_empty() {
                            self.status = "Name the new culture first".into();
                        } else {
                            self.placing_culture = true;
                            self.tool = Tool::Culture;
                            self.status = "Click land to centre the new culture (Esc cancels)".into();
                        }
                    }
                    if ui.button("Delete culture").clicked() {
                        let snap = map.snapshot();
                        if map.delete_culture(self.paint_culture) {
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                            mark_dirty!(self);
                            self.paint_culture = map.active_cultures().next().map(|c| c.id).unwrap_or(0);
                            self.status = "Culture deleted — its land/towns are Wildlands now (undo available)".into();
                        }
                    }
                });

                // Rivers / routes (select on canvas with River/Route tool)
                section(ui, "RIVERS & ROUTES");
                ui.label(egui::RichText::new("River tool (R) / Route tool (U): click to select. New/Edit: click waypoints, drag route points, Finish applies.").color(MUTED).small());
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_river_name)
                        .hint_text("New river name").desired_width(110.0));
                    if ui.button("New river").clicked() {
                        self.draft_river = Some(Vec::new());
                        self.draft_edit_river = None;
                        self.tool = Tool::River;
                        self.layers.rivers = true;
                        self.status = "Click source, then waypoints downstream to the mouth".into();
                    }
                });
                if let Some(draft) = &self.draft_river {
                    ui.label(format!("River draft: {} waypoint(s)", draft.len()));
                    ui.horizontal(|ui| {
                        if ui.button("Undo point").clicked() {
                            if let Some(d) = &mut self.draft_river { d.pop(); }
                        }
                        if ui.button("Finish river").clicked() {
                            let waypoints = self.draft_river.clone().unwrap_or_default();
                            match map.chain_through(&waypoints, true) {
                                Some(cells) => {
                                    let snap = map.snapshot();
                                    let done = match self.draft_edit_river {
                                        Some(id) => map.set_river_cells(id, cells).then_some(id),
                                        None => map.create_river(cells, self.new_river_name.clone()),
                                    };
                                    match done {
                                        Some(id) => {
                                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                            mark_dirty!(self);
                                            self.selected_river = Some(id);
                                            self.draft_river = None;
                                            self.draft_edit_river = None;
                                            self.status = "River saved to map (undo available)".into();
                                        }
                                        None => self.status = "River refused: name it, source on land, 2+ distinct cells".into(),
                                    }
                                }
                                None => self.status = "No land path through those waypoints".into(),
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.draft_river = None;
                            self.draft_edit_river = None;
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_route_name)
                        .hint_text("New route name").desired_width(110.0));
                    egui::ComboBox::from_id_salt("new-route-group").width(84.0)
                        .selected_text(self.new_route_group.clone()).show_ui(ui, |ui| {
                            for t in ROUTE_GROUPS { ui.selectable_value(&mut self.new_route_group, t.to_string(), t); }
                        });
                    if ui.button("New route").clicked() {
                        self.draft_route = Some(Vec::new());
                        self.draft_edit_route = None;
                        self.tool = Tool::Route;
                        self.layers.routes = true;
                        self.status = "Click route points (drag to move, Esc cancels)".into();
                    }
                });
                if let Some(draft) = &self.draft_route {
                    ui.label(format!("Route draft: {} point(s)", draft.len()));
                    ui.horizontal(|ui| {
                        if ui.button("Undo point").clicked() {
                            if let Some(d) = &mut self.draft_route { d.pop(); }
                        }
                        if ui.button("Finish route").clicked() {
                            let points = self.draft_route.clone().unwrap_or_default();
                            let snap = map.snapshot();
                            let done = match self.draft_edit_route {
                                Some(id) => map.set_route_points(id, points).then_some(id),
                                None => map.create_route(points, &self.new_route_group.clone(),
                                    self.new_route_name.clone()),
                            };
                            match done {
                                Some(id) => {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                    mark_dirty!(self);
                                    self.selected_route = Some(id);
                                    self.draft_route = None;
                                    self.draft_edit_route = None;
                                    self.status = "Route saved to map (undo available)".into();
                                }
                                None => self.status = "Route needs 2+ points".into(),
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.draft_route = None;
                            self.draft_edit_route = None;
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button("Route between selected town + capital").clicked() {
                        match (self.selected_burg, self.selected_burg
                            .and_then(|id| map.burgs.iter().find(|b| b.id == id).map(|b| b.state))
                            .and_then(|st| map.capitals().into_iter().find(|b| b.state == st).map(|b| b.id))) {
                            (Some(from), Some(to)) if from != to => {
                                let snap = map.snapshot();
                                match map.create_route_between_burgs(from, to,
                                    &self.new_route_group.clone(), self.new_route_name.clone()) {
                                    Some(id) => {
                                        push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                        mark_dirty!(self);
                                        self.selected_route = Some(id);
                                        self.layers.routes = true;
                                        self.status = "Route built along cheapest cell path".into();
                                    }
                                    None => self.status = "No path between those towns for that group".into(),
                                }
                            }
                            _ => self.status = "Select a non-capital town first (Towns tool)".into(),
                        }
                    }
                });
                if let Some(id) = self.selected_river {
                    let snap = map.snapshot();
                    let mut delete = false;
                    if let Some((len, cur_name)) = map.rivers.iter()
                        .find(|r| r.id == id && !r.removed).map(|r| (r.length, r.name.clone())) {
                        ui.label(format!("River · {:.0} {}", len * map.distance_scale, map.distance_unit));
                        let (gained, outcome) = rename_field(ui, map, "river", id, &cur_name, &mut self.rename_session);
                        if gained { self.text_undo_armed = true; }
                        match outcome {
                            RenameOutcome::Accepted(name) => {
                                if self.text_undo_armed {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap.clone());
                                    self.text_undo_armed = false;
                                }
                                if let Some(r) = map.rivers.iter_mut().find(|r| r.id == id) { r.name = name; }
                                mark_dirty!(self);
                            }
                            RenameOutcome::Duplicate(name) => {
                                self.duplicate_cache = map.duplicate_names();
                                if let Some(r) = map.rivers.iter_mut().find(|r| r.id == id) { r.name = name.clone(); }
                                self.rename_session = None;
                                self.status = format!("River name refused (duplicate or empty) — restored '{name}'");
                            }
                            RenameOutcome::Unchanged | RenameOutcome::Cancelled => {}
                        }
                        if let Some(rv) = map.rivers.iter().find(|r| r.id == id).cloned() {
                            ui.horizontal(|ui| {
                                ui.label("Group:");
                                let mut g = rv.group.clone();
                                egui::ComboBox::from_id_salt("river-group").width(110.0)
                                    .selected_text(g.clone()).show_ui(ui, |ui| {
                                        for t in RIVER_GROUPS { ui.selectable_value(&mut g, t.to_string(), t); }
                                    });
                                if g != rv.group {
                                    let snap = map.snapshot();
                                    if map.set_river_group(id, &g) {
                                        push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                        mark_dirty!(self);
                                    }
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            if ui.button("Edit course").clicked() {
                                if let Some(r) = map.rivers.iter().find(|r| r.id == id) {
                                    // Waypoints: source, every 4th cell, mouth.
                                    let mut wp: Vec<usize> = r.cells.iter().step_by(4).copied().collect();
                                    if wp.last() != r.cells.last() {
                                        if let Some(&last) = r.cells.last() { wp.push(last); }
                                    }
                                    self.draft_river = Some(wp);
                                    self.draft_edit_river = Some(id);
                                    self.tool = Tool::River;
                                    self.status = "Click to add waypoints, Undo point removes, Finish re-courses".into();
                                }
                            }
                            if ui.button("Delete river").clicked() { delete = true; }
                        });
                    }
                    if delete {
                        let snap = map.snapshot();
                        let n = map.delete_river(id);
                        if n > 0 {
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                            self.selected_river = None;
                            mark_dirty!(self);
                            self.status = if n == 1 { "River deleted (undo available)".into() }
                                else { format!("River + {} tributaries deleted (undo available)", n - 1) };
                        }
                    }
                }
                if let Some(id) = self.selected_route {
                    let snap = map.snapshot();
                    let mut delete = false;
                    if let Some((group, cur_name)) = map.routes.iter()
                        .find(|r| r.id == id && !r.removed).map(|r| (r.group.clone(), r.name.clone())) {
                        ui.label(format!("Route · {}", group));
                        let (gained, outcome) = rename_field(ui, map, "route", id, &cur_name, &mut self.rename_session);
                        if gained { self.text_undo_armed = true; }
                        match outcome {
                            RenameOutcome::Accepted(name) => {
                                if self.text_undo_armed {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap.clone());
                                    self.text_undo_armed = false;
                                }
                                if let Some(r) = map.routes.iter_mut().find(|r| r.id == id) { r.name = name; }
                                mark_dirty!(self);
                            }
                            RenameOutcome::Duplicate(name) => {
                                self.duplicate_cache = map.duplicate_names();
                                if let Some(r) = map.routes.iter_mut().find(|r| r.id == id) { r.name = name.clone(); }
                                self.rename_session = None;
                                self.status = format!("Route name refused (duplicate or empty) — restored '{name}'");
                            }
                            RenameOutcome::Unchanged | RenameOutcome::Cancelled => {}
                        }
                        ui.horizontal(|ui| {
                            ui.label("Group:");
                            let mut g = group.clone();
                            egui::ComboBox::from_id_salt("route-group").width(110.0)
                                .selected_text(g.clone()).show_ui(ui, |ui| {
                                    for t in ROUTE_GROUPS { ui.selectable_value(&mut g, t.to_string(), t); }
                                });
                            if g != group {
                                let snap = map.snapshot();
                                if map.set_route_group(id, &g) {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                    mark_dirty!(self);
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.button("Edit points").clicked() {
                                if let Some(r) = map.routes.iter().find(|r| r.id == id) {
                                    self.draft_route = Some(r.points.clone());
                                    self.draft_edit_route = Some(id);
                                    self.tool = Tool::Route;
                                    self.status = "Drag points to move, click map to add, Finish applies".into();
                                }
                            }
                            if ui.button("Delete route").clicked() { delete = true; }
                        });
                    }
                    if delete {
                        let snap = map.snapshot();
                        if map.delete_route(id) {
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                            self.selected_route = None;
                            mark_dirty!(self);
                            self.status = "Route deleted (undo available)".into();
                        }
                    }
                }

                // Towns
                section(ui, "TOWNS");
                ui.label(egui::RichText::new("Towns tool: click map to add, click a town to select, drag to move.").color(MUTED).small());
                ui.horizontal(|ui| {
                    ui.label("New town:");
                    ui.add(egui::TextEdit::singleline(&mut self.new_town_name).desired_width(110.0));
                });
                if let Some(id) = self.selected_burg {
                    let mut make_capital = false;
                    let mut delete = false;
                    let snap = map.snapshot();
                    if let Some((cur_name, capital)) = map.burgs.iter()
                        .find(|b| b.id == id && !b.removed).map(|b| (b.name.clone(), b.capital)) {
                        ui.label(format!("Selected: {}{}", cur_name, if capital { " (capital)" } else { "" }));
                        let (gained, outcome) = rename_field(ui, map, "town", id, &cur_name, &mut self.rename_session);
                        if gained { self.text_undo_armed = true; }
                        match outcome {
                            RenameOutcome::Accepted(name) => {
                                if self.text_undo_armed {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap.clone());
                                    self.text_undo_armed = false;
                                }
                                if let Some(b) = map.burgs.iter_mut().find(|b| b.id == id) { b.name = name; }
                                mark_dirty!(self);
                            }
                            RenameOutcome::Duplicate(name) => {
                                self.duplicate_cache = map.duplicate_names();
                                if let Some(b) = map.burgs.iter_mut().find(|b| b.id == id) { b.name = name.clone(); }
                                self.rename_session = None;
                                self.status = format!("Town name refused (duplicate or empty) — restored '{name}'");
                            }
                            RenameOutcome::Unchanged | RenameOutcome::Cancelled => {}
                        }
                    }
                    if let Some(b) = map.burgs.iter_mut().find(|b| b.id == id && !b.removed) {
                        ui.horizontal(|ui| {
                            ui.label("Population (k):");
                            let resp = ui.add(egui::DragValue::new(&mut b.population).speed(0.1).range(0.0..=500.0));
                            if resp.drag_started() {
                                push_snapshot_raw(&mut self.undo, &mut self.redo, snap.clone());
                            }
                            if resp.changed() {
                                mark_dirty!(self);
                            }
                        });
                        ui.label("Town note:");
                        let resp = ui.add(egui::TextEdit::multiline(&mut b.note)
                            .hint_text("Lore, trade, secrets…").desired_rows(2));
                        if resp.gained_focus() { self.text_undo_armed = true; }
                        if resp.changed() {
                            if self.text_undo_armed {
                                push_snapshot_raw(&mut self.undo, &mut self.redo, snap.clone());
                                self.text_undo_armed = false;
                            }
                            mark_dirty!(self);
                        }
                        if !b.capital {
                            ui.horizontal(|ui| {
                                ui.label("Group:");
                                let mut g = if b.group.is_empty() { "town".to_string() } else { b.group.clone() };
                                let before = g.clone();
                                egui::ComboBox::from_id_salt("burg-group").width(110.0)
                                    .selected_text(g.clone()).show_ui(ui, |ui| {
                                        for t in BURG_GROUPS.iter().skip(1) {
                                            ui.selectable_value(&mut g, t.to_string(), *t);
                                        }
                                    });
                                if g != before {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap.clone());
                                    b.group = g; mark_dirty!(self);
                                }
                            });
                        }
                        if !b.capital && ui.button("Make capital of its kingdom").clicked() {
                            make_capital = true;
                        }
                        if ui.button("Delete town").clicked() {
                            delete = true;
                        }
                    }
                    if make_capital {
                        let snap = map.snapshot();
                        if map.set_capital(id) {
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                            mark_dirty!(self);
                            self.status = "Capital reassigned".into();
                        }
                    }
                    if delete {
                        let snap = map.snapshot();
                        if map.delete_burg(id) {
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                            self.selected_burg = None;
                            mark_dirty!(self);
                            self.status = "Town deleted (undo available)".into();
                        } else {
                            self.status = "Capitals cannot be deleted — reassign capital first".into();
                        }
                    }
                }
                section(ui, "MAP SETTINGS");
                ui.horizontal(|ui| {
                    ui.label("Scale:");
                    let mut scale = map.distance_scale;
                    let resp = ui.add(egui::DragValue::new(&mut scale).speed(0.01)
                        .range(0.01..=1000.0).suffix(format!(" {} / unit", map.distance_unit)));
                    if resp.drag_stopped() || resp.lost_focus() {
                        if (scale - map.distance_scale).abs() > f64::EPSILON {
                            let snap = map.snapshot();
                            let unit = map.distance_unit.clone();
                            if map.set_distance(scale, &unit) {
                                push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                mark_dirty!(self);
                                self.status = format!("Scale set: 1 unit = {scale} {unit}");
                            }
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Unit:");
                    let mut unit = map.distance_unit.clone();
                    let resp = ui.add(egui::TextEdit::singleline(&mut unit).desired_width(70.0));
                    if resp.lost_focus() && unit.trim() != map.distance_unit {
                        let snap = map.snapshot();
                        let scale = map.distance_scale;
                        if map.set_distance(scale, &unit) {
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                            mark_dirty!(self);
                        } else { self.status = "Unit refused (empty or too long)".into(); }
                    }
                });
                ui.label(egui::RichText::new(format!(
                    "Canvas {:.0}×{:.0} · {:.0}×{:.0} {}",
                    map.width, map.height,
                    map.width * map.distance_scale, map.height * map.distance_scale,
                    map.distance_unit)).color(MUTED).small());
                ui.label(egui::RichText::new(format!(
                    "{:.1}°{}–{:.1}°{} · {:.1}°{}–{:.1}°{} · equator {:.0}°C · precip {:.0}%",
                    map.world.lat_n.abs(), if map.world.lat_n >= 0.0 { "N" } else { "S" },
                    map.world.lat_s.abs(), if map.world.lat_s >= 0.0 { "N" } else { "S" },
                    map.world.lon_w.abs(), if map.world.lon_w >= 0.0 { "E" } else { "W" },
                    map.world.lon_e.abs(), if map.world.lon_e >= 0.0 { "E" } else { "W" },
                    map.world.equator, map.world.precipitation)).color(MUTED).small());
                ui.label(
                    egui::RichText::new(format!(
                        "{} towns · {} rivers · {} routes · {} cultures · {} provinces",
                        map.active_burgs().count(),
                        map.active_rivers().count(),
                        map.active_routes().count(),
                        map.active_cultures().count(),
                        map.provinces.iter().filter(|p| p.id != 0 && !p.removed).count()
                    ))
                    .color(MUTED)
                    .small(),
                );
            }

        });
        if open_world_pending { self.open_world(); }
        if open_labels_pending { self.open_labels(); }
        if open_names_pending { self.open_names(); }
        egui::ScrollArea::vertical().id_salt("layers-scroll").max_height(layers_h)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
            // Compressed so wash + Provinces + Contours sit above the
            // fold even at 900x650: tight rows, wash slider first.
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(8.0);
            ui.label(egui::RichText::new("LAYERS").color(MUTED).size(12.0).strong());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Labels").color(MUTED).size(12.0));
                for (tier, label) in [(0u8, "Minimal"), (1, "Standard"), (2, "Full")] {
                    if ui.selectable_label(self.layers.label_density == tier, label)
                        .on_hover_text("Atlas + map label density: minimal = kingdoms/capitals, standard = + larger towns, full = everything")
                        .clicked() {
                        self.layers.label_density = tier;
                    }
                }
            });
            if self.layers.kingdoms {
                let mut alpha = self.layers.kingdom_alpha as f32;
                if ui.add(egui::Slider::new(&mut alpha, 0.0..=0.85).text("Kingdom wash")).changed() {
                    self.layers.kingdom_alpha = alpha as f64;
                }
            }
            let mut changed = false;
            ui.columns(3, |cols| {
                for c in cols.iter_mut() { c.spacing_mut().item_spacing.y = 2.0; }
                changed |= cols[0].checkbox(&mut self.layers.terrain, "Terrain").changed();
                changed |= cols[0].checkbox(&mut self.layers.kingdoms, "Kingdoms").changed();
                changed |= cols[0].checkbox(&mut self.layers.borders, "Borders").changed();
                changed |= cols[0].checkbox(&mut self.layers.provinces, "Provinces").changed();
                changed |= cols[0].checkbox(&mut self.layers.grid, "Grid").changed();
                changed |= cols[1].checkbox(&mut self.layers.cultures, "Cultures").changed();
                changed |= cols[1].checkbox(&mut self.layers.biomes, "Biomes").changed();
                changed |= cols[1].checkbox(&mut self.layers.rivers, "Rivers").changed();
                changed |= cols[1].checkbox(&mut self.layers.routes, "Routes").changed();
                changed |= cols[1].checkbox(&mut self.layers.legend, "Legend").changed();
                changed |= cols[2].checkbox(&mut self.layers.towns, "Towns").changed();
                changed |= cols[2].checkbox(&mut self.layers.labels, "Labels").changed();
                changed |= cols[2].checkbox(&mut self.layers.contours, "Contours").changed();
                changed |= cols[2].checkbox(&mut self.layers.hillshade, "Hillshade").changed();
                changed |= cols[2].checkbox(&mut self.layers.relief, "Relief").changed();
                changed |= cols[2].checkbox(&mut self.layers.decor, "Decor icons").changed();
            });
            ui.checkbox(&mut self.layers.hand_icons,
                "Hand-drawn icons (castle/town/port, inked relief)");
            if !self.view3d_on {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("TOPOGRAPHY PALETTE").color(MUTED).size(12.0).strong());
                for (i, pal) in PALETTES.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let active = self.layers.palette == i;
                        let needs_write = self.map.as_ref()
                            .map(|m| !m.palette_is_saved()).unwrap_or(false);
                        if ui.selectable_label(active, pal.name).clicked()
                            && (!active || needs_write) {
                            let changed = self.map.as_mut()
                                .map(|m| {
                                    let snap = m.snapshot();
                                    if m.set_palette(i) { Some(snap) } else { None }
                                }).unwrap_or(None);
                            if let Some(snap) = changed {
                                push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                mark_dirty!(self);
                            }
                            self.layers.palette = i;
                            self.terrain_cache = None; self.scene3d_cache = None; self.relief_cache = None;
                            self.status = format!("Palette {} — saved as Azgaar heightmap scheme on save", pal.name);
                        }
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(110.0, 10.0), Sense::hover());
                        let stops: Vec<[u8; 3]> = pal.land_high_low.iter()
                            .chain(pal.water_shallow_deep.iter()).copied().collect();
                        let sw = rect.width() / stops.len() as f32;
                        for (j, c) in stops.iter().enumerate() {
                            ui.painter().rect_filled(egui::Rect::from_min_size(
                                egui::pos2(rect.min.x + j as f32 * sw, rect.min.y),
                                egui::vec2(sw, rect.height())), 0.0, c32(*c));
                        }
                    });
                }
            }

            if self.layers.relief {
                // Density/size edit the map (saved to Azgaar style
                // options); regenerate rewrites the stored relief
                // record on save instead of preserving Azgaar's.
                let mut density = self.layers.relief_density as f32;
                let mut size = self.layers.relief_size as f32;
                let mut regen = self.map.as_ref().map(|m| m.relief_regenerate).unwrap_or(false);
                let mut edited = false;
                edited |= ui.add(egui::Slider::new(&mut density, 0.05..=4.0)
                    .text("Relief density")).changed();
                edited |= ui.add(egui::Slider::new(&mut size, 0.4..=2.0)
                    .text("Relief size")).changed();
                edited |= ui.checkbox(&mut regen,
                    "Regenerate relief in Azgaar file on save").changed();
                if edited {
                    if !self.relief_undo_taken {
                        self.push_undo();
                        self.relief_undo_taken = true;
                    }
                    self.layers.relief_density = density as f64;
                    self.layers.relief_size = size as f64;
                    if let Some(map) = &mut self.map {
                        if map.set_relief(density as f64, size as f64, regen) {
                            mark_dirty!(self);
                        }
                    }
                    self.relief_cache = None;
                }
                if ui.input(|i| i.pointer.any_released()) {
                    self.relief_undo_taken = false;
                }
                if let Some(map) = &self.map {
                    let derived = self.relief_cache.as_ref().map(|(_, v)| v.len());
                    let msg = if regen {
                        match derived {
                            Some(d) => format!(
                                "{} derived icons will replace {} stored Azgaar icons on save",
                                d, map.relief_stored_count),
                            None => format!(
                                "Derived icons will replace {} stored Azgaar icons on save",
                                map.relief_stored_count),
                        }
                    } else {
                        format!(
                            "Preview only here: {} stored Azgaar icons preserved on save; density/size options saved for Azgaar regeneration",
                            map.relief_stored_count)
                    };
                    ui.label(egui::RichText::new(msg).color(MUTED).small());
                }
            }
            // Wash priority is exclusive; say so instead of surprising.
            let wash = if self.layers.biomes { Some("Biomes wash overrides cultures/provinces/kingdoms") }
                else if self.layers.cultures { Some("Cultures wash overrides provinces/kingdoms") }
                else if self.layers.provinces { Some("Provinces wash overrides kingdoms") }
                else { None };
            if let Some(w) = wash {
                ui.label(egui::RichText::new(w).color(MUTED).small());
            }
            if changed {
                self.preset = Preset::Custom;
            }
        });
    }


    /// Real-world compare + climate situate panel (pass 27).
    fn compare_panel(&mut self, ui: &mut egui::Ui) {
        use crate::earth;
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(egui::RichText::new("REAL-WORLD COMPARE").color(MUTED).size(12.0).strong());
        ui.horizontal_wrapped(|ui| {
            for r in earth::REGIONS {
                if ui.selectable_label(self.compare_slug == r.slug, r.name).clicked() {
                    self.compare_slug = r.slug.into();
                    self.fit_compare_pending = true;
                    if let Some(map) = &self.map {
                        self.compare_centre = (map.width / 2.0, map.height / 2.0);
                    }
                    self.view3d_on = false;
                }
            }
        });
        if let (Some(r), Some(map)) = (earth::region(&self.compare_slug), &self.map) {
            let (rw, rh) = earth::region_extent_km(r);
            let km = map.distance_scale.max(0.01);
            let (mw, mh) = (map.width * km, map.height * km);
            // Land area from Voronoi polygon areas (pack cells
            // are non-uniform; cell-count fraction overstates).
            let land_km2: f64 = map.cells.iter().filter(|c| c.is_land())
                .map(|c| {
                    let p = &c.polygon;
                    let a: f64 = (0..p.len()).map(|i| {
                        let (x0, y0) = p[i];
                        let (x1, y1) = p[(i + 1) % p.len()];
                        x0 * y1 - x1 * y0
                    }).sum::<f64>().abs() / 2.0;
                    a * km * km
                }).sum();
            ui.label(egui::RichText::new(format!(
                "{} {:.0}×{:.0} km · {:.2}M km² land\n{} {:.0}×{:.0} km · ~{:.2}M km² land ({:.0}% of {})",
                r.name, rw, rh, r.area_km2 / 1e6,
                map.name, mw, mh, land_km2 / 1e6,
                land_km2 / r.area_km2 * 100.0, r.name)).size(12.0));
            ui.label(egui::RichText::new(
                "Equal-area (true area) · drag outline to move · outlines simplified after Natural Earth (public domain)")
                .color(MUTED).size(11.0));
        }
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.compare_are_over, false, "Outline over map");
            ui.selectable_value(&mut self.compare_are_over, true, "Map over outline");
        });
        ui.horizontal(|ui| {
            ui.add(egui::Slider::new(&mut self.compare_opacity, 0.1..=0.9)
                .show_value(false));
            ui.label(format!("{:.0}% transparent", (1.0 - self.compare_opacity) * 100.0));
            if ui.button("Centre").clicked() {
                if let Some(map) = &self.map {
                    self.compare_centre = (map.width / 2.0, map.height / 2.0);
                }
            }
        });
        ui.add_space(4.0);
        ui.label(egui::RichText::new("CLIMATE SITUATE").color(MUTED).size(12.0).strong());
        // Slider range clamped so north/south stay on the
        // planet for this map's latitude span (pass 28).
        let lat_span = self.map.as_ref()
            .map(|m| (m.world.lat_n - m.world.lat_s).abs()).unwrap_or(15.0);
        let lat_max = (90.0 - lat_span / 2.0).max(0.0) as f32;
        self.climate_lat = self.climate_lat.clamp(-lat_max, lat_max);
        ui.horizontal(|ui| {
            ui.add(egui::Slider::new(&mut self.climate_lat, -lat_max..=lat_max)
                .show_value(false));
            ui.label(format!("centre {:.0}°{}", self.climate_lat.abs(),
                if self.climate_lat < 0.0 { "S" } else { "N" }));
            if ui.button("Map centre").on_hover_text(
                "Sync slider to the map's actual centre latitude").clicked() {
                if let Some(map) = &self.map {
                    self.climate_lat =
                        ((map.world.lat_n + map.world.lat_s) / 2.0) as f32;
                }
            }
        });
        if let Some(map) = &self.map {
            let span = (map.world.lat_n - map.world.lat_s).abs().max(1.0);
            let (north, centre, south) = (self.climate_lat as f64 + span / 2.0,
                self.climate_lat as f64, self.climate_lat as f64 - span / 2.0);
            for (label, lat) in [("north", north), ("centre", centre), ("south", south)] {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 10.0), Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, c32(earth::biome_color(lat)));
                    ui.label(egui::RichText::new(format!(
                        "{} {:.0}° · ~{:.0}°C · {}", label, lat,
                        earth::zonal_temp_c(lat), earth::biome_belt(lat))).size(12.0));
                });
            }
            ui.label(egui::RichText::new("Reference nature by latitude:").color(MUTED).size(11.0));
            for (label, lat) in earth::CLIMATE_REFS {
                ui.label(egui::RichText::new(format!(
                    "  {} {:.0}° · ~{:.0}°C · {}", label, lat,
                    earth::zonal_temp_c(*lat), earth::biome_belt(*lat)))
                    .color(MUTED).size(11.0));
            }
            ui.label(egui::RichText::new(
                "Zonal averages — altitude, currents and rainfall move real places around these belts.")
                .color(MUTED).size(11.0));
        }
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(self.view3d.climate_zones, "Globe climate zones")
                .on_hover_text("Colour the Earth globe by latitude biome belt").clicked() {
                self.view3d.climate_zones = !self.view3d.climate_zones;
                if self.view3d.climate_zones {
                    self.view3d_on = true;
                    self.view3d.mode = Mode3d::Globe;
                }
                self.scene3d_cache = None;
            }
            // Presets carry precipitation too (pass 30: Desert
            // belt at ARE precip made savanna, not desert) and
            // need a confirm click — they re-derive every biome.
            for (label, lat, precip) in [("Equatorial", 7.0f32, 150.0),
                    ("Desert belt", 23.0, 18.0), ("Temperate", 46.0, 58.0),
                    ("Boreal", 60.0, 42.0)] {
                if ui.button(label).on_hover_text(
                    "Preview climate preset (confirm before biomes change)").clicked() {
                    self.climate_lat = lat;
                    self.pending_climate_preset = Some((label, lat, precip));
                }
            }
        });
        if let Some((label, lat, precip)) = self.pending_climate_preset {
            ui.label(egui::RichText::new(format!(
                "Apply {label} (centre {lat:.0}°, precip {precip:.0}%)? Recomputes temperature and re-derives ALL biomes (hand-painted desert lost; undo available)."))
                .color(Color32::from_rgb(0xE8, 0xB4, 0x6A)).size(12.0));
            ui.horizontal(|ui| {
                if ui.button(format!("Apply {label}")).clicked() {
                    self.pending_climate_preset = None;
                    self.apply_climate_preset(lat as f64, precip);
                }
                if ui.button("Cancel").clicked() {
                    self.pending_climate_preset = None;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
        });
        ui.separator();
    }

    /// Climate preset: shift the map lat frame so its centre sits
    /// at `centre_lat`, recompute temperature/precip + biomes
    /// (undoable, via the same path as the World modal).
    fn apply_climate_preset(&mut self, centre_lat: f64, precip: f64) {
        if let Some(map) = &mut self.map {
            let mut w = map.world.clone();
            let span = (w.lat_n - w.lat_s).abs().max(1.0);
            w.lat_n = (centre_lat + span / 2.0).clamp(-89.0, 89.0);
            w.lat_s = (centre_lat - span / 2.0).clamp(-89.0, 89.0);
            // Unified anchors (pass 30): panel temps = applied
            // temps. Undo restores the map's previous anchors.
            w.equator = crate::earth::ZONAL_EQUATOR_C;
            w.north_pole = crate::earth::ZONAL_POLE_C;
            w.south_pole = crate::earth::ZONAL_POLE_C;
            w.precipitation = precip;
            if !w.valid() {
                self.status = "Climate preset refused (latitude out of range)".into();
                return;
            }
            let snap = map.snapshot();
            match map.set_world(w, true, true) {
                Some((changed, lo, hi)) => {
                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                    mark_dirty!(self);
                    self.terrain_cache = None;
                    self.scene3d_cache = None;
                    self.relief_cache = None;
                    self.status = format!(
                        "Climate preset centre {centre_lat:.0}° applied · temp {lo:.0}–{hi:.0}°C · {changed} biome cells (undo available)");
                }
                None => self.status = "Climate preset refused".into(),
            }
        }
    }

    /// Dedicated topography-palette + 3D controls, fixed at the
    /// inspector top in 3D mode so nothing hides below the fold.
    fn palette_3d_panel(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(egui::RichText::new("TOPOGRAPHY PALETTE").color(MUTED).size(12.0).strong());
        ui.columns(2, |cols| {
            for (i, pal) in PALETTES.iter().enumerate() {
                let col = &mut cols[i % 2];
                let active = self.layers.palette == i;
                col.horizontal(|ui| {
                    let needs_write = self.map.as_ref()
                        .map(|m| !m.palette_is_saved()).unwrap_or(false);
                    if ui.selectable_label(active, pal.name).clicked()
                        && (!active || needs_write) {
                        let changed = self.map.as_mut()
                            .map(|m| {
                                let snap = m.snapshot();
                                if m.set_palette(i) { Some(snap) } else { None }
                            }).unwrap_or(None);
                        if let Some(snap) = changed {
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                            mark_dirty!(self);
                        }
                        self.layers.palette = i;
                        self.terrain_cache = None; self.scene3d_cache = None; self.relief_cache = None;
                        self.scene3d_cache = None;
                        self.status = format!(
                            "Palette {} — exact in Azgaar on save (no sepia/blur)", pal.name);
                    }
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(30.0, 9.0), Sense::hover());
                    let stops: Vec<[u8; 3]> = pal.land_high_low.iter()
                        .chain(pal.water_shallow_deep.iter()).copied().collect();
                    let sw = rect.width() / stops.len() as f32;
                    for (j, c) in stops.iter().enumerate() {
                        ui.painter().rect_filled(egui::Rect::from_min_size(
                            egui::pos2(rect.min.x + j as f32 * sw, rect.min.y),
                            egui::vec2(sw, rect.height())), 0.0, c32(*c));
                    }
                });
            }
        });
        ui.add_space(4.0);
        ui.label(egui::RichText::new("3D VIEW").color(MUTED).size(12.0).strong());
        ui.horizontal(|ui| {
            // Surface only (Hubert): cross-section hidden.
            for (mode, short) in [(Mode3d::Atlas, "Atlas"), (Mode3d::TrueScale, "True"),
                                  (Mode3d::Globe, "Globe")] {
                if ui.selectable_label(self.view3d.mode == mode, short)
                    .on_hover_text(mode.label()).clicked() {
                    self.view3d.mode = mode;
                }
            }
        });
        let mut ex = self.view3d.exaggeration as f32;
        if ui.add(egui::Slider::new(&mut ex, 1.0..=60.0).text("Relief exaggeration")).changed() {
            self.view3d.exaggeration = ex as f64;
        }
        let mut az = self.view3d.light_azimuth as f32;
        if ui.add(egui::Slider::new(&mut az, 0.0..=360.0).text("Light azimuth")).changed() {
            self.view3d.light_azimuth = az as f64;
        }
        let mut el = self.view3d.light_elevation as f32;
        if ui.add(egui::Slider::new(&mut el, 5.0..=85.0).text("Light elevation")).changed() {
            self.view3d.light_elevation = el as f64;
        }
        if self.view3d.mode == Mode3d::Globe {
            ui.horizontal(|ui| {
                if ui.button("Whole Earth").clicked() {
                    self.view3d.zoom = 1.0; self.view3d.pan = (0.0, 0.0);
                    self.view3d.yaw = -0.5; self.view3d.pitch = 0.95;
                }
                if ui.button(format!("Zoom to {}", self.map.as_ref().map(|m| m.name.clone()).unwrap_or_default())).clicked() {
                    self.view3d.zoom = 7.0; self.view3d.pan = (0.0, 0.0);
                }
            });
            ui.label(egui::RichText::new("Earth Ø 12,742 km · circumference 40,075 km")
                .color(MUTED).size(12.0));
        }
        ui.horizontal(|ui| {
            for (cm, label) in [(ColourMode::Terrain, "Terrain"),
                                (ColourMode::Kingdom, "Kingdoms"),
                                (ColourMode::Biome, "Biomes")] {
                if ui.selectable_label(self.view3d.colour == cm, label).clicked() {
                    self.view3d.colour = cm;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.view3d.rivers, "Rivers");
            ui.checkbox(&mut self.view3d.routes, "Routes");
            ui.checkbox(&mut self.view3d.towns, "Towns");
            ui.checkbox(&mut self.view3d.labels, "Labels");
            ui.checkbox(&mut self.layers.decor, "Decor icons");
        });
        ui.horizontal(|ui| {
            if ui.button("Snapshot 3D PNG…").clicked() {
                self.commit_pending_rename();
                if let Some(map) = &self.map {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("PNG image", &["png"])
                        .set_file_name(format!("{}-3d.png", safe_file_stem(&map.name)))
                        .save_file()
                    {
                        let (map, layers, view) = (map.clone(), self.layers, self.view3d);
                        let ctx = ui.ctx().clone();
                        self.start_export(&ctx, "3D snapshot".into(), move |prog| {
                            if !prog.report(0.1, "rendering 3D") { return Err("cancelled".into()); }
                            let img = render_scene_png(&map, layers, &view, 1400, 1050);
                            if !prog.report(0.85, "encoding PNG") { return Err("cancelled".into()); }
                            save_image_atomic(&img, &p)?;
                            prog.report(1.0, "done");
                            Ok(format!("Exported 3D snapshot {}", p.display()))
                        });
                    }
                }
            }
        });
        ui.label(egui::RichText::new("Drag orbit · scroll zoom · right-drag pan")
            .color(MUTED).small());
        ui.separator();
    }

    fn canvas3d(&mut self, ui: &mut egui::Ui) {
        let (response, mut painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(
            egui::accesskit::Role::Canvas, true,
            "3D map view. Arrow keys orbit, plus and minus zoom, D returns to 2D."));
        let rect = response.rect;
        self.last_canvas = rect;
        painter.rect_filled(rect, 0.0, Color32::from_rgb(16, 20, 26));
        painter.set_clip_rect(rect);
        if response.dragged() {
            let d = response.drag_delta();
            if ui.input(|i| i.pointer.secondary_down()) {
                self.view3d.pan.0 += d.x as f64;
                self.view3d.pan.1 += d.y as f64;
            } else if self.view3d.mode != Mode3d::CrossSection {
                self.view3d.yaw += d.x as f64 * 0.008;
                self.view3d.pitch = (self.view3d.pitch + d.y as f64 * 0.008).clamp(0.05, 1.45);
            }
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.view3d.zoom = (self.view3d.zoom * (1.0 + scroll as f64 * 0.0015)).clamp(0.2, 40.0);
            }
        }
        let Some(map) = &self.map else {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER,
                &format!("No map loaded — {MOD}+O to open"),
                egui::FontId::proportional(20.0), Color32::DARK_GRAY);
            return;
        };
        // Cached grid + scene (pass 22 split): sampling the
        // terrain grid is orbit-invariant and cached separately;
        // orbit/zoom/pan/light/exaggeration only re-project.
        let scene = {
            use std::collections::hash_map::DefaultHasher;
            use std::hash::{Hash, Hasher};
            // Pass 23: generation counter replaces the O(cells)
            // checksum hashed every frame; mark_dirty!/after_load
            // bump it on every mutation/load.
            let checksum = self.map_generation;
            let v = &self.view3d;
            // Grid key: map content + colour inputs only. Mode
            // is excluded (grid is map-space; globe/flat/true
            // all project from it), as are orbit/light/exagg.
            let grid_key = {
                let mut hasher = DefaultHasher::new();
                (v.colour as u8, self.layers.palette, self.layers.terrain,
                 self.layers.hillshade, self.layers.kingdom_alpha.to_bits(),
                 checksum).hash(&mut hasher);
                hasher.finish()
            };
            let grid = match &self.grid3d_cache {
                Some((k, grid)) if *k == grid_key => grid.clone(),
                _ => {
                    let grid = std::rc::Rc::new(sample_grid(map, self.layers, &self.view3d));
                    self.grid3d_cache = Some((grid_key, grid.clone()));
                    grid
                }
            };
            let key = {
                let mut hasher = DefaultHasher::new();
                (v.mode as u8).hash(&mut hasher);
                for f in [v.yaw, v.pitch, v.zoom, v.pan.0, v.pan.1,
                          v.exaggeration, v.light_azimuth, v.light_elevation,
                          v.section_y, rect.width() as f64, rect.height() as f64] {
                    f.to_bits().hash(&mut hasher);
                }
                (v.rivers, v.routes, v.towns, v.labels, v.climate_zones, self.layers.decor, grid_key).hash(&mut hasher);
                map.name.hash(&mut hasher);
                hasher.finish()
            };
            match &self.scene3d_cache {
                Some((k, scene)) if *k == key => scene.clone(),
                _ => {
                    let scene = std::rc::Rc::new(build_scene_with_grid(
                        map, self.layers, &self.view3d,
                        rect.width() as f64, rect.height() as f64, &grid));
                    self.scene3d_cache = Some((key, scene.clone()));
                    scene
                }
            }
        };
        let mut mesh = egui::Mesh::default();
        for tri in &scene.tris {
            let base = mesh.vertices.len() as u32;
            for &(x, y) in &tri.pts {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: egui::pos2(rect.min.x + x as f32, rect.min.y + y as f32),
                    uv: egui::Pos2::ZERO, color: c32(tri.color) });
            }
            mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
        }
        painter.add(egui::Shape::mesh(mesh));
        for line in &scene.lines {
            let pts: Vec<egui::Pos2> = line.pts.iter()
                .map(|&(x, y)| egui::pos2(rect.min.x + x as f32, rect.min.y + y as f32)).collect();
            painter.add(egui::Shape::line(pts,
                Stroke::new(line.width as f32, c32(line.color))));
        }
        for dot in &scene.dots {
            let pos = egui::pos2(rect.min.x + dot.pos.0 as f32, rect.min.y + dot.pos.1 as f32);
            let r = if dot.capital { 4.0 } else { 2.2 };
            painter.circle_filled(pos, r + 1.2, Color32::from_rgb(250, 247, 238));
            painter.circle_filled(pos, r, Color32::from_rgb(25, 22, 18));
            if let Some(label) = &dot.label {
                painter.text(pos + egui::vec2(0.0, -10.0), egui::Align2::CENTER_BOTTOM,
                    label, egui::FontId::proportional(12.0), Color32::from_rgb(240, 236, 224));
            }
        }
        for icon in &scene.decor {
            let pos = egui::pos2(rect.min.x + icon.pos.0 as f32, rect.min.y + icon.pos.1 as f32);
            let size = icon.size_px as f32;
            painter.circle_filled(pos, size * 0.52,
                Color32::from_rgba_unmultiplied(250, 247, 238, 210));
            let (segs, discs) = crate::icons::glyph(icon.kind);
            for (i, (a, b)) in segs.iter().enumerate() {
                let seed = icon.seed ^ (i as u64).wrapping_mul(0x9E37);
                for (p, q) in crate::icons::wobble(*a, *b, seed) {
                    painter.line_segment([
                        pos + Vec2::new(p.0 as f32 * size, p.1 as f32 * size),
                        pos + Vec2::new(q.0 as f32 * size, q.1 as f32 * size)],
                        Stroke::new((size * 0.055).clamp(1.0, 3.2), c32(icon.kind.ink())));
                }
            }
            for (c, rad) in &discs {
                painter.circle_filled(pos + Vec2::new(c.0 as f32 * size, c.1 as f32 * size),
                    *rad as f32 * size, c32(icon.kind.ink()));
            }
        }
        for (pos, text) in &scene.labels {
            painter.text(egui::pos2(rect.min.x + pos.0 as f32, rect.min.y + pos.1 as f32),
                egui::Align2::CENTER_CENTER, text,
                egui::FontId::proportional(12.0), Color32::from_rgb(235, 240, 248));
        }
        // Scale bar bottom-left (pass 24).
        {
            let bw = scene.scale_bar.1 as f32;
            let bx = rect.min.x + 24.0;
            let by = rect.max.y - 52.0;
            for i in 0..4 {
                let col = if i % 2 == 0 { Color32::from_rgb(240, 236, 224) } else { Color32::from_rgb(40, 44, 52) };
                painter.rect_filled(egui::Rect::from_min_size(
                    egui::pos2(bx + bw * i as f32 / 4.0, by), egui::vec2(bw / 4.0, 6.0)), 0.0, col);
            }
            painter.text(egui::pos2(bx, by - 10.0), egui::Align2::CENTER_CENTER, "0",
                egui::FontId::proportional(11.0), Color32::from_rgb(235, 240, 248));
            painter.text(egui::pos2(bx + bw, by - 10.0), egui::Align2::CENTER_CENTER,
                &scene.scale_bar.2, egui::FontId::proportional(11.0),
                Color32::from_rgb(235, 240, 248));
        }
        // Compass: projected north.
        let n0 = egui::pos2(rect.min.x + scene.north.0.0 as f32, rect.min.y + scene.north.0.1 as f32);
        let n1 = egui::pos2(rect.min.x + scene.north.1.0 as f32, rect.min.y + scene.north.1.1 as f32);
        let dir = (n1 - n0).normalized();
        let cpos = rect.min + egui::vec2(rect.width() - 44.0, 44.0);
        painter.line_segment([cpos, cpos + dir * 22.0],
            Stroke::new(2.0_f32, Color32::from_rgb(240, 236, 224)));
        painter.text(cpos + dir * 30.0, egui::Align2::CENTER_CENTER, "N",
            egui::FontId::proportional(13.0), Color32::from_rgb(240, 236, 224));
        painter.text(rect.min + egui::vec2(rect.width() / 2.0, 22.0),
            egui::Align2::CENTER_CENTER,
            format!("{} — {}", map.name, self.view3d.mode.label()),
            egui::FontId::proportional(18.0), Color32::from_rgb(240, 236, 224));
        // Readout: ellipsized to canvas width on a backing strip
        // (pass 26: the full globe readout clipped both edges and
        // duplicated into the status bar, overprinting it).
        {
            let font = egui::FontId::proportional(12.0);
            let max_w = (rect.width() - 24.0).max(80.0);
            let mut text = scene.readout.clone();
            while painter.layout_no_wrap(text.clone(), font.clone(), Color32::WHITE)
                .size().x > max_w && text.chars().count() > 12 {
                text = text.chars().take(text.chars().count() - 8).collect();
                if !text.ends_with('…') { text.push('…'); }
            }
            let tw = painter.layout_no_wrap(text.clone(), font.clone(), Color32::WHITE)
                .size().x;
            let strip = egui::Rect::from_center_size(
                rect.min + egui::vec2(rect.width() / 2.0, rect.height() - 16.0),
                egui::vec2(tw + 16.0, 22.0));
            painter.rect_filled(strip, 4.0,
                Color32::from_rgba_unmultiplied(12, 14, 18, 205));
            painter.text(strip.center(), egui::Align2::CENTER_CENTER, &text,
                font, Color32::from_rgb(200, 198, 188));
        }
        self.pointer_info = format!("{} · {}", map.name, self.view3d.mode.label());
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let canvas_start = Instant::now();
        let (response, mut painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(
            egui::accesskit::Role::Canvas, true,
            "Map canvas. Arrow keys pan, plus and minus zoom, Home fits, D toggles 3D."));
        let rect = response.rect;
        self.last_canvas = rect;
        painter.rect_filled(rect, 0.0, c32(crate::render::blend(
            crate::render::palette(self.layers.palette).water_shallow_deep
                .last().copied().unwrap_or(crate::render::OCEAN),
            [24, 34, 46], 0.45)));
        painter.set_clip_rect(rect);

        if self.fit_compare_pending {
            if let (Some(map), Some(region)) = (&self.map,
                crate::earth::region(&self.compare_slug)) {
                let km = map.distance_scale.max(0.01);
                let (rw, rh) = crate::earth::region_extent_km(region);
                let (ow, oh) = ((rw / km) as f32, (rh / km) as f32);
                let (mw, mh) = (map.width as f32, map.height as f32);
                self.zoom = ((rect.width() / ow.max(mw))
                    .min(rect.height() / oh.max(mh)) * 0.94).clamp(0.02, 5.0);
                // Centre the overlay bbox (asymmetric around
                // its anchor), not just the anchor point.
                // Non-inset bbox (Alaska is the corner inset;
                // Ireland stays in the UK fit).
                let (bx0, by0, bx1, by1) =
                    crate::earth::region_bbox_km(region);
                let bcx = self.compare_centre.0 + (bx0 + bx1) / 2.0 / km;
                let bcy = self.compare_centre.1 - (by0 + by1) / 2.0 / km;
                self.offset = Vec2::new(
                    rect.width() / 2.0 - bcx as f32 * self.zoom,
                    rect.height() / 2.0 - bcy as f32 * self.zoom);
            }
            self.fit_compare_pending = false;
            self.fit_pending = false;
        }
        if self.fit_pending {
            if let Some(map) = &self.map {
                let zx = rect.width() / map.width as f32;
                let zy = rect.height() / map.height as f32;
                self.zoom = (zx.min(zy) * 0.97).clamp(0.05, 5.0);
                self.offset = Vec2::new(
                    (rect.width() - map.width as f32 * self.zoom) / 2.0,
                    (rect.height() - map.height as f32 * self.zoom) / 2.0,
                );
            }
            self.fit_pending = false;
        }

        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                let old = self.zoom;
                self.zoom = (self.zoom * (1.0 + scroll * 0.0015)).clamp(0.05, 6.0);
                if let Some(pos) = response.hover_pos() {
                    let rel = pos - rect.min - self.offset;
                    self.offset -= rel * (self.zoom / old - 1.0);
                }
            }
        }
        let space_pan = ui.input(|i| i.pointer.middle_down())
            || (ui.input(|i| i.key_down(egui::Key::Space)) && !ui.ctx().egui_wants_keyboard_input()
                && ui.ctx().memory(|m| m.focused().is_none()));
        // Compare overlay drag (pass 27): drag starting inside
        // the outline bbox moves the outline, not the map.
        // Only Select drags the overlay (pass 30 critic P0):
        // with a paint/town/decor tool active the drag is an
        // edit, never both an edit and an overlay move.
        let compare_drag = self.compare_on && !self.view3d_on
            && self.tool == Tool::Select && !space_pan
            && response.dragged()
            && ui.input(|i| i.pointer.press_origin()).map(|sp| {
                let mx = ((sp.x - rect.min.x - self.offset.x) / self.zoom) as f64;
                let my = ((sp.y - rect.min.y - self.offset.y) / self.zoom) as f64;
                let (cx, cy) = self.compare_centre;
                let km = self.map.as_ref().map(|m| m.distance_scale).unwrap_or(1.11).max(0.01);
                let (x0, y0, x1, y1) = crate::earth::region(&self.compare_slug)
                    .map(|r| crate::earth::region_bbox_km(r))
                    .unwrap_or((0.0, 0.0, 0.0, 0.0));
                // Bbox is asymmetric around the anchor (Europe
                // extends far east); y north -> map y down.
                mx >= cx + x0 / km && mx <= cx + x1 / km
                    && my >= cy - y1 / km && my <= cy - y0 / km
            }).unwrap_or(false);
        if compare_drag {
            let d = response.drag_delta();
            self.compare_centre.0 += (d.x / self.zoom) as f64;
            self.compare_centre.1 += (d.y / self.zoom) as f64;
        }
        // Reference move mode (pass 36): drag moves the ghost,
        // never paints — explicit toggle, not a hidden gesture.
        let reference_drag = self.tool == Tool::Coastline && !space_pan
            && self.reference.as_ref().map(|r| r.visible && r.move_mode)
                .unwrap_or(false) && response.dragged();
        if reference_drag {
            let d = response.drag_delta();
            if let Some(r) = &mut self.reference {
                r.centre.0 += (d.x / self.zoom) as f64;
                r.centre.1 += (d.y / self.zoom) as f64;
                if let Some(map) = &self.map {
                    r.centre.0 = r.centre.0.clamp(0.0, map.width);
                    r.centre.1 = r.centre.1.clamp(0.0, map.height);
                }
            }
        }
        let panning = (self.tool == Tool::Select || space_pan)
            && !compare_drag && !reference_drag;
        if response.dragged() && panning {
            self.offset += response.drag_delta();
        }
        if response.drag_stopped() || ui.input(|i| i.pointer.primary_released()) {
            self.stroke_snapshot_taken = false;
            self.pending_stroke_snapshot = None; // no-op stroke: no undo entry
            self.last_paint_pos = None;
        }

        let Some(map) = &mut self.map else {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, format!("No map loaded — {MOD}+O to open"), egui::FontId::proportional(20.0), Color32::DARK_GRAY);
            return;
        };
        let zoom = self.zoom;
        let offset = self.offset;
        let to_screen = |x: f64, y: f64| {
            Pos2::new(rect.min.x + offset.x + x as f32 * zoom, rect.min.y + offset.y + y as f32 * zoom)
        };
        let to_map = |pos: Pos2| {
            (
                ((pos.x - rect.min.x - offset.x) / zoom) as f64,
                ((pos.y - rect.min.y - offset.y) / zoom) as f64,
            )
        };

        // Pointer readout
        if let Some(pos) = response.hover_pos() {
            let (mx, my) = to_map(pos);
            if let Some(ci) = map.cell_at(mx, my) {
                let cell = &map.cells[ci];
                let kingdom = map.states.iter().find(|s| s.id == cell.state).map(|s| s.name.clone()).unwrap_or_else(|| "—".into());
                let biome = map.biomes.iter().find(|b| b.id == cell.biome).map(|b| b.name.clone()).unwrap_or_default();
                let province = map.provinces.iter().find(|p| p.id == cell.province && !p.removed)
                    .map(|p| format!(" · {}", p.name)).unwrap_or_default();
                self.pointer_info = format!(
                    "{:.0}, {:.0} · h {:.0} · {} · {}{}",
                    mx, my, cell.height, kingdom, biome, province
                );
            }
        }

        // Tool actions (never while dragging the compare overlay)
        if let Some(pos) = response.interact_pointer_pos()
            .filter(|_| !compare_drag && !reference_drag
                && !(self.tool == Tool::Coastline
                    && self.reference.as_ref()
                        .map(|r| r.visible && r.move_mode).unwrap_or(false))) {
            let (mx, my) = to_map(pos);
            match self.tool {
                Tool::Culture if self.placing_culture => {
                    if response.clicked() {
                        if let Some(cell) = map.cell_at(mx, my).filter(|&i| map.cells[i].is_land()) {
                            let snap = map.snapshot();
                            let palette = [[0xC0,0x39,0x2B],[0x27,0xAE,0x60],[0x24,0x70,0xA3],
                                [0xB7,0x95,0x0B],[0x6C,0x34,0x8E],[0xCA,0x6F,0x1E]];
                            let color = palette[map.cultures.len() % palette.len()];
                            match map.create_culture(self.new_culture_name.clone(), color, cell) {
                                Some(id) => {
                                    map.paint_culture(mx, my, self.brush as f64, id);
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                    mark_dirty!(self);
                                    self.paint_culture = id;
                                    self.culture_hex_text = format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]);
                                    self.placing_culture = false;
                                    self.layers.cultures = true;
                                    self.layers.kingdoms = false;
                                    self.preset = Preset::Custom;
                                    self.status = "Culture created + seeded — paint its land".into();
                                }
                                None => self.status = "Culture refused: duplicate name or centre taken".into(),
                            }
                        } else {
                            self.status = "Culture centre must be on land".into();
                        }
                    }
                }
                Tool::Kingdom | Tool::Culture | Tool::Height | Tool::Province | Tool::Biome => {
                    if (response.dragged() || response.clicked()) && !space_pan {
                        if !self.stroke_snapshot_taken && self.pending_stroke_snapshot.is_none() {
                            self.pending_stroke_snapshot = Some(map.snapshot());
                        }
                        let from = self.last_paint_pos.unwrap_or((mx, my));
                        let dist = ((mx - from.0).powi(2) + (my - from.1).powi(2)).sqrt();
                        let steps = ((dist / (self.brush as f64 * 0.4)).ceil() as usize).clamp(1, 64);
                        let mut changed = 0;
                        for i in 1..=steps {
                            let t = i as f64 / steps as f64;
                            let (px, py) = (from.0 + (mx - from.0) * t, from.1 + (my - from.1) * t);
                            changed += match self.tool {
                                Tool::Kingdom => map.paint(px, py, self.brush as f64, self.paint_state),
                                Tool::Culture => map.paint_culture(px, py, self.brush as f64, self.paint_culture),
                                Tool::Province => if self.paint_province == 0 && !self.erase_province_mode { 0 } else { map.paint_province(px, py, self.brush as f64, self.paint_province) },
                                Tool::Biome => map.paint_biome(px, py, self.brush as f64, self.paint_biome),
                                _ => map.paint_height(px, py, self.brush as f64, self.height_delta as f64 * ui.input(|i| i.stable_dt) as f64 / steps as f64),
                            };
                        }
                        self.last_paint_pos = Some((mx, my));
                        if changed == 0 {
                            self.status = if self.tool == Tool::Province && self.paint_province != 0 {
                                "Province paints only inside its own kingdom".into()
                            } else { "No land cells under brush (sea?)".into() };
                        } else {
                            if !self.stroke_snapshot_taken {
                                if let Some(snap) = self.pending_stroke_snapshot.take() {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                }
                                self.stroke_snapshot_taken = true;
                            }
                            mark_dirty!(self);
                            self.status = format!("Edited {changed} cells — Undo available");
                        }
                    }
                }
                Tool::Coastline => {
                    if !space_pan && (response.dragged() || response.clicked()) {
                        let thin = self.coast_stroke.last()
                            .map(|&(lx, ly)| (mx - lx).hypot(my - ly) > 4.0)
                            .unwrap_or(true);
                        if thin { self.coast_stroke.push((mx, my)); }
                    }
                    if !space_pan && (response.drag_stopped() || response.clicked())
                        && !self.coast_stroke.is_empty() {
                        let stroke = std::mem::take(&mut self.coast_stroke);
                        let (mode, level, amount, radius) = (
                            self.creator_mode,
                            MapData::HEIGHT_LEVELS[self.creator_level].1,
                            self.creator_amount as f64,
                            self.brush as f64);
                        let snap = map.snapshot_full();
                        let (old_towns, old_rivers, old_routes, old_land) = (
                            map.active_burgs().count(), map.active_rivers().count(),
                            map.active_routes().count(), map.land_cells());
                        if mode == CreatorMode::LassoFill && stroke.len() < 3 {
                            self.status = "Lasso fill: draw a closed outline around the area, then release".into();
                        } else { match map.creator_stroke(&stroke, radius, mode, level, amount) {
                            Ok((new_map, changed, rebuilt)) => {
                                if changed > 0 {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                    let (land, towns, kingdoms) = (new_map.land_cells(),
                                        new_map.active_burgs().count(),
                                        new_map.active_states().count());
                                    *map = new_map;
                                    mark_dirty!(self);
                                    self.terrain_cache = None;
                                    self.relief_cache = None;
                                    self.label_grid_cache = None;
                                    self.scene3d_cache = None;
                                    self.grid3d_cache = None;
                                    let dropped = (old_towns as i64 - towns as i64).max(0)
                                        + (old_rivers as i64 - map.active_rivers().count() as i64).max(0)
                                        + (old_routes as i64 - map.active_routes().count() as i64).max(0);
                                    if land > old_land { self.creator_climate_prompt = true; }
                                    let next = if kingdoms == 0 {
                                        " — next: create a kingdom (inspector), Paint Kingdom, Place Towns"
                                    } else if towns == 0 {
                                        " — next: Place Towns, then Edit Rivers"
                                    } else { "" };
                                    self.status = format!(
                                        "Coastline stroke: {changed} grid points, {land} land cells, {kingdoms} kingdoms, {towns} towns{}{}{next} — Undo restores",
                                        if rebuilt { " (pack rebuilt)" } else { "" },
                                        if dropped > 0 { format!(", {dropped} town/river/route dropped") } else { String::new() });
                                    self.selected_burg = self.selected_burg
                                        .filter(|id| map.active_burgs().any(|b| b.id == *id));
                                    self.selected_river = self.selected_river
                                        .filter(|id| map.active_rivers().any(|r| r.id == *id));
                                    self.selected_route = self.selected_route
                                        .filter(|id| map.active_routes().any(|r| r.id == *id));
                                    if !map.state_is_active(self.paint_state) {
                                        self.paint_state = map.active_states().next().map(|s| s.id).unwrap_or(0);
                                    }
                                } else {
                                    self.status = "Coastline stroke changed nothing".into();
                                }
                            }
                            Err(e) => self.status = format!("Coastline stroke refused: {e}"),
                        } }
                    }
                }
                Tool::Fill => {
                    if response.clicked() {
                        let snap = map.snapshot();
                        let changed = map.fill_state(mx, my, self.paint_state);
                        if changed > 0 { push_snapshot_raw(&mut self.undo, &mut self.redo, snap); }
                        if changed > 0 { mark_dirty!(self); }
                        self.status = if changed > 0 { format!("Filled {changed} cells") }
                            else { "Fill: click land in another kingdom".into() };
                    }
                }
                Tool::Eyedropper => {
                    if response.clicked() {
                        if let Some(ci) = map.cell_at(mx, my).filter(|&i| map.cells[i].is_land()) {
                            let (state, culture) = (map.cells[ci].state, map.cells[ci].culture);
                            if state != 0 {
                                self.paint_state = state;
                                if let Some(s) = map.states.iter().find(|s| s.id == state) {
                                    self.hex_text = format!("#{:02x}{:02x}{:02x}", s.color[0], s.color[1], s.color[2]);
                                }
                            }
                            if culture != 0 {
                                self.paint_culture = culture;
                                if let Some(c) = map.cultures.iter().find(|c| c.id == culture) {
                                    self.culture_hex_text = format!("#{:02x}{:02x}{:02x}", c.color[0], c.color[1], c.color[2]);
                                }
                            }
                            let (province, biome) = (map.cells[ci].province, map.cells[ci].biome);
                            if province != 0 { self.paint_province = province; }
                            if biome != 0 { self.paint_biome = biome; }
                            self.status = "Picked kingdom/culture/province/biome under cursor".into();
                            self.tool = Tool::Kingdom;
                        }
                    }
                }
                Tool::Measure => {
                    if response.clicked() {
                        self.measure.push((mx, my));
                    }
                }
                Tool::Towns => {
                    if response.clicked() {
                        let nearest = map
                            .active_burgs()
                            .map(|b| (b.id, (b.x - mx).powi(2) + (b.y - my).powi(2)))
                            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
                        let threshold = (14.0 / zoom as f64).powi(2);
                        match nearest {
                            Some((id, d)) if d <= threshold => self.selected_burg = Some(id),
                            _ => {
                                let snap = map.snapshot();
                                let name = if self.new_town_name.trim().is_empty() {
                                    "Newtown".to_string()
                                } else {
                                    self.new_town_name.trim().to_string()
                                };
                                let dup = map.nearest_land_cell(mx, my).map(|ci| map.town_name_taken(&name, map.cells[ci].state, 0)).unwrap_or(false);
                                self.selected_burg = map.add_burg(mx, my, name.clone());
                                if self.selected_burg.is_some() {
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                }
                                if self.selected_burg.is_some() { mark_dirty!(self); }
                                self.status = if self.selected_burg.is_some() {
                                    "Town added".into()
                                } else if dup {
                                    format!("Town '{name}' already exists — pick another name")
                                } else {
                                    "Too far from land — town not added".into()
                                };
                            }
                        }
                    } else if response.dragged() {
                        if let Some(id) = self.selected_burg.filter(|id| {
                            // No teleporting: drag must start on the town.
                            let start = ui.input(|i| i.pointer.press_origin());
                            match (start, map.burgs.iter().find(|b| b.id == *id)) {
                                (Some(sp), Some(b)) => {
                                    let (sx, sy) = to_map(sp);
                                    (b.x - sx).powi(2) + (b.y - sy).powi(2) <= (18.0 / zoom as f64).powi(2)
                                }
                                _ => false,
                            }
                        }) {
                            if !self.stroke_snapshot_taken && self.pending_stroke_snapshot.is_none() {
                                self.pending_stroke_snapshot = Some(map.snapshot());
                            }
                            if map.move_burg(id, mx, my) {
                                if !self.stroke_snapshot_taken {
                                    if let Some(snap) = self.pending_stroke_snapshot.take() {
                                        push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                    }
                                    self.stroke_snapshot_taken = true;
                                }
                                mark_dirty!(self);
                            }
                        }
                    }
                }
                Tool::Label => {
                    if response.clicked() {
                        let nearest = map.active_burgs()
                            .map(|b| (b.id, (b.x - mx).powi(2) + (b.y - my).powi(2)))
                            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
                        match nearest {
                            Some((id, d)) if d <= (20.0 / zoom as f64).powi(2) => {
                                self.selected_burg = Some(id);
                                if let Some(b) = map.burgs.iter().find(|b| b.id == id) {
                                    self.label_edit = Some(LabelEdit {
                                        target: LabelTarget::Burg(id), text: b.name.clone(),
                                        pos: to_screen(b.x, b.y), focus: true,
                                    });
                                }
                                self.status = "Rename inline — Enter commits, Esc cancels".into();
                            }
                            _ => {
                                if let Some(ci) = map.cell_at(mx, my).filter(|&i| map.cells[i].is_land()) {
                                    let state = map.cells[ci].state;
                                    if state != 0 {
                                        self.paint_state = state;
                                        if let Some(st) = map.states.iter().find(|st| st.id == state) {
                                            self.hex_text = format!("#{:02x}{:02x}{:02x}", st.color[0], st.color[1], st.color[2]);
                                        }
                                        if let Some(st) = map.states.iter().find(|st| st.id == state) {
                                            self.label_edit = Some(LabelEdit {
                                                target: LabelTarget::State(state), text: st.name.clone(),
                                                pos: to_screen(mx, my), focus: true,
                                            });
                                        }
                                        self.status = "Rename inline — Enter commits, Esc cancels".into();
                                    }
                                }
                            }
                        }
                    }
                }
                Tool::River if self.draft_river.is_some() => {
                    if response.clicked() {
                        if let Some(cell) = map.cell_at(mx, my) {
                            if self.draft_river.as_ref().map(|d| d.is_empty()).unwrap_or(false)
                                && !map.cells[cell].is_land() {
                                self.status = "River source must be on land".into();
                            } else if let Some(d) = &mut self.draft_river {
                                if d.last() != Some(&cell) { d.push(cell); }
                                self.status = format!("{} waypoint(s) — Finish river in inspector", d.len());
                            }
                        }
                    }
                }
                Tool::Route if self.draft_route.is_some() => {
                    // Drag an existing draft point to move it.
                    if response.dragged() {
                        if let Some(d) = &mut self.draft_route {
                            let near = d.iter().enumerate()
                                .map(|(i, p)| (i, (p.0 - mx).powi(2) + (p.1 - my).powi(2)))
                                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
                            if let Some((i, dist)) = near {
                                if dist <= (16.0 / zoom as f64).powi(2) { d[i] = (mx, my); }
                            }
                        }
                    } else if response.clicked() {
                        if let Some(d) = &mut self.draft_route {
                            d.push((mx, my));
                            self.status = format!("{} point(s) — Finish route in inspector", d.len());
                        }
                    }
                }
                Tool::River => {
                    if response.clicked() {
                        let mut best: Option<(u32, String, f64)> = None;
                        for r in map.active_rivers() {
                            let pts: Vec<(f64,f64)> = r.cells.iter()
                                .filter_map(|&c| map.cells.get(c)).map(|c| (c.x, c.y)).collect();
                            for pair in pts.windows(2) {
                                let d = point_segment_dist2((mx, my), pair[0], pair[1]);
                                if best.as_ref().map(|(_, _, bd)| d < *bd).unwrap_or(true) {
                                    best = Some((r.id, r.name.clone(), d));
                                }
                            }
                        }
                        if let Some((id, name, d)) = best {
                            if d <= (14.0 / zoom as f64).powi(2) {
                                self.selected_river = Some(id);
                                self.layers.rivers = true;
                                self.status = format!("River {name} selected — rename/delete in inspector");
                            } else { self.status = "No river near click".into(); }
                        }
                    }
                }
                Tool::Route => {
                    if response.clicked() {
                        let mut best: Option<(u32, String, f64)> = None;
                        for r in map.active_routes() {
                            for pair in r.points.windows(2) {
                                let d = point_segment_dist2((mx, my), pair[0], pair[1]);
                                if best.as_ref().map(|(_, _, bd)| d < *bd).unwrap_or(true) {
                                    best = Some((r.id, r.name.clone(), d));
                                }
                            }
                        }
                        if let Some((id, name, d)) = best {
                            if d <= (14.0 / zoom as f64).powi(2) {
                                self.selected_route = Some(id);
                                self.layers.routes = true;
                                self.status = format!("Route {name} selected — rename/delete in inspector");
                            } else { self.status = "No route near click".into(); }
                        }
                    }
                }
                Tool::Decor => {
                    // Hit test: nearest icon within its box (min 16px).
                    let hit = map.decor.iter()
                        .map(|i| (i.id, (i.x - mx).powi(2) + (i.y - my).powi(2),
                                   (i.size * 0.55).max(16.0 / zoom as f64)))
                        .filter(|(_, d, r)| *d <= r * r)
                        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
                        .map(|(id, _, _)| id);
                    if response.secondary_clicked() {
                        if let Some(id) = hit {
                            let snap = map.snapshot();
                            map.decor.retain(|i| i.id != id);
                            push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                            mark_dirty!(self);
                            if self.selected_decor == Some(id) {
                                self.selected_decor = None;
                            }
                            self.status = "Decor icon deleted — sidecar written on Save".into();
                        }
                    } else if response.clicked() {
                        match hit {
                            Some(id) => {
                                self.selected_decor = Some(id);
                                if let Some(i) = map.decor.iter().find(|i| i.id == id) {
                                    self.decor_kind = i.kind;
                                    self.status = format!(
                                        "{} selected — drag to move, Delete removes",
                                        i.kind.name());
                                }
                            }
                            None => {
                                if mx >= 0.0 && my >= 0.0
                                    && mx <= map.width && my <= map.height {
                                    let snap = map.snapshot();
                                    let id = map.decor.iter().map(|i| i.id)
                                        .max().unwrap_or(0) + 1;
                                    map.decor.push(crate::icons::PlacedIcon {
                                        id, kind: self.decor_kind, x: mx, y: my,
                                        size: self.decor_size as f64,
                                    }.clamped(map.width, map.height));
                                    push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                                    mark_dirty!(self);
                                    self.selected_decor = Some(id);
                                    self.layers.decor = true;
                                    self.status = format!(
                                        "{} placed — sidecar written on Save",
                                        self.decor_kind.name());
                                }
                            }
                        }
                    } else if response.dragged() && !space_pan {
                        // Drag must start on the selected icon.
                        let start_hit = ui.input(|i| i.pointer.press_origin())
                            .map(|sp| to_map(sp))
                            .and_then(|(sx, sy)| map.decor.iter()
                                .filter(|i| (i.x - sx).powi(2) + (i.y - sy).powi(2)
                                    <= ((i.size * 0.55).max(16.0 / zoom as f64)).powi(2))
                                .min_by(|a, b| ((a.x - sx).powi(2) + (a.y - sy).powi(2))
                                    .partial_cmp(&((b.x - sx).powi(2) + (b.y - sy).powi(2)))
                                    .unwrap())
                                .map(|i| i.id));
                        if let Some(id) = start_hit { self.selected_decor = Some(id); }
                        if let Some(id) = start_hit {
                            if !self.stroke_snapshot_taken
                                && self.pending_stroke_snapshot.is_none() {
                                self.pending_stroke_snapshot = Some(map.snapshot());
                            }
                            let (w, h) = (map.width, map.height);
                            if let Some(i) = map.decor.iter_mut().find(|i| i.id == id) {
                                let (nx, ny) = (mx.clamp(0.0, w), my.clamp(0.0, h));
                                if (i.x - nx).abs() > 0.01 || (i.y - ny).abs() > 0.01 {
                                    i.x = nx; i.y = ny;
                                    if !self.stroke_snapshot_taken {
                                        if let Some(snap) =
                                            self.pending_stroke_snapshot.take() {
                                            push_snapshot_raw(
                                                &mut self.undo, &mut self.redo, snap);
                                        }
                                        self.stroke_snapshot_taken = true;
                                    }
                                    mark_dirty!(self);
                                }
                            }
                        }
                    }
                }
                Tool::Select => {
                    if response.clicked() {
                        if let Some(ci) = map.cell_at(mx, my).filter(|&i| map.cells[i].is_land()) {
                            let state = map.cells[ci].state;
                            if state != 0 {
                                self.paint_state = state;
                                if let Some(s) = map.states.iter().find(|s| s.id == state) {
                                    self.hex_text = format!("#{:02x}{:02x}{:02x}", s.color[0], s.color[1], s.color[2]);
                                    self.status = format!("Selected kingdom {}", s.name);
                                }
                            }
                            let nearest = map
                                .active_burgs()
                                .map(|b| (b.id, (b.x - mx).powi(2) + (b.y - my).powi(2)))
                                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
                            if let Some((id, d)) = nearest {
                                if d <= (14.0 / zoom as f64).powi(2) {
                                    self.selected_burg = Some(id);
                                }
                            }
                        }
                    }
                }
            }
        }

        // Terrain as a cached mesh in map coordinates: rebuilt only
        // when cell data / layers / colours change (generation key), transformed
        // per frame. Was: tessellating every Voronoi polygon per frame.
        {
            use std::collections::hash_map::DefaultHasher;
            use std::hash::{Hash, Hasher};
            let mut hasher = DefaultHasher::new();
            (self.layers.terrain, self.layers.kingdoms, self.layers.cultures,
             self.layers.biomes, self.layers.provinces, self.layers.hillshade,
             self.map_generation)
                .hash(&mut hasher);
            self.layers.kingdom_alpha.to_bits().hash(&mut hasher);
            self.layers.palette.hash(&mut hasher);
            let key = hasher.finish();
            if self.terrain_cache.as_ref().map(|(k, _)| *k) != Some(key) {
                let mut mesh = egui::Mesh::default();
                let mut push_tri = |mesh: &mut egui::Mesh, pts: &[(f64, f64)], color: Color32| {
                    if pts.len() < 3 { return; }
                    let base = mesh.vertices.len() as u32;
                    for &(x, y) in pts {
                        mesh.vertices.push(egui::epaint::Vertex {
                            pos: Pos2::new(x as f32, y as f32),
                            uv: egui::epaint::WHITE_UV,
                            color,
                        });
                    }
                    for i in 1..pts.len() - 1 {
                        mesh.indices.extend_from_slice(&[base, base + i as u32, base + i as u32 + 1]);
                    }
                };
                if self.layers.terrain {
                    // Soft shallow halo: translucent fans around coastal cells.
                    let pal = crate::render::palette(self.layers.palette);
                    let halo = [crate::render::blend(pal.water_shallow_deep
                                    .get(1).copied().unwrap_or(pal.water_shallow_deep[0]),
                                    [24, 34, 46], 0.35),
                                crate::render::blend(pal.water_shallow_deep[0],
                                    [24, 34, 46], 0.30)];
                    for (r, col) in [(1.45f32, halo[0]), (1.1, halo[1])] {
                        for cell in &map.cells {
                            if cell.is_land() && cell.neighbors.iter().any(|&n| !map.cells[n].is_land()) {
                                let rad = map.spacing as f32 * r;
                                let mut pts = vec![(cell.x, cell.y)];
                                for i in 0..=14 {
                                    let a = i as f32 / 14.0 * std::f32::consts::TAU;
                                    pts.push((cell.x + (rad * a.cos()) as f64, cell.y + (rad * a.sin()) as f64));
                                }
                                push_tri(&mut mesh, &pts, c32(col).gamma_multiply(0.28));
                            }
                        }
                    }
                }
                if self.layers.terrain {
                    for cell in &map.cells {
                        if cell.polygon.len() < 3 || cell.is_land() { continue; }
                        let lake = map.feature_types.get(cell.feature as usize)
                            .map(|t| t == "lake").unwrap_or(false);
                        let coastal = cell.neighbors.iter().any(|&n| map.cells[n].is_land());
                        let pal = crate::render::palette(self.layers.palette);
                        let deep = pal.water_shallow_deep.last().copied()
                            .unwrap_or(crate::render::OCEAN);
                        let col = if lake || coastal {
                            crate::render::blend(
                                crate::render::terrain_color_palette(pal, cell.height),
                                [24, 34, 46], 0.30)
                        } else {
                            crate::render::blend(deep, [24, 34, 46], 0.45)
                        };
                        push_tri(&mut mesh, &cell.polygon, c32(col));
                    }
                }
                for (idx, cell) in map.cells.iter().enumerate() {
                    if cell.polygon.len() < 3 || !cell.is_land() { continue; }
                    push_tri(&mut mesh, &cell.polygon, c32(cell_color(map, idx, self.layers)));
                }
                self.terrain_cache = Some((key, mesh));
            }
            if let Some((_, mesh)) = &self.terrain_cache {
                let mut m = mesh.clone();
                for v in &mut m.vertices {
                    v.pos = Pos2::new(
                        rect.min.x + offset.x + v.pos.x * zoom,
                        rect.min.y + offset.y + v.pos.y * zoom,
                    );
                }
                painter.add(egui::Shape::mesh(m));
            }
        }

        // Coast + borders (shared edges)
        for (i, cell) in map.cells.iter().enumerate() {
            for &n in &cell.neighbors {
                if n <= i {
                    continue;
                }
                let other = &map.cells[n];
                let coast = cell.is_land() != other.is_land();
                let contour = self.layers.contours && cell.is_land() && other.is_land()
                    && (cell.height / 10.0).floor() != (other.height / 10.0).floor();
                let border = self.layers.borders
                    && cell.is_land()
                    && other.is_land()
                    && cell.state != 0
                    && other.state != 0
                    && cell.state != other.state;
                if !coast && !border && !contour {
                    continue;
                }
                if let Some((a, b)) = shared_edge(cell, other) {
                    let (a, b) = (to_screen(a.0, a.1), to_screen(b.0, b.1));
                    if coast {
                        painter.line_segment([a, b], Stroke::new(1.1, Color32::from_rgb(70, 90, 105)));
                    } else if contour && !border {
                        painter.line_segment([a, b], Stroke::new(0.7, Color32::from_rgba_unmultiplied(120, 92, 64, 150)));
                    } else {
                        painter.line_segment([a, b], Stroke::new(2.4, Color32::from_rgb(245, 240, 225)));
                        painter.line_segment([a, b], Stroke::new(1.3, Color32::from_rgb(52, 44, 36)));
                    }
                }
            }
        }


        if self.layers.relief && self.layers.terrain {
            // Cached derived icons (map generation key).
            let key = {
                use std::collections::hash_map::DefaultHasher;
                use std::hash::{Hash, Hasher};
                let mut h = DefaultHasher::new();
                (self.map_generation,
                     self.layers.relief_density.to_bits(), self.layers.relief_size.to_bits()).hash(&mut h);
                h.finish()
            };
            if self.relief_cache.as_ref().map(|(k, _)| *k) != Some(key) {
                self.relief_cache = Some((key, crate::render::relief_icons_with(map, self.layers.relief_density, self.layers.relief_size)));
            }
            if let Some((_, icons)) = &self.relief_cache {
                for icon in icons {
                    let center = to_screen(icon.x, icon.y);
                    let size = icon.size as f32 * zoom;
                    if size < 3.0 || !rect.expand(size).contains(center) { continue; }
                    let ink = c32(icon.kind.ink());
                    let (segs, discs) = relief_glyph(icon.kind, icon.variant);
                    for (a, b) in &segs {
                        painter.line_segment([
                            center + Vec2::new(a.0 as f32 * size, a.1 as f32 * size),
                            center + Vec2::new(b.0 as f32 * size, b.1 as f32 * size),
                        ], Stroke::new((zoom * 1.7).clamp(0.7, 2.2), ink));
                    }
                    for (c, rad) in &discs {
                        painter.circle_filled(
                            center + Vec2::new(c.0 as f32 * size, c.1 as f32 * size),
                            *rad as f32 * size, ink);
                    }
                }
            }
        }

        if self.layers.routes {
            for route in map.active_routes() {
                let sea = route.group == "searoutes";
                let color = if sea { Color32::from_rgb(80, 110, 170) } else { Color32::from_rgb(122, 84, 48) };
                for pair in route.points.windows(2) {
                    let (a, b) = (to_screen(pair[0].0, pair[0].1), to_screen(pair[1].0, pair[1].1));
                    let len = a.distance(b);
                    let dashes = (len / 7.0) as usize;
                    for d in 0..dashes.max(1) {
                        if d % 2 == 0 {
                            let t0 = d as f32 / dashes.max(1) as f32;
                            let t1 = ((d + 1) as f32 / dashes.max(1) as f32).min(1.0);
                            painter.line_segment([a.lerp(b, t0), a.lerp(b, t1)], Stroke::new(1.1, color));
                        }
                    }
                }
            }
        }
        if self.layers.rivers {
            for river in map.active_rivers() {
                let pts: Vec<Pos2> = river
                    .cells
                    .iter()
                    .filter_map(|&c| map.cells.get(c))
                    .map(|c| to_screen(c.x, c.y))
                    .collect();
                let raw: Vec<(f64, f64)> = pts.iter().map(|p| (p.x as f64, p.y as f64)).collect();
                let smooth = crate::render::chaikin(&raw, 2);
                let base = (crate::render::river_width(river.discharge, river.width, river.length)) as f32;
                let n = smooth.len().max(2) as f32;
                for (i, pair) in smooth.windows(2).enumerate() {
                    let t = i as f32 / (n - 1.0);
                    painter.line_segment(
                        [Pos2::new(pair[0].0 as f32, pair[0].1 as f32),
                         Pos2::new(pair[1].0 as f32, pair[1].1 as f32)],
                        Stroke::new(base * (0.35 + 0.65 * t), Color32::from_rgb(52, 102, 186)),
                    );
                }
            }
        }

        if let Some(id) = self.selected_river {
            if let Some(r) = map.active_rivers().find(|r| r.id == id) {
                let pts: Vec<Pos2> = r.cells.iter().filter_map(|&c| map.cells.get(c)).map(|c| to_screen(c.x, c.y)).collect();
                for pair in pts.windows(2) {
                    painter.line_segment([pair[0], pair[1]], Stroke::new(3.2, ACCENT));
                }
            }
        }
        if let Some(id) = self.selected_route {
            if let Some(r) = map.active_routes().find(|r| r.id == id) {
                for pair in r.points.windows(2) {
                    painter.line_segment([to_screen(pair[0].0, pair[0].1), to_screen(pair[1].0, pair[1].1)], Stroke::new(3.2, ACCENT));
                }
            }
        }

        // Coarse land/state grid for label scoring, CACHED keyed by
        // map generation (was rebuilt every frame). Kingdom
        // labels score against their own territory, capitals against
        // land — HAVSTRAND/QASRAL escaped their territory at fit
        // zoom because only water was penalised.
        let (land_grid, state_grid) = {
            use std::collections::hash_map::DefaultHasher;
            use std::hash::{Hash, Hasher};
            let mut hasher = DefaultHasher::new();
            self.map_generation.hash(&mut hasher);
            let key = hasher.finish();
            if self.label_grid_cache.as_ref().map(|(k, _, _)| *k) != Some(key) {
                let (cols, rows) = (96usize, 144usize);
                let mut g = vec![false; cols * rows];
                let mut sg = vec![0u32; cols * rows];
                for c in &map.cells {
                    let gx = ((c.x / map.width.max(1.0)) * cols as f64) as usize;
                    let gy = ((c.y / map.height.max(1.0)) * rows as f64) as usize;
                    if gx < cols && gy < rows && c.is_land() {
                        g[gy * cols + gx] = true;
                        sg[gy * cols + gx] = c.state;
                    }
                }
                self.label_grid_cache = Some((key, std::rc::Rc::new(g), std::rc::Rc::new(sg)));
            }
            let (_, g, sg) = self.label_grid_cache.as_ref().unwrap();
            (g.clone(), sg.clone())
        };
        let grid_fraction = |r: egui::Rect, want_state: Option<u32>| -> f32 {
            let (cols, rows) = (96usize, 144usize);
            let mut miss = 0; let mut total = 0;
            for fy in [0.1f32, 0.5, 0.9] { for fx in [0.05f32, 0.27, 0.5, 0.73, 0.95] {
                let pos = Pos2::new(r.min.x + r.width() * fx, r.min.y + r.height() * fy);
                let (mx, my) = to_map(pos);
                total += 1;
                if mx < 0.0 || my < 0.0 || mx >= map.width || my >= map.height { miss += 1; continue; }
                let gx = ((mx / map.width) * cols as f64) as usize;
                let gy = ((my / map.height) * rows as f64) as usize;
                let idx = gy.min(rows - 1) * cols + gx.min(cols - 1);
                let ok = match want_state {
                    Some(st) => state_grid[idx] == st,
                    None => land_grid[idx],
                };
                if !ok { miss += 1; }
            } }
            miss as f32 / total as f32
        };
        let water_fraction = |r: egui::Rect| grid_fraction(r, None);

        // Towns + labels with declutter
        let cinzel = |size: f32| egui::FontId::new(size, egui::FontFamily::Name("cinzel".into()));
        let garamond = |size: f32| egui::FontId::new(size, egui::FontFamily::Name("garamond".into()));
        // Reference tracing ghost (pass 36; rotation/blend 37):
        // under the stroke preview so painting over it stays visible.
        if let Some(r) = &self.reference {
            if r.visible {
                let alpha = (r.opacity.clamp(0.0, 1.0) * 255.0) as u8;
                match &r.kind {
                    ReferenceKind::Image => {
                        if let Some(tex) = &r.texture {
                            let h = r.width / r.aspect.max(0.01);
                            let corners = [
                                (r.centre.0 - r.width / 2.0, r.centre.1 - h / 2.0),
                                (r.centre.0 + r.width / 2.0, r.centre.1 - h / 2.0),
                                (r.centre.0 + r.width / 2.0, r.centre.1 + h / 2.0),
                                (r.centre.0 - r.width / 2.0, r.centre.1 + h / 2.0)];
                            let uvs = [Pos2::ZERO, Pos2::new(1.0, 0.0),
                                       Pos2::new(1.0, 1.0), Pos2::new(0.0, 1.0)];
                            let tint = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
                            let mut mesh = egui::Mesh::with_texture(tex.id());
                            for (c, uv) in corners.iter().zip(uvs) {
                                let rc = rotate_point(*c, r.centre, r.rotation_deg);
                                mesh.vertices.push(egui::epaint::Vertex {
                                    pos: to_screen(rc.0, rc.1), uv, color: tint });
                            }
                            mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                            painter.add(egui::Shape::mesh(mesh));
                            let mut outline: Vec<Pos2> = corners.iter()
                                .map(|c| { let rc = rotate_point(*c, r.centre, r.rotation_deg);
                                           to_screen(rc.0, rc.1) }).collect();
                            outline.push(outline[0]);
                            painter.add(egui::Shape::line(outline, Stroke::new(1.2,
                                Color32::from_rgba_unmultiplied(255, 255, 255, alpha))));
                        }
                    }
                    ReferenceKind::Template(slug) => {
                        if let Some(region) = crate::earth::region(slug) {
                            let polys = reference_template_polys(slug, r.centre, r.width);
                            // Blend (pass 37): Multiply = dark ink only,
                            // Screen = bright fill, Normal = amber ghost.
                            let (fill, edge) = match r.blend {
                                RefBlend::Normal => (
                                    Color32::from_rgba_unmultiplied(255, 210, 90, alpha),
                                    Color32::from_rgba_unmultiplied(255, 240, 200, alpha.saturating_add(60))),
                                RefBlend::Multiply => (
                                    Color32::from_rgba_unmultiplied(40, 30, 10, alpha / 3),
                                    Color32::from_rgba_unmultiplied(20, 15, 5, alpha.saturating_add(80))),
                                RefBlend::Screen => (
                                    Color32::from_rgba_unmultiplied(255, 255, 240, alpha),
                                    Color32::WHITE),
                            };
                            for (poly, (_, tri_idx)) in polys.iter()
                                .zip(crate::earth::region_tris(region).iter()) {
                                let pts: Vec<Pos2> = poly.iter()
                                    .map(|&pt| { let rc = rotate_point(pt, r.centre, r.rotation_deg);
                                                 to_screen(rc.0, rc.1) }).collect();
                                let mut mesh = egui::Mesh::default();
                                for tri in tri_idx {
                                    if tri.iter().any(|&i| i >= pts.len()) { continue; }
                                    let base = mesh.vertices.len() as u32;
                                    for &i in tri {
                                        mesh.vertices.push(egui::epaint::Vertex {
                                            pos: pts[i], uv: egui::epaint::WHITE_UV,
                                            color: fill });
                                    }
                                    mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
                                }
                                painter.add(egui::Shape::mesh(mesh));
                                let mut closed = pts.clone();
                                if let Some(&first) = pts.first() { closed.push(first); }
                                painter.add(egui::Shape::line(closed, Stroke::new(2.0, edge)));
                            }
                        }
                    }
                }
                let h = r.width / r.aspect.max(0.01);
                let label_pt = rotate_point(
                    (r.centre.0, r.centre.1 - h / 2.0), r.centre, r.rotation_deg);
                painter.text(
                    to_screen(label_pt.0, label_pt.1) + Vec2::new(0.0, -8.0),
                    egui::Align2::CENTER_BOTTOM,
                    format!("reference: {} (not saved)", r.label),
                    egui::FontId::proportional(12.0),
                    Color32::from_rgba_unmultiplied(255, 240, 200, alpha.saturating_add(80)));
            }
        }
        // Real-world compare overlay (pass 27): true-scale
        // outline, 50% transparent by default, over the map or
        // under a redrawn land silhouette.
        if self.compare_on {
            if let Some(region) = crate::earth::region(&self.compare_slug) {
                let km = map.distance_scale.max(0.01);
                let (cx, cy) = self.compare_centre;
                let alpha = (self.compare_opacity * 255.0) as u8;
                let fill = Color32::from_rgba_unmultiplied(230, 90, 60, alpha);
                let edge = Color32::from_rgba_unmultiplied(255, 220, 200, 235);
                let inset = crate::earth::inset_range(region);
                for (pi, (poly, tri_idx)) in crate::earth::region_tris(region).iter().enumerate() {
                    if inset.contains(&pi) { continue; } // corner inset below
                    let pts: Vec<Pos2> = poly.iter()
                        .map(|&(x, y)| to_screen(cx + x / km, cy - y / km))
                        .collect();
                    let mut mesh = egui::Mesh::default();
                    for tri in tri_idx {
                        let base = mesh.vertices.len() as u32;
                        for &i in tri {
                            mesh.vertices.push(egui::epaint::Vertex {
                                pos: pts[i], uv: egui::epaint::WHITE_UV, color: fill });
                        }
                        mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
                    }
                    painter.add(egui::Shape::mesh(mesh));
                    let mut closed = pts.clone();
                    if let Some(&first) = pts.first() { closed.push(first); }
                    painter.add(egui::Shape::line(closed,
                        egui::Stroke::new(1.8, edge)));
                }
                if self.compare_are_over {
                    // Map over outline: land silhouette redrawn
                    // near-opaque so ARE reads on top.
                    let mut mesh = egui::Mesh::default();
                    for cell in map.cells.iter().filter(|c| c.is_land()) {
                        if cell.polygon.len() < 3 { continue; }
                        let base = mesh.vertices.len() as u32;
                        for &(x, y) in &cell.polygon {
                            mesh.vertices.push(egui::epaint::Vertex {
                                pos: to_screen(x, y), uv: egui::epaint::WHITE_UV,
                                color: Color32::from_rgba_unmultiplied(240, 232, 210, 215) });
                        }
                        for i in 1..cell.polygon.len() - 1 {
                            mesh.indices.extend_from_slice(
                                &[base, base + i as u32, base + i as u32 + 1]);
                        }
                    }
                    painter.add(egui::Shape::mesh(mesh));
                }
                // Alaska/Hawaii corner inset (pass 30): same
                // true km scale as the main overlay when it fits
                // in 38% of canvas width, else shrunk + labelled.
                if !inset.is_empty() {
                    let inset_polys = crate::earth::inset_km(region);
                    let tris: Vec<_> = inset_polys.iter()
                        .map(|p| (p.clone(), crate::earth::triangulate(p))).collect();
                    let (mut ix0, mut iy0, mut ix1, mut iy1) =
                        (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                    // Box sized by Alaska alone; Hawaii (far
                    // southwest in true position) is placed in
                    // the box corner, atlas-style.
                    for &(x, y) in &tris[0].0 {
                        ix0 = ix0.min(x); iy0 = iy0.min(y);
                        ix1 = ix1.max(x); iy1 = iy1.max(y);
                    }
                    let px_per_km = (zoom as f64 / km).max(1e-6);
                    let want_w = (ix1 - ix0) * px_per_km;
                    let max_w = rect.width() as f64 * 0.38;
                    let shrink = if want_w > max_w { max_w / want_w } else { 1.0 };
                    let sc = px_per_km * shrink;
                    let box_w = ((ix1 - ix0) * sc) as f32 + 16.0;
                    let box_h = ((iy1 - iy0) * sc) as f32 + 30.0;
                    let origin = Pos2::new(rect.min.x + 12.0, rect.max.y - 44.0 - box_h);
                    let box_rect = egui::Rect::from_min_size(origin, Vec2::new(box_w, box_h));
                    painter.rect_filled(box_rect, 6.0,
                        Color32::from_rgba_unmultiplied(16, 18, 22, 205));
                    painter.rect_stroke(box_rect, 6.0,
                        egui::Stroke::new(1.0, Color32::from_gray(90)),
                        egui::StrokeKind::Inside);
                    for (ii, _pi) in inset.clone().enumerate() {
                        let (poly, tri_idx) = &tris[ii];
                        let (px0, py1) = if ii == 0 { (ix0, iy1) } else {
                            let (mut a, mut b) = (f64::MAX, f64::MIN);
                            for &(x, y) in poly { a = a.min(x); b = b.max(y); }
                            (a, b)
                        };
                        let y_off = if ii == 0 { 22.0 }
                            else { box_h - 8.0 - ((py1 - poly.iter().map(|p| p.1)
                                .fold(f64::MAX, f64::min)) * sc) as f32 };
                        let pts: Vec<Pos2> = poly.iter().map(|&(x, y)| Pos2::new(
                            origin.x + 8.0 + ((x - px0) * sc) as f32,
                            origin.y + y_off + ((py1 - y) * sc) as f32)).collect();
                        let mut mesh = egui::Mesh::default();
                        for tri in tri_idx {
                            let base = mesh.vertices.len() as u32;
                            for &i in tri {
                                mesh.vertices.push(egui::epaint::Vertex {
                                    pos: pts[i], uv: egui::epaint::WHITE_UV, color: fill });
                            }
                            mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
                        }
                        painter.add(egui::Shape::mesh(mesh));
                        let mut closed = pts.clone();
                        if let Some(&first) = pts.first() { closed.push(first); }
                        painter.add(egui::Shape::line(closed, egui::Stroke::new(1.4, edge)));
                    }
                    painter.text(origin + Vec2::new(8.0, 4.0), egui::Align2::LEFT_TOP,
                        if shrink < 0.999 {
                            format!("Alaska + Hawaii inset ×{shrink:.2} (not to scale)")
                        } else { "Alaska + Hawaii inset (true scale)".into() },
                        egui::FontId::proportional(11.0), Color32::from_rgb(255, 230, 210));
                }
                let (rw, rh) = crate::earth::region_extent_km(region);
                painter.text(to_screen(cx, cy - crate::earth::region_bbox_km(region).3 / km) + egui::vec2(0.0, -10.0),
                    egui::Align2::CENTER_BOTTOM,
                    format!("{} · {:.0}×{:.0} km · equal-area", region.name, rw, rh),
                    egui::FontId::proportional(13.0),
                    Color32::from_rgb(255, 230, 210));
            }
        }
        let mut placed: Vec<egui::Rect> = Vec::new();
        if self.layers.decor {
            for icon in &map.decor {
                let sz = (icon.size as f32 * zoom).clamp(10.0, 320.0);
                placed.push(egui::Rect::from_center_size(
                    to_screen(icon.x, icon.y), Vec2::splat(sz * 1.1)));
            }
        }
        // Label declutter helpers: measured text, overlap-area scoring.
        let overlap_area = |a: egui::Rect, b: egui::Rect| -> f32 {
            let x = (a.max.x.min(b.max.x) - a.min.x.max(b.min.x)).max(0.0);
            let y = (a.max.y.min(b.max.y) - a.min.y.max(b.min.y)).max(0.0);
            x * y
        };
        let overflow = |r: egui::Rect| -> f32 {
            (rect.min.x - r.min.x).max(0.0) + (r.max.x - rect.max.x).max(0.0)
                + (rect.min.y - r.min.y).max(0.0) + (r.max.y - rect.max.y).max(0.0)
        };
        if self.layers.labels {
            // Capital dots (+ their label zone) are obstacles for
            // KINGDOM labels only (VELMAR vs Velgrad); capital labels
            // are not repelled by their own dot box.
            let mut dot_obstacles: Vec<egui::Rect> = Vec::new();
            if self.layers.towns {
                for b in map.active_burgs().filter(|b| b.capital) {
                    dot_obstacles.push(egui::Rect::from_center_size(
                        to_screen(b.x, b.y), Vec2::new(96.0, 44.0)));
                }
            }
            // Largest kingdoms first; each label tries scored offsets
            // around its centroid instead of stacking on neighbours
            // (Skarfjord/Havstrand, Tarnova/Qasral clusters).
            let stats = map.state_stats();
            let mut states: Vec<_> = map.active_states().collect();
            states.sort_by_key(|s| std::cmp::Reverse(stats.get(&s.id).map(|v| v.0).unwrap_or(0)));
            for s in states {
                if let Some((x, y)) = map.state_centroid(s.id) {
                    let mut base = to_screen(x, y);
                    if let Some(cap) = map.burgs.iter().find(|b| b.id == s.capital_burg && !b.removed) {
                        let cpos = to_screen(cap.x, cap.y);
                        let d = base - cpos;
                        if d.length() < 48.0 {
                            let dir = if d.length() > 1.0 { d.normalized() } else { Vec2::new(0.0, -1.0) };
                            base = cpos + dir * 48.0;
                        }
                    }
                    // Try shrinking before escaping: narrow/small
                    // kingdoms (HAVSTRAND, QASRAL) get a smaller
                    // label inside their territory instead of a
                    // full-size one spilling over neighbours/sea.
                    let text = s.name.to_uppercase();
                    let base_size = (26.0 * zoom * self.layers.label_style.kingdom.scale as f32).clamp(10.0, 42.0);
                    let offsets = [
                        Vec2::ZERO, Vec2::new(0.0, -30.0), Vec2::new(0.0, 30.0),
                        Vec2::new(-52.0, 0.0), Vec2::new(52.0, 0.0),
                        Vec2::new(-52.0, -30.0), Vec2::new(52.0, -30.0),
                        Vec2::new(-52.0, 30.0), Vec2::new(52.0, 30.0),
                        Vec2::new(0.0, -60.0), Vec2::new(0.0, 60.0),
                        Vec2::new(-84.0, -30.0), Vec2::new(84.0, -30.0),
                        Vec2::new(-84.0, 30.0), Vec2::new(84.0, 30.0),
                    ];
                    // (score, pos, rect, label_overlap, escape, size)
                    let mut best: Option<(f32, Pos2, egui::Rect, f32, f32, f32)> = None;
                    if !rect.expand(90.0).contains(base) { continue; }
                    for shrink in [1.0f32, 0.82, 0.66] {
                        let size = (base_size * shrink).max(10.5);
                        if shrink < 1.0 && size >= base_size { continue; }
                        let tsize = painter.layout_no_wrap(text.clone(), cinzel(size), Color32::WHITE).size();
                        for off in offsets {
                            // Clamp inside the canvas: never clip.
                            let half = (tsize + Vec2::new(8.0, 4.0)) / 2.0;
                            let pos = Pos2::new(
                                if half.x * 2.0 + 4.0 < rect.width() {
                                    (base.x + off.x).clamp(rect.min.x + half.x + 2.0, rect.max.x - half.x - 2.0)
                                } else { rect.center().x },
                                if half.y * 2.0 + 4.0 < rect.height() {
                                    (base.y + off.y).clamp(rect.min.y + half.y + 2.0, rect.max.y - half.y - 2.0)
                                } else { rect.center().y },
                            );
                            let r = egui::Rect::from_center_size(pos, tsize + Vec2::new(8.0, 4.0));
                            let label_overlap: f32 = placed.iter().map(|p| overlap_area(*p, r)).sum();
                            let overlap: f32 = label_overlap
                                + dot_obstacles.iter().map(|p| overlap_area(*p, r)).sum::<f32>() * 3.0;
                            let escape = grid_fraction(r, Some(s.id));
                            let score = overlap * 4.0 + overflow(r) * 40.0 + off.length() * 1.5
                                + escape * 4200.0 + (1.0 - shrink) * 260.0;
                            if best.map(|(bs, _, _, _, _, _)| score < bs).unwrap_or(true) {
                                best = Some((score, pos, r, label_overlap, escape, size));
                            }
                        }
                    }
                    let (_, pos, label_rect, overlap, escape, size) = best.unwrap();
                    // At fit zoom a label that still mostly escapes
                    // its territory (or stacks on neighbours) hides
                    // rather than lying about where the kingdom is;
                    // it returns as soon as you zoom in.
                    let cells = stats.get(&s.id).map(|v| v.0).unwrap_or(0);
                    if zoom < 0.7 && ((cells < 160 && overlap > label_rect.area() * 0.30)
                        || (cells < 260 && escape > 0.55)) {
                        continue;
                    }
                    let g = self.layers.label_style.kingdom;
                    if g.halo {
                        for (dx, dy) in [(-1.5, 0.0), (1.5, 0.0), (0.0, -1.5), (0.0, 1.5)] {
                            painter.text(pos + Vec2::new(dx, dy), egui::Align2::CENTER_CENTER, &text, cinzel(size), c32(g.halo_color));
                        }
                    }
                    painter.text(pos, egui::Align2::CENTER_CENTER, &text, cinzel(size), c32(g.color));
                    placed.push(label_rect);
                }
            }
        }
        // Decorative placed icons (pass 26) over towns, under labels.
        if self.layers.decor {
            for icon in &map.decor {
                let pos = to_screen(icon.x, icon.y);
                let size = (icon.size as f32 * zoom).clamp(10.0, 320.0);
                painter.circle_filled(pos, size * 0.52,
                    Color32::from_rgba_unmultiplied(250, 247, 238, 200));
                let (segs, discs) = crate::icons::glyph(icon.kind);
                for (i, (a, b)) in segs.iter().enumerate() {
                    let seed = (icon.id as u64).wrapping_mul(2654435761)
                        ^ (i as u64).wrapping_mul(0x9E37);
                    for (p, q) in crate::icons::wobble(*a, *b, seed) {
                        painter.line_segment([
                            pos + Vec2::new(p.0 as f32 * size, p.1 as f32 * size),
                            pos + Vec2::new(q.0 as f32 * size, q.1 as f32 * size)],
                            Stroke::new((size * 0.055).clamp(1.0, 3.2),
                                c32(icon.kind.ink())));
                    }
                }
                for (c, rad) in &discs {
                    painter.circle_filled(
                        pos + Vec2::new(c.0 as f32 * size, c.1 as f32 * size),
                        *rad as f32 * size, c32(icon.kind.ink()));
                }
                if self.selected_decor == Some(icon.id) {
                    painter.circle_stroke(pos, size * 0.60,
                        Stroke::new(1.8, TEXT));
                }
            }
            // Ghost preview of the icon to place.
            if self.tool == Tool::Decor {
                let over_icon = response.hover_pos().map(|pos| {
                    let (hx, hy) = to_map(pos);
                    map.decor.iter().any(|i| (i.x - hx).powi(2) + (i.y - hy).powi(2)
                        <= ((i.size * 0.55).max(16.0 / zoom as f64)).powi(2))
                }).unwrap_or(false);
                if !over_icon {
                if let Some(pos) = response.hover_pos() {
                    let size = (self.decor_size * zoom).clamp(10.0, 320.0);
                    painter.circle_stroke(pos, size * 0.52,
                        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 160)));
                    let (segs, _) = crate::icons::glyph(self.decor_kind);
                    for (a, b) in &segs {
                        painter.line_segment([
                            pos + Vec2::new(a.0 as f32 * size, a.1 as f32 * size),
                            pos + Vec2::new(b.0 as f32 * size, b.1 as f32 * size)],
                            Stroke::new(1.2,
                                Color32::from_rgba_unmultiplied(255, 255, 255, 170)));
                    }
                }
                }
            }
        }

        if self.layers.towns && !(self.compare_on && zoom < 0.25) {
            let mut burgs: Vec<_> = map.active_burgs().collect();
            burgs.sort_by(|a, b| b.capital.cmp(&a.capital).then(b.population.partial_cmp(&a.population).unwrap()));
            for burg in burgs {
                let pos = to_screen(burg.x, burg.y);
                if self.layers.hand_icons && zoom > 0.32 {
                    let kind = crate::icons::burg_icon(map, burg);
                    let size = if burg.capital { 26.0 } else { 16.0 } * zoom.clamp(0.55, 1.6);
                    painter.circle_filled(pos, size * 0.52,
                        Color32::from_rgba_unmultiplied(250, 247, 238, 215));
                    let (segs, discs) = crate::icons::glyph(kind);
                    for (i, (a, b)) in segs.iter().enumerate() {
                        let pieces = crate::icons::wobble(*a, *b,
                            (burg.id as u64).wrapping_mul(2654435761)
                                ^ (i as u64).wrapping_mul(0x9E37));
                        for (p, q) in pieces {
                            painter.line_segment([
                                pos + Vec2::new(p.0 as f32 * size, p.1 as f32 * size),
                                pos + Vec2::new(q.0 as f32 * size, q.1 as f32 * size)],
                                Stroke::new(1.4, c32(kind.ink())));
                        }
                    }
                    for (c, rad) in discs {
                        painter.circle_filled(
                            pos + Vec2::new(c.0 as f32 * size, c.1 as f32 * size),
                            rad as f32 * size, c32(kind.ink()));
                    }
                } else if burg.capital {
                    painter.circle_filled(pos, 5.0, Color32::from_rgb(250, 247, 238));
                    painter.circle_filled(pos, 3.2, Color32::from_rgb(25, 22, 18));
                    painter.circle_filled(pos, 1.3, Color32::from_rgb(250, 247, 238));
                } else {
                    painter.circle_filled(pos, 2.4, Color32::from_rgb(250, 247, 238));
                    painter.circle_filled(pos, 1.5, Color32::from_rgb(45, 40, 34));
                }
                if self.selected_burg == Some(burg.id) {
                    painter.circle_stroke(pos, 10.0, Stroke::new(2.0, TEXT));
                }
                if self.layers.labels && (burg.capital
                    || (zoom > 0.85 && self.layers.label_density >= 2)
                    || (zoom > 0.85 && self.layers.label_density == 1 && burg.population >= 4.0)) {
                    // Garamond mixed-case; 16 scored anchors (8 directions
                    // x 2 distances), measured text, overlap-area cost.
                    // Non-capitals drop on any collision; capitals take
                    // the least-bad anchor instead of stacking.
                    let gstyle = if burg.capital { self.layers.label_style.capital } else { self.layers.label_style.town };
                    let size = if burg.capital {
                        (20.0 * zoom * gstyle.scale as f32).clamp(11.0, 26.0)
                    } else { 15.0 * gstyle.scale as f32 };
                    let tsize = painter.layout_no_wrap(burg.name.clone(), garamond(size), Color32::WHITE).size();
                    let mut best: Option<(f32, Pos2, egui::Rect, f32)> = None;
                    for gap in [8.0f32, 22.0, 40.0] {
                        let dirs = [
                            Vec2::new(1.0, 0.0), Vec2::new(-1.0, 0.0),
                            Vec2::new(0.0, -1.0), Vec2::new(0.0, 1.0),
                            Vec2::new(0.7, -0.7), Vec2::new(-0.7, -0.7),
                            Vec2::new(0.7, 0.7), Vec2::new(-0.7, 0.7),
                        ];
                        for dir in dirs {
                            let center = pos + Vec2::new(
                                dir.x * (tsize.x / 2.0 + gap),
                                dir.y * (tsize.y / 2.0 + gap * 0.7),
                            );
                            let r = egui::Rect::from_center_size(center, tsize + Vec2::new(6.0, 3.0));
                            let overlap: f32 = placed.iter().map(|p| overlap_area(*p, r)).sum();
                            let mut score = overlap * 4.0 + overflow(r) * 40.0 + gap * 2.0;
                            if burg.capital {
                                // Stay associated: water + far anchors lose.
                                score += water_fraction(r) * 6500.0;
                                score += (center - pos).length() * 2.0;
                            }
                            if best.map(|(bs, _, _, _)| score < bs).unwrap_or(true) {
                                best = Some((score, center, r, overlap));
                            }
                        }
                    }
                    let (_, center, label_rect, overlap) = best.unwrap();
                    if burg.capital || overlap == 0.0 {
                        if gstyle.halo {
                            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                                painter.text(center + Vec2::new(dx, dy), egui::Align2::CENTER_CENTER, &burg.name, garamond(size), c32(gstyle.halo_color));
                            }
                        }
                        painter.text(center, egui::Align2::CENTER_CENTER, &burg.name, garamond(size), c32(gstyle.color));
                        placed.push(label_rect);
                    }
                }
            }
        }

        // River/route names appear as you zoom in (decluttered).
        if self.layers.labels && zoom > 1.05 && self.layers.label_density > 0 {
            if self.layers.rivers {
                let mut rivers: Vec<_> = map.active_rivers().collect();
                rivers.sort_by(|a, b| b.length.partial_cmp(&a.length).unwrap());
                for river in rivers {
                    if river.name.is_empty() || river.cells.len() < 3 { continue; }
                    let mid = river.cells[river.cells.len() / 2];
                    if let Some(c) = map.cells.get(mid) {
                        let pos = to_screen(c.x, c.y);
                        let w = river.name.len() as f32 * 6.5;
                        let r = egui::Rect::from_center_size(pos, Vec2::new(w, 14.0));
                        if rect.contains_rect(r) && !placed.iter().any(|p| p.intersects(r)) {
                            let pos = pos + Vec2::new(0.0, -9.0);
                            let g = self.layers.label_style.river;
                            if g.halo {
                                for (dx, dy) in [(-1.0,0.0),(1.0,0.0),(0.0,-1.0),(0.0,1.0)] {
                                    painter.text(pos + Vec2::new(dx, dy), egui::Align2::CENTER_CENTER, &river.name,
                                        garamond(14.0 * g.scale as f32), c32(g.halo_color));
                                }
                            }
                            painter.text(pos, egui::Align2::CENTER_CENTER, &river.name,
                                garamond(14.0 * g.scale as f32), c32(g.color));
                            placed.push(r);
                        }
                    }
                }
            }
            if self.layers.routes && zoom > 1.45 {
                for route in map.active_routes() {
                    if route.name.is_empty() || route.points.len() < 3 { continue; }
                    let (x, y) = route.points[route.points.len() / 2];
                    let pos = to_screen(x, y);
                    let w = route.name.len() as f32 * 6.0;
                    let r = egui::Rect::from_center_size(pos, Vec2::new(w, 13.0));
                    if rect.contains_rect(r) && !placed.iter().any(|p| p.intersects(r)) {
                        let pos = pos + Vec2::new(0.0, -8.0);
                        let g = self.layers.label_style.route;
                        if g.halo {
                            for (dx, dy) in [(-1.0,0.0),(1.0,0.0),(0.0,-1.0),(0.0,1.0)] {
                                painter.text(pos + Vec2::new(dx, dy), egui::Align2::CENTER_CENTER, &route.name,
                                    garamond(13.0 * g.scale as f32), c32(g.halo_color));
                            }
                        }
                        painter.text(pos, egui::Align2::CENTER_CENTER, &route.name,
                            garamond(13.0 * g.scale as f32), c32(g.color));
                        placed.push(r);
                    }
                }
            }
        }

        // Inline label editor (Label tool): floating field at the label.
        if let Some(edit) = &mut self.label_edit {
            let area = egui::Area::new(egui::Id::unique("label-edit"))
                .fixed_pos(edit.pos + Vec2::new(10.0, -14.0))
                .order(egui::Order::Middle);
            let mut commit = false;
            let mut cancel = false;
            area.show(ui.ctx(), |ui| {
                let resp = ui.add(egui::TextEdit::singleline(&mut edit.text).desired_width(170.0));
                if edit.focus { resp.request_focus(); edit.focus = false; }
                if resp.lost_focus() {
                    // Enter commits; Esc or click-away cancels, so chrome
                    // actions (Save/Undo) never race a pending rename.
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) { commit = true; }
                    else { cancel = true; }
                }
            });
            if cancel {
                self.label_edit = None;
                self.status = "Rename cancelled".into();
            } else if commit {
                let edit = self.label_edit.take().unwrap();
                let name = edit.text.trim().to_string();
                let dup = match edit.target {
                    LabelTarget::Burg(id) => map.name_taken("town", &name, id),
                    LabelTarget::State(id) => map.name_taken("kingdom", &name, id),
                };
                if dup {
                    self.status = format!("'{name}' already exists — rename cancelled");
                } else if !name.is_empty() {
                    let snap = map.snapshot();
                    let changed = match edit.target {
                        LabelTarget::Burg(id) => map.burgs.iter_mut().find(|b| b.id == id && !b.removed)
                            .map(|b| { let c = b.name != name; b.name = name.clone(); c }).unwrap_or(false),
                        LabelTarget::State(id) => map.states.iter_mut().find(|st| st.id == id && !st.removed)
                            .map(|st| {
                                let c = st.name != name;
                                if st.full_name == st.name { st.full_name = name.clone(); } else if let Some(prefix) = st.full_name.strip_suffix(&st.name.clone()) { st.full_name = format!("{prefix}{name}"); }
                                st.name = name.clone(); c
                            }).unwrap_or(false),
                    };
                    if changed {
                        push_snapshot_raw(&mut self.undo, &mut self.redo, snap);
                        mark_dirty!(self);
                        self.status = format!("Renamed to {name}");
                    }
                }
            }
        }

        // Measure overlay
        if self.measure.len() >= 2 {
            for pair in self.measure.windows(2) {
                let (a, b) = (to_screen(pair[0].0, pair[0].1), to_screen(pair[1].0, pair[1].1));
                painter.line_segment([a, b], Stroke::new(2.0, Color32::WHITE));
                let seg_km = ((pair[1].0 - pair[0].0).powi(2)
                    + (pair[1].1 - pair[0].1).powi(2)).sqrt() * map.distance_scale;
                let mid = a + (b - a) * 0.5;
                painter.rect_filled(egui::Rect::from_center_size(mid, egui::vec2(76.0, 18.0)),
                    4.0, Color32::from_rgba_unmultiplied(16, 18, 22, 210));
                painter.text(mid, egui::Align2::CENTER_CENTER,
                    crate::render::format_distance(seg_km, &map.distance_unit),
                    egui::FontId::proportional(12.0), Color32::WHITE);
            }
        }
        for &(x, y) in &self.measure {
            painter.circle_filled(to_screen(x, y), 4.0, Color32::WHITE);
        }
        if let Some(draft) = &self.draft_river {
            let pts: Vec<Pos2> = draft.iter().filter_map(|&c| map.cells.get(c))
                .map(|c| to_screen(c.x, c.y)).collect();
            for pair in pts.windows(2) {
                painter.line_segment([pair[0], pair[1]], Stroke::new(2.4, Color32::from_rgb(90, 170, 255)));
            }
            for p in pts {
                painter.circle_filled(p, 4.5, Color32::from_rgb(90, 170, 255));
                painter.circle_stroke(p, 4.5, Stroke::new(1.2, Color32::WHITE));
            }
        }
        if let Some(draft) = &self.draft_route {
            let pts: Vec<Pos2> = draft.iter().map(|p| to_screen(p.0, p.1)).collect();
            for pair in pts.windows(2) {
                painter.line_segment([pair[0], pair[1]], Stroke::new(2.4, ACCENT2));
            }
            for p in pts {
                painter.circle_filled(p, 4.5, ACCENT2);
                painter.circle_stroke(p, 4.5, Stroke::new(1.2, Color32::WHITE));
            }
        }

        // Coastline stroke ghost: translucent level-coloured band.
        if self.tool == Tool::Coastline && !self.coast_stroke.is_empty() {
            let level_h = if self.creator_mode == CreatorMode::Erase { 8.0 }
                else { MapData::HEIGHT_LEVELS[self.creator_level].1 };
            let col = c32(crate::render::terrain_color(level_h));
            let pts: Vec<Pos2> = self.coast_stroke.iter().map(|&(x, y)| to_screen(x, y)).collect();
            if self.creator_mode == CreatorMode::LassoFill {
                // Closed outline preview (fill happens on release).
                for pair in pts.windows(2) {
                    painter.line_segment([pair[0], pair[1]],
                        Stroke::new(2.0, Color32::WHITE));
                }
                if pts.len() > 2 {
                    painter.line_segment([*pts.last().unwrap(), pts[0]],
                        Stroke::new(1.5, Color32::from_rgba_unmultiplied(255,255,255,160)));
                }
            } else {
                for pair in pts.windows(2) {
                    painter.line_segment([pair[0], pair[1]],
                        Stroke::new((self.brush * 2.0 * zoom).max(2.0),
                            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 110)));
                }
            }
            for p in pts {
                painter.circle_filled(p, (self.brush * zoom).max(2.0),
                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 110));
            }
        }
        if self.tool == Tool::Coastline
            && self.reference.as_ref().map(|r| r.visible && r.move_mode).unwrap_or(false) {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                if let Some(r) = &mut self.reference { r.move_mode = false; }
            } else {
                let banner = egui::Rect::from_min_size(
                    Pos2::new(rect.center().x - 170.0, rect.min.y + 12.0),
                    Vec2::new(340.0, 26.0));
                painter.rect_filled(banner, 6.0,
                    Color32::from_rgba_unmultiplied(16, 18, 22, 220));
                painter.text(banner.center(), egui::Align2::CENTER_CENTER,
                    "Moving reference — drag to place · Esc to paint",
                    egui::FontId::proportional(13.0), Color32::WHITE);
            }
        }
        // Brush preview
        if matches!(self.tool, Tool::Kingdom | Tool::Culture | Tool::Height | Tool::Province | Tool::Biome)
            || (self.tool == Tool::Coastline && self.creator_mode != CreatorMode::LassoFill) {
            if let Some(pos) = response.hover_pos() {
                painter.circle_stroke(pos, self.brush * zoom, Stroke::new(1.5, Color32::WHITE));
                painter.circle_stroke(pos, self.brush * zoom, Stroke::new(0.7, Color32::from_gray(40)));
                painter.circle_filled(pos, 2.0, Color32::WHITE);
            }
        }

        if self.layers.grid {
            let step = 100.0f32;
            let mut gx = step;
            while (gx as f64) < map.width {
                painter.line_segment([to_screen(gx as f64, 0.0), to_screen(gx as f64, map.height)],
                    Stroke::new(0.7, Color32::from_rgba_unmultiplied(90, 100, 110, 110)));
                gx += step;
            }
            let mut gy = step;
            while (gy as f64) < map.height {
                painter.line_segment([to_screen(0.0, gy as f64), to_screen(map.width, gy as f64)],
                    Stroke::new(0.7, Color32::from_rgba_unmultiplied(90, 100, 110, 110)));
                gy += step;
            }
        }
        if self.layers.legend {
            let states: Vec<_> = map.active_states().cloned().collect();
            let row_h = 18.0;
            let box_h = 12.0 + row_h * states.len() as f32;
            let origin = Pos2::new(rect.min.x + 12.0, rect.min.y + 12.0);
            painter.rect_filled(egui::Rect::from_min_size(origin, Vec2::new(150.0, box_h)),
                6.0, Color32::from_rgba_unmultiplied(16, 18, 22, 205));
            for (i, st) in states.iter().enumerate() {
                let y = origin.y + 8.0 + i as f32 * row_h;
                painter.rect_filled(egui::Rect::from_min_size(
                    Pos2::new(origin.x + 8.0, y), Vec2::splat(12.0)), 3.0, c32(st.color));
                painter.text(Pos2::new(origin.x + 26.0, y + 6.0),
                    egui::Align2::LEFT_CENTER, &st.full_name,
                    egui::FontId::proportional(12.0), TEXT);
            }
        }
        // On-canvas creator step guide (pass 38): the prompt lives
        // where the work happens, not buried in the inspector.
        if self.creator_guide && !self.show_welcome && !self.show_new_blank
            && self.heightmap.is_none() {
            let (lname, lh) = MapData::HEIGHT_LEVELS[self.creator_level];
            let painted = map.cells.iter()
                .filter(|c| c.is_land() && c.state != 0).count();
            let (step, title, body) = creator_prompt(
                map.land_cells(), self.creator_shaping_done,
                map.active_states().count(), painted,
                map.active_burgs().count(),
                map.active_burgs().any(|b| b.capital),
                self.reference.as_ref().filter(|r| r.visible)
                    .map(|r| (r.label.as_str(),
                              matches!(r.kind, ReferenceKind::Template(_)))),
                self.creator_mode, &height_level_label(lname, lh), lh >= 20.0);
            let land_now = map.land_cells();
            let guide_w = (rect.width() - 24.0).clamp(220.0, 360.0);
            let guide_pos = rect.min + Vec2::new(12.0,
                if self.layers.legend { 190.0 } else { 12.0 });
            let mut hide = false;
            let mut guide_action: Option<&'static str> = None;
            egui::Area::new(egui::Id::new("creator-step-guide"))
                .fixed_pos(guide_pos)
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(16, 18, 22, 232))
                        .stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(guide_w - 24.0);
                            ui.horizontal(|ui| {
                                for (i, label) in ["1 Land", "2 Country",
                                                   "3 Towns", "4 Rivers"].iter().enumerate() {
                                    let active = step == i + 1;
                                    let done = step > i + 1;
                                    ui.label(egui::RichText::new(*label)
                                        .size(12.0)
                                        .strong()
                                        .color(if active { ACCENT }
                                               else if done { ACCENT2 }
                                               else { MUTED }));
                                    if i < 3 {
                                        ui.label(egui::RichText::new("›")
                                            .color(MUTED).size(12.0));
                                    }
                                }
                                ui.with_layout(egui::Layout::right_to_left(
                                    egui::Align::Center), |ui| {
                                    if ui.small_button("Hide").clicked() {
                                        hide = true;
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(&title)
                                .strong().size(15.0).color(TEXT));
                            ui.label(egui::RichText::new(&body)
                                .size(13.0).color(MUTED));
                            ui.add_space(6.0);
                            let action = match step {
                                1 if land_now > 0 => Some(("done", "Done shaping > add a country")),
                                2 => Some(("kingdom", "Paint Kingdom >")),
                                3 => Some(("towns", "Place Towns >")),
                                4 => Some(("rivers", "Edit Rivers >")),
                                _ => None,
                            };
                            if let Some((id, label)) = action {
                                if ui.button(label).clicked() {
                                    guide_action = Some(id);
                                }
                            }
                        });
                });
            if hide { self.creator_guide = false; }
            match guide_action {
                Some("done") => {
                    self.creator_shaping_done = true;
                    self.tool = Tool::Kingdom;
                }
                Some("kingdom") => self.tool = Tool::Kingdom,
                Some("towns") => self.tool = Tool::Towns,
                Some("rivers") => self.tool = Tool::River,
                _ => {}
            }
        }
        // Compass + scale + zoom pill
        let compass = Pos2::new(rect.max.x - 28.0, rect.min.y + 36.0);
        painter.circle_stroke(compass, 16.0, Stroke::new(1.0, Color32::from_gray(80)));
        painter.line_segment([compass + Vec2::new(0.0, 12.0), compass + Vec2::new(0.0, -11.0)], Stroke::new(1.2, Color32::from_gray(45)));
        painter.line_segment([compass + Vec2::new(-4.0, -4.0), compass + Vec2::new(0.0, -13.0)], Stroke::new(1.2, Color32::from_gray(45)));
        painter.line_segment([compass + Vec2::new(4.0, -4.0), compass + Vec2::new(0.0, -13.0)], Stroke::new(1.2, Color32::from_gray(45)));
        painter.text(compass + Vec2::new(0.0, -24.0), egui::Align2::CENTER_CENTER, "N", cinzel(12.0), Color32::from_gray(45));
        // Dynamic: round distance nearest ~170 screen px at
        // current zoom (was fixed choice, bar shrank/grew).
        let km = crate::render::nice_distance(
            170.0 / zoom.max(0.01) as f64 * map.distance_scale);
        let bar_w = (km / map.distance_scale.max(0.001)) as f32 * zoom;
        let bar_y = rect.max.y - 24.0;
        let bar_x = rect.min.x + 24.0;
        for i in 0..4 {
            let col = if i % 2 == 0 { Color32::from_gray(40) } else { Color32::from_rgb(246, 241, 226) };
            painter.rect_filled(
                egui::Rect::from_min_size(Pos2::new(bar_x + bar_w * i as f32 / 4.0, bar_y), Vec2::new(bar_w / 4.0, 6.0)),
                0.0,
                col,
            );
        }
        painter.text(Pos2::new(bar_x, bar_y - 12.0), egui::Align2::CENTER_CENTER, "0", cinzel(13.0), Color32::from_gray(45));
        painter.text(
            Pos2::new(bar_x + bar_w, bar_y - 12.0),
            egui::Align2::CENTER_CENTER,
            format!("{} {}", km as i64, map.distance_unit),
            cinzel(13.0),
            Color32::from_gray(45),
        );
        self.frame_ms = self.frame_ms * 0.9 + canvas_start.elapsed().as_secs_f32() * 1000.0 * 0.1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_atomic_write_and_cancel_semantics() {
        let dir = std::env::temp_dir().join("fg-export-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("atlas.svg");
        std::fs::write(&path, "old good export").unwrap();
        write_atomic(&path, b"new export").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new export");
        // Unique temps: two allocations never collide, and no
        // temp file is left behind in the directory.
        assert_ne!(export_temp_path(&path), export_temp_path(&path));
        assert!(std::fs::read_dir(&dir).unwrap().flatten()
            .all(|e| !e.file_name().to_string_lossy().contains("fg-tmp")));
        // Image atomic save lands a real PNG.
        let img = image::RgbImage::from_pixel(4, 4, image::Rgb([10, 20, 30]));
        let png = dir.join("atlas.png");
        save_image_atomic(&img, &png).unwrap();
        assert!(png.exists());
        assert!(std::fs::read_dir(&dir).unwrap().flatten()
            .all(|e| !e.file_name().to_string_lossy().contains("fg-tmp")));
        // Cancelled render returns None (no partial image).
        let map = MapData::load(std::path::Path::new("assets/ARE.map")).unwrap();
        let cancelled = crate::render::render_image_progress(
            &map, Layers::default(), 0.5, true, &|_| false);
        assert!(cancelled.is_none());
        let phases = std::cell::RefCell::new(Vec::new());
        let done = crate::render::render_image_progress(
            &map, Layers::default(), 0.5, true,
            &|f| { phases.borrow_mut().push(f); true });
        assert!(done.is_some());
        let phases = phases.borrow();
        assert!(phases.windows(2).all(|w| w[0] <= w[1]), "progress monotonic: {phases:?}");
        assert!(*phases.last().unwrap() > 0.9);
    }

    #[test]
    fn reference_tracing_transform_legend_and_fill() {
        // Template ghost: bbox centred, exact requested width,
        // north up (max lat = min map y).
        for slug in ["germany", "belgium", "europe"] {
            let polys = reference_template_polys(slug, (500.0, 600.0), 720.0);
            assert!(!polys.is_empty(), "{slug} polys");
            let (mut x0, mut x1) = (f64::MAX, f64::MIN);
            for &(x, _) in polys.iter().flatten() { x0 = x0.min(x); x1 = x1.max(x); }
            assert!((x1 - x0 - 720.0).abs() < 0.5, "{slug} width {}", x1 - x0);
            assert!(((x0 + x1) / 2.0 - 500.0).abs() < 0.5, "{slug} centred");
            assert!(reference_template_aspect(slug) > 0.2);
        }
        assert!(reference_template_polys("nope", (0.0, 0.0), 100.0).is_empty());
        // Height legend in metres/depth (Azgaar formula).
        assert_eq!(height_level_label("Plains", 32.0), "Plains · 196 m");
        assert_eq!(height_level_label("Mountains", 72.0), "Mountains · 2,916 m");
        assert_eq!(height_level_label("Ocean", 8.0), "Ocean · 75 m deep");
        assert_eq!(height_level_label("Deep ocean", 2.0), "Deep ocean · 450 m deep");
        // Snap-fill Germany ghost on a blank ocean via the app path:
        // land appears, one undo entry, reference survives fill.
        let mut app = App::new(None);
        app.show_welcome = false;
        app.pending_untitled_recovery = None;
        let blank = MapData::blank_ocean(960.0, 1200.0, "Trace", 1.11).unwrap();
        assert_eq!(blank.land_cells(), 0);
        app.map = Some(blank);
        app.reference = Some(ReferenceOverlay {
            label: "Germany".into(), kind: ReferenceKind::Template("germany"),
            centre: (480.0, 600.0), width: 650.0, opacity: 0.45,
            visible: true, move_mode: false,
            aspect: reference_template_aspect("germany"), texture: None,
            rotation_deg: 0.0, blend: RefBlend::Normal, source: None,
        });
        app.creator_level = 4; // Plains 196 m
        app.fill_reference_outline();
        let land = app.map.as_ref().unwrap().land_cells();
        assert!(land > 200, "Germany fill land cells {land}");
        assert_eq!(app.undo.len(), 1);
        assert!(app.reference.is_some(), "ghost stays for painting over");
        app.do_undo();
        assert_eq!(app.map.as_ref().unwrap().land_cells(), 0, "undo restores ocean");
    }
    #[test]
    fn save_as_guard_and_title_undo() {
        let dir = std::env::temp_dir().join("fg-saveas-test");
        let _ = std::fs::create_dir_all(&dir);
        let map = MapData::load(std::path::Path::new("assets/ARE.map")).unwrap();
        let target = dir.join("other.map");
        // No sidecar: fine. Foreign sidecar: refused.
        let _ = std::fs::remove_file(crate::icons::sidecar_path(&target));
        assert!(save_as_sidecar_guard(&map, None, &target).is_ok());
        std::fs::write(crate::icons::sidecar_path(&target), "{\"icons\":[]}").unwrap();
        assert!(save_as_sidecar_guard(&map, None, &target).is_err(),
            "foreign sidecar must block Save-As");
        // Saving in place over our own sidecar is fine.
        assert!(save_as_sidecar_guard(&map, Some(&target), &target).is_ok());
        // Autosave target refused.
        assert!(save_as_sidecar_guard(&map, None,
            &dir.join("x.autosave.map")).is_err());
        // Title rename: one undo entry, undo restores, empty reverts.
        let mut app = App::new(None);
        app.show_welcome = false;
        let orig = app.map.as_ref().unwrap().name.clone();
        app.title_session = Some((orig.clone(),
            app.map.as_ref().unwrap().snapshot()));
        app.map.as_mut().unwrap().name = "Renamed".into();
        app.commit_title_session();
        assert_eq!(app.undo.len(), 1);
        app.do_undo();
        assert_eq!(app.map.as_ref().unwrap().name, orig);
        app.title_session = Some((orig.clone(),
            app.map.as_ref().unwrap().snapshot()));
        app.map.as_mut().unwrap().name = "  ".into();
        app.commit_title_session();
        assert_eq!(app.map.as_ref().unwrap().name, orig, "empty title reverts");
    }
    /// Synthetic keyboard/modal test (pass 23): drives the real
    /// ui_inner through egui::Context with fabricated key events.
    /// Pins: tool keys work bare, are inert while a modal is open,
    /// Esc closes exactly one layer, delete-kingdom initial focus
    /// lands on Cancel (Enter keeps the kingdom), Tab stays in
    /// the modal, ? toggles help open and closed.
    #[test]
    fn creator_guide_steps_modes_presets_and_germany_gui_flow() {
        // Mode explanations: every mode, plain outcome language.
        for mode in [CreatorMode::SetLevel, CreatorMode::LassoFill,
                     CreatorMode::Erase, CreatorMode::Raise,
                     CreatorMode::Lower, CreatorMode::Flatten,
                     CreatorMode::Smooth] {
            let (title, help) = creator_mode_help(mode);
            assert!(!title.is_empty() && help.len() > 40, "{mode:?}");
        }
        // Step table incl. critic traps.
        let p = |land, done, k, painted, towns, cap, reference, mode, land_level|
            creator_prompt(land, done, k, painted, towns, cap, reference,
                           mode, "Plains · 196 m", land_level);
        assert_eq!(p(0,false,0,0,0,false,None,CreatorMode::SetLevel,true).0, 1);
        assert!(p(0,false,0,0,0,false,None,CreatorMode::SetLevel,false)
            .1.contains("land height"));
        assert!(p(0,false,0,0,0,false,Some(("photo.png",false)),
                   CreatorMode::SetLevel,true).2.contains("ghost image"));
        assert!(p(0,false,0,0,0,false,Some(("Germany",true)),
                   CreatorMode::SetLevel,true).2.contains("Fill outline"));
        // One stroke does not advance past shaping.
        assert_eq!(p(50,false,0,0,0,false,None,CreatorMode::SetLevel,true).0, 1);
        assert_eq!(p(500,true,0,0,0,false,None,CreatorMode::SetLevel,true).0, 2);
        // Kingdom existing but unpainted stays step 2.
        assert_eq!(p(500,true,1,0,0,false,None,CreatorMode::SetLevel,true).0, 2);
        assert_eq!(p(500,true,1,400,0,false,None,CreatorMode::SetLevel,true).0, 3);
        // Town without capital stays step 3.
        assert_eq!(p(500,true,1,400,1,false,None,CreatorMode::SetLevel,true).0, 3);
        assert_eq!(p(500,true,1,400,1,true,None,CreatorMode::SetLevel,true).0, 4);
        // Presets honest km; Germany canvas leaves sea margin.
        for (_, _, w, h, km) in BLANK_PRESETS {
            assert!(w * km > 300.0 && h * km > 300.0);
        }
        let (_, _, w, h, km) = BLANK_PRESETS[1];
        assert!((w * km - 850.0).abs() < 1.0 && (h * km - 1020.0).abs() < 1.0);
        assert!(w * km > 640.0 + 100.0 && h * km > 880.0 + 100.0,
            "Germany preset must leave sea margin");
        // GUI flow via the same App calls the buttons make:
        // Germany-sized blank -> Germany ghost -> Fill outline.
        let mut app = App::new(None);
        app.show_welcome = false;
        app.pending_untitled_recovery = None;
        app.blank_name = "Germany (from scratch)".into();
        app.blank_w = w; app.blank_h = h; app.blank_km = km;
        app.dirty = false;
        app.create_blank();
        assert!(app.creator_guide && !app.creator_shaping_done);
        assert_eq!(app.map.as_ref().unwrap().land_cells(), 0);
        assert_eq!(app.map.as_ref().unwrap().active_states().count(), 0,
            "no ARE remnants on blank canvas");
        app.place_reference_template("germany");
        assert_eq!(app.tool, Tool::Coastline);
        app.fill_reference_outline();
        let map = app.map.as_ref().unwrap();
        assert!(map.land_cells() > 200, "Germany land {}", map.land_cells());
        assert_eq!(map.active_states().count(), 0);
        // Still shaping until user says done, then step 2.
        assert_eq!(creator_prompt(map.land_cells(), app.creator_shaping_done,
            0, 0, 0, false, Some(("Germany", true)),
            CreatorMode::SetLevel, "Plains · 196 m", true).0, 1);
        app.creator_shaping_done = true;
        assert_eq!(creator_prompt(map.land_cells(), true,
            0, 0, 0, false, None,
            CreatorMode::SetLevel, "Plains · 196 m", true).0, 2);
        // Synthetic UI frame renders guide without panic.
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
            focused: true, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.ui_inner(ui));
        out.textures_delta.clear();
    }

    #[test]
    fn reference_rotation_blend_nudge_and_replace_confirm() {
        // Rotation: 90° about centre maps east -> south (y down).
        let p = rotate_point((600.0, 500.0), (500.0, 500.0), 90.0);
        assert!((p.0 - 500.0).abs() < 1e-6 && (p.1 - 600.0).abs() < 1e-6, "{p:?}");
        let p0 = rotate_point((600.0, 500.0), (500.0, 500.0), 0.0);
        assert_eq!(p0, (600.0, 500.0));
        // Blend: white paper clears under Multiply, black clears
        // under Screen, ink/bright survive.
        let px = [255, 255, 255, 255, 0, 0, 0, 255];
        let m = blend_rgba(&px, RefBlend::Multiply);
        assert_eq!(m[3], 0); assert_eq!(m[7], 255);
        let sc = blend_rgba(&px, RefBlend::Screen);
        assert_eq!(sc[3], 255); assert_eq!(sc[7], 0);
        assert_eq!(blend_rgba(&px, RefBlend::Normal), px);
        // Nudge directions + coarse.
        assert_eq!(reference_nudge(true, false, false, false, false), (-2.0, 0.0));
        assert_eq!(reference_nudge(false, false, false, true, true), (0.0, 20.0));
        // Replace confirm: requesting a template over an existing
        // ghost parks it instead of silently replacing.
        let mut app = App::new(None);
        app.place_reference_template("germany");
        assert!(app.reference.is_some());
        app.request_reference_template("belgium");
        assert!(matches!(app.pending_reference,
            Some(PendingReference::Template("belgium"))));
        assert_eq!(app.reference.as_ref().unwrap().label, "Germany");
        app.pending_reference = None; // Keep current
        assert_eq!(app.reference.as_ref().unwrap().label, "Germany");
    }

    #[test]
    fn synthetic_keyboard_and_modal_focus() {
        let ctx = egui::Context::default();
        let mut app = App::new(None);
        app.show_welcome = false;
        app.pending_untitled_recovery = None;
        let mut time = 0.0f64;
        let mut frame = |app: &mut App, events: Vec<egui::Event>| {
            time += 0.05;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO, egui::vec2(1100.0, 800.0))),
                time: Some(time),
                focused: true,
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| app.ui_inner(ui));
            out.textures_delta.clear();
        };
        // Press only per frame (press+release in one frame makes
        // egui focus navigation step twice / surrender).
        let key = |k: egui::Key| vec![
            egui::Event::Key { key: k, physical_key: None, pressed: true,
                               repeat: false, modifiers: egui::Modifiers::NONE },
        ];
        frame(&mut app, vec![]);
        // Bare tool key switches tool.
        frame(&mut app, key(egui::Key::T));
        assert_eq!(app.tool, Tool::Towns);
        // ? opens help; tool keys inert while modal open; ? closes.
        frame(&mut app, key(egui::Key::Questionmark));
        frame(&mut app, vec![]);
        assert!(app.show_help, "? opens help");
        frame(&mut app, key(egui::Key::B));
        assert_eq!(app.tool, Tool::Towns, "tool key inert under modal");
        frame(&mut app, key(egui::Key::Questionmark));
        assert!(!app.show_help, "? closes help");
        // Delete-kingdom: initial focus = Cancel, Enter keeps it.
        let victim = app.map.as_ref().unwrap().active_states().next().unwrap().id;
        let before = app.map.as_ref().unwrap().active_states().count();
        app.confirm_delete_kingdom = Some(victim);
        frame(&mut app, vec![]); // open edge: focus requested
        frame(&mut app, vec![]); // settle
        assert!(ctx.memory(|m| m.focused().is_some()), "modal takes focus");
        // Tab cycles inside the modal (focus never escapes to None
        // or chrome): collect focused ids over several Tabs.
        // egui wrap: Tab past the last modal widget yields one
        // unfocused frame, next Tab re-enters at the first modal
        // widget — focus never lands on chrome behind the modal.
        let mut seen = std::collections::HashSet::new();
        for _ in 0..8 {
            frame(&mut app, key(egui::Key::Tab));
            if let Some(f) = ctx.memory(|m| m.focused()) { seen.insert(f); }
        }
        assert!(!seen.is_empty() && seen.len() <= 3,
            "Tab cycled beyond modal controls: {}", seen.len());
        // Esc closes exactly this layer.
        frame(&mut app, key(egui::Key::Escape));
        assert!(app.confirm_delete_kingdom.is_none(), "Esc closes delete modal");
        assert_eq!(app.map.as_ref().unwrap().active_states().count(), before);
        // Reopen and press Enter on the initially-focused Cancel.
        app.confirm_delete_kingdom = Some(victim);
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        frame(&mut app, key(egui::Key::Enter));
        frame(&mut app, vec![]);
        assert!(app.confirm_delete_kingdom.is_none(), "Enter activated Cancel");
        assert_eq!(app.map.as_ref().unwrap().active_states().count(), before,
            "kingdom survives Enter on Cancel");
        // Generation counter: a mutation bumps it exactly via macro.
        let g = app.map_generation;
        mark_dirty!(app);
        assert_eq!(app.map_generation, g + 1);
        assert!(app.dirty);
    }
}
