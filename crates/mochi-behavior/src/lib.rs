//! Behaviour engine: decides *what* the character wants to do next. It never
//! touches windows or rendering; it consumes a [`Context`] and returns an [`Action`].
//!
//! Design: weighted selection. Each action has a base weight that is modulated by
//! personality, dynamic state (energy, affection, ...), context and the user's
//! activity level, then filtered by hard constraints (quiet hours, available
//! space, cooldowns). Nothing here is uniformly random.

pub mod memory;
pub mod provider;

use memory::Memory;
use mochi_character::generate::Rng;
use mochi_character::PersonalityDef;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    Idle,
    WalkAround,
    Run,
    Sit,
    Sleep,
    Wave,
    Stretch,
    Yawn,
    LookAround,
    LookAtCursor,
    PlayWithCursor,
    ExploreEdge,
    Climb,
    JumpToWindow,
    ReturnHome,
}

impl Action {
    pub const ALL: [Action; 15] = [
        Action::Idle, Action::WalkAround, Action::Run, Action::Sit, Action::Sleep, Action::Wave,
        Action::Stretch, Action::Yawn, Action::LookAround, Action::LookAtCursor, Action::PlayWithCursor,
        Action::ExploreEdge, Action::Climb, Action::JumpToWindow, Action::ReturnHome,
    ];

    /// Quiet, non-intrusive actions allowed during quiet hours and focus sessions.
    pub fn is_calm(self) -> bool {
        matches!(self, Action::Idle | Action::Sit | Action::Sleep | Action::Yawn | Action::LookAround)
    }

