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

- **WASD**: Move in 8 directions (normalized diagonal speed, smooth sliding against pixel walkability masks or `.tileset.ron` collision)
- **Mouse Wheel / `[` `]`**: Zoom camera in and out smoothly
- **Left Shift**: Run (while moving)
- **Left Click**: Attack toward the cursor (melee hits require pointing the cursor on an enemy within reach; bows fire arrows toward the cursor)
- **Right Click**:
  - **Melee / Shield**: Raise a timed **Parry** ward (staggers attacking wolves and negates damage; off-hand shields extend the parry window)
  - **Nordic Hunting Bow**: Hold to **Draw** and charge shot power/speed; release (or press **Left Click**) to loose an arrow
- **1–0**: Magic & Ability Hotbar (`1` Frost Bolt, `2` Hearth Spark, `3` Frost Nova, `4` Valkyrie Ward, `5`–`0` prepared for future abilities)
- **E**: Interact — talk to NPCs, advance dialogs, open chests, or travel through connected level doors
- **I / Tab**: Open or close Cassian's Paper-Doll Inventory & Equipment screen
- **Q**: Quick-swap between owned weapons
- **1–9** *(while Inventory is open)*: Toggle equip on owned items directly
- **Mouse Hover** (in inventory): Preview item attributes and color-coded stat differences vs. currently equipped gear
- **Mouse Click / Up+Down+Enter**: Equip/unequip items (click any equipped slot box on the left to unequip)
- **Escape**: Quit

## Features

- **First World & Connected Levels**:
  - **Hearthstead Crossing** (`assets/levels/intro.ron`): A sprawling `5120×2304` snowbound valley. Cassian starts at the old southwest trailhead where the waystone road begins (signpost, cairn and abandoned sled), then walks the open, wind-swept snowfield northeast past the waystone and a frozen pond before discovering the Viking outpost, its timber bridge, the Azurine crystal shrine, a frozen lake with a wolf den, frost wolves, Elder Astrid, and Scout Freya.
  - **Hearthstead Longhouse** (`assets/levels/longhouse_interior.ron`): Warm Viking interior hall with carved timber knotwork walls, central stone long-hearth, feasting table, wolf-pelt rug, forge alcove, Blacksmith Torvald, Healer Maeve (restores full health), and armory/wardrobe chests.
- **NPCs, Dialogs & Quests**: Persistent `QuestJournal` with multi-line dialogs, overhead `!`/`?` NPC quest markers, a live quest tracker HUD, prerequisites, objectives (`TalkToNpc`, `DefeatWolves`, `LootChest`, `VisitLevel`), and automatic item rewards.
- **Frost Wolf AI**: Wolves prowl their home turf until Cassian enters their aggro range — an alert `!` pings overhead as they give chase. Wounded wolves always hunt their attacker, nearby packmates join the alarm, the pack separates to flank instead of stacking, escaping or dragging a wolf too far from its territory makes it disengage and trot home (with a tighter re-aggro radius), and shoreline-smooth collision keeps chases flowing around cliffs and water.
- **Layered WGSL Frost Shader** (`assets/shaders/frost_overlay.wgsl`): A screen-space cold pipeline rendered over the world — a full-screen **cold layer** (breathing glacial veil with drifting mist that deepens into cold shadow-blue at the corners), domain-warped crystalline frost dendrites hugging the edges, twinkling rime glints, gust-driven two-layer snow streaks with swaying flakes whose wind angle and speed swing over time, and dynamic warm clear-zones that melt frost around braziers, lanterns, glowing windows, equipped heat gear and Hearth Spark spells. Fades out smoothly indoors.
- **Painted Scene Levels & Pixel Walkability Masks (Option B)**: Levels can declare a bespoke hand-painted background PNG (`scene.background`), a black-and-white walkability mask PNG (`scene.walkmask`), optional foreground occlusion overlay (`scene.foreground`), and continuous Y-sorting—while keeping full backwards compatibility with legacy `.tileset.ron` tilemap levels.
- **Data-Driven Equipment (`.items.ron`)**: All weapons, shields, lanterns, and layered clothing live in `assets/items/equipment.items.ron`, backed by a validated `ItemRegistry` so custom levels can reference or extend gear without recompiling.
- **9-Slot Paper-Doll Inventory & Dual-Hand System**:
  - Live layered preview of **Cassian** surrounded by **Helmet**, **Layer 1: Base**, **Layer 2: Mid**, **Layer 3: Outer** (parted lapels reveal inner layers!), **Trousers**, **Gloves**, **Shoes**, **Main Hand**, and **Off Hand**.
  - Supports **1H weapons + shield/lantern** and **two-handed weapons** (e.g., *Hearthfire Claymore* occupies both hands and compares against both equipped hand items together).
  - Hovering any bag item or equipped slot shows its full attributes and color-coded deltas against the currently equipped gear.
- **Cohesive Stylized Nordic Storybook Art Suite**: Unified `128×128` Hi-DPI cel-shaded exterior tileset, Viking interior tileset, 18×4 layered hero + 15 clothing spritesheets, 4 NPCs, 3×4 frost wolf spritesheet, 8 props, and 22 item icons (including the Nordic Hunting Bow), rendered smoothly at `64×64` logical world scale.

## Running Specific Levels or Test Arena

```sh
cargo run -- --level levels/intro.ron
cargo run -- --level levels/longhouse_interior.ron
cargo run -- --test-level
```

In `--test-level`, Cassian has infinite health and can loot all 7 hand items (including the Nordic Hunting Bow) and
all wearable armor/clothing slots from the arena chests to test combat and
layering immediately.

For standalone builds, place the `assets` directory next to the executable,
or set `BEVY_ASSET_ROOT` to the directory containing `assets`.
