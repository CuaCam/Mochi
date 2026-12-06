use crate::UtilityEvent;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Work,
    ShortBreak,
    LongBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PomodoroConfig {
    pub work_min: f32,
    pub short_break_min: f32,
    pub long_break_min: f32,
    /// Long break after this many work sessions.
    pub sessions_until_long: u32,
    /// Stop after this many work sessions (0 = run until stopped).
    pub total_sessions: u32,
}

impl Default for PomodoroConfig {
    fn default() -> Self {
        Self { work_min: 25.0, short_break_min: 5.0, long_break_min: 15.0, sessions_until_long: 4, total_sessions: 0 }
    }
}

impl PomodoroConfig {
    pub fn sanitized(mut self) -> Self {
        self.work_min = self.work_min.clamp(1.0, 180.0);
        self.short_break_min = self.short_break_min.clamp(1.0, 60.0);
        self.long_break_min = self.long_break_min.clamp(1.0, 120.0);
        self.sessions_until_long = self.sessions_until_long.clamp(1, 12);
        self
    }
}

#[derive(Debug)]
pub struct Pomodoro {
    cfg: PomodoroConfig,
    running: bool,
    paused: bool,
    phase: Phase,
    remaining: f32,
    completed: u32,
}

impl Pomodoro {
    pub fn new(cfg: PomodoroConfig) -> Self {
        let cfg = cfg.sanitized();
        Self { cfg, running: false, paused: false, phase: Phase::Work, remaining: cfg.work_min * 60.0, completed: 0 }
    }

    pub fn is_running(&self) -> bool {
        self.running && !self.paused
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn remaining_secs(&self) -> f32 {
        self.remaining
    }
    pub fn completed(&self) -> u32 {
        self.completed
    }
    /// True while the user should be focusing (used to enable focus mode).
    pub fn focus_active(&self) -> bool {
        self.is_running() && self.phase == Phase::Work
    }

    pub fn start(&mut self) -> Vec<UtilityEvent> {
        *self = Pomodoro::new(self.cfg);
        self.running = true;
        vec![UtilityEvent::PomodoroPhaseStarted(Phase::Work)]
    }

    pub fn pause(&mut self) {
        if self.running {
            self.paused = true;
        }
    }
    pub fn resume(&mut self) {
        self.paused = false;
    }
    pub fn stop(&mut self) {
        self.running = false;
        self.paused = false;
    }

    fn phase_len(&self, p: Phase) -> f32 {
        60.0 * match p {
            Phase::Work => self.cfg.work_min,
            Phase::ShortBreak => self.cfg.short_break_min,
            Phase::LongBreak => self.cfg.long_break_min,
        }
    }

    /// Advance by `dt` seconds. Large gaps (suspend/resume) advance at most one phase
    /// per call so the user is not spammed with transitions.
    pub fn tick(&mut self, dt: f32) -> Vec<UtilityEvent> {
        let mut ev = Vec::new();
        if !self.is_running() {
            return ev;
        }
        self.remaining -= dt.max(0.0);
        if self.remaining > 0.0 {
            return ev;
        }
        match self.phase {
            Phase::Work => {
                self.completed += 1;
                if self.cfg.total_sessions > 0 && self.completed >= self.cfg.total_sessions {
                    self.running = false;
                    ev.push(UtilityEvent::PomodoroFinished { completed_work_sessions: self.completed });
                    return ev;
                }
                self.phase = if self.completed.is_multiple_of(self.cfg.sessions_until_long) { Phase::LongBreak } else { Phase::ShortBreak };
            }
            Phase::ShortBreak | Phase::LongBreak => self.phase = Phase::Work,
        }
        self.remaining = self.phase_len(self.phase);
        ev.push(UtilityEvent::PomodoroPhaseStarted(self.phase));
        ev
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> PomodoroConfig {
        PomodoroConfig { work_min: 1.0, short_break_min: 1.0, long_break_min: 2.0, sessions_until_long: 2, total_sessions: 0 }
    }

    #[test]
    fn full_cycle_with_long_break() {
        let mut p = Pomodoro::new(cfg());
        assert!(p.tick(1000.0).is_empty(), "idle timer must not advance");
        p.start();
        assert!(p.focus_active());
        assert_eq!(p.tick(61.0), vec![UtilityEvent::PomodoroPhaseStarted(Phase::ShortBreak)]);
        assert!(!p.focus_active());
        assert_eq!(p.tick(61.0), vec![UtilityEvent::PomodoroPhaseStarted(Phase::Work)]);
        assert_eq!(p.tick(61.0), vec![UtilityEvent::PomodoroPhaseStarted(Phase::LongBreak)]);
        assert_eq!(p.completed(), 2);
    }

    #[test]
    fn pause_freezes_time() {
        let mut p = Pomodoro::new(cfg());
        p.start();
        p.pause();
        assert!(p.tick(500.0).is_empty());
        assert!((p.remaining_secs() - 60.0).abs() < 0.01);
        p.resume();
        assert!(!p.tick(61.0).is_empty());
    }

    #[test]
    fn finishes_after_total_sessions() {
        let mut p = Pomodoro::new(PomodoroConfig { total_sessions: 1, ..cfg() });
        p.start();
        assert_eq!(p.tick(61.0), vec![UtilityEvent::PomodoroFinished { completed_work_sessions: 1 }]);
        assert!(!p.is_running());
    }

    #[test]
    fn huge_gap_advances_one_phase_only() {
        let mut p = Pomodoro::new(cfg());
        p.start();
        assert_eq!(p.tick(86_400.0).len(), 1);
    }

    #[test]
    fn config_is_clamped() {
        let p = Pomodoro::new(PomodoroConfig { work_min: -5.0, short_break_min: 0.0, long_break_min: 9999.0, sessions_until_long: 0, total_sessions: 0 });
        assert!(p.remaining_secs() >= 60.0);
    }
}
