mod attack;
mod movement;

use std::collections::HashMap;
use std::time::Duration;

use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::inventory::{
    BodyRegion, ClothingSlot, HandSlot, Inventory, InventoryUiState, ItemIcons, ItemId,
    ItemRegistry,
};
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
pub const HERO_ATLAS_ROWS: u32 = 8;
pub const HERO_FRAME_SIZE: u32 = 256;
/// World-space size of Cassian's 256px sprite frame, giving a visible body
/// height of roughly 189 world units so the hero reads larger than NPCs and
/// matches the painted scene props.
pub const PLAYER_SPRITE_SIZE: f32 = 240.0;
/// World-space distance from Cassian's sprite center down to his feet.
pub const PLAYER_FOOT_OFFSET: f32 = PLAYER_SPRITE_SIZE * 4.0 / 9.0;
/// Scale for hand and combat visuals authored against the original 72px frame.
pub(crate) const PLAYER_ART_SCALE: f32 = PLAYER_SPRITE_SIZE / 72.0;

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
            Self::DownLeft => 1,
            Self::Left => 2,
            Self::UpLeft => 3,
            Self::Up => 4,
            Self::UpRight => 5,
            Self::Right => 6,
            Self::DownRight => 7,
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
            Self::Idle | Self::Hurt => 0.22,
            Self::Walk => 0.11,
            Self::Run => 0.07,
            Self::Attack => 0.08,
            Self::Interact => 0.18,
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
        self.action =
            Some(PlayerAction::Attack(Timer::from_seconds(secs.max(0.12), TimerMode::Once)));
    }

    pub fn trigger_interact(&mut self) {
        self.action = Some(PlayerAction::Interact(Timer::from_seconds(0.36, TimerMode::Once)));
    }

    pub fn trigger_hurt(&mut self) {
        self.action = Some(PlayerAction::Hurt(Timer::from_seconds(0.22, TimerMode::Once)));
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

#[derive(Component, Clone, Copy, Debug)]
pub struct HandLayerSprite(pub HandSlot);

#[derive(Resource)]
pub struct HeroVisualAssets {
    pub base_sheet: Handle<Image>,
    pub atlas_layout: Handle<TextureAtlasLayout>,
    pub clothing_sheets: HashMap<ItemId, Handle<Image>>,
    pub body_region_masks: HashMap<BodyRegion, Handle<Image>>,
    pub masked_base_sheets: HashMap<u8, Handle<Image>>,
}

impl HeroVisualAssets {
    pub(crate) fn base_sheet_for(&self, hidden_bits: u8) -> Handle<Image> {
        if hidden_bits == 0 {
            self.base_sheet.clone()
        } else {
            self.masked_base_sheets
                .get(&hidden_bits)
                .cloned()
                .unwrap_or_else(|| self.base_sheet.clone())
        }
    }
}

/// Bitmask of base body regions hidden by the currently equipped clothing.
pub(crate) fn hidden_region_bits(inventory: &Inventory, registry: &ItemRegistry) -> u8 {
    let mut bits = 0_u8;
    for (_, item) in inventory.equipped_clothing.iter() {
        if let Some(item) = item {
            for region in registry.hides(&item) {
                bits |= region.bit();
            }
        }
    }
    bits
}

/// Zeroes RGBA pixels on the base sheet covered by any active body-region mask.
fn apply_hidden_regions(base_data: &mut [u8], masks: &[(BodyRegion, Vec<u8>)], hidden_bits: u8) {
    let pixels = base_data.len() / 4;
    let mut hidden = vec![false; pixels];
    for (region, mask) in masks {
        if hidden_bits & region.bit() == 0 {
            continue;
        }
        let mask_pixels = (mask.len() / 4).min(pixels);
        for (i, flag) in hidden.iter_mut().enumerate().take(mask_pixels) {
            if mask[i * 4 + 3] > 127 {
                *flag = true;
            }
        }
    }
    for (i, is_hidden) in hidden.iter().enumerate() {
        if *is_hidden {
            base_data[i * 4..i * 4 + 4].fill(0);
        }
    }
}

fn sync_hero_base_sheet(
    mut images: ResMut<Assets<Image>>,
    visuals: Option<ResMut<HeroVisualAssets>>,
    registry: Res<ItemRegistry>,
    mut players: Query<(&Inventory, &mut Sprite), With<Player>>,
) {
    let Some(mut visuals) = visuals else {
        return;
    };
    let Ok((inventory, mut player_sprite)) = players.single_mut() else {
        return;
    };
    let bits = hidden_region_bits(inventory, &registry);
    if bits == 0 {
        let base = visuals.base_sheet.clone();
        if player_sprite.image != base {
            player_sprite.image = base;
        }
        return;
    }
    if let Some(handle) = visuals.masked_base_sheets.get(&bits).cloned() {
        if player_sprite.image != handle {
            player_sprite.image = handle;
        }
        return;
    }
    let base_handle = visuals.base_sheet.clone();
    let Some(base_img) = images.get(&base_handle).cloned() else {
        return;
    };
    let Some(mut base_data) = base_img.data.clone() else {
        return;
    };
    let mut masks: Vec<(BodyRegion, Vec<u8>)> = Vec::new();
    for region in BodyRegion::ALL {
        if bits & region.bit() == 0 {
            continue;
        }
        let Some(handle) = visuals.body_region_masks.get(&region).cloned() else {
            return;
        };
        let Some(mask_img) = images.get(&handle) else {
            return;
        };
        if mask_img.width() != base_img.width()
            || mask_img.height() != base_img.height()
            || mask_img.data.as_ref().is_none_or(|data| data.len() != base_data.len())
        {
            return;
        }
        if let Some(mask_data) = mask_img.data.clone() {
            masks.push((region, mask_data));
        }
    }
    apply_hidden_regions(&mut base_data, &masks, bits);
    let mut masked = base_img;
    masked.data = Some(base_data);
    let handle = images.add(masked);
    visuals.masked_base_sheets.insert(bits, handle.clone());
    if player_sprite.image != handle {
        player_sprite.image = handle;
    }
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
                visuals.clothing_sheets.insert(id.clone(), asset_server.load(sheet.to_string()));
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
                },
                PlayerAction::Interact(t) => {
                    let done = t.tick(time.delta()).just_finished();
                    (HeroClip::Interact, done, t.fraction())
                },
                PlayerAction::Hurt(t) => {
                    let done = t.tick(time.delta()).just_finished();
                    (HeroClip::Hurt, done, t.fraction())
                },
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
    let frame_index = player_sprite.texture_atlas.as_ref().map_or(0, |atlas| atlas.index);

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
            },
            None => {
                *visibility = Visibility::Hidden;
            },
        }
    }
}

