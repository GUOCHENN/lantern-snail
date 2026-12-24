//! The program as people use it, on drafts small enough to be quick.
use std::{path::{Path, PathBuf}, process::{Command, Output}};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lantern-snail-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn run(d: &Path, a: &[&str]) -> Output { Command::new(env!("CARGO_BIN_EXE_lantern-snail")).current_dir(d).args(a).output().unwrap() }
fn ok(d: &Path, a: &[&str]) -> String {
    let o = run(d, a);
    assert!(o.status.success(), "{a:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}
#[test]
fn a_model_that_holds_together() {
    let d = dir("glb");
    for (file, extra) in [("a.glb", &["--quality", "0.3", "--max-texture", "128"][..]), ("b/s.glb", &["--small", "--quality", "0.3", "--no-base", "--max-texture", "64", "--glaze", "ink"])] {
        ok(&d, &[&["glb", file][..], extra].concat());
        let b = std::fs::read(d.join(file)).unwrap();
        let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
        assert!(&b[..4] == b"glTF" && u(8) == b.len());
        let j: serde_json::Value = serde_json::from_slice(&b[20..20 + u(12)]).unwrap();
        let bin = 28 + u(12);
        let n = |v: &serde_json::Value| v.as_u64().unwrap() as usize;
        let base = j["nodes"].as_array().unwrap().iter().any(|x| x["name"] == "Base");
        assert_eq!(base, file == "a.glb");
        assert!(j["cameras"].as_array().unwrap().len() == 8 && j["animations"][0]["channels"].as_array().unwrap().len() == 10);
        for p in j["meshes"].as_array().unwrap().iter().flat_map(|m| m["primitives"].as_array().unwrap()) {
            let (pos, idx) = (&j["accessors"][n(&p["attributes"]["POSITION"])], &j["accessors"][n(&p["indices"])]);
            let view = &j["bufferViews"][n(&idx["bufferView"])];
            let at = bin + n(&view["byteOffset"]);
            let wide = n(&idx["componentType"]) == 5125;
            let top = (0..n(&idx["count"])).map(|i| if wide { u(at + i * 4) } else { usize::from(u16::from_le_bytes([b[at + i * 2], b[at + i * 2 + 1]])) }).max().unwrap();
            assert!(top < n(&pos["count"]) && n(&idx["count"]) % 3 == 0);
        }
    }
    assert_eq!(run(&d, &["glb", "a.glb"]).status.code(), Some(2), "never over an old file");
    std::fs::remove_dir_all(d).unwrap();
}
#[test]
fn pictures() {
    let d = dir("render");
    ok(&d, &["render", "hero", "town", "--size", "120", "--samples", "4", "--quality", "0.3", "-o", "out", "--png"]);
    let b = std::fs::read(d.join("out/hero.png")).unwrap();
    let mut r = png::Decoder::new(std::io::Cursor::new(&b)).read_info().unwrap();
    let mut p = vec![0; r.output_buffer_size().unwrap()];
    r.next_frame(&mut p).unwrap();
    let at = |x: usize, y: usize| &p[(y * 96 + x) * 3..][..3];
    // the moon is warm, the sky is blue
    assert!(at(30, 40)[0] > 140 && at(30, 40)[0] > at(30, 40)[2], "{:?}", at(30, 40));
    assert!(at(4, 4)[2] > at(4, 4)[0] + 20, "{:?}", at(4, 4));
    for bad in [&["render", "nose"][..], &["render", "--size", "9"], &["render", "--glaze", "pink"], &["render", "--what"], &["paint"], &["turntable", "x.avi"], &["render", "--samples"]] {
        assert_eq!(run(&d, bad).status.code(), Some(2), "{bad:?}");
    }
    std::fs::remove_dir_all(d).unwrap();
}
#[test]
#[ignore = "needs ffmpeg"]
fn a_turntable() {
    let d = dir("turn");
    let small = ["--size", "80", "--samples", "1", "--quality", "0.3", "--frames", "4"];
    for f in ["t.mp4", "t.gif", "frames"] { ok(&d, &[&["turntable", f][..], &small].concat()); }
    assert!(std::fs::metadata(d.join("t.mp4")).unwrap().len() > 1000 && std::fs::read(d.join("t.gif")).unwrap().starts_with(b"GIF89a") && d.join("frames/0004.jpg").exists());
    assert!(!d.join("t.part.mp4").exists());
    std::fs::remove_dir_all(d).unwrap();
}
