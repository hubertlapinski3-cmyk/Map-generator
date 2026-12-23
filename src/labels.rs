//! Atlas labels for PNG export: Cinzel (SIL OFL 1.1, see assets/fonts/OFL.txt),
//! halo text, collision declutter, title cartouche, scale bar, compass.
use crate::map::MapData;
use crate::render::Layers;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, VariableFont};
use image::{Rgb, RgbImage};

const CINZEL: &[u8] = include_bytes!("../assets/fonts/Cinzel-Bold.ttf");
// EB Garamond SemiBold (SIL OFL 1.1, assets/fonts/EBGaramond-OFL.txt):
// mixed-case serif for town labels — Cinzel is all-caps (Aa -> AA).
const GARAMOND: &[u8] = include_bytes!("../assets/fonts/EBGaramond-SemiBold.ttf");
const INK: [u8;3] = [43,38,30];
const HALO: [u8;3] = [246,241,226];

/// Explicit label font identity (pass 22 critic: a fingerprint
/// key would silently serve wrong glyphs if a second weight or
/// a same-count font ever appeared).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LabelFont { Cinzel, Garamond }
impl LabelFont {
    fn kind(self) -> u8 { match self { LabelFont::Cinzel => 0, LabelFont::Garamond => 1 } }
    fn font(self) -> Option<FontRef<'static>> {
        match self {
            // Bundled Cinzel is a variable font defaulting to
            // Regular (400); atlas labels want Bold.
            LabelFont::Cinzel => {
                let mut f = FontRef::try_from_slice(CINZEL).ok()?;
                f.set_variation(b"wght", 700.0);
                Some(f)
            }
            LabelFont::Garamond => FontRef::try_from_slice(GARAMOND).ok()
                .or_else(|| LabelFont::Cinzel.font()),
        }
    }
}

/// Rasterised glyph cache (pass 22): atlas labels re-rasterised
/// every glyph on every render (labels were ~20 ms of the atlas
/// bench). Keyed by font + glyph + pixel size; coverage bitmaps
/// are shared across halo passes, labels and renders on a thread.
/// Bounded: cleared wholesale past 4096 entries (a few MB).
struct CachedGlyph {
    min_x: i32,
    min_y: i32,
    width: usize,
    height: usize,
    coverage: std::rc::Rc<Vec<u8>>,
}
thread_local! {
    static GLYPH_CACHE: std::cell::RefCell<std::collections::HashMap<(u8, u16, u32), std::rc::Rc<CachedGlyph>>>
        = std::cell::RefCell::new(std::collections::HashMap::new());
    static ADVANCE_CACHE: std::cell::RefCell<std::collections::HashMap<(u8, u16, u32), f32>>
        = std::cell::RefCell::new(std::collections::HashMap::new());
}
fn cached_glyph(choice: LabelFont, f: &FontRef, ch: char, px: f32) -> Option<std::rc::Rc<CachedGlyph>> {
    let gid = f.glyph_id(ch);
    let key = (choice.kind(), gid.0, px.to_bits());
    if let Some(g) = GLYPH_CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return Some(g);
    }
    // Rasterise at the origin; blitting rounds the pen position
    // to whole pixels (<1 px shift vs fractional placement).
    let glyph = gid.with_scale_and_position(PxScale::from(px), ab_glyph::point(0.0, 0.0));
    let outlined = f.outline_glyph(glyph)?;
    let bounds = outlined.px_bounds();
    let (width, height) = (bounds.width().ceil() as usize, bounds.height().ceil() as usize);
    let mut coverage = vec![0u8; width * height];
    outlined.draw(|gx, gy, cov| {
        let (gx, gy) = (gx as usize, gy as usize);
        if gx < width && gy < height {
            coverage[gy * width + gx] = (cov.clamp(0.0, 1.0) * 255.0) as u8;
        }
    });
    let glyph = std::rc::Rc::new(CachedGlyph {
        min_x: bounds.min.x.floor() as i32,
        min_y: bounds.min.y.floor() as i32,
        width, height,
        coverage: std::rc::Rc::new(coverage),
    });
    GLYPH_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= 4096 { c.clear(); }
        c.insert(key, glyph.clone());
    });
    Some(glyph)
}
fn cached_advance(choice: LabelFont, f: &FontRef, ch: char, px: f32) -> f32 {
    let gid = f.glyph_id(ch);
    let key = (choice.kind(), gid.0, px.to_bits());
    if let Some(a) = ADVANCE_CACHE.with(|c| c.borrow().get(&key).copied()) {
        return a;
    }
    let a = f.as_scaled(PxScale::from(px)).h_advance(gid);
    ADVANCE_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= 8192 { c.clear(); }
        c.insert(key, a);
    });
    a
}