fn hand_pose_for_direction(
    slot: HandSlot,
    direction: Direction,
    is_bow: bool,
    is_shield: bool,
) -> (Vec3, f32, bool) {
    match slot {
        HandSlot::MainHand if is_bow => {
            let v = direction.as_vec();
            let behind =
                matches!(direction, Direction::Up | Direction::UpLeft | Direction::UpRight);
            let z = if behind { -0.02 } else { 0.10 };
            let angle = v.y.atan2(v.x) - 0.15;
            (Vec3::new(v.x * 13.0, v.y * 9.0 - 1.0, z), angle, false)
        },
        HandSlot::MainHand => match direction {
            Direction::Down => (Vec3::new(-15.0, -5.0, 0.09), -0.35, false),
            Direction::DownLeft => (Vec3::new(-16.0, -3.0, 0.09), 0.30, true),
            Direction::Left => (Vec3::new(-17.0, -1.0, 0.08), 0.55, true),
            Direction::UpLeft => (Vec3::new(-14.0, 2.0, -0.02), 0.75, true),
            Direction::Up => (Vec3::new(14.0, 2.0, -0.02), -0.35, false),
            Direction::UpRight => (Vec3::new(15.0, 1.0, -0.02), -0.65, false),
            Direction::Right => (Vec3::new(16.0, -2.0, 0.08), -0.45, false),
            Direction::DownRight => (Vec3::new(15.0, -5.0, 0.09), -0.25, false),
        },
        HandSlot::OffHand if is_shield => match direction {
            Direction::Down => (Vec3::new(14.0, -4.0, 0.10), 0.0, false),
            Direction::DownLeft => (Vec3::new(10.0, -4.0, 0.10), 0.0, false),
            Direction::Left => (Vec3::new(2.0, -2.0, -0.03), 0.0, false),
            Direction::UpLeft => (Vec3::new(-10.0, 0.0, -0.03), 0.0, true),
            Direction::Up => (Vec3::new(-14.0, 1.0, -0.03), 0.0, true),
            Direction::UpRight => (Vec3::new(-11.0, -1.0, -0.03), 0.0, true),
            Direction::Right => (Vec3::new(-3.0, -2.0, 0.10), 0.0, false),
            Direction::DownRight => (Vec3::new(9.0, -4.0, 0.10), 0.0, false),
        },
        HandSlot::OffHand => match direction {
            Direction::Down => (Vec3::new(15.0, -5.0, 0.09), 0.0, false),
            Direction::DownLeft => (Vec3::new(11.0, -4.0, 0.09), 0.0, false),
            Direction::Left => (Vec3::new(5.0, -2.0, -0.03), 0.0, false),
            Direction::UpLeft => (Vec3::new(-11.0, 0.0, -0.03), 0.0, true),
            Direction::Up => (Vec3::new(-15.0, 1.0, -0.03), 0.0, true),
            Direction::UpRight => (Vec3::new(-12.0, -1.0, -0.03), 0.0, true),
            Direction::Right => (Vec3::new(-2.0, -2.0, 0.09), 0.0, false),
            Direction::DownRight => (Vec3::new(10.0, -4.0, 0.09), 0.0, false),
        },
    }
}

