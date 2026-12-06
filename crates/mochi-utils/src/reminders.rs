use crate::UtilityEvent;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reminder {
    pub id: u64,
    pub text: String,
    /// Next due time, unix seconds.
    pub due: i64,
    /// If set, the reminder repeats with this period (seconds, >= 60).
    pub repeat_secs: Option<i64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Reminders {
    items: Vec<Reminder>,
    next_id: u64,
}

pub const MAX_TEXT: usize = 200;
pub const MAX_REMINDERS: usize = 200;

impl Reminders {
    pub fn add(&mut self, text: &str, due: i64, repeat_secs: Option<i64>) -> Result<u64, &'static str> {
        let text: String = text.trim().chars().take(MAX_TEXT).collect();
        if text.is_empty() {
            return Err("reminder text is empty");
        }
        if self.items.len() >= MAX_REMINDERS {
            return Err("too many reminders");
        }
        if matches!(repeat_secs, Some(r) if r < 60) {
            return Err("repeat interval must be at least 60 seconds");
        }
        self.next_id += 1;
        self.items.push(Reminder { id: self.next_id, text, due, repeat_secs });
        Ok(self.next_id)
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let n = self.items.len();
        self.items.retain(|r| r.id != id);
        self.items.len() != n
    }

    pub fn list(&self) -> &[Reminder] {
        &self.items
    }

    /// Fire everything due at `now`. One-shot reminders are removed; repeating ones
    /// are rescheduled strictly into the future, so a long suspend yields one
    /// notification rather than a burst.
    pub fn poll(&mut self, now: i64) -> Vec<UtilityEvent> {
        let mut out = Vec::new();
        for r in &mut self.items {
            if r.due <= now {
                out.push(UtilityEvent::Reminder { id: r.id, text: r.text.clone() });
                if let Some(p) = r.repeat_secs {
                    let missed = (now - r.due) / p + 1;
                    r.due += missed * p;
                }
            }
        }
        self.items.retain(|r| r.repeat_secs.is_some() || r.due > now);
        out
    }

    /// Seconds until the next reminder, so the app can sleep instead of polling.
    pub fn next_due_in(&self, now: i64) -> Option<i64> {
        self.items.iter().map(|r| (r.due - now).max(0)).min()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(s: &str) -> Option<Self> {
        serde_json::from_str(s).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_shot_fires_once() {
        let mut r = Reminders::default();
        r.add("drink water", 100, None).unwrap();
        assert!(r.poll(99).is_empty());
        assert_eq!(r.poll(100).len(), 1);
        assert!(r.poll(200).is_empty());
        assert!(r.list().is_empty());
    }

    #[test]
    fn repeating_reschedules_into_future_without_burst() {
        let mut r = Reminders::default();
        r.add("stretch", 100, Some(60)).unwrap();
        assert_eq!(r.poll(100 + 60 * 50).len(), 1);
        assert!(r.list()[0].due > 100 + 60 * 50);
        assert!(r.poll(100 + 60 * 50).is_empty());
    }

    #[test]
    fn validation() {
        let mut r = Reminders::default();
        assert!(r.add("   ", 1, None).is_err());
        assert!(r.add("x", 1, Some(5)).is_err());
        let long = "é".repeat(500);
        let id = r.add(&long, 1, None).unwrap();
        assert_eq!(r.list()[0].text.chars().count(), MAX_TEXT);
        assert!(r.remove(id));
        assert!(!r.remove(id));
    }

    #[test]
    fn next_due_and_persistence() {
        let mut r = Reminders::default();
        assert_eq!(r.next_due_in(0), None);
        r.add("a", 50, None).unwrap();
        r.add("b", 20, None).unwrap();
        assert_eq!(r.next_due_in(10), Some(10));
        let back = Reminders::from_json(&r.to_json()).unwrap();
        assert_eq!(back.list().len(), 2);
        assert!(Reminders::from_json("{").is_none());
    }
}
