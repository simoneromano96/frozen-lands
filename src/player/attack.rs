use bevy::prelude::*;

use crate::inventory::{HandItem, Inventory, WeaponStats};
use crate::quest::{ActiveDialog, QuestJournal};

use super::{Direction, Player};

#[derive(Component)]
pub(crate) struct Attackable;

#[derive(Component, Default)]
pub(crate) struct TrainingDummy {
    pub hit_flash: Option<Timer>,
}

#[derive(Resource)]
pub(crate) struct AttackAssets {
    pub frostbrand: Handle<Image>,
    pub viking_bearded_axe: Handle<Image>,
    pub ember_claymore: Handle<Image>,
}

#[derive(Component)]
pub(super) struct AttackEffect {
    timer: Timer,
    origin: Vec2,
    direction: Vec2,
    swing_arc: f32,
}

#[derive(Component)]
pub(super) struct HitSpark {
    timer: Timer,
    velocity: Vec2,
    color: Color,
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

pub(crate) fn attack(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    dialog: Option<Res<ActiveDialog>>,
    mut quest_journal: Option<ResMut<QuestJournal>>,
    mut player: Query<(&mut Player, &Transform, Option<&Inventory>)>,
    mut targets: Query<
        (Entity, &Transform, Option<&mut TrainingDummy>),
        (With<Attackable>, Without<Player>),
    >,
    assets: Option<Res<AttackAssets>>,
) {
    if dialog.is_some() || !keyboard.just_pressed(KeyCode::Space) {
        return;
    }
    let Ok((mut player, transform, inventory)) = player.single_mut() else {
        return;
    };

    let (active_weapon, stats) = match inventory {
        Some(inv) => inv.effective_weapon_stats(),
        // Default to Frostbrand in minimal unit tests that spawn Player without Inventory
        None => (
            Some(HandItem::Frostbrand),
            HandItem::Frostbrand
                .weapon_stats()
                .unwrap_or_else(WeaponStats::unarmed),
        ),
    };

    player.trigger_attack_duration(stats.swing_duration.max(0.18));

    let direction = match player.direction {
        Direction::Down => Vec2::NEG_Y,
        Direction::Left => Vec2::NEG_X,
        Direction::Right => Vec2::X,
        Direction::Up => Vec2::Y,
    };
    let origin = transform.translation.truncate();
    for (entity, target, dummy) in &mut targets {
        let offset = target.translation.truncate() - origin;
        let distance = offset.length();
        if distance <= stats.range
            && (distance <= stats.close_range || direction.dot(offset) >= distance * stats.cone_dot)
        {
            spawn_hit_effect(&mut commands, target.translation.truncate(), stats.spark_color);
            if let Some(mut dummy) = dummy {
                dummy.hit_flash = Some(Timer::from_seconds(0.26, TimerMode::Once));
            } else {
                commands.entity(entity).despawn();
                if let Some(journal) = &mut quest_journal {
                    journal.on_wolf_defeated();
                }
            }
        }
    }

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

pub(super) fn expire_effects(
    mut commands: Commands,
    time: Res<Time>,
    mut effects: Query<(Entity, &mut AttackEffect, &mut Transform, &mut Sprite), Without<HitSpark>>,
    mut sparks: Query<(Entity, &mut HitSpark, &mut Transform, &mut Sprite), Without<AttackEffect>>,
) {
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

    #[test]
    fn attack_hits_close_targets_and_front_cone_and_effect_expires() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time>()
            .add_systems(Update, (attack, expire_effects).chain());
        let mut player = Player::new(&GameLevel::Test);
        player.direction = Direction::Right;
        app.world_mut().spawn((player, Transform::default()));
        let target = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(70.0, 0.0, 0.0)))
            .id();
        let close_target = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(0.0, 56.0, 0.0)))
            .id();
        let behind = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(-80.0, 0.0, 0.0)))
            .id();
        let side = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(0.0, 80.0, 0.0)))
            .id();
        let distant = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(110.0, 0.0, 0.0)))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        assert!(app.world().get_entity(target).is_err());
        assert!(app.world().get_entity(close_target).is_err());
        for entity in [behind, side, distant] {
            assert!(app.world().get_entity(entity).is_ok());
        }
        let world = app.world_mut();
        let mut effects = world.query::<&AttackEffect>();
        assert_eq!(effects.iter(world).count(), 1);
        let mut effect_transforms = world.query::<(&AttackEffect, &Transform)>();
        let start_position = effect_transforms.single(world).unwrap().1.translation;
        let mut sparks = world.query::<&HitSpark>();
        assert_eq!(sparks.iter(world).count(), 18);
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(75));
        app.update();
        let world = app.world_mut();
        let mut effect_transforms = world.query::<(&AttackEffect, &Transform)>();
        assert_ne!(
            effect_transforms.single(world).unwrap().1.translation,
            start_position
        );
        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(175));
        app.update();
        let world = app.world_mut();
        let mut effects = world.query::<&AttackEffect>();
        assert_eq!(effects.iter(world).count(), 0);
        let mut sparks = world.query::<&HitSpark>();
        assert_eq!(sparks.iter(world).count(), 0);
    }

    #[test]
    fn claymore_has_longer_reach_and_wider_cleave_than_frostbrand() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time>()
            .add_systems(Update, attack);
        let mut player = Player::new(&GameLevel::Test);
        player.direction = Direction::Right;
        let mut inv = Inventory::starter(&GameLevel::Test);
        inv.loot_items(&[
            ItemId::Hand(HandItem::Frostbrand),
            ItemId::Hand(HandItem::EmberClaymore),
        ]);
        let player_entity = app
            .world_mut()
            .spawn((player, inv, Transform::default()))
            .id();

        let far_target = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(115.0, 0.0, 0.0)))
            .id();
        let wide_target = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(35.0, 90.0, 0.0)))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        assert!(app.world().get_entity(far_target).is_ok());
        assert!(app.world().get_entity(wide_target).is_ok());

        app.world_mut()
            .get_mut::<Inventory>(player_entity)
            .unwrap()
            .cycle_weapon();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        assert!(app.world().get_entity(far_target).is_err());
        assert!(app.world().get_entity(wide_target).is_err());
    }

    #[test]
    fn training_dummy_sparks_without_despawning() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, attack);
        let mut player = Player::new(&GameLevel::Test);
        player.direction = Direction::Left;
        app.world_mut().spawn((player, Transform::default()));
        let dummy = app
            .world_mut()
            .spawn((
                Attackable,
                TrainingDummy::default(),
                Transform::from_xyz(-50.0, 0.0, 1.45),
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();

        assert!(app.world().get_entity(dummy).is_ok());
        assert!(app
            .world()
            .get::<TrainingDummy>(dummy)
            .unwrap()
            .hit_flash
            .is_some());
        let world = app.world_mut();
        let mut sparks = world.query::<&HitSpark>();
        assert_eq!(sparks.iter(world).count(), 9);
    }
}
