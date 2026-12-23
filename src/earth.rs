//! Real-world size comparison + latitude climate situating
//! (pass 27). Outlines are heavily simplified polygons in the
//! spirit of Natural Earth 1:110m (naturalearthdata.com, public
//! domain — "Made with Natural Earth"); coordinates here are
//! hand-simplified to a few dozen points per region, good for
//! true-scale size comparison, not for navigation or borders.

pub struct Region {
    pub name: &'static str,
    pub slug: &'static str,
    /// Known land area, km² (for the readout; polygon area is
    /// approximate after simplification).
    pub area_km2: f64,
    /// Centre the overlay is anchored on.
    pub centre: (f64, f64), // lon, lat
    /// Polygons of (lon, lat) points.
    pub polys: &'static [&'static [(f64, f64)]],
}

const EUROPE: &[(f64, f64)] = &[
    (-9.5,43.0),(-9.0,37.0),(-6.0,36.0),(-2.0,36.8),(0.5,38.8),(3.2,42.4),
    (7.5,43.6),(10.0,44.0),(13.5,45.6),(19.0,42.0),(23.0,40.5),(26.0,40.5),
    (28.0,41.5),(28.0,45.5),(31.0,46.5),(33.0,45.0),(38.0,47.0),(40.0,43.5),
    (48.0,42.0),(50.0,46.0),(55.0,51.0),(60.0,55.0),(60.0,65.0),(55.0,68.0),
    (45.0,68.0),(35.0,65.0),(32.0,70.0),(25.0,71.0),(18.0,69.0),(14.0,67.0),
    (11.0,65.0),(5.0,61.0),(5.0,58.5),(8.0,57.5),(10.0,59.0),(18.0,56.0),
    (21.0,60.0),(25.0,60.0),(30.0,60.0),(28.0,59.5),(24.0,58.0),(21.0,55.5),
    (18.0,54.5),(14.0,54.0),(8.0,54.0),(5.0,53.5),(2.0,51.0),(0.0,49.5),
    (-1.5,49.7),(-4.8,48.4),(-2.0,47.0),(-1.8,45.5),(-1.2,43.5),(-9.5,43.0),
];
const ITALY: &[(f64, f64)] = &[
    (7.5,43.6),(10.0,44.0),(12.5,45.5),(13.5,45.6),(12.0,44.0),(14.0,42.0),
    (16.0,41.0),(18.5,40.2),(16.5,39.8),(16.0,38.0),(15.7,38.0),(16.0,39.5),
    (15.0,40.0),(13.0,41.2),(10.5,42.8),(8.5,44.0),(7.5,43.6),
];
const GREECE: &[(f64, f64)] = &[
    (19.5,42.0),(21.0,40.5),(23.0,40.5),(23.5,38.5),(24.0,37.0),
    (22.5,36.8),(21.7,37.0),(21.0,38.5),(19.5,40.0),(19.5,42.0),
];
const USA: &[(f64, f64)] = &[
    (-124.0,48.4),(-123.0,46.0),(-124.0,42.0),(-122.5,37.5),(-120.5,34.5),
    (-117.0,32.5),(-110.0,31.5),(-106.5,31.8),(-101.0,29.5),(-97.0,26.0),
    (-97.2,28.5),(-93.8,29.7),(-89.0,29.2),(-85.0,29.8),(-82.5,28.0),
    (-81.0,25.5),(-80.0,26.8),(-80.5,30.0),(-79.0,33.0),(-75.5,35.5),
    (-74.0,39.5),(-71.5,41.5),(-70.0,43.5),(-68.8,44.3),(-67.0,45.2),
    (-69.0,47.3),(-76.0,46.0),(-84.0,46.8),(-89.0,47.8),
    (-95.0,49.0),(-110.0,49.0),(-124.0,48.4),
];
const ALASKA: &[(f64, f64)] = &[
    (-168.0,66.0),(-161.0,70.0),(-150.0,70.5),(-141.0,70.0),(-141.0,64.0),
    (-140.0,60.0),(-152.0,58.5),(-158.0,56.0),(-162.0,58.5),(-165.0,60.0),
    (-168.0,66.0),
];
const AFRICA: &[(f64, f64)] = &[
    (-6.0,35.0),(10.0,37.0),(11.0,33.5),(20.0,32.0),(30.0,31.5),(32.5,31.0),
    (34.0,27.5),(35.5,23.5),(37.0,22.0),(38.5,20.0),(40.0,15.5),(43.0,11.5),
    (48.0,11.0),(51.0,12.0),(51.0,10.5),(48.0,5.0),(42.0,-2.0),(40.5,-10.0),
    (40.0,-15.5),(36.0,-20.0),(35.5,-24.0),(32.5,-29.0),(27.0,-34.0),
    (19.0,-34.8),(17.0,-32.5),(15.0,-27.0),(12.0,-18.0),(13.0,-12.0),
    (9.0,-1.0),(9.5,4.0),(6.0,4.5),(0.0,5.0),(-5.0,5.0),(-8.0,4.5),
    (-13.0,7.5),(-17.5,14.7),(-16.0,16.5),(-16.0,23.5),(-13.0,27.7),
    (-9.5,31.0),(-6.0,35.0),
];
const SOUTH_AMERICA: &[(f64, f64)] = &[
    (-77.0,7.0),(-72.0,12.0),(-64.0,10.5),(-55.0,6.0),(-51.5,4.0),
    (-50.0,0.0),(-44.0,-2.5),(-35.0,-8.0),(-39.0,-13.0),(-40.5,-21.0),
    (-48.5,-26.0),(-52.0,-33.0),(-58.0,-35.0),(-62.0,-39.0),(-65.0,-41.0),
    (-65.5,-45.0),(-67.5,-50.0),(-68.5,-52.5),(-68.0,-55.0),(-71.0,-54.0),
    (-73.5,-50.0),(-73.5,-44.0),(-73.0,-37.0),(-71.5,-30.0),(-70.0,-20.0),
    (-70.5,-18.0),(-75.0,-15.0),(-77.0,-12.0),(-81.0,-6.0),(-80.5,-3.5),
    (-77.0,4.0),(-77.0,7.0),
];
const AUSTRALIA: &[(f64, f64)] = &[
    (113.5,-22.0),(114.5,-28.0),(115.0,-33.5),(118.0,-35.0),(124.0,-33.0),
    (129.0,-31.7),(132.0,-32.0),(135.5,-35.0),(138.0,-35.5),(140.0,-38.0),
    (145.0,-38.5),(150.0,-37.0),(153.0,-30.5),(153.5,-27.0),(151.0,-24.0),
    (149.0,-20.0),(146.0,-19.0),(143.5,-15.0),(142.5,-11.0),(141.5,-13.0),
    (141.0,-17.5),(139.0,-17.5),(136.5,-15.0),(135.5,-12.0),(132.0,-11.0),
    (130.0,-12.5),(126.5,-14.0),(122.0,-17.0),(118.0,-20.0),(113.5,-22.0),
];
const GREENLAND: &[(f64, f64)] = &[
    (-45.0,60.0),(-43.0,60.5),(-40.0,63.0),(-32.0,68.0),(-22.0,70.0),
    (-20.0,76.0),(-25.0,80.0),(-35.0,82.0),(-50.0,80.0),(-58.0,76.0),
    (-55.0,71.0),(-53.0,66.0),(-52.0,62.0),(-45.0,60.0),
];
const BRITAIN: &[(f64, f64)] = &[
    (-5.7,50.1),(-3.5,50.7),(-1.0,50.8),(1.4,51.2),(1.7,52.6),(0.5,53.5),
    (-0.5,54.5),(-1.5,55.0),(-2.0,57.5),(-4.0,58.5),(-5.0,58.3),
    (-5.2,56.5),(-4.8,54.5),(-3.0,53.3),(-4.5,53.3),(-5.3,51.9),
    (-3.2,51.4),(-5.0,50.2),(-5.7,50.1),
];
const IRELAND: &[(f64, f64)] = &[
    (-10.3,51.8),(-6.2,52.2),(-5.6,54.4),(-7.3,55.2),(-10.0,54.2),
    (-9.0,53.0),(-10.3,51.8),
];
const INDIA: &[(f64, f64)] = &[
    (68.2,23.7),(70.0,22.5),(72.5,20.0),(72.9,18.9),(74.8,13.3),
    (76.3,9.9),(77.4,8.1),(78.2,9.2),(80.3,13.4),(80.2,15.9),
    (82.3,16.5),(84.9,18.3),(86.4,20.1),(88.1,21.7),(89.0,22.0),
    (88.0,24.0),(88.1,26.6),(92.0,27.0),(95.0,29.3),(92.0,27.8),
    (88.0,28.0),(80.3,30.7),(78.0,32.5),(74.5,34.5),(70.0,33.0),
    (68.9,27.0),(68.2,23.7),
];

