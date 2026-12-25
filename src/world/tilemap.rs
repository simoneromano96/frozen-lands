use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;

use super::level::{LevelDefinition, TileLayer};

fn spawn_layer(
    commands: &mut Commands,
    name: &str,
    texture: Handle<Image>,
    depth: f32,
    size: TilemapSize,
    tile_size: TilemapTileSize,
    tile_at: impl Fn(u32, u32) -> Option<u32>,
) {
    let tilemap = commands.spawn(Name::new(name.to_string())).id();
    let mut storage = TileStorage::empty(size);
    for y in 0..size.y {
        for x in 0..size.x {
            if let Some(texture_index) = tile_at(x, y) {
                let position = TilePos { x, y };
                let tile = commands
                    .spawn(TileBundle {
                        position,
                        tilemap_id: TilemapId(tilemap),
                        texture_index: TileTextureIndex(texture_index),
                        ..default()
                    })
                    .id();
                storage.set(&position, tile);
            }
        }
    }

    commands.entity(tilemap).insert(TilemapBundle {
        grid_size: tile_size.into(),
        size,
        storage,
        texture: TilemapTexture::Single(texture),
        tile_size,
        anchor: TilemapAnchor::Center,
        transform: Transform::from_xyz(0.0, 0.0, depth),
        ..default()
    });
}

pub(super) fn spawn_test_layer(
    commands: &mut Commands,
    texture: Handle<Image>,
    depth: f32,
    tile_at: impl Fn(u32, u32) -> Option<u32>,
) {
    spawn_layer(
        commands,
        "test-layer",
        texture,
        depth,
        TilemapSize { x: 36, y: 26 },
        TilemapTileSize { x: 64.0, y: 64.0 },
        tile_at,
    );
}

fn spawn_definition_layer(
    commands: &mut Commands,
    asset_server: &AssetServer,
    definition: &LevelDefinition,
    layer: &TileLayer,
) {
    let size = TilemapSize {
        x: definition.size[0],
        y: definition.size[1],
    };
    let tile_size = TilemapTileSize {
        x: definition.tile_size[0] as f32,
        y: definition.tile_size[1] as f32,
    };
    let mut indices = vec![layer.fill; (size.x * size.y) as usize];
    for fill in &layer.fills {
        for y in fill.y..fill.y + fill.height {
            for x in fill.x..fill.x + fill.width {
                indices[(y * size.x + x) as usize] = Some(fill.index);
            }
        }
    }
    for tile in &layer.tiles {
        indices[(tile.y * size.x + tile.x) as usize] = Some(tile.index);
    }

    spawn_layer(
        commands,
        &layer.name,
        asset_server.load(&layer.texture),
        layer.depth,
        size,
        tile_size,
        |x, y| indices[(y * size.x + x) as usize],
    );
}

pub(super) fn render_level(
    commands: &mut Commands,
    asset_server: &AssetServer,
    definition: &LevelDefinition,
) {
    for layer in &definition.layers {
        spawn_definition_layer(commands, asset_server, definition, layer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::{AssetApp, AssetPlugin};

    #[test]
    fn renders_layers_and_tile_indices_from_the_level_definition() {
        let mut definition =
            super::super::level::parse_level(include_bytes!("../../assets/levels/intro.ron"))
                .unwrap();
        definition.layers[1]
            .fills
            .push(super::super::level::TileFill {
                x: 0,
                y: 0,
                width: 2,
                height: 2,
                index: 77,
            });
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .add_systems(
                Startup,
                move |mut commands: Commands, assets: Res<AssetServer>| {
                    render_level(&mut commands, &assets, &definition);
                },
            );
        app.update();

        let world = app.world_mut();
        let mut maps = world.query::<(&Name, &TileStorage, &Transform, &TilemapAnchor)>();
        let layers: Vec<_> = maps.iter(world).collect();
        assert_eq!(layers.len(), 5);
        assert!(layers
            .iter()
            .all(|(_, _, _, anchor)| **anchor == TilemapAnchor::Center));

        let tile = |name: &str, x, y| {
            let (_, storage, _, _) = layers
                .iter()
                .find(|(layer_name, _, _, _)| layer_name.as_str() == name)
                .unwrap();
            storage
                .get(&TilePos { x, y })
                .map(|entity| world.get::<TileTextureIndex>(entity).unwrap().0)
        };

        assert_eq!(tile("ground", 0, 0), Some(0));
        assert_eq!(tile("ground", 1, 0), Some(2));
        assert_eq!(tile("dirt", 9, 12), Some(68));
        assert_eq!(tile("dirt", 1, 1), Some(77));
        assert_eq!(tile("river", 24, 0), Some(50));
        assert_eq!(tile("crops", 9, 7), Some(142));
        assert_eq!(tile("forest", 24, 12), Some(173));
        assert_eq!(tile("forest", 13, 14), Some(240));
    }
}
