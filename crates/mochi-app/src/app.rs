//! The application: windows, input, the tick loop and all wiring between crates.

use crate::bench::Bench;
use crate::present::{self, Presenter};
use crate::runner::{sync_anim_with_body, Env, Runner};
use crate::text::{draw_bubble, draw_menu, MenuItem, MenuLayout, TextRenderer};
use crate::Cli;
use mochi_anim::{AnimController, BaseState, Expression, Gesture};
use mochi_behavior::memory::{Interaction, Memory};
use mochi_behavior::{BehaviorEngine, Context, Posture};
use mochi_character::generate::Rng;
use mochi_character::presets::presets;
use mochi_character::store::CharacterStore;
use mochi_character::CharacterDef;
use mochi_core::config::{Backend, Config, DisplayMode};
use mochi_core::paths::AppPaths;
use mochi_core::perf::{self, PerfInputs, PerfState};
use mochi_core::privacy::window_access;
use mochi_core::world::{Body, Metrics, MoveEvent, World};
use mochi_desktop::{create_adapter, detect_environment, DesktopAdapter, Environment, Monitor, Rect, WindowEvent, WindowState, WindowTracker};
use mochi_render::{hit_test, Renderer, View};
use mochi_utils::clock::{format_time, hour_f32, in_hour_range};
use mochi_utils::notify::{BreakReminder, FocusSession, NotificationCenter, NotifyConfig};
use mochi_utils::pomodoro::{Pomodoro, PomodoroConfig};
use mochi_utils::reminders::Reminders;
use mochi_utils::UtilityEvent;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, WindowEvent as WinEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId, WindowLevel};

/// Window size in character units (the character is 100 units tall).
const WIN_W_UNITS: f32 = 190.0;
const WIN_H_UNITS: f32 = 205.0;
const GROUND_MARGIN_UNITS: f32 = 6.0;
const CLICK_SLOP_PX: f32 = 6.0;
const MAX_COMPANIONS: usize = 8;
/// Pose changes below this are invisible (a fraction of a pixel); skipping them keeps idle breathing cheap.
const CHANGE_EPS: f32 = 5e-3;
const HIT_ALPHA: u8 = 8;
const STRICT_HIT_ALPHA: u8 = 128;
/// Gesture and bubble reactions to desktop events are rate limited.
const REACTION_COOLDOWN_SECS: f32 = 20.0;

pub fn print_capabilities() {
    let env = detect_environment();
    let adapter = create_adapter(env);
    println!("environment: {:?}", adapter.environment());
    for line in adapter.capabilities().describe() {
        println!("  {line}");
    }
}

pub fn cli_remind(paths: &AppPaths, args: &[String]) {
    let Some(minutes) = args.first().and_then(|m| m.parse::<f32>().ok()).filter(|m| *m > 0.0 && *m < 60.0 * 24.0 * 30.0) else {
        eprintln!("usage: mochi remind <minutes> <text...>");
        return;
    };
    let text = args[1..].join(" ");
    let mut r = std::fs::read_to_string(paths.reminders_file()).ok().and_then(|s| Reminders::from_json(&s)).unwrap_or_default();
    match r.add(&text, now_unix() + (minutes * 60.0) as i64, None) {
        Ok(id) => {
            if let Some(dir) = paths.reminders_file().parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            match std::fs::write(paths.reminders_file(), r.to_json()) {
                Ok(()) => println!("reminder #{id} set for {minutes} min from now"),
                Err(e) => eprintln!("could not save reminder: {e}"),
            }
        }
        Err(e) => eprintln!("reminder rejected: {e}"),
    }
}

fn now_unix() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn utc_offset() -> i32 {
    use chrono::Offset;
    chrono::Local::now().offset().fix().local_minus_utc()
}

struct Drag {
    grab_offset: [f32; 2],
    start_pointer: [f32; 2],
    moved: bool,
    samples: Vec<(f32, [f32; 2])>,
}

struct MenuState {
    layout: MenuLayout,
    items: Vec<MenuItem>,
    hover: Option<usize>,
}

struct Instance {
    def: CharacterDef,
    window: Rc<Window>,
    presenter: Box<dyn Presenter>,
    pm: Pixmap,
    renderer: Renderer,
    anim: AnimController,
    body: Body,
    runner: Runner,
    behavior: BehaviorEngine,
    rng: Rng,
    /// Pixels per character unit.
    unit: f32,
    next_decision: f32,
    last_interaction: f32,
    home_x: f32,
    cursor_local: [f32; 2],
    drag: Option<Drag>,
    pressed_on_character: bool,
    bubble: Option<(String, f32)>,
    menu: Option<MenuState>,
    last_sig: Vec<f32>,
    force_redraw: bool,
    last_pos: Option<(i32, i32)>,
    hittest: bool,
    hover: bool,
    wake_requested: bool,
    frame: Option<mochi_anim::Frame>,
    expr_timer: f32,
}

impl Instance {
    fn height_px(&self) -> f32 {
        self.unit * 100.0
    }
    fn metrics(&self) -> Metrics {
        Metrics { height: self.height_px() }
    }
    fn win_size(&self) -> (f32, f32) {
        (WIN_W_UNITS * self.unit, WIN_H_UNITS * self.unit)
    }
    /// Top-left of the window for the current body position.
    fn window_origin(&self) -> (i32, i32) {
        let (w, h) = self.win_size();
        ((self.body.pos[0] - w / 2.0).round() as i32, (self.body.pos[1] - (h - GROUND_MARGIN_UNITS * self.unit)).round() as i32)
    }
    fn posture(&self) -> Posture {
        match self.anim.state() {
            BaseState::Sit => Posture::Sitting,
            BaseState::Sleep | BaseState::LieDown => Posture::Sleeping,
            _ => Posture::Standing,
        }
    }
    fn say(&mut self, text: &str) {
        let secs = 5.0 + text.chars().count() as f32 * 0.06;
        self.bubble = Some((text.to_string(), secs.min(14.0)));
        self.force_redraw = true;
    }
}

