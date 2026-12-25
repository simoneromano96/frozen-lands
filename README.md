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

Run the enemy test arena with:

```sh
cargo run -- --test-level
```

Wolves chase and attack the player in this arena, where player health is infinite.
Hit a nearby wolf with an attack to defeat it.

The normal world is described in `assets/levels/intro.ron` and parsed once when
the game starts. Level definitions use typed RON fields for map regions,
tree groups, and decorations; atlas tile indices remain in Rust. The test arena
remains hard-coded.

For standalone builds, place the `assets` directory next to the executable,
or set `BEVY_ASSET_ROOT` to the directory containing `assets`.
