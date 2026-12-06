//! Text, speech bubbles and the context menu, drawn with fontdue + tiny-skia.
//! The font (DejaVu Sans, free licence, see assets/fonts/LICENSE-DejaVu.txt) is
//! embedded so rendering never depends on system fonts.

use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use tiny_skia::*;

static FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans.ttf");

pub struct TextRenderer {
    font: Font,
    cache: HashMap<(char, u32), (fontdue::Metrics, Vec<u8>)>,
}

impl TextRenderer {
    pub fn new() -> Self {
        let font = Font::from_bytes(FONT_BYTES, FontSettings::default()).expect("embedded font is valid");
        Self { font, cache: HashMap::new() }
    }

    fn glyph(&mut self, c: char, px: f32) -> &(fontdue::Metrics, Vec<u8>) {
        let key = (c, px.round() as u32);
        let font = &self.font;
        self.cache.entry(key).or_insert_with(|| font.rasterize(c, px))
    }

    pub fn width(&mut self, s: &str, px: f32) -> f32 {
        s.chars().map(|c| self.glyph(c, px).0.advance_width).sum()
    }

    /// Greedy word wrap; very long words are split by character.
    pub fn wrap(&mut self, text: &str, px: f32, max_w: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut cur = String::new();
        for word in text.split_whitespace() {
            let candidate = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if self.width(&candidate, px) <= max_w {
                cur = candidate;
                continue;
            }
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            let mut piece = String::new();
            for ch in word.chars() {
                piece.push(ch);
                if self.width(&piece, px) > max_w && piece.chars().count() > 1 {
                    let last = piece.pop().expect("non-empty");
                    lines.push(std::mem::take(&mut piece));
                    piece.push(last);
                }
            }
            cur = piece;
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }

    /// Draw one line with its baseline at `y`.
    pub fn draw(&mut self, pm: &mut Pixmap, s: &str, x: f32, y: f32, px: f32, rgb: [u8; 3]) {
        let (pw, ph) = (pm.width() as i32, pm.height() as i32);
        let mut pen = x;
        for c in s.chars() {
            let (m, bitmap) = {
                let g = self.glyph(c, px);
                (g.0, g.1.clone())
            };
            let gx = (pen + m.xmin as f32).round() as i32;
            let gy = (y - m.height as f32 - m.ymin as f32).round() as i32;
            let data = pm.data_mut();
            for row in 0..m.height as i32 {
                for col in 0..m.width as i32 {
                    let (dx, dy) = (gx + col, gy + row);
                    if dx < 0 || dy < 0 || dx >= pw || dy >= ph {
                        continue;
                    }
                    let cov = bitmap[(row * m.width as i32 + col) as usize] as u32;
                    if cov == 0 {
                        continue;
                    }
                    let i = ((dy * pw + dx) * 4) as usize;
                    // Source-over with premultiplied destination.
                    let inv = 255 - cov;
                    for k in 0..3 {
                        data[i + k] = ((rgb[k] as u32 * cov + data[i + k] as u32 * inv) / 255) as u8;
                    }
                    data[i + 3] = (cov + data[i + 3] as u32 * inv / 255).min(255) as u8;
                }
            }
            pen += m.advance_width;
        }
    }
}

impl Default for TextRenderer {
    fn default() -> Self {
        Self::new()
    }
}

fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish().expect("rect path")
}

fn fill_stroke(pm: &mut Pixmap, p: &Path, fill: Color, stroke: Color, w: f32) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(fill);
    pm.fill_path(p, &paint, FillRule::Winding, Transform::identity(), None);
    paint.set_color(stroke);
    pm.stroke_path(p, &paint, &Stroke { width: w, ..Stroke::default() }, Transform::identity(), None);
}

/// Speech bubble centred horizontally on `cx`, with its tail pointing down at `tail_y`.
/// Returns the bubble rectangle (x, y, w, h).
pub fn draw_bubble(tr: &mut TextRenderer, pm: &mut Pixmap, text: &str, cx: f32, tail_y: f32, scale: f32) -> (f32, f32, f32, f32) {
    let px = 13.0 * scale;
    let max_w = (pm.width() as f32 * 0.8).min(220.0 * scale);
    let lines = tr.wrap(text, px, max_w);
    let lines: Vec<String> = lines.into_iter().take(5).collect();
    let tw = lines.iter().map(|l| tr.width(l, px)).fold(0.0, f32::max);
    let pad = 8.0 * scale;
    let lh = px * 1.25;
    let (w, h) = (tw + pad * 2.0, lines.len() as f32 * lh + pad * 2.0);
    let x = (cx - w / 2.0).clamp(2.0, (pm.width() as f32 - w - 2.0).max(2.0));
    let y = (tail_y - 10.0 * scale - h).max(2.0);
    let body = rounded_rect(x, y, w, h, 9.0 * scale);
    let fill = Color::from_rgba8(255, 255, 255, 240);
    let line = Color::from_rgba8(110, 80, 110, 255);
    fill_stroke(pm, &body, fill, line, 1.5);
    let tx = cx.clamp(x + 12.0 * scale, x + w - 12.0 * scale);
    let mut pb = PathBuilder::new();
    pb.move_to(tx - 5.0 * scale, y + h - 0.5);
    pb.line_to(tx, y + h + 8.0 * scale);
    pb.line_to(tx + 5.0 * scale, y + h - 0.5);
    pb.close();
    let tail = pb.finish().expect("tail");
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(fill);
    pm.fill_path(&tail, &paint, FillRule::Winding, Transform::identity(), None);
    let mut edge = PathBuilder::new();
    edge.move_to(tx - 5.0 * scale, y + h);
    edge.line_to(tx, y + h + 8.0 * scale);
    edge.line_to(tx + 5.0 * scale, y + h);
    paint.set_color(line);
    pm.stroke_path(&edge.finish().expect("edge"), &paint, &Stroke { width: 1.5, ..Stroke::default() }, Transform::identity(), None);
    for (i, l) in lines.iter().enumerate() {
        tr.draw(pm, l, x + pad, y + pad + px + i as f32 * lh - 2.0 * scale, px, [70, 45, 70]);
    }
    (x, y, w, h)
}

