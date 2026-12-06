//! Procedural clips. Each clip is a pure function of time, so clips are cheap,
//! need no asset data, and can be unit-tested for continuity.

use crate::pose::{mask, Pose};
use std::f32::consts::{PI, TAU};

/// Locomotion / posture states; exactly one is active at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BaseState {
    Idle,
    Walk,
    Run,
    JumpUp,
    Fall,
    Land,
    Sit,
    LieDown,
    Sleep,
    Climb,
    Hang,
    Play,
    Drag,
}

/// Short actions layered on top of the base state through a channel mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gesture {
    Wave,
    Stretch,
    Yawn,
    LookAround,
    Surprise,
    Happy,
    Shy,
    Notify,
    Celebrate,
}

impl BaseState {
    pub const ALL: [BaseState; 13] = [
        BaseState::Idle,
        BaseState::Walk,
        BaseState::Run,
        BaseState::JumpUp,
        BaseState::Fall,
        BaseState::Land,
        BaseState::Sit,
        BaseState::LieDown,
        BaseState::Sleep,
        BaseState::Climb,
        BaseState::Hang,
        BaseState::Play,
        BaseState::Drag,
    ];

    pub fn looping(self) -> bool {
        !matches!(self, BaseState::JumpUp | BaseState::Land | BaseState::LieDown)
    }

    /// Clip length for non-looping states; the loop period otherwise.
    pub fn duration(self) -> f32 {
        match self {
            BaseState::JumpUp => 0.45,
            BaseState::Land => 0.32,
            BaseState::LieDown => 1.1,
            BaseState::Walk => 0.72,
            BaseState::Run => 0.44,
            BaseState::Idle => 3.4,
            BaseState::Sit => 4.0,
            BaseState::Sleep => 4.2,
            BaseState::Climb => 0.9,
            BaseState::Hang => 2.0,
            BaseState::Play => 0.8,
            BaseState::Fall => 0.5,
            BaseState::Drag => 1.0,
        }
    }

    /// State entered automatically when a non-looping clip ends.
    pub fn next_after(self) -> Option<BaseState> {
        match self {
            BaseState::JumpUp => Some(BaseState::Fall),
            BaseState::Land => Some(BaseState::Idle),
            BaseState::LieDown => Some(BaseState::Sleep),
            _ => None,
        }
    }

    /// Higher priority states resist interruption by lower ones.
    pub fn priority(self) -> u8 {
        match self {
            BaseState::Drag => 100,
            BaseState::Fall => 80,
            BaseState::Land => 70,
            BaseState::JumpUp => 60,
            BaseState::Climb | BaseState::Hang => 50,
            BaseState::Run | BaseState::Walk => 20,
            BaseState::Play => 15,
            BaseState::Sit | BaseState::LieDown | BaseState::Sleep => 10,
            BaseState::Idle => 0,
        }
    }

    /// Whether `self -> to` is a legal, non-forced transition.
    pub fn can_go(self, to: BaseState) -> bool {
        use BaseState::*;
        if self == to {
            return false;
        }
        match (self, to) {
            (_, Drag) => true,
            (Drag, t) => matches!(t, Fall | Land | Idle),
            (Fall, t) => matches!(t, Land | Hang | Climb),
            (JumpUp, t) => matches!(t, Fall | Land | Hang | Climb),
            (Land, t) => matches!(t, Idle | Walk | Run | JumpUp | Fall),
            (Idle, t) => !matches!(t, Land | Sleep),
            (Walk | Run | Play, t) => matches!(t, Idle | Walk | Run | JumpUp | Fall | Play | Climb),
            (Sit, t) => matches!(t, Idle | LieDown | Fall),
            (LieDown, t) => matches!(t, Sleep | Idle | Fall),
            (Sleep, t) => matches!(t, Idle | Fall),
            (Climb, t) => matches!(t, Hang | Fall | Idle | JumpUp),
            (Hang, t) => matches!(t, Climb | Fall | Idle | JumpUp),
        }
    }

    /// Crossfade length when entering this state.
    pub fn blend_in(self) -> f32 {
        match self {
            BaseState::Drag => 0.08,
            BaseState::Fall | BaseState::JumpUp => 0.10,
            BaseState::Land => 0.05,
            BaseState::Sleep | BaseState::LieDown => 0.5,
            _ => 0.22,
        }
    }
}

