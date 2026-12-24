//! The piece in a window: the picture clears up as soon as you stop moving.
use crate::{Args, Done, save};
use minifb::{Key, MouseButton, MouseMode, ScaleMode, Window, WindowOptions};
use snail::{math::*, mesh::{CAMERAS, Model}, paint::{self, GLAZES}, trace::{Film, Scene, View}};
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::{Mutex, MutexGuard, atomic::{AtomicBool, Ordering::Relaxed}}, time::{Duration, Instant}};

const KEYS: &str = "1-8 机位 camera | 拖动 drag | 滚轮 zoom | 空格 space 机芯 clockwork | G 釉色 glaze | M 月亮 moon | F 保存 save";

/// Turns the camera about what it looks at.
fn orbit(v: &mut View, dx: f64, dy: f64) {
    let d = sub(v.at, v.to);
    let r = norm(d);
    let (a, e) = (d[1].atan2(d[0]) - dx, (d[2] / r).asin() + dy);
    let e = e.clamp(-0.1, 1.5);
    v.at = add(v.to, [r * e.cos() * a.cos(), r * e.cos() * a.sin(), r * e.sin()]);
    v.at[2] = v.at[2].max(-0.3);
    v.f = 0.0;
}
fn slide(v: &mut View, dx: f64, dy: f64) {
    let z = unit(sub(v.to, v.at));
    let x = unit(cross(z, [0.0, 0.0, 1.0]));
    let move_by = mul(add(mul(x, -dx), mul(cross(x, z), dy)), norm(sub(v.to, v.at)));
    (v.at, v.to, v.f) = (add(v.at, move_by), add(v.to, move_by), 0.0);
}
/// What the painter should be looking at; `turn` counts the changes.
#[derive(Clone)]
struct Wish { view: View, time: f64, moon: bool, glaze: usize, w: usize, h: usize, rough: bool, turn: u64 }
struct Seen { px: Vec<u8>, w: usize, h: usize, samples: u32, turn: u64, glaze: usize }
struct Desk { wish: Mutex<Wish>, seen: Mutex<Option<Seen>>, stop: AtomicBool, over: AtomicBool }

/// Paints on its own thread, so the window always answers.
fn painter(d: &Desk, m: &Model) {
    // half-size paintings are plenty for a window
    let load = |i: usize| Scene::new(m, &paint::paint(&GLAZES[i]).iter().map(|t| if t.w > 1024 { t.fit(t.w / 2) } else { t.fit(t.w) }).collect::<Vec<_>>());
    let mut now = lock(&d.wish).clone();
    let mut glaze = now.glaze;
    let mut s = load(glaze);
    let mut film = Film::new(8, 8, 1);
    let mut fresh = true;
    while !d.over.load(Relaxed) {
        {
            let w = lock(&d.wish);
            d.stop.store(false, Relaxed);
            if w.turn != now.turn { now = w.clone(); fresh = true; }
        }
        if fresh {
            if glaze != now.glaze { glaze = now.glaze; s = load(glaze); }
            let k = if now.rough { 2 } else { 1 };
            film = Film::new((now.w / k).max(8), (now.h / k).max(8), 1);
            fresh = false;
        }
        if film.samples >= 1024 { std::thread::sleep(Duration::from_millis(20)); continue; }
        // a rough picture is always finished; a fine one gives way to the next wish
        let whole = film.expose_until(&s.shot(&m.pose(now.time), 0.0, now.moon), &now.view, 1, |_| !now.rough && d.stop.load(Relaxed));
        if !whole { continue; }
        let n = film.samples;
        if n < 8 || n.is_multiple_of(4) { *lock(&d.seen) = Some(Seen { px: film.develop(true, true), w: film.w, h: film.h, samples: n, turn: now.turn, glaze }); }
    }
}
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(std::sync::PoisonError::into_inner) }

