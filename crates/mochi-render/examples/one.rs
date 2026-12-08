//! Render the default character large: `cargo run -p mochi-render --example one -- out.png [expr]`
use mochi_anim::AnimController;
use mochi_character::presets::default_character;
use mochi_render::{Renderer, View};
fn main() {
    let out = std::env::args().nth(1).unwrap_or("one.png".into());
    let def = default_character();
    let mut c = AnimController::new(1);
    let mut f = c.update(0.0);
    for _ in 0..30 { f = c.update(1.0 / 60.0); }
    let (w, h) = (900u32, 990u32);
    let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
    Renderer::new().render(&mut pm, &def.appearance, &f, View { scale: h as f32 / 150.0, origin: [w as f32 / 2.0, h as f32 * 0.93] });
    pm.save_png(out).unwrap();
}
