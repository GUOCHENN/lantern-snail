//! From light to picture: Blender's AgX "Medium High Contrast" curve, lantern bloom and a noise filter.
use crate::paint::blur;
use rayon::prelude::*;

pub type C3 = [f32; 3];
fn apply(m: &[C3; 3], c: C3) -> C3 { std::array::from_fn(|i| m[0][i] * c[0] + m[1][i] * c[1] + m[2][i] * c[2]) }

// columns
const TO_2020: [C3; 3] = [[0.6274, 0.0691, 0.0164], [0.3293, 0.9195, 0.0880], [0.0433, 0.0113, 0.8956]];
const FROM_2020: [C3; 3] = [[1.6605, -0.1246, -0.0182], [-0.5876, 1.1329, -0.1006], [-0.0728, -0.0083, 1.1187]];
const INSET: [C3; 3] = [[0.856_627_15, 0.137_318_97, 0.111_898_21], [0.095_121_24, 0.761_242, 0.076_799_42], [0.048_251_606, 0.101_439_04, 0.811_302_37]];
// fitted to what Blender 5.2 writes for the same light
const OUTSET: [C3; 3] = [[1.10139, -0.15991, -0.11554], [-0.14266, 1.13989, -0.11231], [0.02906, 0.01157, 1.22444]];
/// The AgX curve: a toe and a shoulder that meet at middle grey.
fn curve(x: f32) -> f32 {
    const X: f32 = 0.606_06;
    const Y: f32 = 0.4889;
    const SLOPE: f32 = 2.38028;
    let reach = |x: f32, y: f32, p: f32| ((SLOPE * x).powf(-p) * ((SLOPE * x / y).powf(p) - 1.0)).powf(-1.0 / p);
    let (size, p) = if x < X { (-reach(X, Y, 1.51236), 1.51236) } else { (reach(1.0 - X, 1.0 - Y, 1.53835), 1.53835) };
    let u = SLOPE * (x - X) / size;
    size * u / (1.0 + u.abs().powf(p)).powf(1.0 / p) + Y
}

/// Scene light to a picture value between 0 and 1.
pub fn agx(c: C3, exposure: f32) -> C3 {
    let k = exposure.exp2();
    let c = apply(&INSET, apply(&TO_2020, c.map(|x| x.max(0.0) * k)));
    let c = c.map(|x| {
        let x = ((x.max(1e-10).log2() + 12.47393) / 16.5).clamp(0.0, 1.0);
        let x = ((x - 0.606_06) * 1.2 + 0.606_06).clamp(0.0, 1.0);
        curve(x).clamp(0.0, 1.0).powf(2.4)
    });
    let c = apply(&FROM_2020, apply(&OUTSET, c));
    c.map(|x| { let x = x.clamp(0.0, 1.0); if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 } })
}
/// Soft glow around warm lights, a little darkness in the corners and a whisper of grain.
pub fn bloom(p: &mut [C3], w: usize, h: usize) {
    let k = w as f32 / 1920.0;
    let hot: Vec<C3> = p.par_iter().map(|c| {
        let l = c[0].max(c[1]).max(c[2]);
        let a = ((l - 0.80) / 0.2).clamp(0.0, 1.0) * ((c[0] - c[2] * 0.80) * 4.0 + 0.10).clamp(0.0, 1.0);
        c.map(|x| x * a)
    }).collect();
    let glow: Vec<Vec<f32>> = (0..3).into_par_iter().map(|c| {
        let plane: Vec<f32> = hot.iter().map(|p| p[c]).collect();
        let layers: Vec<(Vec<f32>, f32)> = [(6.0, 0.35), (22.0, 0.38), (70.0, 0.50)].into_par_iter().map(|(s, g)| (blur(plane.clone(), w, h, (s * k).max(0.3)), g)).collect();
        (0..w * h).map(|i| layers.iter().map(|(l, g)| l[i] * g).sum::<f32>().clamp(0.0, 0.9) * [1.0, 0.80, 0.55][c]).collect()
    }).collect();
    p.par_iter_mut().enumerate().for_each(|(i, c)| {
        let (x, y) = ((i % w) as f32 / w as f32 * 2.0 - 1.0, (i / w) as f32 / h as f32 * 2.0 - 1.0);
        let edge = 1.0 - 0.20 * (x.hypot(y) - 0.55).clamp(0.0, 1.0);
        let n = (i as u32).wrapping_mul(0x9E37_79B9);
        let n = (n ^ (n >> 15)).wrapping_mul(0x85EB_CA6B);
        let grain = ((n >> 16) as f32 - (n & 0xffff) as f32) / 65536.0 * 0.009;
        *c = std::array::from_fn(|k| (1.0 - (1.0 - c[k]) * (1.0 - glow[k][i])) * edge + grain);
    });
}
/// What the noise filter may look at, one entry for each pixel.
pub struct Guide { pub albedo: Vec<C3>, pub normal: Vec<C3>, pub depth: Vec<f32>, pub var: Vec<f32> }

