//! The Lantern Snail (负灯者). Faces +Y, z up.
use crate::{buildings::*, geo::*, math::*, rng::Rng};
use std::sync::LazyLock;

const D0: f64 = 1.42;
const PH0: f64 = 6.0 * PI / 180.0;
const C0: V3 = [0.0, -0.62, 1.60];
pub const TH: f64 = 17.3;
/// How fast the whorls grow: 2.6 times each turn.
fn grow(th: f64) -> f64 { (-(2.6f64.ln() / (2.0 * PI)) * th).exp() }

/// A point on the shell; `th` runs from the mouth inwards, `be` around the tube (0 = crest).
fn spiral(th: f64, be: f64, off: f64) -> V3 {
    let d = D0 * grow(th);
    let flare = (-th / 0.30).clamp(0.0, 1.0).powf(1.6);
    let rib = 1.0 + 0.012 * (th * 2.0 * PI / 0.31).cos() * (th * 3.0 + 1.0).clamp(0.0, 1.0);
    let a = d * 0.47 * (1.0 + 0.24 * flare) * rib + off;
    let r = d + a * be.cos() * (1.0 + 0.03 * (2.0 * be).cos());
    let (s, c) = (PH0 + th).sin_cos();
    [C0[0] + be.sin() * a * (1.30 - 0.02 * (th / 6.0).clamp(0.0, 1.0)), C0[1] + c * r, C0[2] + s * r]
}
/// Point, direction along the spiral and outward normal.
fn sframe(th: f64, be: f64, off: f64) -> (V3, V3, V3) {
    let e = 1e-3;
    let p = spiral(th, be, off);
    let along = sub(spiral(th + e, be, off), spiral(th - e, be, off));
    let n = unit(cross(sub(spiral(th, be + e, off), spiral(th, be - e, off)), along));
    let (s, c) = (PH0 + th).sin_cos();
    let heart = add(C0, mul([0.0, c, s], D0 * grow(th)));
    (p, unit(along), if dot(n, sub(p, heart)) < 0.0 { mul(n, -1.0) } else { n })
}
/// Body: y and z of the centre, half width, half height.
const BODY: [[f64; 4]; 13] = [
    [-3.30, 0.075, 0.035, 0.040], [-3.0, 0.10, 0.12, 0.075], [-2.6, 0.16, 0.24, 0.13], [-2.0, 0.25, 0.41, 0.20], [-1.2, 0.35, 0.56, 0.28],
    [-0.3, 0.42, 0.63, 0.33], [0.6, 0.45, 0.62, 0.35], [1.25, 0.50, 0.56, 0.36], [1.72, 0.72, 0.47, 0.35], [2.06, 1.10, 0.40, 0.32],
    [2.28, 1.55, 0.355, 0.29], [2.42, 1.95, 0.33, 0.27], [2.52, 2.20, 0.30, 0.25],
];
/// Natural cubic spline through `BODY`, by arc length from 0 to 1.
struct Spline { x: [f64; 13], m: [[f64; 4]; 13] }
static SP: LazyLock<Spline> = LazyLock::new(|| {
    let mut x = [0.0; 13];
    for i in 1..13 { x[i] = x[i - 1] + (BODY[i][0] - BODY[i - 1][0]).hypot(BODY[i][1] - BODY[i - 1][1]); }
    let len = x[12];
    x.iter_mut().for_each(|v| *v /= len);
    let h: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let mut m = [[0.0; 4]; 13];
    for k in 0..4 {
        let slope = |i: usize| (BODY[i + 1][k] - BODY[i][k]) / h[i];
        let (mut c, mut d) = ([0.0; 13], [0.0; 13]);
        for i in 1..12 {
            let w = 2.0 * (h[i - 1] + h[i]) - h[i - 1] * c[i - 1];
            c[i] = h[i] / w;
            d[i] = (6.0 * (slope(i) - slope(i - 1)) - h[i - 1] * d[i - 1]) / w;
        }
        for i in (1..12).rev() { m[i][k] = d[i] - c[i] * m[i + 1][k]; }
    }
    Spline { x, m }
});
impl Spline {
    fn at(&self, t: f64) -> ([f64; 4], [f64; 4]) {
        let i = self.x.partition_point(|x| *x <= t).saturating_sub(1).min(11);
        let (h, a, b) = (self.x[i + 1] - self.x[i], self.x[i + 1] - t, t - self.x[i]);
        let value = |k: usize| {
            let (m0, m1, y0, y1) = (self.m[i][k], self.m[i + 1][k], BODY[i][k], BODY[i + 1][k]);
            m0 * a.powi(3) / (6.0 * h) + m1 * b.powi(3) / (6.0 * h) + (y0 / h - m0 * h / 6.0) * a + (y1 / h - m1 * h / 6.0) * b
        };
        let slope = |k: usize| {
            let (m0, m1, y0, y1) = (self.m[i][k], self.m[i + 1][k], BODY[i][k], BODY[i + 1][k]);
            -m0 * a * a / (2.0 * h) + m1 * b * b / (2.0 * h) + (y1 - y0) / h - (m1 - m0) * h / 6.0
        };
        (std::array::from_fn(value), std::array::from_fn(slope))
    }
}
/// A point on the body; `ang` 0 is the back, ±π the belly.
fn body(s: f64, ang: f64, off: f64) -> V3 {
    let (q, d) = SP.at(s);
    let l = d[0].hypot(d[1]);
    let (ty, tz) = (d[0] / l, d[1] / l);
    let (sn, cs) = ang.sin_cos();
    let h = cs.signum() * cs.abs().powf(0.92) * if cs > 0.0 { 1.0 } else { 0.86 } * (q[3] + off);
    [sn.signum() * sn.abs().powf(0.86) * (q[2] + off), q[0] - tz * h, (q[1] + ty * h).max(0.015)]
}
fn unit01(x: f64) -> f64 { x.clamp(0.0, 1.0) }
const SIDES: [f64; 2] = [-1.0, 1.0];

