mod enemy;
mod level;
mod test_level;
mod tilemap;
mod tileset;

pub(crate) use enemy::Enemy;
#[cfg(test)]
pub(crate) use level::parse_level;

use std::collections::HashMap;

use bevy::asset::LoadState;
use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::TilemapPlugin;

use crate::{
    inventory::{
        Chest, ChestKind, ItemCatalog, ItemCatalogLoader, ItemId, ItemRegistry, Inventory,
    },
    player::{Attackable, Player, TrainingDummy},
    quest::{ActiveDialog, Npc, NpcQuestMarker, QuestJournal},
    GameLevel,
};
use level::{EntityKind, LevelDefinition, LevelDefinitionLoader};
use tileset::{TilesetDefinition, TilesetDefinitionLoader};

fn item_ids(names: &[&str]) -> Vec<ItemId> {
    names.iter().map(|name| ItemId::new(*name)).collect()
}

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
            custom_size: Some(Vec2::splat(64.0)),
            ..Sprite::from_atlas_image(
                image,
                TextureAtlas {
                    layout: props.chest_layout.clone(),
                    index: 0,
                },
            )
        },
        Transform::from_xyz(pos.x, pos.y, 1.5),
        Chest {
            kind,
            label,
            contents,
            opened: false,
        },
        LevelScoped,
    ));
}

pub(crate) const PORTAL_INTERACT_RANGE: f32 = 76.0;
const PLAYER_FOOTPRINT_RADIUS: f32 = 14.0;

#[derive(Component)]
pub(crate) struct LevelScoped;

