//! Adaptive frame pacing. The governor only decides *how often to wake up*; the
//! app additionally skips rendering whenever the frame would be identical.

use crate::config::Performance;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerfState {
    /// Full animation (walking, gestures, springs still moving).
    Active,
    /// Standing still; wake rarely.
    Idle,
    Sleeping,
    /// Hidden or covered by a fullscreen app.
    Background,
    /// User is hovering/dragging: highest responsiveness.
    Interactive,
}

#[derive(Debug, Clone, Copy)]
pub struct PerfInputs {
    pub hidden_or_covered: bool,
    pub pointer_engaged: bool,
    pub sleeping: bool,
    pub animating: bool,
    pub seconds_since_activity: f32,
}

pub fn classify(i: &PerfInputs) -> PerfState {
    if i.hidden_or_covered {
        PerfState::Background
    } else if i.pointer_engaged {
        PerfState::Interactive
    } else if i.sleeping && !i.animating {
        PerfState::Sleeping
    } else if i.animating || i.seconds_since_activity < 1.5 {
        PerfState::Active
    } else {
        PerfState::Idle
    }
}

/// Time to the next wake-up for `state`. Background uses a slow heartbeat so the app
/// can still notice that it should come back (never zero-cost busy waiting).
pub fn interval(state: PerfState, cfg: &Performance) -> Duration {
    let fps = if !cfg.adaptive {
        cfg.active_fps
    } else {
        match state {
            PerfState::Active | PerfState::Interactive => cfg.active_fps,
            PerfState::Idle => cfg.idle_fps,
            PerfState::Sleeping => cfg.sleeping_fps,
            PerfState::Background => 1.0,
        }
    };
    Duration::from_secs_f32(1.0 / fps.max(0.5))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> PerfInputs {
        PerfInputs { hidden_or_covered: false, pointer_engaged: false, sleeping: false, animating: false, seconds_since_activity: 100.0 }
    }

    #[test]
    fn states_follow_inputs_with_correct_priority() {
        assert_eq!(classify(&base()), PerfState::Idle);
        assert_eq!(classify(&PerfInputs { animating: true, ..base() }), PerfState::Active);
        assert_eq!(classify(&PerfInputs { sleeping: true, ..base() }), PerfState::Sleeping);
        assert_eq!(classify(&PerfInputs { pointer_engaged: true, sleeping: true, ..base() }), PerfState::Interactive);
        assert_eq!(classify(&PerfInputs { hidden_or_covered: true, pointer_engaged: true, ..base() }), PerfState::Background);
    }

    #[test]
    fn intervals_shrink_with_activity() {
        let cfg = Performance::default();
        assert!(interval(PerfState::Active, &cfg) < interval(PerfState::Idle, &cfg));
        assert!(interval(PerfState::Idle, &cfg) < interval(PerfState::Sleeping, &cfg));
        assert!(interval(PerfState::Sleeping, &cfg) <= interval(PerfState::Background, &cfg));
        let fixed = Performance { adaptive: false, ..cfg };
        assert_eq!(interval(PerfState::Sleeping, &fixed), interval(PerfState::Active, &fixed));
    }
}
