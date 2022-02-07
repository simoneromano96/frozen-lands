use bevy::prelude::Commands;
use bevy_ecs_tilemap::{LayerBuilder, Tile, TileBundle};

const TILEMAP_COLUMNS: u16 = 32;
const WORLD_DEFINITION: [u16; 3] = [2, 2, 2 * TILEMAP_COLUMNS];

pub fn prepare_level(layer_builder: &mut LayerBuilder<TileBundle>, commands: &mut Commands) {
    let mut index: usize = 0;

    layer_builder.for_each_tiles_mut(|tile_entity, tile_data| {
        // True here refers to tile visibility.
        *tile_data = Some(TileBundle {
            tile: Tile {
                texture_index: *WORLD_DEFINITION.get(index).unwrap_or(&0),
                visible: true,
                ..Default::default()
            },
            ..Default::default()
        });
        // Tile entity might not exist at this point so you'll need to create it.
        if tile_entity.is_none() {
            *tile_entity = Some(commands.spawn().id());
        }
        index += 1;
        commands.entity(tile_entity.unwrap());
    });
}
