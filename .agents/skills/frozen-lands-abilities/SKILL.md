---
name: frozen-lands-abilities
description: >-
  Frozen Lands in-game skill set (Cassian's magic/ability hotbar, slots 1-0).
  Use whenever working on src/abilities/, AbilityId, AbilityBar, mana or
  cooldowns, the hotbar UI, spell projectiles (FrostBolt, HearthSpark),
  FrostNova AoE, Valkyrie Ward healing, or adding/changing an ability.
  The code in src/abilities/mod.rs is the source of truth; keep this
  file's tables in sync with it.
---

# Frozen Lands — Skill Set (Abilities)

This file is the separated skill set for Frozen Lands. It was split out of
`AGENTS.md` (which now only links here) so agent instructions stay lean.
**`src/abilities/mod.rs` is the source of truth** — if a number here ever
disagrees with the code, trust the code and fix this file in the same change.

## Source-of-truth map

| File | What lives there |
| --- | --- |
| `src/abilities/mod.rs` | `AbilityId` (names, mana costs, cooldowns, accent colors), `AbilityBar`/`AbilitySlot`, `tick_abilities_and_mana`, `cast_abilities`, `AbilityPlugin`, tests |
| `src/abilities/ui.rs` | Hotbar UI: `setup_hotbar_ui`, `update_hotbar_ui`, mana/combat status strip |
| `src/player/attack.rs` | `spawn_projectile`, `update_projectiles`, `apply_damage_to_target`, `ProjectileKind`, `STAGGERED_DAMAGE_MUL` |
| `src/player/mod.rs` | `Player`, `Health` (heal caps at 100; `Infinite` in `--test-level`), `CursorWorldPos` |
| `src/world/enemy.rs` | `Enemy` status effects (`chill_timer`, `stagger_timer`, `hp`) |

## Hotbar and mana (global rules)

- **10 slots**, keys `1–9, 0` (`HOTBAR_KEYS` = `Digit1`…`Digit9`, `Digit0`;
  labels `"1"`…`"9"`, `"0"`).
- **Mana:** starts at 100/100, regenerates **8/sec** up to `max_mana` 100
  (`AbilityBar::default`, ticked in `tick_abilities_and_mana`).
- A slot is castable only if it is **non-empty, off cooldown, and mana ≥
  cost**. Mana is deducted and the cooldown reset only on a successful
  cast. Failures show a notification via `InventoryUiState` and spend
  nothing: `Ability slot N is empty`, `X recharging (N.Ns)`,
  `Not enough mana for X (N needed)`.
- Casting is **blocked while a dialog is open** (`ActiveDialog`) or the
  **inventory is open** (`InventoryUiState.open`) — this is also why keys
  `1–9` can quick-equip items in the inventory without casting spells.
- **Aiming:** toward the cursor (`CursorWorldPos`) when the cursor is
  more than ~1px from Cassian, otherwise Cassian's facing direction.
  Casting also turns Cassian to face the aim and plays the interact
  animation (`player.trigger_interact()`).
- **System order:** `AbilityPlugin` runs
  `(tick_abilities_and_mana, cast_abilities, update_hotbar_ui).chain()`
  `.after(crate::player::attack)`; hotbar UI is built at `Startup`.
- The status strip above the hotbar shows
  `Mana: N/100 | <PARRY READY / PARRYING! / PARRY Ns / DRAWING BOW %>
  | [LMB] Attack [RMB] Parry/Bow`. Ready slots glow with the ability's
  accent color; cooling-down slots show remaining seconds.

## The skill set

Only slots 1–4 are filled today. Slots 5–0 (`Digit5`…`Digit0`) are `None`
— reserved for future abilities; pressing one only shows the
`Ability slot N is empty` notification.

| Slot | Key | Ability (`AbilityId`) | Mana | Cooldown | Effect |
| --- | --- | --- | --- | --- | --- |
| 1 | `1` | Frost Bolt (`FrostBolt`) | 15 | 2.0s | Projectile: speed 460, damage 28, **chill 2.5s** |
| 2 | `2` | Hearth Spark (`HearthSpark`) | 20 | 3.5s | Projectile: speed 420, damage 38, no chill |
| 3 | `3` | Frost Nova (`FrostNova`) | 25 | 6.0s | Instant AoE, radius **125**: damage 20, **chill 2.5s**, **stagger 0.9s** to every `Attackable` in range |
| 4 | `4` | Valkyrie Ward (`ValkyrieWard`) | 30 | 8.0s | Heal Cassian **+25 HP** (caps at 100); shows `Valkyrie Ward restored +25 Health!` |
| 5–0 | `5`–`0` | *(empty)* | — | — | Reserved; no effect |

Accent colors (hotbar glow): Frost Bolt `srgb(0.42, 0.88, 1.0)`,
Hearth Spark `srgb(1.0, 0.62, 0.24)`, Frost Nova `srgb(0.62, 0.94, 1.0)`,
Valkyrie Ward `srgb(0.98, 0.84, 0.36)`.

## Per-skill behavior

### Frost Bolt — `1`

- Fires a `ProjectileKind::FrostBolt` projectile toward the aim via
  `spawn_projectile` (speed 460, damage 28, chill 2.5s,
  color `srgba(0.45, 0.90, 1.0, 1.0)`).
- Projectile lifetime 1.10s (see projectile plumbing below).

### Hearth Spark — `2`

- Fires a `ProjectileKind::HearthSpark` projectile toward the aim via
  `spawn_projectile` (speed 420, damage 38, chill 0.0,
  color `srgba(1.0, 0.62, 0.22, 1.0)`).
- Projectile lifetime 1.05s.

### Frost Nova — `3`

- Instant, not a projectile: spawns a hit effect at Cassian, then applies
  damage 20 + chill 2.5s + stagger 0.9s to **every** `Attackable` entity
  (without `Player`) within radius 125 of Cassian.
- This is the only skill that staggers; staggered wolves take
  `STAGGERED_DAMAGE_MUL` = **1.5×** damage while staggered.

### Valkyrie Ward — `4`

- Heals via `player.health.heal(25.0)` and spawns a gold hit effect.
- `Health::heal` only affects `Health::Finite` (caps at 100), so in
  `--test-level` (infinite health) it is a no-op — mana/cooldown are
  still spent.

## Projectile and damage plumbing (shared)

- `spawn_projectile` spawns a colored rectangle sprite 20px ahead of
  Cassian, rotated to the aim angle. Sizes/lifetimes per kind:
  Frost Bolt `20×9`, 1.10s; Hearth Spark `18×12`, 1.05s (arrows,
  for bows, are `26×5`, 0.95s).
- `update_projectiles` moves projectiles each frame and does a swept
  segment-to-point hit test (`PROJECTILE_HIT_RADIUS` = 32.0) so fast
  spells cannot tunnel past targets on frame spikes. On hit or expiry
  the projectile despawns. Projectile hits apply `chill_secs` but
  **no stagger** (`0.0`).
- `apply_damage_to_target` is shared by projectiles, Frost Nova, and
  melee: training dummies only flash (no HP), wolves (`Enemy`, 50 HP)
  take damage (×1.5 if staggered), get chill/stagger timers, despawn
  at 0 HP and notify `QuestJournal::on_wolf_defeated()`. Chilled wolves
  move at 0.5× speed (`src/world/enemy.rs`).
- Casting parameters that look "free" (e.g. `Option<ResMut<QuestJournal>>`,
  `Option<ResMut<InventoryUiState>>`) are deliberate: they let lightweight
  unit-test Apps run the same systems without those plugins installed.
  Keep them optional.

## How to add or change a skill

1. **Define it** — add an `AbilityId` variant in `src/abilities/mod.rs`
   and fill every match arm: `name()`, `short_name()` (the two-line
   hotbar label), `mana_cost()`, `cooldown_secs()`, `accent_color()`.
   The compiler will reject missing arms.
2. **Slot it** — put `Some(AbilitySlot::ready(NewAbility))` at the
   intended index in `AbilityBar::default()` (slots 5–0 are free), or
   leave it unslotted until it is ready to ship.
3. **Implement the cast** — add a match arm in `cast_abilities`:
   projectiles via `spawn_projectile(...)` (with a `ProjectileKind`),
   area effects by looping `Attackable` targets through
   `apply_damage_to_target(...)` like Frost Nova, self effects directly
   on `player`, plus a hit effect/notification as appropriate.
   Mana/cooldown gating in front of the match already applies to the
   new skill — do not re-implement it.
4. **New projectile kind?** — add the `ProjectileKind` variant in
   `src/player/attack.rs` and its size/lifetime match arms in
   `spawn_projectile`. No other changes needed there.
5. **Sync the docs** — update the table in this file and the
   player-facing hotbar line in `README.md` (Controls) in the same change.
6. **Test it** — extend `digit_keys_cast_spells_enforce_cooldown_and_mana_and_ignore_empty_slots`
   in `src/abilities/mod.rs` (or add a sibling test): mana deducted,
   cooldown blocks an immediate recast without spending mana, the
   effect lands (projectile spawned / wolf HP+status / player healed),
   empty slots and open-inventory casting stay inert, and mana/cooldown
   recover over time. Run `cargo test`.

## Gotchas

- `Digit0` is slot **10**, not slot 1 — key order is `1…9, 0`.
- Keys `1–9` double as inventory quick-equip while the inventory is open;
  casting is blocked in that state on purpose. Do not "fix" the overlap.
- Cooldowns tick even while the inventory/dialog is open
  (`tick_abilities_and_mana` is not gated), only casting is.
- `AbilitySlot::ready` pre-elapses the timer so slotted abilities start
  usable; a freshly reset cooldown is the full `cooldown_secs()`.
- Frost Nova hits training dummies too (flash only, no HP) — consistent
  with melee/projectiles, not a bug.
