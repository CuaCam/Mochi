//! X11 adapter (also used through XWayland). Reads only what the granted
//! [`WindowAccess`] allows: geometry/state always needs `geometry`, the active
//! window needs `active`, and titles are never read unless `titles` is set.

use crate::*;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;

struct Atoms {
    client_list_stacking: Atom,
    active_window: Atom,
    wm_state: Atom,
    state_hidden: Atom,
    state_fullscreen: Atom,
    state_max_h: Atom,
    state_max_v: Atom,
    frame_extents: Atom,
    window_type: Atom,
    wm_pid: Atom,
    wm_name: Atom,
    utf8: Atom,
    workarea: Atom,
    supporting_wm: Atom,
    type_skip: Vec<Atom>,
}

pub struct X11Adapter {
    conn: RustConnection,
    root: Window,
    atoms: Atoms,
    env: Environment,
    caps: Capabilities,
    own_pid: u32,
}

fn atom(conn: &RustConnection, name: &str) -> Result<Atom, DesktopError> {
    conn.intern_atom(false, name.as_bytes()).map_err(plat)?.reply().map(|r| r.atom).map_err(plat)
}

fn plat<E: std::fmt::Display>(e: E) -> DesktopError {
    DesktopError::Platform(e.to_string())
}

impl X11Adapter {
    pub fn connect(env: Environment) -> Result<Self, DesktopError> {
        let (conn, screen) = connect_with_retry()?;
        let root = conn.setup().roots[screen].root;
        let skip_names = [
            "_NET_WM_WINDOW_TYPE_DESKTOP", "_NET_WM_WINDOW_TYPE_DOCK", "_NET_WM_WINDOW_TYPE_NOTIFICATION",
            "_NET_WM_WINDOW_TYPE_TOOLTIP", "_NET_WM_WINDOW_TYPE_POPUP_MENU", "_NET_WM_WINDOW_TYPE_DROPDOWN_MENU",
            "_NET_WM_WINDOW_TYPE_COMBO", "_NET_WM_WINDOW_TYPE_DND", "_NET_WM_WINDOW_TYPE_MENU",
        ];
        let mut type_skip = Vec::new();
        for n in skip_names {
            type_skip.push(atom(&conn, n)?);
        }
        let atoms = Atoms {
            client_list_stacking: atom(&conn, "_NET_CLIENT_LIST_STACKING")?,
            active_window: atom(&conn, "_NET_ACTIVE_WINDOW")?,
            wm_state: atom(&conn, "_NET_WM_STATE")?,
            state_hidden: atom(&conn, "_NET_WM_STATE_HIDDEN")?,
            state_fullscreen: atom(&conn, "_NET_WM_STATE_FULLSCREEN")?,
            state_max_h: atom(&conn, "_NET_WM_STATE_MAXIMIZED_HORZ")?,
            state_max_v: atom(&conn, "_NET_WM_STATE_MAXIMIZED_VERT")?,
            frame_extents: atom(&conn, "_NET_FRAME_EXTENTS")?,
            window_type: atom(&conn, "_NET_WM_WINDOW_TYPE")?,
            wm_pid: atom(&conn, "_NET_WM_PID")?,
            wm_name: atom(&conn, "_NET_WM_NAME")?,
            utf8: atom(&conn, "UTF8_STRING")?,
            workarea: atom(&conn, "_NET_WORKAREA")?,
            supporting_wm: atom(&conn, "_NET_SUPPORTING_WM_CHECK")?,
            type_skip,
        };
        let has_wm = prop32(&conn, root, atoms.supporting_wm, AtomEnum::WINDOW.into()).map(|v| !v.is_empty()).unwrap_or(false);
        let xwayland = matches!(env, Environment::Wayland { .. });
        let caps = Capabilities {
            window_enumeration: if xwayland {
                Support::Partial("only X11/XWayland windows are visible; native Wayland windows are not")
            } else if has_wm {
                Support::Yes
            } else {
                Support::Partial("no window manager detected; only top-level windows are listed")
            },
            active_window: if has_wm { if xwayland { Support::Partial("only reflects X11 windows") } else { Support::Yes } } else { Support::No("requires a window manager") },
            pointer_position: if xwayland { Support::Partial("updates only while the pointer is over an X11 window") } else { Support::Yes },
            window_positioning: Support::Yes,
            always_on_top: if has_wm { Support::Yes } else { Support::Partial("no window manager to honour the hint") },
            click_through: Support::Yes,
            transparency: Support::Partial("requires a compositing manager"),
            monitors: Support::Yes,
        };
        Ok(Self { conn, root, atoms, env, caps, own_pid: std::process::id() })
    }

    fn state_of(&self, win: Window) -> WindowState {
        let states = prop32(&self.conn, win, self.atoms.wm_state, AtomEnum::ATOM.into()).unwrap_or_default();
        let has = |a: Atom| states.contains(&a);
        if has(self.atoms.state_hidden) {
            WindowState::Minimized
        } else if has(self.atoms.state_fullscreen) {
            WindowState::Fullscreen
        } else if has(self.atoms.state_max_h) && has(self.atoms.state_max_v) {
            WindowState::Maximized
        } else {
            WindowState::Normal
        }
    }

