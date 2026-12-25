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

/// Distance at which a prowling wolf notices Cassian and gives chase.
pub(crate) const AGGRO_RANGE: f32 = 430.0;
/// While trotting home a disengaged wolf only re-engages at this tighter radius.
const REAGGRO_RANGE: f32 = 300.0;
/// A wolf abandons the chase when the player escapes this far from it.
const GIVE_UP_RANGE: f32 = 820.0;
/// A wolf abandons the chase when it strays this far from its home turf.
const LEASH_RANGE: f32 = 1150.0;
/// Pack coordination: wolves near an alarmed packmate join the chase.
const PACK_AGGRO_RADIUS: f32 = 340.0;
const HOME_ARRIVE_RANGE: f32 = 48.0;
const WANDER_RADIUS: f32 = 150.0;
const WANDER_SPEED_MUL: f32 = 0.35;
const RETURN_SPEED_MUL: f32 = 0.6;
/// Chasing wolves gently push apart so the pack surrounds instead of stacking.
const WOLF_SEPARATION: f32 = 46.0;

/// Simple state machine driving frost wolf behavior.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum WolfMood {
    /// Unaware: patrols close to its home turf and ignores distant players.
    #[default]
    Prowl,
    /// Actively hunting Cassian.
    Chase,
    /// Disengaged: trotting back to its home turf.
    Return,
}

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
    pub mood: WolfMood,
    /// Territory the wolf prowls around and leashes back to.
    pub(crate) home: Vec2,
    pub(crate) wander_target: Vec2,
    wander_timer: Timer,
    wander_seed: u32,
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
            mood: WolfMood::Prowl,
            home: Vec2::ZERO,
            wander_target: Vec2::ZERO,
            wander_timer: Timer::from_seconds(0.5, TimerMode::Once),
            wander_seed: 0x9E37_79B9,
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

    /// Being attacked always overrides caution: the wounded wolf gives chase,
    /// and its alarmed packmates join in on the next `update_enemies` tick.
    pub(crate) fn provoke(&mut self) {
        self.mood = WolfMood::Chase;
    }

    fn next_random(&mut self) -> u32 {
        // xorshift32 — deterministic, dependency-free per-wolf randomness
        let mut s = self.wander_seed;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        self.wander_seed = if s == 0 { 0x9E37_79B9 } else { s };
        self.wander_seed
    }

    fn random_frac(x: u32) -> f32 {
        (x >> 8) as f32 / (1 << 24) as f32
    }

    fn pick_wander_target(&mut self) {
        let angle = Self::random_frac(self.next_random()) * std::f32::consts::TAU;
        let radius = 40.0 + Self::random_frac(self.next_random()) * (WANDER_RADIUS - 40.0);
        let dwell = 1.1 + Self::random_frac(self.next_random()) * 1.9;
        self.wander_target = self.home + Vec2::from_angle(angle) * radius;
        self.wander_timer = Timer::from_seconds(dwell, TimerMode::Once);
    }
}

