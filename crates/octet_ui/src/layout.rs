//! Two-pass layout: measure sizes bottom-up, then place rects top-down.

use crate::Theme;
use crate::tree::{Anchor, Node, NodeKind, Ui};
use octet_core::{IVec2, Rect};
use octet_gfx::BitmapFont;

pub(crate) fn layout(ui: &mut Ui, screen: Rect, font: &BitmapFont, theme: &Theme) {
    if ui.nodes.is_empty() {
        return;
    }
    let mut sizes = vec![IVec2::ZERO; ui.nodes.len()];
    measure(&ui.nodes, 0, font, theme, &mut sizes);
    sizes[0] = screen.size();
    place(&mut ui.nodes, 0, screen, &sizes);
}

fn measure(nodes: &[Node], i: usize, font: &BitmapFont, theme: &Theme, sizes: &mut [IVec2]) -> IVec2 {
    let n = &nodes[i];
    let child_sizes: Vec<IVec2> = n.children.iter().map(|&c| measure(nodes, c, font, theme, sizes)).collect();
    let visible = |k: usize| nodes[n.children[k]].visible;
    let content = match &n.kind {
        NodeKind::Label { text } => font.measure(text) + IVec2::new(1, 1), // +1 for the shadow
        NodeKind::Button { text, style } => {
            // Face (label + padding + 1px outline per side) plus the lip underneath.
            let scale = theme.button(style.as_deref()).text_scale;
            font.measure_scaled(text, scale)
                + theme.button_padding
                + theme.button_padding
                + IVec2::new(2, 2 + theme.button_depth)
        }
        NodeKind::Column { gap } => {
            let vis: Vec<IVec2> = (0..child_sizes.len()).filter(|&k| visible(k)).map(|k| child_sizes[k]).collect();
            let w = vis.iter().map(|s| s.x).max().unwrap_or(0);
            let h: i32 = vis.iter().map(|s| s.y).sum::<i32>() + gap * (vis.len() as i32 - 1).max(0);
            IVec2::new(w, h)
        }
        NodeKind::Row { gap } => {
            let vis: Vec<IVec2> = (0..child_sizes.len()).filter(|&k| visible(k)).map(|k| child_sizes[k]).collect();
            let w: i32 = vis.iter().map(|s| s.x).sum::<i32>() + gap * (vis.len() as i32 - 1).max(0);
            let h = vis.iter().map(|s| s.y).max().unwrap_or(0);
            IVec2::new(w, h)
        }
        NodeKind::Group | NodeKind::Panel => {
            // Big enough to hold every child at its offset.
            let mut s = IVec2::ZERO;
            for (k, cs) in child_sizes.iter().enumerate() {
                let off = nodes[n.children[k]].offset;
                s.x = s.x.max(cs.x + off.x.abs());
                s.y = s.y.max(cs.y + off.y.abs());
            }
            s
        }
    };
    let pad = IVec2::new(n.padding * 2, n.padding * 2);
    let size = n.size.unwrap_or(content + pad);
    sizes[i] = size;
    size
}

fn place(nodes: &mut [Node], i: usize, rect: Rect, sizes: &[IVec2]) {
    nodes[i].rect = rect;
    let pad = nodes[i].padding;
    let inner = rect.inset(pad);
    let children = nodes[i].children.clone();
    match nodes[i].kind {
        NodeKind::Column { gap } => {
            let mut y = inner.y;
            for c in children {
                if !nodes[c].visible {
                    continue;
                }
                let s = sizes[c];
                // Children are centered across the column.
                let x = inner.x + (inner.w - s.x) / 2;
                place(nodes, c, Rect::new(x, y, s.x, s.y).offset(nodes[c].offset), sizes);
                y += s.y + gap;
            }
        }
        NodeKind::Row { gap } => {
            let mut x = inner.x;
            for c in children {
                if !nodes[c].visible {
                    continue;
                }
                let s = sizes[c];
                let y = inner.y + (inner.h - s.y) / 2;
                place(nodes, c, Rect::new(x, y, s.x, s.y).offset(nodes[c].offset), sizes);
                x += s.x + gap;
            }
        }
        _ => {
            for c in children {
                let r = anchored(inner, sizes[c], nodes[c].anchor, nodes[c].offset);
                place(nodes, c, r, sizes);
            }
        }
    }
}

fn anchored(area: Rect, size: IVec2, anchor: Anchor, offset: IVec2) -> Rect {
    let (fx, fy) = match anchor {
        Anchor::TopLeft => (0, 0),
        Anchor::Top => (1, 0),
        Anchor::TopRight => (2, 0),
        Anchor::Left => (0, 1),
        Anchor::Center => (1, 1),
        Anchor::Right => (2, 1),
        Anchor::BottomLeft => (0, 2),
        Anchor::Bottom => (1, 2),
        Anchor::BottomRight => (2, 2),
    };
    let x = area.x + (area.w - size.x) * fx / 2;
    let y = area.y + (area.h - size.y) * fy / 2;
    Rect::new(x, y, size.x, size.y).offset(offset)
}
