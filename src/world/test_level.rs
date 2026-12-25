use bevy::prelude::*;

use super::{enemy, tilemap, AnimatedProp, LevelScoped, PropAssets};
use crate::{
    inventory::{Chest, ChestKind, ItemId, ItemRegistry},
    player::{Attackable, TrainingDummy},
};

fn ground(x: u32, y: u32) -> Option<u32> {
    let snow = match (x * 11 + y * 7) % 13 {
        0 => 1,
        1 => 2,
        2 => 3,
        _ => 0,
    };
    Some(snow)
}

fn arena(x: u32, y: u32) -> Option<u32> {
    if !(8..=27).contains(&x) || !(6..=19).contains(&y) {
        return None;
    }
    if y == 19 {
        return Some(57);
    }
    if y == 6 {
        return Some(58);
    }
    if x == 8 {
        return Some(59);
    }
    if x == 27 {
        return Some(60);
    }
    Some(56)
}

pub(super) fn prepare_level(
    commands: &mut Commands,
    exterior_tiles: Handle<Image>,
    wolf_texture: Handle<Image>,
    layouts: &mut Assets<TextureAtlasLayout>,
    props: &PropAssets,
    registry: &ItemRegistry,
) {
    tilemap::spawn_test_layer(commands, exterior_tiles.clone(), 0.0, ground);
    tilemap::spawn_test_layer(commands, exterior_tiles, 0.1, arena);

    // Weapons & Shields chest (all 6 hand items: 1H, 2H, shields, lantern)
    commands.spawn((
        Sprite {
            custom_size: Some(Vec2::splat(64.0)),
            ..Sprite::from_atlas_image(
                props.weapons_chest_image.clone(),
                TextureAtlas {
                    layout: props.chest_layout.clone(),
                    index: 0,
                },
            )
        },
        Transform::from_xyz(-110.0, 64.0, 1.5),
        Chest {
            kind: ChestKind::Weapons,
            label: "Weapons Chest".into(),
            contents: registry
                .all_ids()
                .iter()
                .filter(|id| registry.hand_def(id).is_some())
                .cloned()
                .collect(),
            opened: false,
        },
        LevelScoped,
    ));

    // Clothing chest covering every wearable slot (Helmet, 3 Layers, Trousers, Gloves, Shoes)
    commands.spawn((
        Sprite {
            custom_size: Some(Vec2::splat(64.0)),
            ..Sprite::from_atlas_image(
                props.clothing_chest_image.clone(),
                TextureAtlas {
                    layout: props.chest_layout.clone(),
                    index: 0,
                },
            )
        },
        Transform::from_xyz(110.0, 64.0, 1.5),
        Chest {
            kind: ChestKind::Clothing,
            label: "Clothing Chest".into(),
            contents: [
                "wool_base_shirt",
                "quilted_doublet",
                "chainmail_hauberk",
                "frostfur_parka",
                "crimson_bearcloak",
                "ranger_greaves",
                "fur_mittens",
                "iron_gauntlets",
                "ironshod_boots",
                "frost_scarf",
                "wolfpelt_hood",
                "nordic_spangenhelm",
            ]
            .into_iter()
            .map(ItemId::new)
            .collect(),
            opened: false,
        },
        LevelScoped,
    ));

    commands.spawn((
        Sprite {
            custom_size: Some(Vec2::splat(64.0)),
            ..Sprite::from_image(props.weapon_rack.clone())
        },
        Transform::from_xyz(-172.0, 74.0, 1.4),
        LevelScoped,
    ));
    commands.spawn((
        Sprite {
            custom_size: Some(Vec2::splat(64.0)),
            ..Sprite::from_image(props.training_dummy.clone())
        },
        Transform::from_xyz(-172.0, 4.0, 1.45),
        Attackable,
        TrainingDummy::default(),
        LevelScoped,
    ));
    commands.spawn((
        Sprite {
            custom_size: Some(Vec2::splat(64.0)),
            ..Sprite::from_image(props.outfit_stand.clone())
        },
        Transform::from_xyz(172.0, 74.0, 1.4),
        LevelScoped,
    ));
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
        Transform::from_xyz(172.0, 12.0, 1.4),
        LevelScoped,
    ));

    for (x, y) in [
        (-190.0, 125.0),
        (190.0, 125.0),
        (-190.0, -125.0),
        (190.0, -125.0),
    ] {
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
            Transform::from_xyz(x, y, 1.45),
            AnimatedProp {
                timer: Timer::from_seconds(0.14, TimerMode::Repeating),
                frames: 3,
            },
            LevelScoped,
        ));
    }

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
            Sprite {
                custom_size: Some(Vec2::splat(64.0)),
                ..Sprite::from_atlas_image(
                    image,
                    TextureAtlas {
                        layout: props.two_col_layout.clone(),
                        index: frame,
                    },
                )
            },
            Transform::from_xyz(x, y, 1.35),
            LevelScoped,
        ));
    }

    let layout = enemy::wolf_layout(layouts);
    for (x, y) in [
        (-260.0, 180.0),
        (260.0, 180.0),
        (-260.0, -180.0),
        (260.0, -180.0),
    ] {
        enemy::spawn_wolf(commands, wolf_texture.clone(), layout.clone(), x, y);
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
        LevelScoped,
    ));
}

#[cfg(test)]
mod tests {
    use super::enemy::{update_enemies, Enemy, ATTACK_RANGE};
    use super::*;
    use crate::{
        inventory::{interact_with_chests, Inventory},
        player::{Health, Player},
        GameLevel,
    };
    use std::time::Duration;

