//! Per-part render cost: `cargo run --release -p mochi-render --example bench`.
use mochi_anim::AnimController;
use mochi_character::{presets::default_character, PartId};
use mochi_render::{Renderer, View};
use std::time::Instant;
use tiny_skia::Pixmap;

fn time(a: &mochi_character::Appearance, f: &mochi_anim::Frame, w: u32, h: u32) -> f64 {
    let mut r = Renderer::new();
    let mut pm = Pixmap::new(w, h).unwrap();
    let view = View { scale: 1.5, origin: [w as f32 / 2.0, h as f32 - 9.0] };
    r.render(&mut pm, a, f, view);
    let n = 300;
    let t = Instant::now();
    for _ in 0..n {
        r.render(&mut pm, a, f, view);
    }
    t.elapsed().as_secs_f64() * 1000.0 / n as f64
}

fn main() {
    let def = default_character();
    let mut c = AnimController::new(1);
    let mut f = c.update(0.0);
    for _ in 0..30 {
        f = c.update(1.0 / 60.0);
    }
    let (w, h) = (285, 307);
    let full = time(&def.appearance, &f, w, h);
    println!("all parts: {full:.3} ms/frame at {w}x{h}");
    for p in PartId::ALL {
        let mut a = def.appearance.clone();
        a.layer_order.retain(|x| *x != p);
        println!("  without {p:?}: saves {:.3} ms", full - time(&a, &f, w, h));
    }
    let mut a = def.appearance.clone();
    a.layer_order.clear();
    println!("  clear only: {:.3} ms", time(&a, &f, w, h));
}
