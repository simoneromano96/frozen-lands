mod test_level;
mod world1;

use crate::GameLevel;
use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::TilemapPlugin;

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
            world1::prepare_level(&mut commands, farmland, forest);
        }
        GameLevel::Test => test_level::prepare_level(&mut commands, farmland, &mut layouts),
    }
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(TilemapPlugin)
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                test_level::update_enemies.after(crate::player::attack),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy_ecs_tilemap::prelude::TileStorage;

    #[test]
    fn setup_selects_the_requested_level() {
        for (level, expected_maps, expected_enemies) in
            [(GameLevel::World, 5, 0), (GameLevel::Test, 2, 4)]
        {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_asset::<Image>()
                .init_asset::<TextureAtlasLayout>()
                .insert_resource(level)
                .add_systems(Startup, setup);
            app.update();

            let world = app.world_mut();
            let mut maps = world.query::<&TileStorage>();
            assert_eq!(maps.iter(world).count(), expected_maps);
            let mut enemies = world.query::<&test_level::Enemy>();
            assert_eq!(enemies.iter(world).count(), expected_enemies);
        }
    }
}
