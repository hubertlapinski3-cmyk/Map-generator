//! Headless PNG rendering and the shared colour palette.
//!
//! Terrain uses Hubert's Islamabad topographic palette, exact hex values:
//! water #B9E1FF #DCF0FF #F5FAFA, land ascending
//! #AAC378 #E6CD9B #C89B69 #C3733C #AA4B00 #A0321E.

use crate::map::{MapData, SEA_LEVEL};
use image::{Rgb, RgbImage};
use std::path::Path;

pub const WATER: [[u8; 3]; 3] = [[0xB9, 0xE1, 0xFF], [0xDC, 0xF0, 0xFF], [0xF5, 0xFA, 0xFA]];
/// Tempered ocean for the dark editor canvas (atlas keeps WATER).
pub const OCEAN: [u8; 3] = [0x5E, 0x86, 0xA6];
/// GUI shallow-water halo stops: tempered toward OCEAN so the coast
/// does not glow against near-black chrome (atlas keeps WATER).
pub const GUI_HALO: [[u8; 3]; 2] = [[0x74, 0x9C, 0xBA], [0x8D, 0xB0, 0xC6]];
pub const LAND: [[u8; 3]; 6] = [
    [0xAA, 0xC3, 0x78],
    [0xE6, 0xCD, 0x9B],
    [0xC8, 0x9B, 0x69],
    [0xC3, 0x73, 0x3C],
    [0xAA, 0x4B, 0x00],
    [0xA0, 0x32, 0x1E],
];


/// Topography palette: land stops high->low, water shallow->deep,
/// exact hex from Hubert's palette cards (pass 17) + Islamabad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub name: &'static str,
    pub land_high_low: &'static [[u8; 3]],
    pub water_shallow_deep: &'static [[u8; 3]],
}
macro_rules! hexes { ($($h:literal),+) => { &[$(hex($h)),+] } }
pub const fn hex(v: u32) -> [u8; 3] {
    [((v >> 16) & 0xff) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8]
}
pub const PALETTES: &[Palette] = &[
    Palette { name: "Islamabad",
        land_high_low: hexes!(0xA0321E, 0xAA4B00, 0xC3733C, 0xC89B69, 0xE6CD9B, 0xAAC378),
        water_shallow_deep: hexes!(0xF5FAFA, 0xDCF0FF, 0xB9E1FF) },
    Palette { name: "Havanna-2",
        land_high_low: hexes!(0xFFFFFF, 0xD2BEBE, 0x7D695A, 0xA59173, 0xCDB991, 0xE1D791, 0x96C869, 0x46AF64),
        water_shallow_deep: hexes!(0xD7EBEB, 0x96CDD2, 0x5AAFB9, 0x41A5B4, 0x3C96AA) },
    Palette { name: "Bagdad",
        land_high_low: hexes!(0xF0D7D2, 0xB46441, 0xD2A569, 0xE6C87D, 0xE1E691, 0xA0CD7D, 0x7DAF5A),
        water_shallow_deep: hexes!(0xAACDEB, 0x8CB4D7, 0x6EA0C8, 0x6496BE, 0x5082AA, 0x4678A5) },
    Palette { name: "Error",
        land_high_low: hexes!(0xB45A1E, 0xCD7D4B, 0xEBB45A, 0xFAE696, 0xBECD87, 0x78AA46),
        water_shallow_deep: hexes!(0x8CA0DC, 0x7896D2, 0x556ED2, 0x142D91) },
    Palette { name: "Valletta",
        land_high_low: hexes!(0xF0F0F0, 0xAFAFAF, 0xD7BEA0, 0xB4915A, 0x879123, 0x64821E, 0x325F19),
        water_shallow_deep: hexes!(0x6EA5EB) },
    Palette { name: "Wellington",
        land_high_low: hexes!(0x914B1E, 0xB46937, 0xE6A546, 0xEBC846, 0xF5E696, 0xA0B95F, 0x5FAF2D, 0x00552D),
        water_shallow_deep: hexes!(0xC8E6EB, 0x82D2F5, 0x0A91EB) },
];
/// Round scale-bar distance nearest `target` (1/2/2.5/5 x 10^n),
/// shared by every scale bar: 2D editor, atlas PNG/SVG, 3D,
/// palettes, submap (pass 24 — scale everywhere).
pub fn nice_distance(target: f64) -> f64 {
    if !target.is_finite() || target <= 0.0 { return 100.0; }
    let mag = 10f64.powf(target.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().map(|m| m * mag)
        .min_by(|a, b| (a - target).abs().partial_cmp(&(b - target).abs()).unwrap())
        .unwrap()
}
pub fn format_distance(v: f64, unit: &str) -> String {
    if v >= 1000.0 {
        let s = format!("{:.0}", v);
        let mut out = String::new();
        for (i, c) in s.chars().enumerate() {
            if i > 0 && (s.len() - i) % 3 == 0 { out.push(','); }
            out.push(c);
        }
        format!("{out} {unit}")
    } else if v.fract() == 0.0 { format!("{v:.0} {unit}") }
    else { format!("{v:.1} {unit}") }
}
pub fn palette(idx: usize) -> &'static Palette {
    &PALETTES[idx.min(PALETTES.len() - 1)]
}
fn ramp(stops_low_high: &[[u8; 3]], t: f64) -> [u8; 3] {
    if stops_low_high.len() == 1 { return stops_low_high[0]; }
    let t = t.clamp(0.0, 1.0) * (stops_low_high.len() - 1) as f64;
    let i = (t.floor() as usize).min(stops_low_high.len() - 2);
    blend(stops_low_high[i], stops_low_high[(i + 1).min(stops_low_high.len() - 1)], t - i as f64)
}
/// Palette terrain colour, interpolated. Land t over height 20..75,
/// water depth t over height 20..0 (shallow->deep).
pub fn terrain_color_palette(pal: &Palette, height: f64) -> [u8; 3] {
    if height < SEA_LEVEL {
        let t = ((SEA_LEVEL - height) / SEA_LEVEL).clamp(0.0, 1.0);
        ramp(pal.water_shallow_deep, t)
    } else {
        let t = ((height - SEA_LEVEL) / 55.0).clamp(0.0, 1.0);
        // land stops stored high->low; ramp without allocating.
        let n = pal.land_high_low.len();
        if n == 1 { return pal.land_high_low[0]; }
        let pos = t * (n - 1) as f64;
        let i = (pos.floor() as usize).min(n - 2);
        blend(pal.land_high_low[n - 1 - i], pal.land_high_low[n - 2 - i], pos - i as f64)
    }
}
pub fn palette_scheme_land(pal: &Palette) -> String {
    pal.land_high_low.iter()
        .map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
        .collect::<Vec<_>>().join(",")
}
pub fn palette_scheme_water(pal: &Palette) -> String {
    pal.water_shallow_deep.iter()
        .map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
        .collect::<Vec<_>>().join(",")
}

/// Islamabad colour for a cell height (Azgaar scale: sea level 20, max ~100).
pub fn terrain_color(height: f64) -> [u8; 3] {
    if height < SEA_LEVEL {
        let idx = if height < 5.0 {
            0
        } else if height < 15.0 {
            1
        } else {
            2
        };
        WATER[idx]
    } else {
        let t = ((height - SEA_LEVEL) / 55.0).clamp(0.0, 0.999);
        LAND[(t * 6.0) as usize]
    }
}

