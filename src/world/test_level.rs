use bevy::prelude::*;

use super::world1;
use crate::player::{spawn_hit_effect, Attackable, Health, Player};

const ENEMY_SPEED: f32 = 95.0;
const ATTACK_RANGE: f32 = 56.0;
const ATTACK_DAMAGE: f64 = 10.0;

#[derive(Component)]
pub(super) struct Enemy {
    attack_timer: Timer,
    animation_timer: Timer,
}

impl Default for Enemy {
    fn default() -> Self {
        Self {
            attack_timer: Timer::from_seconds(0.75, TimerMode::Repeating),
            animation_timer: Timer::from_seconds(0.15, TimerMode::Repeating),
        }
    }
}

fn arena(x: u32, y: u32) -> Option<u32> {
    if !(8..=27).contains(&x) || !(6..=19).contains(&y) {
        return None;
    }
    let column = if x == 8 {
        3
    } else if x == 27 {
        5
    } else {
        4
    };
    let row = if y == 19 {
        1
    } else if y == 6 {
        3
    } else {
        2
    };
    Some(row * 32 + column)
}

pub(super) fn prepare_level(
    commands: &mut Commands,
    farmland: Handle<Image>,
    layouts: &mut Assets<TextureAtlasLayout>,
) {
    world1::spawn_layer(commands, farmland.clone(), 0.0, world1::ground);
    world1::spawn_layer(commands, farmland.clone(), 0.1, arena);

    let layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::splat(128),
        3,
        4,
        None,
        Some(UVec2::new(1280, 1472)),
    ));
    for (x, y) in [
        (-260.0, 180.0),
        (260.0, 180.0),
        (-260.0, -180.0),
        (260.0, -180.0),
    ] {
        commands.spawn((
            Sprite::from_atlas_image(
                farmland.clone(),
                TextureAtlas {
                    layout: layout.clone(),
                    index: 1,
                },
            ),
            Transform::from_xyz(x, y, 1.9).with_scale(Vec3::splat(0.65)),
            Enemy::default(),
            Attackable,
        ));
    }

    commands.spawn((
        Text::new("TEST LEVEL"),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            right: px(12),
            padding: UiRect::all(px(8)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
    ));
}

pub(super) fn update_enemies(
    mut commands: Commands,
    time: Res<Time>,
    mut player: Query<(&mut Player, &Transform), Without<Enemy>>,
    mut enemies: Query<(&mut Enemy, &mut Transform, &mut Sprite), Without<Player>>,
) {
    let Ok((mut player, player_transform)) = player.single_mut() else {
        return;
    };

    for (mut enemy, mut transform, mut sprite) in &mut enemies {
        let offset = player_transform.translation.truncate() - transform.translation.truncate();
        let distance = offset.length();
        enemy.animation_timer.tick(time.delta());

        if distance > ATTACK_RANGE {
            let step = (ENEMY_SPEED * time.delta_secs()).min(distance - ATTACK_RANGE);
            transform.translation += (offset / distance * step).extend(0.0);
        } else {
            enemy.attack_timer.tick(time.delta());
            if enemy.attack_timer.just_finished() {
                let takes_damage = matches!(&player.health, Health::Finite(_));
                player.health.damage(ATTACK_DAMAGE);
                if takes_damage {
                    spawn_hit_effect(
                        &mut commands,
                        player_transform.translation.truncate(),
                        Color::srgba(1.0, 0.32, 0.26, 1.0),
                    );
                }
            }
        }

        if let Some(atlas) = &mut sprite.texture_atlas {
            let row = if offset.x.abs() > offset.y.abs() {
                if offset.x > 0.0 {
                    1
                } else {
                    2
                }
            } else if offset.y > 0.0 {
                3
            } else {
                0
            };
            let frame = if enemy.animation_timer.just_finished() {
                (atlas.index % 3 + 1) % 3
            } else {
                atlas.index % 3
            };
            atlas.index = row * 3 + frame;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{player::Health, GameLevel};
    use std::time::Duration;

    #[test]
    fn arena_spawns_wolves_and_ground() {
        let mut app = App::new();
        app.init_resource::<Assets<TextureAtlasLayout>>()
            .add_systems(
                Startup,
                |mut commands: Commands, mut layouts: ResMut<Assets<TextureAtlasLayout>>| {
                    prepare_level(&mut commands, Handle::default(), &mut layouts);
                },
            );
        app.update();

        let world = app.world_mut();
        let mut enemies = world.query::<(&Enemy, &Sprite, &Transform)>();
        let enemies: Vec<_> = enemies.iter(world).collect();
        assert_eq!(enemies.len(), 4);
        for (_, sprite, transform) in enemies {
            let atlas = sprite.texture_atlas.as_ref().unwrap();
            let layout = world
                .resource::<Assets<TextureAtlasLayout>>()
                .get(&atlas.layout)
                .unwrap();
            assert_eq!(layout.textures[1].min, UVec2::new(1408, 1472));
            assert!(transform.translation.truncate().length() > ATTACK_RANGE);
        }
        let mut maps = world.query::<&bevy_ecs_tilemap::prelude::TileStorage>();
        assert_eq!(maps.iter(world).count(), 2);
    }

    #[test]
    fn wolves_chase_and_attack_without_harming_infinite_health() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_systems(Update, update_enemies);
        let player = app
            .world_mut()
            .spawn((Player::new(GameLevel::World), Transform::default()))
            .id();
        let enemy = app
            .world_mut()
            .spawn((
                Enemy::default(),
                Transform::from_xyz(200.0, 0.0, 1.9),
                Sprite::from_atlas_image(Handle::default(), TextureAtlas::default()),
            ))
            .id();

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(1));
        app.update();
        assert_eq!(
            app.world().get::<Transform>(enemy).unwrap().translation.x,
            105.0
        );
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(1));
        app.update();
        assert_eq!(
            app.world().get::<Transform>(enemy).unwrap().translation.x,
            ATTACK_RANGE
        );
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(1));
        app.update();
        assert_eq!(
            app.world().get::<Player>(player).unwrap().health,
            Health::Finite(90.0)
        );
        let world = app.world_mut();
        let mut transforms = world.query::<&Transform>();
        assert_eq!(
            transforms
                .iter(world)
                .filter(|transform| transform.translation.z == 4.0)
                .count(),
            9
        );

        app.world_mut().get_mut::<Player>(player).unwrap().health = Health::Infinite;
        for _ in 0..5 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs(1));
            app.update();
        }
        assert_eq!(
            app.world().get::<Player>(player).unwrap().health,
            Health::Infinite
        );
        let world = app.world_mut();
        let mut transforms = world.query::<&Transform>();
        assert_eq!(
            transforms
                .iter(world)
                .filter(|transform| transform.translation.z == 4.0)
                .count(),
            9
        );
    }

    #[test]
    fn attacked_wolf_is_removed_before_it_can_hit_player() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, (crate::player::attack, update_enemies).chain());
        let player = app
            .world_mut()
            .spawn((Player::new(GameLevel::World), Transform::default()))
            .id();
        let wolf = app
            .world_mut()
            .spawn((
                Enemy::default(),
                Attackable,
                Transform::from_xyz(0.0, -40.0, 1.9),
                Sprite::default(),
            ))
            .id();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(1));
        app.update();

        assert!(app.world().get_entity(wolf).is_err());
        assert_eq!(
            app.world().get::<Player>(player).unwrap().health,
            Health::Finite(100.0)
        );
    }
}
