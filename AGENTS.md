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
- **Art direction**: Hand-painted matte gouache; desaturated cold Nordic palette; crisp dark charcoal ink outlines (`#14171E`); natural top-left key light; RGBA transparent backgrounds, no text/grid lines/borders. Realistic-leaning adult 1:6.5 proportions, never chibi/flat-vector.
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
  - **Layered 2D sheets + masks prototype (hero only, 2026-12-26):** `assets/player/body_regions/{hair,hands}.png` are `4608×2048` RGBA region-mask sheets aligned to the hero atlas (`hair` covers only scalp hair + 1px hair-colored fringe, excluding beard/neck; `hands` covers bare hands/forearms). `ClothingDefinition.hides: Vec<BodyRegion>` (default empty; values `Hair`, `Hands`) in `equipment.items.ron` declares base regions hidden while equipped; `src/player` builds/caches masked copies of the base sheet by hidden-region bitmask (`HeroVisualAssets.masked_base_sheets`, `sync_hero_base_sheet`, pure `apply_hidden_regions`) and both world sprite and paper doll use `base_sheet_for(bits)`. Prototype configuration: `head_hood`/`head_helm` hide `Hair`; `gloves_fur`/`gloves_iron` hide `Hands`; `head_scarf` and all body/outer layers hide nothing (open coats keep revealing inner layers). **All 15 clothing sheets are now garment-only** (head_scarf/outer_frostfur cleaned earlier; head_hood/head_helm and 11 body/outer/glove/trouser/boot sheets regenerated via pre-extract pose grid + image polish pass; `head_hood` opening gaps filled with fur lining so base neck/beard stays visible). Scripts under `/tmp/opencode/pipeline/`: `proto_masks.py`, `proto_garment_grids.py`, `assemble_polished.py`, `fix_hood_gaps.py`, `proto_body_grids.py`, `assemble_body.py`; polish source grids in `/tmp/opencode/gen/`; preview at `/tmp/opencode/hero_prototype_preview.png`.
  - **Asset-generation invariants (mandatory for every regenerated/edited clothing layer):**
    - **Garment pixels only:** never extract a garment from a full dressed character with a global color key. Outer/base/mid layers must have zero alpha over the head/hair/face and no leg/boot bits below the hem; `head_scarf`/`head_hood`/`head_helm` keep only the garment (the base head/face/hair renders underneath — do not copy the source head/face/woad or rectangular shoulder/tunic patches into the layer); no ground shadow.
    - **Align to the base body, never the full-figure bounding box:** asymmetric coats shift bbox centers in profile rows (the fur parka needed ≈-6 px on `Left`, ≈-15 px on `Right`, and ±1–6 px on other rows at 512 px source resolution). Align with base head/hair center + shoulders/feet landmarks and verify no horizontal drift against the base frame on every row/frame.
    - **Open coat fronts:** keep the gap between the two coat panels fully transparent. Compute the gap corridor from the two coat panel cores (not a global color threshold — dark slate tunic shares the coat teal hue, and fur/leather shadows share skin tones) and remove inner-garment pixels only inside that corridor. Never morphological-close/fill across the coat opening; never remove tunic-colored pixels across coat panels (it punches holes in shaded teal/fur).
    - **Back views (`Up/UpLeft/UpRight`)** must show back-of-garment construction: the fur parka back uses a fur shoulder mantle / hood pelt across the upper back, never a front V-lapel opening. Prompt back-view edits explicitly and inspect the `Up` row before accepting a generated grid.
    - **Mandatory QA before committing any clothing sheet:** composite over base + inner layers (`base_linen`, `base_wool`) and overlapping slots (gloves/scarf) for all 8 directions across idle/walk/run/action frames; reject stray face/hair/head fragments, tunic/belt remnants showing on linen, holes in coat panels/fur trim, duplicated heads (base + scarf layer), misaligned silhouettes, or leg/boot bits below the hem. Keep generated source grids in `/tmp/opencode/gen/` and cleanup/QA scripts in `/tmp/opencode/pipeline/` (`fix_layers.py` rebuilds cleaned outer/scarf layers and records alignment shifts).