struct App {
    cli: Cli,
    paths: AppPaths,
    cfg: Config,
    cfg_mtime: Option<std::time::SystemTime>,
    adapter: Box<dyn DesktopAdapter>,
    env: Environment,
    can_position: bool,
    have_pointer: bool,
    world: World,
    tracker: WindowTracker,
    tr: TextRenderer,
    insts: Vec<Instance>,
    started: Instant,
    last_tick: Instant,
    next_tick: Instant,
    app_time: f32,
    world_refresh_in: f32,
    util_accum: f32,
    reminders_check_in: f32,
    fullscreen_app: bool,
    pointer: Option<(f32, f32)>,
    perf_state: PerfState,
    last_reaction: f32,
    hidden_until: Option<f32>,
    pomodoro: Pomodoro,
    focus: FocusSession,
    break_rem: BreakReminder,
    notifier: NotificationCenter,
    reminders: Reminders,
    store: CharacterStore,
    bench: Bench,
    bench_started: bool,
    screenshot_done: bool,
    plugins: crate::plugins::PluginHost,
    pending: Vec<Pending>,
    quit: bool,
}

impl App {
    fn pending_push(&mut self, p: Pending) {
        self.pending.push(p);
    }
}

pub fn run(paths: AppPaths, cli: Cli) -> Result<(), String> {
    let t0 = Instant::now();
    let mut cfg = Config::load_or_default(&paths.config_file());
    if let Some(a) = cli.activity {
        cfg.general.activity_level = a;
    }
    let env = detect_environment();

    let mut builder = EventLoop::builder();
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use winit::platform::x11::EventLoopBuilderExtX11;
        let force_x11 = match cfg.general.backend {
            Backend::X11 => true,
            Backend::Wayland => false,
            // XWayland supports absolute window positioning; native Wayland does not.
            Backend::Auto => matches!(env, Environment::X11 | Environment::Wayland { xwayland: true }),
        };
        if force_x11 {
            builder.with_x11();
        }
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    let _ = Backend::Auto;
    let event_loop = builder.build().map_err(|e| format!("cannot start the event loop (is a display available?): {e}"))?;

    let adapter = create_adapter(env);
    let caps = adapter.capabilities().clone();
    for line in caps.describe() {
        log::info!("{line}");
    }
    let can_position = caps.window_positioning.is_usable();
    if !can_position {
        eprintln!("mochi: this desktop does not let applications position their own windows; the companion will stay in place. Run `mochi capabilities` for details.");
    }
    let store = CharacterStore::new(paths.characters_dir());
    let pc = &cfg.productivity;
    let pomodoro = Pomodoro::new(PomodoroConfig { work_min: pc.pomodoro_work_min, short_break_min: pc.pomodoro_short_min, long_break_min: pc.pomodoro_long_min, ..PomodoroConfig::default() });
    let reminders = std::fs::read_to_string(paths.reminders_file()).ok().and_then(|s| Reminders::from_json(&s)).unwrap_or_default();
    let notifier = NotificationCenter::new(NotifyConfig {
        enabled: cfg.privacy.notifications,
        quiet_hours_enabled: cfg.quiet.enabled,
        quiet_start_hour: cfg.quiet.start_hour,
        quiet_end_hour: cfg.quiet.end_hour,
        ..NotifyConfig::default()
    });
    let now = Instant::now();
    let hidden_until = (cfg.general.display_mode == DisplayMode::TemporarilyHidden).then_some(30.0 * 60.0);
    let mut app = App {
        cli,
        cfg_mtime: std::fs::metadata(paths.config_file()).and_then(|m| m.modified()).ok(),
        break_rem: BreakReminder::new(cfg.productivity.break_interval_min),
        paths,
        cfg,
        adapter,
        env,
        can_position,
        have_pointer: caps.pointer_position.is_usable(),
        world: World::default(),
        tracker: WindowTracker::new(),
        tr: TextRenderer::new(),
        insts: Vec::new(),
        started: t0,
        last_tick: now,
        next_tick: now,
        app_time: 0.0,
        world_refresh_in: 0.0,
        util_accum: 0.0,
        reminders_check_in: 5.0,
        fullscreen_app: false,
        pointer: None,
        perf_state: PerfState::Active,
        last_reaction: -100.0,
        hidden_until,
        pomodoro,
        focus: FocusSession::new(),
        notifier,
        reminders,
        store,
        bench: Bench::default(),
        bench_started: false,
        screenshot_done: false,
        plugins: Default::default(),
        pending: Vec::new(),
        quit: false,
    };
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.shutdown();
    Ok(())
}

impl App {
    fn load_characters(&mut self) -> Vec<CharacterDef> {
        if let Some(n) = self.cli.count {
            return presets().into_iter().cycle().take(n.min(MAX_COMPANIONS)).enumerate().map(|(i, mut c)| {
                if i >= 4 {
                    c.id = format!("{}-{i}", c.id);
                }
                c
            }).collect();
        }
        let all = self.store.ensure_default().unwrap_or_else(|e| {
            eprintln!("mochi: cannot read characters ({e}); using the built-in default");
            vec![mochi_character::presets::default_character()]
        });
        let mut out: Vec<CharacterDef> = self.cfg.general.active_characters.iter().filter_map(|id| all.iter().find(|c| &c.id == id).cloned()).collect();
        if out.is_empty() {
            out.push(all.into_iter().next().unwrap_or_else(mochi_character::presets::default_character));
        }
        out.truncate(MAX_COMPANIONS);
        out
    }

