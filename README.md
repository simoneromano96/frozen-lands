# frozen-lands

A cozy 2D Bevy RPG set in the snowbound world of Eryndor, following **Cassian**
through **Hearthstead Crossing** and its Viking-built timber longhouse on the
road toward Winterholme.

Install stable Rust with [rustup](https://rustup.rs/), then run:

```sh
cargo run
```

Bevy 0.20 requires Rust 1.97.1 or newer. On Linux, Bevy also requires the
native dependencies listed in its [Linux setup guide](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).

## Controls

- **WASD**: Move (respects walkable tiles from `.tileset.ron` metadata)
- **Left Shift**: Run (while moving)
- **Space**: Attack in the direction you face (nearby enemies can be hit from any side)
- **E**: Interact — talk to NPCs, advance dialogs, open chests, or travel through connected level doors
- **I / Tab**: Open or close Cassian's Paper-Doll Inventory & Equipment screen
- **Q**: Quick-swap between owned weapons
- **1–9**: Toggle equip on owned items directly
- **Mouse Hover** (in inventory): Preview item attributes and color-coded stat differences vs. currently equipped gear
- **Mouse Click / Up+Down+Enter**: Equip/unequip items (click any equipped slot box on the left to unequip)
- **Escape**: Quit

## Features

- **First World & Connected Levels**:
  - **Hearthstead Crossing** (`assets/levels/intro.ron`): Snowbound Viking outpost, timber bridge across the frozen river, Azurine crystal shrine, frost wolves, Elder Astrid, and Scout Freya.
  - **Hearthstead Longhouse** (`assets/levels/longhouse_interior.ron`): Warm Viking interior hall with carved timber knotwork walls, central stone long-hearth, feasting table, wolf-pelt rug, forge alcove, Blacksmith Torvald, Healer Maeve (restores full health), and armory/wardrobe chests.
- **NPCs, Dialogs & Quests**: Persistent `QuestJournal` with multi-line dialogs, overhead `!`/`?` NPC quest markers, a live quest tracker HUD, prerequisites, objectives (`TalkToNpc`, `DefeatWolves`, `LootChest`, `VisitLevel`), and automatic item rewards.
- **Tileset Preloading & Metadata (`.tileset.ron`)**: Every RON level declares `tilesets` to preload before spawning. Each `.tileset.ron` file documents every tile's `index`, semantic `name`, `kind`, `walkable` collision flag, and `description`.
- **9-Slot Paper-Doll Inventory & Dual-Hand System**:
  - Live layered preview of **Cassian** surrounded by **Helmet**, **Layer 1: Base**, **Layer 2: Mid**, **Layer 3: Outer** (parted lapels reveal inner layers!), **Trousers**, **Gloves**, **Shoes**, **Main Hand**, and **Off Hand**.
  - Supports **1H weapons + shield/lantern** and **two-handed weapons** (e.g., *Hearthfire Claymore* occupies both hands and compares against both equipped hand items together).
  - Hovering any bag item or equipped slot shows its full attributes and color-coded deltas against the currently equipped gear.
- **Cohesive Semi-Realistic Cute Nordic/Viking Art Suite**: Unified `64x64` exterior tileset, Viking interior tileset, 18×4 layered hero + 15 clothing spritesheets, 4 NPCs, 3×4 frost wolf spritesheet, 8 props, and 21 item icons.

## Running Specific Levels or Test Arena

```sh
cargo run -- --level levels/intro.ron
cargo run -- --level levels/longhouse_interior.ron
cargo run -- --test-level
```

In `--test-level`, Cassian has infinite health and can loot all 6 hand items and
all wearable armor/clothing slots from the arena chests to test combat and
layering immediately.

For standalone builds, place the `assets` directory next to the executable,
or set `BEVY_ASSET_ROOT` to the directory containing `assets`.
