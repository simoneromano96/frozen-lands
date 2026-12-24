mod world1;

use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::TilemapPlugin;

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    let farmland = asset_server.load("tiles/farmland_64x64.png");
    let forest = asset_server.load("tiles/forest_64x64.png");
    world1::prepare_level(&mut commands, farmland, forest);
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(TilemapPlugin).add_systems(Startup, setup);
    }
}
