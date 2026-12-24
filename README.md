# frozen-lands

A small 2D Bevy game.

Install stable Rust with [rustup](https://rustup.rs/), then run:

```sh
cargo run
```

Bevy 0.20 requires Rust 1.97.1 or newer. On Linux, Bevy also requires the
native dependencies listed in its [Linux setup guide](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).

Move with WASD, hold left Shift to run, and press Escape to quit. The camera
follows the player through a small campsite, farmland, and forest, with a road
crossing the river.

For standalone builds, place the `assets` directory next to the executable,
or set `BEVY_ASSET_ROOT` to the directory containing `assets`.
