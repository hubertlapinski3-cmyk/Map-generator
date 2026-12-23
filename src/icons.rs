//! Original hand-drawn-style map icons (pass 25).
//!
//! Hubert sent an Adobe Stock fantasy-map icon search as a style
//! reference. No stock assets were downloaded or copied; every
//! glyph below is original line work drawn for this app, in the
//! generic vocabulary of fantasy maps (mountains, castles, ships).
//! Glyphs are segment lists in icon-box coordinates (-0.5..0.5),
//! shared by raster, GUI and the contact sheet. The hand-drawn
//! look comes from `wobble`: each straight segment is subdivided
//! and offset perpendicular by a deterministic hash, so strokes
//! look inked rather than ruled, and identical in every renderer.

use image::{Rgb, RgbImage};

use crate::map::MapData;
use crate::render::{disc, line_w, relief_glyph, ReliefKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconKind {
    Mountain, SnowMountain, Hills, Conifer, Deciduous, Cactus,
    Dune, Swamp, Castle, Town, Village, Port, Tower, Monastery,
    Compass, Ship, Dragon, Anchor, Bridge, Ruin,
}

impl IconKind {
    pub const ALL: [IconKind; 20] = [
        IconKind::Mountain, IconKind::SnowMountain, IconKind::Hills,
        IconKind::Conifer, IconKind::Deciduous, IconKind::Cactus,
        IconKind::Dune, IconKind::Swamp, IconKind::Castle,
        IconKind::Town, IconKind::Village, IconKind::Port,
        IconKind::Tower, IconKind::Monastery, IconKind::Compass,
        IconKind::Ship, IconKind::Dragon, IconKind::Anchor,
        IconKind::Bridge, IconKind::Ruin,
    ];
    pub fn name(&self) -> &'static str {
        match self {
            Self::Mountain => "Mountain", Self::SnowMountain => "Snow mountain",
            Self::Hills => "Hills", Self::Conifer => "Conifer forest",
            Self::Deciduous => "Deciduous forest", Self::Cactus => "Cactus",
            Self::Dune => "Dunes", Self::Swamp => "Swamp",
            Self::Castle => "Castle (capital)", Self::Town => "Town",
            Self::Village => "Village", Self::Port => "Port",
            Self::Tower => "Tower (fort)", Self::Monastery => "Monastery",
            Self::Compass => "Compass rose", Self::Ship => "Ship",
            Self::Dragon => "Dragon (here be…)", Self::Anchor => "Anchor",
            Self::Bridge => "Bridge", Self::Ruin => "Ruin",
        }
    }
    /// Stable sidecar slug (never rename: user files carry these).
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Mountain => "mountain", Self::SnowMountain => "snow-mountain",
            Self::Hills => "hills", Self::Conifer => "conifer",
            Self::Deciduous => "deciduous", Self::Cactus => "cactus",
            Self::Dune => "dune", Self::Swamp => "swamp",
            Self::Castle => "castle", Self::Town => "town",
            Self::Village => "village", Self::Port => "port",
            Self::Tower => "tower", Self::Monastery => "monastery",
            Self::Compass => "compass", Self::Ship => "ship",
            Self::Dragon => "dragon", Self::Anchor => "anchor",
            Self::Bridge => "bridge", Self::Ruin => "ruin",
        }
    }
    pub fn from_slug(slug: &str) -> Option<IconKind> {
        IconKind::ALL.into_iter().find(|k| k.slug() == slug)
    }
    pub fn ink(&self) -> [u8; 3] {
        match self {
            Self::Mountain | Self::SnowMountain | Self::Hills => [92, 70, 52],
            Self::Conifer | Self::Deciduous | Self::Swamp => [52, 92, 52],
            Self::Cactus | Self::Dune => [150, 116, 64],
            Self::Ship | Self::Anchor | Self::Port => [52, 78, 110],
            Self::Dragon => [140, 60, 48],
            _ => [58, 48, 38],
        }
    }
}

