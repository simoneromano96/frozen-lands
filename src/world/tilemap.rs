use std::collections::HashMap;

use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;

use super::{
    level::{LevelDefinition, TileLayer},
    tileset::{TileKind, TilesetDefinition},
    LevelScoped, LevelWalkability,
};

fn spawn_layer(
    commands: &mut Commands,
    name: &str,
    texture: Handle<Image>,
    depth: f32,
    size: TilemapSize,
    tile_size: TilemapTileSize,
    scale: Vec3,
    tile_at: impl Fn(u32, u32) -> Option<u32>,
) {
    let tilemap = commands.spawn((Name::new(name.to_string()), LevelScoped)).id();
    let mut storage = TileStorage::empty(size);
    for y in 0..size.y {
        for x in 0..size.x {
            if let Some(texture_index) = tile_at(x, y) {
                let position = TilePos { x, y };
                let tile = commands
                    .spawn((
                        TileBundle {
                            position,
                            tilemap_id: TilemapId(tilemap),
                            texture_index: TileTextureIndex(texture_index),
                            ..default()
                        },
                        LevelScoped,
                    ))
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
        transform: Transform::from_xyz(0.0, 0.0, depth).with_scale(scale),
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
        TilemapTileSize { x: 128.0, y: 128.0 },
        Vec3::new(0.5, 0.5, 1.0),
        tile_at,
    );
}

fn resolve_tile_index(
    index: Option<u32>,
    tile_name: Option<&str>,
    lookup: Option<&HashMap<&str, u32>>,
    layer_name: &str,
) -> Option<u32> {
    if let Some(idx) = index {
        return Some(idx);
    }
    let name = tile_name?;
    match lookup.and_then(|map| map.get(name).copied()) {
        Some(idx) => Some(idx),
        None => {
            error!("Unknown tile '{name}' in layer '{layer_name}'");
            None
        }
    }
}

fn resolve_layer(
    layer: &TileLayer,
    size: TilemapSize,
    tilesets: &HashMap<String, &TilesetDefinition>,
) -> (String, Option<Vec<Option<u32>>>, Option<String>) {
    let tileset = layer
        .tileset
        .as_deref()
        .and_then(|id| tilesets.get(id).copied());
    let texture_path = tileset
        .map(|ts| ts.texture.clone())
        .or_else(|| layer.texture.clone())
        .unwrap_or_default();
    let lookup = tileset.map(TilesetDefinition::lookup_table);

    let fill_index =
        resolve_tile_index(layer.fill, layer.fill_tile.as_deref(), lookup.as_ref(), &layer.name);
    let mut indices = vec![fill_index; (size.x * size.y) as usize];
    for fill in &layer.fills {
        let Some(idx) =
            resolve_tile_index(fill.index, fill.tile.as_deref(), lookup.as_ref(), &layer.name)
        else {
            continue;
        };
        for y in fill.y..fill.y + fill.height {
            for x in fill.x..fill.x + fill.width {
                indices[(y * size.x + x) as usize] = Some(idx);
            }
        }
    }
    for tile in &layer.tiles {
        let Some(idx) =
            resolve_tile_index(tile.index, tile.tile.as_deref(), lookup.as_ref(), &layer.name)
        else {
            continue;
        };
        indices[(tile.y * size.x + tile.x) as usize] = Some(idx);
    }
    (texture_path, Some(indices), layer.tileset.clone())
}

pub(super) fn render_level(
    commands: &mut Commands,
    asset_server: &AssetServer,
    definition: &LevelDefinition,
    tilesets: &HashMap<String, &TilesetDefinition>,
) -> LevelWalkability {
    let size = TilemapSize {
        x: definition.size[0],
        y: definition.size[1],
    };

    let mut walkable = vec![true; (size.x * size.y) as usize];
    let mut sorted_layers: Vec<&TileLayer> = definition.layers.iter().collect();
    sorted_layers.sort_by(|a, b| a.depth.total_cmp(&b.depth));

    for layer in sorted_layers {
        let (texture_path, indices_opt, tileset_id) = resolve_layer(layer, size, tilesets);
        let Some(indices) = indices_opt else {
            continue;
        };
        let ts_def = tileset_id
            .as_deref()
            .and_then(|id| tilesets.get(id).copied());

        // Apply walkability in depth order so bridges and doors override underlying water/walls.
        if let Some(ts) = ts_def {
            for (cell_idx, tile_opt) in indices.iter().enumerate() {
                if let Some(tile_idx) = tile_opt {
                    if let Some(meta) = ts.metadata_by_index(*tile_idx) {
                        if !meta.walkable {
                            walkable[cell_idx] = false;
                        } else if matches!(meta.kind, TileKind::Door | TileKind::Structure) {
                            walkable[cell_idx] = true;
                        }
                    }
                }
            }
        }

        let (tex_w, tex_h) = ts_def
            .map(|ts| (ts.tile_size[0] as f32, ts.tile_size[1] as f32))
            .unwrap_or((definition.tile_size[0] as f32, definition.tile_size[1] as f32));
        let tile_size = TilemapTileSize { x: tex_w, y: tex_h };
        let scale = Vec3::new(
            definition.tile_size[0] as f32 / tex_w,
            definition.tile_size[1] as f32 / tex_h,
            1.0,
        );

        spawn_layer(
            commands,
            &layer.name,
            asset_server.load(texture_path),
            layer.depth,
            size,
            tile_size,
            scale,
            |x, y| indices[(y * size.x + x) as usize],
        );
    }

    LevelWalkability {
        width: definition.size[0],
        height: definition.size[1],
        tile_w: definition.tile_size[0] as f32,
        tile_h: definition.tile_size[1] as f32,
        walkable,
    }
}