fn lum(c: C3) -> f32 { 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2] }
/// Brightness around each pixel.
pub fn soft_light(p: &[C3], w: usize, h: usize) -> Vec<f32> { blur(p.iter().map(|c| lum(*c).min(4.0)).collect(), w, h, 2.0) }
/// An edge-aware wavelet filter. It smooths light, not paint: the surface colour is divided out first.
pub fn denoise(p: &[C3], g: &Guide, w: usize, h: usize) -> Vec<C3> {
    let paint = |i: usize| g.albedo[i].map(|x| x.max(0.02));
    let mut c: Vec<C3> = (0..w * h).into_par_iter().map(|i| { let a = paint(i); std::array::from_fn(|k| p[i][k] / a[k]) }).collect();
    let mut var: Vec<f32> = (0..w * h).into_par_iter().map(|i| g.var[i] / lum(paint(i)).powi(2)).collect();
    let spread = |i: usize| (1.0 - g.normal[i].iter().map(|x| x * x).sum::<f32>()).clamp(0.0, 1.0) * f32::from(g.depth[i] < 900.0);
    for step in [1i32, 2, 4, 8] {
        let soft = blur(var.clone(), w, h, 1.0);
        let next: Vec<(C3, f32)> = (0..w * h).into_par_iter().map(|i| {
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            let (l0, sd) = (lum(c[i]), 3.0 * soft[i].max(0.0).sqrt() + 1e-4);
            let (mut sum, mut v, mut total) = ([0f32; 3], 0f32, 0f32);
            for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    let (u, t) = (x + dx * step, y + dy * step);
                    if u < 0 || t < 0 || u >= w as i32 || t >= h as i32 { continue; }
                    let j = t as usize * w + u as usize;
                    let base = [0.375, 0.25, 0.0625];
                    let (a, b) = (g.normal[i], g.normal[j]);
                    // out of focus every pixel sees many surfaces: there the guides themselves are noisy
                    let loose = 1.0 + 60.0 * spread(i).min(spread(j));
                    let n = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>() * 32.0;
                    let far = (g.depth[i] - g.depth[j]).abs() / (0.004 * g.depth[i] * step as f32 + 1e-5);
                    let paint = (0..3).map(|k| (g.albedo[i][k] - g.albedo[j][k]).abs()).sum::<f32>() * 4.0;
                    let k = if i == j { 1.0 } else { (-(l0 - lum(c[j])).abs() / sd - (n + far + paint) / loose).exp() } * base[dx.unsigned_abs() as usize] * base[dy.unsigned_abs() as usize];
                    for q in 0..3 { sum[q] += c[j][q] * k; }
                    v += var[j] * k * k;
                    total += k;
                }
            }
            (sum.map(|x| x / total), v / (total * total))
        }).collect();
        (c, var) = next.into_iter().unzip();
    }
    (0..w * h).into_par_iter().map(|i| { let a = paint(i); std::array::from_fn(|k| c[i][k] * a[k]) }).collect()
}
