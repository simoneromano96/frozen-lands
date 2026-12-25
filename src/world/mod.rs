mod enemy;
pub(crate) mod frost_shader;
mod level;
mod test_level;
mod tilemap;
mod tileset;

pub(crate) use enemy::Enemy;
pub(crate) use frost_shader::{FrostShaderPlugin, FrostZoneState, WarmLightSource};
#[cfg(test)]
pub(crate) use level::parse_level;

use std::collections::HashMap;

use bevy::asset::{io::Reader, AssetLoader, LoadContext, LoadState, RenderAssetUsages};
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy_ecs_tilemap::prelude::TilemapPlugin;

use crate::{
    inventory::{
        Chest, ChestKind, Inventory, ItemCatalog, ItemCatalogLoader, ItemId, ItemRegistry,
    },
    player::{Attackable, Player, TrainingDummy},
    quest::{ActiveDialog, Npc, NpcQuestMarker, QuestJournal},
    GameLevel,
};
use level::{EntityKind, LayerSort, LevelDefinition, LevelDefinitionLoader};
use tileset::{TilesetDefinition, TilesetDefinitionLoader};

fn item_ids(names: &[&str]) -> Vec<ItemId> {
    names.iter().map(|name| ItemId::new(*name)).collect()
}

pub(crate) const CHEST_SPRITE_SIZE: f32 = 112.0;
const CHEST_FOOT_OFFSET: f32 = CHEST_SPRITE_SIZE * 0.375;

fn spawn_level_chest(
    commands: &mut Commands,
    props: &PropAssets,
    pos: Vec2,
    kind: ChestKind,
    label: String,
    contents: Vec<ItemId>,
) {
    let image = match kind {
        ChestKind::Weapons => props.weapons_chest_image.clone(),
        ChestKind::Clothing => props.clothing_chest_image.clone(),
    };
    commands.spawn((
        Sprite {
            custom_size: Some(Vec2::splat(CHEST_SPRITE_SIZE)),
            ..Sprite::from_atlas_image(
                image,
                TextureAtlas { layout: props.chest_layout.clone(), index: 0 },
            )
        },
        Transform::from_xyz(pos.x, pos.y, 1.5),
        YSorted { foot_offset: CHEST_FOOT_OFFSET },
        Chest { kind, label, contents, opened: false },
        LevelScoped,
    ));
}

pub(crate) const PORTAL_INTERACT_RANGE: f32 = 76.0;
const PLAYER_FOOTPRINT_RADIUS: f32 = 14.0;
/// World-space size of NPC portraits; their visible bodies fill ~90% of the
/// 512px frame, giving ~172-unit visible height beneath Cassian's ~189 units.
const NPC_SPRITE_SIZE: f32 = 190.0;
const NPC_FOOT_OFFSET: f32 = NPC_SPRITE_SIZE * 0.45;
const NPC_QUEST_MARKER_Y: f32 = NPC_SPRITE_SIZE * 0.5 + 18.0;
const NPC_QUEST_MARKER_FONT_SIZE: f32 = 57.0;

#[derive(Component)]
pub(crate) struct LevelScoped;

#[derive(Component)]
pub(crate) struct PaintedSceneBackground;

#[derive(Component)]
struct SceneGroundLineSlice;

#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct YSorted {
    pub foot_offset: f32,
}

pub(crate) const SCENE_BACKGROUND_Z: f32 = 0.0;
pub(crate) const SCENE_OVERLAY_Z: f32 = 100.0;
pub(crate) const SCENE_TOP_OVERLAY_Z: f32 = 110.0;

/// Shared world-Y -> draw-order mapping for Y-sorted entities and painted
/// scene layers. Higher world Y (further north) draws behind lower world Y.
///
/// The steep slope (0.01 per world pixel) guarantees enough z separation for
/// an entity standing right against an occluder (walk footprint radius ~14px)
/// to stay below the occluder even after its child clothing/hand layers add
/// up to 0.09 local z offset.
pub(crate) fn y_sort_z(foot_y: f32) -> f32 {
    (50.0 - foot_y * 0.01).clamp(25.0, 75.0)
}

pub(crate) fn update_y_sorting(mut q: Query<(&mut Transform, &YSorted)>) {
    for (mut transform, y_sorted) in &mut q {
        let foot_y = transform.translation.y - y_sorted.foot_offset;
        transform.translation.z = y_sort_z(foot_y);
    }
}

#[derive(Component, Debug, Clone)]
pub(crate) struct LevelPortal {
    pub label: String,
    pub target_level: String,
    pub target_spawn: [f32; 2],
    pub auto_enter: bool,
}

#[derive(Resource, Debug, Clone)]
pub(crate) struct LevelWalkability {
    pub width: u32,
    pub height: u32,
    pub tile_w: f32,
    pub tile_h: f32,
    pub walkable: Vec<bool>,
}

impl LevelWalkability {
    /// Build pixel-accurate walkability directly from a top-down mask PNG
    /// (white / bright pixels = walkable, dark / black pixels = blocked).
    pub(crate) fn from_walkmask_image(image: &Image, world_size: [f32; 2]) -> Self {
        let width = image.width();
        let height = image.height();
        let tile_w = world_size[0] / width.max(1) as f32;
        let tile_h = world_size[1] / height.max(1) as f32;
        let mut walkable = vec![false; (width * height) as usize];
        for ty in 0..height {
            let py = height - 1 - ty; // flip PNG top-down Y to Bevy bottom-up world Y
            for tx in 0..width {
                let is_open = image.get_color_at(tx, py).ok().is_some_and(|c| {
                    let s = c.to_srgba();
                    (s.red + s.green + s.blue) / 3.0 >= 0.5
                });
                walkable[(ty * width + tx) as usize] = is_open;
            }
        }
        Self { width, height, tile_w, tile_h, walkable }
    }

    pub(crate) fn world_bounds(&self) -> Vec2 {
        Vec2::new(self.width as f32 * self.tile_w, self.height as f32 * self.tile_h)
    }