- **Props** (`assets/props/`): 512×512 per frame; two-frame sheets are 1024×512 side by side (frame 0 left, frame 1 right). World chests (`weapons_chest` / `clothing_chest` frames) render at 112×112 units (`CHEST_SPRITE_SIZE`, foot offset `CHEST_SPRITE_SIZE * 0.375 = 42`) in both painted levels (`spawn_level_chest`) and test-level chests; chest interaction range stays `CHEST_INTERACT_RANGE = 84`.
- **Character proportions**: player frame renders at 240×240 world units (~189 visible height, `PLAYER_FOOT_OFFSET = PLAYER_SPRITE_SIZE * 4/9 ≈ 106.7`, `PLAYER_ART_SCALE = 3.33` relative to the original 72px frame); NPC frames render at 190×190 (~172 visible height, foot offset `NPC_SPRITE_SIZE * 0.45 ≈ 85.5`, quest marker 57px font at y≈113). Clothing layers share `PLAYER_SPRITE_SIZE`; hand weapons, swing/parry/projectile/hit FX, and bow charge bar scale via `PLAYER_ART_SCALE`; keep Y-sort foot offsets and player-relative effect offsets in sync when resizing. Longhouse NPC anchors: Torvald `(1202.0, 600.0)` on the forge slab edge between the forge mouth and anvil, Maeve `(420.0, 580.0)` beside the potion table's right/front corner; both verified walkable with the 14px footprint (clearance 16 / 33).
- **Art generation pipeline (not committed; lived in `/tmp/opencode/pipeline`)**: generated per-direction loco/action grids with an image model, sliced and normalized with Python/PIL + numpy/scipy, then built clothing layers by editing 6×3 base contact sheets and extracting garment pixels against the base frames with semantic zone masks. `github-copilot/gpt-image-2.5-flare` was primary; after its monthly quota ran out, `openrouter/openai/gpt-image-2.6-flare` was the working fallback (`opencode/*` image models fail with invalid credential; `openrouter/google/gemini-nano-banana-3` works but rejects 2:1 aspect). `art_references/` is git-ignored.

- **Story canon**: `STORY.md` is the lore bible. The game follows Cassian (the Winterholme background story is history/legend, not present-day characters), and the hidden truth about the Azurine meteorites is **not yet revealed in-game** — do not surface it in dialog or quests.

## 3. Decision & Change Log (newest first — add new entries directly below this line)

### 2026-12-26 — Complete garment-only hero clothing set + fix hood neck mask

- **Task**: User reported the snow-wolf pelt/hood hid parts of the hero neck (transparent notch/background showing around chin/neck) and asked to complete regeneration of the remaining hero clothing assets.
- **Decisions**
  - Fixed neck bug: `assets/player/body_regions/hair.png` had included a separate beard/neck hair component (and later a broad fringe). Regenerated mask via `proto_masks.py` to keep only the main scalp hair component plus nearby hair-colored components overlapping the scalp band and a 1px hair-colored fringe; beard/neck/face remain visible. Added `fix_hood_gaps.py`: fills transparent pixels inside the hood face opening that are not covered by the (hair-masked) base head with nearest hood fur pixels (morphological close disk 4 + fill holes to seal the open-bottom opening), removing background gaps beside the face across all 8×18 frames.
  - Regenerated the remaining 11 clothing sheets garment-only using a packed 4-direction polish workflow: `proto_body_grids.py` packs 4 directions × 6×3 512px frames into a 12×6 transparent grid on 16:9 (6144×3456 padded) from aligned source layers; for each item's two grids (Down/DownLeft/Left/UpLeft and Up/UpRight/Right/DownRight), ran an image-model polish pass (`gemini-nano-banana-3`, 16:9/4K) with per-item garment descriptions to preserve design/position while removing all body parts, limbs, stray lines/specks and background; `assemble_body.py` resizes outputs back to 6144×3456, splits fixed 512 cells, and writes 18×8 256px atlas sheets.
  - Completed sheets: `base_linen`, `base_wool`, `mid_doublet`, `mid_chainmail`, `outer_crimson`, `gloves_fur`, `gloves_iron`, `trousers_wool`, `trousers_ranger`, `boots_fur`, `boots_iron` (along with previously cleaned `head_scarf`, `outer_frostfur`, and regenerated `head_hood`/`head_helm` = all 15 clothing sheets garment-only). Refreshed `/tmp/opencode/hero_prototype_preview.png` with full outfit combos across 8 directions.
