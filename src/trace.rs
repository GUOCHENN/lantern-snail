//! The studio: a path tracer for the sculpture, its lamps and the paper moon. No graphics card needed.
use crate::{bvh::{Bvh, Hit}, look::{self, C3, Guide}, math::{M4, V3 as D3}, mesh::{Camera, MATERIALS, Model}, paint::Texture};
use rayon::prelude::*;
use std::f32::consts::{PI, TAU};

type V = [f32; 3];
fn add(a: V, b: V) -> V { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn sub(a: V, b: V) -> V { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn mul(a: V, k: f32) -> V { [a[0] * k, a[1] * k, a[2] * k] }
fn by(a: V, b: V) -> V { [a[0] * b[0], a[1] * b[1], a[2] * b[2]] }
fn dot(a: V, b: V) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V, b: V) -> V { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn unit(a: V) -> V { mul(a, 1.0 / dot(a, a).sqrt().max(1e-20)) }
fn lum(c: V) -> f32 { 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2] }
fn flat(p: D3) -> V { p.map(|x| x as f32) }
fn basis(n: V) -> (V, V) {
    let s = 1f32.copysign(n[2]);
    let a = -1.0 / (s + n[2]);
    let b = n[0] * n[1] * a;
    ([1.0 + s * n[0] * n[0] * a, s * b, -s * n[0]], [b, s + n[1] * n[1] * a, -n[1]])
}

/// Well-spread random numbers: a scrambled Sobol pair for every decision of a path.
struct Dice { seed: u32, i: u32, dim: u32 }
fn hash(mut x: u32) -> u32 { x ^= x >> 16; x = x.wrapping_mul(0x7feb_352d); x ^= x >> 15; x = x.wrapping_mul(0x846c_a68b); x ^ (x >> 16) }
fn scramble(x: u32, seed: u32) -> u32 {
    let mut x = x.reverse_bits().wrapping_add(seed);
    x ^= x.wrapping_mul(0x6c50_b47c);
    x ^= x.wrapping_mul(0xb82f_1e52);
    x ^= x.wrapping_mul(0xc7af_e638);
    x ^= x.wrapping_mul(0x8d22_f6e6);
    x.reverse_bits()
}
impl Dice {
    fn two(&mut self) -> [f32; 2] {
        self.dim += 1;
        let s = hash(self.seed ^ self.dim.wrapping_mul(0x9E37_79B9));
        let i = scramble(self.i, s);
        let (mut y, mut v, mut k) = (0u32, 1u32 << 31, i);
        while k != 0 { if k & 1 == 1 { y ^= v; } v ^= v >> 1; k >>= 1; }
        [scramble(i.reverse_bits(), hash(s ^ 1)), scramble(y, hash(s ^ 2))].map(|x| (x >> 8) as f32 / 16_777_216.0)
    }
    fn one(&mut self) -> f32 { self.two()[0] }
}

struct Part { mat: usize, first: u32, group: u32 }
struct Body { bvh: Bvh, tris: Vec<[u32; 3]>, part: Vec<u32>, pos: Vec<V>, nor: Vec<V>, uv: Vec<[f32; 2]>, parts: Vec<Part> }
/// A glowing part: a window, a lamp, a paper lantern.
struct Glow { body: usize, tris: Vec<u32>, sum: Vec<f32>, area: f32, mid: V, r2: f32, light: V }
struct Paint { w: usize, h: usize, px: Vec<[u8; 9]> }
/// A softbox of the studio.
struct Softbox { at: V, n: V, x: V, y: V, half: f32, light: V }

pub struct Scene { bodies: Vec<Body>, paints: Vec<Option<Paint>>, glows: Vec<Glow>, boxes: Vec<Softbox>, lantern: V, linear: [f32; 256] }
/// The scene at one moment of the clockwork.
pub struct Shot<'a> { scene: &'a Scene, place: Vec<([V; 3], V, bool)>, mids: Vec<V>, turn: f32, pub moon: bool }

#[derive(Clone, Copy)]
struct Ray { o: V, d: V }
enum What { Mesh { body: usize, hit: Hit }, Floor, Moon }

const FLOOR: f32 = -0.5;
const MOON: V = [-15.5, -14.6, 5.2];
const MOON_R: f32 = 6.6;
const LANTERN: V = [60.0, 39.6, 18.0];
const LANTERN_R: f32 = 0.06;

/// The surface where a ray landed.
struct Skin { p: V, ng: V, n: V, base: V, rough: f32, metal: f32, coat: f32, coat_rough: f32, f0: f32, emit: V, glass: bool, group: u32 }

fn softbox(at: [f64; 3], to: [f64; 3], size: f32, power: f32, color: V) -> Softbox {
    let n = unit(flat(crate::math::sub(to, at)));
    let x = unit(cross(n, if n[2].abs() > 0.99 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] }));
    Softbox { at: flat(at), n, x, y: cross(x, n), half: size / 2.0, light: mul(color, power / (PI * size * size)) }
}

