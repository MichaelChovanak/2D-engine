//! Clicker: number goes up. The first octet game, built to exercise the UI toolkit.
//!
//! Game state lives in [`State`] and changes only in `update`. Rules are plain functions on
//! `State` so tests and balance simulations can call them without any UI.

use octet::app::{AppConfig, Ctx, Game};
use octet::assets;
use octet::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const TICKS_PER_SECOND: u64 = 60;

/// Embedded copies always parse (tests check them), so a failure here is a programming error.
fn load<T>(r: Result<T, octet::core::AssetError>) -> T {
    r.unwrap_or_else(|e| panic!("embedded asset is invalid: {e}"))
}

fn asset(file: &str) -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")).join(file)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Balance {
    pub click_upgrade_base_cost: u64,
    pub auto_upgrade_base_cost: u64,
    /// Percent of the previous cost, e.g. 150 = +50% per purchase.
    pub cost_growth: u64,
}

/// Everything that is saved or simulated. No rendering state here.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct State {
    pub bits: u64,
    pub total_clicks: u64,
    pub click_level: u32,
    pub auto_level: u32,
    /// Bit-ticks accumulated toward the next automatic bit.
    pub auto_progress: u64,
    pub ticks: u64,
}

impl State {
    pub fn per_click(&self) -> u64 {
        1 + self.click_level as u64
    }
    pub fn per_second(&self) -> u64 {
        self.auto_level as u64
    }
    fn cost(base: u64, level: u32, growth: u64) -> u64 {
        (0..level).fold(base, |c, _| (c * growth).div_ceil(100))
    }
    pub fn click_cost(&self, b: &Balance) -> u64 {
        Self::cost(b.click_upgrade_base_cost, self.click_level, b.cost_growth)
    }
    pub fn auto_cost(&self, b: &Balance) -> u64 {
        Self::cost(b.auto_upgrade_base_cost, self.auto_level, b.cost_growth)
    }
    pub fn click(&mut self) -> u64 {
        let gain = self.per_click();
        self.bits += gain;
        self.total_clicks += 1;
        gain
    }
    pub fn buy_click(&mut self, b: &Balance) -> bool {
        let cost = self.click_cost(b);
        if self.bits < cost {
            return false;
        }
        self.bits -= cost;
        self.click_level += 1;
        true
    }
    pub fn buy_auto(&mut self, b: &Balance) -> bool {
        let cost = self.auto_cost(b);
        if self.bits < cost {
            return false;
        }
        self.bits -= cost;
        self.auto_level += 1;
        true
    }
    /// One fixed tick of passive income.
    pub fn tick(&mut self) {
        self.ticks += 1;
        self.auto_progress += self.per_second();
        self.bits += self.auto_progress / TICKS_PER_SECOND;
        self.auto_progress %= TICKS_PER_SECOND;
    }
}

pub fn config() -> AppConfig {
    AppConfig { title: "octet clicker".into(), ..Default::default() }
}

pub struct Clicker {
    pub state: State,
    balance: Watched<Balance>,
    palette_def: Watched<PaletteDef>,
    theme_def: Watched<ThemeDef>,
    screen: Watched<UiDef>,
    click_def: Watched<ParticlePresetDef>,
    buy_def: Watched<ParticlePresetDef>,

    palette: Palette,
    theme: Theme,
    font: BitmapFont,
    ui: Ui,
    click_fx: ParticlePreset,
    buy_fx: ParticlePreset,

    particles: Particles,
    popups: Popups,
    shake: Shake,
    stars: Vec<(IVec2, u32)>,
    canvas_size: IVec2,
}

impl Clicker {
    pub fn new(config: &AppConfig) -> Self {
        let balance: Watched<Balance> = load(Watched::new(asset("balance.ron"), include_str!("../assets/balance.ron")));
        let palette_def: Watched<PaletteDef> = load(Watched::new(assets::path("palette_default.ron"), assets::PALETTE));
        let theme_def: Watched<ThemeDef> = load(Watched::new(assets::path("theme_default.ron"), assets::THEME));
        let screen: Watched<UiDef> = load(Watched::new(asset("screen.ron"), include_str!("../assets/screen.ron")));
        let click_def: Watched<ParticlePresetDef> =
            load(Watched::new(asset("click_burst.ron"), include_str!("../assets/click_burst.ron")));
        let buy_def: Watched<ParticlePresetDef> =
            load(Watched::new(asset("buy_burst.ron"), include_str!("../assets/buy_burst.ron")));
        let font_def: BitmapFontDef = load(octet::core::parse_ron("font_5x7.ron", assets::FONT_5X7));

        let palette = Palette::from_def(palette_def.get()).expect("default palette");
        let theme = Theme::new(theme_def.get(), &palette);
        let font = BitmapFont::from_def(&font_def).expect("default font");
        let ui = Ui::new(screen.get());
        let click_fx = ParticlePreset::new(click_def.get().clone(), &palette);
        let buy_fx = ParticlePreset::new(buy_def.get().clone(), &palette);

        let (w, h) = config.canvas_size;
        let mut rng = Rng::new(config.seed);
        let stars = (0..60)
            .map(|_| (IVec2::new(rng.range_i32(0, w as i32 - 1), rng.range_i32(0, h as i32 - 1)), rng.next_u32()))
            .collect();

        let mut game = Self {
            state: State::default(),
            balance,
            palette_def,
            theme_def,
            screen,
            click_def,
            buy_def,
            palette,
            theme,
            font,
            ui,
            click_fx,
            buy_fx,
            particles: Particles::new(4096, config.seed ^ 0x5eed),
            popups: Popups::default(),
            shake: Shake::new(config.seed ^ 0x5ca1e),
            stars,
            canvas_size: IVec2::new(w as i32, h as i32),
        };
        game.refresh_ui();
        game
    }

