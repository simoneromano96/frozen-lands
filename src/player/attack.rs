use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::inventory::{HandItem, Inventory, InventoryUiState, WeaponStats};
use crate::quest::{ActiveDialog, QuestJournal};
use crate::world::Enemy;

use super::{Direction, Player};

pub const ENEMY_CURSOR_HIT_RADIUS: f32 = 42.0;
pub const PARRY_WINDOW_SECS: f32 = 0.35;
pub const SHIELD_PARRY_WINDOW_SECS: f32 = 0.45;
pub const PARRY_COOLDOWN_SECS: f32 = 0.75;
pub const BOW_FULL_DRAW_SECS: f32 = 0.55;
pub const PROJECTILE_HIT_RADIUS: f32 = 32.0;
pub const STAGGERED_DAMAGE_MUL: f64 = 1.5;

#[derive(Component)]
pub(crate) struct Attackable;

#[derive(Component, Default)]
pub(crate) struct TrainingDummy {
    pub hit_flash: Option<Timer>,
}

#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct CursorWorldPos(pub Option<Vec2>);

#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct HoveredEnemy(pub Option<Entity>);

#[derive(Component, Debug)]
pub struct CombatState {
    pub parry_timer: Option<Timer>,
    pub parry_cooldown: Timer,
    pub bow_drawing: bool,
    pub bow_charge: f32,
}

impl Default for CombatState {
    fn default() -> Self {
        let mut cooldown = Timer::from_seconds(PARRY_COOLDOWN_SECS, TimerMode::Once);
        cooldown.set_elapsed(cooldown.duration());
        Self {
            parry_timer: None,
            parry_cooldown: cooldown,
            bow_drawing: false,
            bow_charge: 0.0,
        }
    }
}

