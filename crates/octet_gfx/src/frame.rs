//! Bevelled pixel frames for panels and buttons. This is the procedural stand-in for sprite
//! nine-slices: a style is four palette colors, so frames re-theme with the palette.

use crate::Canvas;
use octet_core::{Rect, Rgba};

#[derive(Clone, Copy, Debug)]
pub struct FrameStyle {
    pub fill: Rgba,
    /// Outer 1px outline. Corners are left out to give a rounded look.
    pub border: Rgba,
    /// Inner top/left edge.
    pub highlight: Rgba,
    /// Inner bottom/right edge.
    pub shadow: Rgba,
}

pub fn draw_frame(canvas: &mut Canvas, r: Rect, style: &FrameStyle) {
    if r.w < 3 || r.h < 3 {
        canvas.fill_rect(r, style.fill);
        return;
    }
    let inner = r.inset(1);
    canvas.fill_rect(inner, style.fill);
    // Rounded outline: skip the four corner pixels.
    canvas.hline(r.x + 1, r.right() - 2, r.y, style.border);
    canvas.hline(r.x + 1, r.right() - 2, r.bottom() - 1, style.border);
    canvas.vline(r.x, r.y + 1, r.bottom() - 2, style.border);
    canvas.vline(r.right() - 1, r.y + 1, r.bottom() - 2, style.border);
    if inner.w >= 2 && inner.h >= 2 {
        canvas.hline(inner.x, inner.right() - 1, inner.y, style.highlight);
        canvas.vline(inner.x, inner.y, inner.bottom() - 1, style.highlight);
        canvas.hline(inner.x + 1, inner.right() - 1, inner.bottom() - 1, style.shadow);
        canvas.vline(inner.right() - 1, inner.y + 1, inner.bottom() - 1, style.shadow);
    }
}
