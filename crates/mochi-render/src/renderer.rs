use crate::parts::{self, Rig};
use crate::shapes::{self, Shapes, BODY_LIFT, HEAD_CENTER, HIP_PIVOT, NECK_IN_HEAD};
use crate::sprite::SpriteSet;
use crate::sprite_mochi;
use mochi_anim::Frame;
use mochi_character::Rgb;
use mochi_character::{Appearance, PartId};
use std::collections::HashMap;
use tiny_skia::{Color, FilterQuality, Pixmap, PixmapPaint, Transform};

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
    sprites: HashMap<String, Option<SpriteSet>>,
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

    fn sprite(&mut self, name: &str) -> Option<&SpriteSet> {
        self.sprites
            .entry(name.to_string())
            .or_insert_with(|| match name {
                "mochi" => SpriteSet::from_png_layers(&sprite_mochi::LAYERS),
                _ => None,
            })
            .as_ref()
    }

    /// Layered illustrated sprite: the head nods/tilts about the neck, side hair and
    /// skirt sway on their own, eyes close for blinks and the mouth opens when talking.
    fn render_sprite(&mut self, pm: &mut Pixmap, name: &str, a: &Appearance, f: &Frame, view: View) -> bool {
        let Some(set) = self.sprite(name) else { return false };
        let pose = &f.pose;
        let sm = a.style.secondary_motion;
        let lying = (pose.root_rot.abs() / 1.4).clamp(0.0, 1.0);
        let k = SPRITE_HEIGHT_UNITS * a.proportions.body_scale * (1.0 - 0.3 * lying) / sprite_mochi::HEIGHT;
        let turn = f.facing.signum() * f.facing.abs().max(MIN_TURN_SCALE);
        let squash = pose.squash.max(0.5);
        let sway = (f.secondary.skirt * 0.05 * sm - pose.head_tilt * 0.15).clamp(-0.05, 0.05);
        let mut ts = Transform::from_translate(view.origin[0], view.origin[1])
            .pre_scale(view.scale * turn, view.scale)
            .pre_translate(pose.root[0] * 100.0, pose.root[1] * 100.0)
            .pre_scale(1.0 / squash.sqrt(), squash);
        ts = ts.pre_rotate_at((pose.root_rot + pose.lean).to_degrees(), 0.0, -SPRITE_HEIGHT_UNITS * 0.15);
        ts = ts.pre_concat(Transform::from_row(1.0, 0.0, sway, 1.0, 0.0, 0.0));
        ts = ts.pre_translate(-sprite_mochi::WIDTH * k / 2.0, -sprite_mochi::HEIGHT * k).pre_scale(k, k);

        let (lvl, layers) = set.level_for(view.scale * k * turn.abs().max(0.3));
        let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..PixmapPaint::default() };
        let unit = (1u32 << lvl) as f32;

        // Transforms in full-size sprite pixels.
        let nod = pose.head_nod * 100.0 / k;
        let tilt = pose.head_tilt.clamp(-0.2, 0.2).to_degrees();
        let (nx, ny) = sprite_mochi::NECK;
        let head_ts = ts.pre_translate(0.0, nod).pre_rotate_at(tilt, nx, ny);
        let hair_l = (f.secondary.hair_l * sm * 0.5).clamp(-0.08, 0.08).to_degrees();
        let hair_r = (f.secondary.hair_r * sm * 0.5).clamp(-0.08, 0.08).to_degrees();
        let ks = (f.secondary.skirt * 0.3 * sm).clamp(-0.12, 0.12);
        let top = sprite_mochi::SKIRT_TOP;

        for (i, layer) in layers.iter().enumerate() {
            let (ox, oy) = set.origins[i];
            let base = match layer.name {
                "head" => head_ts,
                "hair_l" => ts.pre_rotate_at(hair_l, sprite_mochi::HAIR_L_PIVOT.0, sprite_mochi::HAIR_L_PIVOT.1),
                "hair_r" => ts.pre_rotate_at(hair_r, sprite_mochi::HAIR_R_PIVOT.0, sprite_mochi::HAIR_R_PIVOT.1),
                "skirt" => ts.pre_concat(Transform::from_row(1.0, 0.0, ks, 1.0, -ks * top, 0.0)),
                _ => ts,
            };
            pm.draw_pixmap(0, 0, layer.pm.as_ref(), &paint, base.pre_translate(ox, oy).pre_scale(unit, unit), None);
            if layer.name == "head" {
                Self::face_overlays(pm, head_ts, a, f);
            }
        }
        true
    }

    fn face_overlays(pm: &mut Pixmap, ts: Transform, a: &Appearance, f: &Frame) {
        use crate::draw::{ellipse, fill, path, stroke, Seg};
        let pose = &f.pose;
        let skin = Rgb(sprite_mochi::SKIN.0, sprite_mochi::SKIN.1, sprite_mochi::SKIN.2);
        let lash = Rgb(70, 42, 40);
        for (i, (cx, cy, rx, ry, tilt)) in sprite_mochi::EYES.iter().enumerate() {
            let open = if i == 0 { pose.eye_open_l } else { pose.eye_open_r };
            if open >= 0.55 {
                continue;
            }
            // Eyelid: skin over the eye, with a lash curve; half closed shows a lower lid.
            let t = ts.pre_rotate_at(tilt.to_degrees(), *cx, *cy);
            let cover = 1.0 - (open / 0.55).clamp(0.0, 1.0);
            let patch = ellipse(*cx, *cy, rx * 1.05, ry * 1.5);
            fill(pm, &patch, t, skin, 0.35 + 0.65 * cover);
            if cover > 0.6 {
                let arc = path(&[Seg::M(cx - rx * 0.95, *cy), Seg::Q(*cx, cy + ry * 0.9, cx + rx * 0.95, *cy)]);
                stroke(pm, &arc, t, lash, ry * 0.22, 1.0);
            }
        }
        if pose.mouth_open > 0.15 {
            let (mx, my) = sprite_mochi::MOUTH;
            let w = 7.0 + pose.mouth_open * 5.0;
            let h = 2.0 + pose.mouth_open * 9.0;
            fill(pm, &ellipse(mx, my, 9.0, 4.0), ts, skin, 1.0);
            fill(pm, &ellipse(mx, my + h * 0.4, w, h), ts, Rgb(112, 40, 52), 1.0);
            fill(pm, &ellipse(mx, my + h * 0.8, w * 0.6, h * 0.35), ts, Rgb(240, 120, 135), 1.0);
        }
        let blush = ((pose.blush - 0.35) * 0.9).clamp(0.0, 0.6);
        if blush > 0.02 {
            for (bx, by) in sprite_mochi::CHEEKS {
                fill(pm, &ellipse(bx, by, 22.0, 11.0), ts, a.palette.blush, blush);
            }
        }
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
            up: body.pre_translate(0.0, -BODY_LIFT),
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