impl Scene {
    pub fn new(m: &Model, textures: &[Texture]) -> Scene {
        let bodies: Vec<Body> = (0..m.nodes.len()).into_par_iter().map(|node| {
            let mut b = Body { bvh: Bvh::new(&[]), tris: Vec::new(), part: Vec::new(), pos: Vec::new(), nor: Vec::new(), uv: Vec::new(), parts: Vec::new() };
            for x in m.meshes.iter().filter(|x| x.node == node) {
                let first = b.pos.len() as u32;
                for (i, start) in x.parts.iter().enumerate() {
                    let end = x.parts.get(i + 1).map_or(x.idx.len(), |e| *e as usize);
                    b.parts.push(Part { mat: x.mat, first: b.tris.len() as u32, group: u32::MAX });
                    for t in x.idx[*start as usize..end].as_chunks::<3>().0 { b.tris.push([first + t[0], first + t[1], first + t[2]]); b.part.push(b.parts.len() as u32 - 1); }
                }
                b.pos.extend(&x.pos);
                b.nor.extend(&x.nor);
                b.uv.extend(&x.uv);
            }
            b.bvh = Bvh::new(&b.tris.iter().map(|t| t.map(|i| b.pos[i as usize])).collect::<Vec<_>>());
            b
        }).collect();
        let paints = MATERIALS.iter().map(|x| textures.iter().find(|t| t.name == x.name).map(|t| Paint {
            w: t.w, h: t.h,
            px: t.albedo.par_chunks_exact(3).zip(t.orm.par_chunks_exact(3)).zip(t.normal.par_chunks_exact(3)).map(|((a, o), n)| [a[0], a[1], a[2], o[0], o[1], o[2], n[0], n[1], n[2]]).collect(),
        })).collect();
        let mut s = Scene {
            bodies, paints, glows: Vec::new(), lantern: flat(m.light),
            linear: std::array::from_fn(|i| { let x = i as f32 / 255.0; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }),
            boxes: vec![
                softbox([6.5, 5.5, 8.5], [0.0, 0.0, 2.2], 3.0, 1500.0, [0.74, 0.84, 1.0]),
                softbox([-6.5, -5.5, 4.2], [0.0, 0.0, 2.4], 2.6, 1250.0, [1.0, 0.62, 0.36]),
                softbox([3.0, 9.5, 2.0], [0.0, 1.0, 1.8], 6.0, 300.0, [0.62, 0.72, 1.0]),
                softbox([0.0, -0.5, 11.0], [0.0, -0.5, 3.0], 5.0, 380.0, [0.85, 0.9, 1.0]),
                softbox([9.0, -2.5, 3.0], [0.0, -0.5, 2.0], 5.0, 420.0, [0.80, 0.86, 1.0]),
            ],
        };
        for (i, b) in s.bodies.iter_mut().enumerate() {
            for k in 0..b.parts.len() {
                let x = &MATERIALS[b.parts[k].mat];
                if x.power == 0.0 { continue; }
                let end = b.parts.get(k + 1).map_or(b.tris.len() as u32, |p| p.first);
                let tris: Vec<u32> = (b.parts[k].first..end).collect();
                let corner = |t: u32| b.tris[t as usize].map(|i| b.pos[i as usize]);
                let mut sum = Vec::with_capacity(tris.len());
                let (mut area, mut mid) = (0.0, [0.0; 3]);
                for t in &tris {
                    let q = corner(*t);
                    let c = cross(sub(q[1], q[0]), sub(q[2], q[0]));
                    let a = dot(c, c).sqrt() / 2.0;
                    area += a;
                    mid = add(mid, mul(add(add(q[0], q[1]), q[2]), a / 3.0));
                    sum.push(area);
                }
                if area <= 0.0 { continue; }
                let mid = mul(mid, 1.0 / area);
                let r2 = tris.iter().flat_map(|t| corner(*t)).map(|p| { let d = sub(p, mid); dot(d, d) }).fold(0.0, f32::max);
                b.parts[k].group = s.glows.len() as u32;
                s.glows.push(Glow { body: i, tris, sum, area, mid, r2, light: mul(x.emit, x.power) });
            }
        }
        s
    }
    /// `turn` turns the piece on its stand, in radians.
    pub fn shot(&self, pose: &[M4], turn: f64, moon: bool) -> Shot<'_> {
        let stand = crate::math::rz(turn);
        let place: Vec<([V; 3], V, bool)> = pose.iter().map(|m| {
            let m = stand * *m;
            let rows = m.0.map(|r| [r[0] as f32, r[1] as f32, r[2] as f32]);
            (rows, flat(m.origin()), rows == [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
        }).collect();
        let mids = self.glows.iter().map(|g| out(&place[g.body], g.mid)).collect();
        Shot { scene: self, place, mids, turn: turn as f32, moon }
    }
}
fn turn(m: &([V; 3], V, bool), v: V) -> V { m.0.map(|r| dot(r, v)) }
fn back(m: &([V; 3], V, bool), v: V) -> V { std::array::from_fn(|k| m.0[0][k] * v[0] + m.0[1][k] * v[1] + m.0[2][k] * v[2]) }
fn out(m: &([V; 3], V, bool), p: V) -> V { add(turn(m, p), m.1) }

fn schlick(f0: f32, c: f32) -> f32 { f0 + (1.0 - f0) * (1.0 - c).clamp(0.0, 1.0).powi(5) }
fn ggx(a: f32, nh: f32) -> f32 { let a2 = a * a; let k = nh * nh * (a2 - 1.0) + 1.0; a2 / (PI * k * k) }
fn lambda(a: f32, c: f32) -> f32 { let c2 = c * c; ((1.0 + a * a * (1.0 - c2) / c2.max(1e-8)).sqrt() - 1.0) / 2.0 }
/// A visible microfacet, in the frame of the normal.
fn facet(v: V, a: f32, r: [f32; 2]) -> V {
    let h = unit([a * v[0], a * v[1], v[2]]);
    let l = h[0] * h[0] + h[1] * h[1];
    let t1 = if l > 0.0 { mul([-h[1], h[0], 0.0], 1.0 / l.sqrt()) } else { [1.0, 0.0, 0.0] };
    let t2 = cross(h, t1);
    let (s, c) = (TAU * r[1]).sin_cos();
    let q = r[0].sqrt();
    let (x, y) = (q * c, q * s);
    let k = 0.5 * (1.0 + h[2]);
    let y = (1.0 - k) * (1.0 - x * x).max(0.0).sqrt() + k * y;
    let n = add(add(mul(t1, x), mul(t2, y)), mul(h, (1.0 - x * x - y * y).max(0.0).sqrt()));
    unit([a * n[0], a * n[1], n[2].max(1e-6)])
}
struct Lobes { coat: f32, spec: f32, diff: f32 }
impl Skin {
    fn f0(&self) -> V { std::array::from_fn(|k| self.f0 * (1.0 - self.metal) + self.base[k] * self.metal) }
    fn lobes(&self, nv: f32) -> Lobes {
        let coat = self.coat * schlick(0.04, nv);
        let f = self.f0().map(|f| schlick(f, nv));
        let (spec, diff) = (lum(f), lum(self.base) * (1.0 - self.metal) * (1.0 - self.f0));
        let k = 1.0 / (coat + (1.0 - coat) * (spec + diff)).max(1e-6);
        Lobes { coat: coat * k, spec: (1.0 - coat) * spec * k, diff: (1.0 - coat) * diff * k }
    }
    /// Reflected light for a direction, and how likely `sample` is to pick it.
    fn eval(&self, v: V, l: V) -> (V, f32) { let (c, _, q) = self.split(v, l); (c, q) }
    /// The same, with the share that is a reflection rather than paint.
    fn split(&self, v: V, l: V) -> (V, f32, f32) {
        let (nv, nl) = (dot(self.n, v).max(1e-4), dot(self.n, l));
        if nl <= 0.0 || dot(self.ng, l) <= 0.0 { return ([0.0; 3], 0.0, 0.0); }
        let h = unit(add(v, l));
        let (nh, vh) = (dot(self.n, h).max(0.0), dot(v, h).max(0.0));
        let p = self.lobes(nv);
        let part = |rough: f32| {
            let a = (rough * rough).max(1e-3);
            let (d, lv) = (ggx(a, nh), lambda(a, nv));
            (d / (1.0 + lv + lambda(a, nl)) / (4.0 * nv * nl), d / (1.0 + lv) / (4.0 * nv))
        };
        let (g, pdf) = part(self.rough);
        // light that bounces more than once inside rough metal is not lost
        let rich = 1.0 + 0.45 * self.metal * self.rough * self.rough;
        let f = self.f0().map(|f| schlick(f, vh) * g * rich);
        let under = (1.0 - self.metal) * (1.0 - schlick(self.f0, nv)) / PI;
        let mut c: V = std::array::from_fn(|k| f[k] + self.base[k] * under);
        let mut paint = lum(self.base) * under;
        let mut q = p.spec * pdf + p.diff * nl / PI;
        if self.coat > 0.0 {
            let (g, pdf) = part(self.coat_rough);
            let keep = (1.0 - self.coat * schlick(0.04, nv)) * (1.0 - self.coat * schlick(0.04, nl));
            let shine = self.coat * schlick(0.04, vh) * g;
            c = c.map(|x| x * keep + shine);
            paint *= keep;
            q += p.coat * pdf;
        }
        (mul(c, nl), 1.0 - paint / lum(c).max(1e-20), q)
    }
    fn sample(&self, v: V, dice: &mut Dice) -> V {
        let p = self.lobes(dot(self.n, v).max(1e-4));
        let (x, y) = basis(self.n);
        let (pick, r) = (dice.one(), dice.two());
        let local = if pick < p.coat + p.spec {
            let rough = if pick < p.coat { self.coat_rough } else { self.rough };
            let w = [dot(x, v), dot(y, v), dot(self.n, v).max(1e-4)];
            let h = facet(w, (rough * rough).max(1e-3), r);
            sub(mul(h, 2.0 * dot(w, h)), w)
        } else {
            let (s, c) = (TAU * r[1]).sin_cos();
            let q = r[0].sqrt();
            [q * c, q * s, (1.0 - r[0]).max(0.0).sqrt()]
        };
        unit(add(add(mul(x, local[0]), mul(y, local[1])), mul(self.n, local[2])))
    }
}
/// The dusk behind everything.
fn dusk(d: V) -> V {
    let stops = [(0.0, [0.010, 0.014, 0.034]), (0.02, [0.010, 0.014, 0.036]), (0.35, [0.030, 0.050, 0.13]), (1.0, [0.010, 0.017, 0.055])];
    let z = d[2].clamp(0.0, 1.0);
    let i = (0..3).rev().find(|i| z >= stops[*i].0).unwrap_or(0);
    let t = (z - stops[i].0) / (stops[i + 1].0 - stops[i].0);
    std::array::from_fn(|k| (stops[i].1[k] * (1.0 - t) + stops[i + 1].1[k] * t) * 1.1)
}
/// Clouded paper, for the moon.
fn paper(p: V) -> V {
    fn value(p: V) -> f32 {
        let i = p.map(f32::floor);
        let f = [0, 1, 2].map(|k| p[k] - i[k]);
        let s = f.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
        let mut sum = 0.0;
        for c in 0..8u32 {
            let o = [c & 1, c >> 1 & 1, c >> 2];
            let h = hash((i[0] as i32 as u32).wrapping_add(o[0]).wrapping_mul(0x8da6_b343) ^ (i[1] as i32 as u32).wrapping_add(o[1]).wrapping_mul(0xd816_3841) ^ (i[2] as i32 as u32).wrapping_add(o[2]).wrapping_mul(0xcb1a_b31f));
            let g = [h, h >> 10, h >> 20].map(|b| (b & 1023) as f32 / 511.5 - 1.0);
            let d = [0, 1, 2].map(|k| f[k] - o[k] as f32);
            sum += dot(g, d) * (0..3).map(|k| if o[k] == 1 { s[k] } else { 1.0 - s[k] }).product::<f32>();
        }
        sum
    }
    let (mut n, mut k, mut a, mut total) = (0.0, 0.22f32, 1.0, 0.0);
    for _ in 0..10 { n += value(add(mul(p, k), [7.3, 1.7, 4.1])) * a; total += a; k *= 2.0; a *= 0.62; }
    let t = (((n / total * 1.6) * 0.5 + 0.5 - 0.36) / 0.26).clamp(0.0, 1.0);
    std::array::from_fn(|k| ([0.62, 0.44, 0.27][k] * (1.0 - t) + [1.0, 0.83, 0.58][k] * t) * 0.85)
}

impl Shot<'_> {
    fn nearest(&self, r: Ray, far: f32, moon: bool) -> Option<(f32, What)> {
        let mut best = (far, None);
        for (i, b) in self.scene.bodies.iter().enumerate() {
            let m = &self.place[i];
            let (o, d) = if m.2 { (sub(r.o, m.1), r.d) } else { (back(m, sub(r.o, m.1)), back(m, r.d)) };
            if let Some(hit) = b.bvh.hit(o, d, best.0) { best = (hit.t, Some(What::Mesh { body: i, hit })); }
        }
        let t = (FLOOR - r.o[2]) / r.d[2];
        if t > 1e-4 && t < best.0 && r.o[2] > FLOOR { let p = add(r.o, mul(r.d, t)); if p[0].abs() < 60.0 && p[1].abs() < 60.0 { best = (t, Some(What::Floor)); } }
        if moon && self.moon {
            let n = moon_normal();
            let t = dot(sub(MOON, r.o), n) / dot(r.d, n);
            let q = sub(add(r.o, mul(r.d, t)), MOON);
            if t > 1e-4 && t < best.0 && dot(q, q) < MOON_R * MOON_R { best = (t, Some(What::Moon)); }
        }
        best.1.map(|w| (best.0, w))
    }
    /// How much light passes from a point towards a lamp. Glass lets it through.
    fn clear(&self, mut r: Ray, mut far: f32) -> f32 {
        let mut light = 1.0;
        for _ in 0..24 {
            match self.nearest(r, far * 0.9999, false) {
                None => return light,
                Some((t, What::Mesh { body, hit })) if self.is_glass(body, hit.tri) => {
                    light *= 0.95;
                    r.o = add(r.o, mul(r.d, t + 1e-4));
                    far -= t + 1e-4;
                    if far <= 0.0 { return light; }
                }
                Some(_) => return 0.0,
            }
        }
        0.0
    }
    fn is_glass(&self, body: usize, tri: u32) -> bool { let b = &self.scene.bodies[body]; MATERIALS[b.parts[b.part[tri as usize] as usize].mat].glass }

