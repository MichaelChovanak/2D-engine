//! Runs an octet game: in a window (winit + wgpu), or headless from a script for automated
//! validation. Both paths drive the same [`Game`] trait with the same fixed tick, so what a
//! script sees is what a player sees.
//!
//! Every game binary gets these command-line flags through [`run`]:
//!
//! - `--script <file.ron>`: run headless, following a [`Script`]; no window or GPU needed.
//! - `--out <dir>`: where scripted screenshots and state dumps go (default `target/octet-out`).
//! - `--seed <n>`: override the RNG seed.
//!
//! In a window: Esc quits, F2 saves a screenshot to `screenshots/`, F3 logs the state dump.

pub mod headless;
mod presenter;
mod window;

pub use headless::{Headless, Script, Step};
pub use presenter::Viewport;

use octet_core::{IVec2, Input, Rect, Rgba};
use octet_gfx::Canvas;
use std::path::PathBuf;

/// Static settings for a game.
#[derive(Clone, Debug)]
pub struct AppConfig {
    pub title: String,
    /// Virtual resolution in pixels. Everything is drawn at this size and scaled up.
    pub canvas_size: (u32, u32),
    /// Initial window scale factor.
    pub window_scale: u32,
    /// Fixed simulation rate.
    pub ticks_per_second: u32,
    /// Seed handed to the game. Same seed + same input = same run.
    pub seed: u64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self { title: "octet".into(), canvas_size: (320, 180), window_scale: 4, ticks_per_second: 60, seed: 1 }
    }
}

/// What a game gets once per fixed tick.
pub struct Ctx<'a> {
    pub input: &'a Input,
    /// Seconds per tick.
    pub dt: f32,
    /// Index of this tick since start.
    pub tick: u64,
    pub canvas_size: IVec2,
    quit: bool,
}

impl Ctx<'_> {
    pub fn quit(&mut self) {
        self.quit = true;
    }
}

/// A game. The engine owns the loop; the game owns its state.
///
/// Rules that keep runs reproducible (see docs/architecture.md, "Determinism"):
/// change state only in `update`; take randomness only from an `octet_core::Rng` seeded from
/// `AppConfig::seed`; never read the wall clock.
pub trait Game {
    /// Advance one fixed tick.
    fn update(&mut self, ctx: &mut Ctx);

    /// Draw the current state. Must not change game state.
    fn draw(&mut self, canvas: &mut Canvas);

    /// Color around the canvas when the window is not an exact multiple of it.
    fn letterbox(&self) -> Rgba {
        Rgba::BLACK
    }

    /// Called once per frame before ticks; poll `Watched` assets here for hot reload.
    fn poll_assets(&mut self) {}

    /// Human- and agent-readable dump of game state (RON recommended). Scripts write it with
    /// `Dump`, and tests assert on it.
    fn dump_state(&self) -> String {
        String::new()
    }

    /// Screen rectangle of a named UI element, so scripts can `ClickNode("id")` instead of
    /// hard-coding coordinates.
    fn locate(&self, _id: &str) -> Option<Rect> {
        None
    }
}

#[derive(Debug, Default)]
struct Args {
    script: Option<PathBuf>,
    out: Option<PathBuf>,
    seed: Option<u64>,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--script" => args.script = Some(val()?.into()),
            "--out" => args.out = Some(val()?.into()),
            "--seed" => args.seed = Some(val()?.parse().map_err(|e| format!("--seed: {e}"))?),
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    Ok(args)
}

/// Entry point for game binaries: windowed by default, headless with `--script`.
pub fn run<G: Game + 'static>(mut config: AppConfig, make_game: impl FnOnce(&AppConfig) -> G) {
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).try_init();
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}\nusage: [--script file.ron] [--out dir] [--seed n]");
            std::process::exit(2);
        }
    };
    if let Some(seed) = args.seed {
        config.seed = seed;
    }
    match args.script {
        Some(path) => {
            let out = args.out.unwrap_or_else(|| PathBuf::from("target/octet-out"));
            let script: Script = match octet_core::load_ron(&path) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(2);
                }
            };
            let game = make_game(&config);
            let mut h = Headless::new(&config, game);
            if let Err(e) = h.run_script(&script, &out) {
                eprintln!("script failed: {e}");
                std::process::exit(1);
            }
        }
        None => {
            let game = make_game(&config);
            if let Err(e) = window::run_windowed(config, game) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }
}