impl Gesture {
    pub fn duration(self) -> f32 {
        match self {
            Gesture::Wave => 1.7,
            Gesture::Stretch => 2.6,
            Gesture::Yawn => 2.2,
            Gesture::LookAround => 2.6,
            Gesture::Surprise => 0.9,
            Gesture::Happy => 1.1,
            Gesture::Shy => 1.4,
            Gesture::Notify => 1.5,
            Gesture::Celebrate => 1.9,
        }
    }

    /// Channels the gesture owns. Everything else keeps following the base state.
    pub fn mask(self) -> u32 {
        match self {
            Gesture::Wave => mask::ARM_R | mask::MOUTH | mask::BROWS | mask::HEAD,
            Gesture::Stretch => mask::ARMS | mask::TORSO | mask::EYES | mask::MOUTH,
            Gesture::Yawn => mask::ARM_R | mask::EYES | mask::MOUTH | mask::HEAD,
            Gesture::LookAround => mask::HEAD | mask::LOOK,
            Gesture::Surprise => mask::TORSO | mask::ARMS | mask::FACE,
            Gesture::Happy => mask::ARMS | mask::TORSO | mask::MOUTH | mask::BLUSH | mask::EYES,
            Gesture::Shy => mask::ARMS | mask::HEAD | mask::BLUSH | mask::MOUTH | mask::LOOK,
            Gesture::Notify => mask::ARM_R | mask::HEAD | mask::MOUTH,
            Gesture::Celebrate => mask::ROOT | mask::ARMS | mask::MOUTH | mask::EYES,
        }
    }

    pub fn priority(self) -> u8 {
        match self {
            Gesture::Surprise | Gesture::Shy | Gesture::Happy => 3,
            Gesture::Notify | Gesture::Celebrate => 2,
            Gesture::Wave => 1,
            _ => 0,
        }
    }

