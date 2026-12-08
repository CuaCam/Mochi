//! Procedural character renderer.
//!
//! All geometry is generated from the serialized [`mochi_character::Appearance`]
//! and cached per appearance. Each frame only applies transforms driven by the
//! animation [`mochi_anim::Frame`], so rendering never touches raster assets.

mod draw;
mod parts;
mod renderer;
mod sprite;
mod sprite_mochi;
mod shapes;

pub use renderer::{hit_test, Renderer, View};
pub use shapes::CHARACTER_HEIGHT_UNITS;