pub const REGIONS: &[Region] = &[
    Region { name: "Europe", slug: "europe", area_km2: 10_180_000.0,
        centre: (15.0, 50.0), polys: &[EUROPE, ITALY, GREECE] },
    Region { name: "United States", slug: "usa", area_km2: 9_834_000.0,
        centre: (-98.0, 39.0), polys: &[USA, ALASKA] },
    Region { name: "Africa", slug: "africa", area_km2: 30_370_000.0,
        centre: (20.0, 5.0), polys: &[AFRICA] },
    Region { name: "South America", slug: "south-america", area_km2: 17_840_000.0,
        centre: (-60.0, -15.0), polys: &[SOUTH_AMERICA] },
    Region { name: "Australia", slug: "australia", area_km2: 7_692_000.0,
        centre: (134.0, -25.0), polys: &[AUSTRALIA] },
    Region { name: "Greenland", slug: "greenland", area_km2: 2_166_000.0,
        centre: (-40.0, 72.0), polys: &[GREENLAND] },
    Region { name: "United Kingdom + Ireland", slug: "uk", area_km2: 316_000.0,
        centre: (-3.0, 54.0), polys: &[BRITAIN, IRELAND] },
    Region { name: "India", slug: "india", area_km2: 3_287_000.0,
        centre: (79.0, 22.0), polys: &[INDIA] },
];

