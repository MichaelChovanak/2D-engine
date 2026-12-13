//! Particles. A [`ParticlePresetDef`] (RON) describes how a burst looks; it is resolved
//! against a palette into a [`ParticlePreset`], and [`Particles`] simulates and draws them.
//!
//! Particles fade by stepping through a color ramp of palette colors rather than by alpha
//! blending, which keeps the limited-palette look.

use octet_core::{Palette, Rgba, Rng, Vec2};
use octet_gfx::Canvas;
use serde::{Deserialize, Serialize};

/// On-disk particle preset. Rates are per second; angles are degrees, 0 = right, 90 = down.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParticlePresetDef {
    /// Particles per burst, inclusive range.
    pub count: (u32, u32),
    /// Initial speed in pixels per second.
    pub speed: (f32, f32),
    /// Center of the emission cone, in degrees.
    #[serde(default)]
    pub direction: f32,
    /// Width of the emission cone, in degrees. 360 is a full circle.
    #[serde(default = "full_circle")]
    pub spread: f32,
    /// Lifetime in seconds.
    pub lifetime: (f32, f32),
    /// Downward acceleration in pixels per second squared. Negative floats upward.
    #[serde(default)]
    pub gravity: f32,
    /// Fraction of velocity lost per second (0 = none).
    #[serde(default)]
    pub drag: f32,
    /// Square size in pixels, inclusive range.
    #[serde(default = "one_px")]
    pub size: (u8, u8),
    /// Particles start within this radius of the burst point.
    #[serde(default)]
    pub spawn_radius: f32,
    /// Palette color names from birth to death.
    pub colors: Vec<String>,
}

fn full_circle() -> f32 {
    360.0
}
fn one_px() -> (u8, u8) {
    (1, 1)
}

/// A preset with its colors resolved against a palette.
#[derive(Clone, Debug)]
pub struct ParticlePreset {
    pub def: ParticlePresetDef,
    pub ramp: Vec<Rgba>,
}

impl ParticlePreset {
    pub fn new(def: ParticlePresetDef, palette: &Palette) -> Self {
        let mut ramp: Vec<Rgba> = def.colors.iter().map(|n| palette.named(n)).collect();
        if ramp.is_empty() {
            ramp.push(palette.get(palette.len() - 1));
        }
        Self { def, ramp }
    }
}

#[derive(Clone, Copy, Debug)]
struct Particle {
    pos: Vec2,
    vel: Vec2,
    age: f32,
    life: f32,
    gravity: f32,
    drag: f32,
    size: u8,
    ramp: u16,
}

/// A pool of live particles. Bursts beyond `capacity` are truncated, never reallocated
/// past it, so a runaway effect cannot stall the frame.
pub struct Particles {
    live: Vec<Particle>,
    ramps: Vec<Vec<Rgba>>,
    capacity: usize,
    rng: Rng,
}

impl Particles {
    pub fn new(capacity: usize, seed: u64) -> Self {
        Self { live: Vec::with_capacity(capacity), ramps: Vec::new(), capacity, rng: Rng::new(seed) }
    }

    pub fn len(&self) -> usize {
        self.live.len()
    }
    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }
    pub fn clear(&mut self) {
        self.live.clear();
    }

    fn ramp_id(&mut self, ramp: &[Rgba]) -> u16 {
        if let Some(i) = self.ramps.iter().position(|r| r.as_slice() == ramp) {
            return i as u16;
        }
        self.ramps.push(ramp.to_vec());
        (self.ramps.len() - 1) as u16
    }

    /// Emits one burst of `preset` at `at` (canvas pixels).
    pub fn burst(&mut self, preset: &ParticlePreset, at: Vec2) {
        let d = &preset.def;
        let ramp = self.ramp_id(&preset.ramp);
        let n = self.rng.range_i32(d.count.0 as i32, d.count.1 as i32) as usize;
        let n = n.min(self.capacity - self.live.len());
        for _ in 0..n {
            let rng = &mut self.rng;
            let angle = (d.direction + rng.range_f32(-0.5, 0.5) * d.spread).to_radians();
            let dir = Vec2::from_angle(angle);
            let offset =
                Vec2::from_angle(rng.range_f32(0.0, std::f32::consts::TAU)) * rng.range_f32(0.0, d.spawn_radius);
            self.live.push(Particle {
                pos: at + offset,
                vel: dir * rng.range_f32(d.speed.0, d.speed.1),
                age: 0.0,
                life: rng.range_f32(d.lifetime.0, d.lifetime.1).max(0.001),
                gravity: d.gravity,
                drag: d.drag,
                size: rng.range_i32(d.size.0 as i32, d.size.1 as i32).max(1) as u8,
                ramp,
            });
        }
    }

    /// Advances the simulation by `dt` seconds. Call once per fixed tick.
    pub fn update(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.live.len() {
            let p = &mut self.live[i];
            p.age += dt;
            if p.age >= p.life {
                self.live.swap_remove(i);
                continue;
            }
            p.vel.y += p.gravity * dt;
            p.vel = p.vel * (1.0 - p.drag * dt).max(0.0);
            p.pos += p.vel * dt;
            i += 1;
        }
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        for p in &self.live {
            let ramp = &self.ramps[p.ramp as usize];
            let t = (p.age / p.life).clamp(0.0, 0.999);
            let color = ramp[(t * ramp.len() as f32) as usize];
            let at = p.pos.round();
            let s = p.size as i32;
            if s == 1 {
                canvas.set(at.x, at.y, color);
            } else {
                canvas.fill_rect(octet_core::Rect::new(at.x - s / 2, at.y - s / 2, s, s), color);
            }
        }
    }
}