    fn refresh_ui(&mut self) {
        let s = &self.state;
        let b = self.balance.get();
        self.ui.set_text("bits", format!("{} BITS", s.bits));
        self.ui.set_text("rates", format!("+{} PER CLICK   {}/S", s.per_click(), s.per_second()));
        self.ui.set_text("buy_click", format!("BETTER CLICK  {}", s.click_cost(b)));
        self.ui.set_text("buy_auto", format!("AUTO BIT  {}", s.auto_cost(b)));
        self.ui.set_enabled("buy_click", s.bits >= s.click_cost(b));
        self.ui.set_enabled("buy_auto", s.bits >= s.auto_cost(b));
        let screen = Rect::new(0, 0, self.canvas_size.x, self.canvas_size.y);
        self.ui.layout(screen, &self.font, &self.theme);
    }
}

impl Game for Clicker {
    fn update(&mut self, ctx: &mut Ctx) {
        self.canvas_size = ctx.canvas_size;
        self.refresh_ui();
        let pointer = ctx.input.pointer.pos;
        for event in self.ui.update(ctx.input, &self.theme) {
            let UiEvent::Clicked { id, rect } = event;
            let at = pointer.unwrap_or(rect.center());
            match id.as_str() {
                "click" => {
                    let gain = self.state.click();
                    self.particles.burst(&self.click_fx, at.as_vec2());
                    self.popups.spawn(format!("+{gain}"), at - IVec2::new(0, 8), self.palette.named("yellow"));
                    self.shake.add(0.25);
                }
                "buy_click" | "buy_auto" => {
                    let b = self.balance.get().clone();
                    let bought = if id == "buy_click" { self.state.buy_click(&b) } else { self.state.buy_auto(&b) };
                    if bought {
                        self.particles.burst(&self.buy_fx, rect.center().as_vec2());
                        self.popups.spawn("UPGRADE!", rect.center() - IVec2::new(0, 10), self.palette.named("lime"));
                    }
                }
                _ => {}
            }
        }
        self.state.tick();
        self.particles.update(ctx.dt);
        self.popups.update(ctx.dt);
        self.shake.update(ctx.dt);
        self.refresh_ui();
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        canvas.clear(self.palette.get(0));
        let t = self.state.ticks as u32;
        for &(p, phase) in &self.stars {
            // Each star twinkles on its own slow cycle.
            let c = match (t / 4).wrapping_add(phase) % 97 {
                0..=2 => "white",
                3..=40 => "slate",
                _ => "navy",
            };
            canvas.set(p.x, p.y, self.palette.named(c));
        }
        canvas.origin = self.shake.offset();
        self.ui.draw(canvas, &self.font, &self.theme);
        self.particles.draw(canvas);
        self.popups.draw(canvas, &self.font, self.theme.text_shadow);
        canvas.origin = IVec2::ZERO;
    }

    fn letterbox(&self) -> Rgba {
        self.palette.get(0)
    }

    fn poll_assets(&mut self) {
        let palette_changed = self.palette_def.poll();
        if palette_changed {
            match Palette::from_def(self.palette_def.get()) {
                Ok(p) => self.palette = p,
                Err(e) => log::error!("palette: {e}"),
            }
        }
        if self.theme_def.poll() || palette_changed {
            self.theme = Theme::new(self.theme_def.get(), &self.palette);
        }
        if self.screen.poll() {
            self.ui.reload(self.screen.get());
        }
        if self.click_def.poll() || palette_changed {
            self.click_fx = ParticlePreset::new(self.click_def.get().clone(), &self.palette);
        }
        if self.buy_def.poll() || palette_changed {
            self.buy_fx = ParticlePreset::new(self.buy_def.get().clone(), &self.palette);
        }
        self.balance.poll();
    }

    fn dump_state(&self) -> String {
        #[derive(Serialize)]
        struct Dump<'a> {
            state: &'a State,
            per_click: u64,
            per_second: u64,
            click_cost: u64,
            auto_cost: u64,
            particles: usize,
            popups: usize,
        }
        let b = self.balance.get();
        let d = Dump {
            state: &self.state,
            per_click: self.state.per_click(),
            per_second: self.state.per_second(),
            click_cost: self.state.click_cost(b),
            auto_cost: self.state.auto_cost(b),
            particles: self.particles.len(),
            popups: self.popups.len(),
        };
        ron::ser::to_string_pretty(&d, Default::default()).unwrap_or_default()
    }

    fn locate(&self, id: &str) -> Option<Rect> {
        self.ui.rect(id)
    }
}
