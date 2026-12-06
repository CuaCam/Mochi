use crate::*;

/// Used where no cross-window information can be obtained (native Wayland without
/// XWayland, unknown systems, or a platform adapter that failed to start). The app
/// then falls back to screen-edge behaviour only.
pub struct NullAdapter {
    env: Environment,
    caps: Capabilities,
}

impl NullAdapter {
    pub fn new(env: Environment) -> Self {
        let (why_windows, why_pos, why_pointer) = match env {
            Environment::Wayland { .. } => (
                "Wayland does not let applications see other windows",
                "Wayland does not let applications position their own windows",
                "Wayland does not expose the global pointer to applications",
            ),
            Environment::MacOs => (
                "macOS adapter not implemented yet (needs Accessibility permission)",
                "macOS adapter not implemented yet",
                "macOS adapter not implemented yet",
            ),
            _ => ("no supported display server detected", "no supported display server detected", "no supported display server detected"),
        };
        let caps = Capabilities {
            window_enumeration: Support::No(why_windows),
            active_window: Support::No(why_windows),
            pointer_position: Support::No(why_pointer),
            window_positioning: Support::No(why_pos),
            always_on_top: Support::Partial("depends on the compositor; not guaranteed"),
            click_through: Support::Partial("depends on the compositor"),
            transparency: Support::Partial("depends on the compositor"),
            monitors: Support::Partial("reported by the windowing toolkit only"),
        };
        Self { env, caps }
    }
}

impl DesktopAdapter for NullAdapter {
    fn environment(&self) -> Environment {
        self.env
    }
    fn capabilities(&self) -> &Capabilities {
        &self.caps
    }
    fn monitors(&mut self) -> Result<Vec<Monitor>, DesktopError> {
        Err(DesktopError::Unsupported("monitor enumeration requires a platform adapter"))
    }
    fn windows(&mut self, _access: WindowAccess) -> Result<Vec<WindowInfo>, DesktopError> {
        Err(DesktopError::Unsupported("window tracking unavailable"))
    }
    fn pointer(&mut self) -> Result<(i32, i32), DesktopError> {
        Err(DesktopError::Unsupported("global pointer unavailable"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wayland_reports_limits_and_never_pretends() {
        let mut a = NullAdapter::new(Environment::Wayland { xwayland: false });
        assert!(!a.capabilities().window_enumeration.is_usable());
        assert!(matches!(a.windows(WindowAccess { geometry: true, active: true, titles: true }), Err(DesktopError::Unsupported(_))));
        assert!(a.pointer().is_err());
        assert!(a.capabilities().describe().iter().any(|l| l.contains("Wayland")));
    }
}