    fn skin(&self, r: Ray, t: f32, w: &What) -> Skin {
        let p = add(r.o, mul(r.d, t));
        let What::Mesh { body, hit } = w else {
            return Skin { p, ng: [0.0, 0.0, 1.0], n: [0.0, 0.0, 1.0], base: [0.012, 0.016, 0.034], rough: 0.55, metal: 0.0, coat: 0.0, coat_rough: 0.1, f0: 0.0096, emit: [0.0; 3], glass: false, group: u32::MAX };
        };
        let (b, m) = (&self.scene.bodies[*body], &self.place[*body]);
        let part = &b.parts[b.part[hit.tri as usize] as usize];
        let x = &MATERIALS[part.mat];
        let i = b.tris[hit.tri as usize].map(|i| i as usize);
        let k = [1.0 - hit.u - hit.v, hit.u, hit.v];
        let q = i.map(|i| b.pos[i]);
        let (e1, e2) = (sub(q[1], q[0]), sub(q[2], q[0]));
        let mut ng = unit(cross(e1, e2));
        let mut n = unit(add(add(mul(b.nor[i[0]], k[0]), mul(b.nor[i[1]], k[1])), mul(b.nor[i[2]], k[2])));
        let mut s = Skin { p, ng, n, base: x.color, rough: x.rough, metal: 0.0, coat: x.coat, coat_rough: x.coat_rough, f0: 0.04, emit: mul(x.emit, x.power), glass: x.glass, group: part.group };
        if let Some(paint) = &self.scene.paints[part.mat] {
            let uv = i.map(|i| b.uv[i]);
            let at = [0, 1].map(|c| uv[0][c] * k[0] + uv[1][c] * k[1] + uv[2][c] * k[2]);
            let c = paint.at(at, &self.scene.linear);
            (s.base, s.rough, s.metal) = ([c[0], c[1], c[2]], c[4], c[5]);
            let (a, b) = ([uv[1][0] - uv[0][0], uv[1][1] - uv[0][1]], [uv[2][0] - uv[0][0], uv[2][1] - uv[0][1]]);
            let det = a[0] * b[1] - a[1] * b[0];
            if det.abs() > 1e-14 {
                let along = mul(sub(mul(e1, b[1]), mul(e2, a[1])), 1.0 / det);
                let along = unit(sub(along, mul(n, dot(n, along))));
                let up = mul(cross(n, along), 1f32.copysign(det) * 1f32.copysign(dot(n, ng)));
                n = unit(add(add(mul(along, (c[6] * 2.0 - 1.0) * x.bump), mul(up, (c[7] * 2.0 - 1.0) * x.bump)), mul(n, c[8] * 2.0 - 1.0)));
            }
        }
        if !m.2 { (ng, n) = (turn(m, ng), turn(m, n)); }
        s.ng = ng;
        if !s.glass {
            // both sides are painted; look at the one that faces us
            if dot(ng, r.d) > 0.0 { s.ng = mul(ng, -1.0); }
            if dot(n, s.ng) < 0.0 { n = mul(n, -1.0); }
            let v = dot(n, r.d);
            if v > -0.02 { n = unit(sub(n, mul(r.d, v + 0.02))); }
        }
        s.n = n;
        s
    }
    /// How a point weighs the glowing parts: strong and near ones first.
    fn weight(&self, p: V, g: usize) -> f32 {
        let (x, d) = (&self.scene.glows[g], sub(self.mids[g], p));
        lum(x.light) * x.area / (dot(d, d) + x.r2)
    }
    fn box_weight(&self, p: V, i: usize) -> f32 {
        if i == self.scene.boxes.len() { let d = sub(self.lamp(), p); return lum(LANTERN) / (4.0 * PI) / (dot(d, d) + 0.02); }
        let b = &self.scene.boxes[i];
        let d = sub(p, b.at);
        let r2 = dot(d, d);
        lum(b.light) * 4.0 * b.half * b.half * (dot(d, b.n) / r2.sqrt() + 0.2).max(0.02) / r2
    }
    fn lamp(&self) -> V { let (s, c) = self.turn.sin_cos(); let l = self.scene.lantern; [c * l[0] - s * l[1], s * l[0] + c * l[1], l[2]] }

