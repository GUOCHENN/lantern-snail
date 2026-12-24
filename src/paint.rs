//! Every texture is painted by code: noise built in Fourier space so tiles meet, and anti-aliased brushwork.
use crate::{rng::Rng, snail};
use rayon::prelude::*;
use rustfft::{FftPlanner, num_complex::Complex32};

type C3 = [f32; 3];

/// Three square 8-bit pictures the glTF way: colour, (occlusion, roughness, metal), normal.
pub struct Texture { pub name: &'static str, pub w: usize, pub h: usize, pub albedo: Vec<u8>, pub orm: Vec<u8>, pub normal: Vec<u8> }
struct Px { rgb: C3, rough: f32, metal: f32, high: f32, ao: f32 }

fn ss(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn sig(x: f32) -> f32 { 1.0 / (1.0 + (-x).exp()) }
fn mix(a: C3, b: C3, t: f32) -> C3 { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
fn scale(a: C3, k: f32) -> C3 { a.map(|x| x * k) }
fn lift(a: C3, k: f32) -> C3 { a.map(|x| x + k) }

/// Coloured noise that repeats without a seam; `ax` stretches it along u.
fn noise(h: usize, w: usize, beta: f32, lo: f32, hi: f32, seed: u64, ax: f32) -> Vec<f32> {
    let half = w / 2 + 1;
    let mut r = Rng::new(seed);
    let phase: Vec<f64> = (0..h * half).map(|_| r.random()).collect();
    // one line per column of the spectrum, so the first transform runs along memory
    let mut spec = vec![Complex32::default(); h * half];
    let mut plan = FftPlanner::new();
    let down = plan.plan_fft_inverse(h);
    spec.par_chunks_mut(h).enumerate().for_each(|(x, col)| {
        for (y, c) in col.iter_mut().enumerate() {
            let fy = if y < h.div_ceil(2) { y as f32 } else { y as f32 - h as f32 };
            let f = fy.hypot(x as f32 * ax);
            if (x, y) != (0, 0) && f >= lo && f <= hi {
                *c = Complex32::from_polar(f.powf(-beta / 2.0), (phase[y * half + x] * std::f64::consts::TAU) as f32);
            }
        }
        down.process(col);
    });
    let across = realfft::RealFftPlanner::<f32>::new().plan_fft_inverse(w);
    let mut out = vec![0f32; h * w];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let mut line: Vec<Complex32> = (0..half).map(|x| spec[x * h + y]).collect();
        line[0].im = 0.0;
        line[half - 1].im = 0.0;
        across.process(&mut line, row).expect("matching lengths");
    });
    let n = out.len() as f64;
    let mean = out.par_iter().map(|v| f64::from(*v)).sum::<f64>() / n;
    let sd = (out.par_iter().map(|v| (f64::from(*v) - mean).powi(2)).sum::<f64>() / n).sqrt();
    out.par_iter_mut().for_each(|v| *v = ((f64::from(*v) - mean) / (sd + 1e-9)) as f32);
    out
}
fn finish(name: &'static str, w: usize, h: usize, bump: f32, px: impl Fn(usize, usize) -> Px + Sync) -> Texture {
    let bytes = |v: C3| v.map(|x| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    let rows: Vec<(Vec<u8>, Vec<u8>, Vec<f32>)> = (0..h).into_par_iter().map(|y| {
        let mut r = (Vec::with_capacity(w * 3), Vec::with_capacity(w * 3), Vec::with_capacity(w));
        for x in 0..w {
            let p = px(x, y);
            r.0.extend(bytes(p.rgb));
            r.1.extend(bytes([p.ao, p.rough, p.metal]));
            r.2.push(p.high);
        }
        r
    }).collect();
    let high = |x: usize, y: usize| rows[y % h].2[x % w];
    let normal = (0..h).into_par_iter().flat_map_iter(|y| {
        (0..w).flat_map(move |x| {
            let gx = (high(x + 1, y) - high(x + w - 1, y)) * bump;
            let gy = (high(x, y + 1) - high(x, y + h - 1)) * bump;
            let l = (gx * gx + gy * gy + 1.0).sqrt();
            bytes([-gx / l * 0.5 + 0.5, gy / l * 0.5 + 0.5, 0.5 / l + 0.5])
        })
    }).collect();
    Texture { name, w, h, albedo: rows.iter().flat_map(|r| r.0.iter().copied()).collect(), orm: rows.iter().flat_map(|r| r.1.iter().copied()).collect(), normal }
}

/// A grey drawing surface; strokes keep the brighter value.
struct Ink { w: usize, h: usize, p: Vec<f32> }
impl Ink {
    fn new(w: usize, h: usize) -> Self { Ink { w, h, p: vec![0.0; w * h] } }
    fn cover(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, v: f32, f: impl Fn(f64, f64) -> f64) {
        let lo = |a: f64| a.floor().max(0.0) as usize;
        for y in lo(y0)..((y1.ceil() + 1.0).max(0.0) as usize).min(self.h) {
            for x in lo(x0)..((x1.ceil() + 1.0).max(0.0) as usize).min(self.w) {
                let p = &mut self.p[y * self.w + x];
                *p = p.max(v * f(x as f64 + 0.5, y as f64 + 0.5).clamp(0.0, 1.0) as f32);
            }
        }
    }
    /// A line of any width, thinner than a pixel too.
    fn line(&mut self, a: [f64; 2], b: [f64; 2], width: f64, v: f32) {
        let (d, r) = ([b[0] - a[0], b[1] - a[1]], width / 2.0);
        let l2 = (d[0] * d[0] + d[1] * d[1]).max(1e-9);
        self.cover(a[0].min(b[0]) - r - 1.0, a[1].min(b[1]) - r - 1.0, a[0].max(b[0]) + r + 1.0, a[1].max(b[1]) + r + 1.0, v, |x, y| {
            let t = (((x - a[0]) * d[0] + (y - a[1]) * d[1]) / l2).clamp(0.0, 1.0);
            let q = (x - a[0] - d[0] * t).hypot(y - a[1] - d[1] * t);
            (q + 0.5).min(r) - (q - 0.5).max(-r)
        });
    }
    /// How far inside an ellipse, in pixels, close to its edge.
    fn inside(x: f64, y: f64, c: [f64; 2], r: [f64; 2]) -> f64 {
        let (u, v) = ((x - c[0]) / r[0], (y - c[1]) / r[1]);
        let k = u.hypot(v);
        (1.0 - k) * k / (u / r[0]).hypot(v / r[1]).max(1e-9)
    }
    fn disc(&mut self, c: [f64; 2], r: [f64; 2], v: f32) {
        self.cover(c[0] - r[0] - 1.0, c[1] - r[1] - 1.0, c[0] + r[0] + 1.0, c[1] + r[1] + 1.0, v, |x, y| Self::inside(x, y, c, r) + 0.5);
    }
    fn ring(&mut self, c: [f64; 2], r: [f64; 2], width: f64, v: f32) {
        self.cover(c[0] - r[0] - 1.0, c[1] - r[1] - 1.0, c[0] + r[0] + 1.0, c[1] + r[1] + 1.0, v, |x, y| { let d = Self::inside(x, y, c, r); (d + 0.5).min(width - d + 0.5) });
    }
    fn polygon(&mut self, p: &[[f64; 2]], v: f32) {
        let ends = |k: usize| p.iter().fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q[k]), a.1.max(q[k])));
        let ((x0, x1), (y0, y1)) = (ends(0), ends(1));
        self.cover(x0, y0, x1, y1, v, |x, y| {
            f64::from((0..16).filter(|i| {
                let (x, y) = (x + f64::from(i % 4) / 4.0 - 0.375, y + f64::from(i / 4) / 4.0 - 0.375);
                (0..p.len()).filter(|i| { let (a, b) = (p[*i], p[(i + 1) % p.len()]); (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) }).count() % 2 == 1
            }).count() as u32) / 16.0
        });
    }
    fn blur(self, sigma: f32) -> Vec<f32> { blur(self.p, self.w, self.h, sigma) }
}
/// Gaussian blur, edges repeated.
pub fn blur(p: Vec<f32>, w: usize, h: usize, sigma: f32) -> Vec<f32> {
    let r = (sigma * 3.5).ceil() as usize;
    let mut k: Vec<f32> = (0..=2 * r).map(|i| (-0.5 * ((i as f32 - r as f32) / sigma).powi(2)).exp()).collect();
    let sum: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= sum);
    let mut a = vec![0f32; w * h];
    a.par_chunks_mut(w).enumerate().for_each(|(y, out)| {
        let line = &p[y * w..(y + 1) * w];
        let wide: Vec<f32> = (0..w + 2 * r).map(|x| line[x.saturating_sub(r).min(w - 1)]).collect();
        for (x, o) in out.iter_mut().enumerate() { *o = wide[x..].iter().zip(&k).map(|(a, b)| a * b).sum(); }
    });
    let mut b = vec![0f32; w * h];
    b.par_chunks_mut(w).enumerate().for_each(|(y, out)| {
        for (i, k) in k.iter().enumerate() {
            let line = &a[(y + i).saturating_sub(r).min(h - 1) * w..][..w];
            for (o, v) in out.iter_mut().zip(line) { *o += v * k; }
        }
    });
    b
}

