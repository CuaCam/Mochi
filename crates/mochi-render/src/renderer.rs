use crate::parts::{self, Rig};
use crate::shapes::{self, Shapes, HEAD_CENTER, HIP_PIVOT, NECK_IN_HEAD};
use mochi_anim::Frame;
use mochi_character::{Appearance, PartId};
use tiny_skia::{Color, Pixmap, Transform};

/// Where and how large to draw. `origin` is the pixel position of the point
/// between the feet; `scale` is pixels per character unit (100 units = height).
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub scale: f32,
    pub origin: [f32; 2],
}

pub struct Renderer {
    cache: Option<Shapes>,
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
        Self { cache: None }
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

    pub fn render(&mut self, pm: &mut Pixmap, a: &Appearance, f: &Frame, view: View) {
        pm.fill(Color::TRANSPARENT);
        let _ = self.shapes_for(a);
        let sh = self.cache.as_ref().expect("cache");
        let pose = &f.pose;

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