impl CombatState {
    pub fn is_parrying(&self) -> bool {
        self.parry_timer.as_ref().is_some_and(|t| !t.is_finished())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileKind {
    Arrow,
    FrostBolt,
    HearthSpark,
}

#[derive(Component, Debug)]
pub struct PlayerProjectile {
    #[allow(dead_code)]
    pub kind: ProjectileKind,
    pub velocity: Vec2,
    pub damage: f64,
    pub lifetime: Timer,
    pub chill_secs: f32,
    pub color: Color,
}

#[derive(Resource)]
pub(crate) struct AttackAssets {
    pub frostbrand: Handle<Image>,
    pub viking_bearded_axe: Handle<Image>,
    pub ember_claymore: Handle<Image>,
    pub nordic_hunting_bow: Handle<Image>,
}

#[derive(Component)]
pub(super) struct AttackEffect {
    timer: Timer,
    origin: Vec2,
    direction: Vec2,
    swing_arc: f32,
}

#[derive(Component)]
pub(super) struct ParryEffect {
    timer: Timer,
    direction: Vec2,
}

#[derive(Component)]
pub(super) struct HitSpark {
    timer: Timer,
    velocity: Vec2,
    color: Color,
}

#[derive(Component)]
pub(crate) struct TargetReticle;

#[derive(Component)]
pub(crate) struct BowChargeBar;

pub(crate) fn direction_from_vec(v: Vec2) -> Direction {
    if v.x.abs() >= v.y.abs() {
        if v.x >= 0.0 {
            Direction::Right
        } else {
            Direction::Left
        }
    } else if v.y >= 0.0 {
        Direction::Up
    } else {
        Direction::Down
    }
}

pub(crate) fn vec_from_direction(d: Direction) -> Vec2 {
    match d {
        Direction::Down => Vec2::NEG_Y,
        Direction::Left => Vec2::NEG_X,
        Direction::Right => Vec2::X,
        Direction::Up => Vec2::Y,
    }
}

pub(crate) fn spawn_hit_effect(commands: &mut Commands, position: Vec2, color: Color) {
    commands.spawn((
        Sprite::from_color(Color::srgba(1.0, 0.98, 0.82, 0.95), Vec2::splat(18.0)),
        Transform::from_xyz(position.x, position.y, 4.0),
        HitSpark {
            timer: Timer::from_seconds(0.18, TimerMode::Once),
            velocity: Vec2::ZERO,
            color: Color::srgba(1.0, 0.98, 0.82, 0.95),
        },
    ));

    for index in 0..8 {
        let angle = std::f32::consts::TAU * index as f32 / 8.0;
        commands.spawn((
            Sprite::from_color(color, Vec2::new(4.0, 11.0)),
            Transform::from_xyz(position.x, position.y, 4.0)
                .with_rotation(Quat::from_rotation_z(angle)),
            HitSpark {
                timer: Timer::from_seconds(0.24, TimerMode::Once),
                velocity: Vec2::from_angle(angle) * 75.0,
                color,
            },
        ));
    }
}

pub(crate) fn spawn_projectile(
    commands: &mut Commands,
    kind: ProjectileKind,
    origin: Vec2,
    direction: Vec2,
    speed: f32,
    damage: f64,
    chill_secs: f32,
    color: Color,
) {
    let dir = direction.normalize_or(Vec2::X);
    let angle = dir.y.atan2(dir.x);
    let size = match kind {
        ProjectileKind::Arrow => Vec2::new(26.0, 5.0),
        ProjectileKind::FrostBolt => Vec2::new(20.0, 9.0),
        ProjectileKind::HearthSpark => Vec2::new(18.0, 12.0),
    };
    let lifetime_secs = match kind {
        ProjectileKind::Arrow => 0.95,
        ProjectileKind::FrostBolt => 1.10,
        ProjectileKind::HearthSpark => 1.05,
    };
    commands.spawn((
        Sprite::from_color(color, size),
        Transform::from_xyz(origin.x + dir.x * 20.0, origin.y + dir.y * 20.0, 3.2)
            .with_rotation(Quat::from_rotation_z(angle)),
        PlayerProjectile {
            kind,
            velocity: dir * speed,
            damage,
            lifetime: Timer::from_seconds(lifetime_secs, TimerMode::Once),
            chill_secs,
            color,
        },
    ));
}

pub(crate) fn apply_damage_to_target(
    commands: &mut Commands,
    quest_journal: &mut Option<ResMut<QuestJournal>>,
    entity: Entity,
    target_pos: Vec2,
    damage: f64,
    chill_secs: f32,
    stagger_secs: f32,
    spark_color: Color,
    dummy: Option<&mut TrainingDummy>,
    enemy: Option<&mut Enemy>,
) {
    spawn_hit_effect(commands, target_pos, spark_color);
    if let Some(dummy) = dummy {
        dummy.hit_flash = Some(Timer::from_seconds(0.26, TimerMode::Once));
        return;
    }
    if let Some(enemy) = enemy {
        let effective = if enemy.is_staggered() {
            damage * STAGGERED_DAMAGE_MUL
        } else {
            damage
        };
        enemy.hp -= effective;
        enemy.hit_flash = Some(Timer::from_seconds(0.18, TimerMode::Once));
        if chill_secs > 0.0 {
            enemy.chill_timer = Some(Timer::from_seconds(chill_secs, TimerMode::Once));
        }
        if stagger_secs > 0.0 {
            enemy.stagger_timer = Some(Timer::from_seconds(stagger_secs, TimerMode::Once));
        }
        if enemy.hp <= 0.0 {
            commands.entity(entity).despawn();
            if let Some(journal) = quest_journal {
                journal.on_wolf_defeated();
            }
        }
        return;
    }
    // Bare Attackable entity without Enemy or TrainingDummy (used in lightweight unit tests)
    commands.entity(entity).despawn();
    if let Some(journal) = quest_journal {
        journal.on_wolf_defeated();
    }
}

pub(crate) fn setup_combat_visuals(mut commands: Commands) {
    // Stylized reticle ring placed over the cursor-hovered enemy
    commands.spawn((
        TargetReticle,
        Sprite::from_color(Color::srgba(1.0, 0.36, 0.28, 0.55), Vec2::splat(64.0)),
        Transform::from_xyz(0.0, 0.0, 1.85),
        Visibility::Hidden,
    ));
    // Compact charge bar drawn right above Cassian while holding RMB to draw a bow
    commands.spawn((
        BowChargeBar,
        Sprite::from_color(Color::srgba(0.58, 0.90, 1.0, 0.92), Vec2::new(48.0, 6.0)),
        Transform::from_xyz(0.0, 0.0, 3.8),
        Visibility::Hidden,
    ));
}

pub(crate) fn update_cursor_world_pos(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    camera: Option<Single<(&Camera, &GlobalTransform), With<Camera2d>>>,
    mut cursor_world: ResMut<CursorWorldPos>,
    mut hovered: ResMut<HoveredEnemy>,
    targets: Query<(Entity, &Transform), With<Attackable>>,
) {
    if let (Some(win), Some(cam)) = (window, camera) {
        if let Some(screen_pos) = win.cursor_position() {
            let (camera, cam_tf) = *cam;
            cursor_world.0 = camera.viewport_to_world_2d(cam_tf, screen_pos).ok();
        }
    }

    let Some(cursor) = cursor_world.0 else {
        hovered.0 = None;
        return;
    };

    hovered.0 = targets
        .iter()
        .filter_map(|(entity, tf)| {
            let d = cursor.distance(tf.translation.truncate());
            (d <= ENEMY_CURSOR_HIT_RADIUS).then_some((d, entity))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, entity)| entity);
}

pub(crate) fn handle_parry_and_bow(
    mut commands: Commands,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    dialog: Option<Res<ActiveDialog>>,
    ui_state: Option<Res<InventoryUiState>>,
    cursor_world: Res<CursorWorldPos>,
    mut players: Query<(&mut Player, &Transform, Option<&Inventory>, &mut CombatState)>,
) {
    let Ok((mut player, transform, inventory, mut combat)) = players.single_mut() else {
        return;
    };

    // Always tick timers cleanly
    if let Some(ref mut pt) = combat.parry_timer {
        if pt.tick(time.delta()).just_finished() {
            combat.parry_timer = None;
        }
    }
    combat.parry_cooldown.tick(time.delta());

    let ui_blocked = dialog.is_some() || ui_state.as_ref().is_some_and(|u| u.open);
    if ui_blocked {
        combat.bow_drawing = false;
        combat.bow_charge = 0.0;
        return;
    }

    let is_bow = inventory.is_some_and(|inv| {
        inv.equipped_hands
            .main_hand
            .is_some_and(HandItem::is_bow)
    });
    let has_shield = inventory.is_some_and(|inv| {
        matches!(
            inv.equipped_hands.off_hand,
            Some(HandItem::NordicOakShield | HandItem::ValkyrieIronShield)
        )
    });
    let origin = transform.translation.truncate();

    if is_bow {
        if mouse.pressed(MouseButton::Right) {
            combat.bow_drawing = true;
            combat.bow_charge = (combat.bow_charge + time.delta_secs() / BOW_FULL_DRAW_SECS).min(1.0);
            if let Some(cursor) = cursor_world.0 {
                let d = cursor - origin;
                if d.length_squared() > 1.0 {
                    player.direction = direction_from_vec(d);
                }
            }
        } else if mouse.just_released(MouseButton::Right) && combat.bow_drawing {
            let charge = combat.bow_charge.clamp(0.0, 1.0);
            let aim = cursor_world
                .0
                .map(|c| c - origin)
                .filter(|v| v.length_squared() > 1.0)
                .unwrap_or_else(|| vec_from_direction(player.direction));
            player.direction = direction_from_vec(aim);
            player.trigger_attack_duration(0.20);
            let speed = 340.0 + 260.0 * charge;
            let damage = 16.0 + 26.0 * f64::from(charge);
            spawn_projectile(
                &mut commands,
                ProjectileKind::Arrow,
                origin,
                aim,
                speed,
                damage,
                0.0,
                Color::srgba(0.92, 0.96, 1.0, 1.0),
            );
            combat.bow_drawing = false;
            combat.bow_charge = 0.0;
        }
    } else {
        combat.bow_drawing = false;
        combat.bow_charge = 0.0;
        if mouse.just_pressed(MouseButton::Right) && combat.parry_cooldown.is_finished() {
            let window = if has_shield {
                SHIELD_PARRY_WINDOW_SECS
            } else {
                PARRY_WINDOW_SECS
            };
            combat.parry_timer = Some(Timer::from_seconds(window, TimerMode::Once));
            combat.parry_cooldown.reset();
            let dir = cursor_world
                .0
                .map(|c| c - origin)
                .filter(|v| v.length_squared() > 1.0)
                .unwrap_or_else(|| vec_from_direction(player.direction));
            player.direction = direction_from_vec(dir);
            let norm = dir.normalize_or(Vec2::X);
            let angle = norm.y.atan2(norm.x);
            commands.spawn((
                Sprite::from_color(Color::srgba(1.0, 0.90, 0.46, 0.78), Vec2::new(10.0, 52.0)),
                Transform::from_xyz(origin.x + norm.x * 26.0, origin.y + norm.y * 26.0, 3.3)
                    .with_rotation(Quat::from_rotation_z(angle)),
                ParryEffect {
                    timer: Timer::from_seconds(window, TimerMode::Once),
                    direction: norm,
                },
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn attack(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    dialog: Option<Res<ActiveDialog>>,
    ui_state: Option<Res<InventoryUiState>>,
    cursor_world: Res<CursorWorldPos>,
    hovered: Res<HoveredEnemy>,
    mut quest_journal: Option<ResMut<QuestJournal>>,
    mut player: Query<(
        &mut Player,
        &Transform,
        Option<&Inventory>,
        Option<&mut CombatState>,
    )>,
    mut targets: Query<
        (
            Entity,
            &Transform,
            Option<&mut TrainingDummy>,
            Option<&mut Enemy>,
        ),
        (With<Attackable>, Without<Player>),
    >,
    assets: Option<Res<AttackAssets>>,
) {
    let ui_blocked = dialog.is_some() || ui_state.as_ref().is_some_and(|u| u.open);
    if ui_blocked || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Ok((mut player, transform, inventory, mut combat_opt)) = player.single_mut() else {
        return;
    };

    let (active_weapon, stats) = match inventory {
        Some(inv) => inv.effective_weapon_stats(),
        None => (
            Some(HandItem::Frostbrand),
            HandItem::Frostbrand
                .weapon_stats()
                .unwrap_or_else(WeaponStats::unarmed),
        ),
    };

    let origin = transform.translation.truncate();
    let aim = cursor_world
        .0
        .map(|c| c - origin)
        .filter(|v| v.length_squared() > 1.0)
        .unwrap_or_else(|| vec_from_direction(player.direction));
    let direction = aim.normalize_or(Vec2::NEG_Y);
    player.direction = direction_from_vec(direction);
    player.trigger_attack_duration(stats.swing_duration.max(0.18));

    // Bow attack fires an arrow projectile (charged if currently drawing!)
    if active_weapon.is_some_and(HandItem::is_bow) {
        let charge = if let Some(combat) = combat_opt.as_mut() {
            let c = if combat.bow_drawing {
                combat.bow_charge.clamp(0.0, 1.0)
            } else {
                0.30
            };
            combat.bow_drawing = false;
            combat.bow_charge = 0.0;
            c
        } else {
            0.30
        };
        let speed = 340.0 + 260.0 * charge;
        let damage = 16.0 + 26.0 * f64::from(charge);
        spawn_projectile(
            &mut commands,
            ProjectileKind::Arrow,
            origin,
            direction,
            speed,
            damage,
            0.0,
            Color::srgba(0.92, 0.96, 1.0, 1.0),
        );
        return;
    }

    // Melee combat: cursor MUST point on an enemy (HoveredEnemy) to effectively hit it!
    if let Some(hovered_entity) = hovered.0 {
        let hovered_in_range = targets
            .get(hovered_entity)
            .ok()
            .is_some_and(|(_, tf, _, _)| tf.translation.truncate().distance(origin) <= stats.range);
        if hovered_in_range {
            let wide_cleave = stats.swing_arc >= 1.2;
            for (entity, target, mut dummy, mut enemy) in &mut targets {
                let target_pos = target.translation.truncate();
                let offset = target_pos - origin;
                let distance = offset.length();
                let hit = if entity == hovered_entity {
                    true
                } else if wide_cleave && distance <= stats.range {
                    direction.dot(offset) >= distance * stats.cone_dot
                } else {
                    false
                };
                if hit {
                    apply_damage_to_target(
                        &mut commands,
                        &mut quest_journal,
                        entity,
                        target_pos,
                        stats.damage,
                        0.0,
                        0.0,
                        stats.spark_color,
                        dummy.as_deref_mut(),
                        enemy.as_deref_mut(),
                    );
                }
            }
        }
    }

    // Always play the weapon swing arc visually toward the cursor
    let facing_angle = direction.y.atan2(direction.x);
    let half_arc = stats.swing_arc * 0.5;
    let swing_start = Vec2::from_angle(facing_angle - half_arc);
    let position = origin + swing_start * 22.0;
    let sprite = match (active_weapon, assets.as_deref()) {
        (Some(HandItem::Frostbrand), Some(assets)) => {
            let mut s = Sprite::from_image(assets.frostbrand.clone());
            s.custom_size = Some(Vec2::splat(stats.sprite_size));
            s
        }
        (Some(HandItem::VikingBeardedAxe), Some(assets)) => {
            let mut s = Sprite::from_image(assets.viking_bearded_axe.clone());
            s.custom_size = Some(Vec2::splat(stats.sprite_size));
            s
        }
        (Some(HandItem::EmberClaymore), Some(assets)) => {
            let mut s = Sprite::from_image(assets.ember_claymore.clone());
            s.custom_size = Some(Vec2::splat(stats.sprite_size));
            s
        }
        (Some(HandItem::NordicHuntingBow), Some(assets)) => {
            let mut s = Sprite::from_image(assets.nordic_hunting_bow.clone());
            s.custom_size = Some(Vec2::splat(stats.sprite_size));
            s
        }
        (None, _) => Sprite::from_color(
            Color::srgba(0.84, 0.94, 1.0, 0.72),
            Vec2::new(stats.sprite_size, 10.0),
        ),
        _ => Sprite::from_color(stats.spark_color, Vec2::new(stats.sprite_size, 8.0)),
    };
    commands.spawn((
        sprite,
        Transform::from_xyz(position.x, position.y, 3.0).with_rotation(Quat::from_rotation_z(
            facing_angle - std::f32::consts::FRAC_PI_4 - half_arc,
        )),
        AttackEffect {
            timer: Timer::from_seconds(stats.swing_duration, TimerMode::Once),
            origin,
            direction,
            swing_arc: stats.swing_arc,
        },
    ));
}

fn dist_point_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq <= 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

pub(crate) fn update_projectiles(
    mut commands: Commands,
    time: Res<Time>,
    mut quest_journal: Option<ResMut<QuestJournal>>,
    mut projectiles: Query<(Entity, &mut PlayerProjectile, &mut Transform), Without<Attackable>>,
    mut targets: Query<
        (
            Entity,
            &Transform,
            Option<&mut TrainingDummy>,
            Option<&mut Enemy>,
        ),
        (With<Attackable>, Without<PlayerProjectile>),
    >,
) {
    for (proj_entity, mut proj, mut proj_tf) in &mut projectiles {
        let expired = proj.lifetime.tick(time.delta()).just_finished();
        let prev_pos = proj_tf.translation.truncate();
        proj_tf.translation += (proj.velocity * time.delta_secs()).extend(0.0);
        let next_pos = proj_tf.translation.truncate();

        let mut hit = false;
        for (target_entity, target_tf, mut dummy, mut enemy) in &mut targets {
            let target_pos = target_tf.translation.truncate();
            // Swept segment-to-point check prevents fast arrows/spells from tunneling on frame spikes
            if dist_point_to_segment(target_pos, prev_pos, next_pos) <= PROJECTILE_HIT_RADIUS {
                apply_damage_to_target(
                    &mut commands,
                    &mut quest_journal,
                    target_entity,
                    target_pos,
                    proj.damage,
                    proj.chill_secs,
                    0.0,
                    proj.color,
                    dummy.as_deref_mut(),
                    enemy.as_deref_mut(),
                );
                hit = true;
                break;
            }
        }

        if hit || expired {
            commands.entity(proj_entity).despawn();
        }
    }
}

pub(crate) fn update_target_reticle(
    hovered: Res<HoveredEnemy>,
    targets: Query<&Transform, (With<Attackable>, Without<TargetReticle>, Without<BowChargeBar>)>,
    players: Query<(&Transform, &CombatState), (With<Player>, Without<TargetReticle>, Without<BowChargeBar>)>,
    mut reticle: Query<(&mut Transform, &mut Visibility, &mut Sprite), (With<TargetReticle>, Without<BowChargeBar>)>,
    mut charge_bar: Query<(&mut Transform, &mut Visibility, &mut Sprite), (With<BowChargeBar>, Without<TargetReticle>)>,
) {
    if let Ok((mut tf, mut vis, mut sprite)) = reticle.single_mut() {
        if let Some(target_entity) = hovered.0 {
            if let Ok(target_tf) = targets.get(target_entity) {
                tf.translation = target_tf.translation.truncate().extend(1.85);
                sprite.color = Color::srgba(1.0, 0.38, 0.28, 0.42);
                *vis = Visibility::Visible;
            } else {
                *vis = Visibility::Hidden;
            }
        } else {
            *vis = Visibility::Hidden;
        }
    }

    if let Ok((mut tf, mut vis, mut sprite)) = charge_bar.single_mut() {
        if let Ok((player_tf, combat)) = players.single() {
            if combat.bow_drawing {
                let p = player_tf.translation.truncate();
                tf.translation = Vec3::new(p.x, p.y + 44.0, 3.8);
                sprite.custom_size = Some(Vec2::new(8.0 + 44.0 * combat.bow_charge, 6.0));
                sprite.color = if combat.bow_charge >= 0.98 {
                    Color::srgba(1.0, 0.88, 0.36, 0.96)
                } else {
                    Color::srgba(0.56, 0.88, 1.0, 0.92)
                };
                *vis = Visibility::Visible;
            } else {
                *vis = Visibility::Hidden;
            }
        }
    }
}

pub(super) fn expire_effects(
    mut commands: Commands,
    time: Res<Time>,
    players: Query<&Transform, With<Player>>,
    mut effects: Query<
        (Entity, &mut AttackEffect, &mut Transform, &mut Sprite),
        (Without<HitSpark>, Without<ParryEffect>, Without<Player>),
    >,
    mut parries: Query<
        (Entity, &mut ParryEffect, &mut Transform, &mut Sprite),
        (Without<HitSpark>, Without<AttackEffect>, Without<Player>),
    >,
    mut sparks: Query<
        (Entity, &mut HitSpark, &mut Transform, &mut Sprite),
        (Without<AttackEffect>, Without<ParryEffect>, Without<Player>),
    >,
) {
    let player_pos = players.single().ok().map(|t| t.translation.truncate());

    for (entity, mut effect, mut transform, mut sprite) in &mut effects {
        let finished = effect.timer.tick(time.delta()).just_finished();
        let progress = effect.timer.fraction();
        let swing = (progress - 0.5) * effect.swing_arc;
        let facing_angle = effect.direction.y.atan2(effect.direction.x);
        let offset = Vec2::from_angle(facing_angle + swing) * (22.0 + 10.0 * progress);
        transform.translation = (effect.origin + offset).extend(3.0);
        transform.rotation =
            Quat::from_rotation_z(facing_angle - std::f32::consts::FRAC_PI_4 + swing);
        let scale = 0.85 + (1.0 - (progress * 2.0 - 1.0).abs()) * 0.3;
        transform.scale = Vec3::splat(scale);
        sprite.color = Color::srgba(1.0, 1.0, 1.0, 1.0 - progress);
        if finished {
            commands.entity(entity).despawn();
        }
    }

    for (entity, mut parry, mut transform, mut sprite) in &mut parries {
        let finished = parry.timer.tick(time.delta()).just_finished();
        let progress = parry.timer.fraction();
        if let Some(p) = player_pos {
            transform.translation = (p + parry.direction * 26.0).extend(3.3);
        }
        sprite.color = Color::srgba(1.0, 0.90, 0.46, (1.0 - progress) * 0.82);
        if finished {
            commands.entity(entity).despawn();
        }
    }

    for (entity, mut spark, mut transform, mut sprite) in &mut sparks {
        let finished = spark.timer.tick(time.delta()).just_finished();
        let progress = spark.timer.fraction();
        transform.translation += (spark.velocity * time.delta_secs()).extend(0.0);
        transform.scale = Vec3::splat((1.0 - progress).max(0.05));
        sprite.color = spark.color.with_alpha(1.0 - progress);
        if finished {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::ItemId;
    use crate::GameLevel;
    use std::time::Duration;

    fn test_combat_app() -> App {
        let mut app = App::new();
        app.init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<CursorWorldPos>()
            .init_resource::<HoveredEnemy>()
            .init_resource::<Time>()
            .add_systems(
                Update,
                (
                    update_cursor_world_pos,
                    handle_parry_and_bow,
                    attack,
                    update_projectiles,
                    expire_effects,
                )
                    .chain(),
            );
        app
    }

    #[test]
    fn melee_attack_requires_cursor_on_enemy_and_whiffs_otherwise() {
        let mut app = test_combat_app();
        app.world_mut()
            .spawn((Player::new(&GameLevel::Test), CombatState::default(), Transform::default()));
        let target = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(70.0, 0.0, 0.0)))
            .id();
        let distant = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(140.0, 0.0, 0.0)))
            .id();

        // Click away from enemy -> whiff (swing effect spawns, enemy unharmed!)
        app.world_mut().resource_mut::<CursorWorldPos>().0 = Some(Vec2::new(0.0, 90.0));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(app.world().get_entity(target).is_ok());
        assert_eq!(
            app.world_mut().query::<&AttackEffect>().iter(app.world()).count(),
            1
        );

        // Point at distant out-of-range enemy -> still unharmed
        app.world_mut().resource_mut::<CursorWorldPos>().0 = Some(Vec2::new(140.0, 0.0));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(app.world().get_entity(distant).is_ok());

        // Point directly on in-range enemy and Left Click -> hit & despawn!
        app.world_mut().resource_mut::<CursorWorldPos>().0 = Some(Vec2::new(72.0, 4.0));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(app.world().get_entity(target).is_err());

        // Effects expire cleanly
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(300));
        app.update();
        assert_eq!(
            app.world_mut().query::<&AttackEffect>().iter(app.world()).count(),
            0
        );
        assert_eq!(
            app.world_mut().query::<&HitSpark>().iter(app.world()).count(),
            0
        );
    }

    #[test]
    fn claymore_has_longer_reach_and_wider_cleave_than_frostbrand() {
        let mut app = test_combat_app();
        let mut inv = Inventory::starter(&GameLevel::Test);
        inv.loot_items(&[
            ItemId::Hand(HandItem::Frostbrand),
            ItemId::Hand(HandItem::EmberClaymore),
        ]);
        let player_entity = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Test),
                inv,
                CombatState::default(),
                Transform::default(),
            ))
            .id();

        let far_target = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(115.0, 0.0, 0.0)))
            .id();
        let wide_target = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(35.0, 90.0, 0.0)))
            .id();

        // Pointing at far_target with Frostbrand misses (out of 96px reach)
        app.world_mut().resource_mut::<CursorWorldPos>().0 = Some(Vec2::new(115.0, 0.0));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(app.world().get_entity(far_target).is_ok());
        assert!(app.world().get_entity(wide_target).is_ok());

        // Switching to Ember Claymore (128px reach + wide cleave) kills both!
        app.world_mut()
            .get_mut::<Inventory>(player_entity)
            .unwrap()
            .cycle_weapon();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(app.world().get_entity(far_target).is_err());
        assert!(app.world().get_entity(wide_target).is_err());
    }

    #[test]
    fn training_dummy_sparks_without_despawning() {
        let mut app = test_combat_app();
        app.world_mut()
            .spawn((Player::new(&GameLevel::Test), CombatState::default(), Transform::default()));
        let dummy = app
            .world_mut()
            .spawn((
                Attackable,
                TrainingDummy::default(),
                Transform::from_xyz(-50.0, 0.0, 1.45),
            ))
            .id();

        app.world_mut().resource_mut::<CursorWorldPos>().0 = Some(Vec2::new(-48.0, 2.0));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();

        assert!(app.world().get_entity(dummy).is_ok());
        assert!(app
            .world()
            .get::<TrainingDummy>(dummy)
            .unwrap()
            .hit_flash
            .is_some());
        assert_eq!(
            app.world_mut().query::<&HitSpark>().iter(app.world()).count(),
            9
        );
    }

    #[test]
    fn bow_draws_on_right_click_and_fires_arrow_on_release() {
        let mut app = test_combat_app();
        let mut inv = Inventory::starter(&GameLevel::Test);
        inv.loot_items(&[ItemId::Hand(HandItem::NordicHuntingBow)]);
        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Test),
                inv,
                CombatState::default(),
                Transform::default(),
            ))
            .id();
        let target = app
            .world_mut()
            .spawn((
                Attackable,
                Enemy::default(),
                Transform::from_xyz(180.0, 0.0, 1.9),
            ))
            .id();

        // Hold Right Click to draw toward enemy
        app.world_mut().resource_mut::<CursorWorldPos>().0 = Some(Vec2::new(180.0, 0.0));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(600));
        app.update();
        let combat = app.world().get::<CombatState>(player).unwrap();
        assert!(combat.bow_drawing);
        assert!(combat.bow_charge >= 0.99);

        // Release Right Click -> spawns high-velocity charged arrow (step realistically)
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Right);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(16));
        app.update();
        assert!(!app.world().get::<CombatState>(player).unwrap().bow_drawing);
        assert_eq!(
            app.world_mut()
                .query::<&PlayerProjectile>()
                .iter(app.world())
                .count(),
            1
        );

        // Advance time so arrow hits enemy and deals charged damage (42 HP!)
        for _ in 0..8 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(60));
            app.update();
        }
        assert!(app.world().get::<Enemy>(target).unwrap().hp < 15.0);
    }
}