/// Segment + disc glyph for an icon, icon-box coordinates.
pub fn glyph(kind: IconKind)
    -> (Vec<((f64, f64), (f64, f64))>, Vec<((f64, f64), f64)>)
{
    let s = |a: (f64, f64), b: (f64, f64)| (a, b);
    match kind {
        IconKind::Mountain => relief_glyph(ReliefKind::Mount, 1),
        IconKind::SnowMountain => relief_glyph(ReliefKind::MountSnow, 1),
        IconKind::Hills => relief_glyph(ReliefKind::Hill, 1),
        IconKind::Conifer => relief_glyph(ReliefKind::Conifer, 1),
        IconKind::Deciduous => relief_glyph(ReliefKind::Deciduous, 1),
        IconKind::Cactus => relief_glyph(ReliefKind::Cactus, 1),
        IconKind::Dune => relief_glyph(ReliefKind::Dune, 1),
        IconKind::Swamp => relief_glyph(ReliefKind::Swamp, 1),
        IconKind::Castle => (vec![
            // Two towers + keep, battlements, gate, pennant.
            s((-0.42, 0.46), (-0.42, -0.18)), s((-0.42, -0.18), (-0.30, -0.18)),
            s((-0.30, -0.18), (-0.30, -0.30)), s((-0.30, -0.30), (-0.18, -0.30)),
            s((-0.18, -0.30), (-0.18, -0.18)), s((-0.18, -0.18), (-0.06, -0.18)),
            s((-0.06, -0.18), (-0.06, -0.42)), s((-0.06, -0.42), (0.06, -0.42)),
            s((0.06, -0.42), (0.06, -0.18)), s((0.18, -0.18), (0.18, -0.30)),
            s((0.18, -0.30), (0.30, -0.30)), s((0.30, -0.30), (0.30, -0.18)),
            s((0.30, -0.18), (0.42, -0.18)), s((0.42, -0.18), (0.42, 0.46)),
            s((-0.46, 0.46), (0.46, 0.46)),
            s((-0.10, 0.46), (-0.10, 0.16)), s((-0.10, 0.16), (0.0, 0.06)),
            s((0.0, 0.06), (0.10, 0.16)), s((0.10, 0.16), (0.10, 0.46)),
            s((0.0, -0.42), (0.0, -0.62)), s((0.0, -0.62), (0.20, -0.55)),
            s((0.20, -0.55), (0.0, -0.48)),
            s((-0.30, 0.02), (-0.30, 0.18)), s((0.30, 0.02), (0.30, 0.18)),
        ], vec![]),
        IconKind::Town => (vec![
            // Two houses, roofs, doors, chimney smoke curl.
            s((-0.44, 0.46), (-0.44, 0.02)), s((-0.44, 0.02), (-0.18, -0.24)),
            s((-0.18, -0.24), (0.08, 0.02)), s((0.08, 0.02), (0.08, 0.46)),
            s((-0.48, 0.46), (0.48, 0.46)),
            s((-0.24, 0.46), (-0.24, 0.18)), s((-0.12, 0.46), (-0.12, 0.18)),
            s((-0.24, 0.18), (-0.12, 0.18)),
            s((0.08, 0.14), (0.30, -0.08)), s((0.30, -0.08), (0.46, 0.14)),
            s((0.46, 0.14), (0.46, 0.46)),
            s((0.22, 0.46), (0.22, 0.28)), s((0.34, 0.46), (0.34, 0.28)),
            s((-0.02, -0.10), (-0.02, -0.30)), s((0.06, -0.10), (0.06, -0.30)),
        ], vec![]),
        IconKind::Village => (vec![
            s((-0.30, 0.44), (-0.30, 0.04)), s((-0.30, 0.04), (0.0, -0.28)),
            s((0.0, -0.28), (0.30, 0.04)), s((0.30, 0.04), (0.30, 0.44)),
            s((-0.38, 0.44), (0.38, 0.44)),
            s((-0.08, 0.44), (-0.08, 0.14)), s((0.08, 0.44), (0.08, 0.14)),
            s((-0.08, 0.14), (0.08, 0.14)),
        ], vec![]),
        IconKind::Port => (vec![
            // House + anchor + waves.
            s((-0.40, 0.18), (-0.40, -0.10)), s((-0.40, -0.10), (-0.16, -0.36)),
            s((-0.16, -0.36), (0.08, -0.10)), s((0.08, -0.10), (0.08, 0.18)),
            s((-0.24, 0.18), (-0.24, -0.04)), s((-0.08, 0.18), (-0.08, -0.04)),
            s((0.30, -0.30), (0.30, 0.16)),
            s((0.14, -0.14), (0.46, -0.14)),
            s((0.30, 0.16), (0.12, 0.02)), s((0.30, 0.16), (0.48, 0.02)),
            s((-0.46, 0.36), (-0.30, 0.28)), s((-0.30, 0.28), (-0.14, 0.36)),
            s((-0.14, 0.36), (0.02, 0.28)), s((0.02, 0.28), (0.18, 0.36)),
            s((0.18, 0.36), (0.34, 0.28)), s((0.34, 0.28), (0.48, 0.36)),
        ], vec![((0.30, -0.38), 0.07)]),
        IconKind::Tower => (vec![
            s((-0.20, 0.46), (-0.16, -0.28)), s((0.20, 0.46), (0.16, -0.28)),
            s((-0.26, -0.28), (-0.26, -0.44)), s((-0.26, -0.44), (-0.10, -0.44)),
            s((-0.10, -0.44), (-0.10, -0.34)), s((-0.10, -0.34), (0.10, -0.34)),
            s((0.10, -0.34), (0.10, -0.44)), s((0.10, -0.44), (0.26, -0.44)),
            s((0.26, -0.44), (0.26, -0.28)), s((-0.26, -0.28), (0.26, -0.28)),
            s((-0.30, 0.46), (0.30, 0.46)),
            s((0.0, -0.10), (0.0, 0.08)),
            s((-0.08, 0.46), (-0.08, 0.24)), s((0.08, 0.46), (0.08, 0.24)),
            s((-0.08, 0.24), (0.0, 0.16)), s((0.0, 0.16), (0.08, 0.24)),
        ], vec![]),
        IconKind::Monastery => (vec![
            s((-0.36, 0.46), (-0.36, 0.02)), s((-0.36, 0.02), (0.0, -0.26)),
            s((0.0, -0.26), (0.36, 0.02)), s((0.36, 0.02), (0.36, 0.46)),
            s((-0.42, 0.46), (0.42, 0.46)),
            s((0.0, -0.26), (0.0, -0.52)), s((-0.10, -0.42), (0.10, -0.42)),
            s((-0.08, 0.46), (-0.08, 0.16)), s((0.08, 0.46), (0.08, 0.16)),
            s((-0.08, 0.16), (0.0, 0.06)), s((0.0, 0.06), (0.08, 0.16)),
        ], vec![]),
        IconKind::Compass => {
            let mut v = Vec::new();
            for i in 0..8 {
                let a = i as f64 * std::f64::consts::FRAC_PI_4;
                let r = if i % 2 == 0 { 0.48 } else { 0.30 };
                let tip = (r * a.sin(), -r * a.cos());
                let b1 = a + 0.32;
                let b2 = a - 0.32;
                v.push(s(tip, (0.10 * b1.sin(), -0.10 * b1.cos())));
                v.push(s(tip, (0.10 * b2.sin(), -0.10 * b2.cos())));
            }
            (v, vec![((0.0, 0.0), 0.055)])
        }
        IconKind::Ship => (vec![
            s((-0.46, 0.18), (-0.30, 0.42)), s((-0.30, 0.42), (0.34, 0.42)),
            s((0.34, 0.42), (0.48, 0.10)), s((0.48, 0.10), (0.30, 0.18)),
            s((-0.46, 0.18), (0.30, 0.18)),
            s((0.0, 0.18), (0.0, -0.50)),
            s((0.0, -0.48), (0.34, -0.08)), s((0.34, -0.08), (0.0, -0.08)),
            s((0.0, -0.36), (-0.28, -0.04)), s((-0.28, -0.04), (0.0, -0.04)),
            s((0.0, -0.50), (0.18, -0.44)), s((0.18, -0.44), (0.0, -0.38)),
            s((-0.40, 0.52), (-0.24, 0.46)), s((-0.24, 0.46), (-0.08, 0.52)),
            s((0.10, 0.52), (0.26, 0.46)), s((0.26, 0.46), (0.42, 0.52)),
        ], vec![]),
        IconKind::Dragon => (vec![
            // Original coiled dragon silhouette strokes: wing,
            // neck/head, tail curl. Decorative map-creation icon.
            s((-0.44, 0.34), (-0.20, 0.10)), s((-0.20, 0.10), (-0.34, -0.30)),
            s((-0.34, -0.30), (-0.10, -0.12)), s((-0.10, -0.12), (-0.06, -0.42)),
            s((-0.06, -0.42), (0.10, -0.16)), s((0.10, -0.16), (0.30, -0.30)),
            s((0.30, -0.30), (0.44, -0.18)), s((0.44, -0.18), (0.34, -0.08)),
            s((0.34, -0.08), (0.20, -0.10)), s((0.20, -0.10), (0.16, 0.14)),
            s((0.16, 0.14), (0.34, 0.30)), s((0.34, 0.30), (0.20, 0.44)),
            s((0.20, 0.44), (-0.04, 0.36)), s((-0.04, 0.36), (-0.24, 0.46)),
            s((-0.24, 0.46), (-0.44, 0.34)),
            s((0.30, -0.30), (0.36, -0.44)),
        ], vec![((0.30, -0.22), 0.035)]),
        IconKind::Anchor => (vec![
            s((0.0, -0.34), (0.0, 0.38)),
            s((-0.24, -0.16), (0.24, -0.16)),
            s((0.0, 0.38), (-0.36, 0.14)), s((0.0, 0.38), (0.36, 0.14)),
            s((-0.36, 0.14), (-0.40, -0.04)), s((0.36, 0.14), (0.40, -0.04)),
        ], vec![((0.0, -0.42), 0.08)]),
        IconKind::Bridge => (vec![
            s((-0.48, 0.02), (-0.24, -0.14)), s((-0.24, -0.14), (0.24, -0.14)),
            s((0.24, -0.14), (0.48, 0.02)),
            s((-0.36, 0.02), (-0.36, 0.34)), s((0.36, 0.02), (0.36, 0.34)),
            s((-0.14, -0.08), (-0.14, 0.30)), s((0.14, -0.08), (0.14, 0.30)),
            s((-0.14, 0.30), (0.0, 0.18)), s((0.0, 0.18), (0.14, 0.30)),
            s((-0.46, 0.46), (-0.30, 0.40)), s((-0.30, 0.40), (-0.14, 0.46)),
            s((0.14, 0.46), (0.30, 0.40)), s((0.30, 0.40), (0.46, 0.46)),
        ], vec![]),
        IconKind::Ruin => (vec![
            s((-0.36, 0.46), (-0.36, -0.30)), s((-0.36, -0.30), (-0.18, -0.18)),
            s((-0.18, -0.18), (-0.18, 0.46)),
            s((0.10, 0.46), (0.10, -0.06)), s((0.10, -0.06), (0.28, -0.20)),
            s((0.28, -0.20), (0.28, 0.46)),
            s((-0.44, 0.46), (0.44, 0.46)),
            s((-0.27, 0.02), (-0.27, 0.20)), s((0.19, 0.14), (0.19, 0.30)),
        ], vec![]),
    }
}

