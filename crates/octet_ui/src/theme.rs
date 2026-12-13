use octet_core::{IVec2, Palette, Rgba};
use octet_gfx::FrameStyle;
use serde::{Deserialize, Serialize};

/// A frame style by palette color names.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FrameStyleDef {
    pub fill: String,
    pub border: String,
    pub highlight: String,
    pub shadow: String,
}

impl FrameStyleDef {
    fn resolve(&self, p: &Palette) -> FrameStyle {
        FrameStyle {
            fill: p.named(&self.fill),
            border: p.named(&self.border),
            highlight: p.named(&self.highlight),
            shadow: p.named(&self.shadow),
        }
    }
}

/// On-disk theme. Every color is a palette name, so a palette swap re-skins the UI.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ThemeDef {
    pub text: String,
    pub text_shadow: String,
    pub text_disabled: String,
    pub panel: FrameStyleDef,
    pub button: FrameStyleDef,
    pub button_hover: FrameStyleDef,
    pub button_pressed: FrameStyleDef,
    /// Brief highlight after a click.
    pub button_flash: FrameStyleDef,
    /// Horizontal and vertical padding between a button's frame and its label.
    pub button_padding: IVec2,
    /// Ticks the click flash lasts.
    pub flash_ticks: u8,
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub text: Rgba,
    pub text_shadow: Rgba,
    pub text_disabled: Rgba,
    pub panel: FrameStyle,
    pub button: FrameStyle,
    pub button_hover: FrameStyle,
    pub button_pressed: FrameStyle,
    pub button_flash: FrameStyle,
    pub button_padding: IVec2,
    pub flash_ticks: u8,
}

impl Theme {
    pub fn new(def: &ThemeDef, p: &Palette) -> Self {
        Self {
            text: p.named(&def.text),
            text_shadow: p.named(&def.text_shadow),
            text_disabled: p.named(&def.text_disabled),
            panel: def.panel.resolve(p),
            button: def.button.resolve(p),
            button_hover: def.button_hover.resolve(p),
            button_pressed: def.button_pressed.resolve(p),
            button_flash: def.button_flash.resolve(p),
            button_padding: def.button_padding,
            flash_ticks: def.flash_ticks,
        }
    }
}
