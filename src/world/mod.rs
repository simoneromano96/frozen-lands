mod world1;

use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    let texture = asset_server.load("tiles/farmland_64x64.png");
    let size = TilemapSize { x: 10, y: 10 };
    let tilemap = commands.spawn_empty().id();
    let mut storage = TileStorage::empty(size);

    world1::prepare_level(&mut commands, tilemap, &mut storage, size);

    let tile_size = TilemapTileSize { x: 64.0, y: 64.0 };
    commands.entity(tilemap).insert(TilemapBundle {
        grid_size: tile_size.into(),
        size,
        storage,
        texture: TilemapTexture::Single(texture),
        tile_size,
        anchor: TilemapAnchor::BottomLeft,
        ..default()
    });
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(TilemapPlugin).add_systems(Startup, setup);
    }
}
