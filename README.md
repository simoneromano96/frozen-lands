# frozen-lands

A small 2D Bevy game.

Install stable Rust with [rustup](https://rustup.rs/), then run:

```sh
cargo run
```

Bevy 0.20 requires Rust 1.97.1 or newer. On Linux, Bevy also requires the
native dependencies listed in its [Linux setup guide](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).

Move with WASD, hold left Shift to run, press Space to attack in the direction
you face (nearby enemies can be hit from any side), and press Escape to quit.
The camera follows the player through a snowbound campsite, frozen fields, and
frosted forest, with a road crossing an icy river.

Run a RON level by asset path, or use the hard-coded enemy test arena:

```sh
cargo run -- --level levels/intro.ron
cargo run -- --test-level
```

RON files under `assets/levels` define map dimensions and tile size, arbitrary
tile layers (texture path, depth, optional fill tile, and explicit tile
placements or rectangular fills), metadata, and supported entity placements
such as the player spawn and wolves. Tile indices refer to the row-major grid
of the named texture using the level's tile size. The level file is loaded and
parsed once at startup; `--level` paths are relative to the asset root. The
test arena remains hard-coded, and player health is infinite there.

The normal world is described in `assets/levels/intro.ron`. Add another RON
level and select it with `--level levels/your-level.ron`.

For standalone builds, place the `assets` directory next to the executable,
or set `BEVY_ASSET_ROOT` to the directory containing `assets`.