- **Files changed**: all remaining clothing sheets in `assets/player/clothing/` (`base_linen`, `base_wool`, `boots_fur`, `boots_iron`, `gloves_fur`, `gloves_iron`, `mid_chainmail`, `mid_doublet`, `outer_crimson`, `trousers_ranger`, `trousers_wool`), plus `head_hood.png` and `body_regions/hair.png` fixes; `AGENTS.md`.
- **Verification**: all 15 sheets remain `4608×2048` RGBA; Python QA contact sheet over all 8 directions for every item and 4 full layered outfit combos across all 8 directions; full prototype preview refreshed; automated per-item bbox/component checks; `cargo test` → 45 passed, 0 failed; `cargo clippy --all-targets -- -D warnings` clean.
- **Caveats / follow-ups**: `head_scarf`/`outer_frostfur` were cleaned earlier rather than polished in this batch; polish pass slightly restyles details/folds versus legacy art while preserving garment identity; `outer_frostfur` retains earlier cleaned extraction quality; polished source grids/scripts live under `/tmp/opencode/` (not versioned); changes remain on branch `feature/regenerate-hero-clothing` (uncommitted/unmerged).

### 2026-12-26 — Regenerate garment-only wolf hood & spangenhelm sheets

- **Task**: User noted the prototype wolf head pelt (`head_hood`) and helmet (`head_helm`) had glitches (jagged fur, stray face/shoulder/neck fragments) and asked to regenerate garment-only assets without the hero.
- **Decisions**
  - Built pose-aligned pre-extraction grids for all 8 directions (`proto_garment_grids.py`): extracted hood fur/pelt and helmet metal from existing aligned layers onto transparent 6×3 grids at exact base-frame positions (padded to 16:9). For each direction, ran an image-model polish pass (`gemini-nano-banana-3`, 16:9/4K) preserving design/positions while cleaning edges/stray fragments and removing all hero/face/hair/shoulder remnants; output resized to 3072×1728 and split at fixed cell coords into 18×8 atlas frames (`assemble_polished.py`). From-scratch garment-only prompts drifted (brown cloak / literal wolf mouth / wrong design) and were rejected; the polish-on-extracted-grid flow preserved original art/alignment.
  - Rebuilt `assets/player/clothing/head_hood.png` and `head_helm.png` garment-only for all 8×18 frames: hood has wolf ears + short cream-white fur shoulder mantle with transparent face opening; helm is a detached steel/brass Nordic spangenhelm with no head/face inside; both composited over base with `Hair` hidden for QA and reviewed across directions/clips.
  - Refined `assets/player/body_regions/hair.png` by adding a 1px hair-colored fringe to remove stray hair specks around hood/helmet edges; refreshed prototype preview `/tmp/opencode/hero_prototype_preview.png`.
- **Files changed**: `assets/player/clothing/head_hood.png`; `assets/player/clothing/head_helm.png`; `assets/player/body_regions/hair.png`; `AGENTS.md`.
- **Verification**: `cargo test` → 45 passed, 0 failed; `cargo clippy --all-targets -- -D warnings` clean; Python QA composites across all 8 directions × selected frames (Idle/Walk/Run/Attack/Interact/Hurt) over masked base and full prototype preview; checked resized polished cell bboxes align with pre-polish grid positions.
- **Caveats / follow-ups**: `gloves_fur`/`gloves_iron` still use legacy layers; other 13 clothing sheets remain legacy; regenerated hood/helm designs are slightly simplified vs original prototype art but clean garment-only; polish grids/scripts live under `/tmp/opencode/` (not versioned); changes left uncommitted on feature branch `feature/regenerate-hero-clothing` (no commit/merge requested).

### 2026-12-25 — Add git workflow rule for AI agents

- **Task**: User asked to update `AGENTS.md` so AI agents create a feature branch and make small atomic commits.
- **Decisions**: Added `## 5. Git workflow` (and renumbered Run and test to `## 6`): agents must branch off `master` onto a feature branch (e.g. `ai/<task-slug>`), commit small logical atomic changes with clear messages, leave unrelated/pre-existing working-tree edits untouched, and only commit/merge when asked.
- **Files changed**: `AGENTS.md`.
- **Verification**: docs-only; reviewed rendered sections/links.
- **Caveats / follow-ups**: Working tree had unrelated in-progress edits (layered-mask prototype files); left uncommitted and no branch/commit was created for this docs-only change.

### 2026-12-25 — Prototype layered 2D sheets + masks on the hero

