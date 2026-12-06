//! Desktop integration. The behaviour and movement code only ever sees the
//! normalized types in this module; platform APIs stay inside adapters.
//!
//! Every adapter reports honest [`Capabilities`]. Anything it cannot do is
//! `Support::No(reason)` and the corresponding method returns
//! `DesktopError::Unsupported`; adapters never pretend to succeed.

mod detect;
mod null;
mod tracker;
#[cfg(windows)]
mod windows;
#[cfg(all(unix, not(target_os = "macos")))]
mod x11;

pub use detect::{detect_environment, Environment};
pub use null::NullAdapter;
pub use tracker::{WindowEvent, WindowTracker};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }
    pub fn intersect(&self, o: &Rect) -> Option<Rect> {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = self.right().min(o.right());
        let b = self.bottom().min(o.bottom());
        (r > x && b > y).then(|| Rect::new(x, y, r - x, b - y))
    }
    pub fn area(&self) -> i64 {
        self.w.max(0) as i64 * self.h.max(0) as i64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    pub id: u32,
    pub bounds: Rect,
    /// Area not covered by panels/taskbars (best effort; equals `bounds` if unknown).
    pub work_area: Rect,
    /// DPI scale factor, 1.0 = 96 dpi.
    pub scale: f32,
    pub primary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    Normal,
    Minimized,
    Maximized,
    Fullscreen,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowInfo {
    pub id: u64,
    /// Outer bounds including title bar and borders, in virtual-screen pixels.
    pub bounds: Rect,
    pub state: WindowState,
    pub is_active: bool,
    /// Only filled when the user granted title access.
    pub title: Option<String>,
}

/// What the user allowed. Adapters must not read data beyond this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowAccess {
    /// Geometry and state of other windows.
    pub geometry: bool,
    /// Which window is active.
    pub active: bool,
    /// Window titles (off by default; never needed for movement).
    pub titles: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Support {
    Yes,
    Partial(&'static str),
    No(&'static str),
}

impl Support {
    pub fn is_usable(&self) -> bool {
        !matches!(self, Support::No(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    pub window_enumeration: Support,
    pub active_window: Support,
    pub pointer_position: Support,
    /// Whether the app may place its own windows at absolute coordinates.
    pub window_positioning: Support,
    pub always_on_top: Support,
    pub click_through: Support,
    pub transparency: Support,
    pub monitors: Support,
}

impl Capabilities {
    /// Human readable lines for the settings UI ("what works on this system and why not").
    pub fn describe(&self) -> Vec<String> {
        let row = |name: &str, s: &Support| match s {
            Support::Yes => format!("{name}: available"),
            Support::Partial(why) => format!("{name}: limited ({why})"),
            Support::No(why) => format!("{name}: unavailable ({why})"),
        };
        vec![
            row("Window tracking", &self.window_enumeration),
            row("Active window", &self.active_window),
            row("Pointer position", &self.pointer_position),
            row("Window positioning", &self.window_positioning),
            row("Always on top", &self.always_on_top),
            row("Click-through", &self.click_through),
            row("Transparency", &self.transparency),
            row("Monitors", &self.monitors),
        ]
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DesktopError {
    #[error("not supported on this desktop: {0}")]
    Unsupported(&'static str),
    #[error("permission not granted: {0}")]
    PermissionDenied(&'static str),
    #[error("platform error: {0}")]
    Platform(String),
}

pub trait DesktopAdapter {
    fn environment(&self) -> Environment;
    fn capabilities(&self) -> &Capabilities;
    fn monitors(&mut self) -> Result<Vec<Monitor>, DesktopError>;
    /// Visible top-level windows of *other* applications, front-to-back.
    fn windows(&mut self, access: WindowAccess) -> Result<Vec<WindowInfo>, DesktopError>;
    /// Global pointer position in virtual-screen pixels.
    fn pointer(&mut self) -> Result<(i32, i32), DesktopError>;
}

/// Pick the adapter for the running desktop. Falls back to [`NullAdapter`] with
/// the reason recorded in its capabilities if the platform adapter cannot start.
pub fn create_adapter(env: Environment) -> Box<dyn DesktopAdapter> {
    #[cfg(all(unix, not(target_os = "macos")))]
    if matches!(env, Environment::X11 | Environment::Wayland { xwayland: true }) {
        match x11::X11Adapter::connect(env) {
            Ok(a) => return Box::new(a),
            Err(e) => log::warn!("X11 adapter unavailable: {e}"),
        }
    }
    #[cfg(windows)]
    if env == Environment::Windows {
        return Box::new(windows::WindowsAdapter::new());
    }
    Box::new(NullAdapter::new(env))
}
