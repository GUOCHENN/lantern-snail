//! Architecture kit: windows, houses, the lighthouse, lanterns, trees. Local space: z up, front = -y.
use crate::{geo::*, math::*, rng::Rng};

fn arch(w: f64, h: f64) -> Vec<[f64; 2]> {
    let mut p = vec![[-w / 2.0, 0.0], [w / 2.0, 0.0]];
    p.extend(linspace(0.0, PI, 10).iter().map(|t| [w / 2.0 * t.cos(), h - w / 2.0 + w / 2.0 * t.sin()]));
    p
}
/// Stands an outline drawn in x and y up as a wall that faces -y.
const WALL: M4 = M4([[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0]]);

fn window(g: &mut Geo, m: M4, w: f64, h: f64, frame: &'static str, shut: Option<&'static str>) {
    g.prism("glow", &arch(w, h), 0.012, m * WALL);
    let p: Vec<V3> = arch(w + 0.012, h + 0.006).iter().map(|o| [o[0], -0.014, o[1]]).collect();
    g.hoop(frame, &p, w * 0.085, 5, m);
    g.cube(frame, w * 0.09, 0.014, h * 0.97, m * t(0.0, -0.017, 0.0));
    g.cube(frame, w, 0.014, w * 0.08, m * t(0.0, -0.017, h * 0.42));
    g.cube(frame, w * 1.45, 0.045, w * 0.13, m * t(0.0, -0.02, -w * 0.13));
    let Some(shut) = shut else { return };
    for sx in [-1.0, 1.0] {
        let m = m * t(sx * w * 0.56, -0.012, 0.0) * rz(-sx * 0.45) * t(sx * w * 0.24, 0.0, 0.0);
        g.cube(shut, w * 0.46, 0.012, h * 0.82, m);
        for i in 0..5 { g.cube(shut, w * 0.36, 0.010, h * 0.055, m * t(0.0, -0.008, h * (0.10 + 0.13 * f64::from(i)))); }
    }
}
fn door(g: &mut Geo, m: M4, w: f64, h: f64) {
    g.prism("wood", &arch(w, h), 0.022, m * WALL);
    let p: Vec<V3> = arch(w + 0.03, h + 0.015)[1..].iter().map(|o| [o[0], -0.018, o[1]]).collect();
    g.tube("stone", &p, &[w * 0.13], 6, m);
    for i in [-1.0, 0.0, 1.0] { g.cube("wood", w * 0.26, 0.012, h * 0.80, m * t(i * w * 0.29, -0.026, 0.01)); }
    g.ball("brass", w * 0.06, 8, m * t(w * 0.30, -0.042, h * 0.45));
    g.cube("stone", w * 1.7, 0.09, 0.022, m * t(0.0, -0.045, -0.022));
    for z in [0.22, 0.68] { g.cube("iron", w * 0.8, 0.006, h * 0.04, m * t(0.0, -0.034, h * z)); }
}
pub fn lantern(g: &mut Geo, m: M4, s: f64) {
    let m = m * s1(s);
    g.lathe("lamp", &[[0.012, 0.02], [0.020, 0.035], [0.020, 0.060], [0.010, 0.075]], 10, m);
    g.lathe_flat("brass", &[[0.0, 0.0], [0.030, 0.0], [0.033, 0.008], [0.022, 0.016]], 6, m);
    g.lathe_flat("brass", &[[0.036, 0.078], [0.040, 0.084], [0.020, 0.104], [0.008, 0.112], [0.006, 0.125]], 6, m);
    for i in 0..6 {
        let (sn, c) = (f64::from(i) * PI / 3.0).sin_cos();
        g.tube("brass", &[[0.028 * c, 0.028 * sn, 0.012], [0.033 * c, 0.033 * sn, 0.082]], &[0.0022], 4, m);
    }
    g.torus("brass", 0.010, 0.0025, 12, 5, m * t(0.0, 0.0, 0.134) * rx(PI / 2.0));
}
pub fn paperlamp(g: &mut Geo, m: M4, s: f64) {
    let m = m * s1(s);
    let p: Vec<_> = linspace(-1.0, 1.0, 13).iter().enumerate()
        .map(|(i, t)| [0.05 * (1.0 - 0.92 * t * t).max(0.0).sqrt() * (1.0 + 0.035 * (i % 2) as f64), 0.05 + 0.045 * t]).collect();
    g.lathe("paper", &p, 14, m);
    g.cyl("ink", 0.018, 0.008, 10, m * t(0.0, 0.0, 0.092));
    g.cyl("ink", 0.018, 0.008, 10, m * t(0.0, 0.0, -0.002));
    g.tube("cloth", &[[0.0; 3], [0.0, 0.0, -0.05]], &[0.004, 0.007], 5, m);
}
pub fn post(g: &mut Geo, m: M4, h: f64, s: f64) {
    g.cyl("iron", 0.020 * s, 0.03, 8, m);
    g.tube("iron", &[[0.0; 3], [0.0, 0.0, h]], &[0.011 * s, 0.007 * s], 7, m);
    let arm = |t: f64| [0.0, -0.11 * s * (t * PI * 0.62).sin(), h + 0.055 * s * (t * PI).sin()];
    g.tube("iron", &linspace(0.0, 1.0, 12).into_iter().map(arm).collect::<Vec<_>>(), &[0.006 * s], 6, m);
    let e = arm(1.0);
    lantern(g, m * t(0.0, e[1], e[2] - 0.145 * s), s);
    g.ball("brass", 0.013 * s, 8, m * t(0.0, 0.0, h));
}
pub struct Rail { pub h: f64, pub mat: &'static str, pub top: &'static str, pub sag: f64 }
pub const ROPE_RAIL: Rail = Rail { h: 0.10, mat: "wood", top: "rope", sag: 0.02 };
pub fn rail(g: &mut Geo, pts: &[V3], m: M4, r: &Rail) {
    for p in pts {
        g.cyl(r.mat, 0.0085, r.h, 6, m * tv(*p));
        g.ball(r.mat, 0.012, 7, m * tv(add(*p, [0.0, 0.0, r.h + 0.004])));
    }
    for z in [0.92, 0.5] {
        let mut l: Vec<V3> = pts.windows(2).flat_map(|w| around(0.0, 1.0, 6).into_iter()
            .map(|t| add(add(w[0], mul(sub(w[1], w[0]), t)), [0.0, 0.0, r.h * z - r.sag * 4.0 * t * (1.0 - t)]))).collect();
        l.push(add(pts[pts.len() - 1], [0.0, 0.0, r.h * z]));
        g.tube(r.top, &l, &[0.0045], 5, m);
    }
}
/// A gable roof with its ridge along x, laid with half-round glazed tiles.
fn tileroof(g: &mut Geo, m: M4, w: f64, d: f64, h: f64) {
    let (mat, over) = ("indigo", 0.045);
    let wide = w + 2.0 * over;
    for sg in [-1.0, 1.0] {
        let l = (d / 2.0 + over).hypot(h * (1.0 + 2.0 * over / d));
        let m = m * t(0.0, 0.0, h) * if sg > 0.0 { rz(PI) } else { I } * rx(h.atan2(d / 2.0)) * t(0.0, -l, 0.0);
        g.cube(mat, wide, l, 0.012, m * t(0.0, l / 2.0, -0.012));
        let n = 4.max((wide / 0.034) as usize);
        let rows = 3.max((l / 0.062) as usize);
        let a = linspace(0.0, PI, 6);
        let end: Vec<_> = a.iter().map(|t| [0.0125 * t.cos(), 0.0125 * t.sin()]).collect();
        for i in 0..=n {
            let x = -(w / 2.0 + over) + i as f64 * wide / n as f64;
            for r in 0..rows {
                let y0 = r as f64 * l / rows as f64;
                let q = Grid::new(2, 6, |e, j| {
                    let (e, k) = (e as f64, 1.0 - 0.10 * e as f64);
                    [x + 0.0125 * k * a[j].cos(), y0 + e * (l / rows as f64 * 1.12), 0.002 + 0.0125 * a[j].sin() * k + (1.0 - e) * 0.004]
                });
                g.grid(mat, &q, m, OPEN);
                if r == 0 { g.prism("gold", &end, 0.004, m * t(x, y0, 0.006) * WALL); }
            }
        }
        g.cube("wood", wide + 0.01, 0.018, 0.026, m * t(0.0, 0.008, -0.036));
    }
    let ridge: Vec<V3> = linspace(-1.0, 1.0, 17).iter().map(|t| [t * (w / 2.0 + over + 0.01), 0.0, h + 0.012 + 0.045 * t.abs().powf(3.2)]).collect();
    g.tube(mat, &ridge, &[0.021], 8, m);
    for s in [-1.0, 1.0] { g.ball("gold", 0.017, 9, m * t(s * (w / 2.0 + over + 0.012), 0.0, h + 0.062)); }
}
pub fn house(g: &mut Geo, m: M4, w: f64, d: f64, h: f64, seed: u64, front: usize) {
    let mut r = Rng::new(seed);
    let (rh, top, bw) = (d * 0.62, h + 0.03, 0.018);
    g.cube("stone", w + 0.03, d + 0.03, 0.045, m * t(0.0, 0.0, -0.01));
    g.box_b("plaster", w, d, h, m * t(0.0, 0.0, 0.03), 0.006);
    let sides = [-1.0, 1.0];
    for sx in sides { g.prism("plaster", &[[-d / 2.0, 0.0], [d / 2.0, 0.0], [0.0, rh]], 0.02, m * t(sx * (w / 2.0 - 0.010) - 0.01, 0.0, top) * rz(PI / 2.0) * WALL); }
    // the timber frame
    for sx in sides { for sy in sides { g.box_b("wood", bw, bw, h, m * t(sx * w / 2.0, sy * d / 2.0, 0.03), 0.003); } }
    for sy in sides {
        for z in [0.03, 0.03 + h * 0.52, top - bw] { g.box_b("wood", w, bw * 0.8, bw, m * t(0.0, sy * d / 2.0, z), 0.003); }
        for sx in sides { g.beam("wood", [sx * w / 2.0, sy * d / 2.0, 0.05], [sx * w * 0.24, sy * d / 2.0, 0.03 + h * 0.5], bw * 0.7, m); }
    }
    for sx in sides {
        for z in [0.03 + h * 0.52, top - bw] { g.box_b("wood", bw * 0.8, d, bw, m * t(sx * w / 2.0, 0.0, z), 0.003); }
        for sy in sides { g.beam("wood", [sx * w / 2.0, sy * d / 2.0, top], [sx * w / 2.0, 0.0, top + rh], bw, m); }
        let (ww, m) = (0.075f64.min(d * 0.26), m * rz(sx * PI / 2.0));
        window(g, m * t(0.0, -w / 2.0 - 0.004, 0.03 + h * 0.60), ww, h * 0.30, "wood", Some("verdigris"));
        window(g, m * t(0.0, -w / 2.0 - 0.008, top + rh * 0.16), ww * 0.62, rh * 0.34, "wood", None);
    }
    let (ww, dw, wide) = (0.08f64.min(w * 0.2), 0.085f64.min(w * 0.24), front as f64);
    door(g, m * t(if front > 1 { -w * 0.2 } else { 0.0 }, -d / 2.0 - 0.003, 0.03), dw, h * 0.46);
    if front > 1 { window(g, m * t(w * 0.22, -d / 2.0 - 0.004, 0.03 + h * 0.13), ww, h * 0.29, "wood", Some("verdigris")); }
    for i in 0..front { window(g, m * t((i as f64 - (wide - 1.0) / 2.0) * w * 0.46, -d / 2.0 - 0.004, 0.03 + h * 0.60), ww * 0.9, h * 0.28, "wood", (front < 3).then_some("verdigris")); }
    window(g, m * rz(PI) * t(0.0, -d / 2.0 - 0.004, 0.03 + h * 0.58), ww, h * 0.30, "wood", Some("verdigris"));
    // flower box, lantern, chimney
    let fx = if front == 1 { 0.0 } else { -(wide - 1.0) / 2.0 * w * 0.46 };
    g.cube("wood", ww * 1.5, 0.03, 0.022, m * t(fx, -d / 2.0 - 0.030, 0.03 + h * 0.545));
    for i in 0..7 {
        let size = 0.010 + 0.004 * r.random();
        let y = -d / 2.0 - 0.032 + r.normal(0.0, 0.005);
        let z = 0.03 + h * 0.575 + 0.008 * r.random();
        g.ball(if i % 2 == 1 { "moss" } else { "cloth" }, size, 7, m * t(fx + (f64::from(i) - 3.0) * ww * 0.2, y, z));
    }
    lantern(g, m * t(-w * 0.2 + dw, -d / 2.0 - 0.035, 0.03 + h * 0.42), 0.62);
    g.tube("iron", &[[-w * 0.2 + dw, -d / 2.0, 0.03 + h * 0.42 + 0.09], [-w * 0.2 + dw, -d / 2.0 - 0.035, 0.03 + h * 0.42 + 0.092]], &[0.003], 5, m);
    tileroof(g, m * t(0.0, 0.0, top), w, d, rh);
    let c = m * t(w * 0.27, d * 0.20, top + rh * 0.35);
    g.box_b("stone", 0.06, 0.06, rh, c, 0.004);
    g.cube("stone", 0.078, 0.078, 0.018, c * t(0.0, 0.0, rh));
    g.cyl("verdigris", 0.014, 0.06, 8, c * t(0.0, 0.0, rh + 0.015));
    g.lathe("verdigris", &[[0.024, 0.075], [0.026, 0.08], [0.004, 0.10]], 8, c * t(0.0, 0.0, rh));
}
pub fn tree(g: &mut Geo, m: M4, h: f64, seed: u64) {
    let mut r = Rng::new(seed);
    g.lathe("porcelain", &[[0.030, 0.0], [0.040, 0.005], [0.052, 0.055], [0.056, 0.06], [0.056, 0.068], [0.046, 0.068]], 14, m);
    g.cyl("moss", 0.046, 0.012, 12, m * t(0.0, 0.0, 0.055));
    g.torus("indigo", 0.0465, 0.004, 20, 5, m * t(0.0, 0.0, 0.03));
    let m = m * t(0.0, 0.0, 0.06);
    let a = r.random() * 6.0;
    let path: Vec<V3> = linspace(0.0, 1.0, 9).iter().map(|t| [0.10 * h * (t * 5.0 + a).sin() * t, 0.10 * h * (t * 4.0 + a).cos() * t, t * h * 0.8]).collect();
    let thick: Vec<f64> = linspace(0.013, 0.005, 9).iter().map(|k| k * (h / 0.3).powf(0.7)).collect();
    g.tube("wood", &path, &thick, 7, m);
    for i in 0..6 {
        let k = path[r.integers(4, 9) as usize];
        let (sn, c) = (f64::from(i) * 2.4 + a).sin_cos();
        let d = mul([c, sn, 0.35], h * r.uniform(0.18, 0.36));
        let e = add(k, d);
        g.tube("wood", &[k, add(add(k, mul(d, 0.5)), [0.0, 0.0, 0.01]), e], &[0.005, 0.004, 0.003], 5, m);
        for _ in 0..4 {
            let q = add(e, r.normal3(h * 0.055));
            let size = h * r.uniform(0.07, 0.12);
            leafball(g, m * tv(q), size, &mut r);
        }
    }
    for _ in 0..4 {
        let q = add(path[8], r.normal3(h * 0.05));
        leafball(g, m * tv(q), h * 0.12, &mut r);
    }
}
pub fn leafball(g: &mut Geo, m: M4, size: f64, r: &mut Rng) {
    let n = g.n_min(46.0, 14);
    g.ball("moss", size * 0.86, 8, m * s3(1.0, 1.0, 0.72));
    let s = size * 0.34;
    let mut v = Vec::with_capacity(n * 4);
    for i in 0..n {
        let i = i as f64 + 0.5;
        let (sp, cp) = (1.0 - 2.0 * i / n as f64).acos().sin_cos();
        let (st, ct) = (PI * (1.0 + 5f64.sqrt()) * i).sin_cos();
        let q = [ct * sp, st * sp, cp * 0.72];
        let z = add(unit(q), r.normal3(0.35));
        let leaf = frame_x(mul(q, size * 0.9), z, r.normal3(1.0));
        v.extend([[0.0, -s, 0.0], [s * 0.5, 0.0, s * 0.16], [0.0, s, 0.0], [-s * 0.5, 0.0, s * 0.16]].map(|p| leaf.at(p)));
    }
    let f = (0..4 * n as u32).collect();
    g.add("moss", v, f, 4, None, m, false);
}
/// Tapered tower, spiral ribbon, bracketed gallery, glazed lantern room and copper dome.
pub fn lighthouse(g: &mut Geo, m: M4, h: f64, r0: f64, r1: f64) {
    let rad = |z: f64| r1 + (r0 - r1) * (1.0 - z / h).max(0.0).powf(1.6);
    g.lathe("stone", &[[r0 * 1.22, -0.05], [r0 * 1.24, 0.02], [r0 * 1.12, 0.045], [r0 * 1.10, 0.09], [r0 * 1.02, 0.10]], 36, m);
    g.lathe("porcelain", &linspace(0.0, h, 24).iter().map(|z| [rad(*z), z + 0.05]).collect::<Vec<_>>(), 56, m);
    let steps = linspace(0.0, 1.0, g.n(150.0));
    for off in [0.0, PI] {
        let wd = 0.052 * h;
        let on = |t: f64, e: f64, o: f64| {
            let (s, c) = (t * 2.4 * 2.0 * PI + off).sin_cos();
            let z = 0.12 + t * (h - 0.16) + e * wd;
            let q = rad(z.clamp(0.0, h)) + o;
            [q * c, q * s, z + 0.05]
        };
        let cut = [(-1.0, 0.0), (-0.94, 0.010), (0.0, 0.013), (0.94, 0.010), (1.0, 0.0)];
        g.grid("indigo", &Grid::new(steps.len(), 5, |i, j| on(steps[i], cut[j].0, cut[j].1)), m, OPEN);
        for e in [-1.06, 1.06] { g.tube("gold", &steps.iter().map(|t| on(*t, e, 0.004)).collect::<Vec<_>>(), &[0.0042], 5, m); }
    }
    for i in 0..5 {
        let i = f64::from(i);
        let (z, a) = (0.36 + i * (h - 0.55) / 4.3, -PI / 2.0 + i * 1.35);
        window(g, m * t(0.0, 0.0, z) * rz(a + PI / 2.0) * t(0.0, -rad(z) - 0.002, 0.0), 0.062, 0.13, "brass", None);
    }
    door(g, m * t(0.0, -r0, 0.055), 0.13, 0.25);
    let z = h + 0.05;
    // gallery
    let r2 = r1 * 1.95;
    for i in 0..16 {
        let m = m * rz(f64::from(i) * PI / 8.0);
        let q: Vec<V3> = linspace(0.0, 1.0, 8).iter().map(|t| [r1 * 0.98 + (r2 * 0.88 - r1) * (1.0 - (t * PI / 2.0).cos()), 0.0, z - 0.12 + 0.11 * (t * PI / 2.0).sin()]).collect();
        g.tube("brass", &q, &[0.0095], 6, m);
        g.torus("brass", 0.018, 0.004, 12, 5, m * t(r1 + 0.045, 0.0, z - 0.035) * rx(PI / 2.0));
    }
    g.lathe_open("brass", &[[r1 * 0.9, z - 0.012], [r2 * 0.97, z - 0.012], [r2, z], [r2, z + 0.014], [r2 * 0.97, z + 0.02], [r1 * 0.9, z + 0.02]], 48, m);
    g.lathe_open("wood", &[[r1 * 0.8, z + 0.021], [r2 * 0.95, z + 0.021], [r2 * 0.95, z + 0.026], [r1 * 0.8, z + 0.026]], 48, m);
    let post = |i: i32| m * rz(f64::from(i) * 2.0 * PI / 24.0);
    for i in 0..24 { g.tube("brass", &[[0.0; 3], [0.0, 0.0, 0.13]], &[if i % 4 != 0 { 0.0042 } else { 0.007 }], 5, post(i) * t(r2 * 0.94, 0.0, z + 0.02)); }
    for (up, thick) in [(0.13, 0.0075), (0.09, 0.0035), (0.05, 0.0035)] { g.torus("brass", r2 * 0.94, thick, 56, 6, m * t(0.0, 0.0, z + 0.02 + up)); }
    for i in (0..24).step_by(4) { g.ball("gold", 0.013, 8, post(i) * t(r2 * 0.94, 0.0, z + 0.168)); }
    // lantern room
    let (rl, hh) = (r1 * 0.92, 0.30);
    g.lathe("verdigris", &[[rl * 1.08, z + 0.02], [rl * 1.10, z + 0.05], [rl * 1.02, z + 0.07]], 24, m);
    for i in 0..8 {
        let a = f64::from(i) * PI / 4.0 + PI / 8.0;
        let b = a + PI / 4.0;
        let (p, q) = ([rl * a.cos(), rl * a.sin()], [rl * b.cos(), rl * b.sin()]);
        g.box_b("brass", 0.016, 0.016, hh, m * t(p[0], p[1], z + 0.06) * rz(a), 0.003);
        if g.q > 0.6 {
            let pts = [[p[0], p[1], z + 0.08], [q[0], q[1], z + 0.08], [q[0], q[1], z + 0.05 + hh], [p[0], p[1], z + 0.05 + hh]];
            let o = mul(unit([p[0] + q[0], p[1] + q[1], 0.0]), 0.003);
            let v: Vec<V3> = pts.iter().map(|p| sub(*p, o)).chain(pts.iter().map(|p| add(*p, o))).collect();
            g.hull("glass", &v, &[[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]].map(|f| f.to_vec()), m);
        }
        for f in [0.36, 0.68] { g.beam("brass", [p[0], p[1], z + 0.06 + hh * f], [q[0], q[1], z + 0.06 + hh * f], 0.006, m); }
        let c = [p[0] + (q[0] - p[0]) * 0.5, p[1] + (q[1] - p[1]) * 0.5];
        g.beam("brass", [c[0], c[1], z + 0.06], [c[0], c[1], z + 0.06 + hh], 0.006, m);
    }
    // the Fresnel lens turns on its own
    let c = m * t(0.0, 0.0, z + 0.2);
    let keep = g.enter("Lens", c.origin());
    g.ball("lamp", 0.040, 16, c);
    for i in -4..=4 {
        let i = f64::from(i);
        let rr = 0.098 * (i * 0.27).cos();
        if g.q > 0.6 { g.torus_flat("glass", rr, 0.0115, 48, 6, c * t(0.0, 0.0, i * 0.022), 0.8); } else { g.torus("glow", rr, 0.007, 32, 5, c * t(0.0, 0.0, i * 0.022)); }
    }
    for i in 0..4 {
        let (s, k) = (f64::from(i) * PI / 2.0).sin_cos();
        g.tube("brass", &[[0.104 * k, 0.104 * s, -0.115], [0.115 * k, 0.115 * s, 0.0], [0.104 * k, 0.104 * s, 0.115]], &[0.005], 6, c);
    }
    for s in [-1.0, 1.0] { g.torus("brass", 0.098, 0.007, 40, 6, c * t(0.0, 0.0, s * 0.115)); }
    g.cyl("brass", 0.03, 0.075, 12, m * t(0.0, 0.0, z + 0.02));
    g.node = keep;
    let zd = z + 0.05 + hh;
    let dome = [[1.30, 0.0], [1.34, 0.012], [1.16, 0.035], [1.10, 0.07], [0.98, 0.12], [0.74, 0.17], [0.42, 0.21], [0.20, 0.24], [0.17, 0.29], [0.24, 0.30], [0.10, 0.33]].map(|[r, up]| [rl * r, zd + up]);
    g.lathe("verdigris", &dome, 48, m);
    for i in 0..16 {
        let (s, c) = (f64::from(i) * PI / 8.0).sin_cos();
        g.tube("brass", &dome[2..9].iter().map(|p| [p[0] * c * 1.01, p[0] * s * 1.01, p[1] + 0.002]).collect::<Vec<_>>(), &[0.0055], 5, m);
    }
    g.torus("gold", rl * 1.33, 0.009, 48, 6, m * t(0.0, 0.0, zd + 0.006));
    // the moon vane
    let v = m * t(0.0, 0.0, zd + 0.33);
    let keep = g.enter("Vane", v.origin());
    g.tube("gold", &[[0.0, 0.0, -0.01], [0.0, 0.0, 0.20]], &[0.008, 0.004], 7, v);
    g.ball("gold", 0.020, 12, v * t(0.0, 0.0, 0.03));
    let outer: Vec<_> = linspace(0.62, 2.0 * PI - 0.62, 40).iter().map(|a| [0.062 * a.cos(), 0.062 * a.sin()]).collect();
    let mut inner: Vec<_> = linspace(2.0 * PI - 0.86, 0.86, 40).iter().map(|b| [0.022 + 0.050 * b.cos(), 0.050 * b.sin()]).collect();
    inner.reverse();
    let moon = Grid::new(4, 40, |i, j| { let p = if i < 2 { outer[j] } else { inner[j] }; [p[0], p[1], if i == 0 || i == 3 { -0.005 } else { 0.005 }] });
    let v = v * t(0.0, 0.0, 0.225) * rz(0.5) * rx(PI / 2.0);
    g.grid("gold", &moon, v, SLAB);
    star(g, v * t(0.034, 0.0, 0.0), 0.024);
    g.node = keep;
}
pub fn star(g: &mut Geo, m: M4, r: f64) {
    let mut v: Vec<V3> = (0..16).map(|i| {
        let (s, c) = (f64::from(i) * PI / 8.0).sin_cos();
        let k = if i % 2 == 1 { r * 0.36 } else if i % 4 == 0 { r } else { r * 0.66 };
        [k * c, k * s, 0.0]
    }).collect();
    v.extend([[0.0, 0.0, r * 0.2], [0.0, 0.0, -r * 0.2]]);
    let f = (0..16).flat_map(|i| [i, (i + 1) % 16, 16]).chain((0..16).flat_map(|i| [(i + 1) % 16, i, 17])).collect();
    g.add("gold", v, f, 3, None, m, false);
}
pub fn deck(g: &mut Geo, m: M4, w: f64, d: f64) {
    let (n, th) = (3.max((w / 0.05) as usize), 0.022);
    let each = w / n as f64;
    for i in 0..n { g.box_b("wood", each * 0.93, d * (1.0 + 0.02 * ((i * 7 % 3) as f64 - 1.0)), th, m * t((i as f64 - (n as f64 - 1.0) / 2.0) * each, 0.0, -th), 0.003); }
    for sy in [-0.36, 0.36] { g.box_b("wood", w * 1.01, 0.028, 0.03, m * t(0.0, sy * d, -th - 0.03), 0.004); }
}
pub fn bell(g: &mut Geo, m: M4, s: f64) {
    let m = m * s1(s);
    g.lathe_open("brass", &[[0.0, 0.0], [0.03, -0.002], [0.055, -0.02], [0.062, -0.06], [0.072, -0.11], [0.095, -0.145], [0.10, -0.155], [0.092, -0.158], [0.078, -0.14], [0.05, -0.05], [0.0, -0.02]], 28, m);
    g.ball("brass", 0.018, 10, m * t(0.0, 0.0, -0.150));
    g.tube("brass", &[[0.0, 0.0, -0.02], [0.0, 0.0, -0.15]], &[0.005], 5, m);
    g.torus("brass", 0.018, 0.006, 14, 6, m * t(0.0, 0.0, 0.014) * rx(PI / 2.0));
    g.torus("gold", 0.0735, 0.004, 30, 5, m * t(0.0, 0.0, -0.108));
}
pub fn barrel(g: &mut Geo, m: M4, s: f64) {
    let m = m * s1(s);
    g.lathe("wood", &[[0.045, 0.0], [0.055, 0.04], [0.058, 0.065], [0.055, 0.09], [0.045, 0.13]], 14, m);
    for z in [0.022, 0.108] { g.torus_flat("iron", 0.0515, 0.004, 18, 5, m * t(0.0, 0.0, z), 1.6); }
}
pub fn crate_box(g: &mut Geo, m: M4, s: f64) {
    g.box_b("wood", s * 0.92, s * 0.92, s * 0.92, m * t(0.0, 0.0, s * 0.04), 0.003);
    for a in 0..4 {
        let m = m * rz(f64::from(a) * PI / 2.0) * t(0.0, -s * 0.47, 0.0);
        for z in [0.0, s * 0.86] { g.box_b("wood", s, s * 0.08, s * 0.14, m * t(0.0, 0.0, z), 0.002); }
        for x in [-1.0, 1.0] { g.box_b("wood", s * 0.14, s * 0.08, s, m * t(x * s * 0.43, 0.0, 0.0), 0.002); }
        g.beam_wh("wood", [-s * 0.4, -0.001, s * 0.12], [s * 0.4, -0.001, s * 0.88], s * 0.10, s * 0.06, m);
    }
}
pub fn rowboat(g: &mut Geo, m: M4, l: f64) {
    let (ts, us, hz) = (linspace(-1.0, 1.0, 17), linspace(-1.0, 1.0, 9), l * 0.17);
    let surf = |i: usize, j: usize, o: f64| {
        let (ti, (s, c)) = (ts[i], (us[j] * PI / 2.0).sin_cos());
        let w = l * 0.21 * (1.0 - ti.abs().powf(2.6)).max(0.0).powf(0.75) + 1e-4;
        [ti * l / 2.0 * (1.0 - o * 0.08), w * (1.0 - o * 0.10) * s, hz * (1.0 - c) + 0.30 * hz * ti.abs().powi(3) + o * 0.012]
    };
    g.grid("indigo", &Grid::new(17, 18, |i, j| if j < 9 { surf(i, j, 0.0) } else { surf(i, 17 - j, 1.0) }), m, RING);
    let line = |j: usize, drop: f64| (0..17).map(|i| sub(surf(i, j, 0.0), [0.0, 0.0, drop])).collect::<Vec<_>>();
    for j in [0, 8] { g.tube("gold", &line(j, 0.0), &[0.007], 6, m); }
    g.tube("wood", &line(4, 0.004), &[0.009], 6, m);
    for x in [-0.22f64, 0.05, 0.26] { g.cube("wood", 0.045, l * 0.36 * (1.0 - (x * 2.0).abs().powf(2.6)).powf(0.75), 0.010, m * t(x * l, 0.0, hz * 0.72)); }
}