pub fn text_width(choice: LabelFont, text: &str, px: f32, tracking: f32) -> f32 {
    let Some(f) = choice.font() else { return 0.0 };
    text.chars().map(|c| cached_advance(choice, &f, c, px) + tracking).sum()
}

fn draw_text(img: &mut RgbImage, choice: LabelFont, text: &str, cx: f64, cy: f64, px: f32, tracking: f32, color: [u8;3], halo: bool) {
    draw_text_halo(img, choice, text, cx, cy, px, tracking, color, halo.then_some(HALO))
}
fn draw_text_halo(img: &mut RgbImage, choice: LabelFont, text: &str, cx: f64, cy: f64, px: f32, tracking: f32, color: [u8;3], halo: Option<[u8;3]>) {
    let Some(f) = choice.font() else { return };
    let w = text_width(choice, text, px, tracking) as f64;
    let sf = f.as_scaled(PxScale::from(px));
    let mut x = cx - w/2.0;
    let baseline = cy + (sf.ascent() + sf.descent()) as f64 / 2.0;
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    for ch in text.chars() {
        if let Some(glyph) = cached_glyph(choice, &f, ch, px) {
            // One pass instead of five (4 halo shifts + ink):
            // sequential same-colour blends compose to
            // alpha = 1 - prod(1 - a_i), so halo alpha is exact.
            let origin_x = x.round() as i32 + glyph.min_x;
            let origin_y = baseline.round() as i32 + glyph.min_y;
            let (gw, gh) = (glyph.width as i32, glyph.height as i32);
            let cov_at = |gx: i32, gy: i32| -> f64 {
                if gx < 0 || gy < 0 || gx >= gw || gy >= gh { return 0.0; }
                let c = glyph.coverage[(gy * gw + gx) as usize];
                if c < 64 { 0.0 } else { c as f64 / 255.0 }
            };
            let pad = if halo.is_some() { 1 } else { 0 };
            let buf = img.as_mut();
            for gy in -pad..gh + pad {
                let py_ = origin_y + gy;
                if py_ < 0 || py_ >= ih { continue; }
                for gx in -pad..gw + pad {
                    let px_ = origin_x + gx;
                    if px_ < 0 || px_ >= iw { continue; }
                    let ink_a = cov_at(gx, gy);
                    let halo_a = if halo.is_some() {
                        1.0 - (1.0 - cov_at(gx - 1, gy)) * (1.0 - cov_at(gx + 1, gy))
                            * (1.0 - cov_at(gx, gy - 1)) * (1.0 - cov_at(gx, gy + 1))
                    } else { 0.0 };
                    if ink_a == 0.0 && halo_a == 0.0 { continue; }
                    let i = (py_ as usize * iw as usize + px_ as usize) * 3;
                    if halo_a > 0.0 {
                        let col = halo.unwrap();
                        for k in 0..3 {
                            buf[i + k] = (buf[i + k] as f64 * (1.0 - halo_a)
                                + col[k] as f64 * halo_a) as u8;
                        }
                    }
                    if ink_a > 0.0 {
                        for k in 0..3 {
                            buf[i + k] = (buf[i + k] as f64 * (1.0 - ink_a)
                                + color[k] as f64 * ink_a) as u8;
                        }
                    }
                }
            }
        }
        x += (cached_advance(choice, &f, ch, px) + tracking) as f64;
    }
}

