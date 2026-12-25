---
name: rust-skills
description: >
  Rust rules for writing, reviewing, and refactoring Rust code. Use when
  editing .rs files or Cargo.toml, fixing borrow-checker, lifetime, or Send
  errors, designing a crate's public API, writing async or unsafe code, or
  tuning performance.
license: MIT
metadata:
  author: leonardomso
  version: "1.7.0"
  sources:
    - Rust API Guidelines
    - Rust Performance Book
    - Rust 2024 Edition Guide
    - The Rustonomicon
    - Microsoft Pragmatic Rust Guidelines (selected; see references/)
    - ripgrep, tokio, serde, polars, axum, cargo codebases
---

# Frozen Lands — Agent Rules & Decision Log

## 1. MANDATORY: Update this file whenever you decide or edit

- Every AI session that makes a decision, edits code/assets/config, changes project direction, or uncovers an important constraint **must record it in the Decision & Change Log below before finishing**.
- Add each new entry **at the top of the log** (newest first). Never delete, rewrite, or reorder older entries; log reversals or corrections as a new dated entry.
- Each entry must state: **date + task**, **decisions made (and why)**, **files changed**, **verification run**, and **follow-ups / caveats**. Skip only purely cosmetic typo fixes.
- Also keep the **Project Snapshot** below current whenever an invariant or convention in it changes (atlas layout, layer order, asset dimensions, file paths, render order, tooling).

## 2. Project Snapshot (keep current)