    pub(crate) fn is_world_walkable(&self, world_pos: Vec2) -> bool {
        let fx = world_pos.x / self.tile_w + self.width as f32 / 2.0;
        let fy = world_pos.y / self.tile_h + self.height as f32 / 2.0;
        if fx < 0.0 || fy < 0.0 || fx >= self.width as f32 || fy >= self.height as f32 {
            return false;
        }
        let tx = fx.floor() as u32;
        let ty = fy.floor() as u32;
        self.walkable[(ty * self.width + tx) as usize]
    }

    pub(crate) fn is_footprint_walkable(&self, center: Vec2) -> bool {
        let r = PLAYER_FOOTPRINT_RADIUS;
        let d = r * std::f32::consts::FRAC_1_SQRT_2;
        for off in [
            Vec2::ZERO,
            Vec2::new(r, 0.0),
            Vec2::new(-r, 0.0),
            Vec2::new(0.0, r),
            Vec2::new(0.0, -r),
            Vec2::new(d, d),
            Vec2::new(-d, d),
            Vec2::new(d, -d),
            Vec2::new(-d, -d),
        ] {
            if !self.is_world_walkable(center + off) {
                return false;
            }
        }
        true
    }
}

#[derive(Resource)]
struct PortalCooldown(Timer);

pub(super) struct PropAssets {
    pub weapons_chest_image: Handle<Image>,
    pub clothing_chest_image: Handle<Image>,
    pub chest_layout: Handle<TextureAtlasLayout>,
    pub brazier_image: Handle<Image>,
    pub brazier_layout: Handle<TextureAtlasLayout>,
    pub weapon_rack: Handle<Image>,
    pub outfit_stand: Handle<Image>,
    pub training_dummy: Handle<Image>,
    pub ice_crystals: Handle<Image>,
    pub two_col_layout: Handle<TextureAtlasLayout>,
    pub crates_barrels: Handle<Image>,
}

impl PropAssets {
    pub(super) fn load(
        asset_server: &AssetServer,
        layouts: &mut Assets<TextureAtlasLayout>,
    ) -> Self {
        let two_col_layout =
            layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(512), 2, 1, None, None));
        let brazier_layout =
            layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(512), 3, 1, None, None));
        Self {
            weapons_chest_image: asset_server.load("props/weapons_chest.png"),
            clothing_chest_image: asset_server.load("props/clothing_chest.png"),
            chest_layout: two_col_layout.clone(),
            brazier_image: asset_server.load("props/brazier_sheet.png"),
            brazier_layout,
            weapon_rack: asset_server.load("props/weapon_rack.png"),
            outfit_stand: asset_server.load("props/outfit_stand.png"),
            training_dummy: asset_server.load("props/training_dummy.png"),
            ice_crystals: asset_server.load("props/ice_crystals.png"),
            two_col_layout,
            crates_barrels: asset_server.load("props/snow_crates_barrels.png"),
        }
    }

    #[cfg(test)]
    pub(super) fn placeholder(layouts: &mut Assets<TextureAtlasLayout>) -> Self {
        let two_col_layout =
            layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(512), 2, 1, None, None));
        let brazier_layout =
            layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(512), 3, 1, None, None));
        Self {
            weapons_chest_image: Handle::default(),
            clothing_chest_image: Handle::default(),
            chest_layout: two_col_layout.clone(),
            brazier_image: Handle::default(),
            brazier_layout,
            weapon_rack: Handle::default(),
            outfit_stand: Handle::default(),
            training_dummy: Handle::default(),
            ice_crystals: Handle::default(),
            two_col_layout,
            crates_barrels: Handle::default(),
        }
    }
}

#[derive(Component)]
pub(super) struct AnimatedProp {
    pub timer: Timer,
    pub frames: usize,
}

fn animate_props(time: Res<Time>, mut props: Query<(&mut AnimatedProp, &mut Sprite)>) {
    for (mut prop, mut sprite) in &mut props {
        prop.timer.tick(time.delta());
        if prop.timer.just_finished() {
            if let Some(atlas) = &mut sprite.texture_atlas {
                atlas.index = (atlas.index + 1) % prop.frames;
            }
        }
    }
}

fn animate_training_dummies(
    time: Res<Time>,
    mut dummies: Query<(&mut TrainingDummy, &mut Transform, &mut Sprite)>,
) {
    for (mut dummy, mut transform, mut sprite) in &mut dummies {
        if let Some(timer) = &mut dummy.hit_flash {
            let finished = timer.tick(time.delta()).just_finished();
            let remaining = 1.0 - timer.fraction();
            let wobble = (timer.elapsed_secs() * 48.0).sin() * 0.14 * remaining;
            transform.rotation = Quat::from_rotation_z(wobble);
            sprite.color = Color::srgb(1.0, 1.0 - 0.35 * remaining, 1.0 - 0.35 * remaining);
            if finished {
                transform.rotation = Quat::IDENTITY;
                sprite.color = Color::WHITE;
                dummy.hit_flash = None;
            }
        }
    }
}

#[derive(Asset, TypePath, Debug, Clone)]
pub(crate) struct WalkmaskAsset {
    pub image: Image,
}

#[derive(Default, TypePath)]
pub(crate) struct WalkmaskLoader;

impl AssetLoader for WalkmaskLoader {
    type Asset = WalkmaskAsset;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let image = Image::from_buffer(
            &bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::MAIN_WORLD,
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        Ok(WalkmaskAsset { image })
    }

    fn extensions(&self) -> &[&str] {
        &["png"]
    }
}

/// Synchronously decoded PNG used by painted-scene layers so their pixel
/// dimensions are available before spawning `Sprite::rect` slices.
#[derive(Asset, TypePath, Debug, Clone)]
pub(crate) struct SceneLayerAsset {
    pub image: Image,
}

#[derive(Default, TypePath)]
pub(crate) struct SceneLayerLoader;