struct Placed { x: f64, y: f64, w: f64, h: f64 }
fn overlap_area(placed: &[Placed], x: f64, y: f64, w: f64, h: f64) -> f64 {
    placed.iter().map(|p| {
        let ox = ((p.w + w) / 2.0 - (p.x - x).abs()).max(0.0);
        let oy = ((p.h + h) / 2.0 - (p.y - y).abs()).max(0.0);
        ox * oy
    }).sum()
}

/// Coarse land grid for label scoring: fraction of a rect (image px)
/// sitting over water, so capital labels stay on their landmass
/// instead of drifting west over the ocean (Velgrad/Tarnport).
struct LandGrid { cols: usize, rows: usize, land: Vec<bool>, margin: f64, top: f64, scale: f64, mw: f64, mh: f64 }
impl LandGrid {
    fn new(map: &MapData, margin: f64, top: f64, scale: f64) -> LandGrid {
        let (cols, rows) = (96usize, 144usize);
        let mut land = vec![false; cols * rows];
        for c in &map.cells {
            let gx = ((c.x / map.width.max(1.0)) * cols as f64) as usize;
            let gy = ((c.y / map.height.max(1.0)) * rows as f64) as usize;
            if gx < cols && gy < rows && c.is_land() { land[gy * cols + gx] = true; }
        }
        LandGrid { cols, rows, land, margin, top, scale, mw: map.width, mh: map.height }
    }
    fn water_fraction(&self, cx: f64, cy: f64, w: f64, h: f64) -> f64 {
        let mut water = 0; let mut total = 0;
        for fy in [-0.4, 0.0, 0.4] { for fx in [-0.45, -0.22, 0.0, 0.22, 0.45] {
            let mx = (cx + fx * w - self.margin) / self.scale;
            let my = (cy + fy * h - self.top) / self.scale;
            total += 1;
            if mx < 0.0 || my < 0.0 || mx >= self.mw || my >= self.mh { water += 1; continue; }
            let gx = ((mx / self.mw) * self.cols as f64) as usize;
            let gy = ((my / self.mh) * self.rows as f64) as usize;
            if !self.land[gy.min(self.rows - 1) * self.cols + gx.min(self.cols - 1)] { water += 1; }
        } }
        water as f64 / total as f64
    }
}