/// Interpolated Islamabad ramp: same six stops, no facet banding.
pub fn terrain_color_smooth(height: f64) -> [u8; 3] {
    if height < SEA_LEVEL { return terrain_color(height); }
    let t = ((height - SEA_LEVEL) / 55.0).clamp(0.0, 0.999) * 5.0;
    let i = t.floor() as usize;
    blend(LAND[i], LAND[(i + 1).min(5)], t - i as f64)
}

/// Per-cell display colour: neighbour-smoothed height, NW hillshade,
/// then the active thematic wash (kingdom/culture/biome/province).
pub fn cell_color(map: &MapData, idx: usize, layers: Layers) -> [u8; 3] {
    let cell = &map.cells[idx];
    // Smooth height over land neighbours to kill Voronoi speckle.
    let (mut sum, mut n) = (cell.height * 2.0, 2.0);
    for &nb in &cell.neighbors {
        let o = &map.cells[nb];
        if o.is_land() { sum += o.height; n += 1.0; }
    }
    let h = sum / n;
    let mut color = if layers.terrain { terrain_color_palette(palette(layers.palette), h) } else { palette(layers.palette).water_shallow_deep[0] };
    if layers.hillshade && layers.terrain {
        // Gradient vs NW light; gentle so palette stays recognisable.
        let (mut gx, mut gy, mut gn) = (0.0, 0.0, 0.0);
        for &nb in &cell.neighbors {
            let o = &map.cells[nb];
            if !o.is_land() { continue; } // coast is not a cliff
            let (dx, dy) = (o.x - cell.x, o.y - cell.y);
            let d2 = dx * dx + dy * dy;
            if d2 > 0.0 { gx += (o.height - cell.height) * dx / d2; gy += (o.height - cell.height) * dy / d2; gn += 1.0; }
        }
        if gn > 0.0 {
            // Light from NW: slopes facing NW (height rising to SE) brighten.
            let shade = ((gx / gn) * 0.55 + (gy / gn) * 0.55).clamp(-0.16, 0.16);
            color = if shade >= 0.0 { blend(color, [255, 252, 240], shade) }
                    else { blend(color, [38, 30, 24], -shade) };
        }
    }
    if layers.biomes {
        if let Some(b) = map.biomes.iter().find(|b| b.id == cell.biome) { color = blend(color, b.color, 0.72); }
    } else if layers.cultures && cell.culture != 0 {
        if let Some(c) = map.cultures.iter().find(|c| c.id == cell.culture) { color = blend(color, c.color, 0.62); }
    } else if layers.provinces && cell.province != 0 {
        if let Some(pr) = map.provinces.iter().find(|p| p.id == cell.province) { color = blend(color, pr.color, 0.55); }
    } else if layers.kingdoms && cell.state != 0 {
        if let Some(st) = map.states.iter().find(|st| st.id == cell.state) {
            color = blend(color, st.color, layers.kingdom_alpha);
        }
    }
    color
}

pub fn blend(base: [u8; 3], over: [u8; 3], alpha: f64) -> [u8; 3] {
    let mut out = [0u8; 3];
    for i in 0..3 {
        out[i] = (base[i] as f64 * (1.0 - alpha) + over[i] as f64 * alpha).round() as u8;
    }
    out
}

/// One label group's style: size multiplier vs the editor's base
/// size, ink colour, and halo (Azgaar text-shadow) on/off + colour.
/// Saved into the .map style record (labels.groups.*.attrs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelGroupStyle {
    pub scale: f64,
    pub color: [u8; 3],
    pub halo: bool,
    pub halo_color: [u8; 3],
}
impl LabelGroupStyle {
    pub const fn new(color: [u8; 3]) -> Self {
        Self { scale: 1.0, color, halo: true, halo_color: [246, 241, 226] }
    }
    pub fn valid(&self) -> bool {
        self.scale.is_finite() && (0.4..=2.5).contains(&self.scale)
    }
    pub fn clamped(mut self) -> Self {
        if !self.scale.is_finite() { self.scale = 1.0; }
        self.scale = self.scale.clamp(0.4, 2.5);
        self
    }
}