fn hash01(seed: u64) -> f64 {
    let mut z = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Subdivide a segment into inked sub-segments with a small
/// deterministic perpendicular wobble (ends stay exact so glyph
/// corners meet). `seed` varies per icon instance.
pub fn wobble(a: (f64, f64), b: (f64, f64), seed: u64)
    -> Vec<((f64, f64), (f64, f64))>
{
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.12 { return vec![(a, b)]; }
    let n = ((len / 0.16).ceil() as usize).clamp(2, 6);
    let (px, py) = (-dy / len, dx / len);
    let mut pts = vec![a];
    for i in 1..n {
        let t = i as f64 / n as f64;
        let off = (hash01(seed ^ (i as u64).wrapping_mul(0x51_7c_c1_b7)) - 0.5)
            * 0.045 * (std::f64::consts::PI * t).sin();
        pts.push((a.0 + dx * t + px * off, a.1 + dy * t + py * off));
    }
    pts.push(b);
    pts.windows(2).map(|w| (w[0], w[1])).collect()
}

/// Draw an icon into a raster image. `size` = icon box px,
/// `hand` = wobbled ink strokes (else ruled lines).
pub fn draw_icon(img: &mut RgbImage, kind: IconKind, cx: f64, cy: f64,
                 size: f64, ink: [u8; 3], hand: bool, seed: u64) {
    let (segs, discs) = glyph(kind);
    draw_glyph(img, &segs, &discs, cx, cy, size, ink, hand, seed);
}

pub fn draw_glyph(img: &mut RgbImage,
                  segs: &[((f64, f64), (f64, f64))],
                  discs: &[((f64, f64), f64)],
                  cx: f64, cy: f64, size: f64, ink: [u8; 3],
                  hand: bool, seed: u64) {
    let width = (size * 0.055).clamp(0.8, 3.2);
    for (i, (a, b)) in segs.iter().enumerate() {
        let pieces = if hand {
            wobble(*a, *b, seed ^ (i as u64).wrapping_mul(0x9E37))
        } else { vec![(*a, *b)] };
        for (p, q) in pieces {
            line_w(img, (cx + p.0 * size, cy + p.1 * size),
                   (cx + q.0 * size, cy + q.1 * size), ink, width);
        }
    }
    for (c, rad) in discs {
        disc(img, cx + c.0 * size, cy + c.1 * size, rad * size, ink);
    }
}

/// Which icon a burg gets in hand-drawn mode. Coastal towns read
/// as ports; group decides the rest.
pub fn burg_icon(map: &MapData, burg: &crate::map::Burg) -> IconKind {
    if burg.capital { return IconKind::Castle; }
    match burg.group.as_str() {
        "fort" => IconKind::Tower,
        "monastery" => IconKind::Monastery,
        "village" | "hamlet" => IconKind::Village,
        _ => {
            let coastal = map.cells.get(burg.cell).map(|c| {
                c.neighbors.iter().any(|&n| !map.cells[n].is_land())
            }).unwrap_or(false);
            if coastal { IconKind::Port } else { IconKind::Town }
        }
    }
}

/// Contact sheet: every icon large + at map size, parchment,
/// labelled, with a scale bar (pass 24: scale everywhere).
pub fn contact_sheet(map_name: &str, width_km: f64, height_km: f64) -> RgbImage {
    let cols = 5u32;
    let rows = 4u32;
    let (tw, th) = (280u32, 240u32);
    let mut img = RgbImage::from_pixel(cols * tw, rows * th + 90,
        Rgb([243, 236, 218]));
    for (i, kind) in IconKind::ALL.iter().enumerate() {
        let (col, row) = (i as u32 % cols, i as u32 / cols);
        let (x0, y0) = (col * tw, row * th);
        for x in x0..x0 + tw {
            img.put_pixel(x, y0, Rgb([198, 186, 158]));
        }
        for y in y0..y0 + th {
            img.put_pixel(x0, y, Rgb([198, 186, 158]));
        }
        let cx = x0 as f64 + tw as f64 / 2.0;
        draw_icon(&mut img, *kind, cx - 55.0, y0 as f64 + 92.0, 130.0,
                  kind.ink(), true, i as u64 * 7919);
        draw_icon(&mut img, *kind, cx + 78.0, y0 as f64 + 92.0, 34.0,
                  kind.ink(), true, i as u64 * 104729);
        draw_icon(&mut img, *kind, cx + 78.0, y0 as f64 + 140.0, 16.0,
                  kind.ink(), true, i as u64 * 1299709);
        crate::labels::draw_scene_label_dark(&mut img, kind.name(),
            (cx, y0 as f64 + 196.0));
    }
    let by = (rows * th + 30) as f64;
    crate::labels::draw_scene_label_dark(&mut img,
        &format!("FantasyGenerator hand-drawn icons — original line work, no stock assets · {} {:.0}×{:.0} km",
                 map_name, width_km, height_km),
        ((cols * tw) as f64 / 2.0, by));
    // Scale bar: 200 km at contact-sheet nominal scale.
    crate::labels::draw_scale_bar_light(&mut img, 200.0, "200 km (nominal)");
    img
}


/// One user-placed decorative icon (pass 26). FG-only layer:
/// Hubert skipped Azgaar markers, so these never enter the .map;
/// they persist in a JSON sidecar beside it and render into
/// PNG/SVG exports. Coordinates are map units; size is the icon
/// box in map units (zoom-independent, like a printed map).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedIcon {
    pub id: u32,
    pub kind: IconKind,
    pub x: f64,
    pub y: f64,
    pub size: f64,
}
impl PlacedIcon {
    pub fn clamped(mut self, width: f64, height: f64) -> Self {
        self.x = if self.x.is_finite() { self.x.clamp(0.0, width) } else { width / 2.0 };
        self.y = if self.y.is_finite() { self.y.clamp(0.0, height) } else { height / 2.0 };
        self.size = if self.size.is_finite() { self.size.clamp(8.0, 220.0) } else { 36.0 };
        self
    }
}

