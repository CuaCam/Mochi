//! The pose is the single interface between animation and rendering.
//!
//! Units: lengths are fractions of the standing character height (1.0 = full
//! height); angles are radians. Screen convention: +x right, +y down.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub root: [f32; 2],
    pub root_rot: f32,
    /// Vertical squash of body and head; 1.0 = rest.
    pub squash: f32,
    pub lean: f32,
    pub head_tilt: f32,
    /// Vertical head offset (nod), positive = down.
    pub head_nod: f32,
    /// Arm angle from hanging straight down; positive swings outward and up.
    pub arm_l: f32,
    pub arm_r: f32,
    /// Cartoon arm stretch used for reaching (climb / hang).
    pub arm_reach: f32,
    /// Foot offsets `[dx, lift]`; dx is outward-positive, lift is up-positive.
    pub foot_l: [f32; 2],
    pub foot_r: [f32; 2],
    /// Leg length factor; sitting shortens the legs.
    pub leg_len: f32,
    pub eye_open_l: f32,
    pub eye_open_r: f32,
    /// Brow height, -1 lowered .. +1 raised.
    pub brow_l: f32,
    pub brow_r: f32,
    /// Brow tilt, -1 angry (inner ends down) .. +1 worried (outer ends down).
    pub brow_tilt: f32,
    pub mouth_open: f32,
    /// -1 frown .. +1 smile.
    pub mouth_smile: f32,
    pub blush: f32,
    /// Gaze direction in `-1..1` on both axes.
    pub look: [f32; 2],
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            root: [0.0, 0.0],
            root_rot: 0.0,
            squash: 1.0,
            lean: 0.0,
            head_tilt: 0.0,
            head_nod: 0.0,
            arm_l: 0.12,
            arm_r: 0.12,
            arm_reach: 1.0,
            foot_l: [0.0, 0.0],
            foot_r: [0.0, 0.0],
            leg_len: 1.0,
            eye_open_l: 1.0,
            eye_open_r: 1.0,
            brow_l: 0.0,
            brow_r: 0.0,
            brow_tilt: 0.0,
            mouth_open: 0.0,
            mouth_smile: 0.25,
            blush: 0.0,
            look: [0.0, 0.0],
        }
    }
}

/// Channel groups, so layers (gestures, expression, look-at) only touch what they own.
pub mod mask {
    pub const ROOT: u32 = 1;
    pub const TORSO: u32 = 1 << 1;
    pub const HEAD: u32 = 1 << 2;
    pub const ARM_L: u32 = 1 << 3;
    pub const ARM_R: u32 = 1 << 4;
    pub const LEGS: u32 = 1 << 5;
    pub const EYES: u32 = 1 << 6;
    pub const BROWS: u32 = 1 << 7;
    pub const MOUTH: u32 = 1 << 8;
    pub const BLUSH: u32 = 1 << 9;
    pub const LOOK: u32 = 1 << 10;
    pub const ARMS: u32 = ARM_L | ARM_R;
    pub const FACE: u32 = EYES | BROWS | MOUTH | BLUSH | LOOK;
    pub const BODY: u32 = ROOT | TORSO | HEAD | ARMS | LEGS;
    pub const ALL: u32 = BODY | FACE;
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t)]
}

impl Pose {
    /// Blend `other` into `self` on the masked channels with weight `w` (0..=1).
    pub fn blend_masked(&mut self, other: &Pose, m: u32, w: f32) {
        let w = w.clamp(0.0, 1.0);
        if w <= 0.0 {
            return;
        }
        if m & mask::ROOT != 0 {
            self.root = lerp2(self.root, other.root, w);
            self.root_rot = lerp(self.root_rot, other.root_rot, w);
        }
        if m & mask::TORSO != 0 {
            self.squash = lerp(self.squash, other.squash, w);
            self.lean = lerp(self.lean, other.lean, w);
        }
        if m & mask::HEAD != 0 {
            self.head_tilt = lerp(self.head_tilt, other.head_tilt, w);
            self.head_nod = lerp(self.head_nod, other.head_nod, w);
        }
        if m & mask::ARM_L != 0 {
            self.arm_l = lerp(self.arm_l, other.arm_l, w);
        }
        if m & mask::ARM_R != 0 {
            self.arm_r = lerp(self.arm_r, other.arm_r, w);
        }
        if m & mask::ARMS != 0 {
            self.arm_reach = lerp(self.arm_reach, other.arm_reach, w);
        }
        if m & mask::LEGS != 0 {
            self.foot_l = lerp2(self.foot_l, other.foot_l, w);
            self.foot_r = lerp2(self.foot_r, other.foot_r, w);
            self.leg_len = lerp(self.leg_len, other.leg_len, w);
        }
        if m & mask::EYES != 0 {
            self.eye_open_l = lerp(self.eye_open_l, other.eye_open_l, w);
            self.eye_open_r = lerp(self.eye_open_r, other.eye_open_r, w);
        }
        if m & mask::BROWS != 0 {
            self.brow_l = lerp(self.brow_l, other.brow_l, w);
            self.brow_r = lerp(self.brow_r, other.brow_r, w);
            self.brow_tilt = lerp(self.brow_tilt, other.brow_tilt, w);
        }
        if m & mask::MOUTH != 0 {
            self.mouth_open = lerp(self.mouth_open, other.mouth_open, w);
            self.mouth_smile = lerp(self.mouth_smile, other.mouth_smile, w);
        }
        if m & mask::BLUSH != 0 {
            self.blush = lerp(self.blush, other.blush, w);
        }
        if m & mask::LOOK != 0 {
            self.look = lerp2(self.look, other.look, w);
        }
    }

    /// Full-body crossfade.
    pub fn lerp(a: &Pose, b: &Pose, t: f32) -> Pose {
        let mut p = *a;
        p.blend_masked(b, mask::ALL, t);
        p
    }

    /// All numeric channels, for tests and change detection.
    pub fn channels(&self) -> [f32; 29] {
        [
            self.root[0], self.root[1], self.root_rot, self.squash, self.lean, self.head_tilt, self.head_nod,
            self.arm_l, self.arm_r, self.arm_reach, self.foot_l[0], self.foot_l[1], self.foot_r[0], self.foot_r[1],
            self.leg_len, self.eye_open_l, self.eye_open_r, self.brow_l, self.brow_r, self.brow_tilt,
            self.mouth_open, self.mouth_smile, self.blush, self.look[0], self.look[1], 0.0, 0.0, 0.0, 0.0,
        ]
    }

    /// True if any channel differs by more than `eps`.
    pub fn differs(&self, other: &Pose, eps: f32) -> bool {
        self.channels().iter().zip(other.channels().iter()).any(|(a, b)| (a - b).abs() > eps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masked_blend_only_touches_masked_channels() {
        let mut a = Pose::default();
        let mut b = Pose::default();
        b.arm_r = 2.0;
        b.mouth_open = 1.0;
        a.blend_masked(&b, mask::ARM_R, 1.0);
        assert_eq!(a.arm_r, 2.0);
        assert_eq!(a.mouth_open, 0.0);
    }

    #[test]
    fn zero_weight_is_identity() {
        let mut a = Pose::default();
        let mut b = Pose::default();
        b.root = [1.0, 1.0];
        a.blend_masked(&b, mask::ALL, 0.0);
        assert_eq!(a, Pose::default());
    }

    #[test]
    fn lerp_midpoint() {
        let a = Pose::default();
        let mut b = Pose::default();
        b.lean = 1.0;
        assert!((Pose::lerp(&a, &b, 0.5).lean - 0.5).abs() < 1e-6);
    }
}
