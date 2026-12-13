//! Pixel UI toolkit.
//!
//! A screen is a tree of nodes described in RON ([`UiDef`]). The game loads it into a [`Ui`],
//! which lays it out against the canvas, routes pointer input and reports [`UiEvent`]s, and
//! draws it with a [`Theme`]. Game code never builds widgets in code; it changes text by id
//! and reacts to events by id. That keeps every screen editable as data (and by a future
//! editor) and hot-reloadable.

mod button;
mod layout;
mod popups;
mod theme;
mod tree;

pub use popups::Popups;
pub use theme::{ButtonLook, ButtonLookDef, ButtonStyle, ButtonStyleDef, FrameStyleDef, Theme, ThemeDef};
pub use tree::{Anchor, NodeDef, NodeKind, Ui, UiDef, UiEvent};