    fn monitors(&mut self, el: &ActiveEventLoop) -> Vec<Monitor> {
        if let Ok(m) = self.adapter.monitors() {
            if !m.is_empty() {
                return m;
            }
        }
        // Fallback to what the windowing toolkit knows (also covers Wayland).
        let primary = el.primary_monitor();
        el.available_monitors().enumerate().map(|(i, m)| {
            let p = m.position();
            let s = m.size();
            let b = Rect::new(p.x, p.y, s.width as i32, s.height as i32);
            Monitor { id: i as u32, bounds: b, work_area: b, scale: m.scale_factor() as f32, primary: primary.as_ref() == Some(&m) }
        }).collect()
    }

    fn refresh_world(&mut self, el: &ActiveEventLoop) {
        let monitors = self.monitors(el);
        let access = window_access(&self.cfg);
        let windows = if access.geometry { self.adapter.windows(access).unwrap_or_default() } else { Vec::new() };
        let events = if access.geometry { self.tracker.update(&windows) } else { Vec::new() };
        self.fullscreen_app = windows.iter().any(|w| w.state == WindowState::Fullscreen);
        self.world = World::build(&monitors, &windows);
        for ev in events {
            self.react_to_window_event(&ev);
        }
    }

    fn react_to_window_event(&mut self, ev: &WindowEvent) {
        if self.app_time - self.last_reaction < REACTION_COOLDOWN_SECS || self.cfg.general.display_mode == DisplayMode::FocusFriendly {
            return;
        }
        let gesture = match ev {
            WindowEvent::Opened(_) => Gesture::LookAround,
            WindowEvent::Closed(_) | WindowEvent::Minimized(_) => Gesture::Surprise,
            _ => return,
        };
        if let Some(i) = self.insts.iter_mut().find(|i| !i.runner.is_asleep()) {
            if i.anim.play_gesture(gesture).is_ok() {
                self.last_reaction = self.app_time;
            }
        }
    }