/// Keeps every key that goes down, however short.
struct Keys(Rc<RefCell<Vec<Key>>>);
impl minifb::InputCallback for Keys {
    fn add_char(&mut self, _: u32) {}
    fn set_key_state(&mut self, k: Key, down: bool) { if down { self.0.borrow_mut().push(k); } }
}
/// A window taller than the screen would be squashed by the system.
#[cfg(windows)]
fn screen_height() -> usize {
    #[link(name = "user32")]
    unsafe extern "system" { fn GetSystemMetrics(what: i32) -> i32; }
    // SAFETY: asks for a number, touches no memory; 1 is the height of the main screen
    (unsafe { GetSystemMetrics(1) }).max(400) as usize
}
#[cfg(not(windows))]
fn screen_height() -> usize { 1000 }

pub fn open(a: &Args) -> Done {
    let h = (screen_height() * 3 / 4).clamp(400, 1000);
    let w = h * 4 / 5;
    let mut win = Window::new("负灯者 · The Lantern Snail …", w, h, WindowOptions { resize: true, scale_mode: ScaleMode::Stretch, ..WindowOptions::default() })?;
    win.set_target_fps(60);
    let keys = Rc::new(RefCell::new(Vec::new()));
    win.set_input_callback(Box::new(Keys(keys.clone())));
    let glaze = GLAZES.iter().position(|g| g.name == a.glaze().map_or("cobalt", |g| g.name)).unwrap_or(0);
    let m = a.model(1.0)?;
    let mut wish = Wish { view: View::of(&CAMERAS[0]), time: a.number("time", 0.0, 0.0, 1.0)?, moon: !a.has("no-moon"), glaze, w, h, rough: true, turn: 0 };
    let desk = Desk { wish: Mutex::new(wish.clone()), seen: Mutex::new(None), stop: AtomicBool::new(false), over: AtomicBool::new(false) };
    std::thread::scope(|t| {
        t.spawn(|| painter(&desk, &m));
        let ran = look(&mut win, &keys, &desk, &mut wish);
        desk.stop.store(true, Relaxed);
        desk.over.store(true, Relaxed);
        ran
    })
}
fn look(win: &mut Window, keys: &RefCell<Vec<Key>>, desk: &Desk, wish: &mut Wish) -> Done {
    let (mut last, mut touched, mut runs, mut clock) = (None::<(f32, f32)>, Instant::now(), false, Instant::now());
    let (mut screen, mut shown, mut note) = (vec![0u32; wish.w * wish.h], (wish.w, wish.h), None::<Instant>);
    while win.is_open() {
        let mut moved = false;
        for k in keys.take() {
            match k {
                Key::Escape => return Ok(()),
                Key::Space => runs = !runs,
                Key::M => { wish.moon = !wish.moon; moved = true; }
                Key::G => { wish.glaze = (wish.glaze + 1) % GLAZES.len(); win.set_title(&format!("负灯者 · {} …", GLAZES[wish.glaze].name)); moved = true; }
                Key::F => {
                    let seen = lock(&desk.seen);
                    if let Some(p) = &*seen {
                        let file = (1..).map(|i| PathBuf::from(format!("lantern-snail-{i}.png"))).find(|p| !p.exists()).unwrap_or_default();
                        save(&file, &p.px, p.w, p.h)?;
                        win.set_title(&format!("✓ {}", std::path::absolute(&file)?.display()));
                        note = Some(Instant::now());
                    }
                }
                _ => {
                    let all = [Key::Key1, Key::Key2, Key::Key3, Key::Key4, Key::Key5, Key::Key6, Key::Key7, Key::Key8];
                    if let Some(i) = all.iter().position(|x| *x == k) { wish.view = View::of(&CAMERAS[i]); wish.moon = i == 0; moved = true; }
                }
            }
        }
        let mouse = win.get_mouse_pos(MouseMode::Pass);
        let (left, right) = (win.get_mouse_down(MouseButton::Left), win.get_mouse_down(MouseButton::Right) || win.get_mouse_down(MouseButton::Middle));
        if let (Some(p), Some(q)) = (mouse, last) {
            let d = [f64::from(p.0 - q.0) / wish.h as f64, f64::from(p.1 - q.1) / wish.h as f64];
            if d != [0.0, 0.0] { if right { slide(&mut wish.view, d[0], d[1]) } else { orbit(&mut wish.view, d[0] * 4.0, d[1] * 3.0) } moved = true; }
        }
        last = mouse.filter(|_| left || right);
        if let Some((_, y)) = win.get_scroll_wheel() && y != 0.0 { zoom(&mut wish.view, f64::from(y)); moved = true; }
        if runs { wish.time = (wish.time + clock.elapsed().as_secs_f64() / snail::mesh::LOOP).fract(); moved = true; }
        clock = Instant::now();
        let size = win.get_size();
        if size != (wish.w, wish.h) && size.0 > 15 && size.1 > 15 { (wish.w, wish.h) = size; moved = true; }
        if moved { touched = Instant::now(); }
        let rough = touched.elapsed() < Duration::from_millis(250);
        if moved || rough != wish.rough {
            wish.rough = rough;
            wish.turn += 1;
            let mut w = lock(&desk.wish);
            *w = wish.clone();
            desk.stop.store(true, Relaxed);
        }
        let seen = lock(&desk.seen);
        if let Some(p) = seen.as_ref() {
            let (w, h) = (wish.w, wish.h);
            screen = stretch(p, w, h);
            shown = (w, h);
            if p.turn == wish.turn && note.is_none_or(|n| n.elapsed().as_secs() > 4) { win.set_title(&format!("负灯者 · {} · {}   {KEYS}", GLAZES[p.glaze].name, p.samples)); }
        }
        drop(seen);
        win.update_with_buffer(&screen, shown.0, shown.1)?;
    }
    Ok(())
}
/// The picture at the size of the window, blended when it is smaller.
fn stretch(p: &Seen, w: usize, h: usize) -> Vec<u32> {
    use rayon::prelude::*;
    let place = |i: usize, n: usize, m: usize| { let x = ((i as f32 + 0.5) * m as f32 / n as f32 - 0.5).clamp(0.0, (m - 1) as f32); (x as usize, (x as usize + 1).min(m - 1), ((x - x.floor()) * 256.0) as u32) };
    (0..h).into_par_iter().flat_map_iter(|y| {
        let (y0, y1, ty) = place(y, h, p.h);
        (0..w).map(move |x| {
            let (x0, x1, tx) = place(x, w, p.w);
            (0..3).fold(0, |c, k| {
                let at = |x: usize, y: usize| u32::from(p.px[(y * p.w + x) * 3 + k]);
                let (a, b) = (at(x0, y0) * (256 - tx) + at(x1, y0) * tx, at(x0, y1) * (256 - tx) + at(x1, y1) * tx);
                c << 8 | (a * (256 - ty) + b * ty) >> 16
            })
        })
    }).collect()
}
fn zoom(v: &mut View, y: f64) {
    let d = sub(v.at, v.to);
    v.at = add(v.to, mul(d, 0.9f64.powf(y.clamp(-3.0, 3.0)).max(0.6 / norm(d))));
    v.f = 0.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stretching() {
        let p = Seen { px: vec![0, 0, 0, 200, 100, 50, 0, 0, 0, 200, 100, 50], w: 2, h: 2, samples: 1, turn: 0, glaze: 0 };
        assert_eq!(stretch(&p, 2, 2), [0, 0xC86432, 0, 0xC86432]);
        let big = stretch(&p, 8, 6);
        assert_eq!((big[0], big[7], big[3] >> 16), (0, 0xC86432, 75));
    }
    #[test]
    fn moving_the_camera() {
        let mut v = View::of(&CAMERAS[0]);
        let far = norm(sub(v.at, v.to));
        orbit(&mut v, 0.7, 0.2);
        assert!((norm(sub(v.at, v.to)) - far).abs() < 1e-9);
        for _ in 0..200 { zoom(&mut v, 3.0); }
        assert!((norm(sub(v.at, v.to)) - 0.6).abs() < 1e-9);
        let d = sub(v.at, v.to);
        slide(&mut v, 0.3, -0.2);
        assert!(norm(sub(sub(v.at, v.to), d)) < 1e-9);
        // never below the floor, never over the top
        for _ in 0..50 { orbit(&mut v, 0.0, -1.0); }
        assert!(v.at[2] >= -0.3);
        for _ in 0..50 { orbit(&mut v, 0.0, 1.0); }
        assert!(v.at[2].is_finite() && v.at[2] > v.to[2]);
    }
}
