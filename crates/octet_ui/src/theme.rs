use octet_core::{IVec2, Palette, Rgba};
use octet_gfx::FrameStyle;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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

/// Colors for one state of a button, by palette name. See `button.rs` for where each goes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ButtonLookDef {
    /// Main face color.
    pub face: String,
    /// Top edge and the glint in the top-left corner.
    pub highlight: String,
    /// Bottom rows of the face.
    pub shade: String,
    /// The visible side under the face that gives the button its depth.
    pub lip: String,
    /// 1px outline around face and lip.
    pub outline: String,
    pub text: String,
    pub text_shadow: String,
}

/// A button style: a look per state. Buttons choose a style by name; "default" is used when
/// none is given.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ButtonStyleDef {
    /// Label size multiplier: 1 for ordinary buttons, 2 for a screen's hero button.
    #[serde(default = "one")]
    pub text_scale: u32,
    /// Colors of the ring that expands from a clicked button, first frame to last. Empty
    /// uses the theme's `pop_ring`.
    #[serde(default)]
    pub ring: Vec<String>,
    pub normal: ButtonLookDef,
    pub hover: ButtonLookDef,
    pub pressed: ButtonLookDef,
    pub disabled: ButtonLookDef,
}

fn one() -> u32 {
    1
}

/// On-disk theme. Every color is a palette name, so a palette swap re-skins the UI.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ThemeDef {
    pub text: String,
    pub text_shadow: String,
    pub panel: FrameStyleDef,
    pub buttons: HashMap<String, ButtonStyleDef>,
    /// Horizontal and vertical padding between a button's face edge and its label.
    pub button_padding: IVec2,
    /// Height of the lip under a resting button, in pixels. A held button sinks by
    /// `button_depth - 1`.
    pub button_depth: i32,
    /// Ticks of the release animation (pop and ring).
    pub pop_ticks: u8,
    /// Colors of the ring that expands from a clicked button, from first to last frame.
    pub pop_ring: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct ButtonLook {
    pub face: Rgba,
    pub highlight: Rgba,
    pub shade: Rgba,
    pub lip: Rgba,
    pub outline: Rgba,
    pub text: Rgba,
    pub text_shadow: Rgba,
}

impl ButtonLook {
    fn new(d: &ButtonLookDef, p: &Palette) -> Self {
        Self {
            face: p.named(&d.face),
            highlight: p.named(&d.highlight),
            shade: p.named(&d.shade),
            lip: p.named(&d.lip),
            outline: p.named(&d.outline),
            text: p.named(&d.text),
            text_shadow: p.named(&d.text_shadow),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ButtonStyle {
    pub text_scale: u32,
    pub ring: Vec<Rgba>,
    pub normal: ButtonLook,
    pub hover: ButtonLook,
    pub pressed: ButtonLook,
    pub disabled: ButtonLook,
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub text: Rgba,
    pub text_shadow: Rgba,
    pub panel: FrameStyle,
    buttons: HashMap<String, ButtonStyle>,
    fallback: ButtonStyle,
    pub button_padding: IVec2,
    pub button_depth: i32,
    pub pop_ticks: u8,
    pub pop_ring: Vec<Rgba>,
}

impl Theme {
    pub fn new(def: &ThemeDef, p: &Palette) -> Self {
        let buttons: HashMap<String, ButtonStyle> = def
            .buttons
            .iter()
            .map(|(name, s)| {
                let style = ButtonStyle {
                    text_scale: s.text_scale.max(1),
                    ring: if s.ring.is_empty() { &def.pop_ring } else { &s.ring }.iter().map(|n| p.named(n)).collect(),
                    normal: ButtonLook::new(&s.normal, p),
                    hover: ButtonLook::new(&s.hover, p),
                    pressed: ButtonLook::new(&s.pressed, p),
                    disabled: ButtonLook::new(&s.disabled, p),
                };
                (name.clone(), style)
            })
            .collect();
        let magenta = Rgba::rgb(255, 0, 255);
        let look = ButtonLook {
            face: magenta,
            highlight: magenta,
            shade: magenta,
            lip: magenta,
            outline: Rgba::BLACK,
            text: Rgba::WHITE,
            text_shadow: Rgba::BLACK,
        };
        let fallback = buttons.get("default").cloned().unwrap_or(ButtonStyle {
            text_scale: 1,
            ring: Vec::new(),
            normal: look,
            hover: look,
            pressed: look,
            disabled: look,
        });
        Self {
            text: p.named(&def.text),
            text_shadow: p.named(&def.text_shadow),
            panel: def.panel.resolve(p),
            buttons,
            fallback,
            button_padding: def.button_padding,
            button_depth: def.button_depth.max(1),
            pop_ticks: def.pop_ticks,
            pop_ring: def.pop_ring.iter().map(|n| p.named(n)).collect(),
        }
    }

    /// Button style by name; "default" (or magenta, so it is noticed) when unknown.
    pub fn button(&self, name: Option<&str>) -> &ButtonStyle {
        match name {
            Some(n) => self.buttons.get(n).unwrap_or_else(|| {
                log::warn!("theme has no button style {n:?}");
                &self.fallback
            }),
            None => &self.fallback,
        }
    }
}