pub fn draw_atlas(img: &mut RgbImage, map: &MapData, layers: Layers, scale: f64, margin: f64, top: f64) {
    let f = LabelFont::Cinzel;
    let pt = |x: f64, y: f64| (margin + x*scale, top + y*scale);
    // Frame
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    for t in 0..2 {
        for x in 10+t..iw-10-t { img.put_pixel(x as u32,(10+t) as u32,Rgb(INK)); img.put_pixel(x as u32,(ih-11-t) as u32,Rgb(INK)); }
        for y in 10+t..ih-10-t { img.put_pixel((10+t) as u32,y as u32,Rgb(INK)); img.put_pixel((iw-11-t) as u32,y as u32,Rgb(INK)); }
    }
    // Title
    let title_px = (44.0*scale.max(0.6)) as f32;
    draw_text(img, f, &map.name.to_uppercase(), iw as f64/2.0, top*0.48, title_px, title_px*0.22, INK, false);
    // Compass
    let (cx, cy) = (iw as f64 - margin*1.35, top + 46.0*scale.max(0.6));
    draw_text(img, f, "N", cx, cy-34.0*scale.max(0.6), (20.0*scale.max(0.6)) as f32, 0.0, INK, false);
    crate::render::line_w(img,(cx,cy+22.0*scale.max(0.6)),(cx,cy-18.0*scale.max(0.6)),INK,1.4);
    crate::render::line_w(img,(cx-7.0*scale.max(0.6),cy-6.0*scale.max(0.6)),(cx,cy-20.0*scale.max(0.6)),INK,1.4);
    crate::render::line_w(img,(cx+7.0*scale.max(0.6),cy-6.0*scale.max(0.6)),(cx,cy-20.0*scale.max(0.6)),INK,1.4);
    // Scale bar: choose round km
    let km = crate::render::nice_distance(170.0 / scale.max(0.01) * map.distance_scale);
    let bar_units = km / map.distance_scale.max(0.001);
    let (bx, by) = (margin*1.2, ih as f64 - margin*0.95);
    let bw = bar_units * scale;
    for i in 0..4 {
        let col = if i%2==0 { INK } else { HALO };
        for y in by as u32..(by+6.0) as u32 { for x in (bx+bw*i as f64/4.0) as u32..(bx+bw*(i+1) as f64/4.0) as u32 {
            if x < img.width() && y < img.height() { img.put_pixel(x,y,Rgb(col)); }
        }}
    }
    crate::render::line_w(img,(bx,by),(bx+bw,by),INK,0.8);
    crate::render::line_w(img,(bx,by+6.0),(bx+bw,by+6.0),INK,0.8);
    crate::render::line_w(img,(bx,by),(bx,by+6.0),INK,0.8);
    crate::render::line_w(img,(bx+bw,by),(bx+bw,by+6.0),INK,0.8);
    draw_text(img,LabelFont::Garamond,&format!("0"),bx,by-12.0,(15.0*scale.max(0.6)) as f32,0.0,INK,false);
    draw_text(img,LabelFont::Garamond,&crate::render::format_distance(km / 2.0, &map.distance_unit),bx+bw/2.0,by-12.0,(15.0*scale.max(0.6)) as f32,0.0,INK,false);
    draw_text(img,LabelFont::Garamond,&crate::render::format_distance(km, &map.distance_unit),bx+bw,by-12.0,(15.0*scale.max(0.6)) as f32,0.0,INK,false);

    if layers.legend {
        let gf = LabelFont::Garamond;
        let entries: Vec<(String, [u8; 3])> = if layers.biomes {
            map.biomes.iter().filter(|b| b.id != 0).map(|b| (b.name.clone(), b.color)).collect()
        } else if layers.cultures {
            map.active_cultures().map(|c| (c.name.clone(), c.color)).collect()
        } else {
            map.active_states().map(|s| (s.full_name.clone(), s.color)).collect()
        };
        let px = (21.0 * scale.max(0.6)) as f32;
        let sw = 13.0 * scale.max(0.6);
        let (mut lx, mut ly) = (margin, top + map.height * scale + 24.0 * scale.max(0.6));
        for (name, color) in &entries {
            let tw = text_width(gf, name, px, 0.3) as f64;
            let ew = sw + 6.0 + tw + 22.0;
            if lx + ew > margin + map.width * scale && lx > margin {
                lx = margin;
                ly += 26.0 * scale.max(0.6);
            }
            for dy in 0..sw as i32 { for dx in 0..sw as i32 {
                let (x, y) = ((lx + dx as f64) as i32, (ly - sw / 2.0 + dy as f64) as i32);
                if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
                    img.put_pixel(x as u32, y as u32, Rgb(*color));
                }
            } }
            draw_text(img, gf, name, lx + sw + 6.0 + tw / 2.0, ly, px, 0.3, INK, false);
            lx += ew;
        }
    }
    if !layers.labels { return; }
    let land_grid = LandGrid::new(map, margin, top, scale);
    let mut placed: Vec<Placed> = Vec::new();
    // Capital dots are obstacles for KINGDOM labels only (VELMAR
    // used to sit on Velgrad's dot/label); capital labels themselves
    // must not be repelled by their own dot box.
    let mut dot_obstacles: Vec<Placed> = Vec::new();
    if layers.towns {
        for b in map.active_burgs().filter(|b| b.capital) {
            let (sx, sy) = pt(b.x, b.y);
            dot_obstacles.push(Placed { x: sx, y: sy, w: 118.0 * scale.max(0.6), h: 58.0 * scale.max(0.6) });
        }
    }
    // Kingdom labels at pole/centroid, largest first, scored offsets
    // so neighbouring kingdoms do not stack (Tarnova/Qasral).
    let stats = map.state_stats();
    let mut states: Vec<_> = map.active_states().collect();
    states.sort_by_key(|s| std::cmp::Reverse(stats.get(&s.id).map(|v| v.0).unwrap_or(0)));
    for s in states {
        if let Some((x,y)) = map.state_centroid(s.id) {
            let (sx,sy) = pt(x,y);
            let px = (30.0*scale.max(0.55)*layers.label_style.kingdom.scale) as f32;
            let name = s.name.to_uppercase();
            let w = text_width(f,&name,px,px*0.18) as f64;
            let h = px as f64 + 8.0;
            let mut best: Option<(f64,f64,f64,f64)> = None;
            for (dx,dy) in [(0.0,0.0),(0.0,-34.0),(0.0,34.0),(-58.0,0.0),(58.0,0.0),
                            (-58.0,-34.0),(58.0,-34.0),(-58.0,34.0),(58.0,34.0),
                            (0.0,-68.0),(0.0,68.0),(-110.0,-34.0),(110.0,-34.0),
                            (-110.0,34.0),(110.0,34.0),(-110.0,0.0),(110.0,0.0)] {
                let (lx,ly) = (sx+dx*scale.max(0.6), sy+dy*scale.max(0.6));
                let label_overlap = overlap_area(&placed,lx,ly,w+10.0,h);
                let overlap = label_overlap
                    + overlap_area(&dot_obstacles,lx,ly,w+10.0,h) * 8.0;
                let over = (margin - (lx - w/2.0)).max(0.0) + ((lx + w/2.0) - (margin + map.width*scale)).max(0.0)
                    + (top - (ly - h/2.0)).max(0.0) + ((ly + h/2.0) - (top + map.height*scale)).max(0.0);
                let score = overlap*4.0 + (dx*dx+dy*dy).sqrt()*1.5
                    + land_grid.water_fraction(lx, ly, w, h) * 1500.0 + over * 40.0;
                if best.map(|(bs,_,_,_)| score<bs).unwrap_or(true) {
                    best = Some((score,lx,ly,label_overlap));
                }
            }
            let (_,lx,ly,overlap) = best.unwrap();
            let cells = stats.get(&s.id).map(|v| v.0).unwrap_or(0);
            if scale < 0.85 && cells < 160 && overlap > (w+10.0)*h*0.30 { continue; }
            draw_text_halo(img,f,&name,lx,ly,px,px*0.18,layers.label_style.kingdom.color,
                layers.label_style.kingdom.halo.then_some(layers.label_style.kingdom.halo_color));
            placed.push(Placed{x:lx,y:ly,w:w+10.0,h});
        }
    }
    // Capitals then towns: 8 candidate anchors, scored by collision
    // and by staying inside the sea panel (Ja used to clip off-map).
    let gf = LabelFont::Garamond;
    let panel = (margin, top, margin + map.width * scale, top + map.height * scale);
    let mut burgs: Vec<_> = map.active_burgs().collect();
    burgs.sort_by(|a,b| b.capital.cmp(&a.capital).then(b.population.partial_cmp(&a.population).unwrap()));
    for b in burgs {
        if !b.capital && scale < 0.85 { continue; }
        // Density tiers: minimal = capitals only; standard adds
        // towns >= 4k pop (Azgaar pop is in thousands); full = all.
        if !b.capital && (layers.label_density == 0
            || (layers.label_density == 1 && b.population < 4.0)) { continue; }
        let (sx,sy) = pt(b.x,b.y);
        // Garamond has a small x-height: size up vs Cinzel.
        let gstyle = if b.capital { layers.label_style.capital } else { layers.label_style.town };
        let px = (if b.capital { 30.0 } else { 22.0 } * scale.max(0.55) * gstyle.scale) as f32;
        let w = text_width(gf,&b.name,px,0.3) as f64;
        let h = px as f64 * 0.72;
        let mut cands: Vec<(f64,f64)> = Vec::new();
        for gap in [9.0f64, 24.0, 46.0] {
            cands.extend([
                (sx + w/2.0 + gap, sy), (sx - w/2.0 - gap, sy),
                (sx, sy - h/2.0 - gap), (sx, sy + h/2.0 + gap),
                (sx + w/2.0 + gap*0.7, sy - h/2.0 - gap*0.7),
                (sx - w/2.0 - gap*0.7, sy - h/2.0 - gap*0.7),
                (sx + w/2.0 + gap*0.7, sy + h/2.0 + gap*0.7),
                (sx - w/2.0 - gap*0.7, sy + h/2.0 + gap*0.7),
            ]);
        }
        let mut best: Option<(f64,f64,f64)> = None; // score, x, y
        for (i,(lx,ly)) in cands.iter().enumerate() {
            let mut score = i as f64; // prefer right, then left, then N/S
            score += overlap_area(&placed,*lx,*ly,w+4.0,h+2.0) * 2.0;
            // Out-of-panel penalty grows with overflow (clipped labels).
            let over = (panel.0 - (lx - w/2.0)).max(0.0) + ((lx + w/2.0) - panel.2).max(0.0)
                     + (panel.1 - (ly - h/2.0)).max(0.0) + ((ly + h/2.0) - panel.3).max(0.0);
            score += over * 2.0;
            // Stay associated with the dot: penalise labels mostly
            // over water and far anchors, prefer the land side.
            if b.capital {
                score += land_grid.water_fraction(*lx, *ly, w, h) * 2600.0;
                let dist = ((lx - sx).powi(2) + (ly - sy).powi(2)).sqrt();
                score += (dist - w / 2.0).max(0.0) * 6.0;
            }
            if best.map(|(bs,_,_)| score < bs).unwrap_or(true) { best = Some((score,*lx,*ly)); }
        }
        let (score, mut lx, mut ly) = best.unwrap();
        // Hard rule: never draw a label mostly off-panel.
        let overflow = (panel.0 - (lx - w/2.0)).max(0.0) + ((lx + w/2.0) - panel.2).max(0.0)
                     + (panel.1 - (ly - h/2.0)).max(0.0) + ((ly + h/2.0) - panel.3).max(0.0);
        if !b.capital && (overlap_area(&placed,lx,ly,w+4.0,h+2.0) > 0.0 || overflow > 6.0) { continue; }
        let _ = score;
        if b.capital {
            // Clamp into the image (margin placement allowed).
            lx = lx.clamp(w/2.0 + 14.0, img.width() as f64 - w/2.0 - 14.0);
            ly = ly.clamp(h/2.0 + 14.0, img.height() as f64 - h/2.0 - 14.0);
        }
        draw_text_halo(img,gf,&b.name,lx,ly,px,0.3,gstyle.color,gstyle.halo.then_some(gstyle.halo_color));
        placed.push(Placed{x:lx,y:ly,w:w+4.0,h:h+2.0});
    }

    // River + route labels: longest first, midpoint anchor,
    // collision-filtered against everything already placed.
    // Rivers in blue italic-look (Garamond, river style colour),
    // routes in route style colour. Only at readable scales.
    if scale >= 0.6 && layers.label_density > 0 {
        if layers.rivers {
            let g = layers.label_style.river;
            let px = (19.0 * scale.max(0.6) * g.scale) as f32;
            let mut rivers: Vec<_> = map.active_rivers()
                .filter(|r| !r.name.is_empty() && r.cells.len() >= 3).collect();
            rivers.sort_by(|a, b| b.length.partial_cmp(&a.length).unwrap());
            let mut drawn = 0;
            for river in rivers {
                if drawn >= if layers.label_density >= 2 { 36 } else { 12 } { break; }
                let mid = river.cells[river.cells.len() / 2];
                let Some(c) = map.cells.get(mid) else { continue };
                let (sx, sy) = pt(c.x, c.y - 5.0);
                let w = text_width(gf, &river.name, px, 0.3) as f64;
                let h = px as f64 * 0.72;
                if overlap_area(&placed, sx, sy, w + 4.0, h + 2.0) > 0.0 { continue; }
                draw_text_halo(img, gf, &river.name, sx, sy, px, 0.3,
                    g.color, g.halo.then_some(g.halo_color));
                placed.push(Placed { x: sx, y: sy, w: w + 4.0, h: h + 2.0 });
                drawn += 1;
            }
        }
        if layers.routes {
            let g = layers.label_style.route;
            let px = (18.0 * scale.max(0.6) * g.scale) as f32;
            let mut routes: Vec<_> = map.active_routes()
                .filter(|r| !r.name.is_empty() && !r.name.to_lowercase().contains("unnamed") && r.points.len() >= 2).collect();
            routes.sort_by(|a, b| b.length.partial_cmp(&a.length).unwrap());
            let mut drawn = 0;
            for route in routes {
                if drawn >= if layers.label_density >= 2 { 24 } else { 8 } { break; }
                let mid = route.points[route.points.len() / 2];
                let (sx, sy) = pt(mid.0, mid.1 - 5.0);
                let w = text_width(gf, &route.name, px, 0.3) as f64;
                let h = px as f64 * 0.72;
                if overlap_area(&placed, sx, sy, w + 4.0, h + 2.0) > 0.0 { continue; }
                draw_text_halo(img, gf, &route.name, sx, sy, px, 0.3,
                    g.color, g.halo.then_some(g.halo_color));
                placed.push(Placed { x: sx, y: sy, w: w + 4.0, h: h + 2.0 });
                drawn += 1;
            }
        }
    }
}