    fn toplevels(&self) -> Result<Vec<Window>, DesktopError> {
        let stacking = prop32(&self.conn, self.root, self.atoms.client_list_stacking, AtomEnum::WINDOW.into()).unwrap_or_default();
        if !stacking.is_empty() {
            // The property is bottom-to-top; callers expect front-to-back.
            return Ok(stacking.into_iter().rev().collect());
        }
        let tree = self.conn.query_tree(self.root).map_err(plat)?.reply().map_err(plat)?;
        let mut out = Vec::new();
        for w in tree.children.into_iter().rev() {
            if let Ok(Ok(attrs)) = self.conn.get_window_attributes(w).map(|c| c.reply()) {
                if attrs.map_state == MapState::VIEWABLE && !attrs.override_redirect {
                    out.push(w);
                }
            }
        }
        Ok(out)
    }

    fn title_of(&self, win: Window) -> Option<String> {
        let r = self.conn.get_property(false, win, self.atoms.wm_name, self.atoms.utf8, 0, 256).ok()?.reply().ok()?;
        String::from_utf8(r.value).ok().filter(|s| !s.is_empty())
    }
}

fn prop32(conn: &RustConnection, win: Window, prop: Atom, ty: Atom) -> Option<Vec<u32>> {
    let r = conn.get_property(false, win, prop, ty, 0, 4096).ok()?.reply().ok()?;
    let v: Option<Vec<u32>> = r.value32().map(|it| it.collect());
    v
}

impl DesktopAdapter for X11Adapter {
    fn environment(&self) -> Environment {
        self.env
    }

    fn capabilities(&self) -> &Capabilities {
        &self.caps
    }

    fn monitors(&mut self) -> Result<Vec<Monitor>, DesktopError> {
        let work = prop32(&self.conn, self.root, self.atoms.workarea, AtomEnum::CARDINAL.into())
            .filter(|v| v.len() >= 4)
            .map(|v| Rect::new(v[0] as i32, v[1] as i32, v[2] as i32, v[3] as i32));
        let mut out = Vec::new();
        if let Ok(Ok(reply)) = self.conn.randr_get_monitors(self.root, true).map(|c| c.reply()) {
            for (i, m) in reply.monitors.iter().enumerate() {
                let bounds = Rect::new(m.x as i32, m.y as i32, m.width as i32, m.height as i32);
                let work_area = work.and_then(|w| w.intersect(&bounds)).filter(|w| w.area() > bounds.area() / 4).unwrap_or(bounds);
                out.push(Monitor { id: i as u32, bounds, work_area, scale: 1.0, primary: m.primary });
            }
        }
        if out.is_empty() {
            let geo = self.conn.get_geometry(self.root).map_err(plat)?.reply().map_err(plat)?;
            let bounds = Rect::new(0, 0, geo.width as i32, geo.height as i32);
            out.push(Monitor { id: 0, bounds, work_area: bounds, scale: 1.0, primary: true });
        }
        Ok(out)
    }

    fn windows(&mut self, access: WindowAccess) -> Result<Vec<WindowInfo>, DesktopError> {
        if !access.geometry {
            return Err(DesktopError::PermissionDenied("window metadata access is disabled"));
        }
        let active = if access.active {
            prop32(&self.conn, self.root, self.atoms.active_window, AtomEnum::WINDOW.into()).and_then(|v| v.first().copied()).filter(|w| *w != 0)
        } else {
            None
        };
        let mut out = Vec::new();
        for win in self.toplevels()? {
            if let Some(pid) = prop32(&self.conn, win, self.atoms.wm_pid, AtomEnum::CARDINAL.into()).and_then(|v| v.first().copied()) {
                if pid == self.own_pid {
                    continue;
                }
            }
            let types = prop32(&self.conn, win, self.atoms.window_type, AtomEnum::ATOM.into()).unwrap_or_default();
            if types.iter().any(|t| self.atoms.type_skip.contains(t)) {
                continue;
            }
            // Windows can vanish between listing and querying; skip them silently.
            let Ok(geo) = self.conn.get_geometry(win).map_err(plat).and_then(|c| c.reply().map_err(plat)) else { continue };
            let Ok(origin) = self.conn.translate_coordinates(win, self.root, 0, 0).map_err(plat).and_then(|c| c.reply().map_err(plat)) else { continue };
            let ext = prop32(&self.conn, win, self.atoms.frame_extents, AtomEnum::CARDINAL.into()).filter(|v| v.len() == 4).unwrap_or_else(|| vec![0; 4]);
            let bounds = Rect::new(
                origin.dst_x as i32 - ext[0] as i32,
                origin.dst_y as i32 - ext[2] as i32,
                geo.width as i32 + (ext[0] + ext[1]) as i32,
                geo.height as i32 + (ext[2] + ext[3]) as i32,
            );
            let mut state = self.state_of(win);
            if state == WindowState::Normal {
                if let Ok(Ok(a)) = self.conn.get_window_attributes(win).map(|c| c.reply()) {
                    if a.map_state != MapState::VIEWABLE {
                        state = WindowState::Minimized;
                    }
                }
            }
            out.push(WindowInfo {
                id: win as u64,
                bounds,
                state,
                is_active: Some(win) == active,
                title: if access.titles { self.title_of(win) } else { None },
            });
        }
        Ok(out)
    }

