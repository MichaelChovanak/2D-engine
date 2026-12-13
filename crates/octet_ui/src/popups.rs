//! Floating text ("+5", "CRIT!") that rises and blinks out. Classic incremental-game juice.

use octet_core::{IVec2, Rgba, Vec2};
use octet_gfx::{BitmapFont, Canvas};

struct Popup {
    text: String,
    pos: Vec2,
    age: f32,
    color: Rgba,
}

pub struct Popups {
    items: Vec<Popup>,
    /// Seconds a popup lives.
    pub lifetime: f32,
    /// Rise speed in pixels per second.
    pub rise: f32,
    /// Most popups alive at once; the oldest is dropped first.
    pub max: usize,
}

impl Default for Popups {
    fn default() -> Self {
        Self { items: Vec::new(), lifetime: 0.8, rise: 24.0, max: 32 }
    }
}

impl Popups {
    /// Spawns centered horizontally on `at`.
    pub fn spawn(&mut self, text: impl Into<String>, at: IVec2, color: Rgba) {
        if self.items.len() >= self.max {
            self.items.remove(0);
        }
        self.items.push(Popup { text: text.into(), pos: at.as_vec2(), age: 0.0, color });
    }

    pub fn update(&mut self, dt: f32) {
        for p in &mut self.items {
            p.age += dt;
            // Ease out: fast at first, slowing to a stop.
            let t = (p.age / self.lifetime).min(1.0);
            p.pos.y -= self.rise * dt * 2.0 * (1.0 - t);
        }
        let life = self.lifetime;
        self.items.retain(|p| p.age < life);
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn draw(&self, canvas: &mut Canvas, font: &BitmapFont, shadow: Rgba) {
        for p in &self.items {
            let t = p.age / self.lifetime;
            // Blink during the last quarter of life.
            if t > 0.75 && ((p.age * 20.0) as i32) % 2 == 0 {
                continue;
            }
            let size = font.measure(&p.text);
            let at = p.pos.round() - IVec2::new(size.x / 2, size.y / 2);
            font.draw_shadowed(canvas, &p.text, at, p.color, shadow);
        }
    }
}
