//! Windowed main loop: winit events in, fixed ticks, draw, present.

use crate::presenter::Presenter;
use crate::{AppConfig, Ctx, Game};
use octet_core::{FixedStep, IVec2, Input, Key};
use octet_gfx::Canvas;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

struct App<G: Game> {
    config: AppConfig,
    game: G,
    canvas: Canvas,
    clock: FixedStep,
    last: Instant,
    window: Option<Arc<Window>>,
    presenter: Option<Presenter>,
    /// Raw pointer position in window pixels.
    cursor: Option<(f64, f64)>,
    input: Input,
    error: Option<String>,
    screenshots: u32,
}

pub(crate) fn run_windowed<G: Game + 'static>(config: AppConfig, game: G) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        canvas: Canvas::new(config.canvas_size.0, config.canvas_size.1),
        clock: FixedStep::new(config.ticks_per_second),
        config,
        game,
        last: Instant::now(),
        window: None,
        presenter: None,
        cursor: None,
        input: Input::default(),
        error: None,
        screenshots: 0,
    };
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}

fn map_key(code: KeyCode) -> Option<Key> {
    use KeyCode::*;
    Some(match code {
        Escape => Key::Escape,
        Enter | NumpadEnter => Key::Enter,
        Space => Key::Space,
        Tab => Key::Tab,
        Backspace => Key::Backspace,
        ArrowUp => Key::Up,
        ArrowDown => Key::Down,
        ArrowLeft => Key::Left,
        ArrowRight => Key::Right,
        F1 => Key::F1,
        F2 => Key::F2,
        F3 => Key::F3,
        _ => {
            let name = format!("{code:?}");
            let c = name.strip_prefix("Key").or_else(|| name.strip_prefix("Digit"))?;
            let mut chars = c.chars();
            let ch = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            Key::Char(ch)
        }
    })
}

impl<G: Game> App<G> {
    fn update_pointer_pos(&mut self) {
        self.input.pointer.pos = match (self.cursor, &self.presenter) {
            (Some((x, y)), Some(p)) => p.viewport.to_canvas(x, y, self.canvas.size()),
            _ => None,
        };
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let elapsed = now - self.last;
        self.last = now;
        self.game.poll_assets();

        let ticks = self.clock.advance(elapsed);
        for _ in 0..ticks {
            let mut ctx = Ctx {
                input: &self.input,
                dt: self.clock.dt(),
                tick: self.clock.tick_count(),
                canvas_size: self.canvas.size(),
                quit: false,
            };
            self.game.update(&mut ctx);
            if ctx.quit {
                event_loop.exit();
            }
            // Edges are delivered to exactly one tick.
            self.input.pointer.pressed = false;
            self.input.pointer.released = false;
            self.input.keys_pressed.clear();
        }

        self.canvas.origin = IVec2::ZERO;
        self.game.draw(&mut self.canvas);
        let letterbox = self.game.letterbox();
        if let Some(p) = &mut self.presenter {
            p.present(&self.canvas, letterbox);
        }
    }

    fn screenshot(&mut self) {
        self.screenshots += 1;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let path = std::path::PathBuf::from(format!("screenshots/{stamp}_{}.png", self.screenshots));
        match self.canvas.write_png(&path, 3) {
            Ok(()) => log::info!("saved {}", path.display()),
            Err(e) => log::error!("screenshot failed: {e}"),
        }
    }
}

impl<G: Game> ApplicationHandler for App<G> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let (w, h) = self.config.canvas_size;
        let s = self.config.window_scale.max(1);
        let attrs = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(PhysicalSize::new(w * s, h * s))
            .with_min_inner_size(PhysicalSize::new(w, h));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.error = Some(format!("could not create window: {e}"));
                event_loop.exit();
                return;
            }
        };
        let display = Box::new(event_loop.owned_display_handle());
        match Presenter::new(window.clone(), display, self.canvas.size()) {
            Ok(p) => self.presenter = Some(p),
            Err(e) => {
                self.error = Some(format!("could not start GPU: {e}"));
                event_loop.exit();
                return;
            }
        }
        self.window = Some(window);
        self.last = Instant::now();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(p) = &mut self.presenter {
                    p.resize(size.width, size.height);
                }
                self.update_pointer_pos();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some((position.x, position.y));
                self.update_pointer_pos();
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                self.input.pointer.pos = None;
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => match state {
                ElementState::Pressed => {
                    self.input.pointer.down = true;
                    self.input.pointer.pressed = true;
                }
                ElementState::Released => {
                    self.input.pointer.down = false;
                    self.input.pointer.released = true;
                }
            },
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else { return };
                let Some(key) = map_key(code) else { return };
                if event.state == ElementState::Pressed {
                    if event.repeat {
                        return;
                    }
                    match key {
                        Key::Escape => event_loop.exit(),
                        Key::F2 => self.screenshot(),
                        Key::F3 => log::info!("state:\n{}", self.game.dump_state()),
                        _ => {}
                    }
                    if !self.input.keys_down.contains(&key) {
                        self.input.keys_down.push(key);
                    }
                    self.input.keys_pressed.push(key);
                } else {
                    self.input.keys_down.retain(|k| *k != key);
                }
            }
            WindowEvent::RedrawRequested => {
                self.frame(event_loop);
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}
