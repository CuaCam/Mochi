//! Turns a chosen behaviour [`Action`] into concrete motion and animation commands,
//! and keeps animation state consistent with the physical body.

use mochi_anim::{AnimController, BaseState, Gesture};
use mochi_behavior::Action;
use mochi_character::generate::Rng;
use mochi_core::world::{plan_jump, Body, Metrics, Mode, MoveEvent, WalkIntent, World};

pub struct Env<'a> {
    pub anim: &'a mut AnimController,
    pub body: &'a mut Body,
    pub world: &'a World,
    pub metrics: Metrics,
    /// Global pointer position if the platform provides it and the user allows it.
    pub pointer: Option<(f32, f32)>,
    pub rng: &'a mut Rng,
    pub home_x: f32,
    /// Quiet/focus/fullscreen: only calm tasks may start.
    pub calm_only: bool,
    pub movement_allowed: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Task {
    None,
    Walk { target: f32, run: bool, left: f32 },
    Sit { left: f32 },
    Sleep { min_left: f32 },
    Look { left: f32 },
    Play { left: f32 },
    WalkToWall { target: f32, left: f32 },
    Climb { left: f32 },
    Hang { left: f32 },
    Jump,
}

pub struct Runner {
    task: Task,
}

impl Default for Runner {
    fn default() -> Self {
        Self::new()
    }
}

impl Runner {
    pub fn new() -> Self {
        Self { task: Task::None }
    }

    pub fn is_busy(&self) -> bool {
        self.task != Task::None
    }

    pub fn is_asleep(&self) -> bool {
        matches!(self.task, Task::Sleep { .. })
    }

    pub fn cancel(&mut self) {
        self.task = Task::None;
    }

    /// Enter the sleeping task directly (user asked for a nap).
    pub fn force_sleep(&mut self, min_secs: f32) {
        self.task = Task::Sleep { min_left: min_secs };
    }