#[derive(Debug, Clone, PartialEq)]
pub struct MenuItem {
    pub id: &'static str,
    pub label: String,
}

pub struct MenuLayout {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub row_h: f32,
    pub items: usize,
}

impl MenuLayout {
    pub fn new(x: f32, y: f32, scale: f32, items: usize) -> Self {
        Self { x, y, w: 170.0 * scale, row_h: 24.0 * scale, items }
    }
    pub fn height(&self) -> f32 {
        self.row_h * self.items as f32 + 8.0
    }
    /// Which item, if any, lies under the point.
    pub fn hit(&self, px: f32, py: f32) -> Option<usize> {
        if px < self.x || px > self.x + self.w || py < self.y + 4.0 {
            return None;
        }
        let i = ((py - self.y - 4.0) / self.row_h) as usize;
        (i < self.items).then_some(i)
    }
    #[cfg(test)]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.height()
    }
}

pub fn draw_menu(tr: &mut TextRenderer, pm: &mut Pixmap, layout: &MenuLayout, items: &[MenuItem], hover: Option<usize>, scale: f32) {
    let body = rounded_rect(layout.x, layout.y, layout.w, layout.height(), 8.0 * scale);
    fill_stroke(pm, &body, Color::from_rgba8(255, 250, 253, 245), Color::from_rgba8(110, 80, 110, 255), 1.5);
    let px = 12.5 * scale;
    for (i, it) in items.iter().enumerate() {
        let ry = layout.y + 4.0 + i as f32 * layout.row_h;
        if hover == Some(i) {
            let hl = rounded_rect(layout.x + 4.0, ry, layout.w - 8.0, layout.row_h, 5.0 * scale);
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color(Color::from_rgba8(255, 205, 225, 255));
            pm.fill_path(&hl, &paint, FillRule::Winding, Transform::identity(), None);
        }
        tr.draw(pm, &it.label, layout.x + 12.0 * scale, ry + layout.row_h * 0.68, px, [70, 45, 70]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_and_measures_including_vietnamese() {
        let mut tr = TextRenderer::new();
        let lines = tr.wrap("Đã đến giờ nghỉ ngơi rồi, hãy uống một chút nước nhé", 13.0, 120.0);
        assert!(lines.len() >= 2);
        assert!(lines.iter().all(|l| tr.width(l, 13.0) <= 121.0));
        let long = tr.wrap(&"x".repeat(200), 13.0, 100.0);
        assert!(long.len() > 3 && long.iter().all(|l| tr.width(l, 13.0) <= 101.0));
        assert!(tr.wrap("   ", 13.0, 100.0).is_empty());
    }

    #[test]
    fn bubble_stays_inside_canvas_and_draws_pixels() {
        let mut tr = TextRenderer::new();
        let mut pm = Pixmap::new(300, 200).unwrap();
        let (x, y, w, h) = draw_bubble(&mut tr, &mut pm, "Hello there, this is a fairly long reminder text!", 10.0, 120.0, 1.0);
        assert!(x >= 0.0 && y >= 0.0 && x + w <= 300.0 && y + h <= 200.0);
        assert!(pm.pixels().iter().filter(|p| p.alpha() > 0).count() > 2000);
    }

    #[test]
    fn menu_hit_testing() {
        let l = MenuLayout::new(10.0, 10.0, 1.0, 4);
        assert_eq!(l.hit(20.0, 20.0), Some(0));
        assert_eq!(l.hit(20.0, 10.0 + 4.0 + 24.0 * 3.0 + 5.0), Some(3));
        assert_eq!(l.hit(20.0, 10.0 + 4.0 + 24.0 * 4.0 + 5.0), None);
        assert_eq!(l.hit(5.0, 20.0), None);
        assert!(l.contains(20.0, 20.0) && !l.contains(500.0, 20.0));
    }
}
