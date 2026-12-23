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
    let mut color = if layers.terrain { terrain_color_smooth(h) } else { WATER[2] };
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
    pub kingdom_alpha: f64,
}

impl Default for Layers {
    fn default() -> Self {
        Layers { terrain: true, kingdoms: true, rivers: true, routes: true, towns: true, labels: true, borders: true, cultures: false, biomes: false, provinces: false, hillshade: true, contours: false, grid: false, legend: false, kingdom_alpha: 0.32 }
    }
}

fn disc_blend(img: &mut RgbImage, cx: f64, cy: f64, r: f64, color: [u8; 3], alpha: f64) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
        for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
            if x < 0 || y < 0 || x >= w || y >= h { continue; }
            let d = ((x as f64 - cx).powi(2) + (y as f64 - cy).powi(2)).sqrt() / r;
            if d <= 1.0 {
                let a = alpha * (1.0 - d * d);
                let old = img.get_pixel(x as u32, y as u32).0;
                img.put_pixel(x as u32, y as u32, Rgb(blend(old, color, a)));
            }
        }
    }
}

fn disc(img: &mut RgbImage, cx: f64, cy: f64, r: f64, color: [u8; 3]) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let r2 = r * r;
    for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
        for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
            if x < 0 || y < 0 || x >= w || y >= h {
                continue;
            }
            if (x as f64 - cx).powi(2) + (y as f64 - cy).powi(2) <= r2 {
                img.put_pixel(x as u32, y as u32, Rgb(color));
            }
        }
    }
}

fn fill_polygon(img: &mut RgbImage, poly: &[(f64, f64)], color: [u8; 3]) {
    if poly.len() < 3 {
        return;
    }
    let min_y = poly.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor() as i32;
    let max_y = poly.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as i32;
    for y in min_y..=max_y {
        if y < 0 || y >= img.height() as i32 {
            continue;
        }
        let mut xs = Vec::new();
        for pair in poly.windows(2).chain(std::iter::once([poly[poly.len() - 1], poly[0]].as_slice())) {
            let (x1, y1) = pair[0];
            let (x2, y2) = pair[1];
            if (y1 <= y as f64 && y2 > y as f64) || (y2 <= y as f64 && y1 > y as f64) {
                xs.push(x1 + (y as f64 - y1) / (y2 - y1) * (x2 - x1));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for pair in xs.chunks_exact(2) {
            for x in pair[0].ceil() as i32..=pair[1].floor() as i32 {
                if x >= 0 && x < img.width() as i32 {
                    img.put_pixel(x as u32, y as u32, Rgb(color));
                }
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
    let steps = (((b.0-a.0).powi(2)+(b.1-a.1).powi(2)).sqrt() as usize).max(1);
    for i in 0..=steps { let t=i as f64/steps as f64; disc(img, a.0+(b.0-a.0)*t, a.1+(b.1-a.1)*t, r, color); }
}
pub fn dashed_line(img: &mut RgbImage, a: (f64,f64), b: (f64,f64), color: [u8;3], dash: f64) {
    let len=((b.0-a.0).powi(2)+(b.1-a.1).powi(2)).sqrt();
    let steps=(len as usize).max(1);
    for i in 0..=steps { let t=i as f64/steps as f64; if (t*len/dash)%2.0<1.0 { disc(img,a.0+(b.0-a.0)*t,a.1+(b.1-a.1)*t,0.9,color); } }
}
/// Shared Voronoi edge between two cells (common polygon vertices).
pub fn shared_edge(a: &crate::map::Cell, b: &crate::map::Cell) -> Option<((f64,f64),(f64,f64))> {
    let mut common: Vec<(f64,f64)> = Vec::new();
    for &p in &a.polygon {
        if b.polygon.iter().any(|&q| (p.0-q.0).abs()<0.6 && (p.1-q.1).abs()<0.6)
            && !common.iter().any(|&q| (p.0-q.0).abs()<0.6 && (p.1-q.1).abs()<0.6) {
            common.push(p);
        }
    }
    if common.len()>=2 { Some((common[0],common[1])) } else { None }
}

/// Render the map to a PNG at `scale` pixels per map unit.
pub fn render_png(map: &MapData, layers: Layers, scale: f64, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let img = render_image(map, layers, scale, true);
    img.save(out)?;
    Ok(())
}

pub fn render_image(map: &MapData, layers: Layers, scale: f64, atlas: bool) -> RgbImage {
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
    for y in sy as u32..(sy + map.height * scale) as u32 {
        for x in sx as u32..(sx + map.width * scale) as u32 {
            if x < w && y < h { img.put_pixel(x, y, Rgb(WATER[0])); }
        }
    }
    // Shallow-water halo: soft discs around coastal land, under land fill.
    if layers.terrain {
        for cell in &map.cells {
            if cell.is_land() && cell.neighbors.iter().any(|&n| !map.cells[n].is_land()) {
                let (x,y) = pt(cell.x, cell.y);
                disc_blend(&mut img, x, y, map.spacing*1.45*scale, WATER[1], 0.28);
            }
        }
        for cell in &map.cells {
            if cell.is_land() && cell.neighbors.iter().any(|&n| !map.cells[n].is_land()) {
                let (x,y) = pt(cell.x, cell.y);
                disc_blend(&mut img, x, y, map.spacing*1.1*scale, WATER[2], 0.35);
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
            let color = if lake || coastal { sea_color(cell.height, lake) } else { WATER[0] };
            let poly: Vec<(f64,f64)> = cell.polygon.iter().map(|&(x,y)| pt(x,y)).collect();
            fill_polygon(&mut img, &poly, color);
        }
    }
    // Land cells (smoothed terrain + hillshade + thematic wash)
    for (idx, cell) in map.cells.iter().enumerate() {
        if cell.polygon.len() < 3 || !cell.is_land() { continue; }
        let poly: Vec<(f64,f64)> = cell.polygon.iter().map(|&(x,y)| pt(x,y)).collect();
        fill_polygon(&mut img, &poly, cell_color(map, idx, layers));
    }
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
    if layers.routes {
        for route in map.active_routes() {
            let sea = route.group == "searoutes";
            let color = if sea { [80,110,170] } else { [122,84,48] };
            for pair in route.points.windows(2) {
                dashed_line(&mut img, pt(pair[0].0,pair[0].1), pt(pair[1].0,pair[1].1), color, if sea {7.0} else {5.0});
            }
        }
    }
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
    if layers.towns {
        for burg in map.active_burgs() {
            let (x,y) = pt(burg.x, burg.y);
            if burg.capital {
                disc(&mut img, x, y, 5.2*scale.max(0.7), [250,247,238]);
                disc(&mut img, x, y, 3.4*scale.max(0.7), [25,22,18]);
                disc(&mut img, x, y, 1.4*scale.max(0.7), [250,247,238]);
            } else {
                disc(&mut img, x, y, 2.4*scale.max(0.7), [250,247,238]);
                disc(&mut img, x, y, 1.5*scale.max(0.7), [45,40,34]);
            }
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
    if atlas {
        crate::labels::draw_atlas(&mut img, map, layers, scale, margin, top);
    }
    img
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
