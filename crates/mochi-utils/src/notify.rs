//! Notification policy: per-category switches, quiet hours and rate limiting, so
//! the character never nags. Delivery (bubble, OS toast) is up to the caller.

use crate::UtilityEvent;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Category {
    Reminder,
    Focus,
    Break,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotifyConfig {
    pub enabled: bool,
    pub reminders: bool,
    pub focus: bool,
    pub breaks: bool,
    /// Minimum seconds between non-reminder notifications.
    pub min_interval_secs: f32,
    pub quiet_start_hour: f32,
    pub quiet_end_hour: f32,
    pub quiet_hours_enabled: bool,
}

impl Default for NotifyConfig {
    fn default() -> Self {
        Self { enabled: true, reminders: true, focus: true, breaks: true, min_interval_secs: 120.0, quiet_start_hour: 22.0, quiet_end_hour: 7.0, quiet_hours_enabled: true }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    pub text: String,
    pub category: Category,
}

pub struct NotificationCenter {
    pub cfg: NotifyConfig,
    last_non_reminder: Option<f64>,
}

impl NotificationCenter {
    pub fn new(cfg: NotifyConfig) -> Self {
        Self { cfg, last_non_reminder: None }
    }

    /// Decide whether to show `ev` now. `now` is monotonic seconds, `hour` the local hour.
    /// Explicit user reminders always bypass rate limiting but still respect switches and quiet hours.
    pub fn filter(&mut self, ev: &UtilityEvent, now: f64, hour: f32) -> Option<Notification> {
        let c = &self.cfg;
        if !c.enabled {
            return None;
        }
        let cat = ev.category();
        let allowed = match cat {
            Category::Reminder => c.reminders,
            Category::Focus => c.focus,
            Category::Break => c.breaks,
        };
        if !allowed {
            return None;
        }
        if c.quiet_hours_enabled && crate::clock::in_hour_range(hour, c.quiet_start_hour, c.quiet_end_hour) {
            return None;
        }
        if cat != Category::Reminder {
            if let Some(t) = self.last_non_reminder {
                if now - t < c.min_interval_secs as f64 {
                    return None;
                }
            }
            self.last_non_reminder = Some(now);
        }
        Some(Notification { text: describe(ev), category: cat })
    }
}

pub fn describe(ev: &UtilityEvent) -> String {
    use crate::pomodoro::Phase;
    match ev {
        UtilityEvent::Reminder { text, .. } => text.clone(),
        UtilityEvent::PomodoroPhaseStarted(Phase::Work) => "Focus time! Let's go.".into(),
        UtilityEvent::PomodoroPhaseStarted(Phase::ShortBreak) => "Short break. Stretch a little?".into(),
        UtilityEvent::PomodoroPhaseStarted(Phase::LongBreak) => "Long break. You earned it!".into(),
        UtilityEvent::PomodoroFinished { completed_work_sessions } => format!("All done: {completed_work_sessions} sessions. Great job!"),
        UtilityEvent::FocusEnded { minutes } => format!("Focus session over ({minutes} min)."),
        UtilityEvent::BreakSuggested { minutes_active } => format!("You've been at it for {minutes_active} min. Time for a break?"),
    }
}

/// Suggests a break after continuous activity. Fed with elapsed time only; it does
/// not observe what the user is doing.
pub struct BreakReminder {
    pub interval_min: f32,
    elapsed: f32,
}

impl BreakReminder {
    pub fn new(interval_min: f32) -> Self {
        Self { interval_min: interval_min.clamp(10.0, 240.0), elapsed: 0.0 }
    }
    pub fn tick(&mut self, dt: f32) -> Option<UtilityEvent> {
        self.elapsed += dt;
        if self.elapsed >= self.interval_min * 60.0 {
            self.elapsed = 0.0;
            Some(UtilityEvent::BreakSuggested { minutes_active: self.interval_min as u32 })
        } else {
            None
        }
    }
    pub fn reset(&mut self) {
        self.elapsed = 0.0;
    }
}

/// A focus session independent of pomodoro cycles: a single timed block.
pub struct FocusSession {
    minutes: u32,
    remaining: f32,
    active: bool,
}

impl FocusSession {
    pub fn new() -> Self {
        Self { minutes: 0, remaining: 0.0, active: false }
    }
    pub fn start(&mut self, minutes: u32) {
        self.minutes = minutes.clamp(1, 480);
        self.remaining = self.minutes as f32 * 60.0;
        self.active = true;
    }
    pub fn cancel(&mut self) {
        self.active = false;
    }
    pub fn is_active(&self) -> bool {
        self.active
    }
    pub fn tick(&mut self, dt: f32) -> Option<UtilityEvent> {
        if !self.active {
            return None;
        }
        self.remaining -= dt;
        if self.remaining <= 0.0 {
            self.active = false;
            return Some(UtilityEvent::FocusEnded { minutes: self.minutes });
        }
        None
    }
}

impl Default for FocusSession {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brk() -> UtilityEvent {
        UtilityEvent::BreakSuggested { minutes_active: 50 }
    }

    #[test]
    fn rate_limits_non_reminders_but_not_reminders() {
        let mut n = NotificationCenter::new(NotifyConfig { quiet_hours_enabled: false, ..NotifyConfig::default() });
        assert!(n.filter(&brk(), 0.0, 12.0).is_some());
        assert!(n.filter(&brk(), 30.0, 12.0).is_none());
        assert!(n.filter(&brk(), 130.0, 12.0).is_some());
        let r = UtilityEvent::Reminder { id: 1, text: "call mom".into() };
        assert!(n.filter(&r, 131.0, 12.0).is_some());
        assert!(n.filter(&r, 131.5, 12.0).is_some());
    }

    #[test]
    fn switches_and_quiet_hours() {
        let mut n = NotificationCenter::new(NotifyConfig::default());
        assert!(n.filter(&brk(), 0.0, 23.0).is_none(), "quiet hours");
        n.cfg.breaks = false;
        assert!(n.filter(&brk(), 0.0, 12.0).is_none());
        n.cfg.enabled = false;
        let r = UtilityEvent::Reminder { id: 1, text: "x".into() };
        assert!(n.filter(&r, 0.0, 12.0).is_none());
    }

    #[test]
    fn break_reminder_and_focus_session() {
        let mut b = BreakReminder::new(10.0);
        assert!(b.tick(599.0).is_none());
        assert!(b.tick(2.0).is_some());
        assert!(b.tick(10.0).is_none());
        let mut f = FocusSession::new();
        assert!(f.tick(10.0).is_none());
        f.start(1);
        assert!(f.tick(30.0).is_none());
        assert_eq!(f.tick(31.0), Some(UtilityEvent::FocusEnded { minutes: 1 }));
        assert!(!f.is_active());
    }
}