    /// Light that comes straight from the lamps.
    fn direct(&self, s: &Skin, v: V, dice: &mut Dice, scale: &mut dyn FnMut(V)) {
        let start = add(s.p, mul(s.ng, 2e-4));
        let balance = |a: f32, b: f32| a * a / (a * a + b * b).max(1e-30);
        // one softbox, or the lantern
        let count = self.scene.boxes.len() + 1;
        let w: [f32; 6] = std::array::from_fn(|i| self.box_weight(s.p, i));
        let total: f32 = w.iter().sum();
        let mut pick = dice.one() * total;
        let i = (0..count).find(|i| { pick -= w[*i]; pick < 0.0 }).unwrap_or(count - 1);
        let (r, chance) = (dice.two(), w[i] / total);
        if i + 1 == count {
            let z = r[0] * 2.0 - 1.0;
            let (sn, c) = (TAU * r[1]).sin_cos();
            let q = (1.0 - z * z).sqrt() * LANTERN_R;
            let d = sub(add(self.lamp(), [q * c, q * sn, z * LANTERN_R]), start);
            let r2 = dot(d, d);
            let l = mul(d, 1.0 / r2.sqrt());
            let (f, _) = s.eval(v, l);
            if lum(f) > 0.0 { let clear = self.clear(Ray { o: start, d: l }, r2.sqrt()); if clear > 0.0 { scale(mul(by(f, LANTERN), clear / (4.0 * PI * r2.max(0.004) * chance))); } }
        } else {
            let b = &self.scene.boxes[i];
            let d = sub(add(b.at, add(mul(b.x, (r[0] * 2.0 - 1.0) * b.half), mul(b.y, (r[1] * 2.0 - 1.0) * b.half))), start);
            let r2 = dot(d, d);
            let l = mul(d, 1.0 / r2.sqrt());
            let c = -dot(l, b.n);
            if c > 0.0 {
                let (f, q) = s.eval(v, l);
                let pdf = chance * r2 / (c * 4.0 * b.half * b.half);
                if lum(f) > 0.0 { let clear = self.clear(Ray { o: start, d: l }, r2.sqrt()); if clear > 0.0 { scale(mul(by(f, b.light), clear * balance(pdf, q) / pdf)); } }
            }
        }
        // one glowing part
        let total: f32 = (0..self.mids.len()).map(|g| self.weight(s.p, g)).sum();
        let mut pick = dice.one() * total;
        let Some(g) = (0..self.mids.len()).find(|g| { pick -= self.weight(s.p, *g); pick < 0.0 }) else { return };
        let glow = &self.scene.glows[g];
        let (which, r) = (dice.one() * glow.area, dice.two());
        let k = glow.sum.partition_point(|a| *a < which).min(glow.tris.len() - 1);
        let body = &self.scene.bodies[glow.body];
        let q = body.tris[glow.tris[k] as usize].map(|i| out(&self.place[glow.body], body.pos[i as usize]));
        let e = r[0].sqrt();
        let to = add(add(mul(q[0], 1.0 - e), mul(q[1], e * (1.0 - r[1]))), mul(q[2], e * r[1]));
        let d = sub(to, start);
        let r2 = dot(d, d);
        let l = mul(d, 1.0 / r2.sqrt());
        let c = dot(l, unit(cross(sub(q[1], q[0]), sub(q[2], q[0])))).abs();
        if c < 1e-4 || g as u32 == s.group { return; }
        let (f, bsdf) = s.eval(v, l);
        if lum(f) <= 0.0 { return; }
        let pdf = self.weight(s.p, g) / total * r2 / (c * glow.area);
        let clear = self.clear(Ray { o: start, d: l }, r2.sqrt() - 1e-3);
        if clear > 0.0 { scale(mul(by(f, glow.light), clear * balance(pdf, bsdf) / pdf)); }
    }
    /// Follows one path of light back from the camera.
    fn path(&self, mut r: Ray, dice: &mut Dice, first: &mut First) -> V {
        let (mut sum, mut keep) = ([0f32; 3], [1f32; 3]);
        // where the last choice of direction was made, and how likely it was; none while only glass was met
        let mut last: Option<(V, f32)> = None;
        let mut bounce = 0;
        // paint does not see the moon, reflections do
        let mut glossy = 1f32;
        for step in 0..32 {
            let found = self.nearest(r, 1e9, glossy > 0.0);
            let t = found.as_ref().map_or(1e9, |f| f.0);
            let limit = |c: V| { let m = c[0].max(c[1]).max(c[2]); if bounce > 0 && m > 6.0 { mul(c, 6.0 / m) } else { c } };
            if step > 0 {
                for (i, b) in self.scene.boxes.iter().enumerate() {
                    let c = -dot(r.d, b.n);
                    if c <= 0.0 { continue; }
                    let far = dot(sub(b.at, r.o), b.n) / dot(r.d, b.n);
                    if far <= 0.0 || far > t { continue; }
                    let q = sub(add(r.o, mul(r.d, far)), b.at);
                    if dot(q, b.x).abs() > b.half || dot(q, b.y).abs() > b.half { continue; }
                    let k = last.map_or(1.0, |(p, pdf)| {
                        let total: f32 = (0..=self.scene.boxes.len()).map(|i| self.box_weight(p, i)).sum();
                        let d = sub(add(b.at, q), p);
                        let own = self.box_weight(p, i) / total * dot(d, d) / (c * 4.0 * b.half * b.half);
                        pdf * pdf / (pdf * pdf + own * own)
                    });
                    sum = add(sum, limit(mul(by(keep, b.light), k)));
                }
            }
            let Some((t, what)) = found else { if step == 0 { first.miss(); } return add(sum, limit(by(keep, dusk(r.d)))); };
            if let What::Moon = what {
                let p = sub(add(r.o, mul(r.d, t)), MOON);
                if step == 0 { first.miss(); first.depth = t; }
                let (x, y) = basis(moon_normal());
                return add(sum, mul(by(keep, paper([dot(p, x), dot(p, y), 0.0])), glossy));
            }
            let s = self.skin(r, t, &what);
            if s.glass {
                let inside = dot(s.ng, r.d) > 0.0;
                let n = if inside { mul(s.n, -1.0) } else { s.n };
                if step == 0 { first.see(&s, t); first.albedo = [1.0; 3]; }
                keep = by(keep, s.base.map(f32::sqrt));
                if last.is_some() { r.o = add(s.p, mul(r.d, 1e-4)); continue; }
                let eta = if inside { 1.5 } else { 1.0 / 1.5 };
                let c = (-dot(r.d, n)).clamp(0.0, 1.0);
                let k = 1.0 - eta * eta * (1.0 - c * c);
                let f = if k <= 0.0 { 1.0 } else {
                    let ct = k.sqrt();
                    let (a, b) = ((eta * c - ct) / (eta * c + ct), (c - eta * ct) / (c + eta * ct));
                    (a * a + b * b) / 2.0
                };
                r.d = if dice.one() < f { add(r.d, mul(n, 2.0 * c)) } else { unit(add(mul(r.d, eta), mul(n, eta * c - k.max(0.0).sqrt()))) };
                r.o = add(s.p, mul(r.d, 1e-4));
                continue;
            }
            if first.depth == 0.0 || (last.is_none() && step > 0) { let d = first.depth; first.see(&s, if d > 0.0 { d } else { t }); }
            if s.group != u32::MAX {
                let k = last.map_or(1.0, |(p, pdf)| {
                    let g = s.group as usize;
                    let total: f32 = (0..self.mids.len()).map(|g| self.weight(p, g)).sum();
                    let d = sub(s.p, p);
                    let own = self.weight(p, g) / total * dot(d, d) / (dot(s.ng, r.d).abs().max(1e-4) * self.scene.glows[g].area);
                    pdf * pdf / (pdf * pdf + own * own)
                });
                sum = add(sum, limit(mul(by(keep, s.emit), k)));
            }
            let v = mul(r.d, -1.0);
            self.direct(&s, v, dice, &mut |c| sum = add(sum, limit(by(keep, c))));
            bounce += 1;
            if bounce > 8 { return sum; }
            let l = s.sample(v, dice);
            let (f, shine, pdf) = s.split(v, l);
            if pdf <= 0.0 || lum(f) <= 0.0 { return sum; }
            keep = mul(by(keep, f), 1.0 / pdf);
            if bounce > 2 {
                let live = keep[0].max(keep[1]).max(keep[2]).min(0.95);
                if dice.one() >= live { return sum; }
                keep = mul(keep, 1.0 / live);
            }
            glossy = shine.clamp(0.0, 1.0);
            last = Some((s.p, pdf));
            r = Ray { o: add(s.p, mul(s.ng, 2e-4)), d: l };
        }
        sum
    }
}
fn moon_normal() -> V { unit(sub([10.6, 9.6, 3.3], MOON)) }
impl Paint {
    /// Colour in linear light, then occlusion, roughness, metal and the normal, all blended.
    fn at(&self, uv: [f32; 2], linear: &[f32; 256]) -> [f32; 9] {
        let (x, y) = (uv[0].rem_euclid(1.0) * self.w as f32 - 0.5, (1.0 - uv[1]).rem_euclid(1.0) * self.h as f32 - 0.5);
        let (fx, fy) = (x.floor(), y.floor());
        let (tx, ty) = (x - fx, y - fy);
        let wrap = |i: f32, n: usize| (i as i64).rem_euclid(n as i64) as usize;
        let (x0, y0) = (wrap(fx, self.w), wrap(fy, self.h));
        let (x1, y1) = ((x0 + 1) % self.w, (y0 + 1) % self.h);
        let mut out = [0f32; 9];
        for (x, y, k) in [(x0, y0, (1.0 - tx) * (1.0 - ty)), (x1, y0, tx * (1.0 - ty)), (x0, y1, (1.0 - tx) * ty), (x1, y1, tx * ty)] {
            let p = &self.px[y * self.w + x];
            for c in 0..9 { out[c] += k * if c < 3 { linear[p[c] as usize] } else { f32::from(p[c]) / 255.0 }; }
        }
        out
    }
}
/// What the first surface looked like, for the noise filter.
struct First { albedo: V, normal: V, depth: f32 }
impl First {
    fn see(&mut self, s: &Skin, t: f32) { self.albedo = std::array::from_fn(|k| s.base[k] * (1.0 - s.metal) + s.f0()[k] * s.metal); if s.group != u32::MAX { self.albedo = [1.0; 3]; } self.normal = s.n; self.depth = t; }
    fn miss(&mut self) { self.albedo = [1.0; 3]; self.normal = [0.0; 3]; self.depth = 1e3; }
}
/// Where the camera stands.
#[derive(Clone)]
pub struct View { pub at: D3, pub to: D3, pub lens: f64, pub f: f64, pub focus: f64 }
impl View {
    pub fn of(c: &Camera) -> View {
        let focus = if c.f > 0.0 { crate::math::norm(crate::math::sub(c.focus, c.at)) } else { 0.0 };
        View { at: c.at, to: c.to, lens: c.lens, f: c.f, focus }
    }
}
/// A picture that gets better the longer it is looked at.
pub struct Film { pub w: usize, pub h: usize, pub samples: u32, px: Vec<Pixel>, seed: u32 }
#[derive(Clone, Copy, Default)]
struct Pixel { sum: V, sq: f32, albedo: V, normal: V, depth: f32 }
impl Film {
    pub fn new(w: usize, h: usize, seed: u32) -> Film { Film { w, h, samples: 0, px: vec![Pixel::default(); w * h], seed } }
    /// Adds `n` more paths to every pixel.
    pub fn expose(&mut self, shot: &Shot, view: &View, n: u32) { self.expose_until(shot, view, n, |_| false); }
    /// The same, unless `stop` says so first: then it gives back false and the film is spoiled.
    pub fn expose_until(&mut self, shot: &Shot, view: &View, n: u32, stop: impl Fn(usize) -> bool + Sync) -> bool {
        let z = unit(flat(crate::math::sub(view.to, view.at)));
        let x = unit(cross(z, [0.0, 0.0, 1.0]));
        let y = cross(x, z);
        let k = 36.0 / view.lens as f32 / self.w.max(self.h) as f32;
        let (w, h, at, from, seed) = (self.w, self.h, flat(view.at), self.samples, self.seed);
        let open = if view.f > 0.0 { view.lens as f32 / 1000.0 / (2.0 * view.f as f32) } else { 0.0 };
        let whole = self.px.par_iter_mut().enumerate().with_min_len(64).try_for_each(|(i, px)| {
            if i % 32 == 0 && stop(i) { return None; }
            for s in from..from + n {
                let mut dice = Dice { seed: hash(i as u32 ^ seed.wrapping_mul(0x9E37_79B9)), i: s, dim: 0 };
                let (j, lens) = (dice.two(), dice.two());
                let (u, v) = (((i % w) as f32 + j[0] - w as f32 / 2.0) * k, (h as f32 / 2.0 - (i / w) as f32 - j[1]) * k);
                let mut r = Ray { o: at, d: add(add(z, mul(x, u)), mul(y, v)) };
                if open > 0.0 {
                    let (sn, c) = (TAU * lens[1]).sin_cos();
                    let q = lens[0].sqrt() * open;
                    let shift = add(mul(x, q * c), mul(y, q * sn));
                    r = Ray { o: add(at, shift), d: sub(mul(r.d, view.focus as f32), shift) };
                }
                r.d = unit(r.d);
                let mut first = First { albedo: [0.0; 3], normal: [0.0; 3], depth: 0.0 };
                let c = shot.path(r, &mut dice, &mut first);
                if !c.iter().all(|x| x.is_finite()) { continue; }
                px.sum = add(px.sum, c);
                px.sq += lum(c).powi(2);
                px.albedo = add(px.albedo, first.albedo);
                px.normal = add(px.normal, first.normal);
                px.depth += first.depth;
            }
            Some(())
        }).is_some();
        self.samples += n;
        whole
    }
    /// The finished picture, 8 bits a channel.
    pub fn develop(&self, denoise: bool, bloom: bool) -> Vec<u8> {
        let k = 1.0 / self.samples.max(1) as f32;
        let light: Vec<C3> = self.px.iter().map(|p| mul(p.sum, k)).collect();
        let light = if denoise {
            // a handful of paths cannot tell how noisy they are: guess from the neighbourhood
            let near = if self.samples < 12 { look::soft_light(&light, self.w, self.h) } else { Vec::new() };
            let guess = |i: usize| near.get(i).map_or(0.0, |l| 0.5 * l * l * k);
            let g = Guide {
                albedo: self.px.iter().map(|p| mul(p.albedo, k)).collect(), normal: self.px.iter().map(|p| mul(p.normal, k)).collect(), depth: self.px.iter().map(|p| p.depth * k).collect(),
                var: self.px.iter().enumerate().map(|(i, p)| ((p.sq * k - lum(mul(p.sum, k)).powi(2)) * k).max(guess(i))).collect(),
            };
            look::denoise(&light, &g, self.w, self.h)
        } else { light };
        let mut p: Vec<C3> = light.par_iter().map(|c| look::agx(*c, 0.25)).collect();
        if bloom { look::bloom(&mut p, self.w, self.h); }
        p.iter().flatten().map(|x| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8).collect()
    }
}