#[derive(Component, Debug, Clone)]
pub(crate) struct LevelPortal {
    pub label: String,
    pub target_level: String,
    pub target_spawn: [u32; 2],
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
        for off in [
            Vec2::new(0.0, 0.0),
            Vec2::new(r, 0.0),
            Vec2::new(-r, 0.0),
            Vec2::new(0.0, r),
            Vec2::new(0.0, -r),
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
        let two_col_layout = layouts.add(TextureAtlasLayout::from_grid(
            UVec2::splat(128),
            2,
            1,
            None,
            None,
        ));
        let brazier_layout = layouts.add(TextureAtlasLayout::from_grid(
            UVec2::splat(128),
            3,
            1,
            None,
            None,
        ));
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
        let two_col_layout = layouts.add(TextureAtlasLayout::from_grid(
            UVec2::splat(128),
            2,
            1,
            None,
            None,
        ));
        let brazier_layout = layouts.add(TextureAtlasLayout::from_grid(
            UVec2::splat(128),
            3,
            1,
            None,
            None,
        ));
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

#[derive(Resource)]
struct PendingWorldLevel {
    definition: Handle<LevelDefinition>,
    path: String,
    override_spawn: Option<[u32; 2]>,
    apply_starter: bool,
    item_pack_handles: Vec<Handle<ItemCatalog>>,
    item_packs_requested: bool,
    item_packs_merged: bool,
    tileset_handles: Vec<Handle<TilesetDefinition>>,
    tilesets_requested: bool,
}

impl PendingWorldLevel {
    fn new(
        asset_server: &AssetServer,
        path: String,
        override_spawn: Option<[u32; 2]>,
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
        }
    }
}

#[derive(Resource)]
struct ActiveWorldLevel {
    _definition: Handle<LevelDefinition>,
    _tilesets: Vec<Handle<TilesetDefinition>>,
    _path: String,
}

fn tile_to_world(x: u32, y: u32, size: [u32; 2], tile_size: [u32; 2]) -> Vec2 {
    Vec2::new(
        (x as f32 + 0.5 - size[0] as f32 / 2.0) * tile_size[0] as f32,
        (y as f32 + 0.5 - size[1] as f32 / 2.0) * tile_size[1] as f32,
    )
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
        }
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
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn setup_loaded_world(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    definitions: Res<Assets<LevelDefinition>>,
    tileset_assets: Res<Assets<TilesetDefinition>>,
    catalog_assets: Res<Assets<ItemCatalog>>,
    mut registry: ResMut<ItemRegistry>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut quest_journal: Option<ResMut<QuestJournal>>,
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
        pending.item_pack_handles = definition
            .item_packs
            .iter()
            .map(|p| asset_server.load(p.clone()))
            .collect();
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
                        error!(
                            "Failed to preload item pack for level '{}': {error}",
                            pending.path
                        );
                        commands.remove_resource::<PendingWorldLevel>();
                    }
                    return;
                }
            }
        }
        pending.item_packs_merged = true;
        if let Err(error) = definition.validate_against_catalog(&registry) {
            error!(
                "Level '{}' failed item validation: {error}",
                pending.path
            );
            commands.remove_resource::<PendingWorldLevel>();
            return;
        }
    }

    // Stage 2: preload all declared .tileset.ron manifests before spawning the world
    if !pending.tilesets_requested {
        pending.tilesets_requested = true;
        pending.tileset_handles = definition
            .tilesets
            .iter()
            .map(|p| asset_server.load(p.clone()))
            .collect();
        if !pending.tileset_handles.is_empty() {
            return;
        }
    }

    // Wait until every preloaded tileset manifest is ready
    let mut loaded_tilesets = HashMap::new();
    for handle in &pending.tileset_handles {
        match tileset_assets.get(handle) {
            Some(ts) => {
                // Ensure the tileset texture begins loading immediately
                let _ = asset_server.load::<Image>(&ts.texture);
                loaded_tilesets.insert(ts.id.clone(), ts);
            }
            None => {
                if let LoadState::Failed(error) = asset_server.load_state(handle.id()) {
                    error!(
                        "Failed to preload tileset for level '{}': {error}",
                        pending.path
                    );
                    commands.remove_resource::<PendingWorldLevel>();
                }
                return;
            }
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

    let walkability = tilemap::render_level(&mut commands, &asset_server, definition, &loaded_tilesets);
    commands.insert_resource(walkability);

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
    let wolf_texture = wolf_layout
        .as_ref()
        .map(|_| asset_server.load(enemy::WOLF_TEXTURE_PATH));
    let props = definition
        .entities
        .iter()
        .any(|entity| !matches!(entity.kind, EntityKind::PlayerSpawn | EntityKind::Wolf))
        .then(|| PropAssets::load(&asset_server, &mut layouts));

    // Place player at portal override spawn if transitioning, else PlayerSpawn entity
    let mut spawn_pos = None;
    for entity in &definition.entities {
        let pos = tile_to_world(entity.x, entity.y, definition.size, definition.tile_size);
        match entity.kind {
            EntityKind::PlayerSpawn => spawn_pos = Some(pos),
            EntityKind::Wolf => {
                if let (Some(texture), Some(layout)) = (&wolf_texture, &wolf_layout) {
                    enemy::spawn_wolf(&mut commands, texture.clone(), layout.clone(), pos.x, pos.y);
                }
            }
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
                            item_ids(&[
                                "chainmail_hauberk",
                                "wolfpelt_hood",
                                "ironshod_boots",
                            ]),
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
                    let label = entity
                        .label
                        .clone()
                        .unwrap_or_else(|| default_label.to_string());
                    let contents = entity.items.clone().unwrap_or(default_contents);
                    spawn_level_chest(&mut commands, props, pos, kind, label, contents);
                }
            }
            EntityKind::WeaponRack => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_image(props.weapon_rack.clone())
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.4),
                        LevelScoped,
                    ));
                }
            }
            EntityKind::OutfitStand => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_image(props.outfit_stand.clone())
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.4),
                        LevelScoped,
                    ));
                }
            }
            EntityKind::TrainingDummy => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_image(props.training_dummy.clone())
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.45),
                        Attackable,
                        TrainingDummy::default(),
                        LevelScoped,
                    ));
                }
            }
            EntityKind::Brazier => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_atlas_image(
                                props.brazier_image.clone(),
                                TextureAtlas {
                                    layout: props.brazier_layout.clone(),
                                    index: 0,
                                },
                            )
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.45),
                        AnimatedProp {
                            timer: Timer::from_seconds(0.14, TimerMode::Repeating),
                            frames: 3,
                        },
                        LevelScoped,
                    ));
                }
            }
            EntityKind::Crate => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_atlas_image(
                                props.crates_barrels.clone(),
                                TextureAtlas {
                                    layout: props.two_col_layout.clone(),
                                    index: 0,
                                },
                            )
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.4),
                        LevelScoped,
                    ));
                }
            }
            EntityKind::Barrel => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_atlas_image(
                                props.crates_barrels.clone(),
                                TextureAtlas {
                                    layout: props.two_col_layout.clone(),
                                    index: 1,
                                },
                            )
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.4),
                        LevelScoped,
                    ));
                }
            }
            EntityKind::IceCrystal => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_atlas_image(
                                props.ice_crystals.clone(),
                                TextureAtlas {
                                    layout: props.two_col_layout.clone(),
                                    index: 0,
                                },
                            )
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.35),
                        LevelScoped,
                    ));
                }
            }
            EntityKind::IceCrystalAlt => {
                if let Some(props) = &props {
                    commands.spawn((
                        Sprite {
                            custom_size: Some(Vec2::splat(64.0)),
                            ..Sprite::from_atlas_image(
                                props.ice_crystals.clone(),
                                TextureAtlas {
                                    layout: props.two_col_layout.clone(),
                                    index: 1,
                                },
                            )
                        },
                        Transform::from_xyz(pos.x, pos.y, 1.35),
                        LevelScoped,
                    ));
                }
            }
        }
    }

    // Spawn NPCs with floating quest marker indicators
    for npc_def in &definition.npcs {
        let pos = tile_to_world(npc_def.x, npc_def.y, definition.size, definition.tile_size);
        let npc_entity = commands
            .spawn((
                Sprite {
                    custom_size: Some(Vec2::splat(72.0)),
                    ..Sprite::from_image(asset_server.load(npc_def.appearance.texture_path()))
                },
                Transform::from_xyz(pos.x, pos.y, 1.9),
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

        commands.spawn((
            ChildOf(npc_entity),
            NpcQuestMarker(npc_def.id.clone()),
            Text2d::new("!"),
            TextFont::from_font_size(24.0),
            TextColor(Color::srgb(0.46, 0.94, 1.0)),
            Transform::from_xyz(0.0, 44.0, 1.2),
            Visibility::Hidden,
            LevelScoped,
        ));
    }

    // Spawn level connections (portals / doors)
    for conn in &definition.connections {
        let pos = tile_to_world(conn.x, conn.y, definition.size, definition.tile_size);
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

    let final_spawn = pending
        .override_spawn
        .map(|[sx, sy]| tile_to_world(sx, sy, definition.size, definition.tile_size))
        .or(spawn_pos);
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
            .init_asset::<LevelDefinition>()
            .register_asset_loader(LevelDefinitionLoader)
            .init_asset::<TilesetDefinition>()
            .register_asset_loader(TilesetDefinitionLoader)
            .init_asset::<ItemCatalog>()
            .register_asset_loader(ItemCatalogLoader)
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
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Chest;
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy_ecs_tilemap::prelude::TileStorage;
    use std::time::Duration;

    #[test]
    fn loads_hearthstead_crossing_with_tileset_npcs_and_transitions_to_longhouse() {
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
            .init_resource::<ItemRegistry>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<QuestJournal>()
            .insert_resource(GameLevel::Ron("levels/intro.ron".into()))
            .add_systems(Startup, setup)
            .add_systems(Update, (setup_loaded_world, check_level_portals).chain());
        let registry = app.world().resource::<ItemRegistry>().clone();
        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Ron("levels/intro.ron".into())),
                crate::inventory::Inventory::starter(
                    &GameLevel::Ron("levels/intro.ron".into()),
                    &registry,
                ),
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
        assert!(world.get_resource::<ActiveWorldLevel>().is_some());
        let mut wolves = world.query::<&enemy::Enemy>();
        assert_eq!(wolves.iter(world).count(), 2);
        let mut npcs = world.query::<&Npc>();
        assert_eq!(npcs.iter(world).count(), 2);
        let mut portals = world.query::<(&LevelPortal, &Transform)>();
        let portal_pos = portals.single(world).unwrap().1.translation.truncate();
        assert!(world.get_resource::<LevelWalkability>().is_some());
        assert_eq!(world.resource::<QuestJournal>().order.len(), 2);

        // Move Cassian to the longhouse doorway, finish cooldown, and enter!
        world.get_mut::<Transform>(player).unwrap().translation = portal_pos.extend(2.0);
        world
            .resource_mut::<PortalCooldown>()
            .0
            .tick(Duration::from_secs(1));
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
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
        assert!(world.get_resource::<ActiveWorldLevel>().is_some());
        let mut npcs = world.query::<&Npc>();
        assert_eq!(npcs.iter(world).count(), 2);
        let mut wolves = world.query::<&enemy::Enemy>();
        assert_eq!(wolves.iter(world).count(), 0);
        let mut chests = world.query::<&Chest>();
        assert_eq!(chests.iter(world).count(), 2);
        // Preserved Cassian's persistent quest journal + inventory across level transition!
        assert_eq!(world.resource::<QuestJournal>().order.len(), 3);
        let mut maps = world.query::<&TileStorage>();
        assert!(maps.iter(world).count() >= 3);
    }
}