/// Per-group label styles (kingdom/capital/town/river/route).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelStyle {
    pub kingdom: LabelGroupStyle,
    pub capital: LabelGroupStyle,
    pub town: LabelGroupStyle,
    pub river: LabelGroupStyle,
    pub route: LabelGroupStyle,
}
impl Default for LabelStyle {
    fn default() -> Self {
        Self {
            kingdom: LabelGroupStyle::new([38, 32, 26]),
            capital: LabelGroupStyle::new([43, 38, 30]),
            town: LabelGroupStyle::new([43, 38, 30]),
            river: LabelGroupStyle::new([38, 74, 130]),
            route: LabelGroupStyle::new([96, 66, 38]),
        }
    }
}
impl LabelStyle {
    pub fn clamped(self) -> Self {
        Self { kingdom: self.kingdom.clamped(), capital: self.capital.clamped(),
               town: self.town.clamped(), river: self.river.clamped(),
               route: self.route.clamped() }
    }
    pub fn groups_mut(&mut self) -> [(&'static str, &mut LabelGroupStyle); 5] {
        [("Kingdoms", &mut self.kingdom), ("Capitals", &mut self.capital),
         ("Towns", &mut self.town), ("Rivers", &mut self.river),
         ("Routes", &mut self.route)]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Layers {
    pub terrain: bool,
    pub kingdoms: bool,
    pub rivers: bool,
    pub routes: bool,
    pub towns: bool,
    pub labels: bool,
    pub borders: bool,
    pub cultures: bool,
    pub biomes: bool,
    pub provinces: bool,
    pub hillshade: bool,
    pub contours: bool,
    pub grid: bool,
    pub legend: bool,
    pub relief: bool,
    /// Relief scatter multipliers (1.0 = pass-15 default).
    pub palette: usize,
    pub relief_density: f64,
    pub relief_size: f64,
    pub kingdom_alpha: f64,
    pub label_style: LabelStyle,
    /// Hand-drawn icon style (pass 25): wobbled ink relief +
    /// castle/town/port burg icons instead of dots.
    pub hand_icons: bool,
    /// User-placed decorative icons (pass 26, FG-only sidecar).
    pub decor: bool,
    /// Label density tier (pass 33): 0 minimal (kingdoms +
    /// capitals), 1 standard (+ larger towns, longest rivers/
    /// routes), 2 full (everything that fits). Atlas + GUI.
    pub label_density: u8,
}

impl Default for Layers {
    fn default() -> Self {
        Layers { terrain: true, kingdoms: true, rivers: true, routes: true, towns: true, labels: true, borders: true, cultures: false, biomes: false, provinces: false, hillshade: true, contours: false, grid: false, legend: false, relief: true, palette: 0, relief_density: 1.0, relief_size: 1.0, kingdom_alpha: 0.32, label_style: LabelStyle::default(), hand_icons: true, decor: true, label_density: 1 }
    }
}

fn disc_blend(img: &mut RgbImage, cx: f64, cy: f64, r: f64, color: [u8; 3], alpha: f64) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let y0 = ((cy - r).floor() as i32).max(0);
    let y1 = ((cy + r).ceil() as i32).min(h - 1);
    let x0 = ((cx - r).floor() as i32).max(0);
    let x1 = ((cx + r).ceil() as i32).min(w - 1);
    let buf = img.as_mut();
    for y in y0..=y1 {
        for x in x0..=x1 {
            let d = ((x as f64 - cx).powi(2) + (y as f64 - cy).powi(2)).sqrt() / r;
            if d <= 1.0 {
                let a = alpha * (1.0 - d * d);
                let i = (y as usize * w as usize + x as usize) * 3;
                for k in 0..3 {
                    buf[i + k] = (buf[i + k] as f64 * (1.0 - a) + color[k] as f64 * a).round() as u8;
                }
            }
        }
    }
}

pub fn disc(img: &mut RgbImage, cx: f64, cy: f64, r: f64, color: [u8; 3]) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let r2 = r * r;
    let y0 = ((cy - r).floor() as i32).max(0);
    let y1 = ((cy + r).ceil() as i32).min(h - 1);
    let buf = img.as_mut();
    for y in y0..=y1 {
        let dy = y as f64 - cy;
        let dx_max = (r2 - dy * dy).max(0.0).sqrt();
        let x0 = ((cx - dx_max).ceil() as i32).max(0);
        let x1 = ((cx + dx_max).floor() as i32).min(w - 1);
        if x0 > x1 { continue; }
        let row = y as usize * w as usize * 3;
        for x in x0..=x1 {
            let i = row + x as usize * 3;
            buf[i] = color[0]; buf[i + 1] = color[1]; buf[i + 2] = color[2];
        }
    }
}

fn fill_polygon(img: &mut RgbImage, poly: &[(f64, f64)], color: [u8; 3]) {
    if poly.len() < 3 {
        return;
    }
    let (w, h) = (img.width() as i32, img.height() as i32);
    let min_y = (poly.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor() as i32).max(0);
    let max_y = (poly.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as i32).min(h - 1);
    let mut xs: Vec<f64> = Vec::with_capacity(8);
    let buf = img.as_mut();
    for y in min_y..=max_y {
        xs.clear();
        for pair in poly.windows(2).chain(std::iter::once([poly[poly.len() - 1], poly[0]].as_slice())) {
            let (x1, y1) = pair[0];
            let (x2, y2) = pair[1];
            if (y1 <= y as f64 && y2 > y as f64) || (y2 <= y as f64 && y1 > y as f64) {
                xs.push(x1 + (y as f64 - y1) / (y2 - y1) * (x2 - x1));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for pair in xs.chunks_exact(2) {
            let x0 = (pair[0].ceil() as i32).max(0);
            let x1 = (pair[1].floor() as i32).min(w - 1);
            if x0 > x1 { continue; }
            let row = y as usize * w as usize * 3;
            for x in x0..=x1 {
                let i = row + x as usize * 3;
                buf[i] = color[0]; buf[i + 1] = color[1]; buf[i + 2] = color[2];
            }
        }
    }
}

fn line(img: &mut RgbImage, a: (f64, f64), b: (f64, f64), color: [u8; 3]) {
    let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) as usize).max(1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        disc(img, a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, 0.8, color);
    }
}

pub fn line_w(img: &mut RgbImage, a: (f64,f64), b: (f64,f64), color: [u8;3], r: f64) {
    // Stamp discs every ~0.8r instead of every pixel: same stroke,
    // far fewer disc fills on thick borders/rivers (pass 21).
    let len = ((b.0-a.0).powi(2)+(b.1-a.1).powi(2)).sqrt();
    let steps = ((len / (r * 0.8).max(0.6)).ceil() as usize).max(1);
    for i in 0..=steps { let t=i as f64/steps as f64; disc(img, a.0+(b.0-a.0)*t, a.1+(b.1-a.1)*t, r, color); }
}
pub fn dashed_line(img: &mut RgbImage, a: (f64,f64), b: (f64,f64), color: [u8;3], dash: f64) {
    let len=((b.0-a.0).powi(2)+(b.1-a.1).powi(2)).sqrt();
    let steps=((len/0.75).ceil() as usize).max(1);
    for i in 0..=steps { let t=i as f64/steps as f64; if (t*len/dash)%2.0<1.0 { disc(img,a.0+(b.0-a.0)*t,a.1+(b.1-a.1)*t,0.9,color); } }
}
/// Shared Voronoi edge between two cells (common polygon vertices).
pub fn shared_edge(a: &crate::map::Cell, b: &crate::map::Cell) -> Option<((f64,f64),(f64,f64))> {
    let mut first: Option<(f64, f64)> = None;
    for &p in &a.polygon {
        if b.polygon.iter().any(|&q| (p.0-q.0).abs()<0.6 && (p.1-q.1).abs()<0.6) {
            match first {
                None => first = Some(p),
                Some(f) if (p.0-f.0).abs()>=0.6 || (p.1-f.1).abs()>=0.6 => {
                    return Some((f, p));
                }
                _ => {}
            }
        }
    }
    None
}


/// Relief icon kinds, named exactly as Azgaar's relief types
/// (model/physical/relief-generator.ts TYPES).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReliefKind {
    Mount, MountSnow, Vulcan, Hill, Dune, Deciduous, Conifer,
    ConiferSnow, Acacia, Palm, Grass, Swamp, Cactus, DeadTree,
}
impl ReliefKind {
    pub fn azgaar_type(&self) -> &'static str {
        match self {
            Self::Mount => "mount", Self::MountSnow => "mountSnow",
            Self::Vulcan => "vulcan", Self::Hill => "hill",
            Self::Dune => "dune", Self::Deciduous => "deciduous",
            Self::Conifer => "conifer", Self::ConiferSnow => "coniferSnow",
            Self::Acacia => "acacia", Self::Palm => "palm",
            Self::Grass => "grass", Self::Swamp => "swamp",
            Self::Cactus => "cactus", Self::DeadTree => "deadTree",
        }
    }
    pub fn from_azgaar_type(t: &str) -> Option<Self> {
        Some(match t {
            "mount" => Self::Mount, "mountSnow" => Self::MountSnow,
            "vulcan" => Self::Vulcan, "hill" => Self::Hill,
            "dune" => Self::Dune, "deciduous" => Self::Deciduous,
            "conifer" => Self::Conifer, "coniferSnow" => Self::ConiferSnow,
            "acacia" => Self::Acacia, "palm" => Self::Palm,
            "grass" => Self::Grass, "swamp" => Self::Swamp,
            "cactus" => Self::Cactus, "deadTree" => Self::DeadTree,
            _ => return None,
        })
    }
    /// Ink colour for the line-art icon (atlas + GUI + SVG share it).
    pub fn ink(&self) -> [u8; 3] {
        match self {
            Self::Mount | Self::MountSnow | Self::Vulcan | Self::Hill => [92, 70, 52],
            Self::Dune | Self::Cactus | Self::DeadTree => [150, 116, 64],
            Self::Grass | Self::Swamp => [74, 110, 58],
            _ => [52, 92, 52],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReliefIcon {
    pub x: f64,
    pub y: f64,
    /// Icon box size in map units (Azgaar `s`).
    pub size: f64,
    pub kind: ReliefKind,
    pub variant: u32,
}

/// Deterministic per-cell hash (splitmix64) so relief is stable
/// across frames/exports and identical in GUI, PNG and SVG.
fn cell_hash(idx: usize, salt: u64) -> u64 {
    let mut z = (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
fn hash01(idx: usize, salt: u64) -> f64 {
    (cell_hash(idx, salt) >> 11) as f64 / (1u64 << 53) as f64
}

/// Derived relief icons: Azgaar's height rules (mount >= 71,
/// snowy when temp <= -1, hill 50..70) override the biome's own
/// icon pool (weights + density from the .map biome record).
/// Sparser than Azgaar's Poisson scatter (one icon per selected
/// cell, jittered) so labels stay readable; no icons on water,
/// rivers or burg cells. Sorted by bottom edge like Azgaar.
pub fn relief_icons(map: &MapData) -> Vec<ReliefIcon> {
    relief_icons_with(map, map.relief_density, map.relief_size)
}

/// Relief with explicit density/size multipliers. Density < 1
/// thins the scatter; > 1 adds jittered extra icons per selected
/// cell (Azgaar's Poisson scatter puts several per cell — ARE
/// stores 8,610 icons over 2,762 land cells).
pub fn relief_icons_with(map: &MapData, density: f64, size_mul: f64) -> Vec<ReliefIcon> {
    let density = if density.is_finite() { density.clamp(0.0, 6.0) } else { 1.0 };
    let size_mul = if size_mul.is_finite() { size_mul.clamp(0.3, 2.5) } else { 1.0 };
    let mut out = Vec::new();
    for (idx, cell) in map.cells.iter().enumerate() {
        if !cell.is_land() || cell.river_owner != 0 || cell.burg != 0 {
            continue;
        }
        let roll = hash01(idx, 0xA11CE);
        let (kind, size, keep) = if cell.height >= 71.0 {
            let snow = map.cell_temp(idx) <= -1.0;
            (if snow { ReliefKind::MountSnow } else { ReliefKind::Mount },
             (20.8 + 0.8 * (cell.height - 71.0)).clamp(20.8, 44.0) * 0.62, 0.85)
        } else if cell.height >= 50.0 {
            (ReliefKind::Hill,
             (8.0 + 0.8 * (cell.height - 50.0)).clamp(8.0, 12.0) * 0.95, 0.45)
        } else {
            let Some(biome) = map.biomes.iter().find(|b| b.id == cell.biome) else { continue };
            if biome.icons.is_empty() || biome.icons_density <= 0.0 { continue; }
            // Density -> keep probability: forest 120 -> ~0.29,
            // wetland 250 -> 0.38 cap, desert 27 -> ~0.06.
            // Sparser than Azgaar's scatter so labels stay readable.
            let density = if biome.icons_density.is_finite() { biome.icons_density } else { 0.0 };
            // Areal density: cells/area scales as 1/spacing^2
            // (ARE spacing 11.76 is the reference).
            let area_factor = (map.spacing / 11.76).powi(2).clamp(0.15, 3.0);
            let keep = ((density / 420.0) * area_factor).clamp(0.0, 0.65);
            let total: f64 = biome.icons.iter().map(|(_, w)| w.max(0.0)).sum();
            if total <= 0.0 { continue; }
            let mut pick = hash01(idx, 0xB10E) * total;
            let mut chosen = biome.icons[0].0.as_str();
            for (name, w) in &biome.icons {
                pick -= w.max(0.0);
                if pick <= 0.0 { chosen = name.as_str(); break; }
            }
            let Some(mut kind) = ReliefKind::from_azgaar_type(chosen) else { continue };
            if kind == ReliefKind::Conifer && map.cell_temp(idx) < 0.0 {
                kind = ReliefKind::ConiferSnow;
            }
            let size = match kind {
                ReliefKind::Grass | ReliefKind::Swamp => 7.5,
                ReliefKind::Dune => 11.0,
                _ => 10.5,
            } * (0.85 + hash01(idx, 0x512E) * 0.4);
            (kind, size, keep)
        };
        // Expected icons in this cell; fractional part is a roll.
        let expected = keep * density;
        let mut copies = expected.floor() as usize;
        if roll < expected.fract() { copies += 1; }
        let base_size = (size * (map.spacing / 11.76).clamp(0.45, 2.2)
            * size_mul).min(map.spacing * 2.3);
        for copy in 0..copies {
            let salt = (copy as u64).wrapping_mul(0xC0FFEE);
            // First copy keeps the pass-15 jitter; extras scatter
            // wider inside the cell like Azgaar's Poisson points.
            let spread = if copy == 0 { 0.36 } else { 0.8 };
            let jx = (hash01(idx, 0x1177 ^ salt) - 0.5) * map.spacing * spread;
            let jy = (hash01(idx, 0x2277 ^ salt) - 0.5) * map.spacing * spread;
            let size = base_size * if copy == 0 { 1.0 }
                else { 0.8 + hash01(idx, 0x512E ^ salt) * 0.45 };
            out.push(ReliefIcon {
                x: cell.x + jx, y: cell.y + jy, size, kind,
                variant: 1 + (cell_hash(idx, 0x9A11 ^ salt) % 3) as u32,
            });
        }
    }
    out.sort_by(|a, b| (a.y + a.size / 2.0).partial_cmp(&(b.y + b.size / 2.0)).unwrap());
    out
}

/// Line-art relief glyph as segments + filled discs in icon-box
/// coordinates (-0.5..0.5). Shared by raster, GUI and SVG so the
/// three renderers cannot drift apart.
pub fn relief_glyph(kind: ReliefKind, variant: u32)
    -> (Vec<((f64, f64), (f64, f64))>, Vec<((f64, f64), f64)>)
{
    let flip = if variant % 2 == 0 { -1.0 } else { 1.0 };
    let seg = |a: (f64, f64), b: (f64, f64)| ((a.0 * flip, a.1), (b.0 * flip, b.1));
    match kind {
        ReliefKind::Mount | ReliefKind::MountSnow | ReliefKind::Vulcan => {
            let mut v = vec![
                seg((-0.48, 0.42), (-0.08, -0.42)), seg((-0.08, -0.42), (0.14, 0.02)),
                seg((0.14, 0.02), (0.34, -0.30)), seg((0.34, -0.30), (0.50, 0.42)),
                seg((-0.48, 0.42), (0.50, 0.42)),
                seg((-0.08, -0.42), (0.02, 0.10)), seg((0.02, 0.10), (0.14, 0.02)),
            ];
            if kind == ReliefKind::MountSnow {
                v.push(seg((-0.20, -0.18), (-0.08, -0.42)));
                v.push(seg((-0.08, -0.42), (0.03, -0.16)));
                v.push(seg((-0.20, -0.18), (-0.12, -0.10)));
                v.push(seg((-0.12, -0.10), (-0.04, -0.20)));
                v.push(seg((-0.04, -0.20), (0.03, -0.16)));
            }
            if kind == ReliefKind::Vulcan {
                v.push(seg((-0.08, -0.42), (-0.16, -0.52)));
                v.push(seg((0.02, -0.44), (0.06, -0.54)));
            }
            (v, vec![])
        }
        ReliefKind::Hill => (vec![
            seg((-0.48, 0.34), (-0.28, 0.02)), seg((-0.28, 0.02), (-0.05, -0.16)),
            seg((-0.05, -0.16), (0.22, 0.02)), seg((0.22, 0.02), (0.48, 0.34)),
            seg((-0.20, 0.34), (-0.02, 0.10)), seg((-0.02, 0.10), (0.20, 0.34)),
        ], vec![]),
        ReliefKind::Conifer | ReliefKind::ConiferSnow => (vec![
            seg((0.0, -0.48), (-0.30, 0.02)), seg((-0.30, 0.02), (0.30, 0.02)),
            seg((0.30, 0.02), (0.0, -0.48)),
            seg((-0.38, 0.30), (0.38, 0.30)),
            seg((-0.30, 0.02), (-0.38, 0.30)), seg((0.30, 0.02), (0.38, 0.30)),
            seg((0.0, 0.30), (0.0, 0.48)),
        ], if kind == ReliefKind::ConiferSnow { vec![((0.0, -0.44), 0.07)] } else { vec![] }),
        ReliefKind::Deciduous => (vec![
            seg((0.0, 0.10), (0.0, 0.48)),
            seg((0.0, 0.22), (-0.18, 0.02)), seg((0.0, 0.18), (0.18, -0.02)),
        ], vec![((0.0, -0.16), 0.30), ((-0.22, 0.02), 0.19), ((0.22, 0.02), 0.19)]),
        ReliefKind::Acacia => (vec![
            seg((0.0, 0.48), (-0.06, 0.02)), seg((-0.06, 0.02), (-0.34, -0.18)),
            seg((-0.06, 0.02), (0.30, -0.20)), seg((-0.44, -0.24), (0.44, -0.24)),
            seg((-0.44, -0.24), (-0.30, -0.34)), seg((0.44, -0.24), (0.28, -0.34)),
            seg((-0.30, -0.34), (0.28, -0.34)),
        ], vec![]),
        ReliefKind::Palm => (vec![
            seg((-0.08, 0.48), (0.02, -0.10)),
            seg((0.02, -0.10), (-0.42, -0.34)), seg((0.02, -0.10), (-0.20, -0.44)),
            seg((0.02, -0.10), (0.16, -0.46)), seg((0.02, -0.10), (0.44, -0.30)),
            seg((0.02, -0.10), (0.40, -0.02)),
        ], vec![((0.02, -0.08), 0.06)]),
        ReliefKind::Grass => (vec![
            seg((-0.24, 0.42), (-0.34, -0.18)), seg((-0.08, 0.42), (-0.10, -0.34)),
            seg((0.08, 0.42), (0.16, -0.28)), seg((0.24, 0.42), (0.38, -0.12)),
            seg((0.0, 0.42), (0.02, -0.42)),
        ], vec![]),
        ReliefKind::Swamp => (vec![
            seg((-0.30, 0.42), (-0.30, -0.28)), seg((0.0, 0.42), (0.0, -0.42)),
            seg((0.30, 0.42), (0.30, -0.22)),
            seg((-0.44, 0.42), (0.44, 0.42)),
        ], vec![((-0.30, -0.34), 0.07), ((0.0, -0.46), 0.07), ((0.30, -0.28), 0.07)]),
        ReliefKind::Dune => (vec![
            seg((-0.48, 0.34), (-0.16, -0.08)), seg((-0.16, -0.08), (0.20, -0.16)),
            seg((0.20, -0.16), (0.48, 0.34)),
            seg((-0.30, 0.34), (0.02, 0.02)), seg((0.02, 0.02), (0.34, 0.34)),
        ], vec![]),
        ReliefKind::Cactus => (vec![
            seg((0.0, 0.46), (0.0, -0.40)),
            seg((0.0, 0.02), (-0.28, 0.02)), seg((-0.28, 0.02), (-0.28, -0.24)),
            seg((0.0, -0.14), (0.28, -0.14)), seg((0.28, -0.14), (0.28, -0.36)),
        ], vec![]),
        ReliefKind::DeadTree => (vec![
            seg((0.0, 0.48), (0.02, -0.20)),
            seg((0.02, -0.05), (-0.34, -0.34)), seg((0.02, -0.18), (0.32, -0.42)),
            seg((-0.16, -0.20), (-0.22, -0.44)), seg((0.18, -0.30), (0.36, -0.24)),
        ], vec![]),
    }
}

fn draw_relief(img: &mut RgbImage, map: &MapData, layers: Layers, scale: f64, margin: f64, top: f64) {
    // Glyph segment lists cached per (kind, variant): was two Vec
    // allocations per icon per render (pass 21).
    let mut glyphs: std::collections::HashMap<(u8, u32),
        (Vec<((f64, f64), (f64, f64))>, Vec<((f64, f64), f64)>)> =
        std::collections::HashMap::new();
    for icon in relief_icons_with(map, layers.relief_density, layers.relief_size) {
        let (cx, cy) = (margin + icon.x * scale, top + icon.y * scale);
        let s = icon.size * scale;
        if cx < -s || cy < -s || cx > img.width() as f64 + s || cy > img.height() as f64 + s {
            continue;
        }
        let ink = icon.kind.ink();
        let (segs, discs) = glyphs.entry((icon.kind as u8, icon.variant))
            .or_insert_with(|| relief_glyph(icon.kind, icon.variant));
        for (i, (a, b)) in segs.iter().enumerate() {
            let seed = ((icon.x * 131.0 + icon.y * 17.0) as u64)
                ^ (i as u64).wrapping_mul(0x9E37);
            let pieces = if layers.hand_icons {
                crate::icons::wobble(*a, *b, seed)
            } else { vec![(*a, *b)] };
            for (p, q) in pieces {
                line_w(img, (cx + p.0 * s, cy + p.1 * s), (cx + q.0 * s, cy + q.1 * s),
                       ink, if layers.hand_icons { 0.9 } else { 0.72 } * scale.max(0.55));
            }
        }
        for (c, rad) in discs.iter() {
            disc(img, cx + c.0 * s, cy + c.1 * s, rad * s, ink);
        }
    }
}

/// Render the map to a PNG at `scale` pixels per map unit.
pub fn render_png(map: &MapData, layers: Layers, scale: f64, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let img = render_image(map, layers, scale, true);
    img.save(out)?;
    Ok(())
}

pub fn render_image(map: &MapData, layers: Layers, scale: f64, atlas: bool) -> RgbImage {
    render_image_progress(map, layers, scale, atlas, &|_| true)
        .expect("progress callback never cancels")
}

/// Atlas render with phase progress + cooperative cancel
/// (pass 22 export worker). `progress(fraction)` returns false
/// to cancel; fractions are phase-based (terrain, borders,
/// relief, routes/rivers, towns, labels), not time estimates.
/// Returns None when cancelled — no partial image escapes.
pub fn render_image_progress(map: &MapData, layers: Layers, scale: f64, atlas: bool,
                             progress: &dyn Fn(f32) -> bool) -> Option<RgbImage> {
    macro_rules! check {
        ($f:expr) => { if !progress($f) { return None; } };
    }
    check!(0.02);
    let margin = if atlas { 46.0 * scale.max(0.6) } else { 0.0 };
    let top = if atlas { 74.0 * scale.max(0.6) } else { 0.0 };
    let w = (map.width * scale + margin * 2.0).ceil() as u32;
    let legend_extra = if atlas && layers.legend {
        // Rows the wrapped legend will need (approx entry widths),
        // so biome legends don't clip or overprint the scale bar.
        let names: Vec<String> = if layers.biomes {
            map.biomes.iter().filter(|b| b.id != 0).map(|b| b.name.clone()).collect()
        } else if layers.cultures {
            map.active_cultures().map(|c| c.name.clone()).collect()
        } else {
            map.active_states().map(|s| s.full_name.clone()).collect()
        };
        let avail = map.width * scale;
        let (mut lx, mut rows) = (0.0f64, 1.0f64);
        for n in &names {
            let ew = (35.0 + 10.5 * n.chars().count() as f64) * scale.max(0.6);
            if lx + ew > avail && lx > 0.0 { lx = 0.0; rows += 1.0; }
            lx += ew;
        }
        (rows * 26.0 + 46.0) * scale.max(0.6)
    } else { 0.0 };
    let h = (map.height * scale + margin + top + legend_extra).ceil() as u32;
    let mut img = RgbImage::from_pixel(w, h, Rgb([0xF3, 0xED, 0xDC]));
    let pt = |x: f64, y: f64| (margin + x * scale, top + y * scale);
    // Sea panel
    let (sx, sy) = pt(0.0, 0.0);
    {
        let deep = palette(layers.palette).water_shallow_deep.last().copied().unwrap_or(WATER[0]);
        let (x0, y0) = (sx as u32, sy as u32);
        let x1 = ((sx + map.width * scale) as u32).min(w);
        let y1 = ((sy + map.height * scale) as u32).min(h);
        let buf = img.as_mut();
        for y in y0..y1 {
            let row = y as usize * w as usize * 3;
            for x in x0..x1 {
                let i = row + x as usize * 3;
                buf[i] = deep[0]; buf[i + 1] = deep[1]; buf[i + 2] = deep[2];
            }
        }
    }
    check!(0.08);
    // Shallow-water halo: soft discs around coastal land, under land fill.
    if layers.terrain {
        for cell in &map.cells {
            if cell.is_land() && cell.neighbors.iter().any(|&n| !map.cells[n].is_land()) {
                let (x,y) = pt(cell.x, cell.y);
                disc_blend(&mut img, x, y, map.spacing*1.45*scale, palette(layers.palette).water_shallow_deep.get(1).copied().unwrap_or(palette(layers.palette).water_shallow_deep[0]), 0.28);
            }
        }
        for cell in &map.cells {
            if cell.is_land() && cell.neighbors.iter().any(|&n| !map.cells[n].is_land()) {
                let (x,y) = pt(cell.x, cell.y);
                disc_blend(&mut img, x, y, map.spacing*1.1*scale, palette(layers.palette).water_shallow_deep[0], 0.35);
            }
        }
    }
    // Sea depth bands from cell height (Islamabad water stops); enclosed
    // water (mostly land neighbours) reads as a pale lake.
    if layers.terrain {
        for cell in &map.cells {
            if cell.polygon.len() < 3 || cell.is_land() { continue; }
            let lake = map.feature_types.get(cell.feature as usize)
                .map(|t| t == "lake").unwrap_or(false);
            let coastal = cell.neighbors.iter().any(|&n| map.cells[n].is_land());
            let color = if lake || coastal { terrain_color_palette(palette(layers.palette), cell.height) } else { palette(layers.palette).water_shallow_deep.last().copied().unwrap_or(WATER[0]) };
            let poly: Vec<(f64,f64)> = cell.polygon.iter().map(|&(x,y)| pt(x,y)).collect();
            fill_polygon(&mut img, &poly, color);
        }
    }
    check!(0.22);
    // Land cells (smoothed terrain + hillshade + thematic wash)
    for (idx, cell) in map.cells.iter().enumerate() {
        if cell.polygon.len() < 3 || !cell.is_land() { continue; }
        let poly: Vec<(f64,f64)> = cell.polygon.iter().map(|&(x,y)| pt(x,y)).collect();
        fill_polygon(&mut img, &poly, cell_color(map, idx, layers));
    }
    check!(0.42);
    // Contours: shared edges crossing a 10-unit height band.
    if layers.contours {
        for (i, cell) in map.cells.iter().enumerate() {
            if !cell.is_land() { continue; }
            for &n in &cell.neighbors {
                if n <= i { continue; }
                let other = &map.cells[n];
                if !other.is_land() { continue; }
                if (cell.height / 10.0).floor() != (other.height / 10.0).floor() {
                    if let Some((a,b)) = shared_edge(cell, other) {
                        line_w(&mut img, pt(a.0,a.1), pt(b.0,b.1), [120,92,64], 0.55*scale.max(0.6));
                    }
                }
            }
        }
    }
    check!(0.48);
    // Coast + kingdom borders as shared Voronoi edges
    if layers.borders || layers.terrain {
        for (i, cell) in map.cells.iter().enumerate() {
            for &n in &cell.neighbors {
                if n <= i { continue; }
                let other = &map.cells[n];
                let coast = cell.is_land() != other.is_land();
                let border = layers.borders && cell.is_land() && other.is_land()
                    && cell.state != 0 && other.state != 0 && cell.state != other.state;
                let prov = layers.provinces && cell.is_land() && other.is_land()
                    && cell.province != 0 && other.province != 0 && cell.province != other.province;
                if !coast && !border && !prov { continue; }
                if let Some((a,b)) = shared_edge(cell, other) {
                    let (a,b) = (pt(a.0,a.1), pt(b.0,b.1));
                    if coast {
                        line_w(&mut img, a, b, [70,90,105], 1.1*scale.max(0.7));
                    } else if border {
                        line_w(&mut img, a, b, [245,240,225], 2.0*scale.max(0.7));
                        line_w(&mut img, a, b, [52,44,36], 1.05*scale.max(0.7));
                    } else if prov {
                        line_w(&mut img, a, b, [90,80,70], 0.7);
                    }
                }
            }
        }
    }
    check!(0.6);
    if layers.relief {
        draw_relief(&mut img, map, layers, scale, margin, top);
    }
    check!(0.68);
    if layers.routes {
        for route in map.active_routes() {
            let sea = route.group == "searoutes";
            let color = if sea { [80,110,170] } else { [122,84,48] };
            for pair in route.points.windows(2) {
                dashed_line(&mut img, pt(pair[0].0,pair[0].1), pt(pair[1].0,pair[1].1), color, if sea {7.0} else {5.0});
            }
        }
    }
    check!(0.74);
    if layers.rivers {
        for river in map.active_rivers() {
            let raw: Vec<(f64,f64)> = river.cells.iter().filter_map(|&c| map.cells.get(c)).map(|c| pt(c.x,c.y)).collect();
            let pts = chaikin(&raw, 2);
            let base = river_width(river.discharge, river.width, river.length);
            let n = pts.len().max(2) as f64;
            for (i, pair) in pts.windows(2).enumerate() {
                // Taper: hairline at source, full width at mouth.
                let t = i as f64 / (n - 1.0);
                line_w(&mut img, pair[0], pair[1], [52,102,186], base * (0.35 + 0.65 * t) * scale.max(0.7));
            }
        }
    }
    check!(0.82);
    if layers.towns {
        for burg in map.active_burgs() {
            let (x,y) = pt(burg.x, burg.y);
            if layers.hand_icons && scale >= 0.45 {
                let kind = crate::icons::burg_icon(map, burg);
                let size = if burg.capital { 28.0 } else { 16.0 } * scale.max(0.55);
                // Pale halo disc so ink reads over terrain.
                disc(&mut img, x, y, size * 0.52, [250, 247, 238]);
                crate::icons::draw_icon(&mut img, kind, x, y, size,
                    kind.ink(), true, burg.id as u64 * 2654435761);
            } else if burg.capital {
                disc(&mut img, x, y, 5.2*scale.max(0.7), [250,247,238]);
                disc(&mut img, x, y, 3.4*scale.max(0.7), [25,22,18]);
                disc(&mut img, x, y, 1.4*scale.max(0.7), [250,247,238]);
            } else {
                disc(&mut img, x, y, 2.4*scale.max(0.7), [250,247,238]);
                disc(&mut img, x, y, 1.5*scale.max(0.7), [45,40,34]);
            }
        }
    }
    if layers.decor {
        for icon in &map.decor {
            let (x, y) = pt(icon.x, icon.y);
            let size = icon.size * scale;
            disc(&mut img, x, y, size * 0.52, [250, 247, 238]);
            crate::icons::draw_icon(&mut img, icon.kind, x, y, size,
                icon.kind.ink(), true,
                (icon.id as u64).wrapping_mul(2654435761));
        }
    }
    if layers.grid {
        // 100-unit graticule in map coordinates.
        let step = 100.0;
        let mut gx = step;
        while gx < map.width {
            line_w(&mut img, pt(gx, 0.0), pt(gx, map.height), [120, 130, 140], 0.5);
            gx += step;
        }
        let mut gy = step;
        while gy < map.height {
            line_w(&mut img, pt(0.0, gy), pt(map.width, gy), [120, 130, 140], 0.5);
            gy += step;
        }
    }
    check!(0.88);
    if atlas {
        crate::labels::draw_atlas(&mut img, map, layers, scale, margin, top);
    }
    check!(0.97);
    Some(img)
}

/// Chaikin corner-cutting: turns angular cell-centre polylines into
/// smooth river courses. Endpoints preserved.
pub fn chaikin(pts: &[(f64, f64)], iterations: usize) -> Vec<(f64, f64)> {
    let mut cur: Vec<(f64, f64)> = pts.to_vec();
    for _ in 0..iterations {
        if cur.len() < 3 { break; }
        let mut next = vec![cur[0]];
        for w in cur.windows(2) {
            next.push((w[0].0 * 0.75 + w[1].0 * 0.25, w[0].1 * 0.75 + w[1].1 * 0.25));
            next.push((w[0].0 * 0.25 + w[1].0 * 0.75, w[0].1 * 0.25 + w[1].1 * 0.75));
        }
        next.push(*cur.last().unwrap());
        cur = next;
    }
    cur
}

/// Sea/lake colour: Islamabad water stops softened toward deep water so
/// depth bands read as shading, not pale blobs.
pub fn sea_color(height: f64, lake: bool) -> [u8; 3] {
    if lake { blend(WATER[1], WATER[2], 0.45) }
    else { blend(WATER[0], terrain_color(height), 0.42) }
}

/// Editor-canvas sea colour: same depth logic, tempered saturation and
/// luminance against the dark chrome. Atlas export keeps sea_color.
pub fn gui_sea_color(height: f64, lake: bool) -> [u8; 3] {
    if lake { blend(OCEAN, GUI_HALO[1], 0.55) }
    else { blend(OCEAN, GUI_HALO[0], ((height / SEA_LEVEL).clamp(0.0, 1.0)) * 0.75) }
}

/// WCAG relative luminance, for ocean/chrome contrast checks.
pub fn relative_luminance(c: [u8; 3]) -> f64 {
    let f = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nice_distance_rounds_to_scale_bar_values() {
        assert_eq!(nice_distance(140.0), 100.0);
        assert_eq!(nice_distance(180.0), 200.0);
        assert_eq!(nice_distance(260.0), 250.0);
        assert_eq!(nice_distance(3200.0), 2500.0);
        assert_eq!(nice_distance(0.0), 100.0);
        assert_eq!(format_distance(12742.0, "km"), "12,742 km");
        assert_eq!(format_distance(2.5, "km"), "2.5 km");
    }
    #[test]
    fn gui_ocean_is_tempered_but_labels_stay_legible() {
        let ocean = relative_luminance(OCEAN);
        let atlas = relative_luminance(WATER[0]);
        let chrome = relative_luminance([0x0B, 0x0C, 0x0E]);
        let ink = relative_luminance([43, 38, 30]);
        assert!(ocean < atlas * 0.55, "ocean {ocean} vs atlas {atlas}");
        // Still clearly water against chrome, and dark ink (compass /
        // scale) keeps >3:1 contrast on it.
        assert!((ocean + 0.05) / (chrome + 0.05) > 3.0);
        assert!((ocean + 0.05) / (ink + 0.05) > 3.0);
        for h in [0.0, 5.0, 10.0, 15.0, 19.0] {
            assert!(relative_luminance(gui_sea_color(h, false)) < atlas * 0.7);
        }
        assert!(relative_luminance(GUI_HALO[1]) < atlas * 0.75);
    }
}

/// River stroke radius from Azgaar discharge (parseable in every .map):
/// sqrt scale so a 600 m3/s trunk is ~2.4x a 90 m3/s stream, not 7x.
/// Falls back to length when discharge is missing (old files).
pub fn river_width(discharge: f64, azgaar_width: f64, length: f64) -> f64 {
    let by_discharge = if discharge > 0.0 {
        (0.55 + (discharge / 90.0).sqrt() * 0.62).clamp(0.7, 2.6)
    } else if length > 90.0 { 1.6 } else { 1.05 };
    // Azgaar's own mouth width (ARE: 0.03..0.22) as a floor.
    by_discharge.max((azgaar_width * 9.0).clamp(0.0, 2.6))
}

/// Atlas PNG with a true-scale real-world outline overlaid at
/// `opacity` (pass 27, CLI --compare). Centre = map centre.
pub fn render_compare(map: &MapData, slug: &str, opacity: f64, are_over: bool)
    -> Option<RgbImage>
{
    let region = crate::earth::region(slug)?;
    let scale = 0.75;
    let mut layers = Layers::default();
    layers.label_style = map.label_style;
    layers.palette = map.palette;
    let atlas = render_image(map, layers, scale, true);
    let margin = 46.0 * scale.max(0.6);
    let top = 74.0 * scale.max(0.6);
    let km = map.distance_scale.max(0.01);
    let (cx, cy) = (map.width / 2.0, map.height / 2.0);
    // Expanded canvas so a continent larger than the map is
    // fully visible around it (Europe vs ARE).
    // Overlay bbox in atlas coords (asymmetric around centre).
    let (mut bx0, mut bx1, mut by0, mut by1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (pi, poly) in crate::earth::region_km(region).iter().enumerate() {
        if crate::earth::inset_range(region).contains(&pi) { continue; }
        for &(x, y) in poly {
            let px = margin + (cx + x / km) * scale;
            let py = top + (cy - y / km) * scale;
            bx0 = bx0.min(px); bx1 = bx1.max(px);
            by0 = by0.min(py); by1 = by1.max(py);
        }
    }
    let pad = 40.0;
    let x0 = bx0.min(0.0) - pad;
    let y0 = by0.min(0.0) - pad;
    let w = ((bx1.max(atlas.width() as f64) + pad) - x0).ceil() as u32;
    let h = ((by1.max(atlas.height() as f64) + pad) - y0).ceil() as u32;
    let (ox, oy) = (-x0, -y0);
    let mut img = RgbImage::from_pixel(w, h, Rgb([0xE8, 0xE2, 0xD2]));
    image::imageops::overlay(&mut img, &atlas, ox as i64, oy as i64);
    let pt = |x: f64, y: f64| (ox + margin + x * scale, oy + top + y * scale);
    let inset = crate::earth::inset_range(region);
    for (pi, poly) in crate::earth::region_km(region).iter().enumerate() {
        if inset.contains(&pi) { continue; } // corner inset below
        let pts: Vec<(f64, f64)> = poly.iter()
            .map(|&(x, y)| pt(cx + x / km, cy - y / km)).collect();
        // 50% fill: blend inside the polygon bbox.
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for &(x, y) in &pts {
            x0 = x0.min(x); x1 = x1.max(x); y0 = y0.min(y); y1 = y1.max(y);
        }
        // Scanline fill (pass 28): edge intersections per row
        // instead of point-in-polygon per pixel — denser
        // outlines made the old fill minutes-slow.
        let _ = (x0, x1);
        for y in (y0.max(0.0) as u32)..=(y1.min(img.height() as f64 - 1.0) as u32) {
            let yf = y as f64;
            let mut xs: Vec<f64> = Vec::new();
            let mut j = pts.len() - 1;
            for i in 0..pts.len() {
                let (xi, yi) = pts[i];
                let (xj, yj) = pts[j];
                if (yi > yf) != (yj > yf) {
                    xs.push((xj - xi) * (yf - yi) / (yj - yi) + xi);
                }
                j = i;
            }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            for pair in xs.chunks(2) {
                if pair.len() < 2 { break; }
                let xa = pair[0].ceil().max(0.0) as u32;
                let xb = pair[1].floor().min(img.width() as f64 - 1.0) as u32;
                if xa > xb { continue; }
                for x in xa..=xb {
                    let p = img.get_pixel_mut(x, y);
                    *p = Rgb(blend(p.0, [230, 90, 60], opacity));
                }
            }
        }
        for w in pts.windows(2) {
            line_w(&mut img, w[0], w[1], [160, 40, 20], 1.2);
        }
    }
    if are_over {
        for cell in map.cells.iter().filter(|c| c.is_land()) {
            if cell.polygon.len() < 3 { continue; }
            let poly: Vec<(f64, f64)> = cell.polygon.iter()
                .map(|&(x, y)| pt(x, y)).collect();
            fill_polygon(&mut img, &poly, [240, 232, 210]);
        }
    }
    // Alaska/Hawaii corner inset (pass 30), same shrink rule
    // as the GUI: true scale if it fits in 38% width.
    if !inset.is_empty() {
        let polys = crate::earth::inset_km(region);
        let (mut ix0, mut iy0, mut ix1, mut iy1) =
            (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for &(x, y) in &polys[0] {
            ix0 = ix0.min(x); iy0 = iy0.min(y);
            ix1 = ix1.max(x); iy1 = iy1.max(y);
        }
        let px_per_km = scale / km;
        let want_w = (ix1 - ix0) * px_per_km;
        let max_w = img.width() as f64 * 0.38;
        let shrink = if want_w > max_w { max_w / want_w } else { 1.0 };
        let sc = px_per_km * shrink;
        let bw = ((ix1 - ix0) * sc) as u32 + 16;
        let bh = ((iy1 - iy0) * sc) as u32 + 34;
        let (ox2, oy2) = (12u32, img.height().saturating_sub(bh + 12));
        for y in oy2..(oy2 + bh).min(img.height()) {
            for x in ox2..(ox2 + bw).min(img.width()) {
                img.put_pixel(x, y, Rgb([16, 18, 22]));
            }
        }
        for (ii, pi) in inset.clone().enumerate() {
            let (px0, py0, py1) = if ii == 0 { (ix0, iy0, iy1) } else {
                let (mut a, mut b, mut c) = (f64::MAX, f64::MAX, f64::MIN);
                for &(x, y) in &polys[ii] { a = a.min(x); b = b.min(y); c = c.max(y); }
                (a, b, c)
            };
            let y_off = if ii == 0 { 26.0 }
                else { bh as f64 - 8.0 - (py1 - py0) * sc };
            let _ = pi; let pts: Vec<(f64, f64)> = polys[ii].iter().map(|&(x, y)| (
                ox2 as f64 + 8.0 + (x - px0) * sc,
                oy2 as f64 + y_off + (py1 - y) * sc)).collect();
            fill_polygon(&mut img, &pts, [230, 90, 60]);
            for w in pts.windows(2) { line_w(&mut img, w[0], w[1], [255, 220, 200], 1.2); }
        }
        crate::labels::draw_scene_label(&mut img,
            &if shrink < 0.999 {
                format!("Alaska + Hawaii inset x{shrink:.2} (not to scale)")
            } else { "Alaska + Hawaii inset (true scale)".into() },
            (ox2 as f64 + bw as f64 / 2.0, oy2 as f64 + 14.0));
    }
    // Pass 32 critic: compare PNGs were unlabelled — say what
    // the red shape is, adaptive area, % of this map's land,
    // font scaled with canvas (Brazil-sized canvases).
    let area_txt = if region.area_km2 < 1_000_000.0 {
        format!("{:.0} km2", region.area_km2)
    } else { format!("{:.2}M km2", region.area_km2 / 1e6) };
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
    let caption_x = img.width() as f64 / 2.0;
    let caption_size = (img.width() as f64 / 55.0).clamp(16.0, 44.0);
    crate::labels::draw_scene_label_sized(&mut img,
        &format!("{} at true scale ({:.0}% transparent) - {} land; {} land is {:.0}% of it",
            region.name, (1.0 - opacity) * 100.0, area_txt,
            map.name, land_km2 / region.area_km2 * 100.0),
        (caption_x, caption_size), caption_size);
    Some(img)
}