pub fn region(slug: &str) -> Option<&'static Region> {
    REGIONS.iter().find(|r| r.slug == slug)
}

/// Project a region to km offsets from its centre (x east,
/// y north), equirectangular about the centre latitude — true
/// scale at the centre, honest for size comparison.
pub fn region_km(r: &Region) -> Vec<Vec<(f64, f64)>> {
    let (lon0, lat0) = r.centre;
    let kx = 111.32 * lat0.to_radians().cos();
    r.polys.iter().map(|poly| poly.iter()
        .map(|&(lon, lat)| ((lon - lon0) * kx, (lat - lat0) * 110.57))
        .collect()).collect()
}

pub fn region_extent_km(r: &Region) -> (f64, f64) {
    // Largest polygon only: USA extent = CONUS (Alaska sits at
    // its true far-northwest position and would shrink the fit).
    let polys = region_km(r);
    let polys = polys.into_iter()
        .max_by_key(|p| p.len()).into_iter().collect::<Vec<_>>();
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in polys.iter().flatten() {
        x0 = x0.min(p.0); x1 = x1.max(p.0);
        y0 = y0.min(p.1); y1 = y1.max(p.1);
    }
    (x1 - x0, y1 - y0)
}

// ---- Latitude climate situating --------------------------------
// Zonal-mean annual temperature at sea level (approx, °C) and
// the nature/biome belt that latitude implies. Continentality,
// altitude, currents and rainfall move real places around these
// bands — the panel says so.

const TEMP_TABLE: &[(f64, f64)] = &[
    (0.0, 26.0), (10.0, 26.0), (20.0, 24.0), (30.0, 20.0),
    (40.0, 14.0), (50.0, 7.0), (60.0, 0.0), (70.0, -10.0),
    (80.0, -20.0), (90.0, -30.0),
];

pub fn zonal_temp_c(lat: f64) -> f64 {
    let a = lat.abs().clamp(0.0, 90.0);
    for w in TEMP_TABLE.windows(2) {
        if a >= w[0].0 && a <= w[1].0 {
            let t = (a - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1 + (w[1].1 - w[0].1) * t;
        }
    }
    -30.0
}

pub fn biome_belt(lat: f64) -> &'static str {
    match lat.abs() {
        a if a < 10.0 => "Tropical rainforest",
        a if a < 20.0 => "Savanna / monsoon",
        a if a < 30.0 => "Hot desert / subtropical",
        a if a < 40.0 => "Mediterranean / steppe",
        a if a < 55.0 => "Temperate forest",
        a if a < 65.0 => "Boreal forest (taiga)",
        a if a < 75.0 => "Tundra",
        _ => "Polar ice",
    }
}

