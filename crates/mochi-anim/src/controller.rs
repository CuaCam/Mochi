//! Animation controller: base-state machine with crossfades, one masked gesture
//! layer, an additive expression layer, blinking, look-at and secondary motion.

use crate::clips::{sample_base, sample_gesture, BaseState, Gesture};
use crate::pose::Pose;
use crate::spring::Spring;
use mochi_character::generate::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expression {
    Neutral,
    Happy,
    Excited,
    Sad,
    Surprised,
    Sleepy,
    Shy,
    Annoyed,
}

/// Additive/multiplicative face offsets for an expression.
struct FaceTarget {
    eye_mul: f32,
    brow: f32,
    tilt: f32,
    smile: f32,
    mouth_open: f32,
    blush: f32,
}

impl Expression {
    fn target(self) -> FaceTarget {
        let f = |eye_mul, brow, tilt, smile, mouth_open, blush| FaceTarget { eye_mul, brow, tilt, smile, mouth_open, blush };
        match self {
            Expression::Neutral => f(1.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            Expression::Happy => f(0.88, 0.15, 0.0, 0.6, 0.0, 0.2),
            Expression::Excited => f(1.05, 0.5, 0.0, 0.8, 0.35, 0.3),
            Expression::Sad => f(0.85, -0.2, 0.9, -0.9, 0.0, 0.0),
            Expression::Surprised => f(1.12, 0.9, 0.0, -0.1, 0.6, 0.0),
            Expression::Sleepy => f(0.45, -0.1, 0.2, 0.0, 0.0, 0.1),
            Expression::Shy => f(0.9, -0.1, 0.5, 0.2, 0.0, 0.85),
            Expression::Annoyed => f(0.8, -0.5, -0.9, -0.5, 0.0, 0.0),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Secondary {
    pub hair_l: f32,
    pub hair_r: f32,
    pub hair_back: f32,
    pub bangs: f32,
    pub skirt: f32,
    pub ribbon: f32,
    pub ahoge: f32,
    pub scarf: f32,
}

/// Everything the renderer needs for one frame.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub pose: Pose,
    pub secondary: Secondary,
    /// Horizontal facing in `-1..1`; the sign is the direction, the magnitude animates turning.
    pub facing: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejected {
    IllegalTransition,
    GestureIncompatible,
    GestureBusy,
}

struct ActiveGesture {
    g: Gesture,
    t: f32,
}

pub struct AnimController {
    base: BaseState,
    base_t: f32,
    prev: Option<(BaseState, f32)>,
    blend_t: f32,
    blend_dur: f32,
    rate: f32,
    gesture: Option<ActiveGesture>,
    expression: Expression,
    face: [f32; 6],
    blink: f32,
    next_blink: f32,
    clock: f32,
    look_target: [f32; 2],
    look_weight: f32,
    look_cur: [f32; 2],
    facing: f32,
    facing_target: f32,
    vel: [f32; 2],
    acc: [f32; 2],
    prev_head_tilt: f32,
    prev_root_y: f32,
    prev_root_vy: f32,
    springs: [Spring; 8],
    motion_scale: f32,
    rng: Rng,
}

impl AnimController {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let first_blink = rng.range(1.5, 4.0);
        Self {
            base: BaseState::Idle,
            base_t: 0.0,
            prev: None,
            blend_t: 1.0,
            blend_dur: 0.2,
            rate: 1.0,
            gesture: None,
            expression: Expression::Neutral,
            face: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            blink: 0.0,
            next_blink: first_blink,
            clock: 0.0,
            look_target: [0.0; 2],
            look_weight: 0.0,
            look_cur: [0.0; 2],
            facing: 1.0,
            facing_target: 1.0,
            vel: [0.0; 2],
            acc: [0.0; 2],
            prev_head_tilt: 0.0,
            prev_root_y: 0.0,
            prev_root_vy: 0.0,
            springs: [
                Spring::new(13.0, 0.28, 0.9),
                Spring::new(13.0, 0.28, 0.9),
                Spring::new(10.0, 0.3, 0.7),
                Spring::new(18.0, 0.4, 0.4),
                Spring::new(11.0, 0.25, 0.8),
                Spring::new(16.0, 0.3, 0.8),
                Spring::new(14.0, 0.2, 1.0),
                Spring::new(9.0, 0.3, 0.9),
            ],
            motion_scale: 1.0,
            rng,
        }
    }

    pub fn state(&self) -> BaseState {
        self.base
    }

    pub fn gesture(&self) -> Option<Gesture> {
        self.gesture.as_ref().map(|g| g.g)
    }

    pub fn expression(&self) -> Expression {
        self.expression
    }

    pub fn set_motion_scale(&mut self, s: f32) {
        self.motion_scale = s.clamp(0.0, 2.0);
    }

    /// Request a base state through the legal-transition table.
    pub fn request(&mut self, to: BaseState) -> Result<(), Rejected> {
        if self.base == to {
            return Ok(());
        }
        if !self.base.can_go(to) {
            return Err(Rejected::IllegalTransition);
        }
        self.enter(to);
        Ok(())
    }

    /// Bypass the table for external events the animation cannot veto
    /// (the user grabbed the character, the floor disappeared).
    pub fn force(&mut self, to: BaseState) {
        if self.base != to {
            self.enter(to);
        }
    }

    fn enter(&mut self, to: BaseState) {
        // A new base state ends gestures that are not allowed with it.
        if let Some(g) = &self.gesture {
            if !g.g.compatible(to) {
                self.gesture = None;
            }
        }
        self.prev = Some((self.base, self.base_t));
        self.base = to;
        self.base_t = 0.0;
        self.blend_t = 0.0;
        self.blend_dur = to.blend_in();
    }

    pub fn play_gesture(&mut self, g: Gesture) -> Result<(), Rejected> {
        if !g.compatible(self.base) {
            return Err(Rejected::GestureIncompatible);
        }
        if let Some(cur) = &self.gesture {
            if cur.g.priority() >= g.priority() && cur.t < cur.g.duration() * 0.9 {
                return Err(Rejected::GestureBusy);
            }
        }
        self.gesture = Some(ActiveGesture { g, t: 0.0 });
        Ok(())
    }

    pub fn set_expression(&mut self, e: Expression) {
        self.expression = e;
    }

    /// Locomotion clip speed multiplier (matches foot cadence to ground speed).
    pub fn set_locomotion_rate(&mut self, r: f32) {
        self.rate = r.clamp(0.3, 3.0);
    }

    /// Gaze target relative to the head in `-1..1`; `None` returns to neutral.
    pub fn set_look(&mut self, target: Option<[f32; 2]>) {
        match target {
            Some(t) => {
                self.look_target = [t[0].clamp(-1.0, 1.0), t[1].clamp(-1.0, 1.0)];
                self.look_weight = 1.0;
            }
            None => self.look_weight = 0.0,
        }
    }

    pub fn set_facing(&mut self, dir: f32) {
        if dir != 0.0 {
            self.facing_target = dir.signum();
        }
    }

    /// Character velocity in height-units per second; drives secondary motion.
    pub fn set_velocity(&mut self, v: [f32; 2]) {
        self.vel = v;
    }

    /// True when nothing is moving and a render would produce an identical frame.
    pub fn is_quiescent(&self) -> bool {
        self.gesture.is_none()
            && self.prev.is_none()
            && self.springs.iter().all(Spring::is_settled)
            && (self.facing - self.facing_target).abs() < 1e-3
            && self.blink <= 0.0
    }

    pub fn update(&mut self, dt: f32) -> Frame {
        let dt = dt.clamp(0.0, 0.1);
        self.clock += dt;
        self.base_t += dt;
        if self.blend_t < 1.0 {
            self.blend_t = (self.blend_t + dt / self.blend_dur.max(1e-3)).min(1.0);
            if self.blend_t >= 1.0 {
                self.prev = None;
            }
        }
        if !self.base.looping() && self.base_t >= self.base.duration() {
            if let Some(n) = self.base.next_after() {
                self.enter(n);
            }
        }
        if let Some(g) = &mut self.gesture {
            g.t += dt;
            if g.t >= g.g.duration() {
                self.gesture = None;
            }
        }

        let mut pose = self.compose_base();
        self.apply_gesture(&mut pose);
        self.apply_expression(&mut pose, dt);
        self.apply_blink(&mut pose, dt);
        self.apply_look(&mut pose, dt);

        let rate = (self.facing - self.facing_target).abs();
        if rate > 1e-3 {
            let step = 9.0 * dt;
            self.facing += (self.facing_target - self.facing).clamp(-step, step);
        } else {
            self.facing = self.facing_target;
        }

        let secondary = self.step_secondary(dt, &pose);
        Frame { pose, secondary, facing: self.facing }
    }

    fn base_sample(&self, s: BaseState, t: f32) -> Pose {
        sample_base(s, t, self.rate)
    }

    fn compose_base(&self) -> Pose {
        let cur = self.base_sample(self.base, self.base_t);
        match self.prev {
            Some((ps, pt)) if self.blend_t < 1.0 => {
                // Keep the outgoing clip running while it fades so motion stays continuous.
                let old = self.base_sample(ps, pt + self.blend_t * self.blend_dur);
                let w = self.blend_t * self.blend_t * (3.0 - 2.0 * self.blend_t);
                Pose::lerp(&old, &cur, w)
            }
            _ => cur,
        }
    }

    fn apply_gesture(&self, pose: &mut Pose) {
        if let Some(g) = &self.gesture {
            let sample = sample_gesture(g.g, g.t);
            let k = g.t / g.g.duration();
            // Fade the whole gesture layer in/out so masks never pop.
            let w = (k / 0.08).min((1.0 - k) / 0.1).clamp(0.0, 1.0);
            pose.blend_masked(&sample, g.g.mask(), w);
        }
    }

    fn apply_expression(&mut self, pose: &mut Pose, dt: f32) {
        let t = self.expression.target();
        let goal = [t.eye_mul, t.brow, t.tilt, t.smile, t.mouth_open, t.blush];
        let k = 1.0 - (-9.0 * dt).exp();
        for (f, g) in self.face.iter_mut().zip(goal) {
            *f += (g - *f) * k;
        }
        let [eye_mul, brow, tilt, smile, mouth, blush] = self.face;
        pose.eye_open_l = (pose.eye_open_l * eye_mul).clamp(0.0, 1.2);
        pose.eye_open_r = (pose.eye_open_r * eye_mul).clamp(0.0, 1.2);
        pose.brow_l = (pose.brow_l + brow).clamp(-1.0, 1.0);
        pose.brow_r = (pose.brow_r + brow).clamp(-1.0, 1.0);
        pose.brow_tilt = (pose.brow_tilt + tilt).clamp(-1.0, 1.0);
        pose.mouth_smile = (pose.mouth_smile + smile).clamp(-1.0, 1.0);
        pose.mouth_open = (pose.mouth_open + mouth).clamp(0.0, 1.0);
        pose.blush = (pose.blush + blush).clamp(0.0, 1.0);
    }

    fn apply_blink(&mut self, pose: &mut Pose, dt: f32) {
        const BLINK_LEN: f32 = 0.16;
        if self.blink > 0.0 {
            self.blink -= dt;
        } else {
            self.next_blink -= dt;
            if self.next_blink <= 0.0 {
                self.blink = BLINK_LEN;
                // Occasional double blink reads as more natural than a metronome.
                self.next_blink = if self.rng.f32() < 0.18 { 0.25 } else { self.rng.range(2.2, 5.5) };
            }
        }
        if self.blink > 0.0 {
            let k = 1.0 - self.blink / BLINK_LEN;
            let closed = (k * std::f32::consts::PI).sin();
            pose.eye_open_l *= 1.0 - closed;
            pose.eye_open_r *= 1.0 - closed;
        }
    }

    fn apply_look(&mut self, pose: &mut Pose, dt: f32) {
        // No looking while asleep: eyes are closed and the head is resting.
        let w = if matches!(self.base, BaseState::Sleep | BaseState::LieDown | BaseState::Drag) { 0.0 } else { self.look_weight };
        let goal = [self.look_target[0] * w, self.look_target[1] * w];
        let k = 1.0 - (-14.0 * dt).exp();
        for i in 0..2 {
            self.look_cur[i] += (goal[i] - self.look_cur[i]) * k;
        }
        // Gaze is additive to clip look so Climb's upward stare and cursor tracking combine.
        pose.look[0] = (pose.look[0] + self.look_cur[0]).clamp(-1.0, 1.0);
        pose.look[1] = (pose.look[1] + self.look_cur[1]).clamp(-1.0, 1.0);
        pose.head_tilt += 0.06 * self.look_cur[0];
        pose.head_nod += 0.006 * self.look_cur[1];
    }

    fn step_secondary(&mut self, dt: f32, pose: &Pose) -> Secondary {
        if dt <= 0.0 {
            return self.read_secondary();
        }
        // Smoothed acceleration of the carrier, in height-units/s².
        let prev_v = self.prev_root_vy;
        let root_vy = (pose.root[1] - self.prev_root_y) / dt;
        self.prev_root_y = pose.root[1];
        self.prev_root_vy = root_vy;
        let vert_acc = ((root_vy - prev_v) / dt).clamp(-40.0, 40.0);

        let prev_vx = self.acc[0];
        self.acc[0] = self.vel[0];
        self.acc[1] = self.vel[1];
        let ax = ((self.vel[0] - prev_vx) / dt).clamp(-60.0, 60.0);
        let head_acc = ((pose.head_tilt - self.prev_head_tilt) / dt).clamp(-30.0, 30.0);
        self.prev_head_tilt = pose.head_tilt;

        // Drag opposes motion. Facing flips the sign so hair trails behind the visual front.
        let drag = -ax * self.facing.signum() * 2.2;
        let lift = vert_acc * 0.35;
        let sway = pose.lean * 8.0;
        let scale = self.motion_scale;
        let drives = [
            drag + head_acc * 0.7 + lift * 0.4 + sway,
            drag + head_acc * 0.7 + lift * 0.4 + sway,
            drag * 0.8 - lift * 0.3 + sway * 0.5,
            drag * 0.4 + lift * 0.6,
            drag * 0.6 - lift * 0.5,
            drag * 0.9 + lift,
            drag * 0.8 + head_acc + lift * 1.2,
            drag * 1.1 + lift * 0.8,
        ];
        // Ignore tiny drives so idle breathing does not keep hair wobbling forever
        // (which would keep the app out of its low-power state).
        const DEADZONE: f32 = 0.45;
        for (s, d) in self.springs.iter_mut().zip(drives) {
            s.step(dt, if d.abs() < DEADZONE { 0.0 } else { d * scale });
        }
        self.read_secondary()
    }

    fn read_secondary(&self) -> Secondary {
        let s = &self.springs;
        Secondary {
            hair_l: s[0].x,
            hair_r: s[1].x,
            hair_back: s[2].x,
            bangs: s[3].x,
            skirt: s[4].x,
            ribbon: s[5].x,
            ahoge: s[6].x,
            scarf: s[7].x,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(c: &mut AnimController, secs: f32) -> Frame {
        let mut f = c.update(0.0);
        for _ in 0..(secs * 60.0) as usize {
            f = c.update(1.0 / 60.0);
        }
        f
    }

    #[test]
    fn illegal_transitions_are_rejected() {
        let mut c = AnimController::new(1);
        c.force(BaseState::Fall);
        assert_eq!(c.request(BaseState::Walk), Err(Rejected::IllegalTransition));
        assert_eq!(c.state(), BaseState::Fall);
        assert!(c.request(BaseState::Land).is_ok());
    }

    #[test]
    fn land_returns_to_idle_automatically() {
        let mut c = AnimController::new(1);
        c.force(BaseState::Fall);
        c.request(BaseState::Land).unwrap();
        run(&mut c, 1.0);
        assert_eq!(c.state(), BaseState::Idle);
    }

    #[test]
    fn lie_down_becomes_sleep_and_wake_works() {
        let mut c = AnimController::new(1);
        c.request(BaseState::LieDown).unwrap();
        run(&mut c, 1.6);
        assert_eq!(c.state(), BaseState::Sleep);
        assert!(c.request(BaseState::Idle).is_ok());
    }

    #[test]
    fn gesture_rejected_when_incompatible_and_dropped_on_state_change() {
        let mut c = AnimController::new(1);
        c.request(BaseState::Walk).unwrap();
        assert_eq!(c.play_gesture(Gesture::Stretch), Err(Rejected::GestureIncompatible));
        c.play_gesture(Gesture::Wave).unwrap();
        c.force(BaseState::Fall);
        assert!(c.gesture().is_none());
    }

    #[test]
    fn lower_priority_gesture_cannot_interrupt_higher() {
        let mut c = AnimController::new(1);
        c.play_gesture(Gesture::Surprise).unwrap();
        run(&mut c, 0.1);
        assert_eq!(c.play_gesture(Gesture::Wave), Err(Rejected::GestureBusy));
        assert!(c.play_gesture(Gesture::Surprise).is_err());
    }

    #[test]
    fn crossfade_has_no_pose_pops() {
        let mut c = AnimController::new(3);
        run(&mut c, 0.5);
        let mut last = c.update(1.0 / 60.0).pose;
        c.request(BaseState::Walk).unwrap();
        let mut worst = 0.0f32;
        for _ in 0..40 {
            let p = c.update(1.0 / 60.0).pose;
            for (a, b) in p.channels().iter().zip(last.channels().iter()) {
                worst = worst.max((a - b).abs());
            }
            last = p;
        }
        assert!(worst < 0.2, "largest single-frame jump {worst}");
    }

    #[test]
    fn expression_blends_smoothly_to_target() {
        let mut c = AnimController::new(1);
        c.set_expression(Expression::Shy);
        let f = run(&mut c, 1.0);
        assert!(f.pose.blush > 0.6);
        c.set_expression(Expression::Neutral);
        let f = run(&mut c, 1.5);
        assert!(f.pose.blush < 0.05);
    }

    #[test]
    fn blinks_happen_and_eyes_reopen() {
        let mut c = AnimController::new(5);
        let mut min_open = 1.0f32;
        for _ in 0..(10 * 60) {
            min_open = min_open.min(c.update(1.0 / 60.0).pose.eye_open_l);
        }
        assert!(min_open < 0.2, "never blinked");
        assert!(run(&mut c, 0.0).pose.eye_open_l > 0.0);
    }

    #[test]
    fn sleeping_character_ignores_look_target() {
        let mut c = AnimController::new(1);
        c.request(BaseState::LieDown).unwrap();
        c.set_look(Some([1.0, 1.0]));
        let f = run(&mut c, 2.5);
        assert!(f.pose.look[0].abs() < 0.05);
    }

    #[test]
    fn secondary_motion_reacts_to_acceleration_then_settles() {
        let mut c = AnimController::new(1);
        run(&mut c, 0.2);
        c.set_velocity([2.0, 0.0]);
        let mut peak = 0.0f32;
        for _ in 0..20 {
            peak = peak.max(c.update(1.0 / 60.0).secondary.hair_l.abs());
        }
        assert!(peak > 0.02, "hair did not move: {peak}");
        c.set_velocity([0.0, 0.0]);
        run(&mut c, 6.0);
        assert!(c.is_quiescent() || c.update(1.0 / 60.0).secondary.hair_l.abs() < 0.01);
    }

    #[test]
    fn facing_turns_smoothly() {
        let mut c = AnimController::new(1);
        c.set_facing(-1.0);
        let f = c.update(1.0 / 60.0);
        assert!(f.facing < 1.0 && f.facing > 0.5);
        let f = run(&mut c, 0.5);
        assert_eq!(f.facing, -1.0);
    }

    #[test]
    fn huge_dt_is_clamped() {
        let mut c = AnimController::new(1);
        let f = c.update(1000.0);
        assert!(f.pose.channels().iter().all(|v| v.is_finite()));
    }
}