impl AssetLoader for SceneLayerLoader {
    type Asset = SceneLayerAsset;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let image = Image::from_buffer(
            &bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        Ok(SceneLayerAsset { image })
    }

    fn extensions(&self) -> &[&str] {
        &["png"]
    }
}

#[derive(Resource)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent async asset loads each need their own completion flag"
)]
struct PendingWorldLevel {
    definition: Handle<LevelDefinition>,
    path: String,
    override_spawn: Option<[f32; 2]>,
    apply_starter: bool,
    item_pack_handles: Vec<Handle<ItemCatalog>>,
    item_packs_requested: bool,
    item_packs_merged: bool,
    tileset_handles: Vec<Handle<TilesetDefinition>>,
    tilesets_requested: bool,
    scene_walkmask: Option<Handle<WalkmaskAsset>>,
    scene_layer_handles: Vec<Handle<SceneLayerAsset>>,
}

impl PendingWorldLevel {
    fn new(
        asset_server: &AssetServer,
        path: String,
        override_spawn: Option<[f32; 2]>,
        apply_starter: bool,
    ) -> Self {
        Self {
            definition: asset_server.load(path.clone()),
            path,
            override_spawn,
            apply_starter,
            item_pack_handles: Vec::new(),
            item_packs_requested: false,
            item_packs_merged: false,
            tileset_handles: Vec::new(),
            tilesets_requested: false,
            scene_walkmask: None,
            scene_layer_handles: Vec::new(),
        }
    }
}

/// Width of one vertical source-pixel column slice used to give a painted
/// occluder layer per-column Y-sort depth.
const SCENE_LAYER_SLICE_PX: u32 = 32;

fn sample_ground_line_y(points: &[Vec2], x: f32) -> f32 {
    let Some(first) = points.first() else {
        return 0.0;
    };
    if x <= first.x {
        return first.y;
    }
    let last = points[points.len() - 1];
    if x >= last.x {
        return last.y;
    }
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if x >= a.x && x <= b.x {
            let span = b.x - a.x;
            let t = if span.abs() <= f32::EPSILON { 0.0 } else { (x - a.x) / span };
            return a.y.lerp(b.y, t);
        }
    }
    last.y
}

fn spawn_ground_line_layer(
    commands: &mut Commands,
    image: Handle<Image>,
    image_size: UVec2,
    definition: &LevelDefinition,
    world_size: [f32; 2],
    ground_line: &[[f32; 2]],
) {
    let mut points: Vec<Vec2> =
        ground_line.iter().map(|point| definition.point_to_world(point[0], point[1])).collect();
    points.sort_by(|a, b| a.x.total_cmp(&b.x));
    if points.is_empty() {
        return;
    }

    let img_w = image_size.x.max(1);
    let img_h = image_size.y.max(1);
    let (world_w, world_h) = (world_size[0], world_size[1]);
    let mut x_px = 0;
    while x_px < img_w {
        let x_px_end = (x_px + SCENE_LAYER_SLICE_PX).min(img_w);
        let x0 = -world_w * 0.5 + world_w * x_px as f32 / img_w as f32;
        let x1 = -world_w * 0.5 + world_w * x_px_end as f32 / img_w as f32;
        let center_x = (x0 + x1) * 0.5;
        let ground_y = sample_ground_line_y(&points, center_x);
        commands.spawn((
            Sprite {
                image: image.clone(),
                rect: Some(Rect::new(x_px as f32, 0.0, x_px_end as f32, img_h as f32)),
                custom_size: Some(Vec2::new(x1 - x0, world_h)),
                ..default()
            },
            Transform::from_xyz(center_x, 0.0, y_sort_z(ground_y)),
            SceneGroundLineSlice,
            LevelScoped,
        ));
        x_px = x_px_end;
    }
}

