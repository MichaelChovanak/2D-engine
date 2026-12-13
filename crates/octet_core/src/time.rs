//! Fixed-step clock. Game logic runs at a constant tick rate; rendering runs as often as the
//! display allows. See docs/architecture.md, "Main loop".

use std::time::Duration;

#[derive(Clone, Debug)]
pub struct FixedStep {
    step: Duration,
    accumulator: Duration,
    /// Upper bound on ticks per frame, so a long stall (debugger, window drag) cannot spiral.
    max_ticks_per_frame: u32,
    tick: u64,
}

impl FixedStep {
    pub fn new(ticks_per_second: u32) -> Self {
        Self {
            step: Duration::from_secs_f64(1.0 / ticks_per_second as f64),
            accumulator: Duration::ZERO,
            max_ticks_per_frame: 8,
            tick: 0,
        }
    }

    /// Seconds per tick, for converting per-second rates in data files.
    pub fn dt(&self) -> f32 {
        self.step.as_secs_f32()
    }

    /// Number of ticks completed since start.
    pub fn tick_count(&self) -> u64 {
        self.tick
    }

    /// Adds real elapsed time and returns how many ticks to run now.
    pub fn advance(&mut self, elapsed: Duration) -> u32 {
        self.accumulator += elapsed;
        let mut n = 0;
        while self.accumulator >= self.step && n < self.max_ticks_per_frame {
            self.accumulator -= self.step;
            n += 1;
        }
        if n == self.max_ticks_per_frame {
            self.accumulator = Duration::ZERO;
        }
        self.tick += n as u64;
        n
    }

    /// Fraction of a tick left in the accumulator, in `[0, 1)`, for render interpolation.
    pub fn alpha(&self) -> f32 {
        self.accumulator.as_secs_f32() / self.step.as_secs_f32()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accumulates_partial_ticks() {
        let mut s = FixedStep::new(60);
        assert_eq!(s.advance(Duration::from_millis(10)), 0);
        assert_eq!(s.advance(Duration::from_millis(10)), 1);
        assert_eq!(s.tick_count(), 1);
    }

    #[test]
    fn clamps_long_stalls() {
        let mut s = FixedStep::new(60);
        assert_eq!(s.advance(Duration::from_secs(5)), 8);
        assert_eq!(s.alpha(), 0.0);
    }
}