    #[test]
    fn arena_spawns_wolves_chests_props_and_ground() {
        let reg = ItemRegistry::load_default();
        let mut app = App::new();
        app.init_resource::<Assets<TextureAtlasLayout>>()
            .add_systems(
                Startup,
                move |mut commands: Commands, mut layouts: ResMut<Assets<TextureAtlasLayout>>| {
                    let props = PropAssets::placeholder(&mut layouts);
                    prepare_level(
                        &mut commands,
                        Handle::default(),
                        Handle::default(),
                        &mut layouts,
                        &props,
                        &reg,
                    );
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
            assert_eq!(layout.textures[1].min, UVec2::new(128, 0));
            assert!(transform.translation.truncate().length() > ATTACK_RANGE);
        }

        let mut chests = world.query::<(&Chest, &Sprite)>();
        let chests: Vec<_> = chests.iter(world).collect();
        assert_eq!(chests.len(), 2);
        let weapons = chests
            .iter()
            .find(|(c, _)| c.kind == ChestKind::Weapons)
            .unwrap();
        assert_eq!(weapons.0.contents.len(), 7);
        let clothing = chests
            .iter()
            .find(|(c, _)| c.kind == ChestKind::Clothing)
            .unwrap();
        assert!(clothing.0.contents.len() >= 10);

        let mut maps = world.query::<&bevy_ecs_tilemap::prelude::TileStorage>();
        assert_eq!(maps.iter(world).count(), 2);
    }

    #[test]
    fn clothing_chest_transfers_items_and_auto_equips_empty_slots() {
        let reg = ItemRegistry::load_default();
        let startup_reg = reg.clone();
        let mut app = App::new();
        app.init_resource::<Assets<TextureAtlasLayout>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(reg.clone())
            .add_systems(
                Startup,
                move |mut commands: Commands, mut layouts: ResMut<Assets<TextureAtlasLayout>>| {
                    let props = PropAssets::placeholder(&mut layouts);
                    prepare_level(
                        &mut commands,
                        Handle::default(),
                        Handle::default(),
                        &mut layouts,
                        &props,
                        &startup_reg,
                    );
                },
            )
            .add_systems(Update, interact_with_chests);
        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Test),
                Inventory::starter(&GameLevel::Test, &reg),
                Transform::from_xyz(110.0, 20.0, 2.0),
            ))
            .id();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();

        let inv = app.world().get::<Inventory>(player).unwrap();
        assert!(inv.equipped_clothing.mid_layer.is_some());
        assert!(inv.equipped_clothing.outer_layer.is_some());
        assert!(inv.equipped_clothing.gloves.is_some());
        assert!(inv.equipped_clothing.helmet.is_some());
    }

    #[test]
    fn wolves_chase_and_attack_without_harming_infinite_health() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<ItemRegistry>()
            .add_systems(Update, update_enemies);
        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Ron("levels/intro.ron".into())),
                Transform::default(),
            ))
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
    }

    #[test]
    fn armor_reduces_enemy_damage_and_triggers_hurt_action() {
        let reg = ItemRegistry::load_default();
        let mut app = App::new();
        app.init_resource::<Time>()
            .insert_resource(reg.clone())
            .add_systems(Update, update_enemies);
        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Ron("levels/intro.ron".into())),
                Inventory::starter(&GameLevel::Ron("levels/intro.ron".into()), &reg),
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
        let reg = ItemRegistry::load_default();
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<crate::player::CursorWorldPos>()
            .init_resource::<crate::player::HoveredEnemy>()
            .insert_resource(reg.clone())
            .add_systems(
                Update,
                (
                    crate::player::update_cursor_world_pos,
                    crate::player::attack,
                    update_enemies,
                )
                    .chain(),
            );
        let mut inv = Inventory::starter(&GameLevel::Test, &reg);
        inv.loot_items(&[ItemId::new("ember_claymore")], &reg);
        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Ron("levels/intro.ron".into())),
                inv,
                crate::player::CombatState::default(),
                Transform::default(),
            ))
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
        // Point cursor directly on wolf and Left Click with Ember Claymore (52 DMG > 50 HP wolf!)
        app.world_mut()
            .resource_mut::<crate::player::CursorWorldPos>()
            .0 = Some(Vec2::new(0.0, -40.0));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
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

    #[test]
    fn right_click_parry_negates_damage_and_staggers_wolf() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<crate::player::CursorWorldPos>()
            .init_resource::<ItemRegistry>()
            .add_systems(
                Update,
                (crate::player::handle_parry_and_bow, update_enemies).chain(),
            );
        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Ron("levels/intro.ron".into())),
                crate::player::CombatState::default(),
                Transform::default(),
            ))
            .id();
        let wolf = app
            .world_mut()
            .spawn((
                Enemy::default(),
                Transform::from_xyz(ATTACK_RANGE, 0.0, 1.9),
                Sprite::from_atlas_image(Handle::default(), TextureAtlas::default()),
            ))
            .id();

        // Advance wolf windup close to attack
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(650));
        app.update();

        // Raise Right-Click parry right before wolf swings
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(150));
        app.update();

        // Wolf swung into parry: zero damage, wolf staggered!
        assert_eq!(
            app.world().get::<Player>(player).unwrap().health,
            Health::Finite(100.0)
        );
        assert!(app.world().get::<Enemy>(wolf).unwrap().is_staggered());

        // While staggered, another tick causes zero damage
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(800));
        app.update();
        assert_eq!(
            app.world().get::<Player>(player).unwrap().health,
            Health::Finite(100.0)
        );
    }
}