#[derive(Resource)]
struct ActiveWorldLevel {
    _definition: Handle<LevelDefinition>,
    _tilesets: Vec<Handle<TilesetDefinition>>,
    _scene_images: Vec<Handle<Image>>,
    _walkmask: Option<Handle<WalkmaskAsset>>,
    _path: String,
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    level: Res<GameLevel>,
    registry: Res<ItemRegistry>,
) {
    match level.as_ref() {
        GameLevel::Ron(path) => {
            commands.insert_resource(PendingWorldLevel::new(
                &asset_server,
                path.clone(),
                None,
                true,
            ));
        },
        GameLevel::Test => {
            let props = PropAssets::load(&asset_server, &mut layouts);
            test_level::prepare_level(
                &mut commands,
                asset_server.load("tiles/frostland_exterior.png"),
                asset_server.load(enemy::WOLF_TEXTURE_PATH),
                &mut layouts,
                &props,
                &registry,
            );
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn setup_loaded_world(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    definitions: Res<Assets<LevelDefinition>>,
    tileset_assets: Res<Assets<TilesetDefinition>>,
    catalog_assets: Res<Assets<ItemCatalog>>,
    walkmask_assets: Res<Assets<WalkmaskAsset>>,
    scene_layer_assets: Res<Assets<SceneLayerAsset>>,
    mut images: ResMut<Assets<Image>>,
    mut registry: ResMut<ItemRegistry>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut quest_journal: Option<ResMut<QuestJournal>>,
    mut frost_zone: Option<ResMut<FrostZoneState>>,
    mut player: Query<(&mut Transform, Option<&mut Inventory>), With<Player>>,
    pending: Option<ResMut<PendingWorldLevel>>,
) {
    let Some(mut pending) = pending else {
        return;
    };

    let Some(definition) = definitions.get(&pending.definition) else {
        if let LoadState::Failed(error) = asset_server.load_state(pending.definition.id()) {
            error!("Failed to load level '{}': {error}", pending.path);
            commands.remove_resource::<PendingWorldLevel>();
        }
        return;
    };

    // Stage 1: preload and merge all declared .items.ron item packs before spawning
    if !pending.item_packs_requested {
        pending.item_packs_requested = true;
        pending.item_pack_handles =
            definition.item_packs.iter().map(|p| asset_server.load(p.clone())).collect();
        if !pending.item_pack_handles.is_empty() {
            return;
        }
    }
    if !pending.item_packs_merged {
        for handle in &pending.item_pack_handles {
            match catalog_assets.get(handle) {
                Some(catalog) => registry.merge_catalog(catalog),
                None => {
                    if let LoadState::Failed(error) = asset_server.load_state(handle.id()) {
                        error!("Failed to preload item pack for level '{}': {error}", pending.path);
                        commands.remove_resource::<PendingWorldLevel>();
                    }
                    return;
                },
            }
        }
        pending.item_packs_merged = true;
        if let Err(error) = definition.validate_against_catalog(&registry) {
            error!("Level '{}' failed item validation: {error}", pending.path);
            commands.remove_resource::<PendingWorldLevel>();
            return;
        }
    }

    let mut scene_images = Vec::new();
    let mut active_walkmask = None;
    let mut loaded_tilesets = HashMap::new();

    if let Some(scene) = &definition.scene {
        // Option B: Painted layers + CPU-decoded pixel walkability mask
        let resolved_layers = scene.resolved_layers();
        if pending.scene_walkmask.is_none() {
            pending.scene_walkmask = Some(asset_server.load(scene.walkmask.clone()));
            pending.scene_layer_handles =
                resolved_layers.iter().map(|(path, _)| asset_server.load(path.clone())).collect();
            return;
        }
        let walk_handle = pending.scene_walkmask.as_ref().unwrap();
        let Some(walk_asset) = walkmask_assets.get(walk_handle) else {
            if let LoadState::Failed(error) = asset_server.load_state(walk_handle.id()) {
                error!("Failed to load walkmask for level '{}': {error}", pending.path);
                commands.remove_resource::<PendingWorldLevel>();
            }
            return;
        };
        for handle in &pending.scene_layer_handles {
            if scene_layer_assets.get(handle).is_none() {
                if let LoadState::Failed(error) = asset_server.load_state(handle.id()) {
                    error!("Failed to load scene layer for level '{}': {error}", pending.path);
                    commands.remove_resource::<PendingWorldLevel>();
                }
                return;
            }
        }
        let walk_img = &walk_asset.image;
        let walkability = LevelWalkability::from_walkmask_image(walk_img, scene.world_size);
        commands.insert_resource(walkability);

        for (index, (_, sort)) in resolved_layers.iter().enumerate() {
            let Some(layer_asset) = pending
                .scene_layer_handles
                .get(index)
                .and_then(|handle| scene_layer_assets.get(handle))
            else {
                continue;
            };
            let image_size = layer_asset.image.size();
            let image_handle = images.add(layer_asset.image.clone());
            scene_images.push(image_handle.clone());
            match sort {
                LayerSort::Background => {
                    commands.spawn((
                        PaintedSceneBackground,
                        Sprite {
                            custom_size: Some(Vec2::from_array(scene.world_size)),
                            ..Sprite::from_image(image_handle)
                        },
                        Transform::from_xyz(0.0, 0.0, SCENE_BACKGROUND_Z),
                        LevelScoped,
                    ));
                },
                LayerSort::Overlay => {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::from_array(scene.world_size)),
                            ..Sprite::from_image(image_handle)
                        },
                        Transform::from_xyz(0.0, 0.0, SCENE_OVERLAY_Z),
                        LevelScoped,
                    ));
                },
                LayerSort::GroundLine(points) => {
                    spawn_ground_line_layer(
                        &mut commands,
                        image_handle,
                        image_size,
                        definition,
                        scene.world_size,
                        points,
                    );
                },
            }
        }
        active_walkmask = Some(walk_handle.clone());

        info!(
            "Loaded painted level '{}' ({}) size={:?} mask={}x{} layers={} with {} NPC(s), {} quest(s), {} connection(s)",
            definition.title,
            pending.path,
            scene.world_size,
            walk_img.width(),
            walk_img.height(),
            resolved_layers.len(),
            definition.npcs.len(),
            definition.quests.len(),
            definition.connections.len()
        );
    } else {
        // Legacy tilemap path: preload all declared .tileset.ron manifests before spawning
        if !pending.tilesets_requested {
            pending.tilesets_requested = true;
            pending.tileset_handles =
                definition.tilesets.iter().map(|p| asset_server.load(p.clone())).collect();
            if !pending.tileset_handles.is_empty() {
                return;
            }
        }

        for handle in &pending.tileset_handles {
            match tileset_assets.get(handle) {
                Some(ts) => {
                    let _ = asset_server.load::<Image>(&ts.texture);
                    loaded_tilesets.insert(ts.id.clone(), ts);
                },
                None => {
                    if let LoadState::Failed(error) = asset_server.load_state(handle.id()) {
                        error!("Failed to preload tileset for level '{}': {error}", pending.path);
                        commands.remove_resource::<PendingWorldLevel>();
                    }
                    return;
                },
            }
        }

        info!(
            "Loaded level '{}' ({}) meta={:?} with {} tileset(s), {} NPC(s), {} quest(s), {} connection(s)",
            definition.title,
            pending.path,
            definition.metadata,
            loaded_tilesets.len(),
            definition.npcs.len(),
            definition.quests.len(),
            definition.connections.len()
        );

        let walkability =
            tilemap::render_level(&mut commands, &asset_server, definition, &loaded_tilesets);
        commands.insert_resource(walkability);
    }

    if let Err(err) = definition.validate_against_catalog(&registry) {
        warn!("{err}");
    }

    if let Some(zone) = &mut frost_zone {
        zone.exterior = definition.metadata.get("interior").is_none_or(|v| v != "true");
    }

    // Spawn warm window clear-zone markers on the exterior Hearthstead Crossing longhouse
    if definition.scene.is_some()
        && definition.metadata.get("interior").is_none_or(|v| v != "true")
        && definition.title == "Hearthstead Crossing"
    {
        for (wx, wy) in [(320.0, 520.0), (495.0, 525.0), (630.0, 495.0)] {
            let wp = definition.point_to_world(wx, wy);
            commands.spawn((
                Transform::from_xyz(wp.x, wp.y, 1.0),
                WarmLightSource { radius: 140.0, strength: 0.72 },
                LevelScoped,
            ));
        }
    }

    // Level title banner (top-right)
    commands.spawn((
        Text::new(format!("{}\n{}", definition.title, definition.introduction)),
        TextFont::from_font_size(13.0),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            right: px(12),
            max_width: px(380),
            padding: UiRect::all(px(8)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BorderColor::all(Color::srgba(0.55, 0.76, 0.94, 0.5)),
        BackgroundColor(Color::srgba(0.05, 0.08, 0.14, 0.80)),
        LevelScoped,
    ));

    let wolf_layout = definition
        .entities
        .iter()
        .any(|entity| matches!(entity.kind, EntityKind::Wolf))
        .then(|| enemy::wolf_layout(&mut layouts));
    let wolf_texture = wolf_layout.as_ref().map(|_| asset_server.load(enemy::WOLF_TEXTURE_PATH));
    let props = definition
        .entities
        .iter()
        .any(|entity| !matches!(entity.kind, EntityKind::PlayerSpawn | EntityKind::Wolf))
        .then(|| PropAssets::load(&asset_server, &mut layouts));

    // Place player at portal override spawn if transitioning, else PlayerSpawn entity
    let mut spawn_pos = None;
    for entity in &definition.entities {
        let pos = definition.point_to_world(entity.x, entity.y);
        match entity.kind {
            EntityKind::PlayerSpawn => spawn_pos = Some(pos),
            EntityKind::Wolf => {
                if let (Some(texture), Some(layout)) = (&wolf_texture, &wolf_layout) {
                    enemy::spawn_wolf(&mut commands, texture.clone(), layout.clone(), pos.x, pos.y);
                }
            },
            EntityKind::CampsiteChest
            | EntityKind::HallArmoryChest
            | EntityKind::HallWardrobeChest
            | EntityKind::WeaponsChest
            | EntityKind::ClothingChest => {
                if let Some(props) = &props {
                    let (kind, default_label, default_contents) = match entity.kind {
                        EntityKind::CampsiteChest => (
                            ChestKind::Weapons,
                            "Campsite Chest",
                            item_ids(&[
                                "viking_bearded_axe",
                                "nordic_hunting_bow",
                                "wool_base_shirt",
                                "ranger_greaves",
                            ]),
                        ),
                        EntityKind::HallArmoryChest => (
                            ChestKind::Weapons,
                            "Hall Armory Chest",
                            item_ids(&[
                                "valkyrie_iron_shield",
                                "frost_lantern",
                                "nordic_spangenhelm",
                            ]),
                        ),
                        EntityKind::HallWardrobeChest => (
                            ChestKind::Clothing,
                            "Hall Wardrobe Chest",
                            item_ids(&["chainmail_hauberk", "wolfpelt_hood", "ironshod_boots"]),
                        ),
                        EntityKind::WeaponsChest => (
                            ChestKind::Weapons,
                            "Weapons Chest",
                            registry
                                .all_ids()
                                .iter()
                                .filter(|id| registry.hand_def(id).is_some())
                                .cloned()
                                .collect(),
                        ),
                        EntityKind::ClothingChest => (
                            ChestKind::Clothing,
                            "Clothing Chest",
                            registry
                                .all_ids()
                                .iter()
                                .filter(|id| registry.clothing_def(id).is_some())
                                .cloned()
                                .collect(),
                        ),
                        _ => unreachable!(),
                    };
                    let label = entity.label.clone().unwrap_or_else(|| default_label.to_string());
                    let contents = entity.items.clone().unwrap_or(default_contents);
                    spawn_level_chest(&mut commands, props, pos, kind, label, contents);
                }
            },
            EntityKind::WeaponRack => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_image(props.weapon_rack.clone())
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.4),
                        YSorted { foot_offset: 24.0 },
                        LevelScoped,
                    ));
                }
            },
            EntityKind::OutfitStand => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_image(props.outfit_stand.clone())
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.4),
                        YSorted { foot_offset: 24.0 },
                        LevelScoped,
                    ));
                }
            },
            EntityKind::TrainingDummy => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_image(props.training_dummy.clone())
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.45),
                        YSorted { foot_offset: 26.0 },
                        Attackable,
                        TrainingDummy::default(),
                        LevelScoped,
                    ));
                }
            },
            EntityKind::Brazier => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_atlas_image(
                                props.brazier_image.clone(),
                                TextureAtlas { layout: props.brazier_layout.clone(), index: 0 },
                            )
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.45),
                        YSorted { foot_offset: 24.0 },
                        AnimatedProp {
                            timer: Timer::from_seconds(0.14, TimerMode::Repeating),
                            frames: 3,
                        },
                        WarmLightSource { radius: 230.0, strength: 1.0 },
                        LevelScoped,
                    ));
                }
            },
            EntityKind::Crate => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_atlas_image(
                                props.crates_barrels.clone(),
                                TextureAtlas { layout: props.two_col_layout.clone(), index: 0 },
                            )
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.4),
                        YSorted { foot_offset: 20.0 },
                        LevelScoped,
                    ));
                }
            },
            EntityKind::Barrel => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_atlas_image(
                                props.crates_barrels.clone(),
                                TextureAtlas { layout: props.two_col_layout.clone(), index: 1 },
                            )
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.4),
                        YSorted { foot_offset: 20.0 },
                        LevelScoped,
                    ));
                }
            },
            EntityKind::IceCrystal => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_atlas_image(
                                props.ice_crystals.clone(),
                                TextureAtlas { layout: props.two_col_layout.clone(), index: 0 },
                            )
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.35),
                        YSorted { foot_offset: 22.0 },
                        LevelScoped,
                    ));
                }
            },
            EntityKind::IceCrystalAlt => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_atlas_image(
                                props.ice_crystals.clone(),
                                TextureAtlas { layout: props.two_col_layout.clone(), index: 1 },
                            )
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.35),
                        YSorted { foot_offset: 22.0 },
                        LevelScoped,
                    ));
                }
            },
        }
    }

    // Spawn NPCs with floating quest marker indicators
    for npc_def in &definition.npcs {
        let pos = definition.point_to_world(npc_def.x, npc_def.y);
        let npc_entity = commands
            .spawn((
                Sprite {
                    custom_size: Some(Vec2::splat(NPC_SPRITE_SIZE)),
                    ..Sprite::from_image(asset_server.load(npc_def.appearance.texture_path()))
                },
                Transform::from_xyz(pos.x, pos.y, 1.9),
                YSorted { foot_offset: NPC_FOOT_OFFSET },
                Npc {
                    id: npc_def.id.clone(),
                    name: npc_def.name.clone(),
                    role: npc_def.role.clone(),
                    greeting: npc_def.greeting.clone(),
                    heals_player: npc_def.heals_player,
                },
                LevelScoped,
            ))
            .id();

        if npc_def.id == "elder_astrid" {
            commands.entity(npc_entity).insert(WarmLightSource { radius: 155.0, strength: 0.78 });
        }

        commands.spawn((
            ChildOf(npc_entity),
            NpcQuestMarker(npc_def.id.clone()),
            Text2d::new("!"),
            TextFont::from_font_size(NPC_QUEST_MARKER_FONT_SIZE),
            TextColor(Color::srgb(0.46, 0.94, 1.0)),
            Transform::from_xyz(0.0, NPC_QUEST_MARKER_Y, 1.2),
            Visibility::Hidden,
            LevelScoped,
        ));
    }

    // Spawn level connections (portals / doors)
    for conn in &definition.connections {
        let pos = definition.point_to_world(conn.x, conn.y);
        commands.spawn((
            Transform::from_xyz(pos.x, pos.y, 1.6),
            LevelPortal {
                label: conn.label.clone(),
                target_level: conn.target_level.clone(),
                target_spawn: conn.target_spawn,
                auto_enter: conn.auto_enter,
            },
            LevelScoped,
        ));
    }

    // Register quests and mark level visited
    if let Some(journal) = &mut quest_journal {
        journal.register_level_quests(&definition.quests);
        journal.on_level_visited(&pending.path);
    }

    let final_spawn =
        pending.override_spawn.map(|[sx, sy]| definition.point_to_world(sx, sy)).or(spawn_pos);
    if let Some(pos) = final_spawn {
        if let Ok((mut transform, inventory)) = player.single_mut() {
            transform.translation.x = pos.x;
            transform.translation.y = pos.y;
            if pending.apply_starter {
                if let (Some(starter), Some(mut inv)) = (&definition.starter_items, inventory) {
                    *inv = Inventory::from_starter_items(starter, &registry);
                }
            }
        }
    }

    commands.insert_resource(PortalCooldown(Timer::from_seconds(0.6, TimerMode::Once)));
    commands.insert_resource(ActiveWorldLevel {
        _definition: pending.definition.clone(),
        _tilesets: pending.tileset_handles.clone(),
        _scene_images: scene_images,
        _walkmask: active_walkmask,
        _path: pending.path.clone(),
    });
    commands.remove_resource::<PendingWorldLevel>();
}

