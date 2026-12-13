//! Core types shared by every octet crate. No windowing or GPU code lives here.

pub mod asset;
pub mod color;
pub mod math;
pub mod rng;
pub mod time;

pub use asset::{AssetError, Watched, load_ron, parse_ron};
pub use color::{Palette, PaletteDef, Rgba};
pub use math::{IVec2, Rect, Vec2};
pub use rng::Rng;
pub use time::FixedStep;
pub mod input;
pub use input::{Input, Key, Pointer};
