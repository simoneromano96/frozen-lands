use bevy::prelude::*;

use crate::{
    inventory::Inventory,
    player::{spawn_hit_effect, Attackable, Health, Player},
    quest::ActiveDialog,
};

use super::LevelScoped;

const ENEMY_SPEED: f32 = 95.0;
pub(super) const ATTACK_RANGE: f32 = 56.0;
const ATTACK_DAMAGE: f64 = 10.0;
pub(super) const WOLF_TEXTURE_PATH: &str = "enemies/frost_wolf.png";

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

pub(super) fn wolf_layout(layouts: &mut Assets<TextureAtlasLayout>) -> Handle<TextureAtlasLayout> {
    layouts.add(TextureAtlasLayout::from_grid(
        UVec2::splat(128),
        3,
        4,
        None,
        None,
    ))
}

pub(super) fn spawn_wolf(
    commands: &mut Commands,
    texture: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
    x: f32,
    y: f32,
) {
    commands.spawn((
        Sprite {
            custom_size: Some(Vec2::splat(68.0)),
            ..Sprite::from_atlas_image(texture, TextureAtlas { layout, index: 1 })
        },
        Transform::from_xyz(x, y, 1.9),
        Enemy::default(),
        Attackable,
        LevelScoped,
    ));
}

pub(super) fn update_enemies(
    mut commands: Commands,
    time: Res<Time>,
    dialog: Option<Res<ActiveDialog>>,
    mut player: Query<(&mut Player, &Transform, Option<&Inventory>), Without<Enemy>>,
    mut enemies: Query<(&mut Enemy, &mut Transform, &mut Sprite), Without<Player>>,
) {
    if dialog.is_some() {
        return;
    }
    let Ok((mut player, player_transform, inventory)) = player.single_mut() else {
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
                let armor = inventory.map_or(0.0, Inventory::total_armor);
                let effective_damage = (ATTACK_DAMAGE - armor).max(1.0);
                player.health.damage(effective_damage);
                if takes_damage {
                    player.trigger_hurt();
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
