mod attack;
mod movement;

use std::collections::HashMap;
use std::time::Duration;

use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::inventory::{ClothingSlot, Inventory, ItemId, ItemRegistry};
use crate::world::{LevelWalkability, YSorted};
use crate::GameLevel;

pub(crate) use attack::{
    apply_damage_to_target, attack, direction_from_vec, handle_parry_and_bow, spawn_hit_effect,
    spawn_projectile, update_cursor_world_pos, update_projectiles, update_target_reticle,
    vec_from_direction, Attackable, CombatState, CursorWorldPos, HoveredEnemy, PlayerProjectile,
    ProjectileKind, TrainingDummy,
};
pub(crate) use movement::move_player;

pub const HERO_NAME: &str = "Cassian";
pub const HERO_ATLAS_COLUMNS: u32 = 18;
pub const HERO_ATLAS_ROWS: u32 = 4;
pub const HERO_FRAME_SIZE: u32 = 256;

#[derive(Debug, PartialEq)]
pub enum Health {
    Finite(f64),
    Infinite,
}

impl Health {
    pub(crate) fn damage(&mut self, amount: f64) {
        if let Self::Finite(health) = self {
            *health = (*health - amount).max(0.0);
        }
    }

    pub(crate) fn heal_full(&mut self) {
        if let Self::Finite(health) = self {
            *health = 100.0;
        }
    }

    pub(crate) fn heal(&mut self, amount: f64) {
        if let Self::Finite(health) = self {
            *health = (*health + amount).min(100.0);
        }
    }
}