fn shell_mesh(g: &mut Geo) {
    let (n, m) = (g.n(820.0), g.n(96.0));
    let th: Vec<f64> = linspace(-0.30, 0.0, 14).into_iter().chain(linspace(0.0, TH, n).into_iter().skip(1)).collect();
    let v = linspace(0.0, 1.0, m + 1);
    let shell = Grid::new(th.len(), m + 1, |i, j| spiral(th[i], 2.0 * PI * (v[j] - 0.5), 0.0));
    g.grid_uv("shell", &shell, I, OPEN, |i, j| [th[i].abs() / TH, v[j]]);
    let t2 = linspace(-0.29, 1.3, 30);
    g.grid("nacre", &Grid::new(30, m + 1, |i, j| spiral(t2[29 - i], 2.0 * PI * (v[j] - 0.5), -0.035)), I, OPEN);
    let lip = |th: f64, off: f64| around(-PI, PI, 120).iter().map(|b| spiral(th, *b, off)).collect::<Vec<_>>();
    g.hoop("brass", &lip(-0.295, -0.016), 0.034, 10, I);
    g.hoop("gold", &lip(-0.24, 0.006), 0.011, 6, I);
    for i in 0..44 { g.ball("brass", 0.015, 8, tv(spiral(-0.262, f64::from(i) * 2.0 * PI / 44.0, 0.012))); }
    for sx in SIDES {
        // gilded suture where one whorl rests on the next
        let ts = linspace(6.3, TH - 1.0, g.n(420.0));
        let p: Vec<V3> = ts.iter().map(|t| spiral(t - 2.0 * PI, sx * 2.02, 0.0)).collect();
        let r: Vec<f64> = ts.iter().map(|t| 0.0125 * grow(t - 2.0 * PI) + 0.002).collect();
        g.tube("gold", &p, &r, 6, I);
    }
    // mantle: a soft curtain between the lip and the body
    let b = around(-PI, PI, g.n(180.0));
    let es = linspace(0.0, 1.0, g.n(22.0));
    let mantle = Grid::new(es.len(), b.len(), |i, j| {
        let (e, (s, c)) = (es[i], b[j].sin_cos());
        let low = [0.60 * s, 0.98 + 0.62 * c, 0.74 + 0.13 * c.max(0.0) - 0.10 * s.abs()];
        let out = (e * PI).sin() * 0.13 + 0.030 * e * (b[j] * 17.0 + 3.0 * e).sin();
        add(lerp(spiral(-0.20, b[j], -0.07), low, e), [s * out, c * out, 0.0])
    });
    g.grid("nacre", &mantle, I, RING);
    g.hoop("gold", mantle.row(es.len() - 3), 0.008, 5, I);
    for e in [5, 10, 15] { g.hoop("gold", mantle.row(e * (es.len() - 1) / 21), 0.004, 5, I); }
    // gilt brass bands hugging the whorls
    for th0 in [0.62, 1.24, 3.10, 4.65, 6.2, 7.75, 9.3, 10.85] {
        let (b, sc) = (linspace(-2.35, 2.35, g.n(70.0)), grow(th0));
        let cut = [(-1.0, -0.01), (-0.9, 0.016), (-0.3, 0.021), (0.3, 0.021), (0.9, 0.016), (1.0, -0.01)];
        g.grid("brass", &Grid::new(b.len(), 6, |i, j| spiral(th0 + cut[j].0 * 0.045, b[i], cut[j].1 * sc)), I, OPEN);
        for e in [-0.7, 0.7] { g.tube("gold", &b.iter().map(|b| spiral(th0 + e * 0.045, *b, 0.022 * sc)).collect::<Vec<_>>(), &[0.0055 * sc], 5, I); }
        for q in linspace(-2.2, 2.2, 21) { g.ball("gold", 0.0125 * sc, 7, tv(spiral(th0, q, 0.020 * sc))); }
    }
}
/// The clockwork rose in the umbilicus.
fn rosewindow(g: &mut Geo, sx: f64) {
    let x = linspace(9.0, 11.2, 40).iter().map(|t| spiral(*t, sx * PI / 2.0, 0.0)[0].abs()).fold(0.0, f64::max);
    let m = t(sx * (x + 0.02), C0[1], C0[2]) * ry(sx * PI / 2.0);
    let r = 0.205;
    g.cyl("iron", r * 1.02, 0.05, 40, m * t(0.0, 0.0, -0.05));
    g.lathe_open("brass", &[[r * 0.98, 0.0], [r * 1.16, 0.0], [r * 1.18, 0.02], [r * 1.10, 0.045], [r, 0.045]], 56, m);
    g.torus("gold", r * 1.09, 0.009, 56, 6, m * t(0.0, 0.0, 0.046));
    for i in 0..24 { g.ball("gold", 0.0095, 7, m * rz(f64::from(i) * PI / 12.0) * t(r * 1.145, 0.0, 0.03)); }
    g.cyl("glow", r * 0.97, 0.006, 40, m);
    for i in 0..12 {
        let m = m * rz(f64::from(i) * PI / 6.0);
        g.cube("brass", r * 0.60, 0.010, 0.016, m * t(r * 0.68, 0.0, 0.004));
        let ring: Vec<V3> = around(0.0, 2.0 * PI, 18).iter().map(|a| [r * 0.78 + r * 0.15 * a.cos(), r * 0.15 * a.sin(), 0.012]).collect();
        g.hoop("brass", &ring, 0.006, 5, m * rz(PI / 12.0));
    }
    let keep = g.enter(if sx < 0.0 { "GearL" } else { "GearR" }, m.at([0.0, 0.0, 0.03]));
    g.gear("brass", r * 0.50, 20, 0.018, m * t(0.0, 0.0, 0.022));
    g.gear("gold", r * 0.27, 12, 0.016, m * t(0.0, 0.0, 0.044));
    star(g, m * t(0.0, 0.0, 0.068), r * 0.24);
    g.node = keep;
}
fn portholes(g: &mut Geo) {
    for sx in SIDES {
        for i in 0..15 {
            let th = 0.98 + f64::from(i) * 0.62;
            if th > 9.4 { break; }
            let sc = grow(th) * 1.42;
            let (p, along, n) = sframe(th, sx * 1.02, -0.004);
            let (r, m) = (0.078 * sc, frame_x(p, n, along));
            g.cyl("iron", r * 1.02, 0.03, 24, m * t(0.0, 0.0, -0.022));
            g.cyl("glow", r * 0.96, 0.006, 24, m * t(0.0, 0.0, 0.004));
            g.lathe_open("brass", &[[r * 0.90, 0.004], [r * 1.24, -0.012], [r * 1.28, 0.012], [r * 1.12, 0.026], [r * 0.92, 0.022]], 30, m);
            g.torus("gold", r, 0.0045 * sc, 30, 5, m * t(0.0, 0.0, 0.026));
            for a in [0.0, PI / 2.0] { g.box_b("brass", r * 1.9, 0.009 * sc, 0.010, m * rz(a + 0.4) * t(0.0, 0.0, 0.006), 0.002); }
            for k in 0..8 { g.ball("brass", 0.0075 * sc, 6, m * rz(f64::from(k) * PI / 4.0) * t(r * 1.19, 0.0, 0.014)); }
        }
    }
}
fn crawler(g: &mut Geo) {
    let (ang, s) = (around(-PI, PI, g.n(64.0)), linspace(0.0, 1.0, g.n(150.0)));
    g.grid("iron", &Grid::new(s.len(), ang.len(), |i, j| body(s[i], ang[j], -0.030)), I, RING);
    let (sp, a) = (linspace(0.012, 0.975, 39), linspace(-2.12, 2.12, g.n(56.0)));
    for i in 0..38 {
        let (s0, s1) = (sp[i], sp[i + 1]);
        let ds = s1 - s0;
        let w = SP.at(s0).0[2] / 0.6;
        let lo = s0 - ds * 0.42;
        let deep = 0.35 + 0.65 * w;
        let q = linspace(0.0, 1.0, 7);
        let plate = |o: f64| Grid::new(7, a.len(), |r, j| { let e = q[r]; body(unit01(s1 + (lo - s1) * e), a[j] * (1.0 - 0.03 * e), o + 0.046 * e * deep) });
        g.grid(if i % 4 == 2 { "verdigris" } else { "brass" }, &plate(-0.004).and_back(plate(-0.018)), I, SLAB);
        let edge: Vec<V3> = a.iter().map(|a| body(unit01(lo), a * 0.97, 0.036 * deep)).collect();
        g.tube(if i % 2 == 1 { "gold" } else { "brass" }, &edge, &[0.0095 * (0.4 + 0.6 * w)], 6, I);
        for b in linspace(-1.86, 1.86, 11) { g.ball("gold", 0.0135 * deep, 7, tv(body(unit01(lo + ds * 0.20), b, 0.045 * deep - 0.006))); }
        if i % 2 == 0 && !(13..=27).contains(&i) {
            // little finials along the spine
            let m = unit01(lo + ds * 0.5);
            let p = body(m, 0.0, 0.03 * w);
            let f = 0.45 + 0.55 * w;
            let prof = [[0.026, 0.0], [0.030, 0.010], [0.012, 0.028], [0.019, 0.046], [0.006, 0.085], [0.0, 0.105]].map(|p| p.map(|x| x * f));
            g.lathe("gold", &prof, 10, frame(p, sub(body(m, 0.0, 0.2), p)));
        }
        if 4 < i && i < 24 {
            // side medallions
            for sx in SIDES {
                let mid = unit01((s0 + lo) / 2.0 + ds * 0.25);
                let p = body(mid, sx * 1.30, 0.026 * w + 0.006);
                let (m, r) = (frame(p, sub(body(mid, sx * 1.30, 0.3), p)), 0.036 * w);
                g.cyl(if i % 2 == 1 { "porcelain" } else { "indigo" }, r, 0.012, 16, m * t(0.0, 0.0, -0.004));
                g.torus("gold", r, 0.006 * w, 18, 5, m * t(0.0, 0.0, 0.004));
                star(g, m * t(0.0, 0.0, 0.010), r * 0.62);
            }
        }
    }
    // porcelain belly plates
    let sq = linspace(0.60, 0.985, 31);
    let a2: Vec<f64> = linspace(2.02, 2.0 * PI - 2.02, g.n(30.0)).iter().map(|a| (a + PI).rem_euclid(2.0 * PI) - PI).collect();
    for i in 0..30 {
        let (lo, ds, q) = (sq[i], sq[i + 1] - sq[i], linspace(0.0, 1.0, 5));
        let plate = |o: f64| Grid::new(5, a2.len(), |r, j| body(unit01(lo + ds * 1.30 * q[r]), a2[j], o + 0.024 * q[r]));
        g.grid(if i % 5 != 0 { "porcelain" } else { "indigo" }, &plate(-0.012).and_back(plate(-0.026)), I, SLAB);
        g.tube("gold", &a2.iter().map(|a| body(unit01(lo + ds * 1.30), *a, 0.012)).collect::<Vec<_>>(), &[0.0058], 5, I);
    }
    foot(g);
}
/// The ruffled foot.
fn foot(g: &mut Geo) {
    let (by, bw) = (BODY.map(|b| b[0]), BODY.map(|b| b[2]));
    let half: Vec<[f64; 2]> = linspace(0.0, 1.0, g.n(420.0)).iter().map(|y| {
        let y = -3.42 + y * 5.35;
        let round = |c: f64, r: f64| (1.0 - ((y - c) / r).powi(2)).clamp(0.0, 1.0).sqrt();
        [if y > 1.25 { 0.56 * round(1.25, 0.70) } else if y < -3.0 { 0.12 * round(-3.0, 0.43) } else { interp(y, &by, &bw) }, y]
    }).collect();
    let l = half.len();
    let ring: Vec<[f64; 2]> = half.iter().copied().chain(half[1..l - 1].iter().rev().map(|p| [-p[0], p[1]])).collect();
    let n = ring.len();
    let mut out: Vec<[f64; 2]> = (0..n).map(|i| {
        let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
        let d = [0, 1].map(|k| (ring[b][k] - ring[a][k]) / (b - a) as f64);
        let len = d[0].hypot(d[1]) + 1e-9;
        [-d[1] / len, d[0] / len]
    }).collect();
    let side = out.iter().zip(&ring).map(|(o, r)| o[0] * r[0] + o[1] * r[1] * 0.02).sum::<f64>().signum();
    out.iter_mut().for_each(|o| *o = o.map(|x| x * side));
    let mut arc = vec![0.0];
    for w in ring.windows(2) { arc.push(arc[arc.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])); }
    for (lay, (mat, ext, amp, fr)) in [(0.0, ("nacre", 0.26, 0.050, 62.0)), (1.0, ("porcelain", 0.17, 0.036, 48.0))] {
        let cut = [(-0.55, 0.02), (0.0, 0.02), (0.35, 0.022), (0.7, 0.026), (1.0, 0.030)];
        let top = Grid::new(6, n, |i, j| {
            let r = ring[j];
            if i == 0 { return [r[0] * 0.02, r[1] * 0.96 - 0.03, 0.024 + 0.03 * lay]; }
            let (e, z) = cut[i - 1];
            let up = f64::max(0.0, e);
            let taper = unit01(interp(r[1], &[-3.42, -2.2, 1.0, 1.95], &[0.35, 1.0, 1.0, 0.75]));
            let ruffle = amp * up.powf(1.4) * taper * (arc[j] * fr / 2.0 + 0.8 * (arc[j] * 3.1).sin()).sin();
            let k = e * ext * taper;
            [r[0] + out[j][0] * k, r[1] + out[j][1] * k, z + 0.030 * lay + 0.055 * (1.0 - up) * lay + ruffle.max(-0.010) + amp * 0.55 * up * taper]
        });
        let under = Grid { p: top.p.iter().map(|p| sub(*p, [0.0, 0.0, 0.012])).collect(), ..top };
        let rim: Vec<V3> = top.row(5).iter().map(|p| add(*p, [0.0, 0.0, -0.004])).collect();
        g.grid(mat, &top.and_back(under), I, BOTH);
        g.hoop("gold", &rim, 0.0058, 5, I);
    }
}
const HP: V3 = [0.0, 2.50, 2.02];
const HS: f64 = 1.30; // the head group is scaled about the collar
const HC: V3 = [0.0, 2.66, 2.30];

