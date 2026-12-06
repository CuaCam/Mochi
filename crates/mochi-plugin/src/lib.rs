//! Plugin system.
//!
//! * **Script plugins** run inside an embedded interpreter (rhai) with no file,
//!   network, module or clock access, hard operation/time/size limits, and only the
//!   host functions the user granted.
//! * **Native plugins** run as separate processes and talk JSON-lines over stdio.
//!   They never get in-process access to the host, a crash only kills that
//!   process, and every request is checked against the granted permissions.
//!
//! Nothing runs without an explicit, per-plugin, per-manifest-version user grant.

pub mod grants;
pub mod manifest;
pub mod native;
pub mod script;

use serde::{Deserialize, Serialize};

/// Plugin API version implemented by this host (`major.minor`).
pub const HOST_API: (u32, u32) = (1, 0);

/// What a plugin asks the host to do. The host validates and applies these;
/// plugins cannot act directly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    Log { text: String },
    Say { text: String },
    Action { name: String },
    Gesture { name: String },
    Expression { name: String },
    RegisterAction { name: String, weight: f32 },
}

pub const MAX_TEXT_LEN: usize = 200;
pub const MAX_COMMANDS_PER_CALL: usize = 32;

impl Command {
    pub fn required_permission(&self) -> Option<manifest::Permission> {
        use manifest::Permission::*;
        match self {
            Command::Log { .. } => None,
            Command::Say { .. } => Some(Interaction),
            Command::Action { .. } => Some(CharacterAction),
            Command::Gesture { .. } | Command::Expression { .. } => Some(Animation),
            Command::RegisterAction { .. } => Some(Behavior),
        }
    }

    /// Clamp text and numeric fields to safe values.
    pub fn sanitized(mut self) -> Self {
        let cut = |s: &mut String| *s = s.chars().filter(|c| !c.is_control()).take(MAX_TEXT_LEN).collect();
        match &mut self {
            Command::Log { text } | Command::Say { text } => cut(text),
            Command::Action { name } | Command::Gesture { name } | Command::Expression { name } => cut(name),
            Command::RegisterAction { name, weight } => {
                cut(name);
                *weight = if weight.is_finite() { weight.clamp(0.0, 5.0) } else { 0.0 };
            }
        }
        self
    }
}
