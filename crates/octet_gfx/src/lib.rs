//! Drawing for the octet engine. Everything draws into a [`Canvas`], a CPU framebuffer at the
//! game's low "virtual" resolution. The app crate uploads it to the GPU and scales it up by an
//! integer factor. Keeping drawing on the CPU makes rendering deterministic and testable
//! without a GPU: tests render frames and compare pixels or write PNGs.

pub mod canvas;
pub mod font;
pub mod frame;
pub mod golden;

pub use canvas::Canvas;
pub use font::{BitmapFont, BitmapFontDef};
pub use frame::{FrameStyle, draw_frame};