/// Sidecar path for a .map: `ARE.map` -> `ARE.map.fg-decor.json`
/// (appended, so it can never collide with another map's file).
pub fn sidecar_path(map_path: &std::path::Path) -> std::path::PathBuf {
    let mut s = map_path.as_os_str().to_os_string();
    s.push(".fg-decor.json");
    std::path::PathBuf::from(s)
}

pub fn decor_to_json(map_name: &str, icons: &[PlacedIcon]) -> String {
    let arr: Vec<serde_json::Value> = icons.iter().map(|i| serde_json::json!({
        "id": i.id, "kind": i.kind.slug(),
        "x": (i.x * 100.0).round() / 100.0,
        "y": (i.y * 100.0).round() / 100.0,
        "size": (i.size * 10.0).round() / 10.0,
    })).collect();
    serde_json::json!({
        "fantasyGeneratorDecor": 1,
        "map": map_name,
        "note": "FG-only decorative icons; not part of the Azgaar .map. Keep beside it.",
        "icons": arr,
    }).to_string()
}

/// Parse a sidecar. Unknown kinds are skipped (forward-compat),
/// bad JSON is an error the caller surfaces, never a bricked map.
pub fn decor_from_json(text: &str, width: f64, height: f64)
    -> Result<(Vec<PlacedIcon>, usize), String>
{
    let v: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| format!("decor sidecar unparseable: {e}"))?;
    if v["fantasyGeneratorDecor"].as_u64().unwrap_or(1) > 1 {
        return Err("decor sidecar is from a newer FantasyGenerator".into());
    }
    let Some(arr) = v["icons"].as_array() else {
        return Err("decor sidecar has no icons array".into());
    };
    let mut out = Vec::new();
    let mut skipped = 0usize;
    let mut seen = std::collections::HashSet::new();
    for (n, e) in arr.iter().enumerate() {
        let Some(kind) = e["kind"].as_str().and_then(IconKind::from_slug) else {
            skipped += 1; continue;
        };
        let (Some(x), Some(y)) = (e["x"].as_f64(), e["y"].as_f64()) else {
            skipped += 1; continue;
        };
        let mut id = e["id"].as_u64().unwrap_or(0) as u32;
        if id == 0 || !seen.insert(id) {
            id = (n as u32) + 1;
            while !seen.insert(id) { id += 1; }
        }
        out.push(PlacedIcon { id, kind, x, y,
            size: e["size"].as_f64().unwrap_or(36.0) }.clamped(width, height));
    }
    Ok((out, skipped))
}

