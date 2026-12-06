#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    X11,
    /// `xwayland` is true when an X server is also reachable (DISPLAY set), which lets
    /// the app run through XWayland with full window positioning.
    Wayland { xwayland: bool },
    Windows,
    MacOs,
    Unknown,
}

/// Pure decision function so it can be unit-tested without touching the process environment.
pub fn classify(os: &str, xdg_session_type: Option<&str>, wayland_display: Option<&str>, display: Option<&str>) -> Environment {
    match os {
        "windows" => Environment::Windows,
        "macos" => Environment::MacOs,
        "linux" | "freebsd" | "openbsd" | "netbsd" => {
            let has = |v: Option<&str>| v.map(|s| !s.is_empty()).unwrap_or(false);
            let wayland = has(wayland_display) || xdg_session_type == Some("wayland");
            if wayland {
                Environment::Wayland { xwayland: has(display) }
            } else if has(display) {
                Environment::X11
            } else {
                Environment::Unknown
            }
        }
        _ => Environment::Unknown,
    }
}

pub fn detect_environment() -> Environment {
    let get = |k: &str| std::env::var(k).ok();
    classify(
        std::env::consts::OS,
        get("XDG_SESSION_TYPE").as_deref(),
        get("WAYLAND_DISPLAY").as_deref(),
        get("DISPLAY").as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_environments() {
        assert_eq!(classify("windows", None, None, None), Environment::Windows);
        assert_eq!(classify("macos", None, None, None), Environment::MacOs);
        assert_eq!(classify("linux", Some("x11"), None, Some(":0")), Environment::X11);
        assert_eq!(classify("linux", Some("wayland"), Some("wayland-0"), Some(":0")), Environment::Wayland { xwayland: true });
        assert_eq!(classify("linux", Some("wayland"), Some("wayland-0"), None), Environment::Wayland { xwayland: false });
        assert_eq!(classify("linux", None, None, Some(":99")), Environment::X11);
        assert_eq!(classify("linux", None, None, Some("")), Environment::Unknown);
    }
}