    fn cooldown_secs(self) -> f32 {
        match self {
            Action::Idle => 0.0,
            Action::WalkAround | Action::ExploreEdge => 20.0,
            Action::Run => 90.0,
            Action::Sit => 60.0,
            Action::Sleep => 180.0,
            Action::Wave => 240.0,
            Action::Stretch => 300.0,
            Action::Yawn => 180.0,
            Action::LookAround => 40.0,
            Action::LookAtCursor => 30.0,
            Action::PlayWithCursor => 240.0,
            Action::Climb => 150.0,
            Action::JumpToWindow => 120.0,
            Action::ReturnHome => 120.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posture {
    Standing,
    Sitting,
    Sleeping,
}

/// Snapshot of the situation, assembled by the application each decision.
#[derive(Debug, Clone)]
pub struct Context {
    pub posture: Posture,
    pub seconds_since_interaction: f32,
    pub space_left: f32,
    pub space_right: f32,
    pub on_ground: bool,
    pub wall_nearby: bool,
    pub window_platform_nearby: bool,
    pub cursor_distance: Option<f32>,
    pub distance_from_home: f32,
    pub quiet_hours: bool,
    pub focus_mode: bool,
    pub fullscreen_app: bool,
    /// User setting, 0 (very calm) ..= 1 (very active).
    pub activity_level: f32,
    /// Local hour 0..24.
    pub hour: f32,
    /// Seconds the app has been running; used to avoid acting before things settle.
    pub uptime: f32,
}

impl Default for Context {
    fn default() -> Self {
        Self {
            posture: Posture::Standing,
            seconds_since_interaction: 0.0,
            space_left: 400.0,
            space_right: 400.0,
            on_ground: true,
            wall_nearby: false,
            window_platform_nearby: false,
            cursor_distance: None,
            distance_from_home: 0.0,
            quiet_hours: false,
            focus_mode: false,
            fullscreen_app: false,
            activity_level: 0.5,
            hour: 14.0,
            uptime: 60.0,
        }
    }
}

/// Slowly changing internal parameters, each in `0..=1`. Behavioural simulation only.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Dynamics {
    pub affection: f32,
    pub trust: f32,
    pub curiosity: f32,
    pub energy: f32,
    pub playfulness: f32,
    pub familiarity: f32,
}

impl Dynamics {
    pub fn from_personality(p: &PersonalityDef) -> Self {
        Self { affection: 0.3, trust: 0.3, curiosity: p.curious, energy: 0.8, playfulness: p.playful, familiarity: 0.0 }
    }
    fn clamp(&mut self) {
        for v in [&mut self.affection, &mut self.trust, &mut self.curiosity, &mut self.energy, &mut self.playfulness, &mut self.familiarity] {
            *v = v.clamp(0.0, 1.0);
        }
    }
}

pub struct BehaviorEngine {
    pub personality: PersonalityDef,
    pub dynamics: Dynamics,
    pub memory: Memory,
    /// When false, interactions are still counted (if history is allowed) but never change dynamics.
    pub adaptation_enabled: bool,
    last_done: HashMap<Action, f32>,
    clock: f32,
    rng: Rng,
}

impl BehaviorEngine {
    pub fn new(personality: PersonalityDef, seed: u64) -> Self {
        let dynamics = Dynamics::from_personality(&personality);
        Self { personality, dynamics, memory: Memory::default(), adaptation_enabled: true, last_done: HashMap::new(), clock: 0.0, rng: Rng::new(seed) }
    }

    /// Advance internal time and slowly drift energy: tiring while active, recovering while asleep.
    pub fn tick(&mut self, dt: f32, posture: Posture, moving: bool) {
        self.clock += dt;
        let d = &mut self.dynamics;
        match posture {
            Posture::Sleeping => d.energy += dt * 0.004,
            Posture::Sitting => d.energy += dt * 0.0008,
            Posture::Standing => d.energy -= dt * if moving { 0.0015 } else { 0.0002 },
        }
        d.clamp();
    }

    pub fn record(&mut self, action: Action) {
        self.last_done.insert(action, self.clock);
    }

    /// Weight of `a` in `ctx`, or 0 if it is not allowed right now.
    pub fn weight(&self, a: Action, ctx: &Context) -> f32 {
        if ctx.uptime < 5.0 && a != Action::Idle {
            return 0.0;
        }
        if let Some(t) = self.last_done.get(&a) {
            if self.clock - t < a.cooldown_secs() {
                return 0.0;
            }
        }
        if (ctx.quiet_hours || ctx.focus_mode || ctx.fullscreen_app) && !a.is_calm() {
            return 0.0;
        }
        let p = &self.personality;
        let d = &self.dynamics;
        let act = ctx.activity_level.clamp(0.0, 1.0);
        let moving_scale = 0.15 + 1.7 * act;
        let tired = 1.0 - d.energy;
        let idle_for = (ctx.seconds_since_interaction / 300.0).min(2.0);
        let night = !(7.0..22.0).contains(&ctx.hour);

        let sleeping = ctx.posture == Posture::Sleeping;
        if sleeping {
            // While asleep the only decision is whether to wake up.
            return match a {
                Action::Idle => 0.2 + 4.0 * d.energy * d.energy + if ctx.seconds_since_interaction < 5.0 { 20.0 } else { 0.0 },
                Action::Sleep => 1.0 + 2.0 * tired,
                _ => 0.0,
            };
        }
        let w = match a {
            Action::Idle => 3.0 + 2.0 * p.calm,
            Action::WalkAround => (1.5 + 2.5 * p.energetic + 1.2 * d.curiosity) * moving_scale * (0.3 + d.energy),
            Action::Run => (0.3 + 2.0 * p.energetic * d.energy) * moving_scale * moving_scale,
            Action::Sit => (0.8 + 2.0 * p.calm + 3.0 * tired) * (1.1 - 0.5 * act),
            Action::Sleep => (3.0 * tired * tired + idle_for * 1.5 + if night { 1.5 } else { 0.0 }) * (0.4 + p.calm) * if ctx.posture == Posture::Sitting { 1.6 } else { 0.5 },
            Action::Wave => (0.2 + 1.5 * d.familiarity * p.gentle) * (if ctx.seconds_since_interaction < 20.0 { 1.0 } else { 0.4 }),
            Action::Stretch => 0.3 + 1.2 * tired + 0.5 * idle_for,
            Action::Yawn => 0.2 + 2.0 * tired,
            Action::LookAround => 0.8 + 2.0 * d.curiosity,
            Action::LookAtCursor => match ctx.cursor_distance {
                Some(dist) if dist < 600.0 => (0.5 + 2.0 * d.curiosity + 1.0 * d.affection) * (1.0 - dist / 800.0),
                _ => 0.0,
            },
            Action::PlayWithCursor => match ctx.cursor_distance {
                Some(dist) if dist < 500.0 && ctx.posture == Posture::Standing => (0.2 + 3.0 * p.playful * d.playfulness) * d.energy * moving_scale * (0.4 + d.trust),
                _ => 0.0,
            },
            Action::ExploreEdge => (0.4 + 2.0 * d.curiosity * p.curious) * moving_scale * if ctx.space_left < 220.0 || ctx.space_right < 220.0 { 1.6 } else { 0.5 },
            Action::Climb => if ctx.wall_nearby && ctx.on_ground { (0.3 + 1.5 * p.energetic * d.curiosity) * moving_scale * d.energy } else { 0.0 },
            Action::JumpToWindow => if ctx.window_platform_nearby && ctx.on_ground { (0.4 + 1.8 * p.energetic * d.energy) * moving_scale } else { 0.0 },
            Action::ReturnHome => (ctx.distance_from_home / 800.0).min(2.0) * (0.3 + d.familiarity) * if tired > 0.5 { 2.0 } else { 0.6 },
        };
        let mut w = w.max(0.0);
        // Movement needs room: prefer not to start walking into a wall.
        if matches!(a, Action::WalkAround | Action::Run) && ctx.space_left.max(ctx.space_right) < 80.0 {
            w *= 0.1;
        }
        // Sitting characters must stand (Idle) before walking: encoded as heavy preference to calm actions.
        if ctx.posture == Posture::Sitting && !matches!(a, Action::Sleep | Action::Idle | Action::Stretch | Action::Yawn | Action::LookAround | Action::LookAtCursor | Action::Wave) {
            w *= 0.2;
        }
        w
    }

    /// Weighted pick. Returns `None` if nothing is allowed (the caller then idles).
    pub fn choose(&mut self, ctx: &Context) -> Option<Action> {
        let weights: Vec<(Action, f32)> = Action::ALL.iter().map(|a| (*a, self.weight(*a, ctx))).filter(|(_, w)| *w > 0.0).collect();
        let total: f32 = weights.iter().map(|(_, w)| w).sum();
        if total <= 0.0 {
            return None;
        }
        let mut r = self.rng.f32() * total;
        for (a, w) in &weights {
            if r < *w {
                self.record(*a);
                return Some(*a);
            }
            r -= w;
        }
        let a = weights.last().map(|(a, _)| *a);
        if let Some(a) = a {
            self.record(a);
        }
        a
    }

    /// Seconds to wait before the next decision; shorter when the user wants a livelier companion.
    pub fn next_delay(&mut self, activity_level: f32) -> f32 {
        let base = 9.0 - 6.0 * activity_level.clamp(0.0, 1.0);
        base * self.rng.range(0.6, 1.5)
    }

    /// Apply the effect of a user interaction. Gradual by design (small steps).
    pub fn on_interaction(&mut self, kind: memory::Interaction, now_hour: f32) {
        self.memory.record(kind, now_hour);
        if !self.adaptation_enabled {
            return;
        }
        let k = 0.01 + 0.03 * self.personality.adaptive;
        let d = &mut self.dynamics;
        use memory::Interaction::*;
        match kind {
            Click | Pet => {
                d.affection += k * 1.2;
                d.trust += k;
                d.familiarity += k * 0.8;
            }
            Drag => {
                d.familiarity += k * 0.6;
                // Gentle handling builds trust, repeated dragging slowly erodes it.
                d.trust += if self.memory.recent_drags() > 6 { -k * 0.8 } else { k * 0.3 };
            }
            CursorPlay => {
                d.playfulness += k * 1.2;
                d.affection += k * 0.5;
                d.familiarity += k * 0.5;
            }
            Ignored => {
                d.affection -= k * 0.15;
                d.playfulness -= k * 0.1;
            }
        }
        d.clamp();
    }

    /// Reset learned state to the personality baseline.
    pub fn reset_learning(&mut self) {
        self.dynamics = Dynamics::from_personality(&self.personality);
        self.memory.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use memory::Interaction;

    fn engine() -> BehaviorEngine {
        BehaviorEngine::new(PersonalityDef::default(), 42)
    }

    #[test]
    fn quiet_hours_and_focus_only_allow_calm_actions() {
        for (quiet, focus) in [(true, false), (false, true)] {
            let mut e = engine();
            let ctx = Context { quiet_hours: quiet, focus_mode: focus, ..Context::default() };
            for _ in 0..500 {
                e.last_done.clear();
                let a = e.choose(&ctx).unwrap();
                assert!(a.is_calm(), "{a:?} chosen during quiet/focus");
            }
        }
    }

    #[test]
    fn nothing_happens_right_after_startup() {
        let mut e = engine();
        let ctx = Context { uptime: 1.0, ..Context::default() };
        assert_eq!(e.choose(&ctx), Some(Action::Idle));
    }

    #[test]
    fn cooldown_blocks_repeats() {
        let mut e = engine();
        e.record(Action::Wave);
        assert_eq!(e.weight(Action::Wave, &Context::default()), 0.0);
        e.tick(500.0, Posture::Standing, false);
        assert!(e.weight(Action::Wave, &Context::default()) > 0.0);
    }

    #[test]
    fn activity_level_scales_movement() {
        let e = engine();
        let calm = Context { activity_level: 0.0, ..Context::default() };
        let lively = Context { activity_level: 1.0, ..Context::default() };
        assert!(e.weight(Action::WalkAround, &lively) > 4.0 * e.weight(Action::WalkAround, &calm));
    }

    #[test]
    fn climb_needs_a_wall_and_jump_needs_a_window() {
        let e = engine();
        let ctx = Context::default();
        assert_eq!(e.weight(Action::Climb, &ctx), 0.0);
        assert_eq!(e.weight(Action::JumpToWindow, &ctx), 0.0);
        let ctx = Context { wall_nearby: true, window_platform_nearby: true, ..Context::default() };
        assert!(e.weight(Action::Climb, &ctx) > 0.0);
        assert!(e.weight(Action::JumpToWindow, &ctx) > 0.0);
    }

    #[test]
    fn cursor_actions_need_cursor_information() {
        let e = engine();
        assert_eq!(e.weight(Action::LookAtCursor, &Context::default()), 0.0);
        let ctx = Context { cursor_distance: Some(200.0), ..Context::default() };
        assert!(e.weight(Action::LookAtCursor, &ctx) > 0.0);
    }

    #[test]
    fn no_walking_into_walls() {
        let e = engine();
        let open = Context::default();
        let cornered = Context { space_left: 10.0, space_right: 20.0, ..Context::default() };
        assert!(e.weight(Action::WalkAround, &cornered) < e.weight(Action::WalkAround, &open) * 0.2);
    }

    #[test]
    fn tired_character_falls_asleep_and_rests() {
        let mut e = engine();
        e.dynamics.energy = 0.0;
        let ctx = Context { posture: Posture::Sitting, seconds_since_interaction: 900.0, ..Context::default() };
        assert!(e.weight(Action::Sleep, &ctx) > e.weight(Action::WalkAround, &ctx));
        e.tick(200.0, Posture::Sleeping, false);
        assert!(e.dynamics.energy > 0.5);
    }

    #[test]
    fn sleeper_wakes_when_user_interacts() {
        let e = engine();
        let ctx = Context { posture: Posture::Sleeping, seconds_since_interaction: 1.0, ..Context::default() };
        assert!(e.weight(Action::Idle, &ctx) > 10.0 * e.weight(Action::Sleep, &ctx));
        assert_eq!(e.weight(Action::WalkAround, &ctx), 0.0);
    }

    #[test]
    fn adaptation_is_gradual_and_can_be_disabled() {
        let mut e = engine();
        let before = e.dynamics;
        e.on_interaction(Interaction::Pet, 12.0);
        assert!(e.dynamics.affection > before.affection);
        assert!(e.dynamics.affection - before.affection < 0.05, "single interaction must be a small step");

        let mut off = engine();
        off.adaptation_enabled = false;
        let base = off.dynamics;
        for _ in 0..50 {
            off.on_interaction(Interaction::Pet, 12.0);
        }
        assert_eq!(off.dynamics, base);
    }

    #[test]
    fn dynamics_stay_in_range_and_reset_works() {
        let mut e = engine();
        for _ in 0..5000 {
            e.on_interaction(Interaction::Click, 12.0);
        }
        assert!(e.dynamics.affection <= 1.0 && e.dynamics.trust <= 1.0);
        e.reset_learning();
        assert_eq!(e.dynamics, Dynamics::from_personality(&e.personality));
        assert_eq!(e.memory.total(), 0);
    }

    #[test]
    fn distribution_is_not_uniform_and_is_reproducible() {
        let run = |seed| {
            let mut e = BehaviorEngine::new(PersonalityDef::default(), seed);
            let ctx = Context::default();
            (0..300).map(|_| { e.last_done.clear(); e.choose(&ctx).unwrap() }).collect::<Vec<_>>()
        };
        assert_eq!(run(7), run(7));
        let picks = run(7);
        let idles = picks.iter().filter(|a| **a == Action::Idle).count();
        let climbs = picks.iter().filter(|a| **a == Action::Climb).count();
        assert!(idles > 20 && climbs == 0);
    }
}
