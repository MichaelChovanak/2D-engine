# octet engine architecture

Audience: coding and game-design agents working in this repository. Michael sets the
high-level direction; agents own the details and must validate their own work (see
[Validation](#validation-agents-check-their-own-work)). Keep this document current: when a
change alters a rule or a structure described here, update this file in the same pull request.

## Goals

- A reusable 2D engine so each new game starts from solved problems: windowing, pixel
  rendering, text, UI, particles, data loading, testing.
- The look: low-resolution pixel art, a limited palette, crisp integer scaling, and particle
  effects for life and impact. Touchstones: Tiny Rogues, 10 Million Pixels.
- Rust, cross-platform (Windows, macOS, Linux now; web later).
- Code-only today, but every piece of content is data, so editors can be added later.
- Every feature is verifiable by an agent without a human looking at it.

## Games on the roadmap

1. **Clicker** (`games/clicker`, in progress): a pure number-goes-up incremental. Its job is to
   make the UI toolkit excellent: layout, buttons, labels, disabled states, juice.
2. **Spaceship incremental** (next): a ship drifts through space toward a goal distance
   (something like a billion light years). Meteors float in and are mined; creatures attack and
   are fought; resources upgrade the ship. Expect it to need: sprites and sprite sheets,
   world-space entities with a camera, collision, more particle presets (mining sparks,
   explosions, engine trails, parallax starfields), big-number formatting, save/load, offline
   progress. Design engine additions with this game in mind, but build them when a game needs
   them, not before.

## Workspace layout

```
Cargo.toml              workspace; shared dependency versions live here
crates/
  octet_core/           math (IVec2, Vec2, Rect), Rgba + Palette, Rng (PCG32), FixedStep,
                        Input, RON asset loading and hot reload (Watched<T>)
  octet_gfx/            Canvas (CPU framebuffer), primitives, BitmapFont, bevelled frames,
                        PNG export, golden-image checks
  octet_ui/             data-defined UI trees: layout, input routing, theme, Popups
  octet_fx/             particles (presets, pooled simulation, drawing), screen Shake
  octet_app/            Game trait, window + wgpu presenter, main loop, Headless runner,
                        Script runner, command-line flags
  octet/                facade: re-exports the above, embeds default assets, prelude
assets/engine/          default palette, 5x7 font, UI theme (RON)
games/<name>/           one crate per game: src/lib.rs (game), src/main.rs (3 lines),
                        assets/, scripts/, tests/, tests/golden/
docs/                   this file
```

Dependency direction is strictly downward: `core` <- `gfx` <- `ui`, `fx` <- `app` <- `octet`
<- games. Only `octet_app` touches winit or wgpu. Games depend only on `octet` (plus serde/ron).

## Main loop and time

- Logic runs at a fixed 60 ticks per second (`AppConfig::ticks_per_second`). `FixedStep`
  accumulates real time and runs whole ticks; at most 8 per frame, so stalls cannot spiral.
- Rendering happens once per frame after the ticks. `Game::draw` must not change game state.
- Input edges (`pressed`, `released`, `keys_pressed`) are delivered to exactly one tick.
- Durations and speeds in data are per second; multiply by `ctx.dt` (seconds per tick).
- `Game` trait: `update(ctx)`, `draw(canvas)`, plus optional `poll_assets`, `dump_state`,
  `locate(id)`, `letterbox`. See `crates/octet_app/src/lib.rs`.

## Determinism

Same seed + same input sequence = same state and same pixels. This is what makes headless tests,
golden images and balance simulations trustworthy. Rules:

- Change state only in `update`.
- All randomness comes from an `octet_core::Rng` seeded from `AppConfig::seed` (or derived from
  it, e.g. `seed ^ 0x5eed`). Never use `rand::thread_rng`, the clock, `HashMap` iteration
  order, or addresses to make decisions.
- Never read the wall clock in game code; count ticks.
- Float math is deterministic per platform and build. Golden images are produced on Linux CI
  conventions; if a golden test is ever flaky across platforms, move the sensitive logic to
  integers before blessing a new image.

## Rendering

- The game draws into a `Canvas`: an RGBA framebuffer at the virtual resolution (default
  320x180, 16:9, scales to 1280x720 at 4x and 1920x1080 at 6x).
- Drawing is on the CPU, so it is testable without a GPU. The presenter (`octet_app/presenter.rs`)
  uploads the canvas to a texture each frame and draws it with nearest-neighbour sampling at the
  largest integer scale that fits the window, letterboxed with palette color 0.
- `Canvas::origin` offsets every draw call: used for screen shake now, cameras later.
- Colors come from the `Palette` (by name). Never hard-code RGB in game code; a palette swap
  must re-skin the whole game. Unknown names render magenta so mistakes are visible.
- Fades are done by stepping through palette ramps, not alpha blending.
- Performance budget: the CPU canvas is 57,600 pixels; tens of thousands of 1px particles per
  frame are fine. If a future game needs much more (full-screen effects, large sprites, lighting),
  add a GPU sprite/particle batch behind the same drawing calls rather than changing game code.
- Fonts: `BitmapFont` from RON, glyphs drawn as `#`/`.` rows (`assets/engine/font_5x7.ron`),
  proportional widths, lowercase falls back to uppercase, unknown glyphs draw as `?`.

## UI toolkit

UI is the core of the first game and a high-return area, so it gets the most care.

- A screen is a RON `UiDef`: a tree of nodes with `kind` (Group, Panel, Column, Row, Label,
  Button), `anchor`, `offset`, optional fixed `size`, `padding`, `children` and an optional `id`.
- Layout is two-pass (measure bottom-up, place top-down) and reruns only when text, visibility or
  screen size changes.
- Game code never builds widgets. It calls `ui.set_text(id, ..)`, `set_enabled`, `set_visible`,
  reads `ui.rect(id)`, and handles `UiEvent::Clicked { id, rect }` from `ui.update(input)`.
- A click is press and release on the same enabled button.
- Styling is a `ThemeDef` (RON) of palette color names. Buttons pick a named style
  (`Button(text: "GO", style: Some("primary"))`; "default" otherwise). A style has a look per
  state (normal, hover, pressed, disabled), a label scale (2 for a screen's hero button) and
  the colors of its click ring.
- Button anatomy (`octet_ui/src/button.rs`): outline with clipped corners, a bevelled face
  (light top/left, dark right, dithered step into shade rows, corner glint) standing on a lip
  `button_depth` pixels tall. Motion is per tick, 1px per tick: hover lifts the face 1px, a
  held button sinks into the lip, and release springs back with squash and stretch plus a
  ring that expands and fades through the style's colors over `pop_ticks`.
- Juice lives in the engine, not each game: the button animations above, `Popups` floats
  "+5" text, `Shake` adds screen shake, particles burst at the pointer.
- Check UI animation frame by frame with the `Frames` script step (see Validation), and
  look at the frames before calling a visual change done.
- `Ui::reload` swaps in an edited definition while keeping text and state by id.
- Planned when a game needs them: tooltips, progress bars, scroll lists, tabs, sprite-based
  nine-slices, keyboard and gamepad focus navigation, big-number formatting helpers.

## Particles and effects

- `ParticlePresetDef` (RON): count, speed, direction and spread in degrees (0 = right,
  90 = down), lifetime, gravity, drag, size, spawn radius, and a color ramp of palette names.
- `Particles` is a fixed-capacity pool with its own seeded RNG; bursts past capacity are
  truncated, never reallocated. Update once per tick, draw once per frame.
- `Shake` uses trauma (adds up, decays, offset grows with trauma squared).
- Planned: continuous emitters (engine trails, ambient dust), emitter attachment to entities,
  per-particle collision with a floor or the UI.

## Data and assets

- Every tunable thing is RON, deserialized into a `*Def` struct with serde: palettes, fonts,
  themes, screens, particle presets, balance numbers. Editors later will read and write the same
  files.
- Load content with `Watched::new(path, include_str!(..))`. It reads the file on disk when
  present (and reloads it when it changes; `poll` it from `Game::poll_assets`), and falls back to
  the embedded copy (web, shipped builds). A broken edit logs an error and keeps the last good
  value.
- Resolve `*Def` against the palette into a runtime type (`Theme`, `ParticlePreset`) and rebuild
  the runtime type when either the def or the palette reloads.
- Engine defaults are in `assets/engine` and exposed by `octet::assets`.
- Vectors are written `(x, y)` in RON.

## Validation: agents check their own work

Michael should not be the quality gate. Every change must come with evidence an agent produced:

1. **Unit tests** for engine logic (`cargo test`). Layout, input routing, particles, font
   measurement and the fixed-step clock all have them; extend them with each feature.
2. **Headless game tests** (`games/<game>/tests/`): construct the real game, wrap it in
   `Headless`, drive it with `click_node("id")`, `click(pos)`, `key(k)`, `run_ticks(n)`, and
   assert on game state. Click UI by id via `Game::locate`, not by coordinates.
3. **Golden images**: `octet::gfx::golden::check(h.render(), path)` compares pixels with a PNG
   in `tests/golden/`. A mismatch writes `.actual.png` and `.diff.png` (differences in magenta)
   next to it. When a visual change is intended, run `OCTET_BLESS=1 cargo test`, then look at
   the new PNG (agents can read images) before committing it. Never bless without looking.
4. **Balance simulations**: game rules are plain functions on a `State` struct, so a test can
   simulate hours of play in milliseconds with a scripted player and assert on pacing (see
   `greedy_player_pacing` in the clicker).
5. **Scripted runs** for exploration and review: every game binary accepts
   `--script file.ron --out dir [--seed n]` and runs headless, no window or GPU needed. A
   script is a list of `Wait(n)`, `MoveTo((x, y))`, `Click((x, y))`, `ClickNode("id")`,
   `Press((x, y))`, `PressNode("id")`, `Release`, `Key(k)`, `FastForward(ticks)`,
   `Screenshot("name")`, `Frames("name", n)` (one PNG per tick for n ticks, to review an
   animation) and `Dump("name")` steps. Screenshots are PNGs at 3x; dumps are
   `Game::dump_state` as RON. Examples:
   `cargo run -p clicker -- --script games/clicker/scripts/smoke.ron --out target/octet-out/smoke`
   and `.../button_anim.ron` for a frame-by-frame button capture. To view many frames at once,
   crop and tile them with ImageMagick:
   `montage f_*.png -tile 8x -geometry +2+2 strip.png`.
6. **Real window check** (when touching `octet_app`): in a Linux container,
   `apt-get install -y libxkbcommon-x11-0 libegl1 mesa-vulkan-drivers xdotool x11-apps imagemagick`
   then run the game under `xvfb-run -a -s "-screen 0 1400x800x24"`, drive the mouse with
   `xdotool mousemove X Y click 1`, and capture with `xwd -root -silent | convert xwd:- out.png`.
   wgpu runs on llvmpipe (software Vulkan). Keyboard focus is unreliable without a window manager.

For a pull request, include in its description what was validated and how, and attach or link
key screenshots for visual changes so Michael can review direction at a glance.

## Conventions

- Rust 2024 edition, `unsafe_code = "forbid"` across the workspace.
- Before pushing: `cargo fmt --all`, `cargo clippy --all-targets` with no warnings,
  `cargo test` green.
- Errors in content never crash a running game: log and fall back. Programming errors
  (an invalid embedded asset) may panic at startup, and a test must catch them.
- Public items get a doc comment saying what they are for; keep comments about *why*.
- New engine features need a consumer: build them when a game needs them, in the engine crate
  that owns the concern, with tests.
- Keep game-specific code in the game crate. If two games need it, move it into the engine.
- Coordinates: integer canvas pixels, origin top-left, +y down.

## Web (planned)

winit and wgpu support the web. The loop already avoids blocking calls in the frame and file
access falls back to embedded assets. A web build needs an async presenter init and a
`wasm32` entry point; add it when a game is ready to share in a browser.