#[derive(Component, Debug)]
pub struct Name(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerStatus {
    Idle,
    Walking,
    Running,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Down,
    DownLeft,
    Left,
    UpLeft,
    Up,
    UpRight,
    Right,
    DownRight,
}

impl Direction {
    pub(crate) fn from_vec(v: Vec2) -> Self {
        if v.length_squared() <= 1e-6 {
            return Self::Down;
        }
        let angle = v.y.atan2(v.x);
        let sector = (angle / std::f32::consts::FRAC_PI_4).round() as i32;
        match sector.rem_euclid(8) {
            0 => Self::Right,
            1 => Self::UpRight,
            2 => Self::Up,
            3 => Self::UpLeft,
            4 => Self::Left,
            5 => Self::DownLeft,
            6 => Self::Down,
            7 => Self::DownRight,
            _ => Self::Down,
        }
    }

    pub(crate) fn as_vec(self) -> Vec2 {
        let d = std::f32::consts::FRAC_1_SQRT_2;
        match self {
            Self::Down => Vec2::new(0.0, -1.0),
            Self::DownLeft => Vec2::new(-d, -d),
            Self::Left => Vec2::new(-1.0, 0.0),
            Self::UpLeft => Vec2::new(-d, d),
            Self::Up => Vec2::new(0.0, 1.0),
            Self::UpRight => Vec2::new(d, d),
            Self::Right => Vec2::new(1.0, 0.0),
            Self::DownRight => Vec2::new(d, -d),
        }
    }

    const fn atlas_row(self) -> usize {
        match self {
            Self::Down => 0,
            Self::Left | Self::DownLeft | Self::UpLeft => 1,
            Self::Right | Self::DownRight | Self::UpRight => 2,
            Self::Up => 3,
        }
    }
}

#[derive(Debug, Clone)]
pub enum PlayerAction {
    Attack(Timer),
    Interact(Timer),
    Hurt(Timer),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeroClip {
    Idle,
    Walk,
    Run,
    Attack,
    Interact,
    Hurt,
}

impl HeroClip {
    pub const fn frame_range(self) -> (usize, usize) {
        match self {
            Self::Idle => (0, 4),
            Self::Walk => (4, 4),
            Self::Run => (8, 4),
            Self::Attack => (12, 3),
            Self::Interact => (15, 2),
            Self::Hurt => (17, 1),
        }
    }

    const fn frame_duration_secs(self) -> f32 {
        match self {
            Self::Idle => 0.22,
            Self::Walk => 0.11,
            Self::Run => 0.07,
            Self::Attack => 0.08,
            Self::Interact => 0.18,
            Self::Hurt => 0.22,
        }
    }
}

#[derive(Component, Debug)]
pub struct Player {
    pub health: Health,
    pub name: Name,
    pub status: PlayerStatus,
    pub direction: Direction,
    pub action: Option<PlayerAction>,
}

impl Player {
    pub(crate) fn new(level: &GameLevel) -> Self {
        Self {
            health: match level {
                GameLevel::Ron(_) => Health::Finite(100.0),
                GameLevel::Test => Health::Infinite,
            },
            name: Name(String::from(HERO_NAME)),
            status: PlayerStatus::Idle,
            direction: Direction::Down,
            action: None,
        }
    }

    pub fn trigger_attack_duration(&mut self, secs: f32) {
        self.action = Some(PlayerAction::Attack(Timer::from_seconds(
            secs.max(0.12),
            TimerMode::Once,
        )));
    }

    pub fn trigger_interact(&mut self) {
        self.action = Some(PlayerAction::Interact(Timer::from_seconds(
            0.36,
            TimerMode::Once,
        )));
    }

    pub fn trigger_hurt(&mut self) {
        self.action = Some(PlayerAction::Hurt(Timer::from_seconds(
            0.22,
            TimerMode::Once,
        )));
    }

    pub fn active_clip(&self) -> HeroClip {
        match &self.action {
            Some(PlayerAction::Attack(_)) => HeroClip::Attack,
            Some(PlayerAction::Interact(_)) => HeroClip::Interact,
            Some(PlayerAction::Hurt(_)) => HeroClip::Hurt,
            None => match self.status {
                PlayerStatus::Idle => HeroClip::Idle,
                PlayerStatus::Walking => HeroClip::Walk,
                PlayerStatus::Running => HeroClip::Run,
            },
        }
    }
}

#[derive(Component)]
pub(crate) struct AnimationTimer(Timer);

#[derive(Component, Clone, Copy, Debug)]
pub struct ClothingLayerSprite(pub ClothingSlot);

#[derive(Resource)]
pub struct HeroVisualAssets {
    pub base_sheet: Handle<Image>,
    pub atlas_layout: Handle<TextureAtlasLayout>,
    pub clothing_sheets: HashMap<ItemId, Handle<Image>>,
}

fn sync_equipment_assets(
    asset_server: Res<AssetServer>,
    registry: Res<ItemRegistry>,
    visuals: Option<ResMut<HeroVisualAssets>>,
    attack_assets: Option<ResMut<attack::AttackAssets>>,
    mut last_generation: Local<Option<u64>>,
) {
    if *last_generation == Some(registry.generation()) {
        return;
    }
    *last_generation = Some(registry.generation());
    if let Some(mut visuals) = visuals {
        for id in registry.all_ids() {
            if let Some(sheet) = registry.get(id).and_then(|def| def.sheet_path()) {
                visuals
                    .clothing_sheets
                    .insert(id.clone(), asset_server.load(sheet.to_string()));
            }
        }
    }
    if let Some(mut attack_assets) = attack_assets {
        for id in registry.all_ids() {
            if registry.hand_def(id).is_some() {
                let path = registry.icon_path(id);
                if !path.is_empty() {
                    attack_assets
                        .weapon_sprites
                        .insert(id.clone(), asset_server.load(path.to_string()));
                }
            }
        }
    }
}

#[derive(Component)]
struct HealthUi;

fn update_health_ui(player: Query<&Player>, mut labels: Query<&mut Text, With<HealthUi>>) {
    if let Ok(player) = player.single() {
        let label = match player.health {
            Health::Finite(health) => format!("{} — Health: {health:.0}", player.name.0),
            Health::Infinite => format!("{} — Health: Infinite", player.name.0),
        };
        for mut text in &mut labels {
            if text.0 != label {
                text.0.clone_from(&label);
            }
        }
    }
}

pub(crate) fn player_animations(
    time: Res<Time>,
    mut query: Query<(&mut Player, &mut AnimationTimer, &mut Sprite)>,
) {
    let cols = HERO_ATLAS_COLUMNS as usize;
    for (mut player, mut timer, mut sprite) in &mut query {
        let Some(atlas) = &mut sprite.texture_atlas else {
            continue;
        };
        let row_base = player.direction.atlas_row() * cols;

        if let Some(action) = &mut player.action {
            let (clip, finished, fraction) = match action {
                PlayerAction::Attack(t) => {
                    let done = t.tick(time.delta()).just_finished();
                    (HeroClip::Attack, done, t.fraction())
                }
                PlayerAction::Interact(t) => {
                    let done = t.tick(time.delta()).just_finished();
                    (HeroClip::Interact, done, t.fraction())
                }
                PlayerAction::Hurt(t) => {
                    let done = t.tick(time.delta()).just_finished();
                    (HeroClip::Hurt, done, t.fraction())
                }
            };
            let (start, len) = clip.frame_range();
            let offset = ((fraction * len as f32) as usize).min(len - 1);
            atlas.index = row_base + start + offset;
            if finished {
                player.action = None;
                let (loco_start, _) = player.active_clip().frame_range();
                atlas.index = row_base + loco_start;
                timer.0.reset();
            }
            continue;
        }

        let clip = player.active_clip();
        let (start, len) = clip.frame_range();
        let desired_duration = Duration::from_secs_f32(clip.frame_duration_secs());
        if timer.0.duration() != desired_duration {
            timer.0.set_duration(desired_duration);
        }

        let slice_start = row_base + start;
        let slice_end = slice_start + len;
        if atlas.index < slice_start || atlas.index >= slice_end {
            atlas.index = slice_start;
            timer.0.reset();
            continue;
        }

        timer.0.tick(time.delta());
        if timer.0.just_finished() {
            let next_offset = (atlas.index - slice_start + 1) % len;
            atlas.index = slice_start + next_offset;
        }
    }
}

pub(crate) fn sync_clothing_layers(
    visual_assets: Option<Res<HeroVisualAssets>>,
    players: Query<(&Sprite, &Inventory), (With<Player>, Without<ClothingLayerSprite>)>,
    mut layers: Query<(&ClothingLayerSprite, &mut Sprite, &mut Visibility), Without<Player>>,
) {
    let Ok((player_sprite, inventory)) = players.single() else {
        return;
    };
    let frame_index = player_sprite
        .texture_atlas
        .as_ref()
        .map_or(0, |atlas| atlas.index);

    for (layer, mut sprite, mut visibility) in &mut layers {
        if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = frame_index;
        }
        match inventory.equipped_clothing.get(layer.0) {
            Some(item) => {
                *visibility = Visibility::Inherited;
                if let Some(assets) = &visual_assets {
                    if let Some(handle) = assets.clothing_sheets.get(&item) {
                        if sprite.image != *handle {
                            sprite.image = handle.clone();
                        }
                    }
                }
            }
            None => {
                *visibility = Visibility::Hidden;
            }
        }
    }
}

fn camera_zoom(
    mut wheel: MessageReader<MouseWheel>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut projections: Query<&mut Projection, With<Camera2d>>,
) {
    let mut delta = 0.0_f32;
    for ev in wheel.read() {
        delta -= ev.y * 0.08;
    }
    if keyboard.pressed(KeyCode::BracketLeft) {
        delta += 0.02;
    }
    if keyboard.pressed(KeyCode::BracketRight) {
        delta -= 0.02;
    }
    if delta == 0.0 {
        return;
    }
    for mut proj in &mut projections {
        if let Projection::Orthographic(ortho) = &mut *proj {
            ortho.scale = (ortho.scale + delta).clamp(0.55, 1.35);
        }
    }
}

fn follow_player(
    player: Query<&Transform, With<Player>>,
    walkability: Option<Res<LevelWalkability>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut camera: Query<(&mut Transform, Option<&Projection>), (With<Camera2d>, Without<Player>)>,
) {
    let (Ok(player), Ok((mut camera, projection))) = (player.single(), camera.single_mut()) else {
        return;
    };
    let mut target_x = player.translation.x;
    let mut target_y = player.translation.y;

    if let (Some(map), Ok(window)) = (walkability, windows.single()) {
        let scale = projection
            .and_then(|p| match p {
                Projection::Orthographic(o) => Some(o.scale),
                _ => None,
            })
            .unwrap_or(1.0);
        let half_view = Vec2::new(window.width() * 0.5 * scale, window.height() * 0.5 * scale);
        let bounds = map.world_bounds() * 0.5;
        if bounds.x > half_view.x {
            let max_x = bounds.x - half_view.x;
            target_x = target_x.clamp(-max_x, max_x);
        } else {
            target_x = 0.0;
        }
        if bounds.y > half_view.y {
            let max_y = bounds.y - half_view.y;
            target_y = target_y.clamp(-max_y, max_y);
        } else {
            target_y = 0.0;
        }
    }

    camera.translation.x = target_x;
    camera.translation.y = target_y;
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut texture_atlases: ResMut<Assets<TextureAtlasLayout>>,
    level: Res<GameLevel>,
    registry: Res<ItemRegistry>,
) {
    let base_sheet = asset_server.load("player/spritesheet.png");
    let mut weapon_sprites = HashMap::new();
    let mut clothing_sheets = HashMap::new();
    for id in registry.all_ids() {
        if registry.hand_def(id).is_some() {
            let path = registry.icon_path(id);
            if !path.is_empty() {
                weapon_sprites.insert(id.clone(), asset_server.load(path.to_string()));
            }
        }
        if let Some(sheet) = registry.get(id).and_then(|def| def.sheet_path()) {
            clothing_sheets.insert(id.clone(), asset_server.load(sheet.to_string()));
        }
    }
    commands.insert_resource(attack::AttackAssets { weapon_sprites });

    let atlas_layout = texture_atlases.add(TextureAtlasLayout::from_grid(
        UVec2::splat(HERO_FRAME_SIZE),
        HERO_ATLAS_COLUMNS,
        HERO_ATLAS_ROWS,
        None,
        None,
    ));

    let player = Player::new(&level);
    let inventory = Inventory::starter(&level, &registry);

    let player_entity = commands
        .spawn((
            Sprite {
                custom_size: Some(Vec2::splat(72.0)),
                ..Sprite::from_atlas_image(
                    base_sheet.clone(),
                    TextureAtlas {
                        layout: atlas_layout.clone(),
                        index: 0,
                    },
                )
            },
            Transform::from_xyz(0.0, 0.0, 2.0),
            YSorted { foot_offset: 32.0 },
            player,
            CombatState::default(),
            inventory.clone(),
            AnimationTimer(Timer::from_seconds(
                HeroClip::Idle.frame_duration_secs(),
                TimerMode::Repeating,
            )),
        ))
        .id();

    for slot in ClothingSlot::ALL {
        let equipped = inventory.equipped_clothing.get(slot);
        let initial_image = equipped
            .as_ref()
            .and_then(|item| clothing_sheets.get(item).cloned())
            .unwrap_or_default();
        let visibility = if equipped.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        commands.spawn((
            ChildOf(player_entity),
            ClothingLayerSprite(slot),
            Sprite {
                custom_size: Some(Vec2::splat(72.0)),
                ..Sprite::from_atlas_image(
                    initial_image,
                    TextureAtlas {
                        layout: atlas_layout.clone(),
                        index: 0,
                    },
                )
            },
            Transform::from_xyz(0.0, 0.0, slot.z_offset()),
            visibility,
        ));
    }

    commands.insert_resource(HeroVisualAssets {
        base_sheet,
        atlas_layout,
        clothing_sheets,
    });

    commands.spawn((
        HealthUi,
        Text::new(""),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            left: px(12),
            padding: UiRect::all(px(8)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BorderColor::all(Color::srgba(0.62, 0.78, 0.94, 0.5)),
        BackgroundColor(Color::srgba(0.06, 0.08, 0.14, 0.82)),
    ));
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CursorWorldPos>()
            .init_resource::<HoveredEnemy>()
            .add_systems(Startup, (setup, attack::setup_combat_visuals))
            .add_systems(
                Update,
                (
                    move_player,
                    update_cursor_world_pos,
                    handle_parry_and_bow,
                    attack,
                    update_projectiles,
                    camera_zoom,
                    follow_player,
                    update_target_reticle,
                    player_animations,
                    sync_equipment_assets,
                    sync_clothing_layers,
                )
                    .chain(),
            )
            .add_systems(Update, attack::expire_effects.after(attack))
            .add_systems(PostUpdate, update_health_ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player() -> Player {
        Player::new(&GameLevel::Ron("levels/intro.ron".into()))
    }

    #[test]
    fn hero_is_named_cassian_and_setup_selects_health_for_each_level() {
        use bevy::asset::{AssetApp, AssetPlugin};

        for (level, expected, label) in [
            (
                GameLevel::Ron("levels/intro.ron".into()),
                Health::Finite(90.0),
                "Cassian — Health: 90",
            ),
            (
                GameLevel::Test,
                Health::Infinite,
                "Cassian — Health: Infinite",
            ),
        ] {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_asset::<Image>()
                .init_asset::<TextureAtlasLayout>()
                .insert_resource(level)
                .insert_resource(ItemRegistry::load_default())
                .add_systems(Startup, setup)
                .add_systems(PostUpdate, update_health_ui);
            app.update();

            {
                let world = app.world_mut();
                let mut query = world.query::<&mut Player>();
                let mut player = query.single_mut(world).unwrap();
                assert_eq!(player.name.0, "Cassian");
                player.health.damage(10.0);
                assert_eq!(player.health, expected);
            }
            app.update();
            let world = app.world_mut();
            let mut labels = world.query_filtered::<&Text, With<HealthUi>>();
            assert_eq!(labels.single(world).unwrap().0, label);
        }
    }

    #[test]
    fn setup_spawns_seven_clothing_layers_in_ascending_z_order_and_syncs() {
        use bevy::asset::{AssetApp, AssetPlugin};

        let reg = ItemRegistry::load_default();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .insert_resource(GameLevel::Test)
            .insert_resource(reg.clone())
            .add_systems(Startup, setup)
            .add_systems(Update, (player_animations, sync_clothing_layers).chain());
        app.update();

        let world = app.world_mut();
        let mut layer_q = world.query::<(&ClothingLayerSprite, &Transform, &Visibility, &Sprite)>();
        let mut layers: Vec<_> = layer_q
            .iter(world)
            .map(|(slot, transform, vis, sprite)| {
                (
                    slot.0,
                    transform.translation.z,
                    *vis,
                    sprite.texture_atlas.as_ref().unwrap().index,
                )
            })
            .collect();
        layers.sort_by_key(|(slot, _, _, _)| *slot);
        assert_eq!(layers.len(), 7);
        for pair in layers.windows(2) {
            assert!(pair[0].1 < pair[1].1);
        }

        let vis_for = |target: ClothingSlot| {
            layers.iter().find(|(s, _, _, _)| *s == target).unwrap().2
        };
        assert_eq!(vis_for(ClothingSlot::Trousers), Visibility::Inherited);
        assert_eq!(vis_for(ClothingSlot::Shoes), Visibility::Inherited);
        assert_eq!(vis_for(ClothingSlot::BaseLayer), Visibility::Inherited);
        assert_eq!(vis_for(ClothingSlot::MidLayer), Visibility::Hidden);
        assert_eq!(vis_for(ClothingSlot::OuterLayer), Visibility::Hidden);
        assert_eq!(vis_for(ClothingSlot::Gloves), Visibility::Hidden);
        assert_eq!(vis_for(ClothingSlot::Helmet), Visibility::Hidden);

        {
            let mut pq = world.query::<(&mut Player, &mut Inventory)>();
            let (mut player, mut inv) = pq.single_mut(world).unwrap();
            player.direction = Direction::Left;
            player.status = PlayerStatus::Running;
            inv.loot_items(
                &[
                    ItemId::new("crimson_bearcloak"),
                    ItemId::new("iron_gauntlets"),
                ],
                &reg,
            );
        }
        app.update();

        let world = app.world_mut();
        let mut p_sprite_q = world.query_filtered::<&Sprite, With<Player>>();
        let expected_index = p_sprite_q
            .single(world)
            .unwrap()
            .texture_atlas
            .as_ref()
            .unwrap()
            .index;
        assert_eq!(expected_index, 18 + 8);

        let mut layer_q = world.query::<(&ClothingLayerSprite, &Visibility, &Sprite)>();
        for (layer, vis, sprite) in layer_q.iter(world) {
            assert_eq!(sprite.texture_atlas.as_ref().unwrap().index, expected_index);
            if matches!(
                layer.0,
                ClothingSlot::OuterLayer | ClothingSlot::Gloves
            ) {
                assert_eq!(*vis, Visibility::Inherited);
            }
        }
    }

    #[test]
    fn movement_uses_wasd_and_shift() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, movement::move_player);
        let entity = app.world_mut().spawn((player(), Transform::default())).id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        assert_eq!(
            app.world().get::<Transform>(entity).unwrap().translation.y,
            8.0
        );
        assert_eq!(
            app.world().get::<Player>(entity).unwrap().status,
            PlayerStatus::Walking
        );
        assert!(matches!(
            app.world().get::<Player>(entity).unwrap().direction,
            Direction::Up
        ));

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        app.update();
        assert_eq!(
            app.world().get::<Transform>(entity).unwrap().translation.y,
            24.0
        );
        assert_eq!(
            app.world().get::<Player>(entity).unwrap().status,
            PlayerStatus::Running
        );

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyW);
        app.update();
        assert_eq!(
            app.world().get::<Player>(entity).unwrap().status,
            PlayerStatus::Idle
        );
    }

    #[test]
    fn camera_follows_player_after_movement_and_preserves_depth() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, (movement::move_player, follow_player).chain());
        app.world_mut()
            .spawn((player(), Transform::from_xyz(10.0, -20.0, 2.0)));
        let camera = app
            .world_mut()
            .spawn((Camera2d, Transform::from_xyz(0.0, 0.0, 1000.0)))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyD);
        app.update();
        assert_eq!(
            app.world().get::<Transform>(camera).unwrap().translation,
            Vec3::new(18.0, -20.0, 1000.0)
        );

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        let d = 8.0 * std::f32::consts::FRAC_1_SQRT_2;
        let cam = app.world().get::<Transform>(camera).unwrap().translation;
        assert!((cam.x - (18.0 + d)).abs() < 1e-3);
        assert!((cam.y - (-20.0 + d)).abs() < 1e-3);
        assert_eq!(cam.z, 1000.0);
    }

    #[test]
    fn eight_direction_movement_normalizes_diagonals_and_slides_along_angled_edges() {
        for dir in [
            Direction::Down,
            Direction::DownLeft,
            Direction::Left,
            Direction::UpLeft,
            Direction::Up,
            Direction::UpRight,
            Direction::Right,
            Direction::DownRight,
        ] {
            let v = dir.as_vec();
            assert!((v.length() - 1.0).abs() < 1e-4);
            assert_eq!(Direction::from_vec(v), dir);
        }

        let w = 200u32;
        let h = 200u32;
        let mut walkable = vec![false; (w * h) as usize];
        for ty in 0..h {
            for tx in 0..w {
                let wx = tx as f32 - 100.0;
                let wy = ty as f32 - 100.0;
                walkable[(ty * w + tx) as usize] = wx + wy <= 32.0;
            }
        }
        let map = LevelWalkability {
            width: w,
            height: h,
            tile_w: 1.0,
            tile_h: 1.0,
            walkable,
        };

        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(map)
            .add_systems(Update, movement::move_player);
        let entity = app
            .world_mut()
            .spawn((player(), Transform::from_xyz(0.0, 0.0, 2.0)))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyD);
        app.update();
        let p = app.world().get::<Player>(entity).unwrap();
        assert_eq!(p.direction, Direction::UpRight);
        let t = app.world().get::<Transform>(entity).unwrap().translation;
        let dist = t.truncate().length();
        assert!((dist - 8.0).abs() < 1e-2, "diagonal speed should match cardinal 8.0, got {dist}");

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyW);
        let before = t.truncate();
        for _ in 0..4 {
            app.update();
        }
        let after = app.world().get::<Transform>(entity).unwrap().translation.truncate();
        assert!(
            after.distance(before) > 1.0,
            "expected player to glide along diagonal shore (before={before}, after={after})"
        );
        assert!(app
            .world()
            .resource::<LevelWalkability>()
            .is_footprint_walkable(after));
    }

    #[test]
    fn animation_handles_all_six_clips_and_directions() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_systems(Update, player_animations);
        let mut p = player();
        p.direction = Direction::Left;
        let entity = app
            .world_mut()
            .spawn((
                p,
                AnimationTimer(Timer::from_seconds(0.22, TimerMode::Repeating)),
                Sprite::from_atlas_image(Handle::default(), TextureAtlas::default()),
            ))
            .id();

        let atlas_idx = |app: &App| {
            app.world()
                .get::<Sprite>(entity)
                .unwrap()
                .texture_atlas
                .as_ref()
                .unwrap()
                .index
        };

        app.update();
        assert_eq!(atlas_idx(&app), 18);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(230));
        app.update();
        assert_eq!(atlas_idx(&app), 19);

        app.world_mut().get_mut::<Player>(entity).unwrap().status = PlayerStatus::Walking;
        app.update();
        assert_eq!(atlas_idx(&app), 22);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(120));
        app.update();
        assert_eq!(atlas_idx(&app), 23);

        app.world_mut().get_mut::<Player>(entity).unwrap().status = PlayerStatus::Running;
        app.update();
        assert_eq!(atlas_idx(&app), 26);

        app.world_mut()
            .get_mut::<Player>(entity)
            .unwrap()
            .trigger_attack_duration(0.24);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(10));
        app.update();
        assert_eq!(atlas_idx(&app), 18 + 12);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(120));
        app.update();
        assert_eq!(atlas_idx(&app), 18 + 13);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(200));
        app.update();
        assert!(app.world().get::<Player>(entity).unwrap().action.is_none());
        assert_eq!(atlas_idx(&app), 26);

        app.world_mut()
            .get_mut::<Player>(entity)
            .unwrap()
            .trigger_interact();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(10));
        app.update();
        assert_eq!(atlas_idx(&app), 18 + 15);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(250));
        app.update();
        assert_eq!(atlas_idx(&app), 18 + 16);

        app.world_mut()
            .get_mut::<Player>(entity)
            .unwrap()
            .trigger_hurt();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(10));
        app.update();
        assert_eq!(atlas_idx(&app), 18 + 17);
    }
}
