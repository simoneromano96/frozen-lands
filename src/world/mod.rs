mod level;
mod test_level;
mod world1;

use crate::GameLevel;
use bevy::asset::{AssetApp, LoadState};
use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::TilemapPlugin;

use level::{LevelDefinition, LevelDefinitionLoader};

const INTRO_LEVEL_PATH: &str = "levels/intro.ron";

#[derive(Resource)]
struct PendingWorldLevel {
    definition: Handle<LevelDefinition>,
    farmland: Handle<Image>,
    forest: Handle<Image>,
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
    let farmland = asset_server.load("tiles/frostland_farmland_64x64.png");
    match *level {
        GameLevel::World => {
            let forest = asset_server.load("tiles/frostland_forest_64x64.png");
            commands.insert_resource(PendingWorldLevel {
                definition: asset_server.load(INTRO_LEVEL_PATH),
                farmland,
                forest,
            });
        }
        GameLevel::Test => test_level::prepare_level(&mut commands, farmland, &mut layouts),
    }
}

fn setup_loaded_world(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    definitions: Res<Assets<LevelDefinition>>,
    pending: Option<Res<PendingWorldLevel>>,
) {
    let Some(pending) = pending else {
        return;
    };

    if let Some(definition) = definitions.get(&pending.definition) {
        world1::prepare_level(
            &mut commands,
            pending.farmland.clone(),
            pending.forest.clone(),
            definition,
        );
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
        commands.insert_resource(ActiveWorldLevel {
            _definition: pending.definition.clone(),
        });
        commands.remove_resource::<PendingWorldLevel>();
    } else if let LoadState::Failed(error) = asset_server.load_state(pending.definition.id()) {
        error!("Failed to load level '{INTRO_LEVEL_PATH}': {error}");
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
                    test_level::update_enemies.after(crate::player::attack),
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
        let mut enemies = world.query::<&test_level::Enemy>();
        assert_eq!(enemies.iter(world).count(), 4);
        assert!(world.get_resource::<PendingWorldLevel>().is_none());

        let mut world_app = App::new();
        world_app
            .add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .init_asset::<LevelDefinition>()
            .register_asset_loader(LevelDefinitionLoader)
            .insert_resource(GameLevel::World)
            .add_systems(Startup, setup)
            .add_systems(Update, setup_loaded_world);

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
        assert!(world.get_resource::<PendingWorldLevel>().is_none());
        assert!(world.get_resource::<ActiveWorldLevel>().is_some());

        for _ in 0..3 {
            world_app.update();
        }
        let world = world_app.world_mut();
        let mut maps = world.query::<&TileStorage>();
        assert_eq!(maps.iter(world).count(), 5);
    }
}