/// The painter's colours: brush, wash, night sky and roof tiles.
pub struct Glaze { pub name: &'static str, brush: C3, wash: C3, night: [C3; 2], roof: [C3; 2], shine: C3 }
pub const GLAZES: [Glaze; 4] = [
    Glaze { name: "cobalt", brush: [0.075, 0.155, 0.47], wash: [0.50, 0.66, 0.86], night: [[0.030, 0.055, 0.20], [0.09, 0.17, 0.42]], roof: [[0.07, 0.13, 0.33], [0.17, 0.33, 0.55]], shine: [0.55, 0.66, 0.72] },
    Glaze { name: "celadon", brush: [0.06, 0.33, 0.27], wash: [0.60, 0.80, 0.70], night: [[0.02, 0.13, 0.12], [0.08, 0.31, 0.26]], roof: [[0.07, 0.25, 0.20], [0.24, 0.48, 0.38]], shine: [0.62, 0.76, 0.66] },
    Glaze { name: "oxblood", brush: [0.47, 0.06, 0.06], wash: [0.92, 0.66, 0.56], night: [[0.16, 0.02, 0.04], [0.38, 0.07, 0.08]], roof: [[0.29, 0.05, 0.05], [0.52, 0.15, 0.11]], shine: [0.80, 0.60, 0.50] },
    Glaze { name: "ink", brush: [0.09, 0.09, 0.10], wash: [0.66, 0.67, 0.68], night: [[0.03, 0.03, 0.04], [0.15, 0.15, 0.17]], roof: [[0.08, 0.085, 0.10], [0.25, 0.26, 0.29]], shine: [0.60, 0.61, 0.63] },
];

const S: usize = 1024;
pub const TILES: [&str; 12] = ["brass", "verdigris", "iron", "gold", "wood", "stone", "moss", "plaster", "porcelain", "indigo", "rope", "nacre"];

/// Noise for the tiles; most are used more than once.
fn n(beta: f32, lo: f32, hi: f32, seed: u64) -> Vec<f32> { noise(S, S, beta, lo, hi, seed, 1.0) }

/// Fine scratches with ends that meet across the edge of the tile.
fn scratches(count: usize, seed: u64) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let (mut im, s) = (Ink::new(S, S), S as f64);
    for _ in 0..count {
        let (x, y) = (r.random() * s, r.random() * s);
        let (sn, c) = (r.random() * std::f64::consts::TAU).sin_cos();
        let l = r.uniform(40.0, 260.0) / 2.0;
        for ox in [-s, 0.0, s] {
            for oy in [-s, 0.0, s] {
                let v = r.uniform(60.0, 255.0) as f32 / 255.0;
                im.line([x + ox, y + oy], [x + ox + c * l, y + oy + sn * l], 0.5, v);
            }
        }
    }
    im.p
}
/// Distance to the nearest cell border, on a torus.
fn cells(count: usize, seed: u64) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let p: Vec<[f32; 2]> = (0..count).map(|_| [r.random() as f32, r.random() as f32]).collect();
    let (dx, dy) = (n(2.4, 2.0, 60.0, seed + 50), n(2.4, 2.0, 60.0, seed + 51));
    (0..S * S).into_par_iter().map(|i| {
        let (x, y) = ((i % S) as f32 / S as f32 + 0.012 * dx[i], (i / S) as f32 / S as f32 + 0.012 * dy[i]);
        let (mut a, mut b) = (9f32, 9f32);
        for q in &p {
            let (u, v) = (x - q[0], y - q[1]);
            let (u, v) = (u - u.round(), v - v.round());
            let d = u * u + v * v;
            if d < a { (a, b) = (d, a); } else if d < b { b = d; }
        }
        b.sqrt() - a.sqrt()
    }).collect()
}

