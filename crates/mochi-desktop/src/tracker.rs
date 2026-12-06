//! Turns successive window snapshots into events (opened, closed, moved, ...).
//! Pure logic, shared by all adapters.

use crate::{WindowInfo, WindowState};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum WindowEvent {
    Opened(u64),
    Closed(u64),
    Moved(u64),
    Minimized(u64),
    Restored(u64),
    ActiveChanged(Option<u64>),
}

#[derive(Default)]
pub struct WindowTracker {
    known: HashMap<u64, WindowInfo>,
    active: Option<u64>,
    primed: bool,
}

impl WindowTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn windows(&self) -> impl Iterator<Item = &WindowInfo> {
        self.known.values()
    }

    /// Compare against the previous snapshot. The very first snapshot produces no
    /// events, so starting the app does not look like a flood of new windows.
    pub fn update(&mut self, snapshot: &[WindowInfo]) -> Vec<WindowEvent> {
        let mut events = Vec::new();
        let new_active = snapshot.iter().find(|w| w.is_active).map(|w| w.id);
        if self.primed {
            for w in snapshot {
                match self.known.get(&w.id) {
                    None => events.push(WindowEvent::Opened(w.id)),
                    Some(old) => {
                        if old.state != WindowState::Minimized && w.state == WindowState::Minimized {
                            events.push(WindowEvent::Minimized(w.id));
                        } else if old.state == WindowState::Minimized && w.state != WindowState::Minimized {
                            events.push(WindowEvent::Restored(w.id));
                        } else if old.bounds != w.bounds {
                            events.push(WindowEvent::Moved(w.id));
                        }
                    }
                }
            }
            for id in self.known.keys() {
                if !snapshot.iter().any(|w| w.id == *id) {
                    events.push(WindowEvent::Closed(*id));
                }
            }
            if new_active != self.active {
                events.push(WindowEvent::ActiveChanged(new_active));
            }
        }
        self.known = snapshot.iter().map(|w| (w.id, w.clone())).collect();
        self.active = new_active;
        self.primed = true;
        events.sort_by_key(|e| match e {
            WindowEvent::Closed(id) | WindowEvent::Opened(id) | WindowEvent::Moved(id) | WindowEvent::Minimized(id) | WindowEvent::Restored(id) => *id,
            WindowEvent::ActiveChanged(_) => u64::MAX,
        });
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rect;

    fn w(id: u64, x: i32, state: WindowState, active: bool) -> WindowInfo {
        WindowInfo { id, bounds: Rect::new(x, 0, 100, 100), state, is_active: active, title: None }
    }

    #[test]
    fn first_snapshot_is_silent_then_events_flow() {
        let mut t = WindowTracker::new();
        assert!(t.update(&[w(1, 0, WindowState::Normal, true)]).is_empty());
        let ev = t.update(&[w(1, 50, WindowState::Normal, false), w(2, 0, WindowState::Normal, true)]);
        assert_eq!(ev, vec![WindowEvent::Moved(1), WindowEvent::Opened(2), WindowEvent::ActiveChanged(Some(2))]);
        let ev = t.update(&[w(2, 0, WindowState::Minimized, false)]);
        assert_eq!(ev, vec![WindowEvent::Closed(1), WindowEvent::Minimized(2), WindowEvent::ActiveChanged(None)]);
        let ev = t.update(&[w(2, 0, WindowState::Normal, false)]);
        assert_eq!(ev, vec![WindowEvent::Restored(2)]);
        assert!(t.update(&[w(2, 0, WindowState::Normal, false)]).is_empty());
    }
}