pub(crate) fn sync_hand_layers(
    attack_assets: Option<Res<attack::AttackAssets>>,
    item_icons: Option<Res<ItemIcons>>,
    registry: Res<ItemRegistry>,
    players: Query<(&Player, &Sprite, &Inventory), (With<Player>, Without<HandLayerSprite>)>,
    mut layers: Query<
        (&HandLayerSprite, &mut Sprite, &mut Transform, &mut Visibility),
        Without<Player>,
    >,
) {
    let Ok((player, player_sprite, inventory)) = players.single() else {
        return;
    };
    let col =
        player_sprite.texture_atlas.as_ref().map_or(0, |a| a.index % HERO_ATLAS_COLUMNS as usize);
    let phase = (col as f32) * std::f32::consts::FRAC_PI_2;
    let bob_y = match (&player.action, player.status) {
        (Some(PlayerAction::Attack(_)), _) => 2.0,
        (Some(PlayerAction::Interact(_)), _) => 1.5,
        (Some(PlayerAction::Hurt(_)), _) => -2.0,
        (None, PlayerStatus::Idle) => phase.sin() * 0.8,
        (None, PlayerStatus::Walking) => phase.sin().abs() * 1.6 - 0.6,
        (None, PlayerStatus::Running) => phase.sin().abs() * 2.4 - 0.9,
    };
    let swing_rot = match &player.action {
        Some(PlayerAction::Attack(timer)) => {
            let f = timer.fraction();
            (f - 0.35) * -1.4
        },
        _ => 0.0,
    };

    for (layer, mut sprite, mut transform, mut visibility) in &mut layers {
        let item = match layer.0 {
            HandSlot::MainHand => inventory.equipped_hands.main_hand.as_ref(),
            HandSlot::OffHand => inventory.equipped_hands.off_hand.as_ref(),
        };
        let Some(item_id) = item else {
            *visibility = Visibility::Hidden;
            continue;
        };

        let is_bow = registry.is_bow(item_id);
        let is_shield = registry.is_shield(item_id);
        let is_two_handed =
            registry.handedness(item_id) == Some(crate::inventory::Handedness::TwoHanded);
        let is_lantern = registry
            .get(item_id)
            .and_then(crate::inventory::ItemDefinition::role)
            .is_some_and(|r| r == crate::inventory::ItemRole::Lantern);

        let (mut pos, mut rot, flip_x) =
            hand_pose_for_direction(layer.0, player.direction, is_bow, is_shield);
        pos.x *= PLAYER_ART_SCALE;
        pos.y *= PLAYER_ART_SCALE;
        pos.y += bob_y * PLAYER_ART_SCALE;
        if layer.0 == HandSlot::MainHand {
            rot += swing_rot * if flip_x { -1.0 } else { 1.0 };
            if matches!(player.action, Some(PlayerAction::Attack(_))) {
                let d = player.direction.as_vec();
                pos.x += d.x * 7.0 * PLAYER_ART_SCALE;
                pos.y += d.y * 5.0 * PLAYER_ART_SCALE;
            }
        }
        if matches!(player.status, PlayerStatus::Walking | PlayerStatus::Running) {
            let swing_x = phase.cos()
                * if layer.0 == HandSlot::MainHand { 1.4 } else { -1.2 }
                * PLAYER_ART_SCALE;
            pos.x += swing_x;
        }

        let base_size = if is_shield {
            38.0
        } else if is_lantern {
            28.0
        } else if is_bow {
            44.0
        } else if is_two_handed {
            48.0
        } else {
            36.0
        };
        let size = base_size * PLAYER_ART_SCALE;

        if let Some(handle) = attack_assets
            .as_ref()
            .and_then(|a| a.weapon_sprites.get(item_id))
            .or_else(|| item_icons.as_ref().and_then(|i| i.0.get(item_id)))
        {
            if sprite.image != *handle {
                sprite.image = handle.clone();
            }
        }
        sprite.custom_size = Some(Vec2::splat(size));
        sprite.flip_x = flip_x;
        transform.translation = pos;
        transform.rotation = Quat::from_rotation_z(rot);
        *visibility = Visibility::Inherited;
    }
}

