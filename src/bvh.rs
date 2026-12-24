//! A four-wide bounding volume tree with four triangles to a leaf.
use wide::{CmpGe, CmpGt, CmpLe, f32x4};

pub type P = [f32; 3];
fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }

struct Node { lo: [f32x4; 3], hi: [f32x4; 3], child: [u32; 4] }
struct Leaf { a: [f32x4; 3], u: [f32x4; 3], v: [f32x4; 3], id: [u32; 4] }
const LEAF: u32 = 1 << 31;
const NONE: u32 = u32::MAX;

pub struct Bvh { nodes: Vec<Node>, leaves: Vec<Leaf>, pub lo: P, pub hi: P }
#[derive(Clone, Copy)]
pub struct Hit { pub t: f32, pub u: f32, pub v: f32, pub tri: u32 }

#[derive(Clone, Copy)]
struct Bounds { lo: P, hi: P }
const EMPTY: Bounds = Bounds { lo: [f32::MAX; 3], hi: [f32::MIN; 3] };
impl Bounds {
    fn join(self, o: Bounds) -> Bounds { Bounds { lo: std::array::from_fn(|k| self.lo[k].min(o.lo[k])), hi: std::array::from_fn(|k| self.hi[k].max(o.hi[k])) } }
    fn area(self) -> f32 { let d = sub(self.hi, self.lo); if d[0] < 0.0 { 0.0 } else { d[0] * d[1] + d[1] * d[2] + d[2] * d[0] } }
    fn mid(self, k: usize) -> f32 { (self.lo[k] + self.hi[k]) * 0.5 }
}
#[derive(Clone, Copy)]
struct Item { b: Bounds, id: u32 }
enum Tree { Leaf(Bounds, Vec<u32>), Fork(Bounds, Box<[Tree; 2]>) }
impl Tree { fn bounds(&self) -> Bounds { match self { Tree::Leaf(b, _) | Tree::Fork(b, _) => *b } } }

