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


// Pass 28: denser hand-traced outlines (still simplified, in
// the spirit of Natural Earth 1:110m public domain). Europe
// now traces Iberia/France/Denmark/Baltic/Scandinavia/Italy/
// Greece as one mainland plus the big islands; USA traces
// CONUS (Florida/Texas/Great Lakes/Maine/Long Island) plus
// Alaska/Hawaii; Africa traces the Horn/Gulf of Guinea bulge
// plus Madagascar. Recognisable at overlay size, not borders.
const EUROPE: &[(f64, f64)] = &[
    (-8.9,43.7),(-9.3,43.0),(-8.9,42.2),(-8.8,41.2),(-9.4,38.9),
    (-8.9,37.0),(-7.9,37.2),(-6.3,36.5),(-5.4,36.0),(-4.4,36.7),
    (-2.2,36.7),(-1.0,37.6),(-0.5,38.3),(-0.3,39.5),(0.7,40.6),
    (2.2,41.4),(3.2,42.4),(3.0,43.2),(4.1,43.5),(6.1,43.1),
    (7.3,43.6),(8.9,44.4),(10.3,44.0),(10.3,42.8),(11.2,42.4),
    (12.4,41.2),(13.6,41.2),(14.3,40.8),(15.0,40.6),(15.7,40.0),
    (16.1,39.4),(16.3,38.9),(15.7,38.1),(16.1,37.9),(16.3,38.2),
    (17.1,39.1),(17.2,40.4),(18.4,39.8),(18.5,40.1),(17.9,40.6),
    (16.9,41.1),(16.0,41.9),(14.2,42.5),(13.5,43.6),(12.2,44.4),
    (12.3,45.4),(13.6,45.6),(14.4,45.3),(15.2,44.1),(16.4,43.5),
    (18.1,42.6),(18.7,42.4),(19.4,41.3),(19.5,40.4),(19.9,39.7),
    (20.7,38.9),(21.7,38.2),(22.1,37.0),(22.4,36.4),(23.0,36.7),
    (23.7,37.9),(22.9,39.4),(22.9,40.6),(24.4,40.9),(25.9,40.8),
    (26.4,40.4),(28.9,41.2),(27.5,42.5),(27.9,43.2),(28.6,44.2),
    (29.7,45.3),(30.7,46.5),(31.9,46.6),(32.5,45.4),(33.5,44.6),
    (34.2,44.5),(36.6,45.3),(38.9,47.2),(44.0,48.0),(49.0,51.0),
    (52.0,55.0),(55.0,58.0),(58.0,62.0),(60.0,66.0),(66.0,69.0),
    (69.0,69.0),(60.0,69.5),(53.0,68.5),(45.0,68.2),(40.0,66.5),
    (35.0,64.5),(33.0,66.5),(32.0,69.5),(31.0,70.5),(25.0,71.0),
    (20.0,70.0),(18.0,69.5),(15.0,68.5),(13.0,67.3),(11.0,65.0),
    (8.0,63.5),(5.5,62.0),(5.0,60.4),(5.7,58.9),(7.9,58.2),
    (10.0,59.0),(10.7,59.9),(11.2,58.9),(11.9,57.7),(12.9,56.7),
    (13.0,55.6),(13.8,55.4),(15.6,56.2),(16.4,56.7),(16.2,58.6),
    (18.1,59.3),(17.1,60.7),(17.3,62.4),(20.3,63.8),(22.2,65.6),
    (24.1,65.8),(25.5,65.0),(21.6,63.1),(21.8,61.5),(22.3,60.4),
    (23.0,59.8),(24.9,60.2),(26.9,60.5),(28.7,60.7),(30.3,59.9),
    (28.2,59.4),(24.7,59.4),(24.5,58.4),(24.1,56.9),(21.0,56.5),
    (21.1,55.7),(20.5,54.7),(18.7,54.4),(15.6,54.2),(14.6,53.9),
    (12.1,54.1),(10.8,53.9),(10.1,54.3),(9.5,54.8),(9.5,55.5),
    (10.2,56.2),(10.6,57.7),(8.2,56.7),(8.4,55.5),(9.9,53.5),
    (8.7,53.9),(8.1,53.5),(7.2,53.4),(6.6,53.4),(5.8,53.2),
    (4.8,52.9),(4.9,52.4),(4.5,51.9),(2.9,51.2),(2.4,51.0),
    (1.6,50.9),(1.6,50.7),(1.1,49.9),(0.1,49.5),(-1.6,49.7),
    (-2.0,48.6),(-4.5,48.4),(-4.1,48.0),(-3.4,47.7),(-2.2,47.3),
    (-1.2,46.2),(-1.2,45.6),(-1.6,43.5),(-2.0,43.3),(-3.0,43.4),
    (-3.8,43.5),(-5.7,43.5),(-8.9,43.7),
];
const ICELAND: &[(f64, f64)] = &[
    (-22.5,64.0),(-21.0,64.4),(-18.5,63.5),(-15.0,63.4),
    (-14.0,64.4),(-13.7,65.3),(-15.0,66.4),(-18.0,66.5),
    (-20.5,65.8),(-22.0,65.5),(-23.5,65.5),(-24.5,65.6),
    (-22.7,64.9),(-22.5,64.0),
];
const SICILY: &[(f64, f64)] = &[
    (12.5,37.8),(13.4,38.2),(15.1,38.2),(15.7,37.9),
    (15.1,36.7),(14.2,36.8),(12.9,37.5),(12.5,37.8),
];
const SARDINIA: &[(f64, f64)] = &[
    (8.2,40.9),(9.1,41.2),(9.7,41.2),(9.8,40.0),
    (9.5,39.2),(8.9,38.9),(8.4,39.0),(8.2,40.9),
];
const CORSICA: &[(f64, f64)] = &[
    (8.6,41.4),(9.0,41.4),(9.6,42.1),(9.5,43.0),
    (9.0,42.8),(8.6,42.2),(8.6,41.4),
];
const USA: &[(f64, f64)] = &[
    (-122.7,48.4),(-124.7,48.4),(-124.0,47.0),(-123.9,46.2),
    (-124.1,44.6),(-124.2,43.3),(-124.2,41.8),(-124.2,40.8),
    (-123.8,39.3),(-122.5,37.8),(-121.9,36.6),(-120.9,35.2),
    (-119.8,34.4),(-118.4,33.7),(-117.2,32.5),(-114.8,32.5),
    (-111.0,31.3),(-108.2,31.8),(-106.5,31.8),(-104.9,29.3),
    (-102.0,29.8),(-100.9,29.3),(-99.5,27.5),(-97.2,25.9),
    (-97.2,27.8),(-94.8,29.3),(-93.9,29.7),(-93.3,29.7),
    (-89.4,29.2),(-88.9,30.4),(-88.0,30.2),(-87.2,30.4),
    (-85.8,29.7),(-84.3,30.0),(-82.9,29.1),(-82.7,27.9),
    (-82.0,26.6),(-81.1,25.9),(-80.4,25.1),(-80.1,25.8),
    (-80.0,26.7),(-80.6,28.4),(-81.0,29.2),(-81.4,30.4),
    (-81.1,32.0),(-79.9,32.8),(-78.7,33.7),(-77.9,34.2),
    (-75.7,35.2),(-76.0,36.9),(-75.9,38.4),(-75.1,38.3),
    (-74.4,39.4),(-74.0,40.5),(-73.9,40.6),(-71.9,41.1),
    (-72.0,40.8),(-71.4,41.7),(-70.0,42.0),(-70.8,42.4),
    (-70.8,43.1),(-70.2,43.7),(-68.8,44.3),(-67.0,44.9),
    (-67.8,47.1),(-69.2,47.5),(-71.5,45.0),(-73.3,45.0),
    (-74.9,45.0),(-76.5,43.6),(-77.6,43.3),(-78.9,42.9),
    (-80.1,42.3),(-81.7,41.5),(-83.5,41.7),(-83.1,42.3),
    (-82.4,43.0),(-83.9,43.9),(-84.6,45.8),(-85.6,44.8),
    (-86.2,43.1),(-86.5,42.1),(-87.6,41.7),(-87.9,43.0),
    (-87.0,44.5),(-87.1,45.7),(-85.0,46.9),(-87.4,46.5),
    (-92.1,46.8),(-89.6,48.0),(-94.6,48.7),
    (-95.2,49.4),(-97.2,49.0),(-104.0,49.0),(-110.0,49.0),
    (-116.0,49.0),(-122.7,49.0),(-122.7,48.4),
];
const ALASKA: &[(f64, f64)] = &[
    (-131.6,55.3),(-139.7,59.5),(-145.8,60.5),
    (-149.4,60.1),(-151.5,59.6),(-153.0,58.5),(-158.0,56.5),
    (-162.0,55.2),(-165.0,54.8),(-162.0,58.8),(-158.5,58.7),
    (-163.0,61.8),(-165.4,64.5),(-162.6,66.9),(-166.8,68.3),
    (-156.8,71.3),(-148.7,70.3),(-143.6,70.1),(-141.0,69.6),
    (-141.0,64.0),(-141.0,60.0),(-137.0,58.5),(-134.5,59.0),
    (-133.5,57.5),(-131.0,56.0),(-131.6,55.3),
];
const HAWAII: &[(f64, f64)] = &[
    (-155.8,19.6),(-155.0,19.9),(-154.8,19.5),
    (-155.5,18.9),(-156.0,19.3),(-155.8,19.6),
];
const AFRICA: &[(f64, f64)] = &[
    (-5.9,35.8),(-2.2,35.1),(0.6,35.8),(3.0,36.8),(6.5,37.0),
    (8.6,36.9),(10.2,37.2),(11.0,33.9),(13.2,32.9),(15.1,32.4),
    (19.9,30.4),(22.0,33.0),(25.0,32.0),(29.9,31.2),(32.3,31.2),
    (34.2,27.7),(35.5,23.9),(36.9,22.0),(38.5,20.0),(39.5,15.6),
    (41.5,14.0),(43.3,11.8),(46.0,11.0),(48.5,11.3),(51.4,11.8),
    (51.0,10.4),(48.0,5.0),(46.0,1.5),(42.0,-2.0),(40.5,-6.0),
    (39.3,-10.5),(40.6,-15.5),(38.0,-18.0),(36.0,-20.0),
    (35.5,-23.9),(33.0,-26.0),(32.6,-28.9),(30.0,-31.5),
    (27.0,-33.5),(20.0,-34.8),(18.4,-34.4),(17.9,-32.5),
    (16.5,-28.6),(14.5,-22.6),(12.0,-18.0),(13.4,-12.5),
    (13.0,-9.0),(12.2,-6.0),(9.3,-0.5),(9.6,3.9),(8.5,4.6),
    (6.0,4.4),(3.4,6.4),(1.2,6.3),(-1.0,5.1),(-4.0,5.2),
    (-7.5,4.4),(-11.4,6.9),(-13.2,7.9),(-15.5,11.0),
    (-17.4,14.7),(-16.5,16.5),(-17.0,20.8),(-16.0,23.7),
    (-14.8,26.1),(-13.0,27.7),(-10.0,29.4),(-9.7,31.4),
    (-8.9,33.2),(-6.8,34.8),(-5.9,35.8),
];
const MADAGASCAR: &[(f64, f64)] = &[
    (43.3,-16.3),(44.4,-16.2),(47.0,-14.5),(49.3,-12.5),
    (50.3,-14.0),(49.7,-16.5),(48.0,-20.0),(47.0,-24.0),
    (45.2,-25.6),(44.0,-23.5),(43.3,-21.5),(43.3,-16.3),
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
    (-5.7,50.1),(-4.2,50.3),(-3.5,50.7),(-1.8,50.7),(-1.0,50.8),
    (0.9,50.8),(1.4,51.2),(1.4,51.4),(1.7,52.6),(0.5,53.5),
    (-0.1,54.5),(-1.2,54.9),(-1.6,55.8),(-2.0,56.5),(-2.2,57.7),
    (-4.0,58.5),(-5.1,58.6),(-5.7,57.1),(-5.1,56.4),(-4.7,55.3),
    (-4.8,54.4),(-3.1,53.9),(-3.0,53.3),(-4.6,53.4),(-4.5,52.9),
    (-4.1,52.4),(-5.3,51.9),(-3.9,51.6),(-3.2,51.4),(-2.9,51.3),
    (-3.5,51.2),(-4.2,51.1),(-4.6,50.8),(-5.7,50.1),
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


// Pass 32: country-scale comparisons (Hubert is Belgian —
// Belgium first). Same hand-simplified Natural-Earth spirit;
// metropolitan/mainland extents where overseas territories
// would wreck the fit, labelled as such in the name.
const BELGIUM: &[(f64, f64)] = &[
    (2.55,51.35),(3.35,51.35),(3.80,51.25),(4.20,51.35),
    (4.90,51.30),(5.10,51.40),(5.70,51.25),(6.00,51.05),
    (6.30,50.90),(5.95,50.75),(6.05,50.50),(5.90,50.20),
    (5.85,49.95),(5.70,49.75),(5.80,49.58),(5.50,49.68),
    (5.20,49.80),(4.90,49.90),(4.70,50.00),(4.40,49.98),
    (4.05,50.08),(3.75,50.30),(3.35,50.42),(3.00,50.70),
    (2.65,50.95),(2.55,51.35),
];
const FRANCE: &[(f64, f64)] = &[
    (2.40,51.05),(1.60,50.95),(1.60,50.75),(1.10,49.95),
    (0.10,49.50),(-1.60,49.70),(-4.50,48.40),(-3.40,47.70),
    (-1.60,47.25),(-1.15,46.15),(-1.15,44.70),(-1.55,43.50),
    (-1.80,43.35),(-0.50,42.80),(0.70,42.60),(1.80,42.45),
    (3.15,42.45),(3.10,43.25),(4.10,43.55),(5.40,43.30),
    (7.30,43.60),(7.55,43.80),(6.80,44.20),(6.90,45.10),
    (6.80,45.85),(6.10,46.40),(6.80,46.70),(7.00,47.60),
    (7.60,48.00),(7.75,48.60),(8.20,49.00),(6.90,49.10),
    (6.10,49.55),(5.90,49.95),(4.80,49.95),(4.20,49.95),
    (3.90,50.10),(3.20,50.45),(2.55,51.00),(2.40,51.05),
];
const GERMANY: &[(f64, f64)] = &[
    (7.20,53.35),(8.70,53.90),(8.90,54.60),(9.50,54.85),
    (10.10,54.35),(10.80,53.95),(12.10,54.15),(13.60,54.45),
    (14.20,53.95),(14.40,53.40),(14.00,52.40),(14.70,51.80),
    (15.00,51.15),(14.40,50.85),(13.40,50.70),(12.50,50.30),
    (12.10,49.90),(13.00,49.00),(13.45,48.57),(12.90,47.80),
    (12.00,47.65),(11.00,47.55),(10.45,47.55),(9.70,47.65),
    (8.55,47.70),(7.85,48.00),(8.20,49.00),(7.00,49.20),
    (6.55,49.60),(6.10,49.85),(6.15,50.20),(6.40,50.75),
    (6.00,51.15),(5.70,51.35),(6.00,51.80),(6.20,52.20),
    (6.85,52.40),(7.05,52.65),(7.20,53.35),
];
const SPAIN: &[(f64, f64)] = &[
    (-9.30,43.00),(-8.90,43.70),(-7.00,43.75),(-5.70,43.55),
    (-3.80,43.50),(-1.80,43.35),(-1.55,43.00),(-0.70,42.70),
    (0.70,42.60),(1.80,42.45),(3.15,42.45),(3.20,41.80),
    (2.20,41.40),(1.25,41.10),(0.30,40.00),(-0.30,39.50),
    (-0.50,38.30),(-0.70,37.90),(-2.20,36.75),(-4.40,36.70),
    (-5.35,36.00),(-6.30,36.50),(-6.95,37.20),(-7.40,37.20),
    (-7.00,38.00),(-7.20,39.00),(-6.90,39.80),(-7.00,40.80),
    (-6.80,41.90),(-8.20,41.90),(-8.90,42.20),(-9.30,43.00),
];
const MALLORCA: &[(f64, f64)] = &[
    (2.35,39.55),(3.45,39.95),(3.35,39.35),(2.65,39.30),(2.35,39.55),
];
const IBIZA: &[(f64, f64)] = &[
    (1.15,39.10),(1.65,39.15),(1.55,38.80),(1.20,38.85),(1.15,39.10),
];
const MENORCA: &[(f64, f64)] = &[
    (3.80,40.05),(4.30,40.10),(4.25,39.85),(3.85,39.90),(3.80,40.05),
];
const ITALY: &[(f64, f64)] = &[
    (13.60,45.65),(12.35,45.45),(12.20,44.40),(13.50,43.60),
    (14.20,42.45),(16.90,41.10),(18.50,40.15),(17.90,40.00),
    (17.20,40.45),(16.90,39.90),(16.30,39.00),(16.60,38.90),
    (15.65,38.00),(15.70,39.40),(15.00,40.05),(14.25,40.85),
    (12.35,41.75),(10.90,42.45),(10.30,43.55),(8.95,44.40),
    (7.55,43.80),(6.80,44.20),(6.90,45.10),(7.05,45.85),
    (7.90,46.00),(9.00,46.25),(10.45,46.75),(11.45,47.00),
    (12.45,46.75),(13.00,46.60),(13.60,45.65),
];
const HOKKAIDO: &[(f64, f64)] = &[
    (140.35,42.60),(141.30,42.60),(142.00,42.00),(143.20,42.00),
    (144.40,43.00),(145.60,43.90),(144.20,44.05),(143.80,43.90),
    (142.00,45.40),(141.90,45.40),(141.70,44.00),(140.40,43.30),
    (140.35,42.60),
];
const HONSHU: &[(f64, f64)] = &[
    (130.95,33.95),(131.70,34.20),(132.50,34.30),(133.80,34.60),
    (135.00,34.60),(135.75,33.95),(136.90,34.65),(137.40,34.70),
    (138.40,34.70),(139.00,34.65),(139.75,35.15),(140.35,35.00),
    (140.40,36.80),(141.00,38.30),(141.50,39.90),(141.40,41.30),
    (140.90,41.25),(140.40,40.90),(139.80,40.00),(140.00,39.30),
    (139.10,37.90),(138.20,37.30),(137.00,37.30),(136.90,36.80),
    (136.10,35.70),(135.80,35.50),(134.30,35.60),(133.30,35.50),
    (132.00,35.45),(131.00,34.70),(130.95,33.95),
];
const SHIKOKU: &[(f64, f64)] = &[
    (134.70,33.45),(134.20,33.85),(133.60,33.40),(132.90,33.45),
    (132.00,33.90),(132.80,34.15),(134.20,34.15),(134.70,34.00),
    (134.70,33.45),
];
const KYUSHU: &[(f64, f64)] = &[
    (130.20,31.00),(130.65,31.25),(131.10,32.00),(131.70,32.80),
    (132.00,33.60),(130.95,33.95),(130.40,33.90),(129.70,32.80),
    (130.20,32.40),(130.20,31.60),(130.20,31.00),
];
const CHINA: &[(f64, f64)] = &[
    (121.70,38.90),(122.20,40.90),(124.40,40.10),(126.00,41.20),
    (128.20,42.30),(130.65,42.30),(132.00,43.30),(134.80,45.50),
    (135.10,48.40),(127.50,50.00),(121.80,53.30),(119.90,52.50),
    (116.70,49.90),(111.00,47.80),(106.50,46.60),(101.00,45.50),
    (96.50,43.50),(90.50,43.00),(85.00,46.00),(82.70,48.50),
    (80.30,45.20),(74.90,42.30),(73.80,39.50),(74.50,37.00),
    (78.90,35.50),(79.70,32.50),(80.30,30.70),(85.00,28.00),
    (88.10,27.90),(92.00,27.80),(95.00,29.30),(97.60,28.20),
    (98.70,25.00),(99.20,22.00),(101.00,21.50),(106.80,21.50),
    (108.10,21.60),(110.10,20.90),(111.80,21.70),(113.60,22.10),
    (116.70,23.30),(118.10,24.60),(119.70,26.00),(121.50,28.30),
    (121.90,29.90),(120.90,32.00),(119.30,34.80),(122.50,37.40),
    (120.90,37.60),(119.00,38.90),(121.70,38.90),
];
const HAINAN: &[(f64, f64)] = &[
    (108.70,19.10),(109.60,20.05),(110.70,20.00),(110.50,18.30),
    (109.00,18.20),(108.70,19.10),
];
const BRAZIL: &[(f64, f64)] = &[
    (-51.80,4.25),(-52.00,2.00),(-50.00,0.00),(-44.40,-2.50),
    (-35.00,-7.90),(-34.80,-8.00),(-38.50,-13.00),(-39.30,-17.50),
    (-40.50,-21.30),(-45.50,-23.80),(-48.60,-26.00),(-52.20,-32.20),
    (-53.40,-33.70),(-57.60,-30.20),(-57.50,-27.50),(-58.60,-25.50),
    (-57.80,-22.50),(-58.20,-20.00),(-62.50,-17.50),(-65.30,-14.50),
    (-69.60,-10.90),(-73.90,-7.30),(-73.80,-4.20),(-70.00,-4.20),
    (-66.90,0.20),(-63.40,2.20),(-60.70,5.20),(-59.80,8.50),
    (-55.00,5.00),(-52.50,4.50),(-51.80,4.25),
];

pub const REGIONS: &[Region] = &[
    Region { name: "Europe", slug: "europe", area_km2: 10_180_000.0,
        centre: (15.0, 50.0), polys: &[EUROPE, BRITAIN, IRELAND, ICELAND, SICILY, SARDINIA, CORSICA] },
    Region { name: "United States", slug: "usa", area_km2: 9_834_000.0,
        centre: (-98.0, 39.0), polys: &[USA, ALASKA, HAWAII] },
    Region { name: "Africa", slug: "africa", area_km2: 30_370_000.0,
        centre: (20.0, 5.0), polys: &[AFRICA, MADAGASCAR] },
    Region { name: "South America", slug: "south-america", area_km2: 17_840_000.0,
        centre: (-60.0, -15.0), polys: &[SOUTH_AMERICA] },
    Region { name: "Australia", slug: "australia", area_km2: 7_692_000.0,
        centre: (134.0, -25.0), polys: &[AUSTRALIA] },
    Region { name: "Greenland", slug: "greenland", area_km2: 2_166_000.0,
        centre: (-40.0, 72.0), polys: &[GREENLAND] },
    Region { name: "United Kingdom + Ireland", slug: "uk", area_km2: 316_000.0,
        centre: (-3.0, 54.0), polys: &[BRITAIN, IRELAND] },
    Region { name: "Belgium", slug: "belgium", area_km2: 30_528.0,
        centre: (4.5, 50.5), polys: &[BELGIUM] },
    Region { name: "France (metropolitan)", slug: "france", area_km2: 551_695.0,
        centre: (2.5, 46.6), polys: &[FRANCE, CORSICA] },
    Region { name: "Germany", slug: "germany", area_km2: 357_588.0,
        centre: (10.4, 51.1), polys: &[GERMANY] },
    Region { name: "Spain (mainland + Balearics)", slug: "spain", area_km2: 498_500.0,
        centre: (-3.6, 40.2), polys: &[SPAIN, MALLORCA, IBIZA, MENORCA] },
    Region { name: "Italy", slug: "italy", area_km2: 301_340.0,
        centre: (12.8, 42.8), polys: &[ITALY, SICILY, SARDINIA] },
    Region { name: "Japan", slug: "japan", area_km2: 377_975.0,
        centre: (138.3, 36.2), polys: &[HONSHU, HOKKAIDO, KYUSHU, SHIKOKU] },
    Region { name: "China (mainland)", slug: "china", area_km2: 9_560_000.0,
        centre: (104.0, 35.0), polys: &[CHINA, HAINAN] },
    Region { name: "Brazil", slug: "brazil", area_km2: 8_514_877.0,
        centre: (-52.0, -10.0), polys: &[BRAZIL] },
    Region { name: "India", slug: "india", area_km2: 3_287_000.0,
        centre: (79.0, 22.0), polys: &[INDIA] },
];

pub fn region(slug: &str) -> Option<&'static Region> {
    REGIONS.iter().find(|r| r.slug == slug)
}

