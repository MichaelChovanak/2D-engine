//! Button drawing and animation.
//!
//! Anatomy, top to bottom: a 1px outline with clipped corners; the face (highlight row and a
//! glint at the top, shade rows at the bottom); then the lip, `button_depth` pixels of side
//! wall that make the button stand up off the screen. Holding a button sinks the face into the
//! lip; releasing springs it back with a short squash-and-stretch and an expanding ring.

use crate::theme::{ButtonLook, Theme};
use octet_core::{IVec2, Rect};
use octet_gfx::{BitmapFont, Canvas};

/// Per-button animation state, advanced once per tick in `Ui::update`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ButtonAnim {
    /// How far the face has sunk into the lip, in pixels. -1 is lifted (hover).
    pub sink: i32,
    /// Ticks since the last click, while the release animation plays.
    pub pop: Option<u8>,
}

impl ButtonAnim {
    /// Moves one pixel per tick toward the target, so press and release read as motion.
    pub fn step(&mut self, held: bool, hovered: bool, theme: &Theme) {
        let target = if held {
            theme.button_depth - 1
        } else if hovered {
            -1
        } else {
            0
        };
        self.sink += (target - self.sink).signum();
        if let Some(t) = &mut self.pop {
            *t += 1;
            if *t >= theme.pop_ticks {
                self.pop = None;
            }
        }
    }

    pub fn click(&mut self) {
        self.pop = Some(0);
        // Snap up a little faster than the press, for a springy release.
        self.sink = (self.sink - 1).max(-1);
    }
}

/// Squash and stretch during the release, as (extra width per side, extra face height).
/// Frame 0-1: wide and flat; 2-3: tall and narrow; then settle.
fn pop_shape(t: u8) -> (i32, i32) {
    match t {
        0 | 1 => (2, -1),
        2 | 3 => (-1, 1),
        4 | 5 => (1, 0),
        _ => (0, 0),
    }
}

#[allow(clippy::too_many_arguments, reason = "internal draw helper; a params struct would only rename these")]
pub(crate) fn draw_button(
    canvas: &mut Canvas,
    rect: Rect,
    text: &str,
    text_scale: u32,
    look: &ButtonLook,
    ring: &[octet_core::Rgba],
    anim: ButtonAnim,
    font: &BitmapFont,
    theme: &Theme,
) {
    let depth = theme.button_depth;
    let (grow_w, grow_h) = anim.pop.map_or((0, 0), pop_shape);

    // The face's resting rectangle: inside the 1px outline, above the lip.
    let mut face = Rect::new(
        rect.x + 1 - grow_w,
        rect.y + 1 + anim.sink - grow_h,
        rect.w - 2 + 2 * grow_w,
        rect.h - 2 - depth + grow_h,
    );
    face.h = face.h.max(3);
    // The lip always ends here, so the button stays planted while the face moves.
    let base = rect.bottom() - 1;
    let lip_top = face.bottom();

    // Expanding ring behind the button, stepping through the style's ring colors.
    let ring = if ring.is_empty() { &theme.pop_ring[..] } else { ring };
    if let Some(t) = anim.pop
        && !ring.is_empty()
    {
        let i = (t as usize * ring.len() / theme.pop_ticks.max(1) as usize).min(ring.len() - 1);
        // Grows one pixel every other tick, so it stays close to the button.
        let r = 1 + t as i32 / 2;
        rounded_outline(canvas, Rect::new(rect.x - r, rect.y - r, rect.w + 2 * r, rect.h + 2 * r), ring[i]);
    }

    // Outline around face + lip, corners clipped for a rounded look.
    let whole = Rect::new(face.x - 1, face.y - 1, face.w + 2, base - face.y + 2);
    rounded_fill(canvas, whole, look.outline);

    // Lip: the side wall under the face, with a 1px darker bottom edge.
    if base > lip_top {
        canvas.fill_rect(Rect::new(face.x, lip_top, face.w, base - lip_top), look.lip);
    }

    // Face: bevel (light top and left, dark right), then a dithered step into the shade rows.
    canvas.fill_rect(face, look.face);
    canvas.hline(face.x, face.right() - 1, face.y, look.highlight);
    canvas.vline(face.x, face.y, face.bottom() - 1, look.highlight);
    canvas.vline(face.right() - 1, face.y + 1, face.bottom() - 1, look.shade);
    let shade_rows = if face.h > 10 { 2 } else { 1 };
    canvas.fill_rect(Rect::new(face.x + 1, face.bottom() - shade_rows, face.w - 1, shade_rows), look.shade);
    if face.h > 6 {
        let y = face.bottom() - shade_rows - 1;
        for x in (face.x + 1..face.right() - 1).filter(|x| (x + y) % 2 == 0) {
            canvas.set(x, y, look.shade);
        }
    }
    // Glint: a short bright stroke inside the top-left corner.
    canvas.hline(face.x + 2, face.x + 4.min(face.w - 3), face.y + 1, look.highlight);
    canvas.set(face.x + 1, face.y + 1, look.highlight);
    canvas.set(face.x + 1, face.y + 2, look.highlight);

    // Label, centered on the lit part of the face, with a drop shadow.
    let size = font.measure_scaled(text, text_scale);
    let lit_h = face.h - shade_rows;
    let at = IVec2::new(face.x + (face.w - size.x) / 2, face.y + (lit_h - size.y) / 2);
    font.draw_shadowed_scaled(canvas, text, at, look.text, look.text_shadow, text_scale);
}

/// Filled rectangle without its four corner pixels.
fn rounded_fill(canvas: &mut Canvas, r: Rect, color: octet_core::Rgba) {
    if r.w < 3 || r.h < 3 {
        canvas.fill_rect(r, color);
        return;
    }
    canvas.fill_rect(Rect::new(r.x + 1, r.y, r.w - 2, r.h), color);
    canvas.fill_rect(Rect::new(r.x, r.y + 1, 1, r.h - 2), color);
    canvas.fill_rect(Rect::new(r.right() - 1, r.y + 1, 1, r.h - 2), color);
}

/// 1px outline without its four corner pixels.
fn rounded_outline(canvas: &mut Canvas, r: Rect, color: octet_core::Rgba) {
    canvas.hline(r.x + 1, r.right() - 2, r.y, color);
    canvas.hline(r.x + 1, r.right() - 2, r.bottom() - 1, color);
    canvas.vline(r.x, r.y + 1, r.bottom() - 2, color);
    canvas.vline(r.right() - 1, r.y + 1, r.bottom() - 2, color);
}