pub(super) fn wolf_layout(layouts: &mut Assets<TextureAtlasLayout>) -> Handle<TextureAtlasLayout> {
    layouts.add(TextureAtlasLayout::from_grid(
        UVec2::splat(512),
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
    // Seed per-wolf wander randomness from the spawn coordinates
    let seed = (x.to_bits() ^ y.to_bits().rotate_left(16)) | 1;
    commands.spawn((
        Sprite {
            custom_size: Some(Vec2::splat(68.0)),
            ..Sprite::from_atlas_image(texture, TextureAtlas { layout, index: 1 })
        },
        Transform::from_xyz(x, y, 1.9),
        YSorted { foot_offset: 28.0 },
        Enemy {
            home: Vec2::new(x, y),
            wander_target: Vec2::new(x, y),
            wander_seed: seed,
            ..Enemy::default()
        },
        Attackable,
        LevelScoped,
    ));
}

/// Frosted "!" that floats above a wolf the moment it notices Cassian.
#[derive(Component)]
pub(super) struct AggroPing(Timer);

fn spawn_aggro_ping(commands: &mut Commands, position: Vec2) {
    commands.spawn((
        Text2d::new("!"),
        TextFont::from_font_size(24.0),
        TextColor(Color::srgba(1.0, 0.45, 0.30, 0.95)),
        Transform::from_xyz(position.x, position.y + 44.0, 5.6),
        AggroPing(Timer::from_seconds(0.7, TimerMode::Once)),
        LevelScoped,
    ));
}

pub(super) fn expire_aggro_pings(
    mut commands: Commands,
    time: Res<Time>,
    mut pings: Query<(Entity, &mut AggroPing, &mut Transform, &mut TextColor)>,
) {
    for (entity, mut ping, mut transform, mut color) in &mut pings {
        if ping.0.tick(time.delta()).just_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        transform.translation.y += 30.0 * time.delta_secs();
        color.0 = Color::srgba(1.0, 0.45, 0.30, 0.95 * (1.0 - ping.0.fraction()));
    }
}

/// Applies a movement step with the same shoreline-smooth collision response the
/// player enjoys: axis-separated sliding, then diagonal deflection along cliffs.
fn step_with_collision(map: &LevelWalkability, pos: Vec2, move_vec: Vec2) -> Vec2 {
    if move_vec == Vec2::ZERO {
        return Vec2::ZERO;
    }
    let full = pos + move_vec;
    if map.is_footprint_walkable(full) {
        return move_vec;
    }
    let mut slid = Vec2::ZERO;
    if map.is_footprint_walkable(Vec2::new(pos.x + move_vec.x, pos.y)) {
        slid.x = move_vec.x;
    }
    if map.is_footprint_walkable(Vec2::new(pos.x + slid.x, pos.y + move_vec.y)) {
        slid.y = move_vec.y;
    }
    if slid.length_squared() > 1e-4 {
        return slid;
    }
    for sign in [
        std::f32::consts::FRAC_PI_4,
        -std::f32::consts::FRAC_PI_4,
    ] {
        let rotated = move_vec.rotate(Vec2::from_angle(sign)) * 0.75;
        if map.is_footprint_walkable(pos + rotated) {
            return rotated;
        }
    }
    Vec2::ZERO
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update_enemies(
    mut commands: Commands,
    time: Res<Time>,
    dialog: Option<Res<ActiveDialog>>,
    walkability: Option<Res<LevelWalkability>>,
    registry: Res<ItemRegistry>,
    mut ui_state: Option<ResMut<InventoryUiState>>,
    mut player: Query<
        (&mut Player, &Transform, Option<&Inventory>, Option<&mut CombatState>),
        Without<Enemy>,
    >,
    mut enemies: Query<(Entity, &mut Enemy, &mut Transform, &mut Sprite), Without<Player>>,
) {
    if dialog.is_some() {
        return;
    }
    let Ok((mut player, player_transform, inventory, mut combat_opt)) = player.single_mut() else {
        return;
    };
    let player_pos = player_transform.translation.truncate();

    // Pass 1: snapshot the pack so spotting spreads between nearby packmates
    let mut pack_positions = Vec::with_capacity(enemies.iter().len());
    let mut alarmed_spots = Vec::new();
    for (_, enemy, transform, _) in &enemies {
        let pos = transform.translation.truncate();
        pack_positions.push(pos);
        if enemy.mood == WolfMood::Chase || pos.distance(player_pos) <= AGGRO_RANGE {
            alarmed_spots.push(pos);
        }
    }

    for (_entity, mut enemy, mut transform, mut sprite) in &mut enemies {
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

        enemy.animation_timer.tick(time.delta());

        let pos = transform.translation.truncate();
        let distance = pos.distance(player_pos);

        // --- Mood transitions (aggro range, leash, pack alarm) ---
        match enemy.mood {
            WolfMood::Prowl => {
                let player_spotted = distance <= AGGRO_RANGE;
                let pack_alarm = alarmed_spots
                    .iter()
                    .any(|spot| spot.distance(pos) <= PACK_AGGRO_RADIUS);
                if player_spotted || pack_alarm {
                    enemy.mood = WolfMood::Chase;
                    spawn_aggro_ping(&mut commands, pos);
                }
            }
            WolfMood::Chase => {
                if distance > GIVE_UP_RANGE || pos.distance(enemy.home) > LEASH_RANGE {
                    enemy.mood = WolfMood::Return;
                }
            }
            WolfMood::Return => {
                if distance <= REAGGRO_RANGE {
                    enemy.mood = WolfMood::Chase;
                    spawn_aggro_ping(&mut commands, pos);
                } else if pos.distance(enemy.home) <= HOME_ARRIVE_RANGE {
                    enemy.mood = WolfMood::Prowl;
                    enemy.wander_target = enemy.home;
                    enemy.wander_timer = Timer::from_seconds(0.4, TimerMode::Once);
                }
            }
        }

        // --- Movement ---
        let mut move_vec = Vec2::ZERO;
        let mut in_melee = false;
        if enemy.mood == WolfMood::Chase && distance <= ATTACK_RANGE {
            in_melee = true;
        } else {
            let (target, speed_mul) = match enemy.mood {
                WolfMood::Prowl => {
                    enemy.wander_timer.tick(time.delta());
                    if enemy.wander_timer.just_finished()
                        || pos.distance(enemy.wander_target) <= 24.0
                    {
                        enemy.pick_wander_target();
                    }
                    (enemy.wander_target, WANDER_SPEED_MUL)
                }
                WolfMood::Chase => (player_pos, 1.0),
                WolfMood::Return => (enemy.home, RETURN_SPEED_MUL),
            };
            let to_target = target - pos;
            let target_distance = to_target.length();
            if target_distance > 1.0 {
                let step =
                    (ENEMY_SPEED * speed_mul * time.delta_secs()).min(target_distance);
                move_vec = to_target / target_distance * step;

                // Gentle separation so packmates fan out instead of stacking
                let mut separation = Vec2::ZERO;
                for other in &pack_positions {
                    let gap = pos.distance(*other);
                    if gap > 0.5 && gap < WOLF_SEPARATION {
                        separation += (pos - *other) / gap.max(1.0);
                    }
                }
                if separation != Vec2::ZERO {
                    move_vec += separation.normalize_or_zero() * step * 0.6;
                    if move_vec.length() > step {
                        move_vec = move_vec.normalize_or_zero() * step;
                    }
                }
            }
        }

        let applied = if let Some(map) = walkability.as_deref() {
            step_with_collision(map, pos, move_vec)
        } else {
            move_vec
        };
        if applied != Vec2::ZERO {
            transform.translation.x += applied.x;
            transform.translation.y += applied.y;
        }

        // --- Melee bite (only while actively chasing) ---
        if in_melee {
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
                    let mid = (player_pos + transform.translation.truncate()) * 0.5;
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
                    let armor = inventory.map_or(0.0, |inv| inv.total_armor(&registry));
                    let effective_damage = (ATTACK_DAMAGE - armor).max(1.0);
                    player.health.damage(effective_damage);
                    if takes_damage {
                        player.trigger_hurt();
                        spawn_hit_effect(
                            &mut commands,
                            player_pos,
                            Color::srgba(1.0, 0.32, 0.26, 1.0),
                        );
                    }
                }
            }
        }

        // --- Facing & animation (movement direction, or Cassian while circling) ---
        if let Some(atlas) = &mut sprite.texture_atlas {
            let facing = if applied.length_squared() > 0.01 {
                applied
            } else if in_melee {
                player_pos - pos
            } else {
                Vec2::ZERO
            };
            if facing != Vec2::ZERO {
                let row = if facing.x.abs() > facing.y.abs() {
                    if facing.x > 0.0 {
                        1
                    } else {
                        2
                    }
                } else if facing.y > 0.0 {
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
}