/// Splits where the surface area cost is lowest, looking at 16 places on each axis.
fn grow(items: &mut [Item]) -> Tree {
    let all = items.iter().fold(EMPTY, |a, i| a.join(i.b));
    if items.len() <= 4 { return Tree::Leaf(all, items.iter().map(|i| i.id).collect()); }
    let c = items.iter().fold(EMPTY, |a, i| { let m = [0, 1, 2].map(|k| i.b.mid(k)); a.join(Bounds { lo: m, hi: m }) });
    let mut best = (f32::MAX, 0, 0);
    for k in 0..3 {
        let size = c.hi[k] - c.lo[k];
        if size <= 0.0 { continue; }
        let mut bins = [(EMPTY, 0usize); 16];
        for i in items.iter() {
            let b = (((i.b.mid(k) - c.lo[k]) / size * 16.0) as usize).min(15);
            bins[b] = (bins[b].0.join(i.b), bins[b].1 + 1);
        }
        let mut right = [0f32; 16];
        let (mut b, mut n) = (EMPTY, 0);
        for s in (1..16).rev() { (b, n) = (b.join(bins[s].0), n + bins[s].1); right[s] = b.area() * n.div_ceil(4) as f32; }
        let (mut b, mut n) = (EMPTY, 0);
        for s in 1..16 {
            (b, n) = (b.join(bins[s - 1].0), n + bins[s - 1].1);
            let cost = b.area() * n.div_ceil(4) as f32 + right[s];
            if n > 0 && n < items.len() && cost < best.0 { best = (cost, k, s); }
        }
    }
    let mut at = 0;
    if best.0 < f32::MAX {
        let (k, size) = (best.1, c.hi[best.1] - c.lo[best.1]);
        for i in 0..items.len() {
            if ((((items[i].b.mid(k) - c.lo[k]) / size * 16.0) as usize).min(15)) < best.2 { items.swap(i, at); at += 1; }
        }
    }
    if at == 0 || at == items.len() { at = items.len() / 2; }
    let many = items.len() > 4096;
    let (a, b) = items.split_at_mut(at);
    let (a, b) = if many { rayon::join(|| grow(a), || grow(b)) } else { (grow(a), grow(b)) };
    Tree::Fork(all, Box::new([a, b]))
}
impl Bvh {
    pub fn new(tris: &[[P; 3]]) -> Bvh {
        let mut items: Vec<Item> = tris.iter().enumerate().map(|(i, t)| Item { b: t.iter().fold(EMPTY, |a, p| a.join(Bounds { lo: *p, hi: *p })), id: i as u32 }).collect();
        let tree = grow(&mut items);
        let b = tree.bounds();
        let mut out = Bvh { nodes: Vec::new(), leaves: Vec::new(), lo: b.lo, hi: b.hi };
        match tree {
            Tree::Leaf(b, ids) => { let l = out.leaf(tris, &ids); out.nodes.push(Self::pack(&[(b, l)])); }
            fork @ Tree::Fork(..) => { out.lay(tris, fork); }
        }
        out
    }
    fn pack(c: &[(Bounds, u32)]) -> Node {
        // an empty place gets a box nothing can hit
        let get = |k: usize, f: fn(&Bounds) -> P| f32x4::from(std::array::from_fn::<f32, 4, _>(|i| c.get(i).map_or(f32::NAN, |c| f(&c.0)[k])));
        Node { lo: [0, 1, 2].map(|k| get(k, |b| b.lo)), hi: [0, 1, 2].map(|k| get(k, |b| b.hi)), child: std::array::from_fn(|i| c.get(i).map_or(NONE, |c| c.1)) }
    }
    fn leaf(&mut self, tris: &[[P; 3]], ids: &[u32]) -> u32 {
        let get = |f: &dyn Fn(&[P; 3]) -> P| [0, 1, 2].map(|k| f32x4::from(std::array::from_fn::<f32, 4, _>(|i| ids.get(i).map_or(0.0, |t| f(&tris[*t as usize])[k]))));
        self.leaves.push(Leaf { a: get(&|t| t[0]), u: get(&|t| sub(t[1], t[0])), v: get(&|t| sub(t[2], t[0])), id: std::array::from_fn(|i| ids.get(i).copied().unwrap_or(NONE)) });
        LEAF | (self.leaves.len() - 1) as u32
    }
    fn lay(&mut self, tris: &[[P; 3]], t: Tree) -> u32 {
        let mut kids = vec![t];
        // open the biggest fork until there are four children
        while kids.len() < 4 {
            let Some(i) = (0..kids.len()).filter(|i| matches!(kids[*i], Tree::Fork(..))).max_by(|a, b| kids[*a].bounds().area().total_cmp(&kids[*b].bounds().area())) else { break };
            if let Tree::Fork(_, two) = kids.swap_remove(i) { kids.extend(*two); }
        }
        let at = self.nodes.len();
        self.nodes.push(Self::pack(&[]));
        let c: Vec<(Bounds, u32)> = kids.into_iter().map(|k| { let b = k.bounds(); (b, match k { Tree::Leaf(_, ids) => self.leaf(tris, &ids), fork @ Tree::Fork(..) => self.lay(tris, fork) }) }).collect();
        self.nodes[at] = Self::pack(&c);
        at as u32
    }
    /// The nearest triangle closer than `far`.
    pub fn hit(&self, o: P, d: P, far: f32) -> Option<Hit> {
        let inv = d.map(|x| 1.0 / if x.abs() < 1e-12 { 1e-12f32.copysign(x) } else { x });
        let (o4, d4, i4) = (o.map(f32x4::splat), d.map(f32x4::splat), inv.map(f32x4::splat));
        let mut best = Hit { t: far, u: 0.0, v: 0.0, tri: NONE };
        let mut stack = [(0u32, 0f32); 96];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let (at, near) = stack[n];
            if near > best.t { continue; }
            if at & LEAF != 0 {
                let l = &self.leaves[(at & !LEAF) as usize];
                let cross = |a: &[f32x4; 3], b: &[f32x4; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                let dot = |a: &[f32x4; 3], b: &[f32x4; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                let p = cross(&d4, &l.v);
                let inv = f32x4::ONE / dot(&l.u, &p);
                let s = [o4[0] - l.a[0], o4[1] - l.a[1], o4[2] - l.a[2]];
                let u = dot(&s, &p) * inv;
                let q = cross(&s, &l.u);
                let (v, t) = (dot(&d4, &q) * inv, dot(&l.v, &q) * inv);
                // padded places have no area: their numbers are not a number and fail every test
                let ok = u.cmp_ge(f32x4::ZERO) & v.cmp_ge(f32x4::ZERO) & (u + v).cmp_le(f32x4::ONE) & t.cmp_gt(f32x4::ZERO);
                let mask = ok.move_mask();
                if mask != 0 {
                    let (t, u, v) = (t.to_array(), u.to_array(), v.to_array());
                    for i in 0..4 { if mask >> i & 1 == 1 && t[i] < best.t { best = Hit { t: t[i], u: u[i], v: v[i], tri: l.id[i] }; } }
                }
                continue;
            }
            let node = &self.nodes[at as usize];
            let (mut t0, mut t1) = (f32x4::ZERO, f32x4::splat(best.t));
            for k in 0..3 {
                let (a, b) = ((node.lo[k] - o4[k]) * i4[k], (node.hi[k] - o4[k]) * i4[k]);
                let (a, b) = if inv[k] < 0.0 { (b, a) } else { (a, b) };
                t0 = t0.fast_max(a);
                t1 = t1.fast_min(b);
            }
            let mask = t0.cmp_le(t1 * 1.000_001).move_mask();
            if mask == 0 { continue; }
            let near = t0.to_array();
            let first = n;
            for i in 0..4 {
                if mask >> i & 1 == 1 && node.child[i] != NONE {
                    // nearest on top
                    let mut j = n;
                    while j > first && stack[j - 1].1 < near[i] { stack[j] = stack[j - 1]; j -= 1; }
                    stack[j] = (node.child[i], near[i]);
                    n += 1;
                }
            }
        }
        (best.tri != NONE).then_some(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_what_a_plain_search_finds() {
        let mut r = crate::rng::Rng::new(4);
        let mut p = |k: f64| -> P { std::array::from_fn(|_| r.normal(0.0, k) as f32) };
        let tris: Vec<[P; 3]> = (0..3001).map(|_| { let c = p(1.0); [c, p(0.1), p(0.1)].map(|q| if q == c { c } else { std::array::from_fn(|k| c[k] + q[k]) }) }).collect();
        let all = Bvh::new(&tris);
        let alone: Vec<Bvh> = tris.iter().map(|t| Bvh::new(&[*t])).collect();
        let mut hits = 0;
        for _ in 0..800 {
            let (o, to) = (p(3.0), p(0.7));
            let d = sub(to, o);
            let want = alone.iter().enumerate().filter_map(|(i, b)| b.hit(o, d, 1e9).map(|h| (h.t, i as u32))).min_by(|a, b| a.0.total_cmp(&b.0));
            let got = all.hit(o, d, 1e9).map(|h| (h.t, h.tri));
            assert_eq!(got, want);
            hits += u32::from(got.is_some());
        }
        assert!(hits > 100);
    }
}