    /// Start `a`. Returns false if it is not possible right now (the caller may pick again).
    pub fn begin(&mut self, a: Action, e: &mut Env) -> bool {
        if self.task != Task::None && !matches!(a, Action::Wave | Action::Stretch | Action::Yawn | Action::LookAround) {
            return false;
        }
        let ground = e.body.mode == Mode::Ground;
        let m = e.metrics;
        match a {
            Action::Idle => true,
            Action::Wave => e.anim.play_gesture(Gesture::Wave).is_ok(),
            Action::Stretch => e.anim.play_gesture(Gesture::Stretch).is_ok(),
            Action::Yawn => e.anim.play_gesture(Gesture::Yawn).is_ok(),
            Action::LookAround => e.anim.play_gesture(Gesture::LookAround).is_ok(),
            Action::LookAtCursor => {
                self.task = Task::Look { left: e.rng.range(3.0, 6.0) };
                true
            }
            _ if e.calm_only && !matches!(a, Action::Sit | Action::Sleep) => false,
            Action::Sit => {
                if ground && e.anim.request(BaseState::Sit).is_ok() {
                    self.task = Task::Sit { left: e.rng.range(8.0, 25.0) };
                    true
                } else {
                    false
                }
            }
            Action::Sleep => {
                if ground && e.anim.request(BaseState::LieDown).is_ok() {
                    self.task = Task::Sleep { min_left: e.rng.range(45.0, 120.0) };
                    true
                } else {
                    false
                }
            }
            _ if !e.movement_allowed || !ground => false,
            Action::WalkAround | Action::Run | Action::ExploreEdge | Action::ReturnHome => {
                let Some(p) = e.body.standing_on.and_then(|id| e.world.platform(id)) else { return false };
                let hw = m.half_width() * 0.5;
                let (lo, hi) = (p.x0 + hw, p.x1 - hw);
                if hi <= lo {
                    return false;
                }
                let x = e.body.pos[0];
                let run = a == Action::Run;
                let target = match a {
                    Action::ReturnHome => e.home_x.clamp(lo, hi),
                    Action::ExploreEdge => if x - lo < hi - x { lo } else { hi },
                    _ => {
                        let dist = e.rng.range(0.8, if run { 4.0 } else { 2.5 }) * m.height;
                        let dir = if e.rng.f32() < 0.5 { -1.0 } else { 1.0 };
                        let mut t = (x + dir * dist).clamp(lo, hi);
                        if (t - x).abs() < m.height * 0.3 {
                            t = (x - dir * dist).clamp(lo, hi);
                        }
                        t
                    }
                };
                if (target - x).abs() < m.height * 0.2 {
                    return false;
                }
                let want = if run { BaseState::Run } else { BaseState::Walk };
                // Sitting or landing characters stand first; the next decision will walk.
                if e.anim.request(want).is_err() {
                    return false;
                }
                self.task = Task::Walk { target, run, left: 20.0 };
                true
            }
            Action::PlayWithCursor => {
                if e.pointer.is_none() || e.anim.request(BaseState::Play).is_err() {
                    return false;
                }
                self.task = Task::Play { left: e.rng.range(6.0, 10.0) };
                true
            }
            Action::Climb => {
                let x = e.body.pos[0];
                let y = e.body.pos[1];
                let wall = e.world.walls.iter().filter(|w| y <= w.y1 + 2.0 && y >= w.y0).min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()));
                let Some(w) = wall else { return false };
                let target = w.x + if w.x > x { -1.0 } else { 1.0 } * m.half_width() * 0.45;
                if (target - x).abs() > 6.0 * m.height || e.anim.request(BaseState::Walk).is_err() {
                    return false;
                }
                self.task = Task::WalkToWall { target, left: 15.0 };
                true
            }
            Action::JumpToWindow => {
                let from = e.body.pos;
                let mut best: Option<([f32; 2], f32)> = None;
                for p in e.world.platforms.iter().filter(|p| !p.is_floor && Some(p.id) != e.body.standing_on) {
                    let hw = m.half_width();
                    if p.x1 - p.x0 < 2.0 * hw {
                        continue;
                    }
                    let tx = from[0].clamp(p.x0 + hw, p.x1 - hw);
                    if let Some(v) = plan_jump(from, [tx, p.y], m) {
                        let d = (tx - from[0]).abs() + (p.y - from[1]).abs();
                        if best.map(|b| d < b.1).unwrap_or(true) {
                            best = Some((v, d));
                        }
                    }
                }
                let Some((v, _)) = best else { return false };
                e.body.facing = v[0].signum();
                e.anim.set_facing(v[0]);
                if e.anim.request(BaseState::JumpUp).is_err() {
                    return false;
                }
                e.body.start_jump(v);
                self.task = Task::Jump;
                true
            }
        }
    }

    pub fn walk_intent(&self, m: Metrics) -> Option<WalkIntent> {
        match self.task {
            Task::Walk { target, run, .. } => Some(WalkIntent { target_x: target, speed: if run { m.run_speed() } else { m.walk_speed() }, may_step_off: false }),
            Task::WalkToWall { target, .. } => Some(WalkIntent { target_x: target, speed: m.walk_speed(), may_step_off: false }),
            Task::Play { .. } => None,
            _ => None,
        }
    }

    /// Advance the task. `events` are the movement events from this frame.
    pub fn update(&mut self, dt: f32, e: &mut Env, events: &[MoveEvent], wake: bool) {
        let m = e.metrics;
        let t = std::mem::replace(&mut self.task, Task::None);
        self.task = match t {
            Task::None => Task::None,
            Task::Walk { target, run, left } => {
                let done = events.iter().any(|ev| matches!(ev, MoveEvent::ReachedTarget | MoveEvent::Blocked | MoveEvent::Airborne));
                let left = left - dt;
                if done || left <= 0.0 || e.body.mode != Mode::Ground {
                    let _ = e.anim.request(BaseState::Idle);
                    Task::None
                } else {
                    e.anim.set_facing(e.body.facing);
                    let speed = if run { m.run_speed() / m.run_speed() } else { m.walk_speed() / m.walk_speed() };
                    e.anim.set_locomotion_rate(speed);
                    Task::Walk { target, run, left }
                }
            }
            Task::Sit { left } => {
                if left - dt <= 0.0 || wake {
                    let _ = e.anim.request(BaseState::Idle);
                    Task::None
                } else {
                    Task::Sit { left: left - dt }
                }
            }
            Task::Sleep { min_left } => {
                if wake {
                    let _ = e.anim.request(BaseState::Idle);
                    let _ = e.anim.play_gesture(Gesture::Yawn);
                    Task::None
                } else {
                    Task::Sleep { min_left: (min_left - dt).max(0.0) }
                }
            }
            Task::Look { left } => {
                if let Some((px, py)) = e.pointer {
                    let dx = (px - e.body.pos[0]) / (m.height * 3.0);
                    let dy = (py - (e.body.pos[1] - m.height * 0.6)) / (m.height * 3.0);
                    e.anim.set_look(Some([dx, dy]));
                }
                if left - dt <= 0.0 || e.pointer.is_none() {
                    e.anim.set_look(None);
                    Task::None
                } else {
                    Task::Look { left: left - dt }
                }
            }
            Task::Play { left } => {
                // Hop towards the cursor, staying on the current platform.
                if let (Some((px, _)), Some(p)) = (e.pointer, e.body.standing_on.and_then(|id| e.world.platform(id))) {
                    let tx = px.clamp(p.x0 + m.half_width() * 0.5, p.x1 - m.half_width() * 0.5);
                    let dx = tx - e.body.pos[0];
                    if dx.abs() > m.height * 0.4 {
                        let step = (m.walk_speed() * 1.4 * dt).min(dx.abs()) * dx.signum();
                        e.body.pos[0] += step;
                        e.body.facing = dx.signum();
                    }
                }
                e.anim.set_look(e.pointer.map(|(px, py)| [(px - e.body.pos[0]) / (m.height * 3.0), (py - e.body.pos[1] + m.height * 0.6) / (m.height * 3.0)]));
                e.anim.set_facing(e.body.facing);
                if left - dt <= 0.0 || e.body.mode != Mode::Ground {
                    e.anim.set_look(None);
                    let _ = e.anim.request(BaseState::Idle);
                    Task::None
                } else {
                    Task::Play { left: left - dt }
                }
            }
            Task::WalkToWall { target, left } => {
                let arrived = events.iter().any(|ev| matches!(ev, MoveEvent::ReachedTarget | MoveEvent::Blocked));
                if arrived && e.body.start_climb(e.world, m) {
                    let _ = e.anim.request(BaseState::Climb);
                    e.anim.force(BaseState::Climb);
                    Task::Climb { left: 25.0 }
                } else if arrived || left - dt <= 0.0 || e.body.mode != Mode::Ground {
                    let _ = e.anim.request(BaseState::Idle);
                    Task::None
                } else {
                    e.anim.set_facing(e.body.facing);
                    Task::WalkToWall { target, left: left - dt }
                }
            }
            Task::Climb { left } => {
                e.anim.set_facing(e.body.facing);
                let top = events.contains(&MoveEvent::ReachedWallTop);
                let landed = events.iter().find_map(|ev| if let MoveEvent::Landed(id) = ev { Some(*id) } else { None });
                if let (true, Some(id)) = (top, landed) {
                    // Half the time grab the edge and hang for a moment instead of standing up.
                    if e.rng.f32() < 0.5 && e.body.start_hang(e.world, id, m) {
                        e.anim.force(BaseState::Hang);
                        return self.set(Task::Hang { left: e.rng.range(3.0, 6.0) });
                    }
                    let _ = e.anim.request(BaseState::Idle);
                    e.anim.force(BaseState::Idle);
                    Task::None
                } else if (top && landed.is_none()) || left - dt <= 0.0 || !matches!(e.body.mode, Mode::Climb { .. }) {
                    // Screen edge reached (or interrupted): let go and fall back down.
                    e.body.let_go();
                    Task::None
                } else {
                    Task::Climb { left: left - dt }
                }
            }
            Task::Hang { left } => {
                if e.body.mode != Mode::Hang {
                    Task::None
                } else if left - dt <= 0.0 {
                    if e.rng.f32() < 0.7 && e.body.climb_onto_hang(e.world).is_some() {
                        e.anim.force(BaseState::Idle);
                    } else {
                        e.body.let_go();
                    }
                    Task::None
                } else {
                    Task::Hang { left: left - dt }
                }
            }
            Task::Jump => {
                if events.iter().any(|ev| matches!(ev, MoveEvent::Landed(_))) {
                    Task::None
                } else {
                    Task::Jump
                }
            }
        };
    }

    fn set(&mut self, t: Task) {
        self.task = t;
    }
}

/// Keep the animation state consistent with what the body is physically doing.
pub fn sync_anim_with_body(anim: &mut AnimController, body: &Body, runner_busy: bool) {
    use BaseState::*;
    let cur = anim.state();
    match body.mode {
        Mode::Held => anim.force(Drag),
        Mode::Air => {
            // Anything that is not already in a flight state, plus a released drag, falls.
            if !matches!(cur, Fall | JumpUp) {
                anim.force(Fall);
            }
        }
        Mode::Climb { .. } => {
            if cur != Climb {
                anim.force(Climb);
            }
        }
        Mode::Hang => {
            if cur != Hang {
                anim.force(Hang);
            }
        }
        Mode::Ground => match cur {
            Fall | JumpUp => {
                let _ = anim.request(Land);
            }
            Drag => {
                if anim.request(Land).is_err() {
                    anim.force(Land);
                }
            }
            Climb | Hang => anim.force(Idle),
            Walk | Run | Play if !runner_busy => {
                let _ = anim.request(Idle);
            }
            _ => {}
        },
    }
}