- **Game / engine**: *Frozen Lands*, cozy Nordic dark-fantasy action RPG in Bevy 0.20 (Rust 2024). Code lives in `src/{main.rs,player,world,inventory,quest,abilities}`.
- **Levels**: painted-scene levels (`assets/levels/*.ron`) with `walkmask`, `world_size`, and ordered `layers: [{ image, sort }]`. `sort` is `Background` (z=0), `Overlay` (z=100), or `GroundLine([(x,y),...])` (occluder sliced into 32 px source-pixel columns; per-column z via `y_sort_z`). Legacy `background` / `foreground` shorthand and legacy tileset levels remain supported. Shared z model: `y_sort_z(foot_y) = clamp(50 - foot_y * 0.01, 25, 75)` for Y-sorted entities/layers/combat FX; `SCENE_TOP_OVERLAY_Z = 110` for reticle/charge bar; player child clothing/hand offsets stay below occluders (max local +0.09 vs min occluder gap ~0.14). Hearthstead Crossing uses tightly traced `hearthstead_crossing_fg_bridge_{far,near}.png` (1152×864 RGBA, pixel copies of bg rail pixels; transparent elsewhere) for both bridge railings.
- **Equipment data**: `assets/items/equipment.items.ron` is the source of truth for items, icons, and clothing `sheet` paths (loaded/validated in `src/inventory/catalog.rs`). `cargo test` asserts sheet/icon/prop dimensions — run it after any asset layout change.
- **Art direction**: Banner Saga × Drova hand-painted matte gouache; desaturated cold Nordic palette; crisp dark charcoal ink outlines (`#14171E`); natural top-left key light; RGBA transparent backgrounds, no text/grid lines/borders. Realistic-leaning adult 1:6.5 proportions, never chibi/flat-vector.
- **Hero atlas** (`assets/player/spritesheet.png`): 4608×2048 RGBA = 18 columns × 8 rows of 256×256 frames.
  - Rows: `Down, DownLeft, Left, UpLeft, Up, UpRight, Right, DownRight`.
  - Columns: `Idle 0–3`, `Walk 4–7`, `Run 8–11`, `Attack 12–14`, `Interact 15–16`, `Hurt 17` (mirrors `src/player/mod.rs`).
  - Feet baseline y ≈ 227, horizontal center x ≈ 128; soft contact shadow lives only in the base sheet.
  - Cassian: unarmed/unarmored base (dark-slate short-sleeve under-tunic + belt, breeches, leather foot wraps), tousled copper-red hair, cobalt woad under his **left** eye (viewer's right when facing Down/3-4 fronts; shown on the cheek in both Left and Right profiles per art spec).
- **Clothing layers** (`assets/player/clothing/`, 15 sheets, 4608×2048 RGBA, same layout/poses as the base):
  - Render order: `Trousers → Shoes → BaseLayer → MidLayer → OuterLayer → Gloves → Helmet`.
  - Layers contain **garment pixels only** (no ground shadow). They must stay transparent wherever lower renders should show: parted coat fronts reveal inner layers, base/mid/outer layers never cover legs or head, trousers/shoes never overwrite upper wear.
  - `head_scarf` and `head_hood` occupy the Helmet slot. `head_helm` keeps the nasal guard on front/side rows and hides it on `Up/UpLeft/UpRight`. `head_hood` hides hair, adds shoulder pelt on back rows, and covers stray base hair with a fur cap.
  - Inventory paper-doll preview uses frame index 0 of each sheet.
- **Props** (`assets/props/`): 512×512 per frame; two-frame sheets are 1024×512 side by side (frame 0 left, frame 1 right). World chests (`weapons_chest` / `clothing_chest` frames) render at 112×112 units (`CHEST_SPRITE_SIZE`, foot offset `CHEST_SPRITE_SIZE * 0.375 = 42`) in both painted levels (`spawn_level_chest`) and test-level chests; chest interaction range stays `CHEST_INTERACT_RANGE = 84`.
- **Character proportions**: player frame renders at 240×240 world units (~189 visible height, `PLAYER_FOOT_OFFSET = PLAYER_SPRITE_SIZE * 4/9 ≈ 106.7`, `PLAYER_ART_SCALE = 3.33` relative to the original 72px frame); NPC frames render at 190×190 (~172 visible height, foot offset `NPC_SPRITE_SIZE * 0.45 ≈ 85.5`, quest marker 57px font at y≈113). Clothing layers share `PLAYER_SPRITE_SIZE`; hand weapons, swing/parry/projectile/hit FX, and bow charge bar scale via `PLAYER_ART_SCALE`; keep Y-sort foot offsets and player-relative effect offsets in sync when resizing. Longhouse NPC anchors: Torvald `(1202.0, 600.0)` on the forge slab edge between the forge mouth and anvil, Maeve `(420.0, 580.0)` beside the potion table's right/front corner; both verified walkable with the 14px footprint (clearance 16 / 33).
- **Art generation pipeline (not committed; lived in `/tmp/opencode/pipeline`)**: generated per-direction loco/action grids with an image model, sliced and normalized with Python/PIL + numpy/scipy, then built clothing layers by editing 6×3 base contact sheets and extracting garment pixels against the base frames with semantic zone masks. `github-copilot/gpt-image-2.5-flare` was primary; after its monthly quota ran out, `openrouter/openai/gpt-image-2.6-flare` was the working fallback (`opencode/*` image models fail with invalid credential; `openrouter/google/gemini-nano-banana-3` works but rejects 2:1 aspect). `art_references/` is git-ignored.

## 3. Decision & Change Log (newest first — add new entries directly below this line)

### 2026-12-25 — Forge/table NPC anchors and larger chests

- **Task**: Torvald still stood below the anvil rather than between the anvil and the forge; Maeve still read a step away from the potion table; all world chests looked tiny next to the scaled characters.
- **Decisions**
  - Moved Torvald `(1240.0, 622.0)` → `(1202.0, 600.0)` (left/front of the anvil on the forge slab edge, between forge mouth and anvil; 9-point footprint clearance 16px) and Maeve `(340.0, 604.0)` → `(420.0, 580.0)` (beside the potion table's right/front corner, overlapping the tabletop edge instead of standing below it; clearance 33px). Both anchors verified with the existing 14px walk footprint and previewed with props/chests composited over the background.
  - Added shared `CHEST_SPRITE_SIZE = 112.0` and derived `CHEST_FOOT_OFFSET = size * 0.375 = 42.0` in `world/mod.rs`; applied to `spawn_level_chest` (all painted-level chests) and the two test-level chest spawns via the shared constant. Chests grow 64→112 world units (1.75× linear, ~99×80 visible pixels) while interaction range stays 84.
  - Left crates/barrels/racks/stands and enemy wolves at their existing 64/68-unit sizes; only chests were requested.
- **Files changed**: `assets/levels/longhouse_interior.ron`; `src/world/mod.rs`; `src/world/test_level.rs`; `AGENTS.md`.
- **Verification**: `cargo fmt`; `cargo test` → 44 passed, 0 failed (includes interior NPC/chest walkability and level transition tests); `cargo clippy --all-targets -- -D warnings` clean; composited previews over `hearthstead_longhouse_bg.png` with chests at 110/112/128 and Torvald/Maeve candidate anchors.
- **Caveats / follow-ups**: Longhouse Armory Chest remains at `(983.0, 702.7)` while Torvald's dialogue mentions it being "just south of my anvil"; adjust wording/anchor later if desired. Larger chests may slightly overlap neighboring props if new chests are placed near them; keep ~56px half-width in mind.

### 2026-12-25 — Longhouse NPC placement and larger character proportions

- **Task**: Blacksmith Torvald stood too far left of the forge/anvil, Healer Maeve stood off to the right of the potion table, and both NPCs still read too small against the painted longhouse; Cassian also needed to remain visibly larger than NPCs.
- **Decisions**
  - Moved Torvald from `(1136.6, 622.1)` to `(1240.0, 622.0)` (in front of the anvil/forge, 9-point walk footprint clearance 21px) and Maeve from `(399.4, 633.6)` to `(340.0, 604.0)` (centered in front of the potion table, clearance 21px).
  - Increased NPC frame size 160→**190** world units (visible body ≈172 units, foot offset `0.45 × size` ≈85.5, quest marker font 48→57px, marker y auto-follows frame half +18). Increased Cassian 216→**240** world units (visible body ≈189 units, `PLAYER_FOOT_OFFSET = size × 4/9` ≈106.7, `PLAYER_ART_SCALE = 3.33`) so the hero stays ~10% taller than NPCs while both groups fit the painted furniture and forge/table scale.
  - Derived NPC foot offset and quest-marker y from `NPC_SPRITE_SIZE` to avoid stale constants on future resizes.
- **Files changed**: `assets/levels/longhouse_interior.ron`; `src/world/mod.rs`; `src/player/mod.rs`; `AGENTS.md`.
- **Verification**: `cargo fmt`; `cargo test` → 44 passed, 0 failed (includes interior NPC footprint walkability and level transition tests); `cargo clippy --all-targets -- -D warnings` clean; Python composites over `hearthstead_longhouse_bg.png` checked for new anchors and 190/200/240 size combinations.
- **Caveats / follow-ups**: Dialogue still says the Hall Armory Chest is "just south of my anvil" although the chest remains at `(983.0, 702.7)`; adjust text or chest anchor if that mismatch becomes noticeable. Wolves/props remain at existing sizes; unrelated working-tree asset edits (`head_hood.png`, bridge foreground PNGs) left untouched.

### 2026-12-25 — Character proportions: painted-scene scale and larger Cassian

- **Task**: Player and NPCs looked tiny against the 1536×1152 / 1920×1440 painted scene backgrounds; after the initial scale-up, Cassian still read smaller than NPCs (especially hooded Scout Freya) in-game, so the hero needed to be larger.
- **Decisions**
  - Replaced the original 72×72 world sprite frames with painted-scene-appropriate sizes: player frame 180→**216** world units (visible body ≈183 units, 3× the original 72px art scale) and NPC frames 72→**160** world units (visible body ≈153 units, matching the 512px portraits' ~95% body fill). Cassian now reads clearly as the larger hero without dwarfing furniture or doorways.
  - Derived dependent visuals from shared constants: clothing layers use `PLAYER_SPRITE_SIZE`; hand offsets, weapon sprite sizes, swing/parry arcs, projectiles, hit sparks, and bow charge bar use `PLAYER_ART_SCALE`; player/NPC `YSorted.foot_offset` updated to 96/72; player-origin combat FX z uses `PLAYER_FOOT_OFFSET`; NPC overhead quest marker moved to y≈98 with 48px font.
  - Left enemy wolves and props at their existing sizes to keep this change scoped to the requested player/NPC proportions.
- **Files changed**: `src/player/mod.rs`; `src/player/attack.rs`; `src/world/mod.rs`; `AGENTS.md`.
- **Verification**: `cargo test` → 44 passed, 0 failed; `cargo clippy --all-targets -- -D warnings` clean; `cargo fmt` applied; Python composites over both painted backgrounds visually checked at 180/200/216/234 player sizes and 216 chosen.
- **Caveats / follow-ups**: Wolves (`68px` frame, foot offset 28) and other combat ranges/interaction radii were not rescaled; revisit if enemies look undersized next to the new character scale. Unrelated working-tree changes (`assets/player/clothing/head_hood.png`, bridge foreground PNGs, external `AGENTS.md` update) were left untouched.

### 2026-12-25 — Layered painted scenes: bridge railing occlusion + Y-sorted combat FX

- **Task**: Player (and wolves) rendered above bridge railings because railings were baked into the z=0 background; the existing `scene.foreground` fixed z=8 overlay was insufficient (would cover characters in front of the rail and all combat FX).
- **Decisions**
  - Added `scene.layers` with `PaintedLayer { image, sort }` and `LayerSort = Background | Overlay | GroundLine(points)` in `world/level.rs`; legacy `background` / `foreground` shorthands still resolve into the same ordered layer list. Validation requires a non-empty walkmask, at least one background layer, non-empty unique valid images, and ≥1 finite in-bounds ground-line point.
  - `GroundLine` occluders render as 32 px source-pixel column slices via `Sprite::rect` with z interpolated from the polyline at each slice center, so entities north of the rail base draw behind it and entities south draw in front.
  - Shared `y_sort_z(foot_y) = clamp(50 - foot_y * 0.01, 25, 75)` used by `YSorted` entities and scene layers. Steep 0.01/px slope guarantees ≥0.14 z separation when standing at the walk footprint boundary against an occluder, exceeding the player's max child layer offset (+0.09). Fixed planes: background 0, overlay 100, top overlay 110.
  - Layer PNGs load via synchronous `SceneLayerLoader` (`SceneLayerAsset`) so dimensions are known before slicing; changed its `RenderAssetUsages` from `MAIN_WORLD` to `default()` because render-world usage is required for GPU upload (MAIN_WORLD-only made the level background invisible). Cloned images are added to `Assets<Image>` and handles retained in `ActiveWorldLevel`.
  - Bridge railings exported as exact pixel copies of background pixels (RGBA, alpha mask only) so compositing over the untouched background is seamless; no inpainting required. Masks were initially too generous around posts/beams and covered surrounding deck/snow/water; retraced tightly around post/rail/baluster silhouettes, preserving the gaps between rails so wolves/players are not painted over by background chunks. Only the near railing occludes the deck; far railing sorts per ground line; east-bank approach stays in front of the near rail.
  - Combat FX (swing arc, parry ward, hit sparks, arrows/spells) now derive z from `y_sort_z` instead of fixed 3.3–5.4 so railing layers can occlude them; cursor reticle and bow charge bar moved to `SCENE_TOP_OVERLAY_Z = 110` as UI-like markers.
- **Files changed**: `src/world/level.rs`; `src/world/mod.rs`; `src/player/attack.rs`; `assets/levels/intro.ron`; added `assets/levels/hearthstead_crossing_fg_bridge_far.png` and `assets/levels/hearthstead_crossing_fg_bridge_near.png`; `README.md`; `AGENTS.md`.
- **Verification**: `cargo test` → 44 passed, 0 failed (includes layered schema validation, ground-line interpolation/sorting, intro level deck-vs-bank layer ordering and layer cleanup on transition); `cargo clippy --all-targets` clean; visually checked in-game screenshot plus Python composites of cutouts over green/simulated characters.
- **Caveats / follow-ups**: Foreground masks are hand-traced from the 1152×864 background; generator script lives only at `/tmp/opencode/make_fg2.py` (not committed). Future occluders with branching silhouettes need either separate `GroundLine` layers or a more automated matte/depth-map pipeline. Ground-line baselines approximate the post bases (near: (1040,1150)→(1498.3,915); far: (850,1041.7)→(1308.3,811.7) in world_size coords). The concurrent rustfmt/clippy config + unexpected lint fixes in other files were not part of this task.

### 2026-12-25 — Realistic art pass: 8-direction hero, 15 clothing layers, 4 painted props

- **Decisions**
  - Replaced the flat/cartoon placeholder hero with a hand-painted 18×8 unarmed base atlas; built each row from a 4×3 loco grid (idle/walk/run) and a 3×2 action grid (attack/interact/hurt) generated in the target style.
  - Normalized frames per row: loco scale from idle median height → 204 px; action scale from interact median height → 198 px (256 px cell); baseline snapped to y ≈ 227, bbox center x ≈ 128; added a soft elliptical contact shadow in the base sheet only.
  - Woad tattoo placed on the viewer's right side of the face for Down/DownLeft/DownRight and shown on the cheek in both Left and Right profiles, following the explicit art spec (Right profile technically shows his right side, but the spec requires the woad visible there).
  - Generated base anim grids plus 4 complete outfits (`head_helm`, `head_hood`, `outer_frostfur`, `outer_crimson`) with `github-copilot/gpt-image-2.5-flare` at 4K; when that provider hit its monthly quota, completed the remaining item×direction edits with `openrouter/openai/gpt-image-2.6-flare` (1536×768 output = 256 px per cell, still pixel-locked after per-cell alignment).
  - Clothing layers were extracted from edited 18-frame contact sheets via diff + palette-cue + semantic zone masks (`base`, `mid`, `outer`, `trousers`, `shoes`, `gloves`, `head/hood/scarf` modes) so upper layers leave openings transparent, don't claim lower-layer regions, and stay aligned to the base atlas pixel-for-pixel.
  - Back-view outer coats force full torso coverage (no "opening" on back rows); `head_helm` back rows have no nasal guard; `head_hood` back rows use a shoulder pelt zone, and a post-extraction fur-cap patch covers base hair tufts above the pelt on `Up/UpLeft/UpRight`.
  - Regenerated all four prop assets in the realistic painted style: `outfit_stand` (512×512), `snow_crates_barrels`, `weapons_chest`, `clothing_chest` (1024×512, two frames). Frame pairs share a baseline; chest pairs share one scale factor so open/closed bodies match; crate and barrel are scaled independently to fit.
  - Added the mandatory "update AGENTS.md on every decision/edit" rule, the Project Snapshot, and this Decision & Change Log at the top of `AGENTS.md` (on user request), keeping the existing Rust-skills index below untouched.
- **Files changed**: `AGENTS.md`; `assets/player/spritesheet.png`; all 15 files in `assets/player/clothing/`; `assets/props/{outfit_stand,snow_crates_barrels,weapons_chest,clothing_chest}.png`.
- **Verification**: all 19 PNGs checked for exact dimensions and RGBA mode; base frames measured (feet bottom y=227, center x=127–128, max width ≤ 238 px); reviewed every clothing item across all 8 directions plus 4 full 7-layer outfits across all frames; `cargo test` → 44 passed, 0 failed.
- **Caveats / follow-ups**: `assets/player/clothing/head_hood.png` final fur-cap patch was left uncommitted at handoff (earlier passes were committed externally in `9d69c5f` / `0be4d57`). `README.md` still describes the art suite as "18×4 layered hero" / cel-shaded storybook — stale, update when next touching docs. The Python extraction/generation pipeline was kept in `/tmp/opencode/pipeline` and is not versioned; recreate or move it into the repo if asset iteration resumes.

---

# Rust Skills

268 rules across 26 categories for idiomatic, safe, and fast Rust. Current for Rust 1.100 (2024 edition). This file is the index; each rule lives in `rules/<id>.md` next to it.

## How to use

1. Find the task in the table below. It names the categories to scan. A task that spans several rows uses all of them.
2. In the index, read the summaries in those categories. Open the rule file for every rule that bears on the code in front of you.
3. Apply the rules. When two rules pull in different directions, the higher-impact category wins: CRITICAL > HIGH > MEDIUM > LOW.
4. When reviewing, report each finding with its rule id (for example `own-slice-over-vec`) and the fix.

Done when every rule you opened is either applied or skipped for a stated reason.

If `rules/` is not next to this file (a single-file install), fetch a rule from `https://raw.githubusercontent.com/leonardomso/rust-skills/master/rules/<id>.md`.

## Task → categories

| Task | Categories |
|------|-----------|
| New function | `own-`, `err-`, `name-`, `pat-` |
| New struct or public API | `api-`, `type-`, `trait-`, `conv-`, `doc-` |
| Error handling | `err-`, `api-`, `pat-` |
| Borrow-checker or lifetime errors | `own-`, `closure-` |
| Async code | `async-`, `own-` |
| Threads, locks, atomics | `conc-`, `own-`, `async-` |
| Unsafe code or FFI | `unsafe-`, `type-`, `test-` |
| Conversions and parsing | `conv-`, `api-` |
| Serialization (serde) | `serde-`, `type-`, `api-` |
| Numeric / arithmetic | `num-`, `type-` |
| Macros / code generation | `macro-` |
| Closures / callbacks | `closure-`, `type-` |
| Collections | `coll-`, `mem-`, `perf-` |
| Logging / observability | `obs-`, `err-` |
| Tests and benchmarks | `test-`, `perf-` |
| Memory use | `mem-`, `own-`, `perf-` |
| Performance tuning | `perf-`, `opt-`, `mem-` |
| Cargo.toml, workspace, CI setup | `proj-`, `lint-`, `opt-`, `perf-release-profile` |
| Code review | every category the code touches, then `anti-` |

## Index

### 1. Ownership & Borrowing (CRITICAL)

- [`own-borrow-over-clone`](rules/own-borrow-over-clone.md) - Borrow with `&T` and clone only to store, send across threads, or share via `Arc`
- [`own-slice-over-vec`](rules/own-slice-over-vec.md) - Take `&[T]`, `&str`, and `&Path` in parameters, not `&Vec<T>`, `&String`, or `&PathBuf`
- [`own-cow-conditional`](rules/own-cow-conditional.md) - Use `Cow<'a, T>` for conditional ownership
- [`own-arc-shared`](rules/own-arc-shared.md) - Use `Arc<T>` for thread-safe shared ownership
- [`own-rc-single-thread`](rules/own-rc-single-thread.md) - Use `Rc<T>` for shared ownership in single-threaded contexts
- [`own-refcell-interior`](rules/own-refcell-interior.md) - Use `RefCell<T>` for interior mutability in single-threaded code
- [`own-mutex-interior`](rules/own-mutex-interior.md) - Use `Mutex<T>` for interior mutability across threads
- [`own-rwlock-readers`](rules/own-rwlock-readers.md) - Use `RwLock<T>` when reads significantly outnumber writes
- [`own-copy-small`](rules/own-copy-small.md) - Implement `Copy` for small, simple types
- [`own-clone-explicit`](rules/own-clone-explicit.md) - Use explicit `Clone` for types where copying has meaningful cost
- [`own-move-large`](rules/own-move-large.md) - Move large types instead of copying; use `Box` if moves are expensive
- [`own-lifetime-elision`](rules/own-lifetime-elision.md) - Rely on lifetime elision rules; add explicit lifetimes only when required

### 2. Error Handling (CRITICAL)

- [`err-thiserror-lib`](rules/err-thiserror-lib.md) - Use `thiserror` for library error types
- [`err-anyhow-app`](rules/err-anyhow-app.md) - Use `anyhow` for application error handling
- [`err-result-over-panic`](rules/err-result-over-panic.md) - Return `Result<T, E>` for recoverable errors; panic only for bugs and unrecoverable state
- [`err-context-chain`](rules/err-context-chain.md) - Add context with `.context()` or `.with_context()`
- [`err-no-unwrap-prod`](rules/err-no-unwrap-prod.md) - Propagate errors with `?` or `expect` a documented invariant; keep `unwrap()` out of production paths
- [`err-expect-bugs-only`](rules/err-expect-bugs-only.md) - Reserve `expect()` for violated invariants that indicate bugs; return `Result` for user input, I/O, network, and database failures
- [`err-question-mark`](rules/err-question-mark.md) - Use `?` operator for clean propagation
- [`err-from-impl`](rules/err-from-impl.md) - Implement `From<E>` for error conversions to enable `?` operator
- [`err-source-chain`](rules/err-source-chain.md) - Preserve error chains with `#[source]` or `source()` method
- [`err-lowercase-msg`](rules/err-lowercase-msg.md) - Start error messages lowercase, no trailing punctuation
- [`err-custom-type`](rules/err-custom-type.md) - Define custom error types for domain-specific failures

### 3. Memory Optimization (CRITICAL)

- [`mem-with-capacity`](rules/mem-with-capacity.md) - Use `with_capacity()` when size is known
- [`mem-smallvec`](rules/mem-smallvec.md) - Use `SmallVec` for usually-small collections
- [`mem-arrayvec`](rules/mem-arrayvec.md) - Use `ArrayVec<T, N>` for fixed-capacity collections that never heap-allocate
- [`mem-box-large-variant`](rules/mem-box-large-variant.md) - Box large enum variants to reduce overall enum size
- [`mem-boxed-slice`](rules/mem-boxed-slice.md) - Use `Box<[T]>` instead of `Vec<T>` for fixed-size heap data
- [`mem-thinvec`](rules/mem-thinvec.md) - Use `ThinVec<T>` for nullable collections with minimal overhead
- [`mem-clone-from`](rules/mem-clone-from.md) - Use `clone_from()` to reuse allocations when repeatedly cloning
- [`mem-reuse-collections`](rules/mem-reuse-collections.md) - Clear and reuse collections instead of creating new ones in loops
- [`mem-avoid-format`](rules/mem-avoid-format.md) - Use string literals or `&'static str` where the text is fixed; reserve `format!()` for text that varies
- [`mem-write-over-format`](rules/mem-write-over-format.md) - Write into a reused buffer with `write!()` instead of calling `format!()` in loops and hot paths
- [`mem-arena-allocator`](rules/mem-arena-allocator.md) - Use arena allocators for batch allocations
- [`mem-zero-copy`](rules/mem-zero-copy.md) - Use zero-copy patterns with slices and `Bytes`
- [`mem-compact-string`](rules/mem-compact-string.md) - Use compact string types for memory-constrained string storage
- [`mem-smaller-integers`](rules/mem-smaller-integers.md) - Use appropriately-sized integers to reduce memory footprint
- [`mem-assert-type-size`](rules/mem-assert-type-size.md) - Use static assertions to guard against accidental type size growth
- [`mem-take-replace`](rules/mem-take-replace.md) - Use `mem::take` / `mem::replace` to move a value out of a `&mut` without cloning
- [`mem-drop-order`](rules/mem-drop-order.md) - Know and control drop order: struct fields drop top-to-bottom, locals in reverse
- [`mem-allocator-api`](rules/mem-allocator-api.md) - Use the stable `Allocator` trait with `Vec::new_in` and `Box::new_in` to control where a collection allocates
- [`mem-global-allocator`](rules/mem-global-allocator.md) - For allocation-heavy applications, try a different global allocator and keep it only if benchmarks improve
- [`mem-shrink-to-fit`](rules/mem-shrink-to-fit.md) - Call `shrink_to_fit()` on large, long-lived collections that were built by pushing

### 4. Unsafe Code (CRITICAL)

- [`unsafe-safety-comment`](rules/unsafe-safety-comment.md) - Write a `// SAFETY:` comment above every `unsafe` block and a `# Safety` section in every `unsafe fn`.
- [`unsafe-minimize-scope`](rules/unsafe-minimize-scope.md) - Keep `unsafe` blocks as small as possible — mark only the operation that requires unsafety, not the surrounding safe code.
- [`unsafe-miri-ci`](rules/unsafe-miri-ci.md) - Run `cargo miri test` in CI for every crate that contains `unsafe` code.
- [`unsafe-maybeuninit`](rules/unsafe-maybeuninit.md) - Use `MaybeUninit<T>` for uninitialized memory; never use `mem::uninitialized()` or `mem::zeroed()` for types with validity invariants.
- [`unsafe-extern-block`](rules/unsafe-extern-block.md) - In Rust 2024, wrap `extern` blocks in `unsafe extern { }` and annotate each item as `safe` or `unsafe`.
- [`unsafe-send-sync-manual`](rules/unsafe-send-sync-manual.md) - Document the invariants when manually implementing `Send` or `Sync`; prefer letting the compiler derive them automatically.
- [`unsafe-no-mangle-unsafe`](rules/unsafe-no-mangle-unsafe.md) - In Rust 2024, write `#[unsafe(no_mangle)]`, `#[unsafe(export_name = "...")]`, and `#[unsafe(link_section = "...")]` — not the bare attribute forms.
- [`unsafe-sound-abstractions`](rules/unsafe-sound-abstractions.md) - Keep every safe function sound: no input to it may cause undefined behavior. Mark functions `unsafe` only when the caller must uphold a UB-relevant invariant

### 5. API Design (HIGH)

- [`api-builder-pattern`](rules/api-builder-pattern.md) - Use Builder pattern for complex construction
- [`api-builder-must-use`](rules/api-builder-must-use.md) - Mark builder methods with `#[must_use]` to prevent silent drops
- [`api-newtype-safety`](rules/api-newtype-safety.md) - Use newtypes to prevent mixing semantically different values
- [`api-typestate`](rules/api-typestate.md) - Use typestate pattern to encode state machine invariants in the type system
- [`api-sealed-trait`](rules/api-sealed-trait.md) - Use sealed traits to prevent external implementations while allowing use
- [`api-extension-trait`](rules/api-extension-trait.md) - Use extension traits to add methods to external types
- [`api-parse-dont-validate`](rules/api-parse-dont-validate.md) - Parse into validated types at boundaries
- [`api-impl-into`](rules/api-impl-into.md) - Accept `impl Into<T>` for flexible APIs, implement `From<T>` for conversions
- [`api-impl-asref`](rules/api-impl-asref.md) - Use `AsRef<T>` when you only need to borrow the inner data
- [`api-must-use`](rules/api-must-use.md) - Mark types and functions with `#[must_use]` when ignoring results is likely a bug
- [`api-non-exhaustive`](rules/api-non-exhaustive.md) - Use `#[non_exhaustive]` on public enums and structs for forward compatibility
- [`api-from-not-into`](rules/api-from-not-into.md) - Implement `From<T>`, not `Into<U>` - From gives you Into for free
- [`api-default-impl`](rules/api-default-impl.md) - Implement `Default` for types with sensible default values
- [`api-common-traits`](rules/api-common-traits.md) - Implement standard traits (Debug, Clone, PartialEq, etc.) for public types
- [`api-serde-optional`](rules/api-serde-optional.md) - Make serde a feature flag, not a hard dependency for library crates
- [`api-impl-fromiterator`](rules/api-impl-fromiterator.md) - Implement `FromIterator` and `Extend` for collection types, and `IntoIterator` for all three reference forms
- [`api-operator-overload`](rules/api-operator-overload.md) - Overload operators only when the semantics are natural and unsurprising
- [`api-avoid-statics`](rules/api-avoid-statics.md) - Pass correctness-relevant state explicitly instead of keeping it in a library's `static` items
- [`api-dont-leak-types`](rules/api-dont-leak-types.md) - Prefer `std` types in public APIs; expose third-party types only when they give a clear benefit
- [`api-impl-rangebounds`](rules/api-impl-rangebounds.md) - Accept `impl RangeBounds<T>` for range parameters instead of separate bounds or a concrete `Range`
- [`api-no-glob-reexports`](rules/api-no-glob-reexports.md) - Re-export items one by one, not with `pub use module::*`
- [`api-sans-io`](rules/api-sans-io.md) - Take `impl Read`/`impl Write` (or their async counterparts) instead of files or paths for one-shot I/O
- [`api-types-send`](rules/api-types-send.md) - Make public types and the futures they produce `Send`, and assert it so it stays that way

### 6. Async/Await (HIGH)

- [`async-tokio-runtime`](rules/async-tokio-runtime.md) - Configure Tokio runtime appropriately for your workload
- [`async-no-lock-await`](rules/async-no-lock-await.md) - Release `Mutex`/`RwLock` guards before `.await`: take what you need, drop the lock, do the async work, then lock briefly to write back
- [`async-spawn-blocking`](rules/async-spawn-blocking.md) - Use `spawn_blocking` for CPU-intensive work
- [`async-tokio-fs`](rules/async-tokio-fs.md) - Use `tokio::fs` instead of `std::fs` in async code
- [`async-cancellation-token`](rules/async-cancellation-token.md) - Use `CancellationToken` for graceful shutdown and task cancellation
- [`async-join-parallel`](rules/async-join-parallel.md) - Use `join!` or `try_join!` for concurrent independent futures
- [`async-try-join`](rules/async-try-join.md) - Use `try_join!` for concurrent fallible operations with early return on error
- [`async-select-racing`](rules/async-select-racing.md) - Use `select!` to race futures and handle the first to complete
- [`async-bounded-channel`](rules/async-bounded-channel.md) - Use bounded channels to apply backpressure and prevent unbounded memory growth
- [`async-mpsc-queue`](rules/async-mpsc-queue.md) - Use `mpsc` channels for async message queues between tasks
- [`async-broadcast-pubsub`](rules/async-broadcast-pubsub.md) - Use `broadcast` channel for pub/sub where all subscribers receive all messages
- [`async-watch-latest`](rules/async-watch-latest.md) - Use `watch` channel for sharing the latest value with multiple observers
- [`async-oneshot-response`](rules/async-oneshot-response.md) - Use `oneshot` channel for request-response patterns
- [`async-joinset-structured`](rules/async-joinset-structured.md) - Use `JoinSet` for managing dynamic collections of spawned tasks
- [`async-clone-before-await`](rules/async-clone-before-await.md) - Clone the `Arc` handle, not its contents, before moving it into a spawned task; keep owned handles across `.await` and borrow after it
- [`async-fn-in-trait`](rules/async-fn-in-trait.md) - Use native `async fn` in traits (stable 1.75) instead of the `async_trait` macro
- [`async-async-fn-bounds`](rules/async-async-fn-bounds.md) - Use `AsyncFn`/`AsyncFnMut`/`AsyncFnOnce` bounds instead of `F: Fn() -> Fut, Fut: Future`
- [`async-cancel-safety`](rules/async-cancel-safety.md) - Ensure futures used in `tokio::select!` branches are cancellation-safe
- [`async-future-size`](rules/async-future-size.md) - Track the size of futures on hot paths and keep large values out of their state machines
- [`async-yield-points`](rules/async-yield-points.md) - Add `yield_now().await` points to long CPU-bound loops in async code so they do not starve other tasks

### 7. Concurrency (HIGH)

- [`conc-rayon-par-iter`](rules/conc-rayon-par-iter.md) - Use rayon's `par_iter()` for CPU-bound data parallelism
- [`conc-scoped-threads`](rules/conc-scoped-threads.md) - Use `std::thread::scope` to borrow stack data across threads
- [`conc-atomic-ordering`](rules/conc-atomic-ordering.md) - Use the weakest correct memory `Ordering` for every atomic operation
- [`conc-thread-local`](rules/conc-thread-local.md) - Prefer `thread_local!` with `Cell`/`RefCell` over `static mut`

### 8. Compiler Optimization (HIGH)

- [`opt-inline-small`](rules/opt-inline-small.md) - Use `#[inline]` for small hot functions
- [`opt-inline-always-rare`](rules/opt-inline-always-rare.md) - Use `#[inline(always)]` sparingly—only for critical hot paths proven by profiling
- [`opt-inline-never-cold`](rules/opt-inline-never-cold.md) - Move error, panic, and fallback paths into `#[cold]` `#[inline(never)]` functions so hot code stays small
- [`opt-likely-hint`](rules/opt-likely-hint.md) - Use code structure to hint at likely branches; use intrinsics on nightly
- [`opt-lto-release`](rules/opt-lto-release.md) - Enable LTO in release builds
- [`opt-codegen-units`](rules/opt-codegen-units.md) - Set `codegen-units = 1` for maximum optimization in release builds
- [`opt-pgo-profile`](rules/opt-pgo-profile.md) - Use Profile-Guided Optimization (PGO) for maximum performance
- [`opt-target-cpu`](rules/opt-target-cpu.md) - Use `target-cpu=native` for maximum performance on known deployment targets
- [`opt-bounds-check`](rules/opt-bounds-check.md) - Use iterators and patterns that eliminate bounds checks in hot paths
- [`opt-simd-portable`](rules/opt-simd-portable.md) - Use portable SIMD for vectorized operations across architectures
- [`opt-cache-friendly`](rules/opt-cache-friendly.md) - Organize data for cache-efficient access patterns

### 9. Numeric & Arithmetic Safety (HIGH)

- [`num-overflow-explicit`](rules/num-overflow-explicit.md) - Handle integer overflow explicitly: `checked_`/`saturating_`/`wrapping_`/`overflowing_`
- [`num-cast-try-from`](rules/num-cast-try-from.md) - Convert numbers with `From` for widening and `TryFrom` for narrowing; keep `as` for casts you know are lossless or intentionally truncating
- [`num-float-compare`](rules/num-float-compare.md) - Compare floats with a tolerance and order them with `total_cmp`; `==` on computed floats is almost always wrong
- [`num-saturating-clamp`](rules/num-saturating-clamp.md) - Bound values with `clamp` and saturating arithmetic
- [`num-nonzero`](rules/num-nonzero.md) - Use `NonZero*` types to forbid zero and unlock the niche optimization

### 10. Type Safety (MEDIUM)

- [`type-newtype-ids`](rules/type-newtype-ids.md) - Wrap IDs in newtypes: `UserId(u64)`
- [`type-newtype-validated`](rules/type-newtype-validated.md) - Use newtypes to enforce validation at construction time
- [`type-enum-states`](rules/type-enum-states.md) - Use enums for mutually exclusive states
- [`type-option-nullable`](rules/type-option-nullable.md) - Use `Option<T>` for values that might not exist
- [`type-result-fallible`](rules/type-result-fallible.md) - Use `Result<T, E>` for operations that can fail
- [`type-phantom-marker`](rules/type-phantom-marker.md) - Use `PhantomData` to express type relationships without runtime cost
- [`type-never-diverge`](rules/type-never-diverge.md) - Use `!` (never type) for functions that never return
- [`type-generic-bounds`](rules/type-generic-bounds.md) - Add trait bounds only where needed, prefer where clauses for readability
- [`type-no-stringly`](rules/type-no-stringly.md) - Model fixed value sets as enums and semantic values as validated newtypes, and parse strings once at the boundary
- [`type-repr-transparent`](rules/type-repr-transparent.md) - Use `#[repr(transparent)]` for newtypes in FFI contexts
- [`type-deref-coercion`](rules/type-deref-coercion.md) - Implement `Deref`/`DerefMut` only for smart-pointer and transparent wrapper types
- [`type-display-vs-debug`](rules/type-display-vs-debug.md) - Use `Display` for user-facing output and `Debug` for diagnostics; never swap them
- [`type-numeric-fmt`](rules/type-numeric-fmt.md) - Implement `LowerHex`, `UpperHex`, `Octal`, and `Binary` for numeric newtypes

### 11. Trait & Generics Design (MEDIUM)

- [`trait-associated-type-vs-generic`](rules/trait-associated-type-vs-generic.md) - Use an associated type when each impl has exactly one output type; use a generic parameter when a type can implement the trait for many input types
- [`trait-blanket-impl`](rules/trait-blanket-impl.md) - Use a blanket impl `impl<T: Bound> Trait for T` to give behaviour to every type that satisfies a bound
- [`trait-coherence-newtype`](rules/trait-coherence-newtype.md) - Respect the orphan rule; wrap a foreign type in a newtype to implement a foreign trait on it
- [`trait-default-methods`](rules/trait-default-methods.md) - Define a trait in terms of a few required methods plus defaulted ones built on top of them
- [`trait-dyn-vs-generic`](rules/trait-dyn-vs-generic.md) - Default to generics and `impl Trait`; use `dyn Trait` only for mixed types, runtime choice, or plug-ins
- [`trait-object-safety`](rules/trait-object-safety.md) - Keep a trait dyn-compatible (object-safe) when you need `dyn Trait`

### 12. Conversions (MEDIUM)

- [`conv-tryfrom-fallible`](rules/conv-tryfrom-fallible.md) - Implement `TryFrom` for fallible conversions instead of ad-hoc conversion functions
- [`conv-fromstr-parsing`](rules/conv-fromstr-parsing.md) - Implement `FromStr` to enable `str::parse` for string-to-type conversions
- [`conv-asmut-mutable`](rules/conv-asmut-mutable.md) - Accept `impl AsMut<T>` for flexible mutable borrowed inputs instead of concrete mutable references

### 13. Const & Compile-Time (MEDIUM)

- [`const-block`](rules/const-block.md) - Use inline `const { }` blocks for compile-time evaluation and assertions
- [`const-fn`](rules/const-fn.md) - Make functions `const fn` when they can run at compile time
- [`const-generics`](rules/const-generics.md) - Parameterize over values with const generics `<const N: usize>`
- [`const-vs-static`](rules/const-vs-static.md) - Use `const` for an inlined value and `static` for a single addressed instance

### 14. Serde (MEDIUM)

- [`serde-rename-all`](rules/serde-rename-all.md) - Match the external naming convention with `#[serde(rename_all = ...)]`
- [`serde-default-compat`](rules/serde-default-compat.md) - Use `#[serde(default)]` for optional and backward-compatible fields
- [`serde-skip-empty`](rules/serde-skip-empty.md) - Omit empty fields with `skip_serializing_if`
- [`serde-flatten`](rules/serde-flatten.md) - Inline nested structs or capture extra keys with `#[serde(flatten)]`
- [`serde-enum-representation`](rules/serde-enum-representation.md) - Choose enum tagging deliberately: externally, internally, adjacently tagged, or untagged
- [`serde-deny-unknown-fields`](rules/serde-deny-unknown-fields.md) - Reject unexpected keys with `#[serde(deny_unknown_fields)]`
- [`serde-custom-with`](rules/serde-custom-with.md) - Customize a field's (de)serialization with `with` / `serialize_with` / `deserialize_with`
- [`serde-try-from-validate`](rules/serde-try-from-validate.md) - Validate while deserializing with `#[serde(try_from = "Raw")]`

### 15. Pattern Matching (MEDIUM)

- [`pat-let-else`](rules/pat-let-else.md) - Use `let ... else` for early-return pattern extraction
- [`pat-matches-macro`](rules/pat-matches-macro.md) - Use `matches!()` for boolean pattern tests
- [`pat-if-let-chains`](rules/pat-if-let-chains.md) - Use `if let` chains to combine pattern bindings and conditions
- [`pat-exhaustive-enum`](rules/pat-exhaustive-enum.md) - Match owned enums exhaustively; avoid catch-all `_` that hides new variants
- [`pat-at-bindings`](rules/pat-at-bindings.md) - Use `@` bindings to capture a value while matching it against a pattern

### 16. Macros (MEDIUM)

- [`macro-prefer-functions`](rules/macro-prefer-functions.md) - Reach for a macro only when a function or generic cannot express it
- [`macro-rules-hygiene`](rules/macro-rules-hygiene.md) - Rely on `macro_rules!` hygiene and use `$crate` for paths to your crate's items
- [`macro-fragment-specifiers`](rules/macro-fragment-specifiers.md) - Capture with precise fragment specifiers, not raw `:tt`, where you can
- [`macro-export-crate-path`](rules/macro-export-crate-path.md) - Export declarative macros with `#[macro_export]` and a clean import path
- [`macro-private-helpers`](rules/macro-private-helpers.md) - Hide macro-generated helper items behind a `#[doc(hidden)] pub mod __private`
- [`macro-proc-two-crate`](rules/macro-proc-two-crate.md) - Put procedural macros in a dedicated `proc-macro = true` crate and re-export from the facade
- [`macro-proc-syn-quote`](rules/macro-proc-syn-quote.md) - Build procedural macros with `syn`, `quote`, and `proc-macro2`
- [`macro-proc-error-spans`](rules/macro-proc-error-spans.md) - Report proc-macro errors as spanned compile errors, never by panicking
- [`macro-cfg-select`](rules/macro-cfg-select.md) - Use `cfg_select!` (stable since Rust 1.95) to pick one compile-time branch instead of stacked `#[cfg]` or the `cfg-if` crate
- [`macro-pin-impl-crate`](rules/macro-pin-impl-crate.md) - Pin a companion proc-macro crate to your crate's exact version with `=x.y.z`

### 17. Closures (MEDIUM)

- [`closure-fn-trait-bounds`](rules/closure-fn-trait-bounds.md) - Require the least restrictive `Fn` trait a callback needs (`FnOnce` ⊇ `FnMut` ⊇ `Fn`)
- [`closure-impl-fn-return`](rules/closure-impl-fn-return.md) - Return closures as `impl Fn`/`FnMut`/`FnOnce`, not `Box<dyn Fn>`
- [`closure-move-capture`](rules/closure-move-capture.md) - Use `move` for closures that outlive the current scope; clone before `move` to keep the original
- [`closure-static-vs-dyn`](rules/closure-static-vs-dyn.md) - Accept `impl Fn` (generic) for hot callbacks; use `&dyn Fn`/`Box<dyn Fn>` to cut code size or to store them
- [`closure-disjoint-capture`](rules/closure-disjoint-capture.md) - Capture only what you use; lean on edition-2021 disjoint closure captures

### 18. Collections (MEDIUM)

- [`coll-binaryheap`](rules/coll-binaryheap.md) - Use `BinaryHeap` for a priority queue or repeated max-extraction
- [`coll-map-choice`](rules/coll-map-choice.md) - Pick the map by access pattern: `HashMap` (fast, unordered), `BTreeMap` (sorted / range queries), `IndexMap` (insertion order)
- [`coll-seq-choice`](rules/coll-seq-choice.md) - Default to `Vec`; use `VecDeque` for queue/deque behaviour; avoid `LinkedList`
- [`coll-set-membership`](rules/coll-set-membership.md) - Use `HashSet`/`BTreeSet` for membership tests and dedup, not linear `Vec::contains`

### 19. Naming Conventions (MEDIUM)

- [`name-types-camel`](rules/name-types-camel.md) - Use `UpperCamelCase` for types, traits, and enum names
- [`name-variants-camel`](rules/name-variants-camel.md) - Use `UpperCamelCase` for enum variants
- [`name-funcs-snake`](rules/name-funcs-snake.md) - Use `snake_case` for functions, methods, variables, and modules
- [`name-consts-screaming`](rules/name-consts-screaming.md) - Use `SCREAMING_SNAKE_CASE` for constants and statics
- [`name-lifetime-short`](rules/name-lifetime-short.md) - Use short, conventional lifetime names: `'a`, `'b`, `'de`, `'src`
- [`name-type-param-single`](rules/name-type-param-single.md) - Use single uppercase letters for type parameters: `T`, `E`, `K`, `V`
- [`name-as-free`](rules/name-as-free.md) - Use the `as_` prefix for free, borrowed-to-borrowed conversions
- [`name-to-expensive`](rules/name-to-expensive.md) - Use `to_` prefix for expensive conversions that allocate or compute
- [`name-into-ownership`](rules/name-into-ownership.md) - Use `into_` prefix for ownership-consuming conversions
- [`name-no-get-prefix`](rules/name-no-get-prefix.md) - Omit get_ prefix for simple getters
- [`name-is-has-bool`](rules/name-is-has-bool.md) - Use `is_`, `has_`, `can_`, `should_` prefixes for boolean-returning methods
- [`name-iter-method`](rules/name-iter-method.md) - Name iterator methods `iter()`, `iter_mut()`, and `into_iter()`, and implement `IntoIterator` for owned, `&`, and `&mut`
- [`name-iter-type-match`](rules/name-iter-type-match.md) - Name iterator types after their source method
- [`name-acronym-word`](rules/name-acronym-word.md) - Treat acronyms as words in identifiers: `HttpServer`, not `HTTPServer`
- [`name-crate-no-rs`](rules/name-crate-no-rs.md) - Name crates for what they do, without a `-rs` or `-rust` suffix
- [`name-weasel-words`](rules/name-weasel-words.md) - Name types for what they do; replace `Service`, `Manager`, `Factory`, and similar empty words with a specific noun

### 20. Testing (MEDIUM)

- [`test-cfg-test-module`](rules/test-cfg-test-module.md) - Put unit tests in `#[cfg(test)] mod tests { }` within each module
- [`test-use-super`](rules/test-use-super.md) - Use `use super::*;` in test modules to access parent module items
- [`test-integration-dir`](rules/test-integration-dir.md) - Put integration tests in the `tests/` directory
- [`test-descriptive-names`](rules/test-descriptive-names.md) - Use descriptive test names that explain what is being tested
- [`test-arrange-act-assert`](rules/test-arrange-act-assert.md) - Structure tests with clear Arrange, Act, Assert sections
- [`test-proptest-properties`](rules/test-proptest-properties.md) - Use proptest for property-based testing
- [`test-mockall-mocking`](rules/test-mockall-mocking.md) - Use mockall for trait mocking
- [`test-mock-traits`](rules/test-mock-traits.md) - Use traits for dependencies to enable mocking in tests
- [`test-fixture-raii`](rules/test-fixture-raii.md) - Use RAII pattern (Drop trait) for automatic test cleanup
- [`test-tokio-async`](rules/test-tokio-async.md) - Use `#[tokio::test]` for async tests
- [`test-should-panic`](rules/test-should-panic.md) - Use `#[should_panic]` to test that code panics as expected
- [`test-criterion-bench`](rules/test-criterion-bench.md) - Use `criterion` for benchmarking
- [`test-doctest-examples`](rules/test-doctest-examples.md) - Keep documentation examples as executable doctests
- [`test-loom-concurrency`](rules/test-loom-concurrency.md) - Use `loom` to exhaustively test lock-free and concurrent code
- [`test-snapshot-testing`](rules/test-snapshot-testing.md) - Use snapshot testing (insta) for complex or serialized output
- [`test-no-tautological`](rules/test-no-tautological.md) - Test properties and independently known values, not a restatement of the code under test
- [`test-utils-feature-gated`](rules/test-utils-feature-gated.md) - Put mocks, fake data, and safety-check overrides behind a `test-util` feature

### 21. Documentation (MEDIUM)

- [`doc-all-public`](rules/doc-all-public.md) - Document all public items with `///` doc comments
- [`doc-module-inner`](rules/doc-module-inner.md) - Use `//!` for module-level documentation
- [`doc-examples-section`](rules/doc-examples-section.md) - Include `# Examples` with runnable code
- [`doc-errors-section`](rules/doc-errors-section.md) - Give every fallible public function an `# Errors` section that lists each failure condition and links the error variants
- [`doc-panics-section`](rules/doc-panics-section.md) - Include `# Panics` section for functions that can panic
- [`doc-safety-section`](rules/doc-safety-section.md) - Include `# Safety` section for unsafe functions
- [`doc-question-mark`](rules/doc-question-mark.md) - Use `?` in examples, not `.unwrap()`
- [`doc-hidden-setup`](rules/doc-hidden-setup.md) - Use `# ` prefix to hide example setup code
- [`doc-intra-links`](rules/doc-intra-links.md) - Link types, methods, and modules in doc comments with intra-doc links such as [`Type`] and [`Self::method`]
- [`doc-cargo-metadata`](rules/doc-cargo-metadata.md) - Fill `Cargo.toml` metadata for published crates
- [`doc-crate-readme`](rules/doc-crate-readme.md) - Unify the README and crate root docs with `#![doc = include_str!("../README.md")]`
- [`doc-alias-suggestions`](rules/doc-alias-suggestions.md) - Add `#[doc(alias = "...")]` so users and rustc find an item under the name they expect
- [`doc-first-sentence`](rules/doc-first-sentence.md) - Make the first sentence of a doc comment a short, one-line summary of about 15 words or fewer

### 22. Observability (MEDIUM)

- [`obs-tracing-over-log`](rules/obs-tracing-over-log.md) - Use `tracing` for structured, span-aware diagnostics instead of `println!` or bare `log`
- [`obs-library-facade`](rules/obs-library-facade.md) - Libraries emit through the tracing/log facade and never install a subscriber
- [`obs-structured-fields`](rules/obs-structured-fields.md) - Record structured key-value fields, not values interpolated into the message string
- [`obs-instrument-spans`](rules/obs-instrument-spans.md) - Use `#[tracing::instrument]` and spans to attach context to async tasks and requests
- [`obs-levels-filter`](rules/obs-levels-filter.md) - Use log levels meaningfully and filter with `EnvFilter` / `RUST_LOG`
- [`obs-error-chain`](rules/obs-error-chain.md) - Log errors with their full source chain, and log each error exactly once
- [`obs-no-sensitive-data`](rules/obs-no-sensitive-data.md) - Redact or skip secrets and PII before they reach a log; never log them raw
- [`obs-log-overhead`](rules/obs-log-overhead.md) - Keep telemetry on hot paths cheap: no allocation per event and no per-item events in inner loops

### 23. Performance Patterns (MEDIUM)

- [`perf-iter-over-index`](rules/perf-iter-over-index.md) - Iterate with `iter()`, `iter_mut()`, `zip` and adapters instead of indexing in a `0..len` loop
- [`perf-iter-lazy`](rules/perf-iter-lazy.md) - Keep iterators lazy, collect only when needed
- [`perf-collect-once`](rules/perf-collect-once.md) - Chain iterator adapters and collect once at the end, or not at all
- [`perf-entry-api`](rules/perf-entry-api.md) - Use entry API for map insert-or-update
- [`perf-drain-reuse`](rules/perf-drain-reuse.md) - Use drain to reuse allocations
- [`perf-extend-batch`](rules/perf-extend-batch.md) - Use extend for batch insertions
- [`perf-chain-avoid`](rules/perf-chain-avoid.md) - Use a single iterator or an explicit loop in hot loops; `chain` adds a branch per item
- [`perf-collect-into`](rules/perf-collect-into.md) - Use collect_into for reusing containers
- [`perf-black-box-bench`](rules/perf-black-box-bench.md) - Use black_box in benchmarks
- [`perf-release-profile`](rules/perf-release-profile.md) - Optimize release profile settings
- [`perf-profile-first`](rules/perf-profile-first.md) - Profile under a realistic workload, then optimize only the measured hot spot
- [`perf-ahash`](rules/perf-ahash.md) - Use a faster hasher (`ahash` / `FxHashMap`) when DoS resistance is not needed
- [`perf-io-buffering`](rules/perf-io-buffering.md) - Wrap `Read`/`Write` in `BufReader`/`BufWriter` for many small operations

### 24. Project Structure (LOW)

- [`proj-lib-main-split`](rules/proj-lib-main-split.md) - Keep `main.rs` minimal, logic in `lib.rs`
- [`proj-mod-by-feature`](rules/proj-mod-by-feature.md) - Organize modules by feature, not type
- [`proj-flat-small`](rules/proj-flat-small.md) - Keep small projects flat
- [`proj-mod-rs-dir`](rules/proj-mod-rs-dir.md) - Use mod.rs for multi-file modules
- [`proj-pub-crate-internal`](rules/proj-pub-crate-internal.md) - Use pub(crate) for internal APIs
- [`proj-pub-super-parent`](rules/proj-pub-super-parent.md) - Use pub(super) for parent-only visibility
- [`proj-pub-use-reexport`](rules/proj-pub-use-reexport.md) - Use pub use for clean public API
- [`proj-prelude-module`](rules/proj-prelude-module.md) - Create prelude module for common imports
- [`proj-bin-dir`](rules/proj-bin-dir.md) - Put multiple binaries in src/bin/
- [`proj-workspace-large`](rules/proj-workspace-large.md) - Use workspaces for large projects
- [`proj-workspace-deps`](rules/proj-workspace-deps.md) - Use workspace dependency inheritance for consistent versions across crates
- [`proj-feature-additive`](rules/proj-feature-additive.md) - Design Cargo features to be strictly additive
- [`proj-msrv-declare`](rules/proj-msrv-declare.md) - Declare `rust-version` (MSRV) in Cargo.toml and test it in CI
- [`proj-build-rs-minimal`](rules/proj-build-rs-minimal.md) - Keep `build.rs` minimal, deterministic, and idempotent
- [`proj-dependency-cooldown`](rules/proj-dependency-cooldown.md) - Set a minimum publish age so the resolver skips brand-new dependency versions

### 25. Clippy & Linting (LOW)

- [`lint-pedantic-selective`](rules/lint-pedantic-selective.md) - Enable clippy::pedantic selectively
- [`lint-missing-docs`](rules/lint-missing-docs.md) - Warn on missing documentation for public items
- [`lint-unsafe-doc`](rules/lint-unsafe-doc.md) - Require documentation for unsafe blocks
- [`lint-cargo-metadata`](rules/lint-cargo-metadata.md) - Enable clippy::cargo for published crates
- [`lint-rustfmt-check`](rules/lint-rustfmt-check.md) - Run cargo fmt --check in CI
- [`lint-workspace-lints`](rules/lint-workspace-lints.md) - Configure lints at workspace level for consistent enforcement
- [`lint-cfg-check`](rules/lint-cfg-check.md) - Enable `unexpected_cfgs` and declare known cfgs to catch feature-gate typos
- [`lint-clippy-nursery-selected`](rules/lint-clippy-nursery-selected.md) - Enable high-value `clippy::nursery` lints selectively, not the whole group
- [`lint-build-warnings`](rules/lint-build-warnings.md) - Deny warnings in CI with `build.warnings` instead of `RUSTFLAGS=-Dwarnings`
- [`lint-cargo-lints`](rules/lint-cargo-lints.md) - Configure Cargo's own lints in `[lints.cargo]` and deny unused dependencies
- [`lint-expect-over-allow`](rules/lint-expect-over-allow.md) - Use `#[expect(lint, reason = "...")]` instead of `#[allow]` when overriding a lint for one item
- [`lint-clippy-groups`](rules/lint-clippy-groups.md) - Keep clippy's default groups on — `correctness` at deny; `suspicious`, `style`, `complexity`, and `perf` at warn — set them once in `[lints.clippy]`, and fail CI on their warnings

### 26. Anti-patterns (REFERENCE)

- [`anti-empty-catch`](rules/anti-empty-catch.md) - Handle, propagate, or log every error; make an intentional discard explicit and commented
- [`anti-over-abstraction`](rules/anti-over-abstraction.md) - Start concrete; add generics or traits when a second real use case appears

Common mistakes and the rule that fixes each:

| Symptom | Fix |
|---------|-----|
| `.unwrap()` in production code | [`err-no-unwrap-prod`](rules/err-no-unwrap-prod.md) |
| `expect()` on a recoverable error | [`err-expect-bugs-only`](rules/err-expect-bugs-only.md) |
| Panicking on expected failures | [`err-result-over-panic`](rules/err-result-over-panic.md) |
| `.clone()` to quiet the borrow checker | [`own-borrow-over-clone`](rules/own-borrow-over-clone.md) |
| `&String` / `&Vec<T>` parameters | [`own-slice-over-vec`](rules/own-slice-over-vec.md) |
| A lock guard held across `.await` | [`async-no-lock-await`](rules/async-no-lock-await.md) |
| Index loops where an iterator fits | [`perf-iter-over-index`](rules/perf-iter-over-index.md) |
| Collecting between iterator steps | [`perf-collect-once`](rules/perf-collect-once.md) |
| `format!` in a hot path | [`mem-write-over-format`](rules/mem-write-over-format.md), [`mem-avoid-format`](rules/mem-avoid-format.md) |
| Optimizing without a profile | [`perf-profile-first`](rules/perf-profile-first.md) |
| Strings where an enum or newtype fits | [`type-no-stringly`](rules/type-no-stringly.md) |
| `Box<dyn Trait>` where `impl Trait` works | [`trait-dyn-vs-generic`](rules/trait-dyn-vs-generic.md) |