fn camera_zoom(
    mut wheel: MessageReader<MouseWheel>,
    keyboard: Res<ButtonInput<KeyCode>>,
    ui_state: Option<Res<InventoryUiState>>,
    mut projections: Query<&mut Projection, With<Camera2d>>,
) {
    let zoom_blocked = ui_state.as_ref().is_some_and(|state| state.open);
    let mut delta = 0.0_f32;
    for ev in wheel.read() {
        if !zoom_blocked {
            delta -= ev.y * 0.08;
        }
    }
    if zoom_blocked {
        return;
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
    let body_region_masks: HashMap<BodyRegion, Handle<Image>> = BodyRegion::ALL
        .into_iter()
        .map(|region| (region, asset_server.load(region.mask_path())))
        .collect();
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
                custom_size: Some(Vec2::splat(PLAYER_SPRITE_SIZE)),
                ..Sprite::from_atlas_image(
                    base_sheet.clone(),
                    TextureAtlas { layout: atlas_layout.clone(), index: 0 },
                )
            },
            Transform::from_xyz(0.0, 0.0, 2.0),
            YSorted { foot_offset: PLAYER_FOOT_OFFSET },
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
        let visibility =
            if equipped.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        commands.spawn((
            ChildOf(player_entity),
            ClothingLayerSprite(slot),
            Sprite {
                custom_size: Some(Vec2::splat(PLAYER_SPRITE_SIZE)),
                ..Sprite::from_atlas_image(
                    initial_image,
                    TextureAtlas { layout: atlas_layout.clone(), index: 0 },
                )
            },
            Transform::from_xyz(0.0, 0.0, slot.z_offset()),
            visibility,
        ));
    }

    for slot in [HandSlot::MainHand, HandSlot::OffHand] {
        commands.spawn((
            ChildOf(player_entity),
            HandLayerSprite(slot),
            Sprite { custom_size: Some(Vec2::splat(36.0 * PLAYER_ART_SCALE)), ..default() },
            Transform::from_xyz(0.0, 0.0, 0.09),
            Visibility::Hidden,
        ));
    }

    commands.insert_resource(HeroVisualAssets {
        base_sheet,
        atlas_layout,
        clothing_sheets,
        body_region_masks,
        masked_base_sheets: HashMap::new(),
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
                    sync_hero_base_sheet,
                    sync_clothing_layers,
                    sync_hand_layers,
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
            (GameLevel::Test, Health::Infinite, "Cassian — Health: Infinite"),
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
        let slot_order: Vec<ClothingSlot> = layers.iter().map(|(s, ..)| *s).collect();
        assert_eq!(slot_order, ClothingSlot::ALL);

        let z_for =
            |target: ClothingSlot| layers.iter().find(|(s, _, _, _)| *s == target).unwrap().1;
        assert!(z_for(ClothingSlot::Gloves) < z_for(ClothingSlot::OuterLayer));
        assert!(z_for(ClothingSlot::OuterLayer) < z_for(ClothingSlot::Helmet));

        let vis_for =
            |target: ClothingSlot| layers.iter().find(|(s, _, _, _)| *s == target).unwrap().2;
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
                &[ItemId::new("crimson_bearcloak"), ItemId::new("iron_gauntlets")],
                &reg,
            );
        }
        app.update();

        let world = app.world_mut();
        let mut p_sprite_q = world.query_filtered::<&Sprite, With<Player>>();
        let expected_index =
            p_sprite_q.single(world).unwrap().texture_atlas.as_ref().unwrap().index;
        assert_eq!(expected_index, 2 * 18 + 8);

        let mut layer_q = world.query::<(&ClothingLayerSprite, &Visibility, &Sprite)>();
        for (layer, vis, sprite) in layer_q.iter(world) {
            assert_eq!(sprite.texture_atlas.as_ref().unwrap().index, expected_index);
            if matches!(layer.0, ClothingSlot::OuterLayer | ClothingSlot::Gloves) {
                assert_eq!(*vis, Visibility::Inherited);
            }
        }
    }

    #[test]
    fn movement_uses_wasd_and_shift() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>().add_systems(Update, move_player);
        let entity = app.world_mut().spawn((player(), Transform::default())).id();

        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
        app.update();
        assert_eq!(app.world().get::<Transform>(entity).unwrap().translation.y, 8.0);
        assert_eq!(app.world().get::<Player>(entity).unwrap().status, PlayerStatus::Walking);
        assert!(matches!(app.world().get::<Player>(entity).unwrap().direction, Direction::Up));

        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ShiftLeft);
        app.update();
        assert_eq!(app.world().get::<Transform>(entity).unwrap().translation.y, 24.0);
        assert_eq!(app.world().get::<Player>(entity).unwrap().status, PlayerStatus::Running);

        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::KeyW);
        app.update();
        assert_eq!(app.world().get::<Player>(entity).unwrap().status, PlayerStatus::Idle);
    }

    #[test]
    fn camera_follows_player_after_movement_and_preserves_depth() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, (move_player, follow_player).chain());
        app.world_mut().spawn((player(), Transform::from_xyz(10.0, -20.0, 2.0)));
        let camera = app.world_mut().spawn((Camera2d, Transform::from_xyz(0.0, 0.0, 1000.0))).id();

        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyD);
        app.update();
        assert_eq!(
            app.world().get::<Transform>(camera).unwrap().translation,
            Vec3::new(18.0, -20.0, 1000.0)
        );

        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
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
        let map = LevelWalkability { width: w, height: h, tile_w: 1.0, tile_h: 1.0, walkable };

        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(map)
            .add_systems(Update, move_player);
        let entity = app.world_mut().spawn((player(), Transform::from_xyz(0.0, 0.0, 2.0))).id();

        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyD);
        app.update();
        let p = app.world().get::<Player>(entity).unwrap();
        assert_eq!(p.direction, Direction::UpRight);
        let t = app.world().get::<Transform>(entity).unwrap().translation;
        let dist = t.truncate().length();
        assert!((dist - 8.0).abs() < 1e-2, "diagonal speed should match cardinal 8.0, got {dist}");

        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::KeyW);
        let before = t.truncate();
        for _ in 0..4 {
            app.update();
        }
        let after = app.world().get::<Transform>(entity).unwrap().translation.truncate();
        assert!(
            after.distance(before) > 1.0,
            "expected player to glide along diagonal shore (before={before}, after={after})"
        );
        assert!(app.world().resource::<LevelWalkability>().is_footprint_walkable(after));
    }

    #[test]
    fn animation_handles_all_six_clips_and_directions() {
        let mut app = App::new();
        app.init_resource::<Time>().add_systems(Update, player_animations);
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
            app.world().get::<Sprite>(entity).unwrap().texture_atlas.as_ref().unwrap().index
        };

        app.update();
        assert_eq!(atlas_idx(&app), 36);
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(230));
        app.update();
        assert_eq!(atlas_idx(&app), 37);

        app.world_mut().get_mut::<Player>(entity).unwrap().status = PlayerStatus::Walking;
        app.update();
        assert_eq!(atlas_idx(&app), 40);
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(120));
        app.update();
        assert_eq!(atlas_idx(&app), 41);

        app.world_mut().get_mut::<Player>(entity).unwrap().status = PlayerStatus::Running;
        app.update();
        assert_eq!(atlas_idx(&app), 44);

        app.world_mut().get_mut::<Player>(entity).unwrap().trigger_attack_duration(0.24);
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(10));
        app.update();
        assert_eq!(atlas_idx(&app), 36 + 12);
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(120));
        app.update();
        assert_eq!(atlas_idx(&app), 36 + 13);
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(200));
        app.update();
        assert!(app.world().get::<Player>(entity).unwrap().action.is_none());
        assert_eq!(atlas_idx(&app), 44);

        app.world_mut().get_mut::<Player>(entity).unwrap().trigger_interact();
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(10));
        app.update();
        assert_eq!(atlas_idx(&app), 36 + 15);
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(250));
        app.update();
        assert_eq!(atlas_idx(&app), 36 + 16);

        app.world_mut().get_mut::<Player>(entity).unwrap().trigger_hurt();
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(10));
        app.update();
        assert_eq!(atlas_idx(&app), 36 + 17);

        let all_dirs = [
            Direction::Down,
            Direction::DownLeft,
            Direction::Left,
            Direction::UpLeft,
            Direction::Up,
            Direction::UpRight,
            Direction::Right,
            Direction::DownRight,
        ];
        let mut rows: Vec<usize> = all_dirs.iter().map(|d| d.atlas_row()).collect();
        rows.sort_unstable();
        assert_eq!(rows, vec![0, 1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn hand_layers_show_equipped_weapons_and_hide_when_unarmed() {
        use bevy::asset::{AssetApp, AssetPlugin};

        let reg = ItemRegistry::load_default();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .insert_resource(GameLevel::Test)
            .insert_resource(reg.clone())
            .add_systems(Startup, setup)
            .add_systems(Update, (player_animations, sync_hand_layers).chain());
        app.update();

        let hand_state = |app: &mut App| -> (Visibility, Visibility, Vec3, Vec3) {
            let world = app.world_mut();
            let mut q = world.query::<(&HandLayerSprite, &Visibility, &Transform)>();
            let mut main = (Visibility::Hidden, Vec3::ZERO);
            let mut off = (Visibility::Hidden, Vec3::ZERO);
            for (slot, vis, t) in q.iter(world) {
                match slot.0 {
                    HandSlot::MainHand => main = (*vis, t.translation),
                    HandSlot::OffHand => off = (*vis, t.translation),
                }
            }
            (main.0, off.0, main.1, off.1)
        };

        // Unarmed Test level starts with both hands hidden.
        let (main_v, off_v, _, _) = hand_state(&mut app);
        assert_eq!(main_v, Visibility::Hidden);
        assert_eq!(off_v, Visibility::Hidden);

        // Equip sword + shield -> both visible, facing Down (weapon in front).
        {
            let world = app.world_mut();
            let mut pq = world.query::<(&mut Player, &mut Inventory)>();
            let (mut player, mut inv) = pq.single_mut(world).unwrap();
            player.direction = Direction::Down;
            inv.loot_items(&[ItemId::new("frostbrand"), ItemId::new("nordic_oak_shield")], &reg);
        }
        app.update();
        let (main_v, off_v, main_down, off_down) = hand_state(&mut app);
        assert_eq!(main_v, Visibility::Inherited);
        assert_eq!(off_v, Visibility::Inherited);
        assert!(main_down.z > 0.0);
        assert!(off_down.z > 0.0);

        // Rotating through all 8 directions updates offsets and puts hands behind when facing Up.
        let mut seen_main_positions = Vec::new();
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
            let world = app.world_mut();
            let mut pq = world.query::<&mut Player>();
            pq.single_mut(world).unwrap().direction = dir;
            app.update();
            let (_, _, mp, op) = hand_state(&mut app);
            if matches!(dir, Direction::Up | Direction::UpLeft | Direction::UpRight) {
                assert!(mp.z < 0.0, "main hand should render behind torso for {dir:?}");
                assert!(op.z < 0.0, "off hand should render behind torso for {dir:?}");
            }
            seen_main_positions.push((mp.x.round() as i32, mp.y.round() as i32));
        }
        seen_main_positions.sort_unstable();
        seen_main_positions.dedup();
        assert!(seen_main_positions.len() >= 6);

        // Loot and equip 2H claymore -> main hand shown, off-hand hidden.
        {
            let world = app.world_mut();
            let mut pq = world.query::<&mut Inventory>();
            let mut inv = pq.single_mut(world).unwrap();
            let claymore = ItemId::new("ember_claymore");
            inv.loot_items(std::slice::from_ref(&claymore), &reg);
            assert!(inv.toggle_equip(&claymore, &reg));
        }
        app.update();
        let (main_v, off_v, _, _) = hand_state(&mut app);
        assert_eq!(main_v, Visibility::Inherited);
        assert_eq!(off_v, Visibility::Hidden);
    }

    #[test]
    fn body_region_masks_hide_base_regions_from_equipped_clothing() {
        let reg = ItemRegistry::load_default();
        let mut inv = Inventory::starter(&GameLevel::Test, &reg);
        assert_eq!(hidden_region_bits(&inv, &reg), 0);

        let hood = ItemId::new("wolfpelt_hood");
        let gauntlets = ItemId::new("iron_gauntlets");
        inv.loot_items(&[hood.clone(), gauntlets], &reg);
        assert_eq!(
            hidden_region_bits(&inv, &reg),
            BodyRegion::Hair.bit() | BodyRegion::Hands.bit()
        );

        assert!(inv.toggle_equip(&hood, &reg));
        assert_eq!(hidden_region_bits(&inv, &reg), BodyRegion::Hands.bit());

        let mut base_data = vec![255_u8; 8];
        let mut hair_mask = vec![0_u8; 8];
        hair_mask[3] = 255;
        let masks = vec![(BodyRegion::Hair, hair_mask)];
        apply_hidden_regions(&mut base_data, &masks, BodyRegion::Hair.bit());
        assert_eq!(&base_data[0..4], &[0, 0, 0, 0]);
        assert_eq!(&base_data[4..8], &[255, 255, 255, 255]);
    }
}
