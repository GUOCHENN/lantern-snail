//! The geometry kit: every part is real geometry, kept with its node and its material.
use crate::math::*;

/// One separate piece: vertices, faces of `k` corners, and texture coordinates per corner.
pub struct Part {
    pub node: &'static str,
    pub mat: &'static str,
    pub v: Vec<V3>,
    pub f: Vec<u32>,
    pub k: usize,
    pub uv: Option<Vec<[f64; 2]>>,
    pub smooth: bool,
}
/// Points in rows: `i` along, `j` around.
#[derive(Clone)]
pub struct Grid { pub a: usize, pub b: usize, pub p: Vec<V3> }
impl Grid {
    pub fn new(a: usize, b: usize, mut f: impl FnMut(usize, usize) -> V3) -> Self {
        Grid { a, b, p: (0..a * b).map(|n| f(n / b, n % b)).collect() }
    }
    pub fn rows(r: Vec<Vec<V3>>) -> Self { Grid { a: r.len(), b: r[0].len(), p: r.concat() } }
    pub fn at(&self, i: usize, j: usize) -> V3 { self.p[i % self.a * self.b + j % self.b] }
    pub fn row(&self, i: usize) -> &[V3] { &self.p[i * self.b..(i + 1) * self.b] }
    pub fn column(&self, j: usize) -> Vec<V3> { (0..self.a).map(|i| self.at(i, j)).collect() }
    pub fn flipped(self) -> Self { Grid::rows((0..self.a).rev().map(|i| self.row(i).to_vec()).collect()) }
    /// This sheet, then the other one back to front: together they close into a slab.
    pub fn and_back(self, o: Grid) -> Self {
        let back = o.flipped();
        Grid { a: self.a + back.a, b: self.b, p: [self.p, back.p].concat() }
    }
}
/// How a grid closes and shades.
#[derive(Clone, Copy)]
pub struct Wrap { pub u: bool, pub v: bool, pub smooth: bool }
pub const OPEN: Wrap = Wrap { u: false, v: false, smooth: true };
pub const RING: Wrap = Wrap { u: false, v: true, smooth: true };
pub const SLAB: Wrap = Wrap { u: true, v: false, smooth: true };
pub const BOTH: Wrap = Wrap { u: true, v: true, smooth: true };

#[derive(Clone, Copy)]
pub struct Tube { pub closed: bool, pub flat: f64, pub up: Option<V3> }
pub const ROD: Tube = Tube { closed: false, flat: 1.0, up: None };
pub const LOOP: Tube = Tube { closed: true, flat: 1.0, up: None };

