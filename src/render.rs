//! Headless PNG rendering and the shared colour palette.
//!
//! Terrain uses Hubert's Islamabad topographic palette, exact hex values:
//! water #B9E1FF #DCF0FF #F5FAFA, land ascending
//! #AAC378 #E6CD9B #C89B69 #C3733C #AA4B00 #A0321E.

use crate::map::{MapData, SEA_LEVEL};
use image::{Rgb, RgbImage};
use std::path::Path;

pub const WATER: [[u8; 3]; 3] = [[0xB9, 0xE1, 0xFF], [0xDC, 0xF0, 0xFF], [0xF5, 0xFA, 0xFA]];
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
}

impl Default for Layers {
    fn default() -> Self {
        Layers { terrain: true, kingdoms: true, rivers: true, routes: true, towns: true, labels: true, borders: true, cultures: false }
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

/// Render the map to a PNG at `scale` pixels per map unit.
pub fn render_png(map: &MapData, layers: Layers, scale: f64, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let w = (map.width * scale).ceil() as u32;
    let h = (map.height * scale).ceil() as u32;
    let mut img = RgbImage::from_pixel(w, h, Rgb(WATER[1]));

    let state_color = |id: u32| {
        map.states.iter().find(|s| s.id == id).map(|s| s.color).unwrap_or([160, 160, 160])
    };

    if layers.terrain || layers.kingdoms {
        let r = map.spacing * 0.98 * scale;
        for cell in &map.cells {
            if !cell.is_land() {
                continue;
            }
            let mut color = if layers.terrain { terrain_color(cell.height) } else { WATER[2] };
            if layers.kingdoms && cell.is_land() && cell.state != 0 {
                color = blend(color, state_color(cell.state), 0.28);
            }
            if cell.polygon.len() >= 3 {
                let poly: Vec<(f64, f64)> =
                    cell.polygon.iter().map(|&(x, y)| (x * scale, y * scale)).collect();
                fill_polygon(&mut img, &poly, color);
            } else {
                disc(&mut img, cell.x * scale, cell.y * scale, r, color);
            }
        }
    }
    if layers.cultures {
        let palette: [[u8; 3]; 8] = [
            [200, 120, 120], [120, 200, 140], [120, 150, 220], [220, 190, 110],
            [180, 130, 210], [110, 200, 200], [220, 150, 90], [160, 200, 110],
        ];
        let r = map.spacing * 0.98 * scale;
        for cell in &map.cells {
            if cell.is_land() && cell.culture != 0 {
                let poly: Vec<(f64, f64)> =
                    cell.polygon.iter().map(|&(x, y)| (x * scale, y * scale)).collect();
                fill_polygon(&mut img, &poly, palette[(cell.culture as usize) % 8]);
            }
        }
    }
    if layers.borders {
        for (i, cell) in map.cells.iter().enumerate() {
            if !cell.is_land() || cell.state == 0 {
                continue;
            }
            for &n in &cell.neighbors {
                if n <= i {
                    continue;
                }
                let other = &map.cells[n];
                if other.is_land() && other.state != 0 && other.state != cell.state {
                    let mx = (cell.x + other.x) / 2.0 * scale;
                    let my = (cell.y + other.y) / 2.0 * scale;
                    disc(&mut img, mx, my, 1.4, [45, 40, 35]);
                }
            }
        }
    }
    if layers.routes {
        for route in &map.routes {
            let color = if route.group == "searoutes" { [90, 120, 180] } else { [120, 85, 50] };
            for pair in route.points.windows(2) {
                line(&mut img, (pair[0].0 * scale, pair[0].1 * scale), (pair[1].0 * scale, pair[1].1 * scale), color);
            }
        }
    }
    if layers.rivers {
        for river in &map.rivers {
            let pts: Vec<(f64, f64)> = river
                .cells
                .iter()
                .filter_map(|&c| map.cells.get(c))
                .map(|c| (c.x * scale, c.y * scale))
                .collect();
            for pair in pts.windows(2) {
                line(&mut img, pair[0], pair[1], [60, 110, 190]);
            }
        }
    }
    if layers.towns {
        for burg in map.active_burgs() {
            let (r, color) = if burg.capital { (3.2, [0, 0, 0]) } else { (1.6, [40, 40, 40]) };
            disc(&mut img, burg.x * scale, burg.y * scale, r, color);
        }
    }
    // Scale bar: 100 map units, bottom-left. Compass: north arrow, top-right.
    let bar_y = h as f64 - 18.0;
    line(&mut img, (18.0, bar_y), (18.0 + 100.0 * scale, bar_y), [30, 30, 30]);
    line(&mut img, (18.0, bar_y - 5.0), (18.0, bar_y + 5.0), [30, 30, 30]);
    line(&mut img, (18.0 + 100.0 * scale, bar_y - 5.0), (18.0 + 100.0 * scale, bar_y + 5.0), [30, 30, 30]);
    let (cx, cy) = (w as f64 - 34.0, 40.0);
    line(&mut img, (cx, cy + 22.0), (cx, cy - 22.0), [30, 30, 30]);
    line(&mut img, (cx - 6.0, cy - 12.0), (cx, cy - 24.0), [30, 30, 30]);
    line(&mut img, (cx + 6.0, cy - 12.0), (cx, cy - 24.0), [30, 30, 30]);
    img.save(out)?;
    Ok(())
}