struct Common { big: Vec<f32>, mid: Vec<f32>, fine: Vec<f32>, scratch: Vec<f32> }

fn tile(name: &'static str, c: &Common, z: &Glaze) -> Texture {
    let Common { big, mid, fine, scratch } = c;
    let tile = |bump: f32, f: &(dyn Fn(usize) -> Px + Sync)| finish(name, S, S, bump, |x, y| f(y * S + x));
    let px = |rgb: C3, rough: f32, metal: f32, high: f32| Px { rgb, rough, metal, high, ao: 1.0 };
    match name {
        "brass" => { // warm metal, brown tarnish in the lows, a little green bloom
            let bloom = n(2.2, 2.0, 120.0, 5);
            tile(0.6, &|i| {
                let (t, g) = (ss(-0.2, 1.6, big[i] + 0.35 * mid[i]), ss(1.35, 2.3, bloom[i] + 0.3 * mid[i]));
                let a = mix(mix([0.86, 0.64, 0.30], [0.42, 0.26, 0.12], t * 0.75), [0.27, 0.47, 0.41], g * 0.65);
                px(lift(scale(a, 1.0 + 0.025 * fine[i]), scratch[i] * 0.10), 0.27 + 0.22 * t + 0.35 * g + 0.04 * fine[i] - 0.08 * scratch[i], 1.0 - 0.8 * g, 0.35 * mid[i] + 0.12 * fine[i] - 0.8 * scratch[i] + 0.5 * g)
            })
        }
        "verdigris" => {
            let (a1, a2) = (n(2.4, 1.0, 160.0, 8), n(1.8, 4.0, 300.0, 9));
            tile(0.9, &|i| {
                let v = ss(-0.55, 0.75, a1[i] + 0.4 * mid[i]);
                let a = mix(mix([0.66, 0.36, 0.22], [0.30, 0.58, 0.52], v), [0.62, 0.80, 0.72], ss(0.8, 2.0, a2[i]) * v * 0.6);
                px(lift(a, 0.02 * fine[i]), 0.38 + 0.42 * v + 0.04 * fine[i], 1.0 - 0.92 * v, 0.5 * v + 0.25 * mid[i] * v + 0.1 * fine[i])
            })
        }
        "iron" => tile(0.7, &|i| {
            let r = ss(0.9, 2.0, big[i] + 0.4 * mid[i]);
            let a = lift(scale([0.10, 0.105, 0.125], 1.0 + 0.18 * mid[i]), scratch[i] * 0.12);
            px(mix(a, [0.33, 0.16, 0.08], r * 0.7), 0.46 + 0.25 * r + 0.05 * fine[i], 0.92 - 0.6 * r, 0.4 * mid[i] + 0.25 * fine[i])
        }),
        "gold" => tile(0.5, &|i| px(scale([0.98, 0.77, 0.36], 1.0 + 0.05 * mid[i]), 0.20 + 0.07 * mid[i].abs() + 0.02 * fine[i], 1.0, 0.35 * mid[i] + 0.1 * fine[i])),
        "wood" => { // the grain runs along u
            let (grain, bend) = (noise(S, S, 1.7, 3.0, 400.0, 11, 9.0), noise(S, S, 3.0, 1.0, 8.0, 12, 3.0));
            tile(1.1, &|i| {
                let w = (std::f32::consts::TAU * (7.0 * (i / S) as f32 / S as f32 + 0.35 * bend[i])).sin() * 0.5 + 0.5;
                let k = ss(0.2, 1.8, grain[i]);
                let a = mix([0.50, 0.34, 0.22], [0.25, 0.15, 0.10], (0.45 * w + 0.55 * k).clamp(0.0, 1.0));
                px(mix(a, [0.52, 0.50, 0.46], ss(0.6, 2.2, big[i]) * 0.45), 0.62 + 0.12 * w + 0.04 * fine[i], 0.0, -k - 0.3 * w + 0.15 * grain[i])
            })
        }
        "stone" => { // sea stone with lichen
            let (m1, lichen, crack) = (n(2.0, 2.0, 400.0, 14), n(2.6, 1.0, 60.0, 16), cells(46, 15));
            tile(1.0, &|i| {
                let cr = ss(0.055, 0.0, crack[i]);
                let a = mix(mix([0.46, 0.48, 0.54], [0.26, 0.28, 0.36], sig(1.4 * m1[i])), [0.70, 0.69, 0.64], ss(1.1, 2.4, mid[i]) * 0.6);
                let a = mix(a, [0.33, 0.44, 0.31], ss(0.5, 1.6, lichen[i]) * 0.55);
                Px { ao: 1.0 - 0.5 * cr, ..px(scale(a, 1.0 - 0.55 * cr), 0.80 + 0.05 * fine[i], 0.0, 1.1 * m1[i] + 0.25 * fine[i] - 3.0 * cr) }
            })
        }
        "moss" => {
            let m = n(1.1, 20.0, 512.0, 18);
            tile(1.3, &|i| {
                let a = mix([0.17, 0.30, 0.17], [0.46, 0.58, 0.27], sig(1.6 * m[i]));
                Px { ao: 0.75 + 0.25 * sig(2.0 * m[i]), ..px(mix(a, [0.20, 0.42, 0.40], ss(0.0, 2.0, big[i]) * 0.4), 0.86 + 0.04 * fine[i], 0.0, 1.6 * m[i]) }
            })
        }
        "plaster" => { // limewashed, a little blue in the shadows
            let runs = noise(S, S, 2.0, 2.0, 200.0, 20, 0.18);
            tile(0.6, &|i| {
                let a = mix([0.90, 0.86, 0.78], [0.66, 0.66, 0.68], ss(0.1, 2.0, big[i] + 0.3 * mid[i]) * 0.7);
                px(mix(a, [0.55, 0.45, 0.36], ss(0.7, 2.0, runs[i]) * 0.35), 0.78 + 0.05 * fine[i], 0.0, 0.6 * mid[i] + 0.35 * fine[i])
            })
        }
        "porcelain" => { // ivory glaze with hairline crackle
            let (v1, v2) = rayon::join(|| cells(60, 21), || cells(240, 22));
            tile(0.35, &|i| {
                let c = ss(0.018, 0.0, v1[i]) * 0.8 + ss(0.016, 0.0, v2[i]) * 0.35;
                px(mix(scale([0.945, 0.93, 0.885], 1.0 + 0.012 * big[i]), [0.62, 0.54, 0.44], c.min(1.0) * 0.42), 0.13 + 0.05 * c + 0.012 * fine[i], 0.0, 0.12 * big[i] - 0.25 * c)
            })
        }
        "indigo" => tile(0.5, &|i| {
            let a = mix(mix(z.roof[0], z.roof[1], sig(big[i] + 0.4 * mid[i])), z.shine, ss(1.7, 2.6, mid[i]) * 0.35);
            px(a, 0.20 + 0.08 * sig(mid[i]) + 0.02 * fine[i], 0.0, 0.35 * mid[i] + 0.08 * fine[i])
        }),
        "rope" => tile(1.2, &|i| {
            let d = (std::f32::consts::TAU * 8.0 * (i % S + i / S) as f32 / S as f32).sin();
            px(scale(mix([0.44, 0.35, 0.24], [0.74, 0.64, 0.47], d * 0.5 + 0.5), 1.0 + 0.06 * fine[i]), 0.88 + 0.03 * fine[i], 0.0, 1.6 * d.abs() + 0.3 * fine[i])
        }),
        _ => { // mother of pearl
            let p = n(2.8, 1.0, 30.0, 24);
            tile(0.4, &|i| {
                let a: C3 = std::array::from_fn(|k| { let h = 0.5 + 0.5 * (p[i] * 2.2 + 2.1 * k as f32).sin(); [0.70, 0.72, 0.76][k] * (0.88 + 0.12 * h) + [0.05, 0.03, 0.05][k] * h });
                px(a, 0.24 + 0.05 * sig(mid[i]), 0.25, 0.4 * p[i] + 0.1 * mid[i])
            })
        }
    }
}