- **Task**: User asked for a basic prototype of the Layered 2D Sheets + Masks architecture on the hero (without migrating all 15 clothing sheets): generate hero body-region masks, allow items to hide base regions, and demonstrate with clean garment-only head slots; weapons/hand items deferred.
- **Decisions**
  - Generated base region masks `assets/player/body_regions/hair.png` and `hands.png` (`4608×2048` RGBA, white RGB + alpha coverage) from the base sheet per frame: hair = main copper hair component near the head (excluding arms/beard/face); hands/forearms = skin components in arm zone. Masks hide base pixels only; base remains the full visual sheet.
  - Added `BodyRegion { Hair, Hands }` + `ClothingDefinition.hides: Vec<BodyRegion>` (`#[serde(default)]`) to the equipment catalog, with validation/existing asset tests updated; `ItemDefinition::clothing_hides` and `ItemRegistry::hides` expose it.
  - Added runtime prototype in `src/player/mod.rs`: `hidden_region_bits(inventory, registry)` unions active hides; `sync_hero_base_sheet` masks/caches base-sheet variants in `Assets<Image>` keyed by bitmask (`HeroVisualAssets.masked_base_sheets`, fallback `base_sheet` until async assets load); `apply_hidden_regions` zeroes RGBA pixels where active region-mask alpha >127. Inventory paper doll uses `hidden_region_bits` + `base_sheet_for`.
  - Rebuilt `assets/player/clothing/head_hood.png` and `head_helm.png` garment-only for all 8×18 frames from existing generated source grids (`owned_face=False` + color filters removing skin/hair/blue base-shoulder pixels); `head_scarf` was already garment-only. Configured `wolfpelt_hood`/`nordic_spangenhelm` → `hides: [Hair]`, `fur_mittens`/`iron_gauntlets` → `hides: [Hands]`; `frost_scarf` and body/outer layers hide nothing.
  - Kept legacy clothing layers for the other 13 sheets for now; prototype preview generated at `/tmp/opencode/hero_prototype_preview.png`.
- **Files changed**: `src/inventory/catalog.rs`; `src/inventory/mod.rs`; `src/inventory/ui.rs`; `src/player/mod.rs`; `assets/items/equipment.items.ron`; `assets/player/body_regions/{hair,hands}.png`; `assets/player/clothing/{head_hood,head_helm}.png`; `AGENTS.md`.
- **Verification**: `cargo test` → 45 passed, 0 failed (includes new `body_region_masks_hide_base_regions_from_equipped_clothing`, catalog hides assertions, mask dimension assertions); `cargo clippy --all-targets -- -D warnings` clean; Python composites across all 8 directions for base/hood/helm/scarf/gauntlets/full outfits and full-reframes preview checked.
- **Caveats / follow-ups**: `head_hood`/`head_helm` garment-only rebuild is a prototype-quality filter (some fur/shoulder edge roughness); `gloves_fur`/`gloves_iron` layers are still legacy assets (hide mask removes base hands/forearms, acceptable in preview but should be regenerated garment-only); other 13 sheets still have legacy extraction issues (`outer_crimson`, `base_linen`, etc.); `apply_hidden_regions` assumes RGBA8 asset buffers and sync system waits for async images at runtime. Next step: regenerate all 15 garment-only sheets and evaluate in-game via `--test-level` clothing chest or inventory.

### 2026-12-25 — Fix fur parka/linen/scarf layer artifacts + asset-generation rules

- **Task**: User reported three visual bugs: (1) looking up showed the fur parka with a front-looking V collar, (2) equipping the linen undershirt showed dark jagged clipping marks "through" the parka, (3) the right-facing profile looked like three overlapping sprites. User also asked to update `AGENTS.md` so future asset generations avoid these issues, then fix the assets.
- **Root causes**
  - Original pipeline extracted garment layers from edited full-character 6×3 grids with bbox-centre alignment, broad colour cues (`teal` matched dark-slate tunic; fur/skin overlaps), and morphological close/fill; profile coats were shifted right by ~15 px (`Right`) / ~6 px (`Left`), the parka layer retained base tunic pixels inside the open front gap plus stray source head/face/hair and leg remnants, and `head_scarf` kept the entire source head/face/woad plus rectangular base shoulder/tunic patches through the owned face box.
  - The generated `Up` fur-parka source grid drew a front V-lapel collar on the back view, which read as "looking down" while facing `Up`.
