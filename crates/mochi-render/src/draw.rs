//! Thin helpers over tiny-skia so the part renderers stay readable.

use mochi_character::Rgb;
use tiny_skia::*;

pub fn color(c: Rgb, alpha: f32) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn paint_solid(c: Rgb, alpha: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c, alpha));
    p.anti_alias = true;
    p
}

pub fn fill(pm: &mut Pixmap, path: &Path, ts: Transform, c: Rgb, alpha: f32) {
    pm.fill_path(path, &paint_solid(c, alpha), FillRule::Winding, ts, None);
}

/// Vertical gradient in the path's local coordinates, `y0` (top colour) to `y1`.
pub fn fill_vgrad(pm: &mut Pixmap, path: &Path, ts: Transform, top: Rgb, bottom: Rgb, y0: f32, y1: f32) {
    let shader = LinearGradient::new(
        Point::from_xy(0.0, y0),
        Point::from_xy(0.0, y1),
        vec![GradientStop::new(0.0, color(top, 1.0)), GradientStop::new(1.0, color(bottom, 1.0))],
        SpreadMode::Pad,
        Transform::identity(),
    );
    let mut paint = Paint::default();
    paint.anti_alias = true;
    match shader {
        Some(s) => paint.shader = s,
        None => paint.set_color(color(top, 1.0)),
    }
    pm.fill_path(path, &paint, FillRule::Winding, ts, None);
}

pub fn stroke(pm: &mut Pixmap, path: &Path, ts: Transform, c: Rgb, width: f32, alpha: f32) {
    if width <= 0.0 {
        return;
    }
    let s = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
    pm.stroke_path(path, &paint_solid(c, alpha), &s, ts, None);
}

/// Fill then outline, the standard look for solid parts.
pub fn shape(pm: &mut Pixmap, path: &Path, ts: Transform, fillc: Rgb, outline: Rgb, ow: f32) {
    fill(pm, path, ts, fillc, 1.0);
    stroke(pm, path, ts, outline, ow, 1.0);
}

pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Path {
    let rect = Rect::from_xywh(cx - rx, cy - ry, (rx * 2.0).max(0.01), (ry * 2.0).max(0.01)).expect("finite ellipse");
    PathBuilder::from_oval(rect).expect("valid oval")
}

pub fn line(x0: f32, y0: f32, x1: f32, y1: f32) -> Path {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    pb.finish().expect("line")
}

/// A thick limb as a stroked line with an outline: outline stroke first, fill stroke over it.
pub fn limb(pm: &mut Pixmap, from: (f32, f32), to: (f32, f32), ts: Transform, width: f32, fillc: Rgb, outline: Rgb, ow: f32) {
    let p = line(from.0, from.1, to.0, to.1);
    stroke(pm, &p, ts, outline, width + ow * 2.0, 1.0);
    stroke(pm, &p, ts, fillc, width, 1.0);
}

/// Build a path from a compact list of commands, in local coordinates.
#[derive(Clone, Copy)]
pub enum Seg {
    M(f32, f32),
    L(f32, f32),
    Q(f32, f32, f32, f32),
    C(f32, f32, f32, f32, f32, f32),
    Z,
}

pub fn path(segs: &[Seg]) -> Path {
    let mut pb = PathBuilder::new();
    for s in segs {
        match *s {
            Seg::M(x, y) => pb.move_to(x, y),
            Seg::L(x, y) => pb.line_to(x, y),
            Seg::Q(a, b, x, y) => pb.quad_to(a, b, x, y),
            Seg::C(a, b, c, d, x, y) => pb.cubic_to(a, b, c, d, x, y),
            Seg::Z => pb.close(),
        }
    }
    pb.finish().expect("non-empty path")
}

/// Radial gradient from `inner` at the centre to `outer` at `radius`, in the path's local coordinates.
pub fn fill_rgrad(pm: &mut Pixmap, path: &Path, ts: Transform, centre: (f32, f32), radius: f32, inner: Rgb, outer: Rgb, alpha: f32) {
    let shader = RadialGradient::new(
        Point::from_xy(centre.0, centre.1),
        0.0,
        Point::from_xy(centre.0, centre.1),
        radius.max(0.01),
        vec![GradientStop::new(0.0, color(inner, alpha)), GradientStop::new(1.0, color(outer, alpha))],
        SpreadMode::Pad,
        Transform::identity(),
    );
    let mut paint = Paint::default();
    paint.anti_alias = true;
    match shader {
        Some(sh) => paint.shader = sh,
        None => paint.set_color(color(inner, alpha)),
    }
    pm.fill_path(path, &paint, FillRule::Winding, ts, None);
}

/// Vertical gradient that fades from `c` at alpha `a0` to alpha `a1`.
pub fn fill_vfade(pm: &mut Pixmap, path: &Path, ts: Transform, c: Rgb, a0: f32, a1: f32, y0: f32, y1: f32) {
    let shader = LinearGradient::new(
        Point::from_xy(0.0, y0),
        Point::from_xy(0.0, y1),
        vec![GradientStop::new(0.0, color(c, a0)), GradientStop::new(1.0, color(c, a1))],
        SpreadMode::Pad,
        Transform::identity(),
    );
    let mut paint = Paint::default();
    paint.anti_alias = true;
    if let Some(sh) = shader {
        paint.shader = sh;
        pm.fill_path(path, &paint, FillRule::Winding, ts, None);
    }
}
