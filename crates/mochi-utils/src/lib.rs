//! Productivity modules. They are independent of the behaviour engine and take
//! time as an argument, so they are deterministic and unit-testable. They only
//! emit [`UtilityEvent`]s; the app decides how the character expresses them.

pub mod clock;
pub mod notify;
pub mod pomodoro;
pub mod reminders;

#[derive(Debug, Clone, PartialEq)]
pub enum UtilityEvent {
    Reminder { id: u64, text: String },
    PomodoroPhaseStarted(pomodoro::Phase),
    PomodoroFinished { completed_work_sessions: u32 },
    FocusEnded { minutes: u32 },
    BreakSuggested { minutes_active: u32 },
}

impl UtilityEvent {
    pub fn category(&self) -> notify::Category {
        match self {
            UtilityEvent::Reminder { .. } => notify::Category::Reminder,
            UtilityEvent::PomodoroPhaseStarted(_) | UtilityEvent::PomodoroFinished { .. } | UtilityEvent::FocusEnded { .. } => notify::Category::Focus,
            UtilityEvent::BreakSuggested { .. } => notify::Category::Break,
        }
    }
}
