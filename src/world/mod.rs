mod enemy;
mod level;
mod test_level;
mod tilemap;

use crate::{player::Player, GameLevel};
use bevy::asset::{AssetApp, LoadState};
use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::TilemapPlugin;

use level::{EntityKind, LevelDefinition, LevelDefinitionLoader};

#[derive(Resource)]
struct PendingWorldLevel {
    definition: Handle<LevelDefinition>,
    path: String,
}

#[derive(Resource)]
struct ActiveWorldLevel {
    _definition: Handle<LevelDefinition>,
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    level: Res<GameLevel>,
) {
    match level.as_ref() {
        GameLevel::Ron(path) => {
            commands.insert_resource(PendingWorldLevel {
                definition: asset_server.load(path.clone()),
                path: path.clone(),
            });
        }
        GameLevel::Test => test_level::prepare_level(
            &mut commands,
            asset_server.load(enemy::WOLF_TEXTURE_PATH),
            &mut layouts,
        ),
    }
}

fn setup_loaded_world(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    definitions: Res<Assets<LevelDefinition>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut player: Query<&mut Transform, With<Player>>,
    pending: Option<Res<PendingWorldLevel>>,
) {
    let Some(pending) = pending else {
        return;
    };

    if let Some(definition) = definitions.get(&pending.definition) {
        info!(
            "Loaded level '{}' from '{}' with metadata {:?}",
            definition.title, pending.path, definition.metadata
        );
        tilemap::render_level(&mut commands, &asset_server, definition);
        commands.spawn((
            Text::new(format!("{}\n{}", definition.title, definition.introduction)),
            Node {
                position_type: PositionType::Absolute,
                top: px(12),
                right: px(12),
                max_width: px(420),
                padding: UiRect::all(px(8)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
        ));
        let wolf_layout = definition
            .entities
            .iter()
            .any(|entity| matches!(entity.kind, EntityKind::Wolf))
            .then(|| enemy::wolf_layout(&mut layouts));
        let wolf_texture = wolf_layout
            .as_ref()
            .map(|_| asset_server.load(enemy::WOLF_TEXTURE_PATH));
        for entity in &definition.entities {
            let position = Vec3::new(
                (entity.x as f32 + 0.5 - definition.size[0] as f32 / 2.0)
                    * definition.tile_size[0] as f32,
                (entity.y as f32 + 0.5 - definition.size[1] as f32 / 2.0)
                    * definition.tile_size[1] as f32,
                0.0,
            );
            match entity.kind {
                EntityKind::PlayerSpawn => match player.single_mut() {
                    Ok(mut transform) => {
                        transform.translation.x = position.x;
                        transform.translation.y = position.y;
                    }
                    Err(error) => error!("Unable to place level player spawn: {error}"),
                },
                EntityKind::Wolf => match (&wolf_texture, &wolf_layout) {
                    (Some(texture), Some(layout)) => enemy::spawn_wolf(
                        &mut commands,
                        texture.clone(),
                        layout.clone(),
                        position.x,
                        position.y,
                    ),
                    _ => error!("Unable to initialize wolf entity from level data"),
                },
            }
        }
        commands.insert_resource(ActiveWorldLevel {
            _definition: pending.definition.clone(),
        });
        commands.remove_resource::<PendingWorldLevel>();
    } else if let LoadState::Failed(error) = asset_server.load_state(pending.definition.id()) {
        error!("Failed to load level '{}': {error}", pending.path);
        commands.remove_resource::<PendingWorldLevel>();
    }
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<LevelDefinition>()
            .register_asset_loader(LevelDefinitionLoader)
            .add_plugins(TilemapPlugin)
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    setup_loaded_world,
                    enemy::update_enemies.after(crate::player::attack),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy_ecs_tilemap::prelude::TileStorage;
    use std::time::Duration;

    #[test]
    fn loads_the_ron_world_once_and_keeps_the_hard_coded_test_level() {
        let mut test_app = App::new();
        test_app
            .add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .init_asset::<LevelDefinition>()
            .register_asset_loader(LevelDefinitionLoader)
            .insert_resource(GameLevel::Test)
            .add_systems(Startup, setup)
            .add_systems(Update, setup_loaded_world);
        test_app.update();
        let world = test_app.world_mut();
        let mut maps = world.query::<&TileStorage>();
        assert_eq!(maps.iter(world).count(), 2);
        let mut enemies = world.query::<&enemy::Enemy>();
        assert_eq!(enemies.iter(world).count(), 4);
        assert!(world.get_resource::<PendingWorldLevel>().is_none());

        let mut world_app = App::new();
        world_app
            .add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .init_asset::<LevelDefinition>()
            .register_asset_loader(LevelDefinitionLoader)
            .insert_resource(GameLevel::Ron("levels/intro.ron".into()))
            .add_systems(Startup, setup)
            .add_systems(Update, setup_loaded_world);
        world_app.world_mut().spawn((
            Player::new(&GameLevel::Ron("levels/intro.ron".into())),
            Transform::default(),
        ));

        for _ in 0..200 {
            world_app.update();
            let world = world_app.world_mut();
            let mut maps = world.query::<&TileStorage>();
            if maps.iter(world).count() == 5 {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }

        let world = world_app.world_mut();
        let mut maps = world.query::<&TileStorage>();
        assert_eq!(maps.iter(world).count(), 5);
        let mut wolves = world.query::<&enemy::Enemy>();
        assert_eq!(wolves.iter(world).count(), 2);
        let mut players = world.query_filtered::<&Transform, With<Player>>();
        let player = players.single(world).unwrap();
        assert_eq!(player.translation.x, 32.0);
        assert_eq!(player.translation.y, -32.0);
        assert!(world.get_resource::<PendingWorldLevel>().is_none());
        assert!(world.get_resource::<ActiveWorldLevel>().is_some());

        for _ in 0..3 {
            world_app.update();
        }
        let world = world_app.world_mut();
        let mut maps = world.query::<&TileStorage>();
        assert_eq!(maps.iter(world).count(), 5);
        let mut wolves = world.query::<&enemy::Enemy>();
        assert_eq!(wolves.iter(world).count(), 2);
    }
}
