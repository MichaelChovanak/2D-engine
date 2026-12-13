use crate::Theme;
use octet_core::{IVec2, Input, Rect};
use octet_gfx::{BitmapFont, Canvas, draw_frame};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Where a node sits inside its parent's content area (ignored inside a Row or Column).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum NodeKind {
    /// Invisible container; children are placed by their anchors.
    Group,
    /// Framed container; children are placed by their anchors inside its padding.
    Panel,
    /// Children stacked top to bottom with `gap` pixels between them.
    Column {
        gap: i32,
    },
    /// Children stacked left to right with `gap` pixels between them.
    Row {
        gap: i32,
    },
    Label {
        text: String,
    },
    Button {
        text: String,
    },
}

/// One node of a UI tree, as written in RON.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodeDef {
    /// Name used by game code to find the node and in events. Optional for decoration.
    #[serde(default)]
    pub id: Option<String>,
    pub kind: NodeKind,
    #[serde(default)]
    pub anchor: Anchor,
    #[serde(default)]
    pub offset: IVec2,
    /// Fixed size. When absent the node sizes to its content.
    #[serde(default)]
    pub size: Option<IVec2>,
    /// Space between a container's edge and its children.
    #[serde(default)]
    pub padding: i32,
    #[serde(default)]
    pub children: Vec<NodeDef>,
}

/// A whole screen. The root fills the canvas.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiDef {
    pub root: NodeDef,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiEvent {
    /// A button was pressed and released while the pointer stayed on it.
    Clicked { id: String, rect: Rect },
}

/// Runtime node: the definition flattened into an arena, plus layout and interaction state.
#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub id: Option<String>,
    pub kind: NodeKind,
    pub anchor: Anchor,
    pub offset: IVec2,
    pub size: Option<IVec2>,
    pub padding: i32,
    pub children: Vec<usize>,
    pub rect: Rect,
    pub enabled: bool,
    pub visible: bool,
    pub flash: u8,
}

pub struct Ui {
    pub(crate) nodes: Vec<Node>,
    by_id: HashMap<String, usize>,
    hovered: Option<usize>,
    pressed: Option<usize>,
    dirty: bool,
}

impl Ui {
    pub fn new(def: &UiDef) -> Self {
        let mut ui = Self { nodes: Vec::new(), by_id: HashMap::new(), hovered: None, pressed: None, dirty: true };
        ui.push(&def.root);
        ui
    }

    fn push(&mut self, def: &NodeDef) -> usize {
        let index = self.nodes.len();
        if let Some(id) = &def.id
            && self.by_id.insert(id.clone(), index).is_some()
        {
            log::warn!("duplicate UI id {id:?}; the last one wins");
        }
        self.nodes.push(Node {
            id: def.id.clone(),
            kind: def.kind.clone(),
            anchor: def.anchor,
            offset: def.offset,
            size: def.size,
            padding: def.padding,
            children: Vec::new(),
            rect: Rect::default(),
            enabled: true,
            visible: true,
            flash: 0,
        });
        let children: Vec<usize> = def.children.iter().map(|c| self.push(c)).collect();
        self.nodes[index].children = children;
        index
    }

    /// Replaces the tree with a new definition (hot reload), carrying over text, enabled and
    /// visible state for nodes whose ids still exist.
    pub fn reload(&mut self, def: &UiDef) {
        let old = std::mem::replace(self, Ui::new(def));
        for (id, &oi) in &old.by_id {
            if let Some(&ni) = self.by_id.get(id) {
                let o = &old.nodes[oi];
                let n = &mut self.nodes[ni];
                n.enabled = o.enabled;
                n.visible = o.visible;
                if let (Some(t), true) =
                    (text_of(&o.kind), std::mem::discriminant(&o.kind) == std::mem::discriminant(&n.kind))
                {
                    set_text_of(&mut n.kind, t.to_string());
                }
            }
        }
    }

    fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        match self.by_id.get(id) {
            Some(&i) => Some(&mut self.nodes[i]),
            None => {
                log::warn!("no UI node with id {id:?}");
                None
            }
        }
    }

    /// Sets the text of a Label or Button. Cheap when the text is unchanged.
    pub fn set_text(&mut self, id: &str, text: impl Into<String>) {
        let text = text.into();
        let mut changed = false;
        if let Some(n) = self.node_mut(id)
            && text_of(&n.kind) != Some(text.as_str())
        {
            set_text_of(&mut n.kind, text);
            changed = true;
        }
        self.dirty |= changed;
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) {
        if let Some(n) = self.node_mut(id) {
            n.enabled = enabled;
        }
    }

    pub fn set_visible(&mut self, id: &str, visible: bool) {
        if let Some(n) = self.node_mut(id) {
            n.visible = visible;
        }
        self.dirty = true;
    }

    /// Laid-out rectangle of a node, in canvas pixels.
    pub fn rect(&self, id: &str) -> Option<Rect> {
        self.by_id.get(id).map(|&i| self.nodes[i].rect)
    }

    /// Lays the tree out if anything changed since the last layout.
    pub fn layout(&mut self, screen: Rect, font: &BitmapFont, theme: &Theme) {
        if self.dirty || self.nodes.first().is_some_and(|n| n.rect != screen) {
            crate::layout::layout(self, screen, font, theme);
            self.dirty = false;
        }
    }

    /// Routes one tick of input. Returns the events it produced.
    pub fn update(&mut self, input: &Input) -> Vec<UiEvent> {
        let mut events = Vec::new();
        for n in &mut self.nodes {
            n.flash = n.flash.saturating_sub(1);
        }
        let p = input.pointer;
        self.hovered = p.pos.and_then(|pos| self.hit(0, pos));
        if p.pressed {
            self.pressed = self.hovered;
        }
        if p.released {
            if let (Some(down), Some(up)) = (self.pressed, self.hovered)
                && down == up
            {
                let n = &mut self.nodes[up];
                n.flash = u8::MAX; // clamped to the theme in draw
                if let Some(id) = &n.id {
                    events.push(UiEvent::Clicked { id: id.clone(), rect: n.rect });
                }
            }
            self.pressed = None;
        }
        events
    }

    /// Topmost enabled, visible button under `pos`, searching children after parents.
    fn hit(&self, i: usize, pos: IVec2) -> Option<usize> {
        let n = &self.nodes[i];
        if !n.visible {
            return None;
        }
        for &c in n.children.iter().rev() {
            if let Some(h) = self.hit(c, pos) {
                return Some(h);
            }
        }
        (matches!(n.kind, NodeKind::Button { .. }) && n.enabled && n.rect.contains(pos)).then_some(i)
    }

    pub fn draw(&mut self, canvas: &mut Canvas, font: &BitmapFont, theme: &Theme) {
        // Convert the "just clicked" marker into the theme's flash length.
        for n in &mut self.nodes {
            if n.flash == u8::MAX {
                n.flash = theme.flash_ticks;
            }
        }
        self.draw_node(0, canvas, font, theme);
    }

    fn draw_node(&self, i: usize, canvas: &mut Canvas, font: &BitmapFont, theme: &Theme) {
        let n = &self.nodes[i];
        if !n.visible {
            return;
        }
        let r = n.rect;
        match &n.kind {
            NodeKind::Group | NodeKind::Column { .. } | NodeKind::Row { .. } => {}
            NodeKind::Panel => draw_frame(canvas, r, &theme.panel),
            NodeKind::Label { text } => {
                font.draw_shadowed(canvas, text, r.pos(), theme.text, theme.text_shadow);
            }
            NodeKind::Button { text } => {
                let held = self.pressed == Some(i) && self.hovered == Some(i);
                let (style, sink) = if !n.enabled {
                    (&theme.button, 0)
                } else if held {
                    (&theme.button_pressed, 1)
                } else if n.flash > 0 {
                    (&theme.button_flash, 0)
                } else if self.hovered == Some(i) {
                    (&theme.button_hover, 0)
                } else {
                    (&theme.button, 0)
                };
                // Unpressed buttons sit 1px above a drop shadow; pressed ones sink onto it.
                let face = Rect::new(r.x, r.y + sink, r.w, r.h - 1);
                if sink == 0 {
                    canvas.hline(r.x + 1, r.right() - 2, r.bottom() - 1, theme.text_shadow);
                }
                draw_frame(canvas, face, style);
                let size = font.measure(text);
                let at = IVec2::new(face.x + (face.w - size.x) / 2, face.y + (face.h - size.y) / 2);
                let color = if n.enabled { theme.text } else { theme.text_disabled };
                font.draw_shadowed(canvas, text, at, color, theme.text_shadow);
            }
        }
        for &c in &n.children {
            self.draw_node(c, canvas, font, theme);
        }
    }
}

fn text_of(kind: &NodeKind) -> Option<&str> {
    match kind {
        NodeKind::Label { text } | NodeKind::Button { text } => Some(text),
        _ => None,
    }
}

fn set_text_of(kind: &mut NodeKind, new: String) {
    if let NodeKind::Label { text } | NodeKind::Button { text } = kind {
        *text = new;
    }
}