    fn pointer(&mut self) -> Result<(i32, i32), DesktopError> {
        let r = self.conn.query_pointer(self.root).map_err(plat)?.reply().map_err(plat)?;
        Ok((r.root_x as i32, r.root_y as i32))
    }
}

/// X servers occasionally reset a connection that is opened right after another
/// client disconnected (seen with Xvfb and during session start-up), so retry briefly.
fn connect_with_retry() -> Result<(RustConnection, usize), DesktopError> {
    let mut last = None;
    for attempt in 0..5 {
        match RustConnection::connect(None) {
            Ok(c) => return Ok(c),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(40 * (attempt + 1)));
            }
        }
    }
    Err(plat(last.expect("at least one attempt")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use x11rb::wrapper::ConnectionExt as _;

    fn have_display() -> bool {
        std::env::var("DISPLAY").map(|d| !d.is_empty()).unwrap_or(false) && connect_with_retry().is_ok()
    }

    fn make_window(conn: &RustConnection, root: Window, rect: Rect) -> Window {
        let win = conn.generate_id().unwrap();
        conn.create_window(0, win, root, rect.x as i16, rect.y as i16, rect.w as u16, rect.h as u16, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new()).unwrap();
        conn.map_window(win).unwrap();
        conn.flush().unwrap();
        win
    }

    /// Runs against a real X server (Xvfb in CI); skipped when no DISPLAY is available.
    #[test]
    fn enumerates_real_windows_with_privacy_gates() {
        if !have_display() {
            eprintln!("skipping: no X display");
            return;
        }
        let mut a = X11Adapter::connect(Environment::X11).unwrap();
        let (c2, s2) = connect_with_retry().unwrap();
        let root = c2.setup().roots[s2].root;
        let w1 = make_window(&c2, root, Rect::new(100, 120, 300, 200));
        let w2 = make_window(&c2, root, Rect::new(500, 50, 200, 150));
        c2.sync().unwrap();

        // Without permission nothing is read.
        assert!(matches!(a.windows(WindowAccess::default()), Err(DesktopError::PermissionDenied(_))));

        let list = a.windows(WindowAccess { geometry: true, active: false, titles: false }).unwrap();
        let find = |id: Window| list.iter().find(|w| w.id == id as u64).cloned();
        let i1 = find(w1).expect("w1 listed");
        assert_eq!(i1.bounds, Rect::new(100, 120, 300, 200));
        assert!(i1.title.is_none());
        assert!(find(w2).is_some());
        // Front-to-back: the later-mapped window is above the earlier one.
        let pos = |id: Window| list.iter().position(|w| w.id == id as u64).unwrap();
        assert!(pos(w2) < pos(w1));

        // A window that declares itself hidden is reported as minimized.
        c2.change_property32(PropMode::REPLACE, w1, a.atoms.wm_state, AtomEnum::ATOM, &[a.atoms.state_hidden]).unwrap();
        c2.sync().unwrap();
        let list = a.windows(WindowAccess { geometry: true, active: false, titles: false }).unwrap();
        assert_eq!(list.iter().find(|w| w.id == w1 as u64).unwrap().state, WindowState::Minimized);

        // Moving a window is visible on the next snapshot.
        c2.configure_window(w2, &ConfigureWindowAux::new().x(40).y(60)).unwrap();
        c2.sync().unwrap();
        let list = a.windows(WindowAccess { geometry: true, active: false, titles: false }).unwrap();
        assert_eq!(list.iter().find(|w| w.id == w2 as u64).unwrap().bounds.x, 40);

        // Closed windows disappear.
        c2.destroy_window(w1).unwrap();
        c2.sync().unwrap();
        let list = a.windows(WindowAccess { geometry: true, active: false, titles: false }).unwrap();
        assert!(list.iter().all(|w| w.id != w1 as u64));
        c2.destroy_window(w2).unwrap();
        c2.flush().unwrap();
    }

    #[test]
    fn monitors_and_pointer_work() {
        if !have_display() {
            return;
        }
        let mut a = X11Adapter::connect(Environment::X11).unwrap();
        let m = a.monitors().unwrap();
        assert!(!m.is_empty() && m[0].bounds.w > 0 && m[0].work_area.w > 0);
        let (x, y) = a.pointer().unwrap();
        assert!(x >= 0 && y >= 0);
        assert!(a.capabilities().window_positioning.is_usable());
    }
}