- **Decisions**
  - Rebuilt the `outer_frostfur` `Up` row (all 18 frames) from a new AI-edited back-view grid (`/tmp/opencode/gen/edit_outer_frostfur_Up_v2.png`, gemini-nano-banana-3 at 16:9/4K; explicit prompt forbidding V lapels and requesting a cream fur shoulder mantle/hood pelt), sliced 6×3 and per-frame aligned to the base hair centre before extraction.
  - Cleaned the other 7 rows/frames of `outer_frostfur` in `/tmp/opencode/pipeline/fix_layers.py`: shifted profile/rows to align with base (`Down 0, DownLeft +5, Left -6, UpLeft +2, UpRight +2, Right -15, DownRight -3` px at 512 px source res), removed source head/hair/face via source `head_core`, removed tunic pixels only inside the computed gap corridor between the two coat-panel cores for open-front rows (`Down/DownLeft/DownRight`), clamped vertical extent to coat cores to drop leg/hair remnants, and kept source hands to avoid holes in cuffs.
  - Cleaned `head_scarf` to scarf-blue fabric only (dropped copied head/face/hair/woad and grey base shoulder/tunic patches; base head renders underneath), shifted per row by 1–6 px to match base.
  - Added mandatory asset-generation invariants to the Project Snapshot (garment-only layers, body-landmark alignment, gap-corridor masking, back-view collar rule, mandatory composite QA matrix).
- **Files changed**: `assets/player/clothing/outer_frostfur.png`; `assets/player/clothing/head_scarf.png`; `AGENTS.md` (no Rust code changes).
- **Verification**: both sheets remain 4608×2048 RGBA; Python composite QA across all 8 directions × 18 frames (`Idle/Walk/Run/Attack/Interact/Hurt`) over base + `base_linen` + `outer_frostfur` + `head_scarf` and without scarf, plus full 18-frame `Up` row strip and zoomed open-front/linen views; `cargo test` → 44 passed, 0 failed.
- **Caveats / follow-ups**: `outer_crimson.png` shares the same legacy extraction risks (stray head fragments in profile rows / aligned offsets) and `base_linen` still has minor neck/hand remnants; not touched here. The new Up source grid and `fix_layers.py` live under `/tmp/opencode/` (not versioned). Future regenerations must follow the new Snapshot invariants and re-run the composite QA matrix.

### 2026-12-25 — Merge PR #3 (separate skills from AGENTS.md)

- **Task**: Merge open PR #3 (`arena/e5cb94f8-frozen-lands`: lean `AGENTS.md` + separated skill files) into `master` on user request.
- **Decisions**
  - Merged via GitHub merge commit (`73f6e47`), keeping the PR's two commits; fast-forwarded local `master` to match `origin/master`.
  - Ran the verification requested in the PR body before merging; no code conflicts or changes introduced.
- **Files changed**: none beyond the merged PR (`.agents/skills/frozen-lands-abilities/SKILL.md`, `.agents/skills/rust-skills/SKILL.md`, `AGENTS.md`); this log entry.
- **Verification**: `cargo test` → 44 passed, 0 failed; `cargo clippy --all-targets -- -D warnings` clean; PR merge state `CLEAN`/`MERGEABLE`.
- **Caveats / follow-ups**: None.

### 2026-12-25 — Align branch with updated master; separate the Rust-skills set from AGENTS.md