pub struct Geo { pub parts: Vec<Part>, pub pivots: Vec<(&'static str, V3)>, pub q: f64, pub node: &'static str, pub pre: Option<M4> }

impl Geo {
    pub fn new(q: f64) -> Self { Geo { parts: Vec::new(), pivots: Vec::new(), q, node: "Body", pre: None } }
    /// Work on another moving node; gives back the one before.
    pub fn enter(&mut self, node: &'static str, pivot: V3) -> &'static str {
        self.pivots.push((node, pivot));
        std::mem::replace(&mut self.node, node)
    }
    pub fn n(&self, k: f64) -> usize { self.n_min(k, 6) }
    pub fn n_min(&self, k: f64, lo: usize) -> usize { lo.max((k * self.q).round_ties_even() as usize) }

    pub fn add(&mut self, mat: &'static str, mut v: Vec<V3>, mut f: Vec<u32>, k: usize, mut uv: Option<Vec<[f64; 2]>>, m: M4, smooth: bool) {
        v.iter_mut().for_each(|p| *p = m.at(*p));
        if m.det() < 0.0 {
            f.chunks_exact_mut(k).for_each(<[u32]>::reverse);
            if let Some(uv) = &mut uv { uv.chunks_exact_mut(k).for_each(<[[f64; 2]]>::reverse); }
        }
        if let Some(pre) = self.pre { v.iter_mut().for_each(|p| *p = pre.at(*p)); }
        self.parts.push(Part { node: self.node, mat, v, f, k, uv, smooth });
    }
    pub fn grid_uv(&mut self, mat: &'static str, g: &Grid, m: M4, w: Wrap, uv: impl Fn(usize, usize) -> [f64; 2]) {
        let (a, b) = (g.a, g.b);
        let (mut f, mut t) = (Vec::new(), Vec::new());
        for i in 0..if w.u { a } else { a - 1 } {
            for j in 0..if w.v { b } else { b - 1 } {
                for (i, j) in [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)] {
                    f.push((i % a * b + j % b) as u32);
                    t.push(uv(i, j));
                }
            }
        }
        self.add(mat, g.p.clone(), f, 4, Some(t), m, w.smooth);
    }
    /// Texture coordinates follow the real lengths, and meet themselves on closed surfaces.
    pub fn grid(&mut self, mat: &'static str, g: &Grid, m: M4, w: Wrap) {
        let sums = |n: usize, step: &dyn Fn(usize) -> f64| (0..n).fold(vec![0.0], |mut s, i| { s.push(s[i] + step(i)); s });
        let u = sums(g.a, &|i| (0..g.b).map(|j| norm(sub(g.at(i + 1, j), g.at(i, j)))).sum::<f64>() / g.b as f64);
        let mut v = sums(g.b, &|j| (0..g.a).map(|i| norm(sub(g.at(i, j + 1), g.at(i, j)))).sum::<f64>() / g.a as f64);
        if w.v && v[g.b] > 0.6 {
            let k = v[g.b].round_ties_even().max(1.0) / v[g.b];
            v.iter_mut().for_each(|x| *x *= k);
        }
        self.grid_uv(mat, g, m, w, |i, j| [u[i], v[j]]);
    }
    pub fn fan(&mut self, mat: &'static str, ring: &[V3], m: M4, flip: bool) {
        let n = ring.len();
        let mut v = ring.to_vec();
        v.push(mul(ring.iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / n as f64));
        let f = (0..n).flat_map(|i| { let (a, b, c) = (i as u32, ((i + 1) % n) as u32, n as u32); if flip { [c, b, a] } else { [a, b, c] } }).collect();
        self.add(mat, v, f, 3, None, m, false);
    }
    fn turn(&mut self, mat: &'static str, prof: &[[f64; 2]], k: usize, m: M4, caps: bool, smooth: bool) {
        let a = around(0.0, 2.0 * PI, k);
        let g = Grid::new(prof.len(), k, |i, j| [prof[i][0] * a[j].cos(), prof[i][0] * a[j].sin(), prof[i][1]]);
        self.grid(mat, &g, m, Wrap { smooth, ..RING });
        if caps {
            if prof[0][0] > 1e-6 { self.fan(mat, g.row(0), m, true); }
            if prof[prof.len() - 1][0] > 1e-6 { self.fan(mat, g.row(g.a - 1), m, false); }
        }
    }
    /// A turned solid with its ends closed.
    pub fn lathe(&mut self, mat: &'static str, prof: &[[f64; 2]], k: usize, m: M4) { self.turn(mat, prof, self.n(k as f64), m, true, true); }
    pub fn lathe_open(&mut self, mat: &'static str, prof: &[[f64; 2]], k: usize, m: M4) { self.turn(mat, prof, self.n(k as f64), m, false, true); }
    pub fn lathe_flat(&mut self, mat: &'static str, prof: &[[f64; 2]], k: usize, m: M4) { self.turn(mat, prof, self.n(k as f64), m, true, false); }
    pub fn cyl(&mut self, mat: &'static str, r: f64, h: f64, k: usize, m: M4) {
        let b = r.min(h) * 0.12;
        self.lathe(mat, &[[r - b, 0.0], [r, b], [r, h - b], [r - b, h]], k, m);
    }
    pub fn ball(&mut self, mat: &'static str, r: f64, k: usize, m: M4) {
        let p: Vec<_> = linspace(-PI / 2.0, PI / 2.0, self.n_min(k as f64 * 0.6, 5)).iter().map(|a| [a.cos() * r, a.sin() * r]).collect();
        self.lathe_open(mat, &p, k, m);
    }
    /// A round rod along a path; `r` is one radius or one for each point.
    pub fn tube_with(&mut self, mat: &'static str, p: &[V3], r: &[f64], k: usize, m: M4, o: Tube) {
        let n = p.len();
        let k = 4.max((k as f64 * if k > 6 { self.q } else { 1.0 }).round_ties_even() as usize);
        let soft = |v: V3| mul(v, 1.0 / (norm(v) + 1e-12));
        let t: Vec<V3> = (0..n).map(|i| soft(if o.closed { sub(p[(i + 1) % n], p[(i + n - 1) % n]) } else {
            let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
            mul(sub(p[b], p[a]), 1.0 / (b - a) as f64)
        })).collect();
        let square = |i: usize, u: V3| sub(u, mul(t[i], dot(t[i], u)));
        let u = o.up.unwrap_or([0.0, 0.0, 1.0]);
        let u = if dot(t[0], u).abs() > 0.95 { [1.0, 0.0, 0.0] } else { u };
        let mut side = vec![unit(square(0, u))];
        for i in 1..n { side.push(soft(square(i, o.up.unwrap_or(side[i - 1])))); }
        if o.closed && o.up.is_none() {
            // spread the leftover twist over the whole loop
            let last = side[n - 1];
            let twist = dot(side[0], cross(t[0], last)).atan2(dot(side[0], last));
            for (i, s) in side.iter_mut().enumerate() {
                let (sn, cs) = (i as f64 / n as f64 * twist).sin_cos();
                *s = add(mul(*s, cs), mul(cross(t[i], *s), sn));
            }
        }
        let a = around(0.0, 2.0 * PI, k);
        let g = Grid::new(n, k, |i, j| add(p[i], mul(add(mul(cross(t[i], side[i]), a[j].cos()), mul(side[i], a[j].sin() * o.flat)), r[i % r.len()])));
        self.grid(mat, &g, m, Wrap { u: o.closed, ..RING });
        if !o.closed {
            self.fan(mat, g.row(0), m, true);
            self.fan(mat, g.row(n - 1), m, false);
        }
    }
    pub fn tube(&mut self, mat: &'static str, p: &[V3], r: &[f64], k: usize, m: M4) { self.tube_with(mat, p, r, k, m, ROD); }
    pub fn hoop(&mut self, mat: &'static str, p: &[V3], r: f64, k: usize, m: M4) { self.tube_with(mat, p, &[r], k, m, LOOP); }
    pub fn torus_flat(&mut self, mat: &'static str, big: f64, r: f64, k: usize, n: usize, m: M4, flat: f64) {
        let p: Vec<V3> = around(0.0, 2.0 * PI, self.n_min(k as f64, 8)).iter().map(|a| [big * a.cos(), big * a.sin(), 0.0]).collect();
        self.tube_with(mat, &p, &[r], n, m, Tube { closed: true, flat, up: Some([0.0, 0.0, 1.0]) });
    }
    pub fn torus(&mut self, mat: &'static str, big: f64, r: f64, k: usize, n: usize, m: M4) { self.torus_flat(mat, big, r, k, n, m, 1.0); }

    /// A convex solid from loose faces; they are turned to look outwards.
    pub fn hull(&mut self, mat: &'static str, v: &[V3], faces: &[Vec<u32>], m: M4) {
        let c = mul(v.iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / v.len() as f64);
        for k in [3, 4] {
            let mut out = Vec::new();
            for f in faces.iter().filter(|f| f.len() == k) {
                let q: Vec<V3> = f.iter().map(|i| v[*i as usize]).collect();
                let n = cross(sub(q[1], q[0]), sub(q[2], q[0]));
                let mid = mul(q.iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / k as f64);
                if dot(n, sub(mid, c)) > 0.0 { out.extend(f) } else { out.extend(f.iter().rev()) }
            }
            if !out.is_empty() { self.add(mat, v.to_vec(), out, k, None, m, false); }
        }
    }
    /// A chamfered box centred on x and y, standing on z = 0.
    pub fn box_b(&mut self, mat: &'static str, x: f64, y: f64, z: f64, m: M4, b: f64) {
        let h = [x / 2.0, y / 2.0, z / 2.0];
        let mut v = Vec::with_capacity(24);
        for c in 0..8 {
            let s = [c >> 2 & 1, c >> 1 & 1, c & 1].map(|b| f64::from(b) * 2.0 - 1.0);
            for a in 0..3 {
                let mut p = [0, 1, 2].map(|i| s[i] * if i == a { h[i] } else { h[i] - b });
                p[2] += h[2];
                v.push(p);
            }
        }
        let ix = |c: [i32; 3], a: usize| { let b = c.map(|s| u32::from(s > 0)); (b[0] * 4 + b[1] * 2 + b[2]) * 3 + a as u32 };
        let mut f = Vec::with_capacity(26);
        for a in 0..3 {
            let (u, w) = ((a + 1) % 3, (a + 2) % 3);
            let corner = |sa: i32, su: i32, sw: i32| { let mut c = [0; 3]; (c[a], c[u], c[w]) = (sa, su, sw); c };
            for s in [-1, 1] { f.push([(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(p, r)| ix(corner(s, p, r), a)).to_vec()); }
            for p in [-1, 1] {
                for r in [-1, 1] {
                    let (lo, hi) = (corner(-1, p, r), corner(1, p, r));
                    f.push(vec![ix(lo, u), ix(hi, u), ix(hi, w), ix(lo, w)]);
                }
            }
        }
        for c in 0..8 { f.push((0..3).map(|a| c * 3 + a).collect()); }
        self.hull(mat, &v, &f, m);
    }
    pub fn cube(&mut self, mat: &'static str, x: f64, y: f64, z: f64, m: M4) { self.box_b(mat, x, y, z, m, x.min(y).min(z) * 0.12); }
    pub fn beam_wh(&mut self, mat: &'static str, p: V3, q: V3, w: f64, h: f64, m: M4) {
        let d = sub(q, p);
        let len = norm(d);
        let hint = if d[2].abs() / len < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        self.cube(mat, h, w, len, m * frame_x(p, d, hint));
    }
    pub fn beam(&mut self, mat: &'static str, p: V3, q: V3, w: f64, m: M4) { self.beam_wh(mat, p, q, w, w, m); }
    /// A flat outline, convex or star-shaped, given thickness along z.
    pub fn prism(&mut self, mat: &'static str, poly: &[[f64; 2]], d: f64, m: M4) {
        let n = poly.len();
        let area: f64 = (0..n).map(|i| { let (a, b) = (poly[i], poly[(i + 1) % n]); a[0] * b[1] - b[0] * a[1] }).sum();
        let g = Grid::new(2, n, |i, j| { let p = poly[if area > 0.0 { j } else { n - 1 - j }]; [p[0], p[1], i as f64 * d] });
        self.grid(mat, &g, m, Wrap { smooth: false, ..RING });
        self.fan(mat, g.row(0), m, true);
        self.fan(mat, g.row(1), m, false);
    }
    pub fn gear(&mut self, mat: &'static str, r: f64, teeth: usize, th: f64, m: M4) {
        let (n, b) = (teeth * 8, th * 0.12);
        let drop = |k: f64| r * (1.0 - k / teeth as f64);
        let out = |j: usize| match j % 8 { 2..=4 => r, 1 | 5 => drop(0.9), _ => drop(1.9) };
        let rows = [(false, 1.0, b), (false, 1.02, 0.0), (true, 0.985, 0.0), (true, 1.0, b), (true, 1.0, th - b), (true, 0.985, th), (false, 1.02, th), (false, 1.0, th - b)];
        let g = Grid::new(8, n, |i, j| {
            let (outer, k, z) = rows[i];
            let (s, c) = (j as f64 / n as f64 * 2.0 * PI).sin_cos();
            let q = if outer { out(j) } else { r * 0.74 } * k;
            [q * c, q * s, z]
        });
        self.grid(mat, &g, m, Wrap { smooth: false, ..BOTH });
        self.cyl(mat, r * 0.3, th * 1.35, 18, m * t(0.0, 0.0, -th * 0.17));
        for i in 0..5 { self.box_b(mat, r * 0.62, r * 0.13, th * 0.6, m * rz(i as f64 * 2.0 * PI / 5.0) * t(r * 0.48, 0.0, th * 0.2), th * 0.1); }
    }
}
