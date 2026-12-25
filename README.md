# frozen-lands

A small 2D Bevy game.

Install stable Rust with [rustup](https://rustup.rs/), then run:

```sh
cargo run
```

Bevy 0.20 requires Rust 1.97.1 or newer. On Linux, Bevy also requires the
native dependencies listed in its [Linux setup guide](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).

## Controls

- **WASD**: Move
- **Left Shift**: Run (while moving)
- **Space**: Attack in the direction you face (nearby enemies can be hit from any side)
- **E**: Open a nearby Weapons Chest, Clothing Chest, or Campsite Chest
- **I / Tab**: Open or close the Inventory & Equipment panel
- **Q**: Quick-swap between owned sword variants
- **1–9**: Toggle equip on inventory items directly
- **Up / Down + Enter** (or **mouse click**): Navigate and equip/unequip items inside the inventory
- **Drag and drop**: Drag owned gear onto its matching equipment slot. Drag equipped gear back to the bag to unequip it; dropping another item onto an occupied slot replaces it. Use the mouse wheel to scroll either panel.
- **Escape**: Quit

## Features

- **Dual Sword Variants**:
  - **Frostbrand Longsword**: Fast crystalline blade with crisp reach (`96` range, `25` damage).
  - **Hearthfire Claymore**: Heavy rune-forged greatsword with wide cleave arc (`128` range, `50` damage).
- **6-Layer Clothing System**: Pixel-locked hero spritesheets (`18x4` frames with Idle, Walk, Run, Attack, Interact, and Hurt animations in 4 directions) supporting independent trousers, boots, base tunic, middle chainmail, outer coat, and headgear layers that contribute Armor and Warmth. Chainmail can be worn over a tunic and beneath a coat.
- **World & Test Arena Props**: Animated stone braziers, weapon racks, outfit stands, supply crates, barrels, glacial ice crystals, and a combat training dummy.

Run a RON level by asset path, or use the hard-coded enemy & equipment test arena:

```sh
cargo run -- --level levels/intro.ron
cargo run -- --test-level
```

RON files under `assets/levels` define map dimensions and tile size, arbitrary
tile layers (texture path, depth, optional fill tile, and explicit tile
placements or rectangular fills), metadata, and supported entity placements
such as the player spawn, wolves, chests, and world props. Tile indices refer
to the row-major grid of the named texture using the level's tile size. The
level file is loaded and parsed once at startup; `--level` paths are relative
to the asset root.

The normal world is described in `assets/levels/intro.ron`. Add another RON
level and select it with `--level levels/your-level.ron`.

In the test arena, player health is infinite and the player starts with inner
base clothes and no weapon. Loot the **Weapons Chest** (both sword variants)
and the **Clothing Chest** (coats, headgear, chainmail hauberk, ranger
trousers, and ironshod boots), test weapon reach on the indestructible
**Training Dummy**, or battle the chasing wolves.

For standalone builds, place the `assets` directory next to the executable,
or set `BEVY_ASSET_ROOT` to the directory containing `assets`.
