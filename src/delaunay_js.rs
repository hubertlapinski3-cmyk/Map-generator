//! Delaunay triangulation matching JS Delaunator 5.1.0 (the version
//! Azgaar bundles) triangle-for-triangle, including numbering.
//! Azgaar's saved pack-feature `vertices` are Delaunay triangle
//! ordinals; if our numbering differs, Azgaar draws outline spikes
//! where a vertex index lands on a far-away triangle. The Rust
//! `delaunator` crate flips cocircular quads differently, so this is
//! a direct port of the JS algorithm (ISC, Mapbox). orient2d/incircle are plain f64 (JS uses robust-predicates;
//! exact cocircular degeneracies can flip differently and
//! renumber triangles — golden-tested exact against ARE, scaffold
//! jitter makes exact degeneracies rare). Non-finite input -> empty.

pub struct Triangulation {
    pub triangles: Vec<usize>,
    pub halfedges: Vec<i64>, // -1 = hull
}

const EPSILON: f64 = 2.220446049250313e-16; // 2^-52

fn orient(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64) -> f64 {
    // JS orient2d sign convention: positive if c is left of a->b in
    // standard orientation; Delaunator checks < 0 / >= 0 as below.
    (by - ay) * (cx - ax) - (bx - ax) * (cy - ay)
}
fn dist(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let (dx, dy) = (ax - bx, ay - by);
    dx * dx + dy * dy
}
fn in_circle(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, px: f64, py: f64) -> bool {
    let (dx, dy) = (ax - px, ay - py);
    let (ex, ey) = (bx - px, by - py);
    let (fx, fy) = (cx - px, cy - py);
    let ap = dx * dx + dy * dy;
    let bp = ex * ex + ey * ey;
    let cp = fx * fx + fy * fy;
    dx * (ey * cp - bp * fy) - dy * (ex * cp - bp * fx) + ap * (ex * fy - ey * fx) < 0.0
}
fn circumradius(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64) -> f64 {
    let (dx, dy) = (bx - ax, by - ay);
    let (ex, ey) = (cx - ax, cy - ay);
    let bl = dx * dx + dy * dy;
    let cl = ex * ex + ey * ey;
    let d = 0.5 / (dx * ey - dy * ex);
    let x = (ey * bl - dy * cl) * d;
    let y = (dx * cl - ex * bl) * d;
    x * x + y * y
}
fn circumcenter(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64) -> (f64, f64) {
    let (dx, dy) = (bx - ax, by - ay);
    let (ex, ey) = (cx - ax, cy - ay);
    let bl = dx * dx + dy * dy;
    let cl = ex * ex + ey * ey;
    let d = 0.5 / (dx * ey - dy * ex);
    (ax + (ey * bl - dy * cl) * d, ay + (dx * cl - ex * bl) * d)
}
fn pseudo_angle(dx: f64, dy: f64) -> f64 {
    let p = dx / (dx.abs() + dy.abs());
    (if dy > 0.0 { 3.0 - p } else { 1.0 + p }) / 4.0
}
fn quicksort(ids: &mut [usize], dists: &[f64], left: isize, right: isize) {
    if right - left <= 20 {
        for i in (left + 1)..=right {
            let temp = ids[i as usize];
            let temp_dist = dists[temp];
            let mut j = i - 1;
            while j >= left && dists[ids[j as usize]] > temp_dist {
                ids[(j + 1) as usize] = ids[j as usize];
                j -= 1;
            }
            ids[(j + 1) as usize] = temp;
        }
    } else {
        let median = (left + right) >> 1;
        let mut i = left + 1;
        let mut j = right;
        ids.swap(median as usize, i as usize);
        if dists[ids[left as usize]] > dists[ids[right as usize]] {
            ids.swap(left as usize, right as usize);
        }
        if dists[ids[i as usize]] > dists[ids[right as usize]] {
            ids.swap(i as usize, right as usize);
        }
        if dists[ids[left as usize]] > dists[ids[i as usize]] {
            ids.swap(left as usize, i as usize);
        }
        let temp = ids[i as usize];
        let temp_dist = dists[temp];
        loop {
            loop { i += 1; if dists[ids[i as usize]] >= temp_dist { break; } }
            loop { j -= 1; if dists[ids[j as usize]] <= temp_dist { break; } }
            if j < i { break; }
            ids.swap(i as usize, j as usize);
        }
        ids[(left + 1) as usize] = ids[j as usize];
        ids[j as usize] = temp;
        if right - i + 1 >= j - left {
            quicksort(ids, dists, i, right);
            quicksort(ids, dists, left, j - 1);
        } else {
            quicksort(ids, dists, left, j - 1);
            quicksort(ids, dists, i, right);
        }
    }
}

