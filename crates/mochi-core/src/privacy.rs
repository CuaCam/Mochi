use crate::config::Config;
use mochi_desktop::WindowAccess;

/// The only place that converts user permissions into what adapters may read.
/// Titles are never requested by the application; the field exists so a future,
/// separately authorised feature has a gate to go through.
pub fn window_access(cfg: &Config) -> WindowAccess {
    WindowAccess { geometry: cfg.window_metadata_allowed(), active: cfg.active_window_allowed(), titles: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_grants_nothing_and_titles_never() {
        assert_eq!(window_access(&Config::default()), WindowAccess::default());
        let mut c = Config::default();
        c.privacy.desktop_awareness = true;
        c.privacy.window_metadata = true;
        c.privacy.active_window = true;
        let a = window_access(&c);
        assert!(a.geometry && a.active && !a.titles);
    }
}
