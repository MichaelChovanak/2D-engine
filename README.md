# octet

A small 2D engine in Rust for pixel-art games with a limited palette, crisp integer scaling and
lots of particles. Content (screens, palettes, fonts, particle effects, balance) is RON data
that reloads while the game runs, and every game can run headless from a script for automated
testing.

```
cargo run -p clicker
```

![clicker](docs/images/clicker.png)

The first game is `games/clicker`, a number-goes-up incremental used to build out the UI
toolkit. See [docs/architecture.md](docs/architecture.md) for how the engine is put together.
