//! Vectors, 3×4 matrices and the few numpy helpers the model is written with.
use std::ops::Mul;
pub use std::f64::consts::PI;

pub type V3 = [f64; 3];

pub fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
pub fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn mul(a: V3, k: f64) -> V3 { [a[0] * k, a[1] * k, a[2] * k] }
pub fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn norm(a: V3) -> f64 { dot(a, a).sqrt() }
pub fn unit(a: V3) -> V3 { mul(a, 1.0 / norm(a)) }
pub fn lerp(a: V3, b: V3, t: f64) -> V3 { add(mul(a, 1.0 - t), mul(b, t)) }

/// Rotation, scale and offset: the first three columns and the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M4(pub [[f64; 4]; 3]);
pub const I: M4 = M4([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]);

impl Mul for M4 {
    type Output = M4;
    fn mul(self, o: M4) -> M4 {
        let mut m = [[0.0; 4]; 3];
        for (r, a) in m.iter_mut().zip(self.0) {
            for (c, out) in r.iter_mut().enumerate() {
                *out = a[0] * o.0[0][c] + a[1] * o.0[1][c] + a[2] * o.0[2][c] + if c == 3 { a[3] } else { 0.0 };
            }
        }
        M4(m)
    }
}
impl M4 {
    pub fn at(&self, p: V3) -> V3 { add(self.dir(p), self.origin()) }
    pub fn dir(&self, v: V3) -> V3 { self.0.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2]) }
    pub fn origin(&self) -> V3 { self.0.map(|r| r[3]) }
    pub fn det(&self) -> f64 { dot(self.col(0), cross(self.col(1), self.col(2))) }
    fn col(&self, i: usize) -> V3 { self.0.map(|r| r[i]) }
}
pub fn t(x: f64, y: f64, z: f64) -> M4 { M4([[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z]]) }
pub fn tv(p: V3) -> M4 { t(p[0], p[1], p[2]) }
pub fn s3(x: f64, y: f64, z: f64) -> M4 { M4([[x, 0.0, 0.0, 0.0], [0.0, y, 0.0, 0.0], [0.0, 0.0, z, 0.0]]) }
pub fn s1(k: f64) -> M4 { s3(k, k, k) }
pub fn rx(a: f64) -> M4 { let (s, c) = a.sin_cos(); M4([[1.0, 0.0, 0.0, 0.0], [0.0, c, -s, 0.0], [0.0, s, c, 0.0]]) }
pub fn ry(a: f64) -> M4 { let (s, c) = a.sin_cos(); M4([[c, 0.0, s, 0.0], [0.0, 1.0, 0.0, 0.0], [-s, 0.0, c, 0.0]]) }
pub fn rz(a: f64) -> M4 { let (s, c) = a.sin_cos(); M4([[c, -s, 0.0, 0.0], [s, c, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]) }

/// A matrix at `o` whose z points along `z`; `x` is only a hint.
pub fn frame_x(o: V3, z: V3, x: V3) -> M4 {
    let z = unit(z);
    let x = if dot(z, x).abs() / norm(x) > 0.98 { [0.0, 1.0, 0.0] } else { x };
    let x = unit(sub(x, mul(z, dot(z, x))));
    let y = cross(z, x);
    M4([0, 1, 2].map(|i| [x[i], y[i], z[i], o[i]]))
}
pub fn frame(o: V3, z: V3) -> M4 { frame_x(o, z, [1.0, 0.0, 0.0]) }

pub fn linspace(a: f64, b: f64, n: usize) -> Vec<f64> {
    let step = (b - a) / (n.max(2) - 1) as f64;
    (0..n).map(|i| if i + 1 == n && n > 1 { b } else { i as f64 * step + a }).collect()
}
/// `n` angles once around, without repeating the first.
pub fn around(a: f64, b: f64, n: usize) -> Vec<f64> {
    let step = (b - a) / n as f64;
    (0..n).map(|i| i as f64 * step + a).collect()
}
pub fn interp(x: f64, xs: &[f64], ys: &[f64]) -> f64 {
    let last = xs.len() - 1;
    if x <= xs[0] { return ys[0]; }
    if x >= xs[last] { return ys[last]; }
    let i = xs.partition_point(|v| *v <= x) - 1;
    ys[i] + (ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i]) * (x - xs[i])
}
