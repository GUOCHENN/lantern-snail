//! numpy's `default_rng`: PCG64 seeded by SeedSequence. The original sculpture was scattered
//! with it, so the same numbers put every leaf, crack and spray bead in the same place.

pub struct Rng { state: u128, inc: u128, half: Option<u32> }

const PCG: u128 = 0x2360_ED05_1FC6_5DA4_4385_DF64_9FCC_F645;
const ZIG_R: f64 = 3.654_152_885_361_009;
const ZIG_V: f64 = 0.004928673233974658;

struct Zig { k: [u64; 256], w: [f64; 256], f: [f64; 256] }
static ZIG: std::sync::LazyLock<Zig> = std::sync::LazyLock::new(|| {
    let m = (1u64 << 52) as f64;
    let gauss = |x: f64| (-0.5 * x * x).exp();
    let mut z = Zig { k: [0; 256], w: [0.0; 256], f: [1.0; 256] };
    let mut x = ZIG_R;
    let q = ZIG_V / gauss(x);
    (z.k[0], z.w[0]) = ((x / q * m) as u64, q / m);
    (z.w[255], z.f[255]) = (x / m, gauss(x));
    for i in (1..255).rev() {
        let next = (-2.0 * (ZIG_V / x + gauss(x)).ln()).sqrt();
        z.k[i + 1] = (next / x * m) as u64;
        x = next;
        (z.w[i], z.f[i]) = (x / m, gauss(x));
    }
    z
});

impl Rng {
    pub fn new(seed: u64) -> Self {
        let (mut h, mut pool) = (0x43b0_d7e5u32, [0u32; 4]);
        let mut hash = |mut v: u32| {
            v ^= h;
            h = h.wrapping_mul(0x931e_8875);
            v = v.wrapping_mul(h);
            v ^ (v >> 16)
        };
        for (i, p) in pool.iter_mut().enumerate() {
            *p = hash(match i { 0 => seed as u32, 1 => (seed >> 32) as u32, _ => 0 });
        }
        for src in 0..4 {
            for dst in 0..4 {
                if src != dst {
                    let r = 0xca01_f9ddu32.wrapping_mul(pool[dst]).wrapping_sub(0x4973_f715u32.wrapping_mul(hash(pool[src])));
                    pool[dst] = r ^ (r >> 16);
                }
            }
        }
        let mut h = 0x8b51_f9ddu32;
        let words: [u32; 8] = std::array::from_fn(|i| {
            let mut v = pool[i % 4] ^ h;
            h = h.wrapping_mul(0x58f3_8ded);
            v = v.wrapping_mul(h);
            v ^ (v >> 16)
        });
        let long = |i: usize| u128::from(words[2 * i]) | u128::from(words[2 * i + 1]) << 32;
        let mut r = Rng { state: 0, inc: (long(2) << 64 | long(3)) << 1 | 1, half: None };
        r.step();
        r.state = r.state.wrapping_add(long(0) << 64 | long(1));
        r.step();
        r
    }
    fn step(&mut self) { self.state = self.state.wrapping_mul(PCG).wrapping_add(self.inc); }
    fn next64(&mut self) -> u64 {
        self.step();
        ((self.state >> 64) as u64 ^ self.state as u64).rotate_right((self.state >> 122) as u32)
    }
    fn next32(&mut self) -> u32 {
        if let Some(h) = self.half.take() { return h; }
        let v = self.next64();
        self.half = Some((v >> 32) as u32);
        v as u32
    }
    pub fn random(&mut self) -> f64 { (self.next64() >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn uniform(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.random() }
    /// A whole number in `lo..hi`.
    pub fn integers(&mut self, lo: i64, hi: i64) -> i64 {
        let n = (hi - lo) as u32;
        let mut m = u64::from(self.next32()) * u64::from(n);
        if (m as u32) < n {
            let limit = (u32::MAX - (n - 1)) % n;
            while (m as u32) < limit { m = u64::from(self.next32()) * u64::from(n); }
        }
        lo + (m >> 32) as i64
    }
    pub fn sign(&mut self) -> f64 { if self.integers(0, 2) == 0 { -1.0 } else { 1.0 } }
    fn gauss(&mut self) -> f64 {
        loop {
            let r = self.next64();
            let i = (r & 255) as usize;
            let bits = (r >> 9) & 0x000f_ffff_ffff_ffff;
            let x = bits as f64 * ZIG.w[i] * if r >> 8 & 1 == 1 { -1.0 } else { 1.0 };
            if bits < ZIG.k[i] { return x; }
            if i == 0 {
                loop {
                    let a = -(-self.random()).ln_1p() / ZIG_R;
                    let b = -(-self.random()).ln_1p();
                    if b + b > a * a { return if bits >> 8 & 1 == 1 { -(ZIG_R + a) } else { ZIG_R + a }; }
                }
            } else if (ZIG.f[i - 1] - ZIG.f[i]) * self.random() + ZIG.f[i] < (-0.5 * x * x).exp() {
                return x;
            }
        }
    }
    pub fn normal(&mut self, mean: f64, sd: f64) -> f64 { mean + sd * self.gauss() }
    pub fn normal3(&mut self, sd: f64) -> [f64; 3] { std::array::from_fn(|_| self.normal(0.0, sd)) }
    fn gamma(&mut self, shape: f64) -> f64 {
        let b = shape - 1.0 / 3.0;
        let c = 1.0 / (9.0 * b).sqrt();
        loop {
            let (x, v) = loop {
                let x = self.gauss();
                if 1.0 + c * x > 0.0 { break (x, (1.0 + c * x).powi(3)); }
            };
            let u = self.random();
            if u < 1.0 - 0.0331 * x.powi(4) || u.ln() < 0.5 * x * x + b * (1.0 - v + v.ln()) { return b * v; }
        }
    }
    /// For shapes above one, which is all the snail needs.
    pub fn beta(&mut self, a: f64, b: f64) -> f64 {
        let x = self.gamma(a);
        x / (x + self.gamma(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numpy_numbers() {
        // np.random.default_rng(5): random, normal ×2, integers(4,9) ×2, choice, beta, random
        let mut r = Rng::new(5);
        let got = [r.random(), r.normal(0.0, 1.0), r.normal(0.0, 1.0), r.integers(4, 9) as f64, r.integers(4, 9) as f64, r.sign(), r.beta(1.6, 2.6), r.random()];
        for (g, w) in got.iter().zip(NUMPY) { assert!((g - w).abs() < 1e-14, "{got:?}"); }
        let mut r = Rng::new(7);
        let sum: f64 = (0..200_000).map(|_| r.normal(0.0, 1.0).powi(3)).sum();
        assert!((sum - NUMPY_CUBES).abs() < 1e-6, "{sum}");
    }
    const NUMPY: [f64; 8] = [0.8050029237453802, -1.324358995628145, -0.24836162209524854, 7.0, 5.0, 1.0, 0.5216341422121885, 0.9991761150650714];
    const NUMPY_CUBES: f64 = 161.07821131674007;
}
