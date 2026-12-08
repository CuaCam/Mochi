//! Layered illustrated sprites. Layers are decoded once and a half-size pyramid is
//! built so the picture is always drawn at most 2x smaller than the stored level,
//! which keeps it sharp when scaled down to desktop size.

use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

pub struct Layer {
    pub name: &'static str,
    pub pm: Pixmap,
}

pub struct SpriteSet {
    /// `levels[i]` is every layer scaled by `1 / 2^i`.
    levels: Vec<Vec<Layer>>,
    /// Layer origins in full-size sprite pixels (same order as the layers).
    pub origins: Vec<(f32, f32)>,
}

fn half(src: &Pixmap) -> Option<Pixmap> {
    let mut dst = Pixmap::new(src.width().div_ceil(2).max(1), src.height().div_ceil(2).max(1))?;
    let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    dst.draw_pixmap(0, 0, src.as_ref(), &paint, Transform::from_scale(0.5, 0.5), None);
    Some(dst)
}

impl SpriteSet {
    pub fn from_png_layers(layers: &[(&'static str, &[u8], f32, f32)]) -> Option<Self> {
        let mut base = Vec::new();
        let mut origins = Vec::new();
        for (name, bytes, x, y) in layers {
            base.push(Layer { name, pm: Pixmap::decode_png(bytes).ok()? });
            origins.push((*x, *y));
        }
        let mut levels = vec![base];
        for _ in 0..3 {
            let prev = levels.last()?;
            let next = prev.iter().map(|l| half(&l.pm).map(|pm| Layer { name: l.name, pm })).collect::<Option<Vec<_>>>()?;
            levels.push(next);
        }
        Some(Self { levels, origins })
    }

    /// Pick the level whose pixels are closest to (but not smaller than) the on-screen size.
    /// `scale` is screen pixels per full-size sprite pixel. Returns `(level, layers)`.
    pub fn level_for(&self, scale: f32) -> (usize, &[Layer]) {
        let mut l = 0;
        while l + 1 < self.levels.len() && scale * (1 << (l + 1)) as f32 <= 1.0 {
            l += 1;
        }
        (l, &self.levels[l])
    }
}