    fn spawn(&mut self, el: &ActiveEventLoop, def: CharacterDef, index: usize) -> Result<(), String> {
        let sf = el.primary_monitor().map(|m| m.scale_factor() as f32).unwrap_or(1.0);
        let unit = self.cfg.general.character_height * sf / 100.0;
        let (w, h) = ((WIN_W_UNITS * unit).round() as u32, (WIN_H_UNITS * unit).round() as u32);
        let level = if self.cfg.general.always_on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
        let hidden = self.hidden_until.is_some();
        let mut attrs = Window::default_attributes()
            .with_title(format!("Mochi - {}", def.name))
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_window_level(level)
            .with_inner_size(PhysicalSize::new(w, h))
            .with_active(false)
            .with_visible(!hidden);
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            use winit::platform::x11::{WindowAttributesExtX11, WindowType};
            attrs = attrs.with_x11_window_type(vec![WindowType::Utility]);
        }
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs = attrs.with_skip_taskbar(true);
        }
        let window = Rc::new(el.create_window(attrs).map_err(|e| format!("cannot create window: {e}"))?);
        let presenter = present::create(window.clone())?;
        let pm = Pixmap::new(w.max(1), h.max(1)).ok_or("window too large")?;

        let ext = self.world.extent().unwrap_or(Rect::new(0, 0, 1920, 1080));
        let saved = self.cfg.positions.get(&def.id).map(|p| (p.x as f32, p.y as f32));
        let spread = ext.w as f32 / (self.cfg.general.active_characters.len().max(self.cli.count.unwrap_or(1)) as f32 + 1.0);
        let (mut x, mut y) = saved.unwrap_or((ext.x as f32 + spread * (index as f32 + 1.0), ext.y as f32));
        if let Some((nx, ny)) = self.world.nearest_on_screen(x, y) {
            x = nx;
            y = ny.min(y);
        }
        let seed = mochi_character::model::fnv1a(def.id.as_bytes());
        let mut behavior = BehaviorEngine::new(def.personality.clone(), seed);
        behavior.adaptation_enabled = self.cfg.privacy.personality_adaptation;
        if self.cfg.privacy.behavioral_history {
            if let Some(m) = std::fs::read_to_string(self.paths.memory_file()).ok().and_then(|s| Memory::from_json(&s)) {
                behavior.memory = m;
            }
        }
        let mut anim = AnimController::new(seed);
        anim.set_motion_scale(def.appearance.style.secondary_motion);
        let mut inst = Instance {
            window, presenter, pm, renderer: Renderer::new(), anim,
            body: Body::new(x, y), runner: Runner::new(), behavior, rng: Rng::new(seed ^ 0xA5A5),
            unit, next_decision: 4.0 + index as f32, last_interaction: 0.0, home_x: x,
            cursor_local: [0.0; 2], drag: None, pressed_on_character: false, bubble: None, menu: None,
            last_sig: Vec::new(), force_redraw: true, last_pos: None, hittest: true, hover: false,
            wake_requested: false, frame: None, expr_timer: 0.0, def,
        };
        inst.body.facing = if index % 2 == 0 { 1.0 } else { -1.0 };
        inst.anim.set_facing(inst.body.facing);
        let (ox, oy) = inst.window_origin();
        inst.window.set_outer_position(PhysicalPosition::new(ox, oy));
        inst.last_pos = Some((ox, oy));
        self.insts.push(inst);
        Ok(())
    }

    fn context_for(&self, inst: &Instance, quiet: bool, focus: bool) -> Context {
        let hour = hour_f32(now_unix(), utc_offset());
        let (mut left, mut right) = (0.0, 0.0);
        if let Some(p) = inst.body.standing_on.and_then(|id| self.world.platform(id)) {
            left = inst.body.pos[0] - p.x0;
            right = p.x1 - inst.body.pos[0];
        }
        let h = inst.height_px();
        let wall_nearby = self.world.walls.iter().any(|w| (w.x - inst.body.pos[0]).abs() < 3.0 * h && inst.body.pos[1] > w.y0 && inst.body.pos[1] <= w.y1 + 2.0);
        let platform_nearby = self.world.platforms.iter().any(|p| !p.is_floor && p.y < inst.body.pos[1] - 0.3 * h && p.y > inst.body.pos[1] - 2.0 * h && p.x1 > inst.body.pos[0] - 3.0 * h && p.x0 < inst.body.pos[0] + 3.0 * h);
        Context {
            posture: inst.posture(),
            seconds_since_interaction: self.app_time - inst.last_interaction,
            space_left: left,
            space_right: right,
            on_ground: inst.body.is_grounded(),
            wall_nearby,
            window_platform_nearby: platform_nearby,
            cursor_distance: self.pointer.map(|p| ((p.0 - inst.body.pos[0]).powi(2) + (p.1 - (inst.body.pos[1] - h * 0.5)).powi(2)).sqrt()),
            distance_from_home: (inst.body.pos[0] - inst.home_x).abs(),
            quiet_hours: quiet,
            focus_mode: focus,
            fullscreen_app: self.fullscreen_app,
            activity_level: self.cfg.general.activity_level,
            hour,
            uptime: self.app_time,
        }
    }

    fn tick(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().min(0.25);
        self.last_tick = now;
        self.app_time += dt;

        if let Some(t) = self.hidden_until {
            if self.app_time >= t {
                self.hidden_until = None;
                for i in &self.insts {
                    i.window.set_visible(true);
                }
            }
        }
        self.maybe_reload_config();
        self.world_refresh_in -= dt;
        if self.world_refresh_in <= 0.0 {
            self.refresh_world(el);
            self.world_refresh_in = match self.perf_state {
                PerfState::Active | PerfState::Interactive => 0.5,
                PerfState::Idle => 1.5,
                _ => 4.0,
            };
        }
        self.pointer = if self.have_pointer { self.adapter.pointer().ok().map(|p| (p.0 as f32, p.1 as f32)) } else { None };
        self.tick_utilities(dt);

        let hour = hour_f32(now_unix(), utc_offset());
        let quiet = self.cfg.quiet.enabled && in_hour_range(hour, self.cfg.quiet.start_hour, self.cfg.quiet.end_hour);
        let focus = self.pomodoro.focus_active() || self.focus.is_active();
        let mode = self.cfg.general.display_mode;
        let calm_only = quiet || focus || self.fullscreen_app || mode == DisplayMode::FocusFriendly;
        let movement_allowed = self.can_position && mode != DisplayMode::FocusFriendly;
        let click_through_all = self.cfg.general.click_through || (self.fullscreen_app && mode == DisplayMode::ReducedInFullscreen);
        let hit_alpha = if mode == DisplayMode::InteractiveOnly { STRICT_HIT_ALPHA } else { HIT_ALPHA };

        let mut insts = std::mem::take(&mut self.insts);
        let mut animating = false;
        let mut engaged = false;
        let mut all_asleep = !insts.is_empty();
        let mut rendered = 0u64;
        for idx in 0..insts.len() {
            let ctx = self.context_for(&insts[idx], quiet, focus);
            let inst = &mut insts[idx];
            self.update_instance(inst, dt, &ctx, calm_only, movement_allowed, click_through_all, hit_alpha);
            animating |= !inst.anim.is_quiescent() || !inst.body.is_grounded() || inst.bubble.is_some() || inst.runner.is_busy() && !inst.runner.is_asleep();
            engaged |= inst.hover || inst.drag.is_some() || inst.menu.is_some();
            all_asleep &= inst.runner.is_asleep();
            if self.render_instance(inst) {
                rendered += 1;
            }
        }
        self.insts = insts;
        self.bench.frames += rendered;
        if self.cli.screenshot.is_some() && !self.screenshot_done && self.app_time > 2.0 {
            self.screenshot_done = true;
            if let (Some(i), Some(path)) = (self.insts.first(), self.cli.screenshot.clone()) {
                match i.pm.save_png(&path) {
                    Ok(()) => println!("screenshot saved: {}", path.display()),
                    Err(e) => eprintln!("screenshot failed: {e}"),
                }
            }
        }

        let covered = self.hidden_until.is_some() || (self.fullscreen_app && mode == DisplayMode::ReducedInFullscreen);
        let idle_for = self.insts.iter().map(|i| self.app_time - i.last_interaction).fold(f32::MAX, f32::min);
        let state = perf::classify(&PerfInputs { hidden_or_covered: covered, pointer_engaged: engaged, sleeping: all_asleep, animating, seconds_since_activity: if animating { 0.0 } else { idle_for.min(3.0) } });
        self.perf_state = state;
        self.bench.ticks += 1;
        self.bench.per_state[match state { PerfState::Active => 0, PerfState::Idle => 1, PerfState::Sleeping => 2, PerfState::Background => 3, PerfState::Interactive => 4 }] += 1;
        self.next_tick = now + perf::interval(state, &self.cfg.performance);

        if let Some(secs) = self.cli.bench {
            if !self.bench_started {
                self.bench_started = true;
                self.bench.begin(self.started.elapsed().as_secs_f64() * 1000.0);
            }
            if self.bench.ticks % 20 == 0 {
                self.bench.sample();
            }
            if self.app_time >= secs {
                self.bench.sample();
                print!("{}", self.bench.report(self.insts.len()));
                self.quit = true;
            }
        }
        if self.cli.exit_after.map(|s| self.app_time >= s).unwrap_or(false) {
            self.quit = true;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn update_instance(&self, inst: &mut Instance, dt: f32, ctx: &Context, calm_only: bool, movement_allowed: bool, click_through_all: bool, hit_alpha: u8) {
        let h = inst.height_px();
        let metrics = inst.metrics();
        let origin = inst.window_origin();
        // Pointer in the window's local pixels, preferring the global pointer.
        let local = self.pointer.map(|p| [p.0 - origin.0 as f32, p.1 - origin.1 as f32]).unwrap_or(inst.cursor_local);
        let pointer_known = self.pointer.is_some();

        if let Some(drag) = &mut inst.drag {
            let ptr = self.pointer.map(|p| [p.0, p.1]).unwrap_or([origin.0 as f32 + inst.cursor_local[0], origin.1 as f32 + inst.cursor_local[1]]);
            if (ptr[0] - drag.start_pointer[0]).hypot(ptr[1] - drag.start_pointer[1]) > CLICK_SLOP_PX {
                drag.moved = true;
            }
            if drag.moved {
                inst.body.hold(ptr[0] + drag.grab_offset[0], ptr[1] + drag.grab_offset[1]);
                drag.samples.push((self.app_time, inst.body.pos));
                drag.samples.retain(|(t, _)| self.app_time - t < 0.12);
                inst.runner.cancel();
            }
        }

        // Hit-testing and click-through: the window only captures input where the character is.
        let want_hit = if click_through_all {
            false
        } else if inst.menu.is_some() || inst.drag.is_some() {
            true
        } else if pointer_known {
            let (lx, ly) = (local[0].round() as i32, local[1].round() as i32);
            let inside = lx >= 0 && ly >= 0 && (lx as u32) < inst.pm.width() && (ly as u32) < inst.pm.height();
            inst.hover = inside && hit_test(&inst.pm, lx, ly, hit_alpha);
            // Outside the window nothing matters; keep capturing so the first hover is not missed.
            inst.hover || !inside
        } else {
            true
        };
        if want_hit != inst.hittest
            && inst.window.set_cursor_hittest(want_hit).is_ok() {
                inst.hittest = want_hit;
            }
        if click_through_all {
            inst.hover = false;
        }

        let walking_pointer = self.pointer;
        let dragging = inst.body.mode == mochi_core::world::Mode::Held;
        let events: Vec<MoveEvent> = if self.can_position {
            let walk = if movement_allowed { inst.runner.walk_intent(metrics) } else { None };
            inst.body.update(dt, &self.world, metrics, walk)
        } else {
            Vec::new()
        };
        let wake = std::mem::take(&mut inst.wake_requested);
        if wake {
            inst.runner.cancel();
            if matches!(inst.anim.state(), BaseState::Sleep | BaseState::LieDown | BaseState::Sit) {
                let _ = inst.anim.request(BaseState::Idle);
            }
        }
        let home = inst.home_x;
        {
            let Instance { anim, body, rng, runner, .. } = inst;
            let mut env = Env { anim, body, world: &self.world, metrics, pointer: walking_pointer, rng, home_x: home, calm_only, movement_allowed };
            runner.update(dt, &mut env, &events, wake);
        }
        if self.can_position {
            sync_anim_with_body(&mut inst.anim, &inst.body, inst.runner.is_busy());
        }
        inst.behavior.tick(dt, inst.posture(), inst.body.vel[0].abs() > 1.0);

        // Autonomous decisions.
        inst.next_decision -= dt;
        if inst.next_decision <= 0.0 && !dragging && inst.menu.is_none() && !inst.runner.is_busy() && inst.body.is_grounded() {
            let activity = self.cfg.general.activity_level;
            let mut ctx2 = ctx.clone();
            ctx2.posture = inst.posture();
            if let Some(action) = inst.behavior.choose(&ctx2) {
                let Instance { anim, body, rng, runner, .. } = inst;
                let mut env = Env { anim, body, world: &self.world, metrics, pointer: walking_pointer, rng, home_x: home, calm_only, movement_allowed };
                let _ = runner.begin(action, &mut env);
            }
            inst.next_decision = inst.behavior.next_delay(activity);
        }

        if inst.expr_timer > 0.0 {
            inst.expr_timer -= dt;
        } else {
            let base = if inst.runner.is_asleep() || ctx.quiet_hours { Expression::Sleepy } else { Expression::Neutral };
            if inst.anim.expression() != base {
                inst.anim.set_expression(base);
            }
        }
        if inst.hover && inst.drag.is_none() && !inst.runner.is_asleep() {
            let look = [((local[0] - inst.win_size().0 / 2.0) / (h * 1.2)).clamp(-1.0, 1.0), ((local[1] - inst.win_size().1 * 0.45) / (h * 0.8)).clamp(-1.0, 1.0)];
            inst.anim.set_look(Some(look));
        } else if let (Some(p), true) = (self.pointer, !inst.runner.is_busy() && inst.posture() == Posture::Standing) {
            let (dx, dy) = (p.0 - inst.body.pos[0], p.1 - (inst.body.pos[1] - h * 0.6));
            if dx.hypot(dy) < 3.0 * h {
                inst.anim.set_look(Some([(dx / (2.0 * h)).clamp(-1.0, 1.0), (dy / (2.0 * h)).clamp(-1.0, 1.0)]));
            } else {
                inst.anim.set_look(None);
            }
        } else if !inst.runner.is_busy() {
            inst.anim.set_look(None);
        }

        if inst.body.vel[0].abs() > 2.0 {
            inst.anim.set_facing(inst.body.vel[0]);
        }
        inst.anim.set_velocity([inst.body.vel[0] / h, inst.body.vel[1] / h]);

        if let Some((_, left)) = &mut inst.bubble {
            *left -= dt;
            if *left <= 0.0 {
                inst.bubble = None;
                inst.force_redraw = true;
            }
        }
        inst.frame = Some(inst.anim.update(dt));
        // Keep the window on the body. Never positioned when the platform cannot do it.
        if self.can_position {
            let o = inst.window_origin();
            if inst.last_pos != Some(o) {
                inst.window.set_outer_position(PhysicalPosition::new(o.0, o.1));
                inst.last_pos = Some(o);
            }
        }
    }

    /// Render and present if the frame changed. Returns whether a frame was drawn.
    fn render_instance(&mut self, inst: &mut Instance) -> bool {
        if self.hidden_until.is_some() {
            return false;
        }
        let Some(frame) = inst.frame else { return false };
        let mut sig: Vec<f32> = frame.pose.channels().to_vec();
        let s = frame.secondary;
        sig.extend([s.hair_l, s.hair_r, s.hair_back, s.bangs, s.skirt, s.ribbon, s.ahoge, s.scarf, frame.facing]);
        // Resting states move very little; accept a coarser change threshold there.
        let eps = if matches!(self.perf_state, PerfState::Idle | PerfState::Sleeping) { CHANGE_EPS * 2.4 } else { CHANGE_EPS };
        let changed = inst.force_redraw || inst.last_sig.len() != sig.len() || inst.last_sig.iter().zip(&sig).any(|(a, b)| (a - b).abs() > eps);
        if !changed {
            return false;
        }
        inst.last_sig = sig;
        inst.force_redraw = false;
        let (w, h) = (inst.pm.width() as f32, inst.pm.height() as f32);
        let view = View { scale: inst.unit, origin: [w / 2.0, h - GROUND_MARGIN_UNITS * inst.unit] };
        let t_render = Instant::now();
        inst.renderer.render(&mut inst.pm, &inst.def.appearance, &frame, view);
        let sf = inst.unit * 100.0 / self.cfg.general.character_height;
        if let Some((text, _)) = &inst.bubble {
            let head_top = view.origin[1] - 118.0 * inst.unit;
            draw_bubble(&mut self.tr, &mut inst.pm, text, w / 2.0, head_top, sf);
        }
        if let Some(menu) = &inst.menu {
            draw_menu(&mut self.tr, &mut inst.pm, &menu.layout, &menu.items, menu.hover, sf);
        }
        let t_present = Instant::now();
        inst.presenter.present(&inst.pm);
        self.bench.render_us += t_present.duration_since(t_render).as_micros() as u64;
        self.bench.present_us += t_present.elapsed().as_micros() as u64;
        true
    }
}

enum Pending {
    Add,
    Remove(usize),
}

impl App {
    fn maybe_reload_config(&mut self) {
        // Cheap stat once per few seconds lets the settings file be edited while running.
        if ((self.app_time * 10.0) as u32) % 30 != 0 {
            return;
        }
        let m = std::fs::metadata(self.paths.config_file()).and_then(|m| m.modified()).ok();
        if m.is_some() && m != self.cfg_mtime {
            self.cfg_mtime = m;
            self.cfg = Config::load_or_default(&self.paths.config_file());
            if let Some(a) = self.cli.activity {
                self.cfg.general.activity_level = a;
            }
            for i in &mut self.insts {
                i.behavior.adaptation_enabled = self.cfg.privacy.personality_adaptation;
            }
        }
    }

    fn tick_utilities(&mut self, dt: f32) {
        self.util_accum += dt;
        if self.util_accum < 1.0 {
            return;
        }
        let step = std::mem::take(&mut self.util_accum);
        let mut events: Vec<UtilityEvent> = self.pomodoro.tick(step);
        events.extend(self.focus.tick(step));
        if self.cfg.productivity.break_reminder_enabled {
            events.extend(self.break_rem.tick(step));
        }
        self.reminders_check_in -= step;
        if self.reminders_check_in <= 0.0 {
            self.reminders_check_in = 5.0;
            let ext = std::fs::read_to_string(self.paths.reminders_file()).ok().and_then(|s| Reminders::from_json(&s));
            // `mochi remind` writes the file; adopt it if it knows reminders we do not.
            if let Some(r) = ext {
                if r.list().len() > self.reminders.list().len() {
                    self.reminders = r;
                }
            }
        }
        let fired = self.reminders.poll(now_unix());
        if !fired.is_empty() {
            let _ = std::fs::create_dir_all(&self.paths.data_dir);
            if let Err(e) = std::fs::write(self.paths.reminders_file(), self.reminders.to_json()) {
                log::warn!("cannot save reminders: {e}");
            }
        }
        events.extend(fired);
        let hour = hour_f32(now_unix(), utc_offset());
        for ev in events {
            let Some(n) = self.notifier.filter(&ev, self.app_time as f64, hour) else {
                log::info!("notification suppressed by settings: {ev:?}");
                continue;
            };
            let gesture = match ev {
                UtilityEvent::PomodoroFinished { .. } => Gesture::Celebrate,
                UtilityEvent::FocusEnded { .. } => Gesture::Happy,
                _ => Gesture::Notify,
            };
            if let Some(i) = self.insts.iter_mut().find(|i| !i.runner.is_asleep()).or(None) {
                i.say(&n.text);
                let _ = i.anim.play_gesture(gesture);
            } else if let Some(i) = self.insts.first_mut() {
                // Everyone is asleep: wake the first one gently to deliver it.
                i.wake_requested = true;
                i.say(&n.text);
            }
        }
    }

    fn open_menu(&mut self, idx: usize) {
        let asleep = self.insts[idx].runner.is_asleep();
        let multi = self.insts.len() > 1;
        let mut items = vec![
            MenuItem { id: "time", label: "What time is it?".into() },
            MenuItem { id: "sleep", label: if asleep { "Wake up".into() } else { "Take a nap".into() } },
            MenuItem { id: "pomodoro", label: if self.pomodoro.is_running() { "Stop Pomodoro".into() } else { "Start Pomodoro".into() } },
            MenuItem { id: "focus", label: if self.focus.is_active() { "End focus session".into() } else { "Focus for 25 min".into() } },
            MenuItem { id: "clickthrough", label: if self.cfg.general.click_through { "Turn off click-through".into() } else { "Turn on click-through".into() } },
            MenuItem { id: "hide", label: "Hide for 30 min".into() },
        ];
        if self.insts.len() < MAX_COMPANIONS {
            items.push(MenuItem { id: "add", label: "Add a companion".into() });
        }
        if multi {
            items.push(MenuItem { id: "dismiss", label: "Dismiss this companion".into() });
        }
        items.push(MenuItem { id: "settings", label: "Settings...".into() });
        items.push(MenuItem { id: "quit", label: "Quit".into() });
        let inst = &mut self.insts[idx];
        let sf = inst.unit * 100.0 / self.cfg.general.character_height;
        let mut layout = MenuLayout::new(0.0, 0.0, sf, items.len());
        let (w, h) = (inst.pm.width() as f32, inst.pm.height() as f32);
        layout.x = (inst.cursor_local[0]).clamp(2.0, (w - layout.w - 2.0).max(2.0));
        layout.y = (inst.cursor_local[1]).clamp(2.0, (h - layout.height() - 2.0).max(2.0));
        inst.menu = Some(MenuState { layout, items, hover: None });
        inst.force_redraw = true;
    }

    fn menu_action(&mut self, idx: usize, id: &str, pending: &mut Vec<Pending>) {
        match id {
            "time" => {
                let t = format_time(now_unix(), utc_offset(), self.cfg.general.use_24h_clock);
                let extra = if self.pomodoro.is_running() { format!(" Pomodoro: {:.0} min left.", self.pomodoro.remaining_secs() / 60.0) } else { String::new() };
                self.insts[idx].say(&format!("It's {t}.{extra}"));
            }
            "sleep" => {
                let i = &mut self.insts[idx];
                if i.runner.is_asleep() {
                    i.wake_requested = true;
                } else {
                    i.runner.cancel();
                    let started = i.runner_begin_sleep();
                    if !started {
                        i.say("Not now, I'm busy!");
                    }
                }
            }
            "pomodoro" => {
                if self.pomodoro.is_running() {
                    self.pomodoro.stop();
                    self.insts[idx].say("Pomodoro stopped.");
                } else {
                    let evs = self.pomodoro.start();
                    self.insts[idx].say(&mochi_utils::notify::describe(evs.first().unwrap_or(&UtilityEvent::PomodoroPhaseStarted(mochi_utils::pomodoro::Phase::Work))));
                }
            }
            "focus" => {
                if self.focus.is_active() {
                    self.focus.cancel();
                    self.insts[idx].say("Focus session ended.");
                } else {
                    self.focus.start(25);
                    self.insts[idx].say("Focus for 25 minutes. I'll stay quiet.");
                }
            }
            "clickthrough" => {
                self.cfg.general.click_through = !self.cfg.general.click_through;
                if let Err(e) = self.cfg.save(&self.paths.config_file()) {
                    log::warn!("cannot save settings: {e}");
                }
                self.cfg_mtime = std::fs::metadata(self.paths.config_file()).and_then(|m| m.modified()).ok();
                let msg = if self.cfg.general.click_through { "Click-through on. Use `mochi` settings file to turn it off." } else { "Click-through off." };
                self.insts[idx].say(msg);
            }
            "hide" => {
                self.hidden_until = Some(self.app_time + 30.0 * 60.0);
                for i in &self.insts {
                    i.window.set_visible(false);
                }
            }
            "add" => pending.push(Pending::Add),
            "dismiss" => pending.push(Pending::Remove(idx)),
            "settings" => {
                // The settings window is a separate binary installed next to this one.
                let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(if cfg!(windows) { "mochi-settings.exe" } else { "mochi-settings" })));
                let ok = exe.map(|e| std::process::Command::new(e).spawn().is_ok()).unwrap_or(false);
                if !ok {
                    self.insts[idx].say("I can't find the settings window (mochi-settings).");
                }
            }
            "quit" => self.quit = true,
            _ => {}
        }
    }

    fn shutdown(&mut self) {
        for i in &self.insts {
            self.cfg.positions.insert(i.def.id.clone(), mochi_core::config::SavedPosition { x: i.body.pos[0] as i32, y: i.body.pos[1] as i32 });
        }
        if self.cli.count.is_none() && self.cli.bench.is_none() && self.cli.screenshot.is_none() {
            if let Err(e) = self.cfg.save(&self.paths.config_file()) {
                eprintln!("mochi: cannot save settings: {e}");
            }
        }
        if self.cfg.privacy.behavioral_history {
            if let Some(i) = self.insts.first() {
                let _ = std::fs::create_dir_all(&self.paths.data_dir);
                let _ = std::fs::write(self.paths.memory_file(), i.behavior.memory.to_json());
            }
        }
        let _ = std::fs::create_dir_all(&self.paths.data_dir);
        let _ = std::fs::write(self.paths.reminders_file(), self.reminders.to_json());
    }

    fn dispatch_plugin_event(&mut self, idx: usize, name: &str) {
        use crate::plugins::Effect;
        for fx in self.plugins.event(name) {
            let i = &mut self.insts[idx];
            match fx {
                Effect::Say(t) => i.say(&t),
                Effect::Gesture(g) => {
                    let _ = i.anim.play_gesture(g);
                }
                Effect::Expression(e) => {
                    i.anim.set_expression(e);
                    i.expr_timer = 3.0;
                }
            }
        }
    }

    fn find(&self, id: WindowId) -> Option<usize> {
        self.insts.iter().position(|i| i.window.id() == id)
    }
}

