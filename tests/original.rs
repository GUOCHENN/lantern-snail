//! The model against the original Python one, vertex by vertex.
//! SNAIL_REFERENCE=<folder with ref1.0.bin and ref0.5.bin> cargo test -- --ignored
use snail::geo::Geo;

#[test]
#[ignore = "needs the points written by the original"]
fn same_model() {
    let dir = std::env::var("SNAIL_REFERENCE").expect("SNAIL_REFERENCE");
    for q in ["1.0", "0.5"] {
        let b = std::fs::read(format!("{dir}/ref{q}.bin")).unwrap();
        let mut at = 0;
        let mut take = |n: usize| { at += n; &b[at - n..at] };
        let f = |b: &[u8]| b.as_chunks::<8>().0.iter().map(|c| f64::from_le_bytes(*c)).collect::<Vec<_>>();
        let u = |b: &[u8]| b.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect::<Vec<_>>();
        let light = f(take(24));
        let n = u(take(4))[0] as usize;
        let mut g = Geo::new(q.parse().unwrap());
        let got = snail::snail::build(&mut g, true);
        println!("light {light:?} {got:?}");
        let mut order: Vec<(&str, &str)> = Vec::new();
        for p in &g.parts { if !order.contains(&(p.node, p.mat)) { order.push((p.node, p.mat)); } }
        let mut parts: Vec<_> = g.parts.iter().collect();
        parts.sort_by_key(|p| order.iter().position(|o| *o == (p.node, p.mat)));
        let (mut worst, mut bad, mut worst_uv) = (0f64, 0, 0f64);
        for i in 0..n {
            let name = String::from_utf8(take(32).to_vec()).unwrap();
            let h = u(take(20));
            let v = f(take(h[0] as usize * 24));
            let faces = u(take((h[1] * h[2]) as usize * 4));
            let uv = (h[3] == 1).then(|| f(take((h[1] * h[2]) as usize * 16)));
            let Some(p) = parts.get(i) else { bad += 1; continue };
            let same = name.trim() == format!("{}|{}", p.node, p.mat) && p.v.len() == h[0] as usize && p.f == faces && p.k == h[2] as usize && p.smooth == (h[4] == 1) && p.uv.is_some() == uv.is_some();
            let far = if same { p.v.iter().flatten().zip(&v).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max) } else { 9.0 };
            if let (true, Some(a), Some(b)) = (same, &p.uv, &uv) { worst_uv = a.iter().flatten().zip(b).map(|(a, b)| (a - b).abs()).fold(worst_uv, f64::max); }
            if !same || far > 1e-5 {
                bad += 1;
                if bad < 12 { println!("part {i} {} / {}|{}: {} vertices for {}, off by {far:.2e}, {:.3?} for {:.3?}", name.trim(), p.node, p.mat, p.v.len(), h[0], p.v[0], &v[..3]); }
            }
            worst = worst.max(far);
        }
        println!("{q}: {n} parts, {} here, {bad} differ, worst {worst:.2e}, uv {worst_uv:.2e}", parts.len());
        assert!(bad == 0 && parts.len() == n && worst_uv < 1e-5);
    }
}