struct Builder {
    coords: Vec<f64>,
    triangles: Vec<usize>,
    halfedges: Vec<i64>,
    triangles_len: usize,
    hull_prev: Vec<usize>,
    hull_next: Vec<usize>,
    hull_tri: Vec<i64>,
    hull_hash: Vec<i64>,
    hash_size: usize,
    cx: f64,
    cy: f64,
    hull_start: usize,
}
impl Builder {
    fn hash_key(&self, x: f64, y: f64) -> usize {
        (pseudo_angle(x - self.cx, y - self.cy) * self.hash_size as f64).floor() as usize
            % self.hash_size
    }
    fn link(&mut self, a: usize, b: i64) {
        self.halfedges[a] = b;
        if b != -1 { self.halfedges[b as usize] = a as i64; }
    }
    fn add_triangle(&mut self, i0: usize, i1: usize, i2: usize, a: i64, b: i64, c: i64) -> usize {
        let t = self.triangles_len;
        self.triangles[t] = i0;
        self.triangles[t + 1] = i1;
        self.triangles[t + 2] = i2;
        self.link(t, a);
        self.link(t + 1, b);
        self.link(t + 2, c);
        self.triangles_len += 3;
        t
    }
    fn legalize(&mut self, mut a: usize) -> usize {
        let mut stack = [0usize; 512];
        let mut i = 0usize;
        let mut ar = 0usize;
        loop {
            let b = self.halfedges[a];
            let a0 = a - a % 3;
            ar = a0 + (a + 2) % 3;
            if b == -1 {
                if i == 0 { break; }
                i -= 1; a = stack[i];
                continue;
            }
            let b = b as usize;
            let b0 = b - b % 3;
            let al = a0 + (a + 1) % 3;
            let bl = b0 + (b + 2) % 3;
            let p0 = self.triangles[ar];
            let pr = self.triangles[a];
            let pl = self.triangles[al];
            let p1 = self.triangles[bl];
            let c = &self.coords;
            let illegal = in_circle(
                c[2 * p0], c[2 * p0 + 1], c[2 * pr], c[2 * pr + 1],
                c[2 * pl], c[2 * pl + 1], c[2 * p1], c[2 * p1 + 1]);
            if illegal {
                self.triangles[a] = p1;
                self.triangles[b] = p0;
                let hbl = self.halfedges[bl];
                if hbl == -1 {
                    let mut e = self.hull_start;
                    loop {
                        if self.hull_tri[e] == bl as i64 {
                            self.hull_tri[e] = a as i64;
                            break;
                        }
                        e = self.hull_prev[e];
                        if e == self.hull_start { break; }
                    }
                }
                self.link(a, hbl);
                let har = self.halfedges[ar];
                self.link(b, har);
                self.link(ar, bl as i64);
                let br = b0 + (b + 1) % 3;
                if i < stack.len() { stack[i] = br; i += 1; }
            } else {
                if i == 0 { break; }
                i -= 1; a = stack[i];
            }
        }
        ar
    }
}

