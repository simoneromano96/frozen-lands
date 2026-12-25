use bevy::prelude::*;

use super::{world1, AnimatedProp, PropAssets};
use crate::{
    inventory::{Chest, ChestKind, ClothingItem, Inventory, ItemId, SwordVariant},
    player::{spawn_hit_effect, Attackable, Health, Player, TrainingDummy},
};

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
    props: &PropAssets,
) {
    world1::spawn_layer(commands, farmland.clone(), 0.0, world1::ground);
    world1::spawn_layer(commands, farmland.clone(), 0.1, arena);

    // Weapons chest (both sword variants)
    commands.spawn((
        Sprite::from_atlas_image(
            props.weapons_chest_image.clone(),
            TextureAtlas {
                layout: props.chest_layout.clone(),
                index: 0,
            },
        ),
        Transform::from_xyz(-110.0, 64.0, 1.5),
        Chest {
            kind: ChestKind::Weapons,
            label: "Weapons Chest",
            contents: vec![
                ItemId::Weapon(SwordVariant::Frostbrand),
                ItemId::Weapon(SwordVariant::EmberClaymore),
            ],
            opened: false,
        },
    ));

    // Clothing chest (layered coats, headgear, inner chainmail, trousers & boots)
    commands.spawn((
        Sprite::from_atlas_image(
            props.clothing_chest_image.clone(),
            TextureAtlas {
                layout: props.chest_layout.clone(),
                index: 0,
            },
        ),
        Transform::from_xyz(110.0, 64.0, 1.5),
        Chest {
            kind: ChestKind::Clothing,
            label: "Clothing Chest",
            contents: vec![
                ItemId::Clothing(ClothingItem::FrostfurParka),
                ItemId::Clothing(ClothingItem::CrimsonBearcloak),
                ItemId::Clothing(ClothingItem::FrostScarf),
                ItemId::Clothing(ClothingItem::WolfpeltHood),
                ItemId::Clothing(ClothingItem::ChainmailHauberk),
                ItemId::Clothing(ClothingItem::RangerGreaves),
                ItemId::Clothing(ClothingItem::IronshodBoots),
            ],
            opened: false,
        },
    ));

    // Arena environmental props
    commands.spawn((
        Sprite::from_image(props.weapon_rack.clone()),
        Transform::from_xyz(-168.0, 74.0, 1.4),
    ));
    commands.spawn((
        Sprite::from_image(props.training_dummy.clone()),
        Transform::from_xyz(-172.0, 6.0, 1.45),
        Attackable,
        TrainingDummy::default(),
    ));
    commands.spawn((
        Sprite::from_image(props.outfit_stand.clone()),
        Transform::from_xyz(168.0, 74.0, 1.4),
    ));
    commands.spawn((
        Sprite::from_atlas_image(
            props.crates_barrels.clone(),
            TextureAtlas {
                layout: props.two_col_layout.clone(),
                index: 0,
            },
        ),
        Transform::from_xyz(168.0, 14.0, 1.4),
    ));

    // Four flickering stone braziers framing the central courtyard
    for (x, y) in [
        (-190.0, 125.0),
        (190.0, 125.0),
        (-190.0, -125.0),
        (190.0, -125.0),
    ] {
        commands.spawn((
            Sprite::from_atlas_image(
                props.brazier_image.clone(),
                TextureAtlas {
                    layout: props.brazier_layout.clone(),
                    index: 0,
                },
            ),
            Transform::from_xyz(x, y, 1.45),
            AnimatedProp {
                timer: Timer::from_seconds(0.14, TimerMode::Repeating),
                frames: 3,
            },
        ));
    }

    // Perimeter glacial crystals & frost barrels
    for (idx, (x, y)) in [
        (-340.0, 95.0),
        (340.0, 95.0),
        (-340.0, -95.0),
        (340.0, -95.0),
    ]
    .into_iter()
    .enumerate()
    {
        let (image, frame) = if idx % 2 == 0 {
            (props.ice_crystals.clone(), idx / 2 % 2)
        } else {
            (props.crates_barrels.clone(), 1)
        };
        commands.spawn((
            Sprite::from_atlas_image(
                image,
                TextureAtlas {
                    layout: props.two_col_layout.clone(),
                    index: frame,
                },
            ),
            Transform::from_xyz(x, y, 1.35),
        ));
    }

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
    mut player: Query<(&mut Player, &Transform, Option<&Inventory>), Without<Enemy>>,
    mut enemies: Query<(&mut Enemy, &mut Transform, &mut Sprite), Without<Player>>,
) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::interact_with_chests, player::Health, GameLevel};
    use std::time::Duration;

    #[test]
    fn arena_spawns_wolves_chests_props_and_ground() {
        let mut app = App::new();
        app.init_resource::<Assets<TextureAtlasLayout>>()
            .add_systems(
                Startup,
                |mut commands: Commands, mut layouts: ResMut<Assets<TextureAtlasLayout>>| {
                    let props = PropAssets::placeholder(&mut layouts);
                    prepare_level(&mut commands, Handle::default(), &mut layouts, &props);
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

        let mut chests = world.query::<(&Chest, &Sprite)>();
        let chests: Vec<_> = chests.iter(world).collect();
        assert_eq!(chests.len(), 2);
        let weapons = chests
            .iter()
            .find(|(c, _)| c.kind == ChestKind::Weapons)
            .unwrap();
        assert!(!weapons.0.opened);
        assert_eq!(weapons.1.texture_atlas.as_ref().unwrap().index, 0);
        assert!(weapons
            .0
            .contents
            .contains(&ItemId::Weapon(SwordVariant::Frostbrand)));
        assert!(weapons
            .0
            .contents
            .contains(&ItemId::Weapon(SwordVariant::EmberClaymore)));

        let clothing = chests
            .iter()
            .find(|(c, _)| c.kind == ChestKind::Clothing)
            .unwrap();
        assert!(!clothing.0.opened);
        assert_eq!(clothing.1.texture_atlas.as_ref().unwrap().index, 0);
        assert!(clothing.0.contents.len() >= 5);

        let mut dummies = world.query::<&TrainingDummy>();
        assert_eq!(dummies.iter(world).count(), 1);
        let mut braziers = world.query::<&AnimatedProp>();
        assert_eq!(braziers.iter(world).count(), 4);
        let mut maps = world.query::<&bevy_ecs_tilemap::prelude::TileStorage>();
        assert_eq!(maps.iter(world).count(), 2);
    }

    #[test]
    fn clothing_chest_transfers_items_and_auto_equips_empty_slots() {
        let mut app = App::new();
        app.init_resource::<Assets<TextureAtlasLayout>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(
                Startup,
                |mut commands: Commands, mut layouts: ResMut<Assets<TextureAtlasLayout>>| {
                    let props = PropAssets::placeholder(&mut layouts);
                    prepare_level(&mut commands, Handle::default(), &mut layouts, &props);
                },
            )
            .add_systems(Update, interact_with_chests);
        let player = app
            .world_mut()
            .spawn((
                Player::new(GameLevel::Test),
                Inventory::starter(GameLevel::Test),
                Transform::from_xyz(110.0, 20.0, 2.0),
            ))
            .id();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();

        let inv = app.world().get::<Inventory>(player).unwrap();
        assert!(inv.equipped_clothing.coat.is_some());
        assert!(inv.equipped_clothing.headgear.is_some());
        assert!(inv
            .items
            .contains(&ItemId::Clothing(ClothingItem::CrimsonBearcloak)));
        assert!(inv
            .items
            .contains(&ItemId::Clothing(ClothingItem::WolfpeltHood)));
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
    fn armor_reduces_enemy_damage_and_triggers_hurt_action() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_systems(Update, update_enemies);
        let player = app
            .world_mut()
            .spawn((
                Player::new(GameLevel::World),
                Inventory::starter(GameLevel::World),
                Transform::default(),
            ))
            .id();
        app.world_mut().spawn((
            Enemy::default(),
            Transform::from_xyz(ATTACK_RANGE, 0.0, 1.9),
            Sprite::from_atlas_image(Handle::default(), TextureAtlas::default()),
        ));
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(1));
        app.update();

        // World starter armor = 4.5 -> wolf bite (10.0) deals 5.5
        assert_eq!(
            app.world().get::<Player>(player).unwrap().health,
            Health::Finite(94.5)
        );
        assert!(matches!(
            app.world().get::<Player>(player).unwrap().action,
            Some(crate::player::PlayerAction::Hurt(_))
        ));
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
