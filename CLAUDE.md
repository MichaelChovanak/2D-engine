# octet: 2D pixel-art engine

Read [docs/architecture.md](docs/architecture.md) before changing anything. It covers the
crate layout, main loop, determinism rules, rendering, UI, particles, data assets and, most
importantly, how to validate your own work without a human reviewer.

Quick reference:

- Run the clicker: `cargo run -p clicker` (Esc quits, F2 screenshot, F3 logs state).
- Headless scripted run: `cargo run -p clicker -- --script games/clicker/scripts/smoke.ron --out target/octet-out/smoke`
- Before pushing: `cargo fmt --all && cargo clippy --all-targets && cargo test`
- Intended visual change: `OCTET_BLESS=1 cargo test`, then look at the new golden PNGs.
- Content is RON under `assets/` (engine) and `games/<name>/assets/` (game); it hot-reloads.
- Michael owns direction; agents own implementation and quality. Put validation evidence
  (tests, screenshots, state dumps) in every pull request.
