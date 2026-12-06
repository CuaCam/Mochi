//! Character data model for Mochi. Pure data: no rendering, no platform code.

pub mod color;
pub mod generate;
pub mod model;
pub mod presets;
pub mod skin;
pub mod store;

pub use color::Rgb;
pub use model::*;
