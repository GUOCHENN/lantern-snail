use snail::{math, mesh::{self, CAMERAS, Model}, paint::{self, GLAZES, Glaze}, trace::{Film, Scene, View}};
use std::{collections::HashMap, io::Write, path::{Path, PathBuf}, process::{Command, ExitCode, Stdio}, time::Instant};

mod window;

type Fail = Box<dyn std::error::Error>;
type Done = Result<(), Fail>;

const HELP: &str = "\
负灯者 · The Lantern Snail

  lantern-snail                        打开窗口，拖动查看 · look at it in a window
  lantern-snail render hero face …     渲染图片 · pictures: hero face town rose lamp side back front, or all
  lantern-snail turntable out.mp4      转台视频，也可输出 .gif 或文件夹 · turntable, also .gif or a folder of pictures
  lantern-snail glb out.glb            导出模型，含动画、相机和贴图 · the model with its clockwork, cameras and textures
  lantern-snail textures folder        画出 14 套贴图 · paint the 14 texture sets
  lantern-snail info                   统计 · numbers

  --glaze cobalt|celadon|oxblood|ink   釉色 · colour of the glaze
  --quality 1.0                        网格精细度，0.5 为草稿 · mesh detail, 0.5 = draft
  --no-base                            不要海面底座 · without the sea
  --samples N   --size N               每像素采样数，长边像素 · samples per pixel, long side in pixels
  --time 0..1                          机芯转到哪里 · moment of the clockwork
  --no-moon  --no-bloom  --no-denoise  --png
  --frames 240  --fps 30               (turntable)
  --small                              适合网页的小文件 · smaller file for the web (glb)
  --max-texture 4096                   (glb)
  -o folder    --force                 输出位置，允许覆盖 · where to, allow overwriting";