pub fn triangulate(points: &[(f64, f64)]) -> Triangulation {
    let n = points.len();
    let mut coords = Vec::with_capacity(n * 2);
    for &(x, y) in points { coords.push(x); coords.push(y); }
    if n < 3 || points.iter().any(|&(x, y)| !x.is_finite() || !y.is_finite()) {
        return Triangulation { triangles: vec![], halfedges: vec![] };
    }
    let max_triangles = (2 * n).saturating_sub(5);
    let hash_size = (n as f64).sqrt().ceil() as usize;
    let mut b = Builder {
        coords,
        triangles: vec![0; max_triangles * 3],
        halfedges: vec![-1; max_triangles * 3],
        triangles_len: 0,
        hull_prev: vec![0; n],
        hull_next: vec![0; n],
        hull_tri: vec![0; n],
        hull_hash: vec![-1; hash_size],
        hash_size,
        cx: 0.0, cy: 0.0, hull_start: 0,
    };
    let (mut min_x, mut min_y, mut max_x, mut max_y) =
        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut ids: Vec<usize> = (0..n).collect();
    for i in 0..n {
        let (x, y) = (b.coords[2 * i], b.coords[2 * i + 1]);
        min_x = min_x.min(x); min_y = min_y.min(y);
        max_x = max_x.max(x); max_y = max_y.max(y);
    }
    let (cx, cy) = ((min_x + max_x) / 2.0, (min_y + max_y) / 2.0);
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    let mut min_dist = f64::INFINITY;
    for i in 0..n {
        let d = dist(cx, cy, b.coords[2 * i], b.coords[2 * i + 1]);
        if d < min_dist { i0 = i; min_dist = d; }
    }
    let (i0x, i0y) = (b.coords[2 * i0], b.coords[2 * i0 + 1]);
    min_dist = f64::INFINITY;
    for i in 0..n {
        if i == i0 { continue; }
        let d = dist(i0x, i0y, b.coords[2 * i], b.coords[2 * i + 1]);
        if d < min_dist && d > 0.0 { i1 = i; min_dist = d; }
    }
    let (mut i1x, mut i1y) = (b.coords[2 * i1], b.coords[2 * i1 + 1]);
    let mut min_radius = f64::INFINITY;
    for i in 0..n {
        if i == i0 || i == i1 { continue; }
        let r = circumradius(i0x, i0y, i1x, i1y, b.coords[2 * i], b.coords[2 * i + 1]);
        if r < min_radius { i2 = i; min_radius = r; }
    }
    if !min_radius.is_finite() {
        return Triangulation { triangles: vec![], halfedges: vec![] };
    }
    let (mut i2x, mut i2y) = (b.coords[2 * i2], b.coords[2 * i2 + 1]);
    if orient(i0x, i0y, i1x, i1y, i2x, i2y) < 0.0 {
        std::mem::swap(&mut i1, &mut i2);
        std::mem::swap(&mut i1x, &mut i2x);
        std::mem::swap(&mut i1y, &mut i2y);
    }
    let center = circumcenter(i0x, i0y, i1x, i1y, i2x, i2y);
    b.cx = center.0; b.cy = center.1;
    let dists: Vec<f64> = (0..n)
        .map(|i| dist(b.coords[2 * i], b.coords[2 * i + 1], center.0, center.1)).collect();
    quicksort(&mut ids, &dists, 0, n as isize - 1);
    b.hull_start = i0;
    b.hull_next[i0] = i1; b.hull_prev[i2] = i1;
    b.hull_next[i1] = i2; b.hull_prev[i0] = i2;
    b.hull_next[i2] = i0; b.hull_prev[i1] = i0;
    b.hull_tri[i0] = 0; b.hull_tri[i1] = 1; b.hull_tri[i2] = 2;
    for (idx, x, y) in [(i0, i0x, i0y), (i1, i1x, i1y), (i2, i2x, i2y)] {
        let k = b.hash_key(x, y);
        b.hull_hash[k] = idx as i64;
    }
    b.add_triangle(i0, i1, i2, -1, -1, -1);
    let (mut xp, mut yp) = (0.0f64, 0.0f64);
    for k in 0..ids.len() {
        let i = ids[k];
        let (x, y) = (b.coords[2 * i], b.coords[2 * i + 1]);
        if k > 0 && (x - xp).abs() <= EPSILON && (y - yp).abs() <= EPSILON { continue; }
        xp = x; yp = y;
        if i == i0 || i == i1 || i == i2 { continue; }
        let mut start = 0i64;
        let key = b.hash_key(x, y);
        for j in 0..b.hash_size {
            start = b.hull_hash[(key + j) % b.hash_size];
            if start != -1 && start as usize != b.hull_next[start as usize] { break; }
        }
        if start == -1 { continue; }
        let start = b.hull_prev[start as usize];
        let mut e = start as i64;
        loop {
            let q = b.hull_next[e as usize];
            if orient(x, y, b.coords[2 * e as usize], b.coords[2 * e as usize + 1],
                      b.coords[2 * q], b.coords[2 * q + 1]) >= 0.0 {
                e = q as i64;
                if e as usize == start { e = -1; break; }
            } else { break; }
        }
        if e == -1 { continue; }
        let mut e = e as usize;
        let mut t = b.add_triangle(e, i, b.hull_next[e], -1, -1, b.hull_tri[e]);
        b.hull_tri[i] = b.legalize(t + 2) as i64;
        b.hull_tri[e] = t as i64;
        let mut n = b.hull_next[e];
        loop {
            let q = b.hull_next[n];
            if orient(x, y, b.coords[2 * n], b.coords[2 * n + 1],
                      b.coords[2 * q], b.coords[2 * q + 1]) >= 0.0 { break; }
            t = b.add_triangle(n, i, q, b.hull_tri[i], -1, b.hull_tri[n]);
            b.hull_tri[i] = b.legalize(t + 2) as i64;
            b.hull_next[n] = n;
            n = q;
        }
        if e == start {
            loop {
                let q = b.hull_prev[e];
                if orient(x, y, b.coords[2 * q], b.coords[2 * q + 1],
                          b.coords[2 * e], b.coords[2 * e + 1]) >= 0.0 { break; }
                t = b.add_triangle(q, i, e, -1, b.hull_tri[e], b.hull_tri[q]);
                b.legalize(t + 2);
                b.hull_tri[q] = t as i64;
                b.hull_next[e] = e;
                e = q;
            }
        }
        b.hull_start = e;
        b.hull_prev[i] = e;
        b.hull_next[e] = i;
        b.hull_prev[n] = i;
        b.hull_next[i] = n;
        let k1 = b.hash_key(x, y);
        b.hull_hash[k1] = i as i64;
        let k2 = b.hash_key(b.coords[2 * e], b.coords[2 * e + 1]);
        b.hull_hash[k2] = e as i64;
    }
    b.triangles.truncate(b.triangles_len);
    b.halfedges.truncate(b.triangles_len);
    Triangulation { triangles: b.triangles, halfedges: b.halfedges }
}
