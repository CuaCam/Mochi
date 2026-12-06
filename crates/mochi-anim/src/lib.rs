//! Animation engine: pose model, procedural clips, state machine, blending and
//! spring-based secondary motion. Contains no rendering or platform code.

pub mod clips;
pub mod controller;
pub mod pose;
pub mod spring;

pub use clips::{BaseState, Gesture};
pub use controller::{AnimController, Expression, Frame, Rejected, Secondary};
pub use pose::{mask, Pose};
