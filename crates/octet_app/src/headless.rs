//! Headless runner: drives a [`Game`] tick by tick with scripted input and renders to a
//! [`Canvas`] only when asked. Used by tests, golden-image checks, balance simulations and
//! `--script` runs.

use crate::{AppConfig, Ctx, Game};
use octet_core::{IVec2, Input, Key, Pointer};
use octet_gfx::Canvas;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// One scripted action. Pointer positions are canvas pixels.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Step {
    /// Run this many ticks with no new input (the pointer stays where it is).
    Wait(u32),
    /// Move the pointer, taking one tick.
    MoveTo(IVec2),
    /// Press and release at a position: two ticks.
    Click(IVec2),
    /// Click the center of a UI element the game reports through `Game::locate`.
    ClickNode(String),
    /// Press and release a key: two ticks.
    Key(Key),
    /// Run many ticks as fast as possible (no drawing). Same as `Wait`, named for intent.
    FastForward(u64),
    /// Draw and save `<out>/<name>.png` (canvas size, scaled 3x for viewing).
    Screenshot(String),
    /// Save `Game::dump_state` to `<out>/<name>.ron`.
    Dump(String),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Script {
    pub steps: Vec<Step>,
}

pub struct Headless<G: Game> {
    pub game: G,
    canvas: Canvas,
    dt: f32,
    tick: u64,
    pointer: Option<IVec2>,
}

impl<G: Game> Headless<G> {
    pub fn new(config: &AppConfig, game: G) -> Self {
        Self {
            game,
            canvas: Canvas::new(config.canvas_size.0, config.canvas_size.1),
            dt: 1.0 / config.ticks_per_second as f32,
            tick: 0,
            pointer: None,
        }
    }

    pub fn tick_count(&self) -> u64 {
        self.tick
    }

    /// Runs one tick with `input`. Returns false if the game asked to quit.
    pub fn step(&mut self, input: &Input) -> bool {
        let mut ctx = Ctx { input, dt: self.dt, tick: self.tick, canvas_size: self.canvas.size(), quit: false };
        self.game.update(&mut ctx);
        self.tick += 1;
        !ctx.quit
    }

    fn idle(&self) -> Input {
        Input { pointer: Pointer { pos: self.pointer, ..Default::default() }, ..Default::default() }
    }

    /// Runs `n` ticks with no new input.
    pub fn run_ticks(&mut self, n: u64) {
        let input = self.idle();
        for _ in 0..n {
            self.step(&input);
        }
    }

    pub fn move_to(&mut self, pos: IVec2) {
        self.pointer = Some(pos);
        let input = self.idle();
        self.step(&input);
    }

    /// Press on one tick, release on the next.
    pub fn click(&mut self, pos: IVec2) {
        self.pointer = Some(pos);
        let press = Input {
            pointer: Pointer { pos: Some(pos), down: true, pressed: true, released: false },
            ..Default::default()
        };
        self.step(&press);
        let release = Input {
            pointer: Pointer { pos: Some(pos), down: false, pressed: false, released: true },
            ..Default::default()
        };
        self.step(&release);
    }

    /// Clicks the center of a UI element by id.
    pub fn click_node(&mut self, id: &str) -> Result<(), String> {
        let r = self.game.locate(id).ok_or_else(|| format!("game has no element {id:?}"))?;
        self.click(r.center());
        Ok(())
    }

    pub fn key(&mut self, key: Key) {
        let mut press = self.idle();
        press.keys_down.push(key);
        press.keys_pressed.push(key);
        self.step(&press);
        let release = self.idle();
        self.step(&release);
    }

    /// Draws the current state and returns the canvas.
    pub fn render(&mut self) -> &Canvas {
        self.canvas.origin = IVec2::ZERO;
        self.game.draw(&mut self.canvas);
        &self.canvas
    }

    pub fn run_script(&mut self, script: &Script, out: &Path) -> Result<(), String> {
        std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
        for step in &script.steps {
            match step {
                Step::Wait(n) => self.run_ticks(*n as u64),
                Step::FastForward(n) => self.run_ticks(*n),
                Step::MoveTo(p) => self.move_to(*p),
                Step::Click(p) => self.click(*p),
                Step::ClickNode(id) => self.click_node(id)?,
                Step::Key(k) => self.key(*k),
                Step::Screenshot(name) => {
                    let path = out.join(format!("{name}.png"));
                    self.render().write_png(&path, 3).map_err(|e| format!("{}: {e}", path.display()))?;
                    println!("screenshot {}", path.display());
                }
                Step::Dump(name) => {
                    let path = out.join(format!("{name}.ron"));
                    std::fs::write(&path, self.game.dump_state()).map_err(|e| format!("{}: {e}", path.display()))?;
                    println!("state {}", path.display());
                }
            }
        }
        println!("ran {} ticks", self.tick);
        Ok(())
    }
}
