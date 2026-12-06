//! Movement physics against a normalized desktop. Pure geometry, no platform code.
//!
//! The body is the character's feet-centre point in virtual-screen pixels (y down).
//! Surfaces: floors (bottom of each monitor work area) and window top edges.
//! Walls: monitor sides and window sides, which can be climbed.

use mochi_desktop::{Monitor, Rect, WindowInfo, WindowState};

pub type SurfaceId = u64;
const FLOOR_BASE: u64 = 1 << 62;

#[derive(Debug, Clone, PartialEq)]
pub struct Platform {
    pub id: SurfaceId,
    pub y: f32,
    pub x0: f32,
    pub x1: f32,
    pub is_floor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Wall is the left edge of an object; the character clings on its left.
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    pub x: f32,
    pub y0: f32,
    pub y1: f32,
    pub side: Side,
    /// Window whose top the wall leads to; `None` for screen edges.
    pub top_of: Option<SurfaceId>,
}

#[derive(Debug, Clone, Default)]
pub struct World {
    pub monitors: Vec<Rect>,
    pub platforms: Vec<Platform>,
    pub walls: Vec<Wall>,
}

const MIN_PLATFORM_W: i32 = 120;

impl World {
    /// Build the world from monitors and (optionally) other windows. With no
    /// window information (Wayland, awareness disabled) only screen floors and walls exist.
    pub fn build(monitors: &[Monitor], windows: &[WindowInfo]) -> World {
        let mut w = World::default();
        for (i, m) in monitors.iter().enumerate() {
            w.monitors.push(m.bounds);
            let floor_y = m.work_area.bottom() as f32;
            w.platforms.push(Platform { id: FLOOR_BASE + i as u64, y: floor_y, x0: m.bounds.x as f32, x1: m.bounds.right() as f32, is_floor: true });
            w.walls.push(Wall { x: m.bounds.x as f32, y0: m.work_area.y as f32, y1: floor_y, side: Side::Left, top_of: None });
            w.walls.push(Wall { x: m.bounds.right() as f32, y0: m.work_area.y as f32, y1: floor_y, side: Side::Right, top_of: None });
        }
        for win in windows {
            if !matches!(win.state, WindowState::Normal) {
                continue; // maximized/fullscreen windows have no usable top edge, minimized are invisible
            }
            let b = win.bounds;
            let Some(mon) = monitors.iter().find(|m| m.bounds.contains(b.x + b.w / 2, b.y.max(m.bounds.y))) else { continue };
            if b.w < MIN_PLATFORM_W || b.y < mon.work_area.y + 40 || b.y >= mon.work_area.bottom() - 30 {
                continue;
            }
            w.platforms.push(Platform { id: win.id, y: b.y as f32, x0: b.x as f32, x1: b.right() as f32, is_floor: false });
            let bottom = (b.bottom().min(mon.work_area.bottom())) as f32;
            w.walls.push(Wall { x: b.x as f32, y0: b.y as f32, y1: bottom, side: Side::Left, top_of: Some(win.id) });
            w.walls.push(Wall { x: b.right() as f32, y0: b.y as f32, y1: bottom, side: Side::Right, top_of: Some(win.id) });
        }
        w
    }

    pub fn platform(&self, id: SurfaceId) -> Option<&Platform> {
        self.platforms.iter().find(|p| p.id == id)
    }

    /// Union of monitor bounds as an enclosing rectangle (for coarse clamping).
    pub fn extent(&self) -> Option<Rect> {
        let first = *self.monitors.first()?;
        Some(self.monitors.iter().fold(first, |a, m| {
            let x = a.x.min(m.x);
            let y = a.y.min(m.y);
            Rect::new(x, y, a.right().max(m.right()) - x, a.bottom().max(m.bottom()) - y)
        }))
    }

    pub fn is_on_screen(&self, x: f32, y: f32) -> bool {
        self.monitors.iter().any(|m| m.contains(x as i32, (y - 1.0) as i32))
    }

