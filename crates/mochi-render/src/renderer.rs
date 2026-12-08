use crate::parts::{self, Rig};
use crate::shapes::{self, Shapes, HEAD_CENTER, HIP_PIVOT, NECK_IN_HEAD};
use mochi_anim::Frame;
use mochi_character::{Appearance, PartId};
use std::collections::HashMap;
use tiny_skia::{Color, FilterQuality, Pixmap, PixmapPaint, Transform};

static SPRITE_MOCHI: &[u8] = include_bytes!("../../../assets/sprites/mochi.png");

/// Height of an illustrated sprite in character units (the vector figure is 100).
const SPRITE_HEIGHT_UNITS: f32 = 118.0;

/// Where and how large to draw. `origin` is the pixel position of the point
/// between the feet; `scale` is pixels per character unit (100 units = height).
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub scale: f32,
    pub origin: [f32; 2],
}

pub struct Renderer {
    cache: Option<Shapes>,
    sprites: HashMap<String, Option<Pixmap>>,
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

/// Smallest horizontal scale while turning, to keep transforms invertible.
const MIN_TURN_SCALE: f32 = 0.12;

impl Renderer {
    pub fn new() -> Self {
        Self { cache: None, sprites: HashMap::new() }
    }

    fn shapes_for(&mut self, a: &Appearance) -> &Shapes {
        let fp = a.fingerprint();
        if self.cache.as_ref().map(|s| s.fingerprint) != Some(fp) {
            self.cache = Some(shapes::build(a));
        }
        self.cache.as_ref().expect("cache just filled")
    }

    /// Drop cached geometry (e.g. when a character is unloaded).
    pub fn release(&mut self) {
        self.cache = None;
    }

    fn sprite(&mut self, name: &str) -> Option<&Pixmap> {
        self.sprites
            .entry(name.to_string())
            .or_insert_with(|| match name {
                "mochi" => Pixmap::decode_png(SPRITE_MOCHI).ok(),
                _ => None,
            })
            .as_ref()
    }

    /// Illustrated sprite: whole-body motion only (bob, squash, lean, sway, turn);
    /// the eyes are redrawn closed over the artwork for blinks and sleep.
    fn render_sprite(&mut self, pm: &mut Pixmap, name: &str, a: &Appearance, f: &Frame, view: View) -> bool {
        let Some(sp) = self.sprite(name) else { return false };
        let (sw, sh) = (sp.width() as f32, sp.height() as f32);
        let pose = &f.pose;
        let turn = f.facing.signum() * f.facing.abs().max(MIN_TURN_SCALE);
        let lying = (f.pose.root_rot.abs() / 1.4).clamp(0.0, 1.0);
        let k = SPRITE_HEIGHT_UNITS * a.proportions.body_scale * (1.0 - 0.3 * lying) / sh;
        let squash = pose.squash.max(0.5);
        let sway = f.secondary.skirt * 0.12 * a.style.secondary_motion + f.secondary.hair_back * 0.1 * a.style.secondary_motion - pose.head_tilt * 0.6;
        let mut ts = Transform::from_translate(view.origin[0], view.origin[1])
            .pre_scale(view.scale * turn, view.scale)
            .pre_translate(pose.root[0] * 100.0, pose.root[1] * 100.0)
            .pre_scale(1.0 / squash.sqrt(), squash);
        ts = ts.pre_rotate_at((pose.root_rot + pose.lean).to_degrees(), 0.0, -SPRITE_HEIGHT_UNITS * 0.15);
        ts = ts.pre_concat(Transform::from_row(1.0, 0.0, sway, 1.0, 0.0, 0.0));
        ts = ts.pre_translate(-sw * k / 2.0, -sh * k).pre_scale(k, k);
        let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..PixmapPaint::default() };
        let sp = self.sprites.get(name).and_then(|p| p.as_ref()).expect("sprite loaded");
        pm.draw_pixmap(0, 0, sp.as_ref(), &paint, ts, None);
        // Closed eyes: cover the open eyes with skin and draw a lash curve.
        let open = (pose.eye_open_l + pose.eye_open_r) * 0.5;
        if open < 0.5 {
            let (skin, lash) = (a.palette.skin, a.palette.outline);
            for (cx, cy) in [(0.395, 0.243), (0.725, 0.238)] {
                let (x, y) = (cx * sw, cy * sh);
                let patch = crate::draw::ellipse(x, y + 1.0, 0.072 * sw, 0.034 * sh);
                crate::draw::fill(pm, &patch, ts, skin, 1.0);
                let arc = crate::draw::path(&[crate::draw::Seg::M(x - 0.06 * sw, y), crate::draw::Seg::Q(x, y + 0.03 * sh, x + 0.06 * sw, y)]);
                crate::draw::stroke(pm, &arc, ts, lash, 3.0, 1.0);
            }
        }
        true
    }

