use bevy::prelude::*;

use super::enemy;
use super::tilemap;

fn ground(x: u32, y: u32) -> Option<u32> {
    let grass = match (x * 11 + y * 7) % 13 {
        0 => 0,
        1 => 1,
        2 => 3,
        _ => 2,
    };
    Some(grass)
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
    tilemap::spawn_test_layer(commands, farmland.clone(), 0.0, ground);
    tilemap::spawn_test_layer(commands, farmland.clone(), 0.1, arena);

    let layout = enemy::wolf_layout(layouts);
    for (x, y) in [
        (-260.0, 180.0),
        (260.0, 180.0),
        (-260.0, -180.0),
        (260.0, -180.0),
    ] {
        enemy::spawn_wolf(commands, farmland.clone(), layout.clone(), x, y);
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

#[cfg(test)]
mod tests {
    use super::enemy::{update_enemies, Enemy, ATTACK_RANGE};
    use super::*;
    use crate::{
        player::{Attackable, Health, Player},
        GameLevel,
    };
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
            .spawn((
                Player::new(&GameLevel::Ron("levels/intro.ron".into())),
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