impl Instance {
    /// Start napping through the normal runner path so the state machine stays consistent.
    fn runner_begin_sleep(&mut self) -> bool {
        if !self.body.is_grounded() {
            return false;
        }
        // Sitting first reads better than dropping flat; the behaviour engine does the same.
        if self.anim.request(BaseState::LieDown).is_ok() {
            self.runner.force_sleep(120.0);
            return true;
        }
        false
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if !self.insts.is_empty() {
            return;
        }
        self.refresh_world(el);
        let chars = self.load_characters();
        for (i, def) in chars.into_iter().enumerate() {
            if let Err(e) = self.spawn(el, def, i) {
                eprintln!("mochi: {e}");
            }
        }
        if self.insts.is_empty() {
            eprintln!("mochi: no companion could be shown");
            el.exit();
            return;
        }
        if self.cli.bench.is_none() {
            println!("mochi running on {:?}; {} companion(s). Right-click a companion for the menu.", self.env, self.insts.len());
        }
        if self.cfg.privacy.plugins_enabled {
            self.plugins = crate::plugins::PluginHost::load(&self.paths);
            log::info!("{} plugin(s) loaded", self.plugins.len());
        }
        self.last_tick = Instant::now();
        self.next_tick = Instant::now();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, ev: WinEvent) {
        let Some(idx) = self.find(id) else { return };
        let mut pending = Vec::new();
        let mut plugin_event: Option<&str> = None;
        match ev {
            WinEvent::CloseRequested => self.quit = true,
            WinEvent::RedrawRequested => {
                let i = &mut self.insts[idx];
                i.presenter.present(&i.pm);
            }
            WinEvent::CursorMoved { position, .. } => {
                let i = &mut self.insts[idx];
                i.cursor_local = [position.x as f32, position.y as f32];
                if let Some(m) = &mut i.menu {
                    let h = m.layout.hit(position.x as f32, position.y as f32);
                    if h != m.hover {
                        m.hover = h;
                        i.force_redraw = true;
                    }
                }
            }
            WinEvent::CursorLeft { .. } => {
                let i = &mut self.insts[idx];
                if !i.hover && i.menu.is_none() {
                    i.anim.set_look(None);
                }
            }
            WinEvent::MouseInput { state: ElementState::Pressed, button, .. } => {
                let (cx, cy) = (self.insts[idx].cursor_local[0], self.insts[idx].cursor_local[1]);
                if self.insts[idx].menu.is_some() {
                    let hit = self.insts[idx].menu.as_ref().and_then(|m| m.layout.hit(cx, cy).map(|n| m.items[n].id));
                    self.insts[idx].menu = None;
                    self.insts[idx].force_redraw = true;
                    if let Some(action) = hit {
                        self.menu_action(idx, action, &mut pending);
                    }
                } else {
                    let on_char = hit_test(&self.insts[idx].pm, cx.round() as i32, cy.round() as i32, HIT_ALPHA);
                    if on_char && button == MouseButton::Right {
                        self.open_menu(idx);
                    } else if on_char && button == MouseButton::Left && !self.cfg.general.click_through {
                        let o = self.insts[idx].window_origin();
                        let ptr = [o.0 as f32 + cx, o.1 as f32 + cy];
                        let i = &mut self.insts[idx];
                        i.pressed_on_character = true;
                        i.drag = Some(Drag { grab_offset: [i.body.pos[0] - ptr[0], i.body.pos[1] - ptr[1]], start_pointer: ptr, moved: false, samples: Vec::new() });
                    }
                }
            }
            WinEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                let now = self.app_time;
                let hour = hour_f32(now_unix(), utc_offset());
                let i = &mut self.insts[idx];
                if let Some(d) = i.drag.take() {
                    i.last_interaction = now;
                    if d.moved {
                        let vel = match (d.samples.first(), d.samples.last()) {
                            (Some((t0, p0)), Some((t1, p1))) if t1 - t0 > 0.02 => [(p1[0] - p0[0]) / (t1 - t0), (p1[1] - p0[1]) / (t1 - t0)],
                            _ => [0.0, 0.0],
                        };
                        let cap = i.metrics().max_fall_speed() * 0.5;
                        i.body.release([vel[0].clamp(-cap, cap), vel[1].clamp(-cap, cap)]);
                        i.behavior.on_interaction(Interaction::Drag, hour);
                    } else {
                        i.behavior.on_interaction(Interaction::Pet, hour);
                        if i.runner.is_asleep() || i.posture() == Posture::Sitting {
                            i.wake_requested = true;
                        }
                        plugin_event = Some("click");
                        let g = if i.behavior.dynamics.affection > 0.5 { Gesture::Happy } else { Gesture::Surprise };
                        let _ = i.anim.play_gesture(g);
                        i.anim.set_expression(if g == Gesture::Happy { Expression::Happy } else { Expression::Surprised });
                        i.expr_timer = 2.0;
                    }
                }
                i.pressed_on_character = false;
            }
            _ => {}
        }
        for p in pending {
            self.pending_push(p);
        }
        if let Some(name) = plugin_event {
            self.dispatch_plugin_event(idx, name);
        }
        let _ = el;
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        for p in std::mem::take(&mut self.pending) {
            match p {
                Pending::Add => {
                    let all = presets();
                    let n = self.insts.len();
                    let def = all.get(n % all.len()).cloned().map(|mut c| {
                        if n >= all.len() {
                            c.id = format!("{}-{n}", c.id);
                        }
                        c
                    });
                    if let Some(d) = def {
                        if let Err(e) = self.spawn(el, d, n) {
                            eprintln!("mochi: {e}");
                        }
                    }
                }
                Pending::Remove(i) if i < self.insts.len() && self.insts.len() > 1 => {
                    self.insts.remove(i);
                }
                Pending::Remove(_) => {}
            }
        }
        if Instant::now() >= self.next_tick && !self.insts.is_empty() {
            self.tick(el);
        }
        if self.quit {
            el.exit();
            return;
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next_tick));
        let _ = Duration::from_secs(0);
    }
}