/// Screen shake driven by "trauma": add trauma on impact, it decays over time, and the offset
/// grows with trauma squared so small hits stay subtle. Apply the offset to `Canvas::origin`.
pub struct Shake {
    trauma: f32,
    offset: octet_core::IVec2,
    rng: Rng,
    /// Largest offset in pixels at full trauma.
    pub max_offset: f32,
    /// Trauma lost per second.
    pub decay: f32,
}

impl Shake {
    pub fn new(seed: u64) -> Self {
        Self { trauma: 0.0, offset: octet_core::IVec2::ZERO, rng: Rng::new(seed), max_offset: 4.0, decay: 2.5 }
    }

    /// Adds trauma, clamped to 1.
    pub fn add(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).min(1.0);
    }

    pub fn update(&mut self, dt: f32) {
        self.trauma = (self.trauma - self.decay * dt).max(0.0);
        let m = self.max_offset * self.trauma * self.trauma;
        self.offset = Vec2::new(self.rng.range_f32(-m, m), self.rng.range_f32(-m, m)).round();
    }

    /// Current offset in pixels; changes once per tick.
    pub fn offset(&self) -> octet_core::IVec2 {
        self.offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use octet_core::PaletteDef;

    fn preset() -> ParticlePreset {
        let pal = Palette::from_def(&PaletteDef {
            name: "t".into(),
            colors: vec![("a".into(), "#000000".into()), ("b".into(), "#ffffff".into())],
        })
        .unwrap();
        let def = ParticlePresetDef {
            count: (10, 10),
            speed: (10.0, 20.0),
            direction: 0.0,
            spread: 360.0,
            lifetime: (0.5, 0.5),
            gravity: 0.0,
            drag: 0.0,
            size: (1, 1),
            spawn_radius: 0.0,
            colors: vec!["b".into(), "a".into()],
        };
        ParticlePreset::new(def, &pal)
    }

    #[test]
    fn burst_spawns_and_expires() {
        let mut ps = Particles::new(100, 1);
        ps.burst(&preset(), Vec2::new(5.0, 5.0));
        assert_eq!(ps.len(), 10);
        for _ in 0..29 {
            ps.update(1.0 / 60.0);
        }
        assert_eq!(ps.len(), 10);
        for _ in 0..2 {
            ps.update(1.0 / 60.0);
        }
        assert!(ps.is_empty());
    }

    #[test]
    fn capacity_is_respected() {
        let mut ps = Particles::new(15, 1);
        ps.burst(&preset(), Vec2::ZERO);
        ps.burst(&preset(), Vec2::ZERO);
        assert_eq!(ps.len(), 15);
    }

    #[test]
    fn same_seed_is_deterministic() {
        let run = || {
            let mut ps = Particles::new(100, 9);
            ps.burst(&preset(), Vec2::new(16.0, 16.0));
            for _ in 0..10 {
                ps.update(1.0 / 60.0);
            }
            let mut c = Canvas::new(32, 32);
            ps.draw(&mut c);
            c.as_rgba8()
        };
        assert_eq!(run(), run());
    }
}