    /// Nearest point that lies on some monitor, used to rescue a stranded character.
    pub fn nearest_on_screen(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.monitors
            .iter()
            .map(|m| {
                let cx = x.clamp(m.x as f32 + 1.0, m.right() as f32 - 1.0);
                let cy = y.clamp(m.y as f32 + 1.0, m.bottom() as f32 - 1.0);
                ((cx - x).powi(2) + (cy - y).powi(2), (cx, cy))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)
    }

    /// Highest floor under `x` (used as the safe fallback).
    pub fn floor_at(&self, x: f32) -> Option<&Platform> {
        self.platforms.iter().filter(|p| p.is_floor && x >= p.x0 && x <= p.x1).max_by(|a, b| a.y.total_cmp(&b.y))
    }
}

/// Scale-dependent constants derived from the on-screen character height.
#[derive(Debug, Clone, Copy)]
pub struct Metrics {
    pub height: f32,
}

impl Metrics {
    pub fn gravity(&self) -> f32 {
        14.0 * self.height
    }
    pub fn walk_speed(&self) -> f32 {
        0.9 * self.height
    }
    pub fn run_speed(&self) -> f32 {
        2.5 * self.height
    }
    pub fn climb_speed(&self) -> f32 {
        0.55 * self.height
    }
    pub fn half_width(&self) -> f32 {
        0.3 * self.height
    }
    pub fn hang_drop(&self) -> f32 {
        0.55 * self.height
    }
    pub fn max_jump_height(&self) -> f32 {
        2.2 * self.height
    }
    pub fn max_fall_speed(&self) -> f32 {
        30.0 * self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Ground,
    Air,
    Climb { wall: usize },
    Hang,
    Held,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MoveEvent {
    Landed(SurfaceId),
    Airborne,
    ReachedWallTop,
    ReachedTarget,
    /// Walk stopped at a platform edge instead of stepping off.
    Blocked,
    /// The character was stranded off-screen and placed back.
    Rescued,
}

#[derive(Debug, Clone)]
pub struct Body {
    pub pos: [f32; 2],
    pub vel: [f32; 2],
    pub mode: Mode,
    pub standing_on: Option<SurfaceId>,
    /// Left edge of the supporting platform last frame, to carry the body with moving windows.
    anchor_x0: f32,
    hang_on: Option<SurfaceId>,
    climb_wall: Option<Wall>,
    pub facing: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct WalkIntent {
    pub target_x: f32,
    pub speed: f32,
    /// If true the character may walk off a platform edge (and fall).
    pub may_step_off: bool,
}

impl Body {
    pub fn new(x: f32, y: f32) -> Self {
        Self { pos: [x, y], vel: [0.0; 2], mode: Mode::Air, standing_on: None, anchor_x0: 0.0, hang_on: None, climb_wall: None, facing: 1.0 }
    }

    pub fn is_grounded(&self) -> bool {
        self.mode == Mode::Ground
    }

    pub fn hold(&mut self, x: f32, y: f32) {
        self.pos = [x, y];
        self.vel = [0.0; 2];
        self.mode = Mode::Held;
        self.standing_on = None;
        self.climb_wall = None;
        self.hang_on = None;
    }

    pub fn release(&mut self, vel: [f32; 2]) {
        if self.mode == Mode::Held {
            self.vel = vel;
            self.mode = Mode::Air;
        }
    }

    pub fn start_jump(&mut self, vel: [f32; 2]) {
        if self.mode == Mode::Ground || matches!(self.mode, Mode::Climb { .. } | Mode::Hang) {
            self.vel = vel;
            self.mode = Mode::Air;
            self.standing_on = None;
            self.hang_on = None;
            self.climb_wall = None;
        }
    }

    /// Begin climbing the wall nearest to the body (within reach). Returns false if none.
    pub fn start_climb(&mut self, world: &World, m: Metrics) -> bool {
        if self.mode != Mode::Ground {
            return false;
        }
        let reach = m.half_width() * 1.2;
        let best = world
            .walls
            .iter()
            .enumerate()
            .filter(|(_, w)| self.pos[1] <= w.y1 + 2.0 && self.pos[1] >= w.y0 && (w.x - self.pos[0]).abs() <= reach)
            .min_by(|a, b| (a.1.x - self.pos[0]).abs().total_cmp(&(b.1.x - self.pos[0]).abs()));
        let Some((idx, wall)) = best else { return false };
        // Cling on the outside of the wall.
        let off = m.half_width() * 0.45;
        self.pos[0] = match wall.side {
            Side::Left => wall.x - off,
            Side::Right => wall.x + off,
        };
        self.facing = if wall.side == Side::Left { 1.0 } else { -1.0 };
        self.mode = Mode::Climb { wall: idx };
        self.climb_wall = Some(wall.clone());
        self.vel = [0.0; 2];
        self.standing_on = None;
        true
    }

    /// Grab the top edge of the platform above (hang by the hands). Only window edges, not floors.
    pub fn start_hang(&mut self, world: &World, id: SurfaceId, m: Metrics) -> bool {
        let Some(p) = world.platform(id) else { return false };
        if p.is_floor || !matches!(self.mode, Mode::Climb { .. } | Mode::Air | Mode::Ground) {
            return false;
        }
        self.pos[0] = self.pos[0].clamp(p.x0 + m.half_width(), p.x1 - m.half_width());
        self.pos[1] = p.y + m.hang_drop();
        self.vel = [0.0; 2];
        self.mode = Mode::Hang;
        self.hang_on = Some(id);
        self.standing_on = None;
        self.climb_wall = None;
        true
    }

    /// Pull up from hanging onto the platform.
    pub fn climb_onto_hang(&mut self, world: &World) -> Option<MoveEvent> {
        let id = self.hang_on?;
        let p = world.platform(id)?;
        self.pos[1] = p.y;
        self.standing_on = Some(id);
        self.anchor_x0 = p.x0;
        self.hang_on = None;
        self.mode = Mode::Ground;
        Some(MoveEvent::Landed(id))
    }

    pub fn let_go(&mut self) {
        if matches!(self.mode, Mode::Hang | Mode::Climb { .. }) {
            self.mode = Mode::Air;
            self.hang_on = None;
            self.climb_wall = None;
            self.vel = [0.0; 2];
        }
    }

    pub fn update(&mut self, dt: f32, world: &World, m: Metrics, walk: Option<WalkIntent>) -> Vec<MoveEvent> {
        let dt = dt.clamp(0.0, 0.05);
        let mut ev = Vec::new();
        match self.mode {
            Mode::Held => {}
            Mode::Ground => self.update_ground(dt, world, m, walk, &mut ev),
            Mode::Air => self.update_air(dt, world, m, &mut ev),
            Mode::Climb { .. } => self.update_climb(dt, world, m, &mut ev),
            Mode::Hang => self.update_hang(world, m, &mut ev),
        }
        if self.mode != Mode::Held {
            self.keep_visible(world, &mut ev);
        }
        ev
    }

    fn update_ground(&mut self, dt: f32, world: &World, m: Metrics, walk: Option<WalkIntent>, ev: &mut Vec<MoveEvent>) {
        let Some(mut p) = self.standing_on.and_then(|id| world.platform(id)).cloned() else {
            // Support vanished (window closed/minimized): fall.
            self.mode = Mode::Air;
            self.standing_on = None;
            ev.push(MoveEvent::Airborne);
            return;
        };
        // Carry along with a moving window.
        self.pos[0] += p.x0 - self.anchor_x0;
        self.anchor_x0 = p.x0;
        self.pos[1] = p.y;
        // A window may have moved out from under the character.
        if self.pos[0] < p.x0 - 1.0 || self.pos[0] > p.x1 + 1.0 {
            self.mode = Mode::Air;
            self.standing_on = None;
            ev.push(MoveEvent::Airborne);
            return;
        }
        if let Some(w) = walk {
            let dx = w.target_x - self.pos[0];
            if dx.abs() < 2.0 {
                ev.push(MoveEvent::ReachedTarget);
            } else {
                let step = (w.speed * dt).min(dx.abs()) * dx.signum();
                self.facing = dx.signum();
                let nx = self.pos[0] + step;
                let hw = m.half_width() * 0.4;
                if nx < p.x0 + hw * 0.0 - 0.0 || nx > p.x1 {
                    // Edge: continue onto an adjoining platform at the same height, or stop/step off.
                    if let Some(next) = world.platforms.iter().find(|q| q.id != p.id && (q.y - p.y).abs() < 4.0 && nx >= q.x0 && nx <= q.x1) {
                        self.standing_on = Some(next.id);
                        self.anchor_x0 = next.x0;
                        self.pos = [nx, next.y];
                        p = next.clone();
                    } else if w.may_step_off {
                        self.pos[0] = nx;
                        self.mode = Mode::Air;
                        self.standing_on = None;
                        self.vel = [step / dt.max(1e-3), 0.0];
                        ev.push(MoveEvent::Airborne);
                        return;
                    } else {
                        self.pos[0] = nx.clamp(p.x0, p.x1);
                        ev.push(MoveEvent::Blocked);
                    }
                } else {
                    self.pos[0] = nx;
                }
            }
        }
        self.pos[1] = p.y;
    }

    fn update_air(&mut self, dt: f32, world: &World, m: Metrics, ev: &mut Vec<MoveEvent>) {
        let prev_y = self.pos[1];
        self.vel[1] = (self.vel[1] + m.gravity() * dt).min(m.max_fall_speed());
        self.pos[0] += self.vel[0] * dt;
        self.pos[1] += self.vel[1] * dt;
        if self.vel[1] >= 0.0 {
            let landing = world
                .platforms
                .iter()
                .filter(|p| self.pos[0] >= p.x0 && self.pos[0] <= p.x1 && prev_y <= p.y + 0.5 && self.pos[1] >= p.y)
                .min_by(|a, b| a.y.total_cmp(&b.y));
            if let Some(p) = landing {
                self.pos[1] = p.y;
                self.vel = [0.0; 2];
                self.mode = Mode::Ground;
                self.standing_on = Some(p.id);
                self.anchor_x0 = p.x0;
                ev.push(MoveEvent::Landed(p.id));
            }
        }
    }

    fn update_climb(&mut self, dt: f32, world: &World, m: Metrics, ev: &mut Vec<MoveEvent>) {
        let Some(wall) = self.climb_wall.clone() else {
            self.mode = Mode::Air;
            return;
        };
        // Window walls follow their window; if the window is gone, let go.
        let live = match wall.top_of {
            Some(id) => world.platform(id).is_some(),
            None => true,
        };
        if !live {
            self.let_go();
            ev.push(MoveEvent::Airborne);
            return;
        }
        self.pos[1] -= m.climb_speed() * dt;
        if let Some(id) = wall.top_of {
            if let Some(p) = world.platform(id) {
                let off = m.half_width() * 0.45;
                self.pos[0] = match wall.side {
                    Side::Left => p.x0 - off,
                    Side::Right => p.x1 + off,
                };
            }
        }
        if self.pos[1] <= wall.y0 {
            match wall.top_of.and_then(|id| world.platform(id).cloned()) {
                Some(p) => {
                    // Step over the edge onto the top of the window.
                    self.pos = [if wall.side == Side::Left { p.x0 + m.half_width() * 0.5 } else { p.x1 - m.half_width() * 0.5 }, p.y];
                    self.mode = Mode::Ground;
                    self.standing_on = Some(p.id);
                    self.anchor_x0 = p.x0;
                    self.climb_wall = None;
                    ev.push(MoveEvent::ReachedWallTop);
                    ev.push(MoveEvent::Landed(p.id));
                }
                None => {
                    self.pos[1] = wall.y0;
                    ev.push(MoveEvent::ReachedWallTop);
                }
            }
        }
    }

    fn update_hang(&mut self, world: &World, m: Metrics, ev: &mut Vec<MoveEvent>) {
        match self.hang_on.and_then(|id| world.platform(id)) {
            Some(p) => {
                self.pos[1] = p.y + m.hang_drop();
                self.pos[0] = self.pos[0].clamp(p.x0, p.x1);
            }
            None => {
                self.let_go();
                ev.push(MoveEvent::Airborne);
            }
        }
    }

    /// Guarantee the character never disappears: if its feet are on no monitor, put it back.
    fn keep_visible(&mut self, world: &World, ev: &mut Vec<MoveEvent>) {
        if world.monitors.is_empty() {
            return;
        }
        let strayed_below = world.extent().map(|e| self.pos[1] > e.bottom() as f32 + 50.0).unwrap_or(false);
        if world.is_on_screen(self.pos[0], self.pos[1]) && !strayed_below {
            return;
        }
        if let Some((x, y)) = world.nearest_on_screen(self.pos[0], self.pos[1]) {
            match world.floor_at(x) {
                Some(f) => {
                    self.pos = [x, f.y];
                    self.mode = Mode::Ground;
                    self.standing_on = Some(f.id);
                    self.anchor_x0 = f.x0;
                }
                None => {
                    self.pos = [x, y];
                    self.mode = Mode::Air;
                }
            }
            self.vel = [0.0; 2];
            self.hang_on = None;
            self.climb_wall = None;
            ev.push(MoveEvent::Rescued);
        }
    }
}

/// Ballistic launch velocity from `from` to land on `target` (feet at the platform top), or
/// `None` if the jump is too high or too far for the character's abilities. Among feasible
/// flight times it picks the flattest arc, which looks the most natural.
pub fn plan_jump(from: [f32; 2], target: [f32; 2], m: Metrics) -> Option<[f32; 2]> {
    let g = m.gravity();
    let dx = target[0] - from[0];
    let dy = target[1] - from[1];
    if dx.abs() > 5.0 * m.height {
        return None;
    }
    let max_vx = 6.0 * m.height;
    let mut best: Option<(f32, [f32; 2])> = None;
    for i in 0..30 {
        let t = 0.2 + i as f32 * 0.05;
        let vy = (dy - 0.5 * g * t * t) / t;
        let vx = dx / t;
        // Must arrive while descending (or at the apex) so the landing check can trigger.
        if vy + g * t < 0.8 * m.height || vx.abs() > max_vx {
            continue;
        }
        let apex = if vy < 0.0 { vy * vy / (2.0 * g) } else { 0.0 };
        if apex > m.max_jump_height() {
            continue;
        }
        if best.map(|(a, _)| apex < a).unwrap_or(true) {
            best = Some((apex, [vx, vy]));
        }
    }
    best.map(|(_, v)| v)
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: Metrics = Metrics { height: 150.0 };

    fn mon(x: i32, w: i32) -> Monitor {
        Monitor { id: 0, bounds: Rect::new(x, 0, w, 1080), work_area: Rect::new(x, 0, w, 1040), scale: 1.0, primary: x == 0 }
    }

    fn win(id: u64, r: Rect) -> WindowInfo {
        WindowInfo { id, bounds: r, state: WindowState::Normal, is_active: false, title: None }
    }

    fn step(b: &mut Body, w: &World, secs: f32, walk: Option<WalkIntent>) -> Vec<MoveEvent> {
        let mut all = Vec::new();
        for _ in 0..(secs * 120.0) as usize {
            all.extend(b.update(1.0 / 120.0, w, M, walk));
        }
        all
    }

    #[test]
    fn falls_and_lands_on_the_floor() {
        let w = World::build(&[mon(0, 1920)], &[]);
        let mut b = Body::new(500.0, 100.0);
        let ev = step(&mut b, &w, 2.0, None);
        assert!(ev.iter().any(|e| matches!(e, MoveEvent::Landed(_))));
        assert_eq!(b.pos[1], 1040.0);
        assert!(b.is_grounded());
    }

    #[test]
    fn lands_on_window_top_and_falls_when_it_closes() {
        let windows = [win(7, Rect::new(300, 500, 600, 400))];
        let w = World::build(&[mon(0, 1920)], &windows);
        let mut b = Body::new(500.0, 300.0);
        step(&mut b, &w, 1.0, None);
        assert_eq!(b.standing_on, Some(7));
        assert_eq!(b.pos[1], 500.0);
        let w2 = World::build(&[mon(0, 1920)], &[]);
        let ev = step(&mut b, &w2, 2.0, None);
        assert!(ev.contains(&MoveEvent::Airborne));
        assert_eq!(b.pos[1], 1040.0);
    }

    #[test]
    fn is_carried_when_the_window_moves() {
        let mut b = Body::new(500.0, 300.0);
        let w = World::build(&[mon(0, 1920)], &[win(7, Rect::new(300, 500, 600, 400))]);
        step(&mut b, &w, 1.0, None);
        let moved = World::build(&[mon(0, 1920)], &[win(7, Rect::new(400, 450, 600, 400))]);
        step(&mut b, &moved, 0.1, None);
        assert_eq!(b.standing_on, Some(7));
        assert!((b.pos[0] - 600.0).abs() < 1.0, "x={}", b.pos[0]);
        assert_eq!(b.pos[1], 450.0);
    }

    #[test]
    fn dragged_out_from_under_falls() {
        let mut b = Body::new(500.0, 300.0);
        let w = World::build(&[mon(0, 1920)], &[win(7, Rect::new(300, 500, 600, 400))]);
        step(&mut b, &w, 1.0, None);
        let gone_right = World::build(&[mon(0, 1920)], &[win(7, Rect::new(1200, 500, 600, 400))]);
        // anchor carries x by +900 which is within the window so she stays; move window so she's out instead.
        let away = World::build(&[mon(0, 1920)], &[win(7, Rect::new(300, 500, 100, 400))]);
        let _ = gone_right;
        step(&mut b, &away, 1.0, None);
        assert!(b.pos[1] > 500.0 || b.standing_on != Some(7));
    }

    #[test]
    fn walk_stops_at_edge_unless_allowed_to_step_off() {
        let w = World::build(&[mon(0, 1920)], &[win(7, Rect::new(300, 500, 400, 400))]);
        let mut b = Body::new(500.0, 300.0);
        step(&mut b, &w, 1.0, None);
        let ev = step(&mut b, &w, 3.0, Some(WalkIntent { target_x: 900.0, speed: 135.0, may_step_off: false }));
        assert!(ev.contains(&MoveEvent::Blocked));
        assert_eq!(b.standing_on, Some(7));
        assert!(b.pos[0] <= 700.0);
        let ev = step(&mut b, &w, 3.0, Some(WalkIntent { target_x: 900.0, speed: 135.0, may_step_off: true }));
        assert!(ev.contains(&MoveEvent::Airborne));
        assert!(ev.iter().any(|e| matches!(e, MoveEvent::Landed(id) if *id != 7)));
    }

    #[test]
    fn walks_across_adjacent_monitors() {
        let w = World::build(&[mon(0, 1920), mon(1920, 1920)], &[]);
        let mut b = Body::new(1800.0, 100.0);
        step(&mut b, &w, 1.0, None);
        let ev = step(&mut b, &w, 4.0, Some(WalkIntent { target_x: 2200.0, speed: 135.0, may_step_off: false }));
        assert!(ev.contains(&MoveEvent::ReachedTarget), "{ev:?} pos={:?}", b.pos);
        assert!(b.pos[0] > 1920.0);
    }

    #[test]
    fn climbs_window_wall_and_stands_on_top() {
        let w = World::build(&[mon(0, 1920)], &[win(7, Rect::new(600, 400, 500, 640))]);
        let mut b = Body::new(560.0, 1040.0);
        b.mode = Mode::Ground;
        b.standing_on = Some(FLOOR_BASE);
        assert!(b.start_climb(&w, M));
        let ev = step(&mut b, &w, 12.0, None);
        assert!(ev.contains(&MoveEvent::ReachedWallTop));
        assert_eq!(b.standing_on, Some(7));
        assert_eq!(b.pos[1], 400.0);
    }

    #[test]
    fn hang_from_edge_then_pull_up_or_drop() {
        let w = World::build(&[mon(0, 1920)], &[win(7, Rect::new(600, 400, 500, 640))]);
        let mut b = Body::new(800.0, 400.0);
        b.mode = Mode::Ground;
        assert!(b.start_hang(&w, 7, M));
        step(&mut b, &w, 0.5, None);
        assert_eq!(b.pos[1], 400.0 + M.hang_drop());
        assert!(b.climb_onto_hang(&w).is_some());
        assert_eq!(b.pos[1], 400.0);
        assert!(b.start_hang(&w, 7, M));
        b.let_go();
        step(&mut b, &w, 2.0, None);
        assert_eq!(b.pos[1], 1040.0);
        assert!(!b.start_hang(&w, FLOOR_BASE, M), "floors cannot be hung from");
    }

    #[test]
    fn window_closing_while_hanging_drops() {
        let w = World::build(&[mon(0, 1920)], &[win(7, Rect::new(600, 400, 500, 640))]);
        let mut b = Body::new(800.0, 400.0);
        b.mode = Mode::Ground;
        b.start_hang(&w, 7, M);
        let empty = World::build(&[mon(0, 1920)], &[]);
        let ev = step(&mut b, &empty, 2.0, None);
        assert!(ev.contains(&MoveEvent::Airborne));
        assert_eq!(b.pos[1], 1040.0);
    }

    #[test]
    fn jump_planning_reaches_target_and_rejects_impossible() {
        let w = World::build(&[mon(0, 1920)], &[win(7, Rect::new(700, 800, 400, 240))]);
        let from = [500.0, 1040.0];
        let v = plan_jump(from, [800.0, 800.0], M).expect("reachable");
        let mut b = Body::new(from[0], from[1]);
        b.mode = Mode::Ground;
        b.standing_on = Some(FLOOR_BASE);
        b.start_jump(v);
        let ev = step(&mut b, &w, 3.0, None);
        assert!(ev.contains(&MoveEvent::Landed(7)), "{ev:?} pos={:?}", b.pos);
        assert!(plan_jump(from, [800.0, 100.0], M).is_none(), "too high");
        assert!(plan_jump(from, [5000.0, 1040.0], M).is_none(), "too far");
    }

    #[test]
    fn drag_and_throw_stays_on_screen() {
        let w = World::build(&[mon(0, 1920)], &[]);
        let mut b = Body::new(500.0, 500.0);
        b.hold(900.0, 300.0);
        step(&mut b, &w, 0.2, None);
        assert_eq!(b.pos, [900.0, 300.0], "held body must not move on its own");
        b.release([4000.0, -500.0]);
        step(&mut b, &w, 5.0, None);
        assert!(w.is_on_screen(b.pos[0], b.pos[1]), "pos={:?}", b.pos);
        assert!(b.is_grounded());
    }

    #[test]
    fn stranded_character_is_rescued_after_monitor_removed() {
        let two = World::build(&[mon(0, 1920), mon(1920, 1920)], &[]);
        let mut b = Body::new(3000.0, 100.0);
        step(&mut b, &two, 1.0, None);
        assert!(b.pos[0] > 1920.0);
        let one = World::build(&[mon(0, 1920)], &[]);
        let ev = step(&mut b, &one, 0.1, None);
        assert!(ev.contains(&MoveEvent::Rescued));
        assert!(one.is_on_screen(b.pos[0], b.pos[1]));
        assert!(b.is_grounded());
    }

    #[test]
    fn maximized_minimized_and_tiny_windows_are_not_platforms() {
        let mut max = win(1, Rect::new(0, 0, 1920, 1040));
        max.state = WindowState::Maximized;
        let mut min = win(2, Rect::new(300, 500, 600, 300));
        min.state = WindowState::Minimized;
        let tiny = win(3, Rect::new(300, 500, 50, 300));
        let top = win(4, Rect::new(300, 5, 600, 300));
        let w = World::build(&[mon(0, 1920)], &[max, min, tiny, top]);
        assert_eq!(w.platforms.len(), 1, "only the floor should remain");
    }
}