/// A point on the face, by direction.
fn on(dx: f64, dz: f64, o: f64) -> V3 {
    let f = (1.0 - dx * dx - dz * dz).max(0.0).sqrt();
    let x = dx * 0.345 * (1.0 - 0.20 * f * f + 0.07 * (-((dz + 0.25) / 0.3).powi(2)).exp() * f);
    let z = (dz * 0.33 - 0.075 * f * f) * (1.0 - 0.10 * f64::max(0.0, -dz));
    add(mul([x, f * 0.43 + 0.055 * f.powi(3), z], 1.0 + o), HC)
}
fn head(g: &mut Geo) {
    let keep = g.enter("Head", [0.0, 2.42, 1.95]);
    g.pre = Some(tv(HP) * s1(HS) * tv(mul(HP, -1.0)));
    let (a, b) = (linspace(-PI / 2.0, PI / 2.0, g.n(44.0)), around(0.0, 2.0 * PI, g.n(64.0)));
    let skull = Grid::new(a.len(), b.len(), |i, j| {
        let ((sa, ca), (sb, cb)) = (a[i].sin_cos(), b[j].sin_cos());
        let d = [ca * sb, ca * cb, sa];
        let f = unit01(d[1]);
        let x = d[0] * 0.345 * (1.0 - 0.20 * f * f + 0.07 * (-((d[2] + 0.25) / 0.3).powi(2)).exp() * f);
        let z = (d[2] * 0.33 - 0.075 * f * f) * (1.0 - 0.10 * unit01(-d[2]));
        add([x, d[1] * 0.43 + 0.055 * f.powi(3), z], HC)
    });
    g.grid("porcelain", &skull, I, RING);
    let ts = linspace(-1.0, 1.0, 33);
    let smile: Vec<V3> = ts.iter().map(|x| on(0.44 * x, -0.30 + 0.17 * x * x, 0.004)).collect();
    let thick: Vec<f64> = ts.iter().map(|t| 0.0125 * (1.0 - 0.72 * t.abs().powi(3)) + 0.002).collect();
    g.tube("ink", &smile, &thick, 7, I);
    for sx in SIDES {
        // cobalt brushwork, inlaid
        for (cx, cz, r0, turns, w0) in [(0.86, 0.06, 0.20, 1.9, 0.0085), (0.80, 0.36, 0.13, 1.7, 0.0065), (0.64, 0.52, 0.09, 1.5, 0.005)] {
            let q = linspace(0.0, 1.0, g.n(60.0));
            let p: Vec<V3> = q.iter().map(|q| {
                let ((s, c), r) = ((q * turns * 2.0 * PI + 2.2).sin_cos(), r0 * (1.0 - q).powf(0.8) + 0.006);
                on((sx * (cx - 0.10 + r * c)).clamp(-0.99, 0.99), cz - 0.10 + r * s, 0.003)
            }).collect();
            g.tube("indigo", &p, &q.iter().map(|q| w0 * (1.15 - 0.8 * q)).collect::<Vec<_>>(), 6, I);
        }
        for k in 0..3 {
            let k = f64::from(k);
            let p: Vec<V3> = linspace(0.0, 1.0, 16).iter().map(|e| on(sx * (0.93 - 0.03 * k - 0.25 * e), -0.34 - 0.07 * k + 0.06 * (e * 3.0).sin(), 0.003)).collect();
            g.tube("indigo", &p, &linspace(0.3, PI - 0.1, 16).iter().map(|x| 0.0052 * x.sin() + 0.0012).collect::<Vec<_>>(), 5, I);
        }
        let (rs, xs) = (linspace(0.02, 1.0, 7), around(0.0, 2.0 * PI, 28));
        g.grid("blush", &Grid::new(7, 28, |i, j| on(sx * (0.51 + 0.115 * rs[i] * xs[j].cos()), -0.20 + 0.075 * rs[i] * xs[j].sin(), 0.0035 - 0.004 * rs[i].powi(6))), I, RING);
    }
    for sx in SIDES {
        g.ball("ink", 0.013, 8, tv(on(sx * 0.44, -0.13, 0.004)));
        for k in 0..3 { let k = f64::from(k); g.ball("gold", 0.0075, 7, tv(on(sx * (0.70 + 0.06 * k), -0.30 + 0.10 * k, 0.004))); }
    }
    // the crack mended with gold
    g.tube("gold", &linspace(0.10, 0.92, 18).iter().map(|z| on(0.02 * (z * 7.0).sin(), *z, 0.004)).collect::<Vec<_>>(), &[0.007], 6, I);
    let mut r = Rng::new(5);
    for (st, di) in [(0.30, 1.0), (0.52, -1.0), (0.70, 1.0)] {
        let (mut x, mut z) = (0.0, st);
        let mut l = vec![on(x, z, 0.004)];
        for _ in 0..9 {
            x += di * 0.055;
            z += r.normal(0.010, 0.045);
            l.push(on(x, z, 0.004));
        }
        g.tube("gold", &l, &linspace(0.0065, 0.002, 10), 5, I);
    }
    // collar and bell
    let m = frame([0.0, 2.45, 2.03], [0.0, 0.28, 1.0]);
    g.lathe_open("brass", &[[0.30, -0.05], [0.40, -0.045], [0.43, -0.01], [0.40, 0.03], [0.31, 0.045]], 56, m);
    g.torus("gold", 0.425, 0.012, 56, 7, m * t(0.0, 0.0, -0.010));
    g.lathe_open("indigo", &[[0.31, 0.02], [0.27, 0.05], [0.20, 0.09], [0.16, 0.16]], 56, m);
    for i in 0..40 {
        let (s, c) = (f64::from(i) * 2.0 * PI / 40.0).sin_cos();
        g.tube("gold", &[(0.305, 0.024), (0.27, 0.052), (0.20, 0.092)].map(|(r, z)| [r * c, r * s, z + 0.003]), &[0.0035], 4, m);
    }
    for i in 0..28 { g.ball("gold", 0.013, 7, m * rz(f64::from(i) * 2.0 * PI / 28.0) * t(0.405, 0.0, 0.026)); }
    bell(g, t(0.0, 2.86, 1.93), 0.85);
    for i in 0..7 {
        let k = f64::from(i) - 3.0;
        let (s, c) = (k * 0.36).sin_cos();
        let p = on(0.62 * s, 0.66 + 0.05 * c, 0.0);
        g.lathe("gold", &[[0.016, 0.0], [0.018, 0.008], [0.007, 0.03], [0.012, 0.05 - 0.006 * k.abs()], [0.0, 0.11 - 0.018 * k.abs()]], 8, frame(p, sub(p, HC)));
    }
    for sx in SIDES {
        let f: Vec<V3> = linspace(0.0, 1.0, 16).iter().map(|t| [sx * (0.13 + 0.13 * t), 3.02 + 0.22 * t, 2.12 - 0.10 * t - 0.05 * (t * 4.0).sin()]).collect();
        g.tube("brass", &f, &linspace(0.030, 0.015, 16), 8, I);
        g.ball("gold", 0.030, 12, tv(f[15]));
        for k in (2..15).step_by(2) { g.torus("gold", interp(k as f64, &[0.0, 15.0], &[0.031, 0.017]), 0.0045, 12, 5, frame(f[k], sub(f[k + 1], f[k - 1]))); }
        eye(g, sx);
    }
    g.node = keep;
    g.pre = None;
}
fn eye(g: &mut Geo, sx: f64) {
    let keep = g.enter(if sx < 0.0 { "EyeL" } else { "EyeR" }, add(HP, mul(sub(on(sx * 0.44, 0.60, 0.0), HP), HS)));
    let p0 = on(sx * 0.44, 0.60, -0.03);
    let st: Vec<V3> = linspace(0.0, 1.0, 22).iter().map(|t| add(p0, [sx * (0.24 * t + 0.05 * (t * PI).sin()), 0.05 * t + 0.10 * (t * PI * 0.9).sin() * t, 0.62 * t])).collect();
    g.tube("iron", &st, &linspace(0.048, 0.030, 22), 10, I);
    for k in 0..21usize {
        let rr = interp(k as f64, &[0.0, 21.0], &[0.060, 0.038]);
        g.lathe(if k % 5 != 0 { "brass" } else { "gold" }, &[[rr * 0.86, -0.012], [rr, -0.006], [rr, 0.006], [rr * 0.86, 0.012]], 16, frame(st[k], sub(st[k + 1], st[k.saturating_sub(1)])));
    }
    let m = frame_x(add(st[21], [sx * 0.01, 0.03, 0.085]), [sx * 0.10, 1.0, -0.06], [-1.0, 0.0, 0.0]);
    let r0 = 0.142;
    g.lathe_open("porcelain", &[[0.0, -1.12], [0.55, -1.02], [0.95, -0.60]].map(|p| p.map(|x| x * r0)).into_iter().chain([[r0 * 1.12, -0.01], [r0 * 1.13, 0.028], [r0 * 1.02, 0.036], [r0 * 0.98, 0.02]]).collect::<Vec<_>>(), 36, m);
    g.torus("gold", r0 * 1.09, 0.012, 40, 7, m * t(0.0, 0.0, 0.026));
    g.ball("eye", r0 * 0.99, 28, m * t(0.0, 0.0, -0.004));
    let fz = |q: f64| ((r0 * 1.004).powi(2) - q * q).max(0.0).sqrt() - 0.004;
    g.lathe_open("iris", &[(0.44, 0.001), (0.51, 0.002), (0.58, 0.001)].map(|(k, up)| [r0 * k, fz(r0 * k) + up]), 36, m);
    for k in 0..12 {
        let (s, c) = (f64::from(k) * PI / 6.0).sin_cos();
        g.tube("iris", &linspace(r0 * 0.63, r0 * if k % 3 == 0 { 0.80 } else { 0.72 }, 4).iter().map(|q| [q * c, q * s, fz(*q) + 0.001]).collect::<Vec<_>>(), &[0.0034], 4, m);
    }
    g.ball("spark", r0 * 0.095, 10, m * t(r0 * 0.20, r0 * 0.22, fz(r0 * 0.30)) * s3(1.0, 1.0, 0.35));
    g.ball("spark", r0 * 0.045, 8, m * t(-r0 * 0.16, -r0 * 0.18, fz(r0 * 0.24)) * s3(1.0, 1.0, 0.35));
    // brass lid and lashes
    let (u, w, m) = (linspace(0.0, PI, 20), linspace(0.02, 0.86, 8), m * rx(0.12));
    let lid = Grid::new(8, 20, |i, j| [r0 * 1.075 * u[j].cos(), r0 * 1.075 * u[j].sin() * w[i].cos(), r0 * 1.075 * u[j].sin() * w[i].sin() - 0.004]);
    let inner = Grid { p: lid.p.iter().map(|p| mul(*p, 0.955)).collect(), ..lid };
    let rim = lid.row(7).to_vec();
    g.grid("brass", &lid.and_back(inner), m, SLAB);
    g.tube("gold", &rim, &[0.0065], 6, m);
    for k in 0..5 {
        let (s, c) = (0.45 + f64::from(k) * 0.56).sin_cos();
        let q = mul([c, s * 0.86f64.cos(), s * 0.86f64.sin()], r0 * 1.08);
        g.tube("gold", &[q, add(mul(q, 1.10), [0.0, 0.010, 0.012]), add(mul(q, 1.16), [0.0, 0.030, 0.014])], &[0.0045, 0.003, 0.0012], 5, m);
    }
    g.node = keep;
}
/// The crest of the shell seen from above, to stand things on.
struct Ground { p: Vec<[f64; 3]>, a: usize, b: usize }
impl Ground {
    fn new() -> Self {
        let (th, be) = (linspace(-0.25, TH * 0.62, 420), linspace(-PI, PI, 73));
        // the original asked Blender, which keeps these points in single precision
        Ground { p: Grid::new(420, 73, |i, j| spiral(th[i], be[j], 0.0).map(|x| f64::from(x as f32))).p, a: 420, b: 73 }
    }
    fn height(&self, x: f64, y: f64) -> Option<f64> {
        let mut top: Option<f64> = None;
        for i in 0..self.a - 1 {
            for j in 0..self.b - 1 {
                let q = [i * self.b + j, i * self.b + j + 1, (i + 1) * self.b + j + 1, (i + 1) * self.b + j].map(|k| self.p[k]);
                if (0..2).any(|k| { let c = [x, y][k]; q.iter().all(|p| p[k] < c) || q.iter().all(|p| p[k] > c) }) { continue; }
                for [a, b, c] in [[q[3], q[0], q[1]], [q[1], q[2], q[3]]] {
                    let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                    let u = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / area;
                    let v = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / area;
                    if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                        let z = a[2] + (b[2] - a[2]) * u + (c[2] - a[2]) * v;
                        top = Some(top.map_or(z, |t| t.max(z)));
                    }
                }
            }
        }
        top
    }
}
fn terrace(g: &mut Geo, ground: &Ground, x: f64, y: f64, w: f64, d: f64, rot: f64, back: bool) -> M4 {
    let (s, c) = rot.sin_cos();
    let place = |u: f64, v: f64, k: f64| (x + c * u * w / 2.0 * k - s * v * d / 2.0 * k, y + s * u * w / 2.0 * k + c * v * d / 2.0 * k);
    let feet: Vec<_> = [-1.0, 0.0, 1.0].iter().flat_map(|u| [-1.0, 0.0, 1.0].map(|v| place(*u, v, 1.0))).map(|(x, y)| (x, y, ground.height(x, y).unwrap_or(0.0))).collect();
    let z = feet.iter().map(|f| f.2).fold(ground.height(x, y).unwrap_or(0.0), f64::max) + 0.035;
    let m = t(x, y, z) * rz(rot);
    deck(g, m, w, d);
    for (x, y, h) in feet { if h != 0.0 && z - 0.62 < h && h < z - 0.06 { g.cyl("wood", 0.015, z - h - 0.02, 8, t(x, y, h - 0.01)); } }
    for u in SIDES {
        for v in SIDES {
            let (qx, qy) = place(u, v, 0.92);
            let r = (x + c * u * w * 0.18 - s * v * d * 0.18, y + s * u * w * 0.18 + c * v * d * 0.18);
            let h = ground.height(r.0, r.1).unwrap_or(0.0);
            if h != 0.0 && 0.05 < z - 0.04 - h && z - 0.04 - h < 0.8 { g.beam("wood", [qx, qy, z - 0.04], [r.0, r.1, h], 0.022, I); }
        }
    }
    let (n, k) = ((w / 0.11) as usize, (d / 0.11) as usize);
    if back { rail(g, &(0..=n).map(|i| [-w / 2.0 + i as f64 * w / n as f64, d / 2.0 - 0.015, 0.0]).collect::<Vec<_>>(), m, &ROPE_RAIL); }
    for x in [-w / 2.0 + 0.015, w / 2.0 - 0.015] { rail(g, &(0..=k).map(|i| [x, -d / 2.0 + i as f64 * d / k as f64, 0.0]).collect::<Vec<_>>(), m, &ROPE_RAIL); }
    m
}
/// Everything that lives on the crest. Gives back where the light is.
fn town(g: &mut Geo) -> V3 {
    let ground = Ground::new();
    // lighthouse square on the summit
    let ly = -0.66;
    let lz = ground.height(0.0, ly).unwrap_or(0.0) + 0.05;
    let (m, rr) = (t(0.0, ly, lz), 0.62);
    g.lathe("stone", &[[rr * 0.55, -0.42], [rr * 0.80, -0.20], [rr * 0.97, -0.06], [rr, -0.02], [rr, 0.0], [rr * 0.97, 0.012]], 48, m);
    g.lathe_open("brass", &[[rr, -0.05], [rr * 1.03, -0.04], [rr * 1.03, -0.015], [rr, -0.005]], 48, m);
    let gate = |a: f64| SIDES.iter().any(|s| ((a + s * PI / 2.0 + PI).rem_euclid(2.0 * PI) - PI).abs() < 0.30);
    let square = Rail { h: 0.12, mat: "brass", top: "gold", sag: 0.0 };
    let mut seg: Vec<V3> = Vec::new();
    for i in 0..=41 {
        let a = f64::from(i) * 2.0 * PI / 40.0;
        if i == 41 || gate(a) {
            if seg.len() > 2 { rail(g, &seg, m, &square); }
            seg.clear();
        } else { seg.push([rr * 0.92 * a.cos(), rr * 0.92 * a.sin(), 0.012]); }
    }
    lighthouse(g, m * t(0.0, 0.0, 0.03), 1.42, 0.315, 0.195);
    let light = [0.0, ly, lz + 0.03 + 1.42 + 0.25];
    // houses fore and aft
    for (x, y, rot, w, d, h, sd, front) in [(0.05, 0.40, -0.12, 0.40, 0.34, 0.40, 1, 2), (-0.56, 0.02, -1.2, 0.30, 0.27, 0.34, 2, 1), (0.60, -0.14, 1.35, 0.32, 0.28, 0.46, 3, 1), (-0.10, -1.52, 3.05, 0.42, 0.34, 0.36, 4, 2), (0.60, -1.22, 2.0, 0.30, 0.27, 0.42, 5, 1), (-0.62, -1.14, -2.1, 0.33, 0.28, 0.32, 6, 1)] {
        let x: f64 = x;
        let m = terrace(g, &ground, x, y, w + 0.26, d + 0.30, rot, x.abs() >= 0.2);
        house(g, m * t(0.0, 0.03, 0.0), w, d, h, sd, front);
        if sd % 2 == 1 { post(g, m * t(w / 2.0 + 0.06, -d / 2.0 - 0.05, 0.0) * rz(0.6), 0.36, 0.9); } else { tree(g, m * t(w / 2.0 + 0.05, -d / 2.0 - 0.05, 0.0), 0.26, sd); }
        if sd % 3 != 0 {
            barrel(g, m * t(-w / 2.0 - 0.06, -d / 2.0 + 0.02, 0.0), 0.9);
            crate_box(g, m * t(-w / 2.0 - 0.05, d / 2.0 - 0.06, 0.0) * rz(0.3), 0.085);
        } else { tree(g, m * t(-w / 2.0 - 0.05, -d / 2.0 - 0.06, 0.0), 0.22, sd + 9); }
    }
    stairs(g, &ground);
    // paper lantern garlands
    let top = add(light, [0.0, 0.0, -0.06]);
    for (x, y, dz) in [(0.44, 0.92, 0.62), (-0.44, 0.86, 0.62), (0.86, -0.66, 0.74), (-0.86, -0.64, 0.74), (0.44, -1.72, 0.62), (-0.44, -1.70, 0.62)] {
        let Some(h) = ground.height(x, y) else { continue };
        g.tube("wood", &[[x, y, h - 0.03], [x, y, h + dz]], &[0.016, 0.011], 7, I);
        g.ball("gold", 0.020, 8, t(x, y, h + dz + 0.01));
        let a = [x, y, h + dz];
        let d = sub(a, top);
        let b = add(top, mul([d[0], d[1], 0.0], 0.36 / d[0].hypot(d[1])));
        let q: Vec<V3> = linspace(0.0, 1.0, 26).iter().map(|t| sub(add(b, mul(sub(a, b), *t)), [0.0, 0.0, 0.42 * 4.0 * t * (1.0 - t) * 0.26])).collect();
        g.tube("rope", &q, &[0.0050], 5, I);
        for k in (3..24).step_by(4) { paperlamp(g, tv(sub(q[k], [0.0, 0.0, 0.105])) * rz(k as f64), 0.80 + 0.18 * (k * 7 % 3) as f64); }
    }
    // moss and ivy
    let mut r = Rng::new(12);
    for _ in 0..(230.0 * f64::min(1.0, g.q + 0.2)) as usize {
        let t0 = r.uniform(0.7, 3.3);
        let b0 = r.sign() * r.beta(1.6, 2.6) * 1.5;
        let (p, _, n) = sframe(t0, b0, 0.0);
        if n[2] < 0.12 { continue; }
        let size = r.uniform(0.022, 0.062);
        leafball(g, frame(p, n) * s3(1.35, 1.2, 0.62), size, &mut r);
    }
    gear_and_rigging(g, lz);
    light
}
fn stairs(g: &mut Geo, ground: &Ground) {
    let n = 46;
    let st: Vec<V3> = (0..n).map(|i| {
        let u = f64::from(i) / f64::from(n - 1);
        let (x, y) = (0.20 * (u * 5.2).sin() * (1.0 - u * 0.3), -1.84 + u * 0.72);
        [x, y, ground.height(x, y).unwrap_or(1.0)]
    }).collect();
    for (i, w) in st.windows(2).enumerate() {
        let (a, d) = (w[0], sub(w[1], w[0]));
        let (yaw, dz) = (d[1].atan2(d[0]) - PI / 2.0, d[2].max(0.004));
        let k = (dz / 0.045) as usize + 1;
        for j in 0..k {
            let f = j as f64 / k as f64;
            g.box_b("stone", 0.20, 0.045 / k as f64 + 0.030, 0.030, t(a[0] + d[0] * f, a[1] + d[1] * f, a[2] + dz * f + 0.004) * rz(yaw), 0.004);
        }
        if i % 4 == 0 {
            for sx in SIDES {
                let q = add(add(a, [0.0, 0.0, 0.03]), mul([yaw.cos(), yaw.sin(), 0.0], sx * 0.11));
                g.cyl("brass", 0.008, 0.12, 7, tv(q));
                g.ball("gold", 0.012, 7, tv(add(q, [0.0, 0.0, 0.124])));
            }
        }
    }
    for sx in SIDES {
        let l: Vec<V3> = (0..st.len() - 1).step_by(2).map(|i| {
            let (a, b) = (st[i], st[i + 1]);
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            [a[0] + sx * 0.11 * (b[1] - a[1]) / len, a[1] - sx * 0.11 * (b[0] - a[0]) / len, a[2] + 0.145]
        }).collect();
        g.tube("rope", &l, &[0.0075], 6, I);
    }
}
/// The dinghy, the anchor, pipes, gauges and the telescope.
fn gear_and_rigging(g: &mut Geo, lz: f64) {
    let (p, _, n) = sframe(2.98, 0.0, 0.0);
    let q = add(p, mul(n, 0.34));
    rowboat(g, t(q[0], q[1] - 0.03, q[2] - 0.12), 0.66);
    for sx in SIDES {
        let base = spiral(2.72, sx * 0.42, 0.0);
        let c: Vec<V3> = linspace(0.0, 1.0, 14).iter().map(|t| [base[0] + (sx * 0.22 - base[0]) * t, base[1] + (q[1] - 0.03 - base[1]) * (t * PI / 2.0).sin(), base[2] + 0.46 * (t * PI * 0.62).sin()]).collect();
        g.tube("iron", &c, &linspace(0.022, 0.013, 14), 8, I);
        let e = c[13];
        g.tube("rope", &[e, [sx * 0.22, q[1] - 0.03, q[2] - 0.03]], &[0.005], 5, I);
        g.cyl("wood", 0.022, 0.02, 10, t(e[0], e[1], e[2] - 0.05) * ry(PI / 2.0));
    }
    let (p, _, n) = sframe(0.92, -1.50, 0.0);
    let m = frame_x(add(p, mul(n, 0.03)), n, [0.0, 0.0, 1.0]);
    g.tube("iron", &linspace(-1.15, 1.15, 24).iter().map(|u| [-0.17 * u.cos(), 0.20 * u.sin(), 0.0]).collect::<Vec<_>>(), &[0.017], 8, m);
    g.tube("iron", &[[-0.17, 0.0, 0.0], [0.26, 0.0, 0.0]], &[0.018], 8, m);
    g.tube("wood", &[[0.19, -0.13, 0.0], [0.19, 0.13, 0.0]], &[0.015], 8, m);
    g.torus("iron", 0.032, 0.009, 20, 6, m * t(0.29, 0.0, 0.0));
    let a0 = m.at([0.32, 0.0, 0.0]);
    let run = sub(spiral(0.86, -0.60, 0.03), a0);
    for k in 0..13 {
        let q = add(add(a0, mul(run, f64::from(k) / 12.0)), mul(n, 0.012));
        g.torus("iron", 0.024, 0.0062, 12, 5, frame_x(q, if k % 2 == 1 { cross(run, n) } else { n }, run) * s3(1.35, 0.8, 1.0));
    }
    for k in 0..3 {
        let kf = f64::from(k);
        let l: Vec<V3> = linspace(0.0, 1.35, 26).iter().map(|e| spiral(0.45 + 0.09 * kf + 0.55 * e, 1.50 + 0.13 * (e * 6.0 + kf).sin(), 0.035 + 0.02 * kf)).collect();
        g.tube(if k == 1 { "verdigris" } else { "brass" }, &l, &[0.019 - 0.003 * kf], 9, I);
        for e in [3, 12, 22] { g.lathe("gold", &[[0.021, -0.016], [0.028, -0.012], [0.028, 0.012], [0.021, 0.016]], 12, frame(l[e], sub(l[e + 1], l[e - 1]))); }
    }
    for (th0, b0, r0) in [(0.72, 1.80, 0.058), (1.18, 1.82, 0.044)] {
        let (p, along, n) = sframe(th0, b0, 0.03);
        let m = frame_x(p, n, along);
        g.cyl("brass", r0, 0.030, 28, m);
        g.cyl("linen", r0 * 0.86, 0.004, 24, m * t(0.0, 0.0, 0.030));
        g.torus("gold", r0 * 0.93, 0.006, 28, 6, m * t(0.0, 0.0, 0.030));
        g.beam("ink", [0.0, 0.0, 0.037], [r0 * 0.55, r0 * 0.35, 0.037], 0.005, m);
        for k in 0..12 { g.cube("ink", r0 * 0.16, 0.003, 0.002, m * rz(f64::from(k) * PI / 6.0) * t(r0 * 0.72, 0.0, 0.034)); }
    }
    let m = t(0.44, -0.30, lz + 0.01) * rz(2.4);
    for k in 0..3 { let (s, c) = (f64::from(k) * 2.1).sin_cos(); g.tube("wood", &[[0.0, 0.0, 0.20], [0.09 * c, 0.09 * s, 0.0]], &[0.006], 6, m); }
    let m = m * t(0.0, 0.0, 0.21) * rx(-1.15);
    g.tube("brass", &[[0.0, 0.0, -0.10], [0.0, 0.0, 0.02]], &[0.016], 10, m);
    g.tube("brass", &[[0.0, 0.0, 0.02], [0.0, 0.0, 0.15]], &[0.022], 12, m);
    g.torus("gold", 0.023, 0.004, 16, 5, m * t(0.0, 0.0, 0.15));
    g.torus("gold", 0.020, 0.004, 16, 5, m * t(0.0, 0.0, 0.02));
    g.cyl("glass", 0.018, 0.004, 12, m * t(0.0, 0.0, 0.151));
}
fn orrery(g: &mut Geo, c: V3) {
    let wide: &[(f64, f64, &str)] = &[(0.0, 0.062, "porcelain"), (2.2, 0.040, "verdigris"), (4.1, 0.050, "indigo")];
    let second: &[(f64, f64, &str)] = &[(0.9, 0.075, "indigo"), (3.6, 0.038, "cloth")];
    for (node, mat, rr, tx, tz, planets) in [("Ring1", "brass", 0.80, 1.22, 0.3, wide), ("Ring2", "gold", 0.93, 0.62, 1.9, second), ("Ring3", "brass", 1.06, 0.24, 0.2, wide)] {
        g.enter(node, c);
        let m = tv(c) * rz(tz) * rx(tx);
        let (a, w, h) = (around(0.0, 2.0 * PI, g.n(120.0)), 0.030, 0.0085);
        let cut = [(-h, -w), (h, -w), (h, w), (-h, w)];
        g.grid(mat, &Grid::new(a.len(), 4, |i, j| [(rr + cut[j].0) * a[i].cos(), (rr + cut[j].0) * a[i].sin(), cut[j].1]), m, Wrap { smooth: false, ..BOTH });
        for z in [-w, w] { g.torus("gold", rr, 0.0105, 120, 6, m * t(0.0, 0.0, z)); }
        for q in 0..72 {
            let (y, z, low) = if q % 6 != 0 { (0.008, 0.030, -0.015) } else { (0.013, 0.046, -0.023) };
            g.box_b(if node == "Ring2" { "ink" } else { "gold" }, 0.004, y, z, m * rz(f64::from(q) * 2.0 * PI / 72.0) * t(rr + h, 0.0, low), 0.001);
        }
        for q in 0..12 { star(g, m * rz(f64::from(q) * PI / 6.0 + 0.13) * t(rr + h + 0.006, 0.0, 0.0) * ry(PI / 2.0), 0.020); }
        for (an, r0, mat) in planets {
            let n = m * rz(*an) * t(rr, 0.0, 0.0);
            g.ball(mat, *r0, 22, n);
            g.torus("gold", r0 * 1.02, 0.0045, 28, 5, n * rx(0.35));
            if *r0 > 0.06 {
                g.torus_flat("gold", r0 * 1.75, 0.0065, 40, 5, n * rx(0.9), 0.4);
                g.torus_flat("brass", r0 * 1.48, 0.0040, 40, 5, n * rx(0.9), 0.4);
            }
            if *r0 < 0.045 {
                g.torus("gold", r0 * 1.35, 0.003, 20, 5, n * ry(0.8));
                g.ball("gold", 0.010, 8, n * ry(0.8) * t(r0 * 1.35, 0.0, 0.0));
            }
        }
    }
    g.node = "Shell";
    let m = tv(add(c, [0.0, 0.0, -0.24]));
    g.torus("brass", 1.02, 0.014, 120, 8, m);
    g.torus("gold", 1.02, 0.005, 120, 5, m * t(0.0, 0.0, 0.017));
    for i in 0..8 { lantern(g, m * rz(f64::from(i) * PI / 4.0) * t(1.02, 0.0, -0.150), 0.95); }
    for i in 0..4 {
        // brackets that carry the outer ring
        let (sn, cs) = (f64::from(i) * PI / 2.0 + PI / 4.0).sin_cos();
        let p: Vec<V3> = linspace(0.0, 1.0, 14).iter().map(|t| { let r = 0.36 + 0.66 * t; add(c, [r * cs, r * sn, -0.24 - 0.11 * (t * PI).sin()]) }).collect();
        g.tube("brass", &p, &linspace(0.013, 0.008, 14), 8, I);
        g.ball("gold", 0.019, 9, tv(add(c, [1.02 * cs, 1.02 * sn, p[13][2] - c[2]])));
    }
}
pub const SR: [f64; 2] = [3.35, 4.55];
pub const SC: [f64; 2] = [0.0, -0.35];
/// Height of the display sea; the `sea` texture uses it too, so the foam sits on the crests.
pub fn sea_height(x: f64, y: f64) -> f64 {
    let mut h = 0.0;
    for (a, f, am, ph) in [(0.35f64, 1.55f64, 0.115, 0.0), (1.25, 2.4, 0.060, 1.3), (2.3, 3.7, 0.032, 2.1), (-0.7, 5.6, 0.018, 0.4), (0.9, 9.0, 0.008, 3.3)] {
        let k = f.powf(0.3);
        let u = (x * a.cos() + y * a.sin()) * f + ph + 0.35 * (x * 0.9 * k + ph).sin() + 0.3 * (y * 0.7 * k).sin();
        h += am * (2.0 * (1.0 - u.sin().abs()) * (0.5 + 0.5 * (u * 0.5).cos()) - 0.5);
    }
    let e = ((x - SC[0]) / SR[0]).hypot((y - SC[1]) / SR[1]);
    let u = (x / 0.95).hypot((y + 0.75) / 2.95);
    let calm = 1.0 / (1.0 + ((1.02 - u) * 13.0).exp());
    let wake = 0.050 * (-((u - 1.10) / 0.055).powi(2)).exp();
    (h * calm + wake) * ((1.0 - e) * 5.5).clamp(0.0, 1.0).powf(0.7)
}
fn base(g: &mut Geo) {
    g.node = "Base";
    let r: Vec<f64> = linspace(0.0, 1.0, g.n(170.0)).iter().skip(1).map(|r| r.powf(0.8)).collect();
    let a = around(0.0, 2.0 * PI, g.n(420.0));
    let flat = |i: usize, j: usize| [r[i % r.len()] * a[j % a.len()].cos(), r[i % r.len()] * a[j % a.len()].sin()];
    let sea = Grid::new(r.len(), a.len(), |i, j| { let p = flat(i, j); let (x, y) = (SC[0] + SR[0] * p[0], SC[1] + SR[1] * p[1]); [x, y, sea_height(x, y) - 0.004] });
    g.grid_uv("sea", &sea, I, RING, |i, j| flat(i, j).map(|v| v * 0.5 + 0.5));
    let edge = |k: f64, z: f64, a: f64| [SC[0] + (SR[0] + k) * a.cos(), SC[1] + (SR[1] + k) * a.sin(), z];
    for (mat, cut) in [
        ("brass", &[(-0.02, -0.05), (0.0, -0.02), (0.05, -0.012), (0.075, -0.04), (0.06, -0.075), (0.03, -0.09)][..]),
        ("wood", &[(0.03, -0.09), (0.06, -0.10), (0.06, -0.16), (-0.02, -0.20), (-0.03, -0.34), (0.10, -0.38), (0.13, -0.41), (0.13, -0.47), (0.10, -0.50), (-1.5, -0.50)]),
    ] { g.grid(mat, &Grid::new(cut.len(), a.len(), |i, j| edge(cut[i].0, cut[i].1, a[j])), I, RING); }
    for z in [-0.21, -0.325] { g.hoop("gold", &a.iter().map(|a| edge(-0.015, z, *a)).collect::<Vec<_>>(), 0.012, 7, I); }
    for i in 0..56 {
        let an = f64::from(i) * 2.0 * PI / 56.0;
        let m = frame_x(edge(-0.02, -0.268, an), [an.cos() / SR[0], an.sin() / SR[1], 0.0], [0.0, 0.0, 1.0]) * t(0.0, 0.0, 0.004);
        if i % 2 == 1 { star(g, m, 0.036); } else { g.torus("gold", 0.026, 0.0055, 20, 5, m); }
    }
    // spray beads thrown off the crests
    let mut r = Rng::new(2);
    for _ in 0..700 {
        let an = r.random() * 2.0 * PI;
        let q = r.uniform(0.12, 0.97).sqrt();
        let (x, y) = (SC[0] + SR[0] * q * an.cos(), SC[1] + SR[1] * q * an.sin());
        let h = sea_height(x, y);
        if h > 0.055 {
            let size = r.uniform(0.006, 0.020);
            let p = [x + r.normal(0.0, 0.03), y + r.normal(0.0, 0.03), h - 0.03 + r.normal(0.0, 0.030).abs()];
            g.ball("porcelain", size, 7, tv(p));
        }
    }
}
/// Builds the whole piece. Gives back where the lighthouse lamp is.
pub fn build(g: &mut Geo, with_base: bool) -> V3 {
    crawler(g);
    head(g);
    g.node = "Shell";
    shell_mesh(g);
    for s in SIDES { rosewindow(g, s); }
    portholes(g);
    let light = town(g);
    orrery(g, light);
    if with_base { base(g); }
    light
}
