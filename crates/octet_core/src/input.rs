//! Platform-neutral input snapshot handed to the game once per fixed tick. The app crate fills
//! it from window events; tests and headless runs fill it by hand.

use crate::IVec2;
use serde::{Deserialize, Serialize};

/// Keys the engine maps from the platform. Add variants as games need them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Key {
    Escape,
    Enter,
    Space,
    Tab,
    Backspace,
    Up,
    Down,
    Left,
    Right,
    F1,
    F2,
    F3,
    /// A letter or digit, uppercase.
    Char(char),
}

/// Primary pointer (mouse or first touch) in canvas pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointer {
    /// `None` when the pointer is outside the canvas (in the letterbox or outside the window).
    pub pos: Option<IVec2>,
    /// Button held this tick.
    pub down: bool,
    /// Button went down since the previous tick.
    pub pressed: bool,
    /// Button went up since the previous tick.
    pub released: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Input {
    pub pointer: Pointer,
    pub keys_down: Vec<Key>,
    /// Keys that went down since the previous tick.
    pub keys_pressed: Vec<Key>,
}

impl Input {
    pub fn key_down(&self, k: Key) -> bool {
        self.keys_down.contains(&k)
    }
    pub fn key_pressed(&self, k: Key) -> bool {
        self.keys_pressed.contains(&k)
    }
}