#[allow(clippy::too_many_arguments)]
fn check_level_portals(
    mut commands: Commands,
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    asset_server: Res<AssetServer>,
    dialog: Option<Res<ActiveDialog>>,
    pending: Option<Res<PendingWorldLevel>>,
    mut cooldown: Option<ResMut<PortalCooldown>>,
    players: Query<&Transform, With<Player>>,
    portals: Query<(&LevelPortal, &Transform)>,
    scoped: Query<Entity, With<LevelScoped>>,
    npcs: Query<&Transform, With<Npc>>,
    chests: Query<(&Chest, &Transform)>,
) {
    if pending.is_some() || dialog.is_some() {
        return;
    }
    if let Some(ref mut cd) = cooldown {
        cd.0.tick(time.delta());
        if !cd.0.is_finished() {
            return;
        }
    }
    let Ok(player_t) = players.single() else {
        return;
    };
    let pos = player_t.translation.truncate();

    // Give NPCs and unopened chests priority when player presses E nearby
    let e_pressed = keyboard.just_pressed(KeyCode::KeyE);
    let busy_e = e_pressed
        && (npcs
            .iter()
            .any(|t| pos.distance(t.translation.truncate()) <= crate::quest::NPC_INTERACT_RANGE)
            || chests.iter().any(|(c, t)| {
                !c.opened
                    && pos.distance(t.translation.truncate())
                        <= crate::inventory::CHEST_INTERACT_RANGE
            }));

    let chosen = portals.iter().find(|(portal, t)| {
        let d = pos.distance(t.translation.truncate());
        if portal.auto_enter && d <= 28.0 {
            true
        } else {
            e_pressed && !busy_e && d <= PORTAL_INTERACT_RANGE
        }
    });

    let Some((portal, _)) = chosen else {
        return;
    };

    for entity in &scoped {
        commands.entity(entity).despawn();
    }
    commands.remove_resource::<ActiveWorldLevel>();
    commands.remove_resource::<LevelWalkability>();
    commands.insert_resource(PendingWorldLevel::new(
        &asset_server,
        portal.target_level.clone(),
        Some(portal.target_spawn),
        false,
    ));
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ItemRegistry>()
            .init_resource::<FrostZoneState>()
            .init_asset::<LevelDefinition>()
            .register_asset_loader(LevelDefinitionLoader)
            .init_asset::<TilesetDefinition>()
            .register_asset_loader(TilesetDefinitionLoader)
            .init_asset::<ItemCatalog>()
            .register_asset_loader(ItemCatalogLoader)
            .init_asset::<WalkmaskAsset>()
            .register_asset_loader(WalkmaskLoader)
            .init_asset::<SceneLayerAsset>()
            .register_asset_loader(SceneLayerLoader)
            .add_plugins(TilemapPlugin)
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    setup_loaded_world,
                    check_level_portals.after(crate::player::move_player),
                    enemy::update_enemies.after(crate::player::attack),
                    animate_props,
                    animate_training_dummies,
                ),
            )
            .add_systems(PostUpdate, update_y_sorting);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Chest;
    use bevy::asset::{AssetApp, AssetPlugin};
    use std::time::Duration;

    #[test]
    fn loads_hearthstead_crossing_with_painted_scene_and_transitions_to_longhouse() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .init_asset::<LevelDefinition>()
            .register_asset_loader(LevelDefinitionLoader)
            .init_asset::<TilesetDefinition>()
            .register_asset_loader(TilesetDefinitionLoader)
            .init_asset::<ItemCatalog>()
            .register_asset_loader(ItemCatalogLoader)
            .init_asset::<WalkmaskAsset>()
            .register_asset_loader(WalkmaskLoader)
            .init_asset::<SceneLayerAsset>()
            .register_asset_loader(SceneLayerLoader)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ItemRegistry>()
            .init_resource::<QuestJournal>()
            .insert_resource(GameLevel::Ron("levels/intro.ron".into()))
            .add_systems(Startup, setup)
            .add_systems(Update, (setup_loaded_world, check_level_portals).chain());
        let registry = app.world().resource::<ItemRegistry>().clone();
        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Ron("levels/intro.ron".into())),
                Inventory::starter(&GameLevel::Ron("levels/intro.ron".into()), &registry),
                Transform::default(),
            ))
            .id();

        for _ in 0..400 {
            app.update();
            if app.world().get_resource::<ActiveWorldLevel>().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }

        let world = app.world_mut();
        if world.get_resource::<ActiveWorldLevel>().is_none() {
            let asset_server = world.resource::<AssetServer>();
            let pending = world.get_resource::<PendingWorldLevel>();
            let def_state = pending.map(|p| asset_server.load_state(p.definition.id()));
            let mask_state = pending
                .and_then(|p| p.scene_walkmask.as_ref())
                .map(|h| asset_server.load_state(h.id()));
            panic!("ActiveWorldLevel missing! def_state={def_state:?} mask_state={mask_state:?}");
        }
        assert!(world.get_resource::<ActiveWorldLevel>().is_some());
        let mut bg_q = world.query::<&PaintedSceneBackground>();
        assert_eq!(bg_q.iter(world).count(), 1);
        let walkability = world.resource::<LevelWalkability>().clone();
        assert_eq!(walkability.world_bounds(), Vec2::new(1920.0, 1440.0));

        // Player, wolves, NPCs, chests, and portal must all sit on walkable mask pixels
        let p_pos = world.get::<Transform>(player).unwrap().translation.truncate();
        assert!(walkability.is_footprint_walkable(p_pos), "player spawn blocked: {p_pos}");

        let mut wolves = world.query::<(&Enemy, &Transform)>();
        let wolf_positions: Vec<_> =
            wolves.iter(world).map(|(_, t)| t.translation.truncate()).collect();
        assert_eq!(wolf_positions.len(), 2);
        for wp in wolf_positions {
            assert!(walkability.is_footprint_walkable(wp), "wolf spawn blocked: {wp}");
        }

        let mut npcs = world.query::<(&Npc, &Transform)>();
        let npc_positions: Vec<_> =
            npcs.iter(world).map(|(_, t)| t.translation.truncate()).collect();
        assert_eq!(npc_positions.len(), 2);
        for np in npc_positions {
            assert!(walkability.is_footprint_walkable(np), "npc spawn blocked: {np}");
        }

        let mut portals = world.query::<(&LevelPortal, &Transform)>();
        let portal_pos = portals.single(world).unwrap().1.translation.truncate();
        assert!(walkability.is_footprint_walkable(portal_pos), "portal blocked: {portal_pos}");
        // River water outside the bridge (upper center-right) must be blocked
        let river_world = Vec2::new(1240.0 - 960.0, 720.0 - 460.0);
        assert!(!walkability.is_world_walkable(river_world), "river should be blocked");
        assert_eq!(world.resource::<QuestJournal>().order.len(), 2);

        // Bridge rail layers are sliced and interleave with Y-sorted entities.
        let mut slice_q = world.query::<(&SceneGroundLineSlice, &Transform, &Sprite)>();
        let slices: Vec<(f32, f32, f32)> = slice_q
            .iter(world)
            .filter_map(|(_, transform, sprite)| {
                let half_width = sprite.custom_size?.x * 0.5;
                Some((
                    transform.translation.x - half_width,
                    transform.translation.x + half_width,
                    transform.translation.z,
                ))
            })
            .collect();
        assert!(slices.len() >= 40, "expected bridge rail slices, got {}", slices.len());
        let layer_z_range_at = |x: f32| -> (f32, f32) {
            let mut zs: Vec<f32> = slices
                .iter()
                .filter(|(x0, x1, _)| x >= *x0 && x <= *x1)
                .map(|(_, _, z)| *z)
                .collect();
            zs.sort_by(f32::total_cmp);
            (zs[0], *zs.last().unwrap())
        };
        // Standing on the bridge deck (level coords ~1266.7, 950.0): behind the
        // near rail, in front of the far rail.
        let deck_player_z = y_sort_z(720.0 - 950.0);
        let (far_z, near_z) = layer_z_range_at(1266.7 - 960.0);
        assert!(
            far_z < deck_player_z && deck_player_z < near_z,
            "deck player z={deck_player_z} should sit between far={far_z} and near={near_z}"
        );
        // Standing on the east bank (level coords ~1500.0, 983.3): in front of the near rail.
        let bank_player_z = y_sort_z(720.0 - 983.3);
        let (_, bank_near_z) = layer_z_range_at(1500.0 - 960.0);
        assert!(
            bank_player_z > bank_near_z,
            "bank player z={bank_player_z} should be in front of near rail z={bank_near_z}"
        );

        // Move Cassian to the longhouse doorway, finish cooldown, and enter!
        world.get_mut::<Transform>(player).unwrap().translation = portal_pos.extend(2.0);
        world.resource_mut::<PortalCooldown>().0.tick(Duration::from_secs(1));
        world.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyE);
        app.update();
        assert!(app.world().get_resource::<ActiveWorldLevel>().is_none());
        assert!(app.world().get_resource::<PendingWorldLevel>().is_some());

        // Wait for longhouse interior to preload and spawn
        for _ in 0..400 {
            app.update();
            if app.world().get_resource::<ActiveWorldLevel>().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }

        let world = app.world_mut();
        if world.get_resource::<ActiveWorldLevel>().is_none() {
            let asset_server = world.resource::<AssetServer>();
            let pending = world.get_resource::<PendingWorldLevel>();
            let def_state = pending.map(|p| asset_server.load_state(p.definition.id()));
            let mask_state = pending
                .and_then(|p| p.scene_walkmask.as_ref())
                .map(|h| asset_server.load_state(h.id()));
            panic!("ActiveWorldLevel missing! def_state={def_state:?} mask_state={mask_state:?}");
        }
        assert!(world.get_resource::<ActiveWorldLevel>().is_some());
        let mut bg_q = world.query::<&PaintedSceneBackground>();
        assert_eq!(bg_q.iter(world).count(), 1);
        let mut slice_q = world.query::<&SceneGroundLineSlice>();
        assert_eq!(slice_q.iter(world).count(), 0, "old scene layers must despawn");
        let int_walk = world.resource::<LevelWalkability>().clone();
        assert_eq!(int_walk.world_bounds(), Vec2::new(1536.0, 1152.0));
        let mut npcs = world.query::<(&Npc, &Transform)>();
        let int_npcs: Vec<_> = npcs.iter(world).map(|(_, t)| t.translation.truncate()).collect();
        assert_eq!(int_npcs.len(), 2);
        for np in int_npcs {
            assert!(int_walk.is_footprint_walkable(np), "interior npc blocked: {np}");
        }
        let mut wolves = world.query::<&Enemy>();
        assert_eq!(wolves.iter(world).count(), 0);
        let mut chests = world.query::<(&Chest, &Transform)>();
        let int_chests: Vec<_> =
            chests.iter(world).map(|(_, t)| t.translation.truncate()).collect();
        assert_eq!(int_chests.len(), 2);
        for cp in int_chests {
            assert!(int_walk.is_footprint_walkable(cp), "interior chest blocked: {cp}");
        }
        // Central stone hearth trough must be blocked
        let hearth_world = Vec2::new(720.0 - 768.0, 576.0 - 530.0);
        assert!(!int_walk.is_world_walkable(hearth_world), "hearth should be blocked");
        // Preserved Cassian's persistent quest journal + inventory across level transition!
        assert_eq!(world.resource::<QuestJournal>().order.len(), 3);
    }

    #[test]
    fn walkmask_flips_top_down_pixels_and_checks_nine_point_footprint() {
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        // 4x4 mask: top row (y=0 in PNG) is WHITE (walkable), bottom row (y=3 in PNG) is BLACK (blocked)
        let mut data = Vec::with_capacity(4 * 4 * 4);
        for py in 0..4u32 {
            for _px in 0..4u32 {
                let v = if py <= 1 { 255u8 } else { 0u8 };
                data.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let img = Image::new(
            Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        let map = LevelWalkability::from_walkmask_image(&img, [400.0, 400.0]);
        assert_eq!(map.world_bounds(), Vec2::new(400.0, 400.0));
        // Top of world (positive Y) corresponds to top PNG rows -> walkable
        assert!(map.is_world_walkable(Vec2::new(0.0, 120.0)));
        assert!(map.is_footprint_walkable(Vec2::new(0.0, 120.0)));
        // Bottom of world (negative Y) corresponds to bottom PNG rows -> blocked
        assert!(!map.is_world_walkable(Vec2::new(0.0, -120.0)));
        // Border straddling blocked half fails footprint check
        assert!(!map.is_footprint_walkable(Vec2::new(0.0, 4.0)));
        // Out of bounds is blocked
        assert!(!map.is_world_walkable(Vec2::new(250.0, 120.0)));
    }

    #[test]
    fn ground_line_samples_interpolate_and_clamp() {
        let points = [Vec2::new(-100.0, 50.0), Vec2::new(0.0, 0.0), Vec2::new(100.0, -50.0)];
        assert_eq!(sample_ground_line_y(&points, -200.0), 50.0);
        assert_eq!(sample_ground_line_y(&points, 0.0), 0.0);
        assert_eq!(sample_ground_line_y(&points, 50.0), -25.0);
        assert_eq!(sample_ground_line_y(&points, 200.0), -50.0);
        assert!(y_sort_z(100.0) < y_sort_z(-100.0));
    }

    #[test]
    fn y_sorting_draws_lower_entities_in_front() {
        let mut app = App::new();
        app.add_systems(Update, update_y_sorting);
        let back = app
            .world_mut()
            .spawn((Transform::from_xyz(0.0, 150.0, 1.0), YSorted { foot_offset: 32.0 }))
            .id();
        let front = app
            .world_mut()
            .spawn((Transform::from_xyz(0.0, -50.0, 1.0), YSorted { foot_offset: 32.0 }))
            .id();
        app.update();
        let back_z = app.world().get::<Transform>(back).unwrap().translation.z;
        let front_z = app.world().get::<Transform>(front).unwrap().translation.z;
        assert!(front_z > back_z, "expected front_z ({front_z}) > back_z ({back_z})");
    }
}
