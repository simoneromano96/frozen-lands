mod texture_filters;
mod world1;

use std::path::PathBuf;

use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;

/// A system to spawn a player with a default health and name.
/// Takes asset_server which Loads assets from the filesystem on background threads
fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut map_query: MapQuery,
) {
    let mut farmland_tileset = PathBuf::new();
    farmland_tileset.push("tiles");
    farmland_tileset.push("farmland_64x64.png");

    let texture_handle = asset_server.load(farmland_tileset);
    // let texture_handle = asset_server.load("tiles.png");

    let layer_settings = LayerSettings::new(
        MapSize(1, 1),
        ChunkSize(10, 10),
        TileSize(64.0, 64.0),
        TextureSize(2048.0, 2752.0),
    );

    let center = layer_settings.get_pixel_center();
    println!("{center:?}");

    // Creates a new layer builder with a layer entity.
    let (mut layer_builder, layer_entity) =
        LayerBuilder::new(&mut commands, layer_settings, 0u16, 0u16);

    world1::prepare_level(&mut layer_builder, &mut commands);

    // Create map entity and component:
    let map_entity = commands.spawn().id();
    let mut map = Map::new(0u16, map_entity);

    // Required to keep track of layers for a map internally.
    map.add_layer(&mut commands, 0u16, layer_entity);

    map_query.build_layer(&mut commands, layer_builder, texture_handle);

    // Spawn Map
    // Required in order to use map_query to retrieve layers/tiles.
    commands
        .entity(map_entity)
        .insert(map);
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugin(TilemapPlugin)
            .add_startup_system(setup)
            .add_system(texture_filters::set_texture_filters_to_nearest);
    }
}