/// Title + readout caption for 3D snapshot PNGs (dark background).
pub fn draw_caption(img: &mut RgbImage, title: &str, readout: &str) {
    {
        draw_text_halo(img, LabelFont::Cinzel, title, img.width() as f64 / 2.0, 30.0, 30.0, 2.0,
            [240, 236, 224], Some([16, 20, 26]));
    }
    {
        let f = LabelFont::Garamond;
        // Wrap readout to width at ~17px.
        let max_w = img.width() as f64 - 60.0;
        let mut lines: Vec<String> = Vec::new();
        let mut cur = String::new();
        for word in readout.split_whitespace() {
            let trial = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if text_width(f, &trial, 17.0, 0.0) as f64 > max_w && !cur.is_empty() {
                lines.push(cur); cur = word.to_string();
            } else { cur = trial; }
        }
        if !cur.is_empty() { lines.push(cur); }
        let base = img.height() as f64 - 18.0 - (lines.len() as f64 - 1.0) * 21.0;
        for (i, line) in lines.iter().enumerate() {
            draw_text_halo(img, f, line, img.width() as f64 / 2.0,
                base + i as f64 * 21.0, 17.0, 0.0, [225, 222, 210], Some([16, 20, 26]));
        }
    }
}

/// Scene label (graticule/comparison) on dark 3D background.
pub fn draw_scene_label_sized(img: &mut RgbImage, text: &str,
    pos: (f64, f64), size: f64) {
    draw_text_halo(img, LabelFont::Garamond, text, pos.0, pos.1, size as f32, 0.0,
        [58, 48, 38], Some([243, 236, 218]));
}
pub fn draw_scene_label(img: &mut RgbImage, text: &str, pos: (f64, f64)) {
    draw_text_halo(img, LabelFont::Garamond, text, pos.0, pos.1, 16.0, 0.0,
        [235, 240, 248], Some([16, 20, 26]));
}
/// Scale bar bottom-left for 3D PNGs: alternating segments,
/// 0 / half / full labels (pass 24).
pub fn draw_scale_bar_dark(img: &mut RgbImage, px: f64, label: &str) {
    let (bx, by) = (28.0f64, img.height() as f64 - 64.0);
    let bw = px.clamp(20.0, img.width() as f64 - 80.0);
    for i in 0..4 {
        let col = if i % 2 == 0 { [240, 236, 224] } else { [40, 44, 52] };
        for y in by as u32..(by + 7.0) as u32 {
            for x in (bx + bw * i as f64 / 4.0) as u32..(bx + bw * (i + 1) as f64 / 4.0) as u32 {
                if x < img.width() && y < img.height() { img.put_pixel(x, y, Rgb(col)); }
            }
        }
    }
    crate::render::line_w(img, (bx, by), (bx + bw, by), [240, 236, 224], 1.0);
    crate::render::line_w(img, (bx, by + 7.0), (bx + bw, by + 7.0), [240, 236, 224], 1.0);
    draw_text_halo(img, LabelFont::Garamond, "0", bx, by - 12.0, 15.0, 0.0,
        [235, 240, 248], Some([16, 20, 26]));
    draw_text_halo(img, LabelFont::Garamond, label, bx + bw, by - 12.0, 15.0, 0.0,
        [235, 240, 248], Some([16, 20, 26]));
}
pub fn draw_scene_label_dark(img: &mut RgbImage, text: &str, pos: (f64, f64)) {
    draw_text_halo(img, LabelFont::Garamond, text, pos.0, pos.1, 19.0, 0.0,
        [58, 48, 38], Some([243, 236, 218]));
}
pub fn draw_scale_bar_light(img: &mut RgbImage, px: f64, label: &str) {
    let (bx, by) = (28.0f64, img.height() as f64 - 34.0);
    for i in 0..4 {
        let col = if i % 2 == 0 { [58, 48, 38] } else { [243, 236, 218] };
        for y in by as u32..(by + 7.0) as u32 {
            for x in (bx + px * i as f64 / 4.0) as u32..(bx + px * (i + 1) as f64 / 4.0) as u32 {
                if x < img.width() && y < img.height() { img.put_pixel(x, y, Rgb(col)); }
            }
        }
    }
    draw_text_halo(img, LabelFont::Garamond, "0", bx, by - 12.0, 15.0, 0.0,
        [58, 48, 38], Some([243, 236, 218]));
    draw_text_halo(img, LabelFont::Garamond, label, bx + px, by - 12.0, 15.0, 0.0,
        [58, 48, 38], Some([243, 236, 218]));
}
pub fn draw_dot_label(img: &mut RgbImage, text: &str, pos: (f64, f64)) {
    {
        draw_text_halo(img, LabelFont::Garamond, text, pos.0, pos.1 - 12.0, 15.0, 0.0,
            [240, 236, 224], Some([16, 20, 26]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glyph_cache_is_deterministic_and_populated() {
        let (f, g) = (LabelFont::Cinzel, LabelFont::Garamond);
        assert_ne!(f.kind(), g.kind());
        let mut a = RgbImage::from_pixel(300, 80, Rgb([240, 238, 230]));
        let mut b = RgbImage::from_pixel(300, 80, Rgb([240, 238, 230]));
        draw_text(&mut a, f, "ALDENMERE", 150.0, 40.0, 30.0, 4.0, INK, true);
        draw_text(&mut b, f, "ALDENMERE", 150.0, 40.0, 30.0, 4.0, INK, true);
        assert_eq!(a.as_raw(), b.as_raw(), "cached render must be identical");
        assert!(a.as_raw().iter().any(|&v| v < 100), "ink drawn");
        let n = GLYPH_CACHE.with(|c| c.borrow().len());
        assert!(n >= 7, "glyphs cached: {n}");
        // Same glyph at a different size is a different entry.
        draw_text(&mut a, g, "Aldenford", 150.0, 40.0, 22.0, 0.3, INK, true);
        assert!(GLYPH_CACHE.with(|c| c.borrow().len()) > n);
        assert!(text_width(f, "ARE", 30.0, 0.0) > 0.0);
    }
}
