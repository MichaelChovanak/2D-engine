//! Bitmap fonts defined in RON as rows of `#` (ink) and `.` (blank). See
//! `assets/engine/font_5x7.ron` for the format.

use crate::Canvas;
use octet_core::{IVec2, Rgba};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BitmapFontDef {
    /// Glyph cell height in pixels. Every glyph has exactly this many rows.
    pub height: u32,
    /// Blank pixels between glyphs.
    pub spacing: u32,
    /// Advance of a space character.
    pub space_width: u32,
    /// Distance between baselines of consecutive lines.
    pub line_height: u32,
    /// When true, each glyph is trimmed to its inked columns (proportional text).
    pub proportional: bool,
    pub glyphs: HashMap<char, Vec<String>>,
}

#[derive(Clone, Debug)]
struct Glyph {
    width: u32,
    /// One bitmask per row; bit `i` set means column `i` is inked.
    rows: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct BitmapFont {
    height: u32,
    spacing: u32,
    space_width: u32,
    line_height: u32,
    glyphs: HashMap<char, Glyph>,
}

impl BitmapFont {
    pub fn from_def(def: &BitmapFontDef) -> Result<Self, String> {
        let mut glyphs = HashMap::new();
        for (&ch, rows) in &def.glyphs {
            if rows.len() != def.height as usize {
                return Err(format!("glyph {ch:?} has {} rows, expected {}", rows.len(), def.height));
            }
            let mut masks: Vec<u32> = rows
                .iter()
                .map(|row| row.chars().enumerate().filter(|(_, c)| *c == '#').fold(0, |m, (i, _)| m | (1 << i)))
                .collect();
            let cell_w = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0) as u32;
            let any = masks.iter().fold(0, |a, m| a | m);
            let width = if def.proportional && any != 0 {
                let first = any.trailing_zeros();
                let last = 31 - any.leading_zeros();
                for m in &mut masks {
                    *m >>= first;
                }
                last - first + 1
            } else {
                cell_w
            };
            glyphs.insert(ch, Glyph { width, rows: masks });
        }
        Ok(Self {
            height: def.height,
            spacing: def.spacing,
            space_width: def.space_width,
            line_height: def.line_height,
            glyphs,
        })
    }

    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn line_height(&self) -> u32 {
        self.line_height
    }

    /// Glyph for `ch`, falling back to its uppercase form, then to `?`.
    fn glyph(&self, ch: char) -> Option<&Glyph> {
        self.glyphs
            .get(&ch)
            .or_else(|| ch.to_uppercase().next().and_then(|u| self.glyphs.get(&u)))
            .or_else(|| self.glyphs.get(&'?'))
    }

    fn advance(&self, ch: char) -> u32 {
        if ch == ' ' {
            return self.space_width;
        }
        self.glyph(ch).map_or(0, |g| g.width + self.spacing)
    }

    /// Pixel size of `text`, including newlines. Trailing spacing is not counted.
    pub fn measure(&self, text: &str) -> IVec2 {
        let mut w = 0;
        let mut lines = 0;
        for line in text.split('\n') {
            lines += 1;
            let lw: u32 = line.chars().map(|c| self.advance(c)).sum();
            w = w.max(lw.saturating_sub(self.spacing));
        }
        let h = if lines == 0 { 0 } else { (lines - 1) * self.line_height + self.height };
        IVec2::new(w as i32, h as i32)
    }

    /// Draws `text` with its top-left at `pos`.
    pub fn draw(&self, canvas: &mut Canvas, text: &str, pos: IVec2, color: Rgba) {
        self.draw_scaled(canvas, text, pos, color, 1);
    }

    /// Size of `text` drawn at an integer `scale`.
    pub fn measure_scaled(&self, text: &str, scale: u32) -> IVec2 {
        let s = self.measure(text);
        IVec2::new(s.x * scale as i32, s.y * scale as i32)
    }

    /// Draws `text` with every font pixel enlarged to `scale` x `scale` canvas pixels. Use 2x
    /// for headings and hero buttons; it keeps the pixel look, unlike a second, smoother font.
    pub fn draw_scaled(&self, canvas: &mut Canvas, text: &str, pos: IVec2, color: Rgba, scale: u32) {
        let k = scale.max(1) as i32;
        let mut x = pos.x;
        let mut y = pos.y;
        for ch in text.chars() {
            if ch == '\n' {
                x = pos.x;
                y += self.line_height as i32 * k;
                continue;
            }
            if ch != ' '
                && let Some(g) = self.glyph(ch)
            {
                for (row, mask) in g.rows.iter().enumerate() {
                    for col in 0..g.width {
                        if mask & (1 << col) != 0 {
                            let (px, py) = (x + col as i32 * k, y + row as i32 * k);
                            if k == 1 {
                                canvas.set(px, py, color);
                            } else {
                                canvas.fill_rect(octet_core::Rect::new(px, py, k, k), color);
                            }
                        }
                    }
                }
            }
            x += self.advance(ch) as i32 * k;
        }
    }

    /// Scaled text with a drop shadow. At 1x the shadow sits 1px down-right; larger text gets
    /// a shadow straight down by `scale` pixels, which reads as an extruded, chunky label.
    pub fn draw_shadowed_scaled(
        &self,
        canvas: &mut Canvas,
        text: &str,
        pos: IVec2,
        color: Rgba,
        shadow: Rgba,
        scale: u32,
    ) {
        let k = scale.max(1) as i32;
        let offset = if k == 1 { IVec2::new(1, 1) } else { IVec2::new(0, k) };
        self.draw_scaled(canvas, text, pos + offset, shadow, scale);
        self.draw_scaled(canvas, text, pos, color, scale);
    }

    /// Draws `text` with a 1px drop shadow below-right, the usual way to keep pixel text
    /// readable over particles.
    pub fn draw_shadowed(&self, canvas: &mut Canvas, text: &str, pos: IVec2, color: Rgba, shadow: Rgba) {
        self.draw(canvas, text, pos + IVec2::new(1, 1), shadow);
        self.draw(canvas, text, pos, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> BitmapFont {
        let mut glyphs = HashMap::new();
        glyphs.insert('I', vec![".#.".into(), ".#.".into()]);
        glyphs.insert('?', vec!["##.".into(), ".#.".into()]);
        BitmapFont::from_def(&BitmapFontDef {
            height: 2,
            spacing: 1,
            space_width: 2,
            line_height: 3,
            proportional: true,
            glyphs,
        })
        .unwrap()
    }

    #[test]
    fn proportional_trims_and_measures() {
        let f = tiny();
        assert_eq!(f.measure("I"), IVec2::new(1, 2));
        assert_eq!(f.measure("II"), IVec2::new(3, 2));
        assert_eq!(f.measure("I I\nI"), IVec2::new(5, 5));
    }

    #[test]
    fn lowercase_and_unknown_fall_back() {
        let f = tiny();
        assert_eq!(f.measure("i"), IVec2::new(1, 2));
        assert_eq!(f.measure("@"), IVec2::new(2, 2));
    }

    #[test]
    fn rejects_wrong_row_count() {
        let mut glyphs = HashMap::new();
        glyphs.insert('A', vec!["#".into()]);
        let def = BitmapFontDef { height: 2, spacing: 1, space_width: 2, line_height: 3, proportional: false, glyphs };
        assert!(BitmapFont::from_def(&def).is_err());
    }
}