/// SVG group for one placed icon: wobbled ink paths, same glyph
/// + seed as raster/GUI so exports match the editor.
pub fn svg_icon(icon: &PlacedIcon) -> String {
    let ink = icon.kind.ink();
    let (segs, discs) = glyph(icon.kind);
    let mut o = format!(
        "<g data-decor=\"{}\" stroke=\"#{:02x}{:02x}{:02x}\" stroke-width=\"{:.2}\" fill=\"none\" stroke-linecap=\"round\">\n",
        icon.kind.slug(), ink[0], ink[1], ink[2],
        (icon.size * 0.055).clamp(0.8, 3.2));
    // Pale halo disc first (matches atlas PNG readability).
    o.push_str(&format!(
        "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"#faf7ee\" fill-opacity=\"0.85\" stroke=\"none\"/>\n",
        icon.x, icon.y, icon.size * 0.52));
    for (i, (a, b)) in segs.iter().enumerate() {
        let seed = (icon.id as u64).wrapping_mul(2654435761)
            ^ (i as u64).wrapping_mul(0x9E37);
        let pieces = wobble(*a, *b, seed);
        let pts: Vec<String> = pieces.iter()
            .map(|(p, _)| format!("{:.1},{:.1}",
                icon.x + p.0 * icon.size, icon.y + p.1 * icon.size))
            .chain(pieces.last().map(|(_, q)| format!("{:.1},{:.1}",
                icon.x + q.0 * icon.size, icon.y + q.1 * icon.size)))
            .collect();
        o.push_str(&format!("<polyline points=\"{}\"/>\n", pts.join(" ")));
    }
    for (c, rad) in &discs {
        o.push_str(&format!(
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"#{:02x}{:02x}{:02x}\" stroke=\"none\"/>\n",
            icon.x + c.0 * icon.size, icon.y + c.1 * icon.size,
            rad * icon.size, ink[0], ink[1], ink[2]));
    }
    o.push_str("</g>\n");
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icons_all_have_glyphs_and_wobble_keeps_ends() {
        for kind in IconKind::ALL {
            let (segs, _) = glyph(kind);
            assert!(segs.len() >= 3, "{} too few segments", kind.name());
            for (a, b) in &segs {
                let pieces = wobble(*a, *b, 42);
                assert_eq!(pieces.first().unwrap().0, *a);
                assert_eq!(pieces.last().unwrap().1, *b);
            }
        }
        let sheet = contact_sheet("ARE", 1066.0, 1598.0);
        assert_eq!(sheet.width(), 1400);
    }

    #[test]
    fn decor_sidecar_round_trip_and_svg() {
        let icons = vec![
            PlacedIcon { id: 1, kind: IconKind::Dragon, x: 700.25, y: 900.5, size: 64.0 },
            PlacedIcon { id: 7, kind: IconKind::Ship, x: 120.0, y: 640.0, size: 40.0 },
        ];
        let json = decor_to_json("ARE", &icons);
        let (back, skipped) = decor_from_json(&json, 960.0, 1440.0).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(back, icons);
        // Unknown kind skipped, out-of-bounds clamped, dup ids fixed.
        let messy = r#"{"icons":[
            {"id":1,"kind":"ufo","x":1,"y":2,"size":30},
            {"id":1,"kind":"castle","x":99999,"y":-5,"size":9999},
            {"id":1,"kind":"ruin","x":10,"y":10}]}"#;
        let (parsed, skipped) = decor_from_json(messy, 960.0, 1440.0).unwrap();
        assert_eq!(skipped, 1);
        assert_eq!(parsed.len(), 2);
        assert_eq!((parsed[0].x, parsed[0].y, parsed[0].size), (960.0, 0.0, 220.0));
        assert_ne!(parsed[0].id, parsed[1].id);
        assert!(decor_from_json("not json", 960.0, 1440.0).is_err());
        assert_eq!(sidecar_path(std::path::Path::new("ARE.map"))
            .file_name().unwrap(), "ARE.map.fg-decor.json");
        let svg = svg_icon(&icons[0]);
        assert!(svg.contains("data-decor=\"dragon\"") && svg.contains("<polyline"));
        for k in IconKind::ALL { assert_eq!(IconKind::from_slug(k.slug()), Some(k)); }
    }
}
