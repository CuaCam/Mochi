//! Render the default character large: `cargo run -p mochi-render --example one -- out.png [open] [mouth] [tilt]`
use mochi_anim::AnimController;
use mochi_character::presets::default_character;
use mochi_render::{Renderer, View};
fn main() {
    let out = std::env::args().nth(1).unwrap_or("one.png".into());
    let def = default_character();
    let mut c = AnimController::new(1);
    let mut f = c.update(0.0);
    for _ in 0..30 {
        f = c.update(1.0 / 60.0);
    }
    if let Some(v) = std::env::args().nth(2).and_then(|s| s.parse().ok()) {
        f.pose.eye_open_l = v;
        f.pose.eye_open_r = v;
    }
    if let Some(v) = std::env::args().nth(3).and_then(|s| s.parse().ok()) {
        f.pose.mouth_open = v;
    }
    if let Some(v) = std::env::args().nth(4).and_then(|s| s.parse().ok()) {
        f.pose.head_tilt = v;
    }
    let z: u32 = std::env::var("Z").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    let (w, h) = (500u32 * z, 560u32 * z);
    let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
    Renderer::new().render(&mut pm, &def.appearance, &f, View { scale: h as f32 / 150.0, origin: [w as f32 / 2.0, h as f32 * 0.93] });
    pm.save_png(out).unwrap();
}
