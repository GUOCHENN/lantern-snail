//! From parts to triangles: materials, smooth normals, motion, and the GLB file.
use crate::{geo::{Geo, Part}, math::*, paint::{self, Texture}, snail};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::HashMap;

pub struct Material { pub name: &'static str, pub color: [f32; 3], pub rough: f32, pub emit: [f32; 3], pub power: f32, pub glass: bool, pub coat: f32, pub coat_rough: f32, pub painted: bool, pub bump: f32, pub scale: f64 }
const fn plain(name: &'static str, color: [f32; 3], rough: f32) -> Material { Material { name, color, rough, emit: [0.0; 3], power: 0.0, glass: false, coat: 0.0, coat_rough: 0.03, painted: false, bump: 1.0, scale: 1.0 } }
const fn light(name: &'static str, color: [f32; 3], rough: f32, emit: [f32; 3], power: f32) -> Material { Material { emit, power, ..plain(name, color, rough) } }
const fn tex(name: &'static str, scale: f64) -> Material { Material { painted: true, scale, ..plain(name, [1.0; 3], 1.0) } }
const fn glazed(name: &'static str, scale: f64, bump: f32) -> Material { Material { coat: 0.6, coat_rough: 0.05, bump, ..tex(name, scale) } }
pub const MATERIALS: [Material; 25] = [
    tex("brass", 1.1), tex("verdigris", 1.0), tex("iron", 1.5), tex("gold", 1.5), tex("wood", 1.3), tex("stone", 0.45), tex("moss", 1.6), tex("plaster", 1.2),
    glazed("porcelain", 0.55, 0.7), glazed("indigo", 1.0, 1.0), tex("rope", 3.0), tex("nacre", 0.6), glazed("shell", 1.0, 0.7), glazed("sea", 1.0, 1.0),
    light("glow", [1.0, 0.62, 0.25], 0.35, [1.0, 0.50, 0.16], 9.0), light("lamp", [1.0, 0.8, 0.5], 0.3, [1.0, 0.68, 0.32], 38.0),
    Material { coat: 1.0, ..plain("eye", [0.02, 0.03, 0.07], 0.03) }, light("iris", [0.9, 0.5, 0.12], 0.25, [1.0, 0.46, 0.10], 2.0),
    light("spark", [1.0; 3], 0.2, [1.0, 0.95, 0.85], 2.5), Material { glass: true, ..plain("glass", [0.93, 0.98, 1.0], 0.02) },
    light("paper", [1.0, 0.86, 0.66], 0.7, [1.0, 0.48, 0.16], 3.2), plain("cloth", [0.72, 0.20, 0.16], 0.85), plain("linen", [0.86, 0.84, 0.78], 0.9),
    Material { coat: 0.6, ..plain("blush", [0.92, 0.42, 0.34], 0.35) }, plain("ink", [0.03, 0.05, 0.14], 0.25),
];
pub fn material(name: &str) -> usize { MATERIALS.iter().position(|m| m.name == name).expect("every part uses a known material") }

/// Triangles of one material on one moving node, around that node's pivot.
#[derive(Default)]
pub struct Mesh { pub node: usize, pub mat: usize, pub pos: Vec<[f32; 3]>, pub nor: Vec<[f32; 3]>, pub uv: Vec<[f32; 2]>, pub idx: Vec<u32>, /// where each part starts in `idx`
    pub parts: Vec<u32> }
pub struct Node { pub name: &'static str, pub pivot: V3, pub parent: Option<usize> }
pub struct Model { pub nodes: Vec<Node>, pub meshes: Vec<Mesh>, pub light: V3, pub parts: usize }

/// One piece with normals: smooth across an edge unless it turns more than 38°.
fn soften(p: &Part) -> Mesh {
    let (k, faces) = (p.k, p.f.len() / p.k);
    let at = |c: usize| p.v[p.f[c] as usize];
    let normal: Vec<V3> = (0..faces).map(|f| (0..k).fold([0.0; 3], |n, i| add(n, cross(sub(at(f * k + i), at(f * k)), sub(at(f * k + (i + 1) % k), at(f * k)))))).map(|n| { let l = norm(n); if l > 0.0 { mul(n, 1.0 / l) } else { n } }).collect();
    let mut root: Vec<u32> = (0..p.f.len() as u32).collect();
    fn find(r: &mut [u32], mut i: u32) -> u32 { while r[i as usize] != i { r[i as usize] = r[r[i as usize] as usize]; i = r[i as usize]; } i }
    if p.smooth {
        // points in the same place count as one, so seams and poles shade as if they were closed
        let mut same: HashMap<[i64; 3], u32> = HashMap::with_capacity(p.v.len());
        let id: Vec<u32> = p.v.iter().enumerate().map(|(i, v)| *same.entry(v.map(|x| (x * 1e7).round() as i64)).or_insert(i as u32)).collect();
        let mut edges: HashMap<(u32, u32), Vec<(u32, u32)>> = HashMap::with_capacity(p.f.len());
        for c in 0..p.f.len() {
            let d = c / k * k + (c + 1) % k;
            let (a, b) = (id[p.f[c] as usize], id[p.f[d] as usize]);
            if a != b { edges.entry((a.min(b), a.max(b))).or_default().push(if a < b { (c as u32, d as u32) } else { (d as u32, c as u32) }); }
        }
        let limit = 38f64.to_radians().cos();
        for e in edges.values() {
            let [(a0, b0), (a1, b1)] = e[..] else { continue };
            if dot(normal[a0 as usize / k], normal[a1 as usize / k]) < limit { continue; }
            for (x, y) in [(a0, a1), (b0, b1)] { let (x, y) = (find(&mut root, x), find(&mut root, y)); root[x as usize] = y; }
        }
    }
    let mut sum = vec![[0.0; 3]; p.f.len()];
    let group: Vec<u32> = (0..p.f.len() as u32).map(|c| find(&mut root, c)).collect();
    for c in 0..p.f.len() {
        let f = c / k * k;
        let (a, b) = (sub(at(f + (c + 1) % k), at(c)), sub(at(f + (c + k - 1) % k), at(c)));
        let angle = (dot(a, b) / (norm(a) * norm(b)).max(1e-30)).clamp(-1.0, 1.0).acos();
        let s = &mut sum[group[c] as usize];
        *s = add(*s, mul(normal[c / k], angle));
    }
    let scale = MATERIALS[material(p.mat)].scale;
    let mut m = Mesh::default();
    let mut seen: HashMap<(u32, u32, [u32; 2]), u32> = HashMap::with_capacity(p.v.len());
    let corner: Vec<u32> = (0..p.f.len()).map(|c| {
        let uv = match &p.uv {
            Some(uv) => uv[c],
            None => { // straight onto the face, from the side it looks at most
                let n = normal[c / k].map(f64::abs);
                let q = at(c);
                if n[0] >= n[1] && n[0] >= n[2] { [q[1], q[2]] } else if n[1] >= n[2] { [q[0], q[2]] } else { [q[0], q[1]] }
            }
        }.map(|x| (x * scale) as f32);
        *seen.entry((p.f[c], group[c], uv.map(f32::to_bits))).or_insert_with(|| {
            let (n, l) = (sum[group[c] as usize], norm(sum[group[c] as usize]));
            m.pos.push(at(c).map(|x| x as f32));
            m.nor.push(if l > 0.0 { mul(n, 1.0 / l) } else { [0.0, 0.0, 1.0] }.map(|x| x as f32));
            m.uv.push(uv);
            m.pos.len() as u32 - 1
        })
    }).collect();
    for f in corner.chunks_exact(k) {
        for t in 1..k - 1 {
            let t = [f[0], f[t], f[t + 1]];
            // poles leave triangles without any area
            let q = t.map(|i| m.pos[i as usize]);
            if q[0] != q[1] && q[1] != q[2] && q[2] != q[0] { m.idx.extend(t); }
        }
    }
    m
}
impl Model {
    pub fn build(quality: f64, with_base: bool) -> Model {
        let mut g = Geo::new(quality);
        let light = snail::build(&mut g, with_base);
        let mut nodes = vec![Node { name: "Body", pivot: [0.0; 3], parent: None }, Node { name: "Shell", pivot: [0.0; 3], parent: None }];
        for (name, pivot) in &g.pivots {
            let parent = match *name { "Head" => 0, "EyeL" | "EyeR" => nodes.iter().position(|n| n.name == "Head").unwrap_or(0), _ => 1 };
            nodes.push(Node { name, pivot: *pivot, parent: Some(parent) });
        }
        if with_base { nodes.push(Node { name: "Base", pivot: [0.0; 3], parent: None }); }
        let soft: Vec<Mesh> = g.parts.par_iter().map(soften).collect();
        let mut meshes: Vec<Mesh> = Vec::new();
        for (p, s) in g.parts.iter().zip(soft) {
            let (node, mat) = (nodes.iter().position(|n| n.name == p.node).expect("known node"), material(p.mat));
            let i = meshes.iter().position(|m| m.node == node && m.mat == mat).unwrap_or_else(|| { meshes.push(Mesh { node, mat, ..Mesh::default() }); meshes.len() - 1 });
            let m = &mut meshes[i];
            let first = m.pos.len() as u32;
            let o = nodes[node].pivot.map(|x| x as f32);
            m.parts.push(m.idx.len() as u32);
            m.pos.extend(s.pos.iter().map(|q| [q[0] - o[0], q[1] - o[1], q[2] - o[2]]));
            m.nor.extend(s.nor);
            m.uv.extend(s.uv);
            m.idx.extend(s.idx.iter().map(|i| i + first));
        }
        Model { nodes, meshes, light, parts: g.parts.len() }
    }
    pub fn triangles(&self) -> usize { self.meshes.iter().map(|m| m.idx.len() / 3).sum() }
    /// Where every node stands at a moment of the loop (0 to 1).
    pub fn pose(&self, time: f64) -> Vec<M4> {
        let mut out: Vec<M4> = Vec::new();
        for n in &self.nodes {
            let own = match motion(n.name, time) { Some((axis, a)) => [rx, ry, rz][axis](a), None => I };
            // the parent's place, then this node's own turn about its pivot
            out.push(match n.parent { Some(p) => out[p] * tv(sub(n.pivot, self.nodes[p].pivot)) * own, None => tv(n.pivot) * own });
        }
        out
    }
}
/// The clockwork: which axis a node turns about, and how far.
pub fn motion(node: &str, time: f64) -> Option<(usize, f64)> {
    let turn = time * 2.0 * PI;
    Some(match node {
        "Ring1" => (1, turn), "Ring2" => (1, -turn), "Ring3" => (2, turn),
        "GearL" | "GearR" => (0, turn * 3.0),
        "Lens" => (2, turn * 4.0),
        "Vane" => (2, 0.5 * turn.sin() + 0.2 * (turn * 3.0).sin()),
        "Head" => (0, 0.022 * (turn * 2.0).sin()),
        "EyeL" => (1, 0.05 * (turn * 3.0).sin()), "EyeR" => (1, 0.05 * (turn * 3.0 + 1.0).sin() - 0.05 * 1f64.sin()),
        _ => return None,
    })
}
/// Loop length of the clockwork in the GLB, in seconds.
pub const LOOP: f64 = 24.0;

/// A viewpoint: place, target, lens in millimetres, f-stop and focus point.
pub struct Camera { pub name: &'static str, pub at: V3, pub to: V3, pub lens: f64, pub f: f64, pub focus: V3, pub tall: bool }
const fn cam(name: &'static str, at: V3, to: V3, lens: f64, f: f64, focus: V3, tall: bool) -> Camera { Camera { name, at, to, lens, f, focus, tall } }
pub const CAMERAS: [Camera; 8] = [
    cam("hero", [10.6, 9.6, 3.3], [0.05, -0.15, 2.62], 52.0, 1.1, [0.6, 1.7, 2.4], true),
    cam("face", [2.3, 8.4, 3.25], [0.0, 2.3, 2.98], 62.0, 0.8, [0.2, 2.95, 2.7], false),
    cam("town", [3.3, 3.7, 5.35], [0.0, -0.35, 3.95], 50.0, 0.5, [0.2, 0.1, 4.0], false),
    cam("rose", [4.4, 0.9, 2.35], [0.6, -0.35, 1.98], 60.0, 0.4, [0.8, -0.38, 1.98], false),
    cam("lamp", [2.9, -3.4, 6.0], [0.0, -0.62, 5.22], 70.0, 0.4, [0.1, -0.6, 5.3], false),
    cam("side", [15.4, -0.4, 3.0], [0.0, -0.4, 2.62], 48.0, 0.0, [0.0; 3], false),
    cam("back", [-9.6, -10.4, 4.6], [0.0, -0.45, 2.62], 50.0, 1.4, [0.0, -1.5, 2.6], false),
    cam("front", [0.0, 14.0, 2.5], [0.0, 0.0, 2.55], 52.0, 0.0, [0.0; 3], true),
];

/// What goes into the file.
pub struct Export { pub max_texture: usize, pub quality: u8, pub small: bool }

/// Blender's z-up to glTF's y-up.
fn up(p: [f32; 3]) -> [f32; 3] { [p[0], p[2], -p[1]] }
struct Bin { data: Vec<u8>, views: Vec<Value>, accessors: Vec<Value> }
impl Bin {
    fn view(&mut self, bytes: impl IntoIterator<Item = u8>, target: Option<u32>, stride: Option<usize>) -> usize {
        while !self.data.len().is_multiple_of(4) { self.data.push(0); }
        let start = self.data.len();
        self.data.extend(bytes);
        let mut v = json!({"buffer": 0, "byteOffset": start, "byteLength": self.data.len() - start});
        if let Some(t) = target { v["target"] = json!(t); }
        if let Some(s) = stride { v["byteStride"] = json!(s); }
        self.views.push(v);
        self.views.len() - 1
    }
    fn accessor(&mut self, view: usize, kind: u32, count: usize, shape: &str, extra: Value) -> usize {
        let mut a = json!({"bufferView": view, "componentType": kind, "count": count, "type": shape});
        if let (Some(a), Some(e)) = (a.as_object_mut(), extra.as_object()) { a.extend(e.clone()); }
        self.accessors.push(a);
        self.accessors.len() - 1
    }
    fn floats<const N: usize>(&mut self, v: &[[f32; N]], target: Option<u32>, bounds: bool) -> usize {
        let view = self.view(v.iter().flatten().flat_map(|x| x.to_le_bytes()), target, None);
        let ends = |f: fn(f32, f32) -> f32| (0..N).map(|k| v.iter().map(|p| p[k]).reduce(f).unwrap_or(0.0)).collect::<Vec<_>>();
        self.accessor(view, 5126, v.len(), ["SCALAR", "VEC2", "VEC3", "VEC4"][N - 1], if bounds { json!({"min": ends(f32::min), "max": ends(f32::max)}) } else { json!({}) })
    }
}
/// The finished piece as one GLB: textures inside, clockwork moving, eight cameras and the lamp.
pub fn glb(m: &Model, textures: &[Texture], o: &Export) -> Vec<u8> {
    let mut b = Bin { data: Vec::new(), views: Vec::new(), accessors: Vec::new() };
    let used: Vec<usize> = (0..MATERIALS.len()).filter(|i| m.meshes.iter().any(|x| x.mat == *i)).collect();
    // pictures
    let sets: Vec<&Texture> = textures.iter().filter(|t| used.iter().any(|u| MATERIALS[*u].name == t.name)).collect();
    let files: Vec<(String, Vec<u8>)> = sets.par_iter().flat_map_iter(|t| {
        let small = (t.w > o.max_texture).then(|| t.fit(o.max_texture));
        let t = small.as_ref().unwrap_or(t);
        t.maps().map(|(n, p)| (format!("{}_{n}", t.name), paint::jpeg(p, t.w, t.h, o.quality)))
    }).collect();
    let images: Vec<Value> = files.into_iter().map(|(name, f)| json!({"name": name, "mimeType": "image/jpeg", "bufferView": b.view(f, None, None)})).collect();
    let materials: Vec<Value> = used.iter().map(|i| {
        let x = &MATERIALS[*i];
        let mut v = json!({"name": x.name, "doubleSided": true, "pbrMetallicRoughness": {"baseColorFactor": [x.color[0], x.color[1], x.color[2], 1.0], "metallicFactor": 0.0, "roughnessFactor": x.rough}});
        let mut ext = serde_json::Map::new();
        if let Some(t) = sets.iter().position(|t| x.painted && t.name == x.name).map(|t| t * 3) {
            v["pbrMetallicRoughness"] = json!({"baseColorTexture": {"index": t}, "metallicRoughnessTexture": {"index": t + 1}});
            v["normalTexture"] = json!({"index": t + 2, "scale": x.bump});
            v["occlusionTexture"] = json!({"index": t + 1});
        }
        if x.power > 0.0 { v["emissiveFactor"] = json!(x.emit); ext.insert("KHR_materials_emissive_strength".into(), json!({"emissiveStrength": x.power})); }
        if x.glass { ext.insert("KHR_materials_transmission".into(), json!({"transmissionFactor": 1.0})); }
        if x.coat > 0.0 { ext.insert("KHR_materials_clearcoat".into(), json!({"clearcoatFactor": x.coat, "clearcoatRoughnessFactor": x.coat_rough})); }
        if !ext.is_empty() { v["extensions"] = Value::Object(ext); }
        v
    }).collect();
    // geometry, one mesh for each node
    let (mut meshes, mut nodes) = (Vec::new(), Vec::new());
    let place = |p: V3| up(p.map(|x| x as f32));
    for (i, n) in m.nodes.iter().enumerate() {
        let from = n.parent.map_or([0.0; 3], |p| m.nodes[p].pivot);
        nodes.push(json!({"name": n.name, "translation": place(sub(n.pivot, from))}));
        let own: Vec<&Mesh> = m.meshes.iter().filter(|x| x.node == i).collect();
        let ends = |f: fn(f32, f32) -> f32| [0, 1, 2].map(|k| own.iter().flat_map(|x| x.pos.iter().map(|p| up(*p)[k])).reduce(f).unwrap_or(0.0));
        let (lo, hi) = (ends(f32::min), ends(f32::max));
        let mid = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
        let half = (0..3).map(|k| (hi[k] - lo[k]) / 2.0).fold(1e-6, f32::max);
        let prims: Vec<Value> = own.iter().map(|x| {
            let vertex = Some(34962);
            let (pos, nor) = if o.small {
                let q: Vec<[i16; 4]> = x.pos.iter().map(|p| { let p = up(*p); let c = |k: usize| ((p[k] - mid[k]) / half * 32767.0).round() as i16; [c(0), c(1), c(2), 0] }).collect();
                let e = |f: fn(i16, i16) -> i16| [0, 1, 2].map(|k| q.iter().map(|p| p[k]).reduce(f).unwrap_or(0));
                let view = b.view(q.iter().flatten().flat_map(|v| v.to_le_bytes()), vertex, Some(8));
                let pos = b.accessor(view, 5122, q.len(), "VEC3", json!({"normalized": true, "min": e(i16::min), "max": e(i16::max)}));
                let view = b.view(x.nor.iter().flat_map(|n| { let n = up(*n).map(|v| (v * 127.0).round() as i8 as u8); [n[0], n[1], n[2], 0] }), vertex, Some(4));
                (pos, b.accessor(view, 5120, x.nor.len(), "VEC3", json!({"normalized": true})))
            } else {
                let turn = |v: &[[f32; 3]]| v.iter().map(|p| up(*p)).collect::<Vec<_>>();
                (b.floats(&turn(&x.pos), vertex, true), b.floats(&turn(&x.nor), vertex, false))
            };
            // glTF counts v from the top
            let uv = b.floats(&x.uv.iter().map(|t| [t[0], 1.0 - t[1]]).collect::<Vec<_>>(), vertex, false);
            let idx = if x.pos.len() < 65536 {
                let view = b.view(x.idx.iter().flat_map(|i| (*i as u16).to_le_bytes()), Some(34963), None);
                b.accessor(view, 5123, x.idx.len(), "SCALAR", json!({}))
            } else {
                let view = b.view(x.idx.iter().flat_map(|i| i.to_le_bytes()), Some(34963), None);
                b.accessor(view, 5125, x.idx.len(), "SCALAR", json!({}))
            };
            json!({"attributes": {"POSITION": pos, "NORMAL": nor, "TEXCOORD_0": uv}, "indices": idx, "material": used.iter().position(|u| *u == x.mat)})
        }).collect();
        meshes.push(json!({"name": n.name, "primitives": prims}));
        let mut body = json!({"name": format!("{} mesh", n.name), "mesh": i});
        if o.small { body["translation"] = json!(mid); body["scale"] = json!([half, half, half]); }
        nodes.push(body);
    }
    // each moving node carries its mesh and its children
    let mut roots = Vec::new();
    for (i, n) in m.nodes.iter().enumerate() {
        if n.parent.is_none() { roots.push(i * 2); }
        let mut c = vec![i * 2 + 1];
        c.extend(m.nodes.iter().enumerate().filter(|(_, k)| k.parent == Some(i)).map(|(k, _)| k * 2));
        nodes[i * 2]["children"] = json!(c);
    }
    // clockwork
    let keys = 48;
    let times: Vec<[f32; 1]> = (0..=keys).map(|k| [(f64::from(k) / f64::from(keys) * LOOP) as f32]).collect();
    let input = b.floats(&times, None, true);
    let (mut samplers, mut channels) = (Vec::new(), Vec::new());
    for (i, n) in m.nodes.iter().enumerate() {
        if motion(n.name, 0.0).is_none() { continue; }
        let turns: Vec<[f32; 4]> = (0..=keys).map(|k| {
            let (axis, a) = motion(n.name, f64::from(k) / f64::from(keys)).unwrap_or((0, 0.0));
            let (s, c) = (a / 2.0).sin_cos();
            let mut v = [0f32; 3];
            v[axis] = s as f32;
            let v = up(v);
            [v[0], v[1], v[2], c as f32]
        }).collect();
        channels.push(json!({"sampler": samplers.len(), "target": {"node": i * 2, "path": "rotation"}}));
        samplers.push(json!({"input": input, "output": b.floats(&turns, None, false), "interpolation": "LINEAR"}));
    }
    // cameras and the lamp
    let mut cameras = Vec::new();
    for c in &CAMERAS {
        let (w, h) = if c.tall { (1920.0, 2400.0) } else { (2400.0, 1500.0) };
        let long = 18.0 / c.lens;
        let half = if w > h { long * h / w } else { long };
        let z = unit(sub(c.at, c.to));
        let x = unit(cross([0.0, 0.0, 1.0], z));
        let col = [x, cross(z, x), z].map(place);
        roots.push(nodes.len());
        let mut mat: Vec<f32> = col.iter().flat_map(|c| [c[0], c[1], c[2], 0.0]).collect();
        mat.extend(place(c.at).into_iter().chain([1.0]));
        nodes.push(json!({"name": format!("camera {}", c.name), "camera": cameras.len(), "matrix": mat}));
        cameras.push(json!({"name": c.name, "type": "perspective", "perspective": {"yfov": 2.0 * half.atan(), "aspectRatio": w / h, "znear": 0.05, "zfar": 200.0}}));
    }
    roots.push(nodes.len());
    nodes.push(json!({"name": "Lantern", "translation": place(m.light), "extensions": {"KHR_lights_punctual": {"light": 0}}}));
    while !b.data.len().is_multiple_of(4) { b.data.push(0); }
    let mut ext = vec!["KHR_materials_clearcoat", "KHR_materials_emissive_strength", "KHR_materials_transmission", "KHR_lights_punctual"];
    if o.small { ext.push("KHR_mesh_quantization"); }
    let mut doc = json!({
        "asset": {"version": "2.0", "generator": concat!("lantern-snail ", env!("CARGO_PKG_VERSION")), "copyright": "GUOCHENN — The Lantern Snail, CC BY 4.0"},
        "extensionsUsed": ext, "scene": 0, "scenes": [{"name": "The Lantern Snail", "nodes": roots}],
        "nodes": nodes, "meshes": meshes, "materials": materials, "images": images, "samplers": [{"magFilter": 9729, "minFilter": 9987}],
        "textures": (0..images.len()).map(|i| json!({"sampler": 0, "source": i})).collect::<Vec<_>>(),
        "cameras": cameras, "animations": [{"name": "Clockwork", "samplers": samplers, "channels": channels}],
        "extensions": {"KHR_lights_punctual": {"lights": [{"name": "Lantern", "type": "point", "color": [1.0, 0.66, 0.30], "intensity": 60.0}]}},
        "accessors": b.accessors, "bufferViews": b.views, "buffers": [{"byteLength": b.data.len()}],
    });
    if o.small { doc["extensionsRequired"] = json!(["KHR_mesh_quantization"]); }
    let mut text = doc.to_string().into_bytes();
    while !text.len().is_multiple_of(4) { text.push(b' '); }
    let mut out = Vec::with_capacity(28 + text.len() + b.data.len());
    for v in [0x4654_6C67, 2, (28 + text.len() + b.data.len()) as u32, text.len() as u32, 0x4E4F_534A] { out.extend(u32::to_le_bytes(v)); }
    out.extend(text);
    for v in [b.data.len() as u32, 0x004E_4942] { out.extend(u32::to_le_bytes(v)); }
    out.extend(b.data);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_whole_piece() {
        let m = Model::build(0.4, true);
        assert!(m.parts > 9000 && m.nodes.len() == 13);
        for x in &m.meshes {
            assert!(x.pos.len() == x.nor.len() && x.pos.len() == x.uv.len() && x.idx.iter().all(|i| (*i as usize) < x.pos.len()));
            assert!(x.nor.iter().all(|n| (n.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-3));
            assert!(x.pos.iter().flatten().all(|v| v.is_finite()));
        }
        // the clockwork comes back to where it started, and nothing moves its own pivot
        let (a, b, c) = (m.pose(0.0), m.pose(1.0), m.pose(0.37));
        for (i, n) in m.nodes.iter().enumerate() {
            for k in 0..3 { for j in 0..4 { assert!((a[i].0[k][j] - b[i].0[k][j]).abs() < 1e-9, "{}", n.name); } }
            if n.name != "EyeL" && n.name != "EyeR" { assert!(norm(sub(c[i].origin(), n.pivot)) < 1e-9); }
        }
    }
    #[test]
    fn shading_is_smooth_only_where_it_should_be() {
        let mut g = Geo::new(1.0);
        g.ball("gold", 1.0, 24, I);
        g.cube("gold", 1.0, 1.0, 1.0, I);
        let ball = soften(&g.parts[0]);
        assert!(ball.pos.iter().zip(&ball.nor).all(|(p, n)| p.iter().zip(n).map(|(a, b)| a * b).sum::<f32>() > 0.99));
        let cube = soften(&g.parts[2]);
        assert!(cube.nor.iter().all(|n| n.iter().filter(|v| v.abs() > 0.999).count() == 1 || n.iter().filter(|v| v.abs() > 0.3).count() >= 2));
    }
}
