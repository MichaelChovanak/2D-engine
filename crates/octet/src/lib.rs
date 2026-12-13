//! octet: a small 2D pixel-art engine. Games depend on this crate only.
//!
//! Start with docs/architecture.md at the repository root.

pub use octet_app as app;
pub use octet_core as core;
pub use octet_fx as fx;
pub use octet_gfx as gfx;
pub use octet_ui as ui;

/// Engine-provided default assets: a 16-color palette, a 5x7 font and a UI theme. Each is
/// embedded, and its on-disk path is given so games can hot-reload it during development.
pub mod assets {
    /// Directory holding the engine's default assets in a source checkout.
    pub const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/engine");
    pub const PALETTE: &str = include_str!("../../../assets/engine/palette_default.ron");
    pub const FONT_5X7: &str = include_str!("../../../assets/engine/font_5x7.ron");
    pub const THEME: &str = include_str!("../../../assets/engine/theme_default.ron");

    pub fn path(file: &str) -> std::path::PathBuf {
        std::path::Path::new(DIR).join(file)
    }
}

pub mod prelude {
    pub use octet_app::{AppConfig, Ctx, Game, Headless, Script, Step};
    pub use octet_core::{FixedStep, IVec2, Input, Key, Palette, PaletteDef, Rect, Rgba, Rng, Vec2, Watched};
    pub use octet_fx::{ParticlePreset, ParticlePresetDef, Particles, Shake};
    pub use octet_gfx::{BitmapFont, BitmapFontDef, Canvas, FrameStyle, draw_frame};
    pub use octet_ui::{Popups, Theme, ThemeDef, Ui, UiDef, UiEvent};
}