const CIRC: f64 = 3.2;
/// The painted shell: u is the angle along the spiral, v goes around the tube (0.5 = crest).
/// In that space the map keeps its shapes, so the painting shrinks with the whorls.
fn shell(z: &Glaze) -> Texture {
    const W: usize = 8192;
    const H: usize = 2048;
    let (px, py) = (W as f64 / snail::TH, H as f64 / CIRC);
    let mut r = Rng::new(3);
    let (mut cob, mut line) = (vec![0f32; W * H], vec![0f32; W * H]);
    let sides = [(0.0, 1.0), (CIRC, -1.0)];
    // waves: layered scales that crest and fall
    for (base, sg) in sides {
        for layer in 0..5 {
            for i in 0..(snail::TH / 0.42) as usize + 3 {
                let (l, big) = (f64::from(layer), 0.235);
                let cx = (i as f64 + f64::from(layer % 2) * 0.5) * 0.42 + r.normal(0.0, 0.015);
                let top = 0.98 - 0.15 * l + 0.10 * (cx * 1.3 + l * 0.8 + if sg > 0.0 { 0.0 } else { 2.0 }).sin();
                let cy = base + sg * (top - 0.23);
                let span = |c: f64, k: f64, end: usize| ((c - big - 0.02) * k).max(0.0) as usize..(((c + big + 0.02) * k).max(0.0) as usize).min(end);
                for y in span(cy, py, H) {
                    for x in span(cx, px, W) {
                        let d = ((x as f64 + 0.5) / px - cx).hypot((y as f64 + 0.5) / py - cy) as f32;
                        let big = big as f32;
                        let inside = ss(big, big - 0.006, d);
                        if inside == 0.0 { continue; }
                        let rings = [(0.97, 0.013), (0.80, 0.007), (0.63, 0.007), (0.46, 0.007), (0.29, 0.009)].iter().map(|(q, w)| ss(*w, w * 0.35, (d - big * q).abs())).fold(0.0, f32::max);
                        let wash = 0.10 + 0.42 * (1.0 - d / big).clamp(0.0, 1.0).powf(1.2) + 0.02 * layer as f32;
                        let k = y * W + x;
                        cob[k] = cob[k] * (1.0 - inside) + inside * wash;
                        line[k] = line[k] * (1.0 - inside) + inside * rings;
                    }
                }
            }
        }
    }
    // cloud curls riding above the waves
    let (mut curls, mut soft) = (Ink::new(W, H), Ink::new(W, H));
    for (base, sg) in sides {
        let mut x = 0.3;
        while x < snail::TH {
            let cy = base + sg * r.uniform(1.12, 1.24);
            let s = if r.random() < 0.5 { 1.0 } else { -1.0 };
            let big = r.uniform(0.055, 0.085);
            for k in 0..r.integers(3, 6) {
                let k = k as f64;
                let (cx, cy) = (x + s * k * big * 1.35, cy + sg * (-0.02 * k + r.normal(0.0, 0.012)));
                let (size, turn) = (big * (1.0 - 0.13 * k), r.uniform(1.5, 2.1));
                soft.disc([cx * px, cy * py], [size * px, size * py], 95.0 / 255.0);
                let at = |i: usize| { let t = i as f64 / 89.0; let ((sn, c), q) = ((t * turn * std::f64::consts::TAU).sin_cos(), size * (1.0 - t).powf(0.8) + 0.004); [(cx + s * q * c) * px, (cy + q * sn) * py] };
                for i in 0..89 { curls.line(at(i), at(i + 1), (7.0 * (1.0 - 0.65 * i as f64 / 90.0)).floor().max(2.0), 1.0); }
            }
            for k in 0..3 {
                let k = f64::from(k);
                let y = (cy - sg * 0.05 + sg * 0.028 * k) * py;
                curls.line([(x + s * 0.12) * px, y], [(x + s * (0.42 + 0.12 * k)) * px, y + 4.0 * k.sin()], 4.0, 0.9);
            }
            x += r.uniform(0.72, 1.05);
        }
    }
    let (curls, soft) = rayon::join(|| curls.blur(1.1), || soft.blur(9.0));
    // crest band: night sky with moon phases, stars and gilt borders
    let mut gi = Ink::new(W, H);
    for i in 0..(snail::TH / 0.62) as usize {
        let c = [(i as f64 + 0.5) * 0.62 * px, CIRC / 2.0 * py];
        let (ry, ph) = (0.105 * py, (i % 8) as f64 / 8.0);
        let rx = ry * px / py;
        gi.ring(c, [rx, ry], 5.0, 1.0);
        let k = (std::f64::consts::TAU * ph).cos();
        let side = if ph < 0.5 { 1.0 } else { -1.0 };
        let arc = |k: f64, j: usize| { let (s, co) = (j as f64 / 39.0 * std::f64::consts::PI).sin_cos(); [c[0] + side * k * rx * 0.8 * s, c[1] - ry * 0.8 * co] };
        gi.polygon(&(0..40).map(|j| arc(1.0, j)).chain((0..40).rev().map(|j| arc(k, j))).collect::<Vec<_>>(), 1.0);
        for a in 0..12 {
            let ((s, co), far) = ((f64::from(a) * std::f64::consts::PI / 6.0).sin_cos(), if a % 3 == 0 { 1.36 } else { 1.26 });
            gi.line([c[0] + rx * 1.16 * co, c[1] + ry * 1.16 * s], [c[0] + rx * far * co, c[1] + ry * far * s], 4.0, 1.0);
        }
        let mut last = None;
        for j in 0..4 {
            let sx = c[0] + (0.24 + 0.045 * f64::from(j) + r.normal(0.0, 0.01)) * px;
            let sy = c[1] + r.uniform(-0.17, 0.17) * py;
            let q = r.uniform(4.0, 8.0);
            gi.polygon(&[[0.0, -2.4], [0.5, -0.5], [2.4, 0.0], [0.5, 0.5], [0.0, 2.4], [-0.5, 0.5], [-2.4, 0.0], [-0.5, -0.5]].map(|p| [sx + p[0] * q, sy + p[1] * q]), 1.0);
            if let Some(l) = last { gi.line(l, [sx, sy], 2.0, 0.59); }
            last = Some([sx, sy]);
        }
    }
    // kintsugi: branching gold seams
    let mut ki = Ink::new(W, H);
    for cx in [0.75, 3.1, 4.6, 6.9, 9.0, 11.5, 14.1] {
        for sg in [-1.0, 1.0] {
            let x = cx * px + r.normal(0.0, 60.0);
            let y = (0.5 + sg * 0.05 - sg * 0.1 * r.random()) * H as f64;
            let (a, l) = (sg * r.uniform(1.0, 2.1), r.uniform(1300.0, 2100.0));
            crack(&mut ki, &mut r, [x, y], a, 24.0, l, 3);
        }
    }
    let ((gi, kint), (n1, (n2, big))) = rayon::join(
        || rayon::join(|| gi.blur(0.8), || ki.blur(1.2)),
        || rayon::join(|| noise(H, W, 2.4, 2.0, 200.0, 31, 1.0), || rayon::join(|| noise(H, W, 1.2, 60.0, 1500.0, 32, 1.0), || noise(H, W, 3.0, 1.0, 14.0, 33, 1.0))),
    );
    let seam = blur(kint.clone(), W, H, 2.2);
    finish("shell", W, H, 2.2, |x, y| {
        let i = y * W + x;
        let s = (((y as f64 + 0.5) / py - CIRC / 2.0) as f32).abs();
        let band = ss(0.225, 0.215, s);
        let gold = (ss(0.012, 0.006, (s - 0.232).abs()) + ss(0.006, 0.003, (s - 0.262).abs())).max(gi[i]);
        let dens = (cob[i].max(soft[i]) * (1.0 + 0.20 * n1[i]) + line[i].max(curls[i]) * (0.86 + 0.10 * n1[i])).clamp(0.0, 1.0) * (1.0 - band);
        let a = mix(scale([0.950, 0.940, 0.905], 1.0 + 0.012 * big[i]), z.wash, (dens * 1.7).min(1.0));
        let a = mix(a, z.brush, (dens * 1.55 - 0.42).clamp(0.0, 1.0));
        let a = mix(a, mix(z.night[0], z.night[1], sig(1.3 * n1[i])), band);
        let rib = ss(0.012, 0.0, ((((x as f64 + 0.5) / px / 0.155) % 1.0 - 0.5).abs() * 0.155) as f32) * 0.35;
        let wear = ss(-2.3, -1.4, n1[i] + 0.5 * n2[i]);
        let gg = (gold + kint[i]).clamp(0.0, 1.0) * (1.0 - (1.0 - wear) * (1.0 - kint[i]) * 0.8);
        Px {
            rgb: mix(scale(a, 1.0 - 0.10 * rib), scale([0.97, 0.74, 0.33], 1.0 + 0.05 * n2[i]), gg),
            rough: (0.115 + 0.05 * dens + 0.02 * n1[i].abs()) * (1.0 - gg) + (0.24 + 0.05 * n2[i].abs()) * gg,
            metal: gg,
            high: 1.4 * seam[i] + 0.35 * gold + 0.10 * dens - 0.35 * rib + 0.03 * n1[i],
            ao: 1.0,
        }
    })
}
fn crack(im: &mut Ink, r: &mut Rng, mut p: [f64; 2], mut a: f64, mut width: f64, mut left: f64, depth: u8) {
    while left > 0.0 && width > 1.2 {
        let step = r.uniform(20.0, 60.0);
        let q = [p[0] + a.cos() * step, p[1] + a.sin() * step];
        im.line(p, q, width, 1.0);
        if depth > 0 && r.random() < 0.095 {
            let turn = a + r.sign() * r.uniform(0.6, 1.2);
            let len = left * r.uniform(0.35, 0.7);
            crack(im, r, q, turn, width * 0.72, len, depth - 1);
        }
        p = q;
        a += r.normal(0.0, 0.33);
        left -= step;
        width *= 0.985;
    }
}
fn sea() -> Texture {
    const N: usize = 4096;
    let (n1, n2) = rayon::join(|| noise(N, N, 2.0, 3.0, 500.0, 71, 1.0), || noise(N, N, 1.4, 30.0, 1600.0, 72, 1.0));
    let at = |i: usize, k: usize| ((i as f64 + 0.5) / N as f64 * 2.0 - 1.0) * snail::SR[k] + snail::SC[k];
    finish("sea", N, N, 1.0, |x, y| {
        let i = y * N + x;
        let q = snail::sea_height(at(x, 0), at(N - 1 - y, 1)) as f32 + 0.006 * n1[i];
        let a = mix(mix([0.020, 0.055, 0.19], [0.05, 0.27, 0.50], ss(-0.06, 0.10, q)), [0.42, 0.70, 0.80], ss(0.05, 0.17, q) * 0.7);
        // the nearest of the contour lines, one every 0.0145
        let step = ((q + 0.055) / 0.0145).round().clamp(0.0, 12.0);
        let ln = ss(0.0016, 0.0006, (q + 0.055 - step * 0.0145).abs());
        let a = mix(a, [0.80, 0.90, 0.95], ln * 0.33 * ss(-0.05, 0.02, q));
        let foam = ss(0.082, 0.104, q + 0.013 * n2[i]);
        let g = ss(0.0020, 0.0008, (q - 0.074).abs());
        Px { rgb: mix(mix(a, [0.96, 0.95, 0.91], foam), [0.97, 0.74, 0.33], g * (1.0 - foam)), rough: 0.07 + 0.25 * foam + 0.1 * g, metal: g * (1.0 - foam), high: 0.05 * n2[i] + 0.9 * foam + 0.25 * g, ao: 1.0 }
    })
}
/// Paints all fourteen sets.
pub fn paint(z: &Glaze) -> Vec<Texture> {
    let ((big, mid), (fine, scratch)) = rayon::join(|| rayon::join(|| n(2.6, 1.0, 60.0, 1), || n(1.6, 6.0, 300.0, 2)), || rayon::join(|| n(0.6, 60.0, 512.0, 3), || scratches(900, 4)));
    let c = Common { big, mid, fine, scratch };
    let (tiles, (shell, sea)) = rayon::join(|| TILES.par_iter().map(|t| tile(t, &c, z)).collect::<Vec<_>>(), || (shell(z), sea()));
    tiles.into_iter().chain([shell, sea]).collect()
}
impl Texture {
    /// The three pictures with the names they are saved under.
    pub fn maps(&self) -> [(&'static str, &[u8]); 3] { [("albedo", &self.albedo), ("orm", &self.orm), ("normal", &self.normal)] }
    /// Half the size, as often as needed to fit.
    pub fn fit(&self, max: usize) -> Texture {
        let half = |p: &[u8]| (0..self.h / 2).into_par_iter().flat_map_iter(|y| (0..self.w / 2 * 3).map(move |i| {
            let k = y * 2 * self.w * 3 + i / 3 * 6 + i % 3;
            ([0, 3, self.w * 3, self.w * 3 + 3].iter().map(|o| u32::from(p[k + o])).sum::<u32>() + 2) / 4
        }).map(|v| v as u8)).collect::<Vec<u8>>();
        let small = Texture { name: self.name, w: self.w / 2, h: self.h / 2, albedo: half(&self.albedo), orm: half(&self.orm), normal: half(&self.normal) };
        if small.w > max { small.fit(max) } else { small }
    }
}
pub fn jpeg(rgb: &[u8], w: usize, h: usize, quality: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = jpeg_encoder::Encoder::new(&mut out, quality);
    e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
    e.encode(rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).expect("picture sizes are fixed");
    out
}
