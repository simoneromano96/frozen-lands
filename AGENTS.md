# AGENTS.md — Frozen Lands

Guidance for any AI agent or contributor working in this repo. This file is
intentionally short: it is the entry point, not the encyclopedia. Follow the
links instead of duplicating detail here.

## What this is

A cozy 2D Bevy RPG (Rust, Bevy 0.20) set in snowbound Eryndor, following
**Cassian** through Hearthstead Crossing and its Viking longhouse on the road
to Winterholme. Player-facing overview: [README.md](README.md). World and
story bible: [STORY.md](STORY.md).

## Run and test

```sh
cargo run                                                   # default: levels/intro.ron
cargo run -- --level levels/intro.ron                       # Hearthstead Crossing
cargo run -- --level levels/longhouse_interior.ron          # Hearthstead Longhouse
cargo run -- --test-level                                   # test arena (infinite health, all loot)
cargo test                                                  # inline unit tests live next to the code
cargo fmt
```

- Rust: stable toolchain (`rust-toolchain.toml`); Bevy 0.20 needs Rust
  1.97.1+. On Linux, install Bevy's native deps first (see README).
- `--level` and `--test-level` are mutually exclusive (the binary exits
  with code 2 if both are given).
- For standalone builds, put `assets/` next to the executable or set
  `BEVY_ASSET_ROOT` to the directory containing `assets/`.

## Repo map

| Path | What lives there |
| --- | --- |
| `src/main.rs` | Binary entry point, CLI level selection, plugin registration |
| `src/player/` | Cassian, movement, combat (`attack.rs`: melee, parry, bow, projectiles) |
| `src/abilities/` | Magic & ability hotbar — see the separated skill set below |
| `src/inventory/` | Data-driven equipment (`catalog.rs`, `ItemRegistry`) and paper-doll UI |
| `src/quest/` | `QuestJournal`, NPC dialogs, quest tracker UI |
| `src/world/` | Level loading, tilemaps/tilesets, enemies, frost shader, test arena |
| `assets/levels/*.ron` | Levels (Option B painted scenes + legacy tilemap levels) |
| `assets/items/equipment.items.ron` | All weapons, shields and layered clothing |
| `assets/tiles/*.tileset.ron` | Tile definitions and collision for tilemap levels |
| `assets/shaders/frost_overlay.wgsl` | Frost overlay shader |

## Skill set — separated, not in this file

The full skill/ability set (hotbar slots, mana and cooldown rules, per-skill
effects and numbers, and how to add a new skill) lives **separately** in its
own skill file:

**[.agents/skills/frozen-lands-abilities/SKILL.md](.agents/skills/frozen-lands-abilities/SKILL.md)**

Read that file before touching `src/abilities/`, the 1–0 hotbar, mana,
cooldowns, or spell projectiles. Do not copy its tables into this file.

When you add or change a skill, update all of these in the same change:

1. `src/abilities/mod.rs` — the code is the source of truth (names, mana
   costs, cooldowns, effects).
2. `.agents/skills/frozen-lands-abilities/SKILL.md` — keep its skill table
   in sync with the code.
3. The Controls section of `README.md` — one player-facing line.
4. The ability tests in `src/abilities/mod.rs` (`#[cfg(test)]`).

## Conventions observed in this codebase

- **One plugin per domain.** Each module exposes a `*Plugin` struct
  (`PlayerPlugin`, `InventoryPlugin`, `AbilityPlugin`, `QuestPlugin`,
  `WorldPlugin`, `FrostShaderPlugin`) registered in `src/main.rs`.
  Resources are created with `init_resource`; UI lives in a sibling
  `ui.rs` (`player` is the exception: `attack.rs` + `movement.rs`).
- **Explicit system ordering.** Ordering matters (e.g. abilities run
  `.after(crate::player::attack)`); use `.chain()` / `.after()` rather
  than relying on registration order.
- **Data-driven content.** Levels, items and tilesets are RON + serde
  under `assets/`, loaded and validated through registries (e.g.
  `ItemRegistry::load_default()`). Prefer extending RON data over
  hard-coding content in Rust — but a RON schema change means updating
  the serde structs, the `.ron` files, and their tests together.
- **Two level formats, both supported.** Option B painted-scene levels
  (`scene.background` + `scene.walkmask`) are current; legacy
  `.tileset.ron` tilemap levels must keep working.
- **Tests are inline and lightweight.** Each module has `#[cfg(test)]`
  tests that build a minimal `App` (init only the resources/systems
  under test, spawn entities directly, then `app.update()`). Follow
  that pattern instead of needing a window or the full game.
- **Bevy 0.20 APIs.** e.g. `MessageWriter<AppExit>` (not `EventWriter`),
  `ImagePlugin::default_linear()`, `bevy_ecs_tilemap` with the `atlas`
  feature. Check existing code before assuming an older Bevy API.

## Assets

- Asset paths in code and RON are relative to `assets/`
  (e.g. `"levels/intro.ron"`, `"items/sword_frostbrand.png"`).
- Do not rename or move an asset without grepping code and RON for the
  old path first.
- Style is a cohesive stylized Nordic storybook suite; new art should
  match the existing palettes/sizes rather than introducing a new look.

## Story continuity

`STORY.md` is canon for lore. Key constraints: the game follows Cassian
(the Winterholme background story is history/legend, not present-day
characters), and the hidden truth about the Azurine meteorites is **not
yet revealed in-game** — do not surface it in dialog or quests.

## Before finishing a change

- `cargo test` passes (and `cargo fmt` is clean).
- Run the affected level (`cargo run -- --level ...`) or `--test-level`
  when gameplay, assets, or UI changed.
- If you changed a skill, confirm the separated skill file, README, and
  tests still match the code (see the checklist above).