    pub fn render(&mut self, pm: &mut Pixmap, a: &Appearance, f: &Frame, view: View) {
        pm.fill(Color::TRANSPARENT);
        let pose = &f.pose;
        if let Some(name) = &a.sprite {
            if self.render_sprite(pm, name, a, f, view) {
                return;
            }
        }
        let _ = self.shapes_for(a);
        let sh = self.cache.as_ref().expect("cache");

        let turn = f.facing.signum() * f.facing.abs().max(MIN_TURN_SCALE);
        let s = view.scale;
        let body_scale = a.proportions.body_scale;
        let squash = pose.squash.max(0.5);
        let lying = (pose.root_rot.abs() / 1.4).clamp(0.0, 1.0);

        let mut body = Transform::from_translate(view.origin[0], view.origin[1])
            .pre_scale(s * turn, s)
            .pre_translate(pose.root[0] * 100.0, pose.root[1] * 100.0)
            .pre_scale(1.0 / squash.sqrt(), squash)
            .pre_scale(body_scale, body_scale);
        body = body.pre_rotate_at((pose.root_rot + pose.lean).to_degrees(), HIP_PIVOT.0, HIP_PIVOT.1);

        // The head is larger or smaller about the neck so it stays attached to the body.
        let hs = a.proportions.head_scale;
        let head = body
            .pre_translate(HEAD_CENTER.0, HEAD_CENTER.1 + pose.head_nod * 100.0 + (1.0 - hs) * NECK_IN_HEAD.1)
            .pre_rotate_at(pose.head_tilt.to_degrees(), NECK_IN_HEAD.0, NECK_IN_HEAD.1 * hs)
            .pre_scale(hs, hs);

        let comp = -pose.root[1] * 100.0 * (1.0 - lying);
        let rig = Rig {
            body,
            feet: body,
            head,
            comp,
            ow: a.style.outline_width,
        };

        for part in &a.layer_order {
            match part {
                PartId::HairBack => parts::hair_back(pm, a, sh, f, &rig),
                PartId::Legs => parts::legs(pm, a, f, &rig),
                PartId::Feet => parts::feet(pm, a, f, &rig),
                PartId::Torso => parts::torso(pm, a, sh, &rig),
                PartId::Clothing => parts::clothing(pm, a, sh, f, &rig),
                PartId::Arms => parts::arms(pm, a, f, &rig),
                PartId::Head => parts::head(pm, a, sh, &rig),
                PartId::Face => parts::face(pm, a, f, &rig),
                PartId::Eyes => parts::eyes(pm, a, f, &rig),
                PartId::Eyebrows => parts::eyebrows(pm, a, f, &rig),
                PartId::Mouth => parts::mouth(pm, a, f, &rig),
                PartId::HairFront => parts::hair_front(pm, a, sh, f, &rig),
                PartId::Accessories => parts::accessories(pm, a, sh, f, &rig),
                PartId::Hands => parts::hands(pm, a, f, &rig),
            }
        }
    }
}

/// Pixel-accurate hit test against the rendered frame: true if the pixel under
/// `(x, y)` is at least `min_alpha` opaque.
pub fn hit_test(pm: &Pixmap, x: i32, y: i32, min_alpha: u8) -> bool {
    if x < 0 || y < 0 || x >= pm.width() as i32 || y >= pm.height() as i32 {
        return false;
    }
    pm.pixel(x as u32, y as u32).map(|p| p.alpha() >= min_alpha).unwrap_or(false)
}