    /// Incompatible combinations are rejected instead of blended into nonsense
    /// (e.g. waving while falling, stretching while walking).
    pub fn compatible(self, base: BaseState) -> bool {
        use BaseState::*;
        match self {
            Gesture::Wave | Gesture::Notify => matches!(base, Idle | Sit | Walk | Play),
            Gesture::Stretch | Gesture::Celebrate => matches!(base, Idle | Sit),
            Gesture::Yawn => matches!(base, Idle | Sit | Sleep),
            Gesture::LookAround => matches!(base, Idle | Sit | Walk),
            Gesture::Surprise | Gesture::Shy | Gesture::Happy => !matches!(base, Fall | JumpUp | Climb | Hang),
        }
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Bell envelope: ramps in over `a`, holds, ramps out over `b` (fractions of 1).
fn env(t: f32, a: f32, b: f32) -> f32 {
    smooth(t / a).min(smooth((1.0 - t) / b))
}

/// Sample a base clip at time `t` seconds since the state was entered.
/// `rate` scales the loop speed of locomotion clips.
pub fn sample_base(s: BaseState, t: f32, rate: f32) -> Pose {
    let mut p = Pose::default();
    match s {
        BaseState::Idle => {
            let ph = t / s.duration() * TAU;
            p.root[1] = -0.004 * ph.sin();
            p.squash = 1.0 + 0.012 * ph.sin();
            p.head_tilt = 0.03 * (ph * 0.5).sin();
            p.arm_l = 0.12 + 0.03 * ph.sin();
            p.arm_r = 0.12 - 0.03 * ph.sin();
            p.lean = 0.015 * (ph * 0.5).sin();
        }
        BaseState::Walk => {
            let ph = t * rate / s.duration() * TAU;
            let (sn, cs) = (ph.sin(), ph.cos());
            p.root[1] = -0.016 * sn.abs();
            p.root[0] = 0.0;
            p.lean = 0.05 * sn;
            p.head_tilt = -0.04 * sn;
            p.foot_l = [0.0, 0.05 * sn.max(0.0)];
            p.foot_r = [0.0, 0.05 * (-sn).max(0.0)];
            p.foot_l[0] = 0.02 * cs;
            p.foot_r[0] = -0.02 * cs;
            p.arm_l = 0.2 + 0.2 * sn;
            p.arm_r = 0.2 - 0.2 * sn;
            p.mouth_smile = 0.45;
        }
        BaseState::Run => {
            let ph = t * rate / s.duration() * TAU;
            let (sn, cs) = (ph.sin(), ph.cos());
            p.root[1] = -0.04 * sn.abs();
            p.lean = 0.16;
            p.head_tilt = 0.05 * sn;
            p.squash = 1.0 - 0.03 * (1.0 - sn.abs());
            p.foot_l = [0.03 * cs, 0.11 * sn.max(0.0)];
            p.foot_r = [-0.03 * cs, 0.11 * (-sn).max(0.0)];
            p.arm_l = 0.9 + 0.5 * sn;
            p.arm_r = 0.9 - 0.5 * sn;
            p.mouth_open = 0.25;
            p.mouth_smile = 0.6;
            p.brow_l = 0.2;
            p.brow_r = 0.2;
        }
        BaseState::JumpUp => {
            let k = smooth(t / s.duration());
            p.squash = 1.0 + 0.07 * k - 0.1 * (1.0 - k) * (1.0 - k) * if t < 0.1 { 1.0 } else { 0.0 };
            p.arm_l = 1.7 * k;
            p.arm_r = 1.7 * k;
            p.foot_l = [0.02, 0.04 * k];
            p.foot_r = [-0.02, 0.07 * k];
            p.mouth_open = 0.35;
            p.mouth_smile = 0.7;
            p.brow_l = 0.5;
            p.brow_r = 0.5;
        }
        BaseState::Fall => {
            let f = (t * 9.0).sin();
            p.arm_l = 2.2 + 0.25 * f;
            p.arm_r = 2.2 - 0.25 * f;
            p.foot_l = [0.04, 0.05 + 0.02 * f];
            p.foot_r = [-0.04, 0.05 - 0.02 * f];
            p.squash = 1.04;
            p.mouth_open = 0.8;
            p.mouth_smile = -0.2;
            p.brow_l = 0.9;
            p.brow_r = 0.9;
            p.brow_tilt = 0.5;
            p.eye_open_l = 1.1;
            p.eye_open_r = 1.1;
        }
        BaseState::Land => {
            let k = t / s.duration();
            let crush = (k * PI).sin();
            p.squash = 1.0 - 0.16 * crush;
            p.root[1] = 0.0;
            p.arm_l = 0.5 + 0.4 * crush;
            p.arm_r = 0.5 + 0.4 * crush;
            p.foot_l = [0.05 * crush, 0.0];
            p.foot_r = [-0.05 * crush, 0.0];
            p.eye_open_l = 1.0 - 0.7 * crush;
            p.eye_open_r = 1.0 - 0.7 * crush;
            p.mouth_smile = 0.1;
        }
        BaseState::Sit => {
            let ph = t / s.duration() * TAU;
            p.leg_len = 0.5;
            p.root[1] = 0.075 + 0.003 * ph.sin();
            p.foot_l = [0.07, 0.0];
            p.foot_r = [-0.07, 0.0];
            p.arm_l = 0.3;
            p.arm_r = 0.3;
            p.head_tilt = 0.04 * (ph * 0.5).sin();
            p.squash = 1.0 + 0.01 * ph.sin();
            p.mouth_smile = 0.35;
        }
        BaseState::LieDown => {
            let k = smooth(t / s.duration());
            p.root_rot = 1.4 * k;
            p.root[1] = -0.13 * k;
            p.root[0] = 0.0;
            p.head_tilt = -0.5 * k;
            p.leg_len = 1.0 - 0.3 * k;
            p.arm_l = 0.12;
            p.arm_r = 0.12;
            p.eye_open_l = 1.0 - 0.9 * k;
            p.eye_open_r = 1.0 - 0.9 * k;
            p.mouth_smile = 0.2;
        }
        BaseState::Sleep => {
            let ph = t / s.duration() * TAU;
            p.root_rot = 1.4;
            p.root[1] = -0.13;
            p.root[0] = 0.0;
            p.leg_len = 0.7;
            p.arm_l = 0.6;
            p.arm_r = 0.6;
            p.squash = 1.0 + 0.02 * ph.sin();
            p.eye_open_l = 0.0;
            p.eye_open_r = 0.0;
            p.mouth_smile = 0.15;
            p.mouth_open = 0.1 * (0.5 + 0.5 * ph.sin());
            p.blush = 0.25;
            p.head_tilt = -0.5 + 0.03 * ph.sin();
        }
        BaseState::Climb => {
            let ph = t / s.duration() * TAU;
            let sn = ph.sin();
            p.root_rot = 0.0;
            p.lean = -0.05;
            p.arm_reach = 1.5;
            p.arm_l = 2.6 + 0.35 * sn;
            p.arm_r = 2.6 - 0.35 * sn;
            p.foot_l = [0.03, 0.06 * sn.max(0.0)];
            p.foot_r = [-0.03, 0.06 * (-sn).max(0.0)];
            p.look = [0.0, -0.6];
            p.root[1] = -0.012 * sn.abs();
            p.mouth_open = 0.15;
            p.brow_l = 0.3;
            p.brow_r = 0.3;
        }
        BaseState::Hang => {
            let ph = t / s.duration() * TAU;
            p.arm_reach = 1.75;
            p.arm_l = 3.0;
            p.arm_r = 3.0;
            p.root[1] = 0.1;
            p.foot_l = [0.03 * ph.sin(), -0.02];
            p.foot_r = [-0.03 * ph.sin(), -0.02];
            p.lean = 0.05 * ph.sin();
            p.squash = 1.02;
            p.look = [0.0, -0.4];
            p.mouth_smile = -0.1;
            p.brow_tilt = 0.6;
            p.brow_l = 0.4;
            p.brow_r = 0.4;
        }
        BaseState::Play => {
            let ph = t / s.duration() * TAU;
            let hop = ph.sin().abs();
            p.root[1] = -0.05 * hop;
            p.squash = 1.0 + 0.03 * hop - 0.04 * (1.0 - hop) * (1.0 - hop);
            p.arm_l = 1.1 + 0.5 * ph.sin();
            p.arm_r = 1.1 - 0.5 * ph.sin();
            p.foot_l = [0.02, 0.05 * hop];
            p.foot_r = [-0.02, 0.05 * hop];
            p.head_tilt = 0.1 * ph.sin();
            p.mouth_open = 0.5;
            p.mouth_smile = 0.9;
            p.brow_l = 0.4;
            p.brow_r = 0.4;
            p.blush = 0.25;
        }
        BaseState::Drag => {
            let ph = t * 6.0;
            p.arm_l = 2.3 + 0.2 * ph.sin();
            p.arm_r = 2.3 - 0.2 * ph.sin();
            p.arm_reach = 1.2;
            p.root[1] = 0.03;
            p.foot_l = [0.03, -0.03 + 0.03 * ph.sin()];
            p.foot_r = [-0.03, -0.03 - 0.03 * ph.sin()];
            p.eye_open_l = 1.1;
            p.eye_open_r = 1.1;
            p.mouth_open = 0.35;
            p.mouth_smile = -0.1;
            p.brow_tilt = 0.6;
            p.brow_l = 0.6;
            p.brow_r = 0.6;
            p.lean = 0.06 * ph.sin();
        }
    }
    p
}

/// Sample a gesture at progress `t` seconds. Only channels in `Gesture::mask`
/// are used by the controller; envelope weight is applied by the caller.
pub fn sample_gesture(g: Gesture, t: f32) -> Pose {
    let k = (t / g.duration()).clamp(0.0, 1.0);
    let mut p = Pose::default();
    match g {
        Gesture::Wave => {
            let e = env(k, 0.15, 0.2);
            p.arm_r = 0.12 + (2.5 - 0.12) * e + 0.35 * e * (t * 13.0).sin();
            p.mouth_open = 0.35 * e;
            p.mouth_smile = 0.25 + 0.7 * e;
            p.brow_l = 0.35 * e;
            p.brow_r = 0.35 * e;
            p.head_tilt = 0.08 * e;
        }
        Gesture::Stretch => {
            let e = env(k, 0.3, 0.3);
            p.arm_l = 0.12 + (3.0 - 0.12) * e;
            p.arm_r = 0.12 + (3.0 - 0.12) * e;
            p.arm_reach = 1.0 + 0.3 * e;
            p.lean = -0.1 * e;
            p.squash = 1.0 + 0.06 * e;
            p.eye_open_l = 1.0 - 0.9 * e;
            p.eye_open_r = 1.0 - 0.9 * e;
            p.mouth_open = 0.5 * e;
            p.mouth_smile = 0.25 * (1.0 - e);
        }
        Gesture::Yawn => {
            let e = env(k, 0.25, 0.3);
            p.mouth_open = 0.95 * e;
            p.mouth_smile = 0.25 * (1.0 - e);
            p.eye_open_l = 1.0 - 0.95 * e;
            p.eye_open_r = 1.0 - 0.95 * e;
            p.arm_r = 0.12 + 1.3 * e;
            p.head_nod = -0.01 * e;
            p.head_tilt = -0.05 * e;
        }
        Gesture::LookAround => {
            let e = env(k, 0.15, 0.15);
            let dir = (k * TAU * 1.5).sin();
            p.look = [0.9 * dir * e, -0.1 * e];
            p.head_tilt = 0.09 * dir * e;
        }
        Gesture::Surprise => {
            let e = env(k, 0.1, 0.4);
            p.squash = 1.0 + 0.07 * e;
            p.arm_l = 0.12 + 0.9 * e;
            p.arm_r = 0.12 + 0.9 * e;
            p.eye_open_l = 1.0 + 0.15 * e;
            p.eye_open_r = 1.0 + 0.15 * e;
            p.brow_l = e;
            p.brow_r = e;
            p.mouth_open = 0.8 * e;
            p.mouth_smile = 0.25 * (1.0 - e);
        }
        Gesture::Happy => {
            let e = env(k, 0.2, 0.3);
            p.squash = 1.0 + 0.035 * e * (t * 12.0).sin().abs();
            p.arm_l = 0.12 + 1.0 * e;
            p.arm_r = 0.12 + 1.0 * e;
            p.mouth_open = 0.4 * e;
            p.mouth_smile = 0.25 + 0.75 * e;
            p.blush = 0.4 * e;
            p.eye_open_l = 1.0 - 0.45 * e;
            p.eye_open_r = 1.0 - 0.45 * e;
        }
        Gesture::Shy => {
            let e = env(k, 0.2, 0.3);
            p.arm_l = 0.12 + 0.5 * e;
            p.arm_r = 0.12 + 0.5 * e;
            p.head_tilt = 0.12 * e;
            p.blush = 0.95 * e;
            p.mouth_smile = 0.25 + 0.2 * e;
            p.look = [0.0, 0.5 * e];
        }
        Gesture::Notify => {
            let e = env(k, 0.2, 0.25);
            p.arm_r = 0.12 + 1.5 * e + 0.2 * e * (t * 9.0).sin();
            p.head_tilt = 0.06 * e;
            p.mouth_open = 0.2 * e;
        }
        Gesture::Celebrate => {
            let e = env(k, 0.12, 0.2);
            let hop = (t * 9.0).sin().abs();
            p.root[1] = -0.07 * hop * e;
            p.arm_l = 0.12 + 2.7 * e;
            p.arm_r = 0.12 + 2.7 * e;
            p.mouth_open = 0.6 * e;
            p.mouth_smile = 0.25 + 0.75 * e;
            p.eye_open_l = 1.0 - 0.4 * e;
            p.eye_open_r = 1.0 - 0.4 * e;
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transition_table_has_no_dead_ends() {
        // Every state must be able to reach Idle through legal transitions.
        for s in BaseState::ALL {
            let mut seen = vec![s];
            let mut frontier = vec![s];
            while let Some(c) = frontier.pop() {
                for t in BaseState::ALL {
                    if c.can_go(t) && !seen.contains(&t) {
                        seen.push(t);
                        frontier.push(t);
                    }
                }
            }
            assert!(seen.contains(&BaseState::Idle), "{s:?} cannot reach Idle");
        }
    }

    #[test]
    fn auto_next_transitions_are_legal() {
        for s in BaseState::ALL {
            if let Some(n) = s.next_after() {
                assert!(s.can_go(n), "{s:?}->{n:?}");
                assert!(!s.looping());
            }
        }
    }

    #[test]
    fn looping_clips_are_seamless() {
        for s in [BaseState::Idle, BaseState::Walk, BaseState::Run, BaseState::Sit, BaseState::Sleep, BaseState::Play, BaseState::Climb, BaseState::Hang] {
            let a = sample_base(s, 0.0, 1.0);
            let b = sample_base(s, s.duration(), 1.0);
            assert!(!a.differs(&b, 0.02), "{s:?} loop seam: {:?} vs {:?}", a.channels(), b.channels());
        }
    }

    #[test]
    fn gestures_start_and_end_at_rest() {
        let rest = Pose::default();
        for g in [Gesture::Wave, Gesture::Stretch, Gesture::Yawn, Gesture::LookAround, Gesture::Surprise, Gesture::Happy, Gesture::Shy, Gesture::Notify, Gesture::Celebrate] {
            let start = sample_gesture(g, 0.0);
            let end = sample_gesture(g, g.duration());
            let m = g.mask();
            let (mut a, mut b) = (rest, rest);
            a.blend_masked(&start, m, 1.0);
            b.blend_masked(&end, m, 1.0);
            assert!(!a.differs(&rest, 0.02), "{g:?} start not at rest");
            assert!(!b.differs(&rest, 0.02), "{g:?} end not at rest");
        }
    }

    #[test]
    fn no_gesture_is_compatible_with_falling() {
        for g in [Gesture::Wave, Gesture::Stretch, Gesture::Yawn, Gesture::LookAround, Gesture::Surprise, Gesture::Happy, Gesture::Shy, Gesture::Notify, Gesture::Celebrate] {
            assert!(!g.compatible(BaseState::Fall), "{g:?}");
        }
    }
}
