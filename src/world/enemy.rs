use bevy::prelude::*;

use crate::{
    inventory::{Inventory, InventoryUiState, ItemRegistry},
    player::{spawn_hit_effect, Attackable, CombatState, Health, Player},
    quest::ActiveDialog,
};

use super::{LevelScoped, LevelWalkability, YSorted};

const ENEMY_SPEED: f32 = 95.0;
pub(super) const ATTACK_RANGE: f32 = 56.0;
const ATTACK_DAMAGE: f64 = 10.0;
pub(super) const WOLF_TEXTURE_PATH: &str = "enemies/frost_wolf.png";
pub(crate) const WOLF_MAX_HP: f64 = 50.0;
pub(crate) const PARRY_STAGGER_SECS: f32 = 1.35;

#[derive(Component)]
pub(crate) struct Enemy {
    attack_timer: Timer,
    animation_timer: Timer,
    pub hp: f64,
    #[allow(dead_code)]
    pub max_hp: f64,
    pub stagger_timer: Option<Timer>,
    pub chill_timer: Option<Timer>,
    pub hit_flash: Option<Timer>,
}

impl Default for Enemy {
    fn default() -> Self {
        Self {
            attack_timer: Timer::from_seconds(0.75, TimerMode::Repeating),
            animation_timer: Timer::from_seconds(0.15, TimerMode::Repeating),
            hp: WOLF_MAX_HP,
            max_hp: WOLF_MAX_HP,
            stagger_timer: None,
            chill_timer: None,
            hit_flash: None,
        }
    }
}

impl Enemy {
    pub(crate) fn is_staggered(&self) -> bool {
        self.stagger_timer.as_ref().is_some_and(|t| !t.is_finished())
    }

    pub(crate) fn is_chilled(&self) -> bool {
        self.chill_timer.as_ref().is_some_and(|t| !t.is_finished())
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
        YSorted { foot_offset: 28.0 },
        Enemy::default(),
        Attackable,
        LevelScoped,
    ));
}

pub(super) fn update_enemies(
    mut commands: Commands,
    time: Res<Time>,
    dialog: Option<Res<ActiveDialog>>,
    walkability: Option<Res<LevelWalkability>>,
    registry: Option<Res<ItemRegistry>>,
    mut ui_state: Option<ResMut<InventoryUiState>>,
    mut player: Query<
        (&mut Player, &Transform, Option<&Inventory>, Option<&mut CombatState>),
        Without<Enemy>,
    >,
    mut enemies: Query<(&mut Enemy, &mut Transform, &mut Sprite), Without<Player>>,
) {
    if dialog.is_some() {
        return;
    }
    let Ok((mut player, player_transform, inventory, mut combat_opt)) = player.single_mut() else {
        return;
    };

    for (mut enemy, mut transform, mut sprite) in &mut enemies {
        // Tick status effect timers
        if let Some(ref mut t) = enemy.hit_flash {
            if t.tick(time.delta()).just_finished() {
                enemy.hit_flash = None;
            }
        }
        if let Some(ref mut t) = enemy.stagger_timer {
            if t.tick(time.delta()).just_finished() {
                enemy.stagger_timer = None;
            }
        }
        if let Some(ref mut t) = enemy.chill_timer {
            if t.tick(time.delta()).just_finished() {
                enemy.chill_timer = None;
            }
        }

        // Visual feedback tint
        sprite.color = if enemy.hit_flash.is_some() {
            Color::srgb(1.0, 0.45, 0.42)
        } else if enemy.is_staggered() {
            Color::srgb(1.0, 0.88, 0.42)
        } else if enemy.is_chilled() {
            Color::srgb(0.60, 0.88, 1.0)
        } else {
            Color::WHITE
        };

        // Staggered wolves cannot chase or attack
        if enemy.is_staggered() {
            continue;
        }

        let offset = player_transform.translation.truncate() - transform.translation.truncate();
        let distance = offset.length();
        enemy.animation_timer.tick(time.delta());

        let speed_mul = if enemy.is_chilled() { 0.5 } else { 1.0 };
        if distance > ATTACK_RANGE {
            let step = (ENEMY_SPEED * speed_mul * time.delta_secs()).min(distance - ATTACK_RANGE);
            let move_vec = offset / distance * step;
            let pos = transform.translation.truncate();
            if let Some(map) = walkability.as_deref() {
                let candidate = pos + move_vec;
                if map.is_footprint_walkable(candidate) {
                    transform.translation.x = candidate.x;
                    transform.translation.y = candidate.y;
                } else {
                    let next_x = Vec2::new(pos.x + move_vec.x, pos.y);
                    if map.is_footprint_walkable(next_x) {
                        transform.translation.x = next_x.x;
                    }
                    let next_y = Vec2::new(transform.translation.x, pos.y + move_vec.y);
                    if map.is_footprint_walkable(next_y) {
                        transform.translation.y = next_y.y;
                    }
                }
            } else {
                transform.translation += move_vec.extend(0.0);
            }
        } else {
            enemy.attack_timer.tick(time.delta());
            if enemy.attack_timer.just_finished() {
                let parried = combat_opt
                    .as_mut()
                    .is_some_and(|combat| combat.is_parrying());
                if parried {
                    if let Some(combat) = combat_opt.as_mut() {
                        combat.parry_timer = None;
                        // Reward clean timing with immediate recovery!
                        let dur = combat.parry_cooldown.duration();
                        combat.parry_cooldown.set_elapsed(dur);
                    }
                    enemy.stagger_timer =
                        Some(Timer::from_seconds(PARRY_STAGGER_SECS, TimerMode::Once));
                    let mid = (player_transform.translation.truncate()
                        + transform.translation.truncate())
                        * 0.5;
                    spawn_hit_effect(
                        &mut commands,
                        mid,
                        Color::srgba(1.0, 0.90, 0.42, 1.0),
                    );
                    if let Some(ui) = ui_state.as_mut() {
                        ui.show_notification("Parried! Enemy staggered!");
                    }
                } else {
                    let takes_damage = matches!(&player.health, Health::Finite(_));
                    let armor = match (inventory, registry.as_deref()) {
                        (Some(inv), Some(reg)) => inv.total_armor(reg),
                        (Some(inv), None) => inv.total_armor(&ItemRegistry::load_default()),
                        (None, _) => 0.0,
                    };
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