- **Task**: This branch (PR #3) diverged before `master` had an `AGENTS.md`; master then added a 518-line `AGENTS.md` (Frozen Lands rules/snapshot/decision log on top, the Rust-skills index embedded below it) plus code, asset, and tooling changes. Align the branch with master and fix `AGENTS.md` so the skill set is separated, per the original request, without losing master's rules or history.
- **Decisions**
  - Merged `origin/master` (`cf89564`) into this branch. The only conflict was the add/add on `AGENTS.md`; every other master change (src formatting/lint fixes, layered-scene and art assets, `Cargo.toml` lints, new `clippy.toml`/`rustfmt.toml`, README, `.gitignore`) was taken as-is — this alignment changes no code.
  - Kept master's Frozen Lands rules, Project Snapshot, and Decision & Change Log verbatim as the body of `AGENTS.md` (including this mandatory-log rule and all older entries, unreordered). Removed the `rust-skills` frontmatter and Rust-skills index from `AGENTS.md` and moved them **verbatim** to `.agents/skills/rust-skills/SKILL.md`, where the frontmatter now belongs.
  - Kept the in-game abilities skill set separate at `.agents/skills/frozen-lands-abilities/SKILL.md` and re-verified it against the merged code: the master diff to `src/abilities/` is formatting-only, so its mana/cooldown/projectile numbers are unchanged.
  - Added §4 (separated-skills links, so neither skill set gets inlined back) and §5 (run/test, including the clippy/lint config master added), plus a story-canon bullet in the Snapshot. Still-accurate run instructions were carried over from this branch's earlier lean `AGENTS.md` draft; its snapshot details superseded by master's were dropped.
- **Files changed**: `AGENTS.md` (resolved against master); added `.agents/skills/rust-skills/SKILL.md` (extracted verbatim from master's `AGENTS.md`); `.agents/skills/frozen-lands-abilities/SKILL.md` (unchanged, re-verified); merge brought in all other master files listed above unchanged.
- **Verification**: merge conflict limited to `AGENTS.md`; extracted Rust-skills body diffed byte-identical against master's segment and absent from the new `AGENTS.md`; all pre-existing log entries still present in order; relative links resolve; skill numbers re-grepped against merged `src/abilities/mod.rs` and `src/player/attack.rs`. `cargo test`/`cargo clippy` **not** run — no Rust toolchain in the sandbox; this commit is docs-only on top of master's already-verified code.
- **Caveats / follow-ups**: `rules/<id>.md` files referenced by the Rust-skills index are still not vendored — fetch them from the URL given in `.agents/skills/rust-skills/SKILL.md` when a rule is needed (same as the previous single-file install). Run `cargo test` and `cargo clippy --all-targets -- -D warnings` locally/CI before merging. The stale README art-suite description noted in the 2026-12-25 art-pass entry below remains untouched (out of scope here).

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

## 4. Separated skills (do not inline back into this file)

Skill sets live in their own files under `.agents/skills/`; this file only links to them. Do not paste their tables or indexes back into `AGENTS.md`.

- **Rust skills** — [.agents/skills/rust-skills/SKILL.md](.agents/skills/rust-skills/SKILL.md): the Rust rules index formerly embedded below the Decision & Change Log in this file (268 rules across 26 categories). Use it whenever editing `.rs` files or `Cargo.toml`, fixing borrow-checker/lifetime/Send errors, designing a public API, writing async or unsafe code, or tuning performance. The `rules/<id>.md` files it references are not vendored — fetch them from the `leonardomso/rust-skills` URL given in that file (single-file install), as before.
- **In-game abilities (skill set)** — [.agents/skills/frozen-lands-abilities/SKILL.md](.agents/skills/frozen-lands-abilities/SKILL.md): Cassian's hotbar slots 1–0, mana/cooldown rules, and per-skill effects/numbers. Read it before touching `src/abilities/`, the hotbar, mana, cooldowns, or spell projectiles. When adding/changing a skill, update the code, that file's table, the README Controls line, and the ability tests together.

## 5. Git workflow

- AI agents must create a dedicated feature branch before making changes (e.g. `feature/<short-task-slug>`) — never commit directly to `master`.
- Keep commits small and atomic: one logical change per commit, with a clear message. Do not bundle unrelated changes; leave pre-existing working-tree edits from the user or other sessions untouched.
- Only commit/merge when asked; if working on an existing dirty tree, stage only the files belonging to the current task.

## 6. Run and test

```sh
cargo run                                                   # default: levels/intro.ron
cargo run -- --level levels/intro.ron                       # Hearthstead Crossing
cargo run -- --level levels/longhouse_interior.ron          # Hearthstead Longhouse
cargo run -- --test-level                                   # test arena (infinite health, all loot)
cargo test                                                  # inline unit tests live next to the code
cargo fmt
cargo clippy --all-targets -- -D warnings
```

- Rust: stable toolchain (`rust-toolchain.toml`), `rust-version = "1.97.1"` in `Cargo.toml`. On Linux, install Bevy's native deps first (see README).
- `--level` and `--test-level` are mutually exclusive (the binary exits with code 2 if both are given).
- For standalone builds, put `assets/` next to the executable or set `BEVY_ASSET_ROOT` to the directory containing `assets/`.
- Lint/format config lives in `Cargo.toml` (`[lints.rust]`/`[lints.clippy]`), `clippy.toml`, and `rustfmt.toml`. The clippy groups are deny-level with narrowly-scoped, commented allows — fix warnings or add a justified allow following that pattern rather than loosening the config.
