//! Colors and palettes. Games pick colors from a [`Palette`] by name or index so the whole
//! look can be re-themed by editing one data file.

use serde::{Deserialize, Serialize};

/// 8-bit RGBA color. `a` is used only for "transparent or not" in most drawing; the canvas
/// itself is opaque.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const TRANSPARENT: Self = Self::new(0, 0, 0, 0);
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::new(r, g, b, 255)
    }
    /// Parses `#rrggbb` or `#rrggbbaa` (the `#` is optional).
    pub fn from_hex(s: &str) -> Option<Self> {
        let s = s.strip_prefix('#').unwrap_or(s);
        let byte = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
        match s.len() {
            6 => Some(Self::rgb(byte(0)?, byte(2)?, byte(4)?)),
            8 => Some(Self::new(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => None,
        }
    }
    pub fn is_transparent(&self) -> bool {
        self.a == 0
    }
}

/// On-disk form of a palette: an ordered list of named hex colors.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PaletteDef {
    pub name: String,
    pub colors: Vec<(String, String)>,
}

/// A limited set of named colors. Index 0 is the background/clear color by convention.
#[derive(Clone, Debug)]
pub struct Palette {
    pub name: String,
    names: Vec<String>,
    colors: Vec<Rgba>,
}

impl Palette {
    pub fn from_def(def: &PaletteDef) -> Result<Self, String> {
        let mut names = Vec::new();
        let mut colors = Vec::new();
        for (name, hex) in &def.colors {
            let c = Rgba::from_hex(hex).ok_or_else(|| format!("bad color {hex:?} for {name:?}"))?;
            names.push(name.clone());
            colors.push(c);
        }
        if colors.is_empty() {
            return Err("palette has no colors".into());
        }
        Ok(Self { name: def.name.clone(), names, colors })
    }

    pub fn len(&self) -> usize {
        self.colors.len()
    }
    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
    }
    /// Color at `index`, wrapping out-of-range indices so bad data never panics.
    pub fn get(&self, index: usize) -> Rgba {
        self.colors[index % self.colors.len()]
    }
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }
    /// Color by name; magenta when the name is unknown so mistakes are visible on screen.
    pub fn named(&self, name: &str) -> Rgba {
        match self.index_of(name) {
            Some(i) => self.colors[i],
            None => {
                log::warn!("palette {:?} has no color named {name:?}", self.name);
                Rgba::rgb(255, 0, 255)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_parsing() {
        assert_eq!(Rgba::from_hex("#ff8000"), Some(Rgba::rgb(255, 128, 0)));
        assert_eq!(Rgba::from_hex("ff800080"), Some(Rgba::new(255, 128, 0, 128)));
        assert_eq!(Rgba::from_hex("#ff80"), None);
        assert_eq!(Rgba::from_hex("#gg0000"), None);
    }

    #[test]
    fn palette_lookup() {
        let def = PaletteDef {
            name: "t".into(),
            colors: vec![("ink".into(), "#000000".into()), ("paper".into(), "#ffffff".into())],
        };
        let p = Palette::from_def(&def).unwrap();
        assert_eq!(p.named("paper"), Rgba::WHITE);
        assert_eq!(p.get(3), Rgba::WHITE);
        assert_eq!(p.index_of("ink"), Some(0));
    }
}
