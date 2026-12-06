//! Interaction memory: small, local, user-clearable. Stores counters and an
//! hour-of-day histogram only, never content of any kind.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Interaction {
    Click,
    Pet,
    Drag,
    CursorPlay,
    Ignored,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub clicks: u32,
    pub pets: u32,
    pub drags: u32,
    pub cursor_plays: u32,
    pub ignored: u32,
    /// Interaction counts by local hour, to learn when the user is around.
    pub by_hour: [u32; 24],
    #[serde(skip)]
    recent_drag_window: u32,
}

impl Memory {
    pub fn record(&mut self, kind: Interaction, hour: f32) {
        let c = match kind {
            Interaction::Click => &mut self.clicks,
            Interaction::Pet => &mut self.pets,
            Interaction::Drag => {
                self.recent_drag_window += 1;
                &mut self.drags
            }
            Interaction::CursorPlay => &mut self.cursor_plays,
            Interaction::Ignored => &mut self.ignored,
        };
        *c = c.saturating_add(1);
        if kind != Interaction::Ignored {
            let h = (hour.rem_euclid(24.0)) as usize;
            self.by_hour[h.min(23)] = self.by_hour[h.min(23)].saturating_add(1);
        }
        if !matches!(kind, Interaction::Drag) {
            self.recent_drag_window = self.recent_drag_window.saturating_sub(1);
        }
    }

    pub fn recent_drags(&self) -> u32 {
        self.recent_drag_window
    }

    pub fn total(&self) -> u32 {
        self.clicks + self.pets + self.drags + self.cursor_plays + self.ignored
    }

    pub fn clear(&mut self) {
        *self = Memory::default();
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(s: &str) -> Option<Memory> {
        serde_json::from_str(s).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_clears() {
        let mut m = Memory::default();
        m.record(Interaction::Click, 13.5);
        m.record(Interaction::Pet, 25.0);
        assert_eq!(m.total(), 2);
        assert_eq!(m.by_hour[13], 1);
        assert_eq!(m.by_hour[1], 1);
        m.clear();
        assert_eq!(m.total(), 0);
    }

    #[test]
    fn json_roundtrip_and_garbage() {
        let mut m = Memory::default();
        m.record(Interaction::Drag, 9.0);
        let back = Memory::from_json(&m.to_json()).unwrap();
        assert_eq!(back.drags, 1);
        assert!(Memory::from_json("garbage").is_none());
    }
}