/// Project a region to km offsets from its centre (x east,
/// y north) with Lambert azimuthal EQUAL-AREA (pass 28 critic:
/// equirectangular stretched Scandinavia/Alaska ~2x east-west
/// and squashed Iberia/Florida, so shapes were unrecognisable
/// and only the centre parallel was true scale). Equal-area is
/// the property a size comparison needs: drawn area = real
/// area everywhere; distances are true near the centre.
pub fn region_km(r: &Region) -> Vec<Vec<(f64, f64)>> {
    let (lon0, lat0) = (r.centre.0.to_radians(), r.centre.1.to_radians());
    const R: f64 = 6371.0;
    r.polys.iter().map(|poly| poly.iter().map(|&(lon, lat)| {
        let (lon, lat) = (lon.to_radians(), lat.to_radians());
        let dl = lon - lon0;
        let denom = 1.0 + lat0.sin() * lat.sin()
            + lat0.cos() * lat.cos() * dl.cos();
        let k = (2.0 / denom.max(1e-9)).sqrt();
        (R * k * lat.cos() * dl.sin(),
         R * k * (lat0.cos() * lat.sin() - lat0.sin() * lat.cos() * dl.cos()))
    }).collect()).collect()
}

/// Bbox in km of all non-inset polygons (pass 30: largest-only
/// cropped Ireland out of "UK + Ireland"): (min_x, min_y,
/// max_x, max_y), y north. Fit/drag/label share this.
pub fn region_bbox_km(r: &Region) -> (f64, f64, f64, f64) {
    let polys = region_km(r);
    let inset = inset_range(r);
    let main: Vec<&(f64, f64)> = polys.iter().enumerate()
        .filter(|(i, _)| !inset.contains(i))
        .flat_map(|(_, p)| p.iter()).collect();
    let main = if main.is_empty() { None } else { Some(main) };
    let (mut x0, mut y0, mut x1, mut y1) =
        (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    if let Some(poly) = main {
        for &(x, y) in poly {
            x0 = x0.min(x); y0 = y0.min(y);
            x1 = x1.max(x); y1 = y1.max(y);
        }
    }
    (x0, y0, x1, y1)
}

/// Cached triangulated km outlines (pass 28): ear-clipping a
/// 150-point Europe every GUI frame was wasteful; compute once
/// per region, transform points per frame.
pub fn region_tris(r: &Region)
    -> &'static Vec<(Vec<(f64, f64)>, Vec<[usize; 3]>)>
{
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static CACHE: OnceLock<HashMap<&'static str,
        Vec<(Vec<(f64, f64)>, Vec<[usize; 3]>)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| REGIONS.iter().map(|r| {
        (r.slug, region_km(r).into_iter()
            .map(|poly| { let t = triangulate(&poly); (poly, t) })
            .collect())
    }).collect());
    &cache[r.slug]
}