const FLAGS: [&str; 7] = ["no-base", "no-moon", "no-bloom", "no-denoise", "png", "small", "force"];
const VALUES: [&str; 9] = ["glaze", "quality", "samples", "size", "time", "frames", "fps", "max-texture", "o"];
struct Args { words: Vec<String>, set: HashMap<String, String> }
impl Args {
    fn read(all: impl Iterator<Item = String>) -> Result<Args, Fail> {
        let (mut words, mut set, mut all) = (Vec::new(), HashMap::new(), all);
        while let Some(a) = all.next() {
            let Some(name) = a.strip_prefix("--").or(a.strip_prefix('-').filter(|n| *n == "o")) else { words.push(a); continue };
            if FLAGS.contains(&name) { set.insert(name.into(), String::new()); }
            else if VALUES.contains(&name) { set.insert(name.into(), all.next().ok_or(format!("{a}: 缺少数值 · needs a value"))?); }
            else { return Err(format!("{a}: 没有这个选项 · unknown option. lantern-snail help").into()); }
        }
        Ok(Args { words, set })
    }
    fn has(&self, k: &str) -> bool { self.set.contains_key(k) }
    fn number(&self, k: &str, normal: f64, from: f64, to: f64) -> Result<f64, Fail> {
        let Some(v) = self.set.get(k) else { return Ok(normal) };
        v.parse().ok().filter(|n| (from..=to).contains(n)).ok_or_else(|| format!("--{k} {v}: {from} … {to}").into())
    }
    fn whole(&self, k: &str, normal: usize, from: usize, to: usize) -> Result<usize, Fail> { Ok(self.number(k, normal as f64, from as f64, to as f64)? as usize) }
    fn glaze(&self) -> Result<&'static Glaze, Fail> {
        let name = self.set.get("glaze").map_or("cobalt", String::as_str);
        GLAZES.iter().find(|g| g.name == name).ok_or_else(|| format!("--glaze {name}: {}", GLAZES.each_ref().map(|g| g.name).join(", ")).into())
    }
    fn model(&self, quality: f64) -> Result<Model, Fail> { Ok(Model::build(self.number("quality", quality, 0.2, 2.0)?, !self.has("no-base"))) }
    /// A file that may be written: never over an old one unless asked.
    fn free(&self, p: &Path) -> Done {
        if p.exists() && !self.has("force") { return Err(format!("{}: 已存在，用 --force 覆盖 · already there, --force to replace", p.display()).into()); }
        if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
        Ok(())
    }
}
fn save(p: &Path, rgb: &[u8], w: usize, h: usize) -> Done {
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(p)?), w as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header()?.write_image_data(rgb)?;
    } else { std::fs::write(p, paint::jpeg(rgb, w, h, 94))?; }
    Ok(())
}
fn render(a: &Args) -> Done {
    let names: Vec<&str> = a.words[1..].iter().map(String::as_str).collect();
    let cams: Vec<_> = match names[..] {
        [] => vec![&CAMERAS[0]],
        ["all"] => CAMERAS.iter().collect(),
        _ => names.iter().map(|n| CAMERAS.iter().find(|c| c.name == *n).ok_or_else(|| format!("{n}: {}", CAMERAS.each_ref().map(|c| c.name).join(", ")))).collect::<Result<_, _>>()?,
    };
    let (samples, size, time) = (a.whole("samples", 96, 1, 65536)?, a.whole("size", 1600, 64, 8192)?, a.number("time", 0.0, 0.0, 1.0)?);
    let dir = PathBuf::from(a.set.get("o").map_or("renders", String::as_str));
    let files: Vec<PathBuf> = cams.iter().map(|c| dir.join(format!("{}.{}", c.name, if a.has("png") { "png" } else { "jpg" }))).collect();
    for f in &files { a.free(f)?; }
    let (z, m) = (a.glaze()?, a.model(1.0)?);
    let s = Scene::new(&m, &paint::paint(z));
    for (c, file) in cams.iter().zip(files) {
        let start = Instant::now();
        let (w, h) = if c.tall { (size * 4 / 5, size) } else { (size, size * 5 / 8) };
        let mut film = Film::new(w, h, 1);
        let shot = s.shot(&m.pose(time), 0.0, c.name == "hero" && !a.has("no-moon"));
        while (film.samples as usize) < samples {
            film.expose(&shot, &View::of(c), (samples - film.samples as usize).min(8) as u32);
            print!("\r{}  {} %  ", c.name, film.samples as usize * 100 / samples);
            std::io::stdout().flush()?;
        }
        save(&file, &film.develop(!a.has("no-denoise"), !a.has("no-bloom")), w, h)?;
        println!("\r{}  {w}×{h}  {:.1} s", file.display(), start.elapsed().as_secs_f32());
    }
    Ok(())
}
/// Looks through PATH by hand: one stray quotation mark in it would hide every later folder.
fn ffmpeg() -> Result<PathBuf, Fail> {
    let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    std::env::var("PATH").unwrap_or_default().split(if cfg!(windows) { ';' } else { ':' }).map(|d| Path::new(d.trim_matches('"')).join(name)).find(|p| p.is_file())
        .ok_or_else(|| "需要 FFmpeg · needs FFmpeg: winget install Gyan.FFmpeg".into())
}
fn turntable(a: &Args) -> Done {
    let out = PathBuf::from(a.words.get(1).map_or("turntable.mp4", String::as_str));
    let (frames, fps) = (a.whole("frames", 240, 2, 7200)?, a.whole("fps", 30, 1, 120)?);
    let (samples, size) = (a.whole("samples", 12, 1, 4096)? as u32, a.whole("size", 1200, 64, 4096)?);
    let (w, h) = (size * 4 / 5 / 2 * 2, size / 2 * 2);
    let kind = out.extension().map(|e| e.to_string_lossy().to_lowercase());
    let film = match kind.as_deref() { Some("mp4" | "gif") => { a.free(&out)?; true } None => { a.free(&out.join("0001.jpg"))?; false } Some(k) => return Err(format!(".{k}: .mp4, .gif").into()) };
    let part = out.with_extension(format!("part.{}", kind.as_deref().unwrap_or("")));
    let mut child = if film {
        let mut c = Command::new(ffmpeg()?);
        c.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "-"]);
        if kind.as_deref() == Some("gif") { c.args(["-vf", "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4"]); }
        else { c.args(["-vf", "scale=out_color_matrix=bt709:out_range=tv", "-c:v", "libx264", "-crf", "17", "-preset", "slow", "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-movflags", "+faststart"]); }
        Some(c.arg(&part).stdin(Stdio::piped()).spawn()?)
    } else { None };
    let (z, m) = (a.glaze()?, a.model(1.0)?);
    let s = Scene::new(&m, &paint::paint(z));
    let mut view = View::of(&CAMERAS[0]);
    view.f = 0.0;
    let start = Instant::now();
    let mut run = || -> Done {
        for i in 0..frames {
            let t = i as f64 / frames as f64;
            let mut f = Film::new(w, h, i as u32 + 1);
            f.expose(&s.shot(&m.pose(t), t * 2.0 * math::PI, !a.has("no-moon")), &view, samples);
            let p = f.develop(!a.has("no-denoise"), !a.has("no-bloom"));
            match child.as_mut().and_then(|c| c.stdin.as_mut()) { Some(pipe) => pipe.write_all(&p)?, None => save(&out.join(format!("{:04}.jpg", i + 1)), &p, w, h)? }
            let left = start.elapsed().as_secs_f64() / (i + 1) as f64 * (frames - i - 1) as f64;
            print!("\r{}/{frames}  {}:{:02}   ", i + 1, left as u64 / 60, left as u64 % 60);
            std::io::stdout().flush()?;
        }
        Ok(())
    };
    let ran = run();
    if let Some(mut c) = child {
        drop(c.stdin.take());
        let ok = c.wait()?.success();
        if ran.is_err() || !ok { let _ = std::fs::remove_file(&part); ran?; return Err("ffmpeg".into()); }
        std::fs::rename(&part, &out)?;
    } else { ran?; }
    println!("\r{}  {w}×{h}  {frames} × 1/{fps} s", out.display());
    Ok(())
}
fn glb(a: &Args) -> Done {
    let out = PathBuf::from(a.words.get(1).map_or("LanternSnail.glb", String::as_str));
    a.free(&out)?;
    let small = a.has("small");
    let o = mesh::Export { max_texture: a.whole("max-texture", if small { 2048 } else { 4096 }, 64, 8192)?, quality: if small { 78 } else { 88 }, small };
    let (z, m) = (a.glaze()?, a.model(if small { 0.5 } else { 1.0 })?);
    let b = mesh::glb(&m, &paint::paint(z), &o);
    std::fs::write(&out, &b)?;
    println!("{}  {:.1} MB  {} triangles", out.display(), b.len() as f64 / 1e6, m.triangles());
    Ok(())
}
fn textures(a: &Args) -> Done {
    use rayon::prelude::*;
    let dir = PathBuf::from(a.words.get(1).map_or("textures", String::as_str));
    a.free(&dir.join("shell_albedo.jpg"))?;
    let all = paint::paint(a.glaze()?);
    all.par_iter().try_for_each(|t| t.maps().into_iter().try_for_each(|(n, p)| std::fs::write(dir.join(format!("{}_{n}.jpg", t.name)), paint::jpeg(p, t.w, t.h, if t.w > 1024 { 92 } else { 94 }))))?;
    println!("{}  {} × 3", dir.display(), all.len());
    Ok(())
}
fn info(a: &Args) -> Done {
    let start = Instant::now();
    let m = a.model(1.0)?;
    println!("{} triangles\n{} parts\n{} materials\n{} moving nodes\n{:.0} ms", m.triangles(), m.parts, m.meshes.iter().map(|x| x.mat).collect::<std::collections::HashSet<_>>().len(), m.nodes.iter().filter(|n| mesh::motion(n.name, 0.0).is_some()).count(), start.elapsed().as_secs_f64() * 1e3);
    Ok(())
}
fn main() -> ExitCode {
    let run = || -> Done {
        let a = Args::read(std::env::args().skip(1))?;
        match a.words.first().map(String::as_str) {
            None | Some("view") => { a.glaze()?; window::open(&a) }
            Some("render") => render(&a), Some("turntable") => turntable(&a), Some("glb") => glb(&a), Some("textures") => textures(&a), Some("info") => info(&a),
            Some("help") => { println!("{HELP}"); Ok(()) }
            Some(x) => Err(format!("{x}: 没有这个命令 · unknown command. lantern-snail help").into()),
        }
    };
    match run() { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("{e}"); ExitCode::from(2) } }
}