pub fn biome_color(lat: f64) -> [u8; 3] {
    match lat.abs() {
        a if a < 10.0 => [34, 110, 58],
        a if a < 20.0 => [150, 160, 70],
        a if a < 30.0 => [214, 178, 106],
        a if a < 40.0 => [168, 150, 88],
        a if a < 55.0 => [84, 130, 74],
        a if a < 65.0 => [58, 96, 84],
        a if a < 75.0 => [150, 148, 128],
        _ => [232, 238, 242],
    }
}

/// Reference places for the situate panel: (label, lat).
pub const CLIMATE_REFS: &[(&str, f64)] = &[
    ("Equator (Africa / Amazon)", 0.0),
    ("Sahara", 23.0),
    ("Mediterranean", 38.0),
    ("Central Europe", 50.0),
    ("Siberia / Canada north", 62.0),
    ("Arctic coast", 72.0),
    ("South Pole", -90.0),
];

/// Ear-clipping triangulation for simple (possibly concave)
/// polygons; returns index triples. Used for the 50% overlay fill.
pub fn triangulate(poly: &[(f64, f64)]) -> Vec<[usize; 3]> {
    let n = poly.len();
    if n < 3 { return Vec::new(); }
    let area: f64 = (0..n).map(|i| {
        let (x0, y0) = poly[i]; let (x1, y1) = poly[(i + 1) % n];
        x0 * y1 - x1 * y0
    }).sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let cross = |a: (f64,f64), b: (f64,f64), c: (f64,f64)|
        (b.0-a.0)*(c.1-a.1) - (b.1-a.1)*(c.0-a.0);
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::new();
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n * 4 {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let (a, b, c) = (idx[(i+m-1)%m], idx[i], idx[(i+1)%m]);
            if cross(poly[a], poly[b], poly[c]) * sign <= 0.0 { continue; }
            let inside = idx.iter().any(|&j| j != a && j != b && j != c && {
                let p = poly[j];
                cross(poly[a], poly[b], p) * sign > 0.0
                    && cross(poly[b], poly[c], p) * sign > 0.0
                    && cross(poly[c], poly[a], p) * sign > 0.0
            });
            if inside { continue; }
            out.push([a, b, c]);
            idx.remove(i);
            clipped = true;
            break;
        }
        if !clipped { break; }
    }
    if idx.len() == 3 { out.push([idx[0], idx[1], idx[2]]); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regions_sane_extents() {
        let (w, h) = region_extent_km(region("europe").unwrap());
        assert!(w > 3000.0 && w < 6000.0 && h > 2500.0 && h < 4500.0, "{w}x{h}");
        let (w, h) = region_extent_km(region("usa").unwrap());
        assert!(w > 4000.0 && h > 2000.0, "{w}x{h}");
        let (w, h) = region_extent_km(region("uk").unwrap());
        assert!(w > 400.0 && w < 1200.0 && h > 700.0 && h < 1300.0, "{w}x{h}"); // Britain only
        // ARE is 1066x1598 km: smaller than Europe, taller than UK.
        assert!(region("europe").unwrap().area_km2 > 380_834.0);
    }
    #[test]
    fn climate_bands() {
        assert!(zonal_temp_c(0.0) > 24.0);
        assert!(zonal_temp_c(50.0) > 4.0 && zonal_temp_c(50.0) < 10.0);
        assert!(zonal_temp_c(-90.0) < -25.0);
        assert_eq!(biome_belt(2.0), "Tropical rainforest");
        assert_eq!(biome_belt(23.0), "Hot desert / subtropical");
        assert_eq!(biome_belt(50.0), "Temperate forest");
        assert_eq!(biome_belt(-88.0), "Polar ice");
        // Monotonic cooling poleward.
        let mut prev = f64::MAX;
        for lat in (0..=90).step_by(5) {
            let t = zonal_temp_c(lat as f64);
            assert!(t <= prev + 0.01);
            prev = t;
        }
    }
}