pub fn region_extent_km(r: &Region) -> (f64, f64) {
    // Non-inset polygons: USA extent = CONUS (Alaska/Hawaii are
    // the corner inset); UK extent includes Ireland.
    let polys = region_km(r);
    let inset = inset_range(r);
    let polys: Vec<_> = polys.into_iter().enumerate()
        .filter(|(i, _)| !inset.contains(i)).map(|(_, p)| p).collect();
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

/// Unified climate anchors (pass 30): the situate panel, globe
/// zones and climate presets all read this one zonal table.
/// Presets set the map's equator/pole settings to these values
/// so the temperature the panel promises is the temperature
/// set_world actually applies (previously panel said equator
/// ~26°C while the Azgaar-anchor formula applied 39°C).
pub const ZONAL_EQUATOR_C: f64 = 26.0;
pub const ZONAL_POLE_C: f64 = -30.0;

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

/// Sea-level temperature for a map whose climate settings carry
/// its own equator/pole anchors (Azgaar fields), using the SAME
/// zonal shape as the panel: shape(|lat|) is the table's
/// normalised cooling, rescaled between the map's anchors.
/// With anchors 26/-30 this equals zonal_temp_c exactly.
pub fn sea_level_temp_c(lat: f64, equator: f64, north_pole: f64, south_pole: f64) -> f64 {
    let pole = if lat >= 0.0 { north_pole } else { south_pole };
    let shape = (ZONAL_EQUATOR_C - zonal_temp_c(lat))
        / (ZONAL_EQUATOR_C - ZONAL_POLE_C);
    equator + (pole - equator) * shape
}

/// Polygons drawn as a corner inset instead of at their true
/// far-away position (pass 30): Alaska/Hawaii sat thousands of
/// km northwest/southwest of CONUS, so the fit either shrank
/// CONUS or left them off-screen. Classic atlas inset, labelled
/// with its scale factor when shrunk.
pub fn inset_range(r: &Region) -> std::ops::Range<usize> {
    if r.slug == "usa" { 1..r.polys.len() } else { r.polys.len()..r.polys.len() }
}

/// Inset polygons projected around their OWN centre (pass 30:
/// Alaska through the CONUS-centred projection was stretched
/// beyond recognition). Same equal-area formula, local centre.
pub fn inset_km(r: &Region) -> Vec<Vec<(f64, f64)>> {
    const R: f64 = 6371.0;
    inset_range(r).map(|pi| {
        let poly = r.polys[pi];
        let (lon0, lat0) = (poly.iter().map(|p| p.0).sum::<f64>() / poly.len() as f64,
                            poly.iter().map(|p| p.1).sum::<f64>() / poly.len() as f64);
        let (lon0, lat0) = (lon0.to_radians(), lat0.to_radians());
        poly.iter().map(|&(lon, lat)| {
            let (lon, lat) = (lon.to_radians(), lat.to_radians());
            let dl = lon - lon0;
            let denom = 1.0 + lat0.sin() * lat.sin()
                + lat0.cos() * lat.cos() * dl.cos();
            let k = (2.0 / denom.max(1e-9)).sqrt();
            (R * k * lat.cos() * dl.sin(),
             R * k * (lat0.cos() * lat.sin() - lat0.sin() * lat.cos() * dl.cos()))
        }).collect()
    }).collect()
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
        assert!(w > 700.0 && w < 1400.0 && h > 700.0 && h < 1300.0, "{w}x{h}"); // Britain + Ireland
        // Pass 28 fidelity: dense outlines + polygon area in
        // the right ballpark (equirectangular shoelace).
        for (slug, min_pts) in [("europe", 140), ("usa", 90), ("africa", 60),
            ("belgium", 20), ("france", 30), ("germany", 30), ("spain", 25),
            ("italy", 25), ("japan", 40), ("china", 40), ("brazil", 25)] {
            let r = region(slug).unwrap();
            let pts: usize = r.polys.iter().map(|p| p.len()).sum();
            assert!(pts >= min_pts, "{slug} only {pts} points");
            let area: f64 = region_km(r).iter().map(|poly| {
                let a: f64 = (0..poly.len()).map(|i| {
                    let (x0, y0) = poly[i];
                    let (x1, y1) = poly[(i + 1) % poly.len()];
                    x0 * y1 - x1 * y0
                }).sum();
                a.abs() / 2.0
            }).sum();
            let tol = if ["belgium","france","germany","spain","italy",
                "japan","china","brazil"].contains(&slug) { 0.14 } else { 0.22 };
            assert!(area > r.area_km2 * (1.0 - tol) && area < r.area_km2 * (1.0 + tol),
                "{slug} polygon area {area:.0} vs known {:.0}", r.area_km2);
        }
        // Landmarks: inside/outside in projected km space.
        let inside = |slug: &str, lon: f64, lat: f64| {
            let r = region(slug).unwrap();
            // Project the point the same way (single-point poly
            // trick via a temp region is overkill: reuse LAEA
            // by projecting through region_km on a fake poly
            // is not possible, so replicate formula via bbox
            // centre region with polys swapped is avoided —
            // use point-in-polygon on lon/lat directly, which
            // is projection-invariant for these landmarks).
            let _ = r;
            r.polys.iter().any(|poly| {
                let mut c = false;
                let mut j = poly.len() - 1;
                for i in 0..poly.len() {
                    let (xi, yi) = poly[i];
                    let (xj, yj) = poly[j];
                    if (yi > lat) != (yj > lat)
                        && lon < (xj - xi) * (lat - yi) / (yj - yi) + xi { c = !c; }
                    j = i;
                }
                c
            })
        };
        assert!(inside("europe", 2.35, 48.85), "Paris in Europe");
        assert!(inside("europe", -0.12, 51.5), "London in Europe");
        assert!(!inside("europe", 18.0, 56.5), "Baltic Sea out");
        assert!(inside("usa", -80.19, 25.76), "Miami in USA");
        assert!(inside("usa", -134.4, 58.3), "Juneau in USA");
        assert!(!inside("usa", -87.0, 44.0), "Lake Michigan out");
        assert!(inside("africa", 47.0, -19.0), "Madagascar in Africa");
        // Pass 32 country landmarks (capitals in, neighbours out).
        assert!(inside("belgium", 4.35, 50.85), "Brussels in Belgium");
        assert!(!inside("belgium", 4.90, 52.37), "Amsterdam out of Belgium");
        assert!(inside("france", 2.35, 48.85), "Paris in France");
        assert!(!inside("france", 4.35, 50.85), "Brussels out of France");
        assert!(inside("germany", 13.40, 52.52), "Berlin in Germany");
        assert!(!inside("germany", 14.44, 50.07), "Prague out of Germany");
        assert!(inside("spain", -3.70, 40.42), "Madrid in Spain");
        assert!(!inside("spain", -9.14, 38.72), "Lisbon out of Spain");
        assert!(inside("italy", 12.50, 41.90), "Rome in Italy");
        assert!(!inside("italy", 14.44, 50.07), "Prague out of Italy");
        assert!(inside("japan", 139.69, 35.69), "Tokyo in Japan");
        assert!(inside("japan", 141.35, 43.06), "Sapporo in Japan");
        assert!(!inside("japan", 127.00, 37.50), "Seoul out of Japan");
        assert!(inside("china", 116.40, 39.90), "Beijing in China");
        assert!(!inside("china", 106.92, 47.92), "Ulaanbaatar out of China");
        assert!(inside("brazil", -47.88, -15.79), "Brasilia in Brazil");
        assert!(!inside("brazil", -58.44, -34.61), "Buenos Aires out of Brazil");
        // Belgium is far smaller than ARE's frame; Brazil dwarfs it.
        let (bw, bh) = region_extent_km(region("belgium").unwrap());
        assert!(bw > 250.0 && bw < 400.0 && bh > 150.0 && bh < 300.0, "Belgium {bw}x{bh}");
        let (bw, bh) = region_extent_km(region("brazil").unwrap());
        assert!(bw > 3500.0 && bh > 3500.0, "Brazil {bw}x{bh}");
        assert!(!inside("africa", 43.0, -12.0), "Mozambique Channel out");
        // No self-intersections in the three headline outlines.
        for slug in ["europe", "usa", "africa", "belgium", "france", "germany",
            "spain", "italy", "japan", "china", "brazil"] {
            for poly in region(slug).unwrap().polys {
                let seg = |a: (f64,f64), b: (f64,f64), c: (f64,f64), d: (f64,f64)| {
                    let cr = |p: (f64,f64), q: (f64,f64), r: (f64,f64)|
                        (q.0-p.0)*(r.1-p.1) - (q.1-p.1)*(r.0-p.0);
                    cr(a,b,c) * cr(a,b,d) < 0.0 && cr(c,d,a) * cr(c,d,b) < 0.0
                };
                let n = poly.len() - 1; // closing point duplicates first
                for i in 0..n {
                    for j in (i + 2)..n {
                        if i == 0 && j == n - 1 { continue; }
                        assert!(!seg(poly[i], poly[i+1], poly[j], poly[j+1]),
                            "{slug} self-intersects at {i}/{j}");
                    }
                }
            }
        }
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
        // Unified temps: preset anchors reproduce the panel.
        for lat in [-90.0, -46.0, 0.0, 23.0, 50.0, 90.0] {
            let t = sea_level_temp_c(lat, ZONAL_EQUATOR_C, ZONAL_POLE_C, ZONAL_POLE_C);
            assert!((t - zonal_temp_c(lat)).abs() < 1e-9, "{lat}: {t}");
        }
        // Azgaar anchors (ARE 39/-20/-17) still hit their poles.
        assert!((sea_level_temp_c(0.0, 39.0, -20.0, -17.0) - 39.0).abs() < 1e-9);
        assert!((sea_level_temp_c(90.0, 39.0, -20.0, -17.0) + 20.0).abs() < 1e-9);
        assert!((sea_level_temp_c(-90.0, 39.0, -20.0, -17.0) + 17.0).abs() < 1e-9);
        // Alaska/Hawaii are inset, CONUS is not.
        let usa = region("usa").unwrap();
        assert_eq!(inset_range(usa), 1..3);
        assert!(inset_range(region("europe").unwrap()).is_empty());
        // Monotonic cooling poleward.
        let mut prev = f64::MAX;
        for lat in (0..=90).step_by(5) {
            let t = zonal_temp_c(lat as f64);
            assert!(t <= prev + 0.01);
            prev = t;
        }
    }
}
