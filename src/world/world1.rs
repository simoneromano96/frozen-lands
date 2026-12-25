use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;

const SIZE: TilemapSize = TilemapSize { x: 36, y: 26 };
const FARMLAND_COLUMNS: u32 = 32;
const FOREST_COLUMNS: u32 = 26;

use super::level::{DecorationKind, LevelDefinition, TreeGroupKind};

fn atlas(column: u32, row: u32, columns: u32) -> u32 {
    row * columns + column
}

pub(super) fn ground(x: u32, y: u32) -> Option<u32> {
    let grass = match (x * 11 + y * 7) % 13 {
        0 => 0,
        1 => 1,
        2 => 3,
        _ => 2,
    };
    Some(atlas(grass, 0, FARMLAND_COLUMNS))
}

fn dirt(x: u32, y: u32, level: &LevelDefinition) -> Option<u32> {
    let tile = if level.road.contains(x, y) {
        let row = if level.road_caps.iter().any(|cap| cap.contains(x, y)) {
            2
        } else {
            3 - (y - level.road.y)
        };
        Some((4, row))
    } else if level.camp.contains(x, y) {
        Some((3 + x - level.camp.x, 2))
    } else if level.farm.contains(x, y) {
        let column = if x == level.farm.x {
            3
        } else if x == level.farm.x + level.farm.width - 1 {
            5
        } else {
            4
        };
        let in_camp_columns = (level.camp.x..level.camp.x + level.camp.width).contains(&x);
        let row = if y == level.farm.y + level.farm.height - 1 && !in_camp_columns {
            1
        } else if y == level.farm.y {
            3
        } else {
            2
        };
        Some((column, row))
    } else {
        None
    };
    tile.map(|(column, row)| atlas(column, row, FARMLAND_COLUMNS))
}

fn river(x: u32, y: u32, level: &LevelDefinition) -> Option<u32> {
    level
        .river
        .contains(x, y)
        .then(|| atlas(23 + x - level.river.x, 1, FOREST_COLUMNS))
}

fn crops(x: u32, y: u32, level: &LevelDefinition) -> Option<u32> {
    let x = x as i32 - level.farm.x as i32;
    let y = y as i32 - level.farm.y as i32;
    let tile = match (x, y) {
        (1 | 3 | 5, 1) => Some((14, 5)),
        (1 | 3 | 5, 2) => Some((14, 4)),
        (2 | 4, 1) => Some((14, 3)),
        (2 | 4, 2) => Some((29, 2)),
        (-1, 1) => Some((6, 4)),
        (-1, 2) => Some((7, 4)),
        _ => None,
    };
    tile.map(|(column, row)| atlas(column, row, FARMLAND_COLUMNS))
}

fn forest_objects(x: u32, y: u32, level: &LevelDefinition) -> Option<u32> {
    if level.river.contains(x, y) && level.road.contains(x, y) {
        return Some(atlas(17, 6, FOREST_COLUMNS));
    }

    // Sprite sheet rows run downwards, while tilemap coordinates run upwards.
    for group in &level.tree_groups {
        if (group.x..group.x + 3).contains(&x) && (group.y..group.y + 4).contains(&y) {
            let (source_x, source_y) = match group.kind {
                TreeGroupKind::FrostPines => (0, 5),
                TreeGroupKind::Outpost => (6, 6),
            };
            return Some(atlas(
                source_x + x - group.x,
                source_y + 3 - (y - group.y),
                FOREST_COLUMNS,
            ));
        }
    }

    level.decorations.iter().find_map(|decoration| {
        if (decoration.x, decoration.y) != (x, y) {
            return None;
        }
        let (column, row) = match decoration.kind {
            DecorationKind::CampMarkerTop => (11, 3),
            DecorationKind::CampMarkerBase => (11, 4),
            DecorationKind::SupplyCache => (9, 4),
            DecorationKind::SnowyShrub => (9, 1),
        };
        Some(atlas(column, row, FOREST_COLUMNS))
    })
}

fn spawn_sized_layer(
    commands: &mut Commands,
    texture: Handle<Image>,
    depth: f32,
    size: TilemapSize,
    tile_at: impl Fn(u32, u32) -> Option<u32>,
) {
    let tilemap = commands.spawn_empty().id();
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

    let tile_size = TilemapTileSize { x: 64.0, y: 64.0 };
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

pub(super) fn spawn_layer(
    commands: &mut Commands,
    texture: Handle<Image>,
    depth: f32,
    tile_at: impl Fn(u32, u32) -> Option<u32>,
) {
    spawn_sized_layer(commands, texture, depth, SIZE, tile_at);
}

pub fn prepare_level(
    commands: &mut Commands,
    farmland: Handle<Image>,
    forest: Handle<Image>,
    definition: &LevelDefinition,
) {
    let size = TilemapSize {
        x: definition.size[0],
        y: definition.size[1],
    };
    spawn_sized_layer(commands, farmland.clone(), 0.0, size, ground);
    spawn_sized_layer(commands, farmland.clone(), 0.1, size, |x, y| {
        dirt(x, y, definition)
    });
    spawn_sized_layer(commands, forest.clone(), 0.2, size, |x, y| {
        river(x, y, definition)
    });
    spawn_sized_layer(commands, farmland, 0.3, size, |x, y| {
        crops(x, y, definition)
    });
    spawn_sized_layer(commands, forest, 1.0, size, |x, y| {
        forest_objects(x, y, definition)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_layered_level_with_camp_fields_road_and_river() {
        let definition =
            super::super::level::parse_level(include_bytes!("../../assets/levels/intro.ron"))
                .unwrap();
        let level_for_setup = definition.clone();
        let mut app = App::new();
        app.add_systems(Startup, move |mut commands: Commands| {
            prepare_level(
                &mut commands,
                Handle::default(),
                Handle::default(),
                &level_for_setup,
            );
        });
        app.update();

        let world = app.world_mut();
        let mut maps = world.query::<(&TileStorage, &Transform, &TilemapAnchor)>();
        let layers: Vec<_> = maps.iter(world).collect();
        assert_eq!(layers.len(), 5);
        assert!(layers
            .iter()
            .all(|(_, _, anchor)| **anchor == TilemapAnchor::Center));

        let layer = |depth: f32| {
            layers
                .iter()
                .find(|(_, transform, _)| transform.translation.z == depth)
                .unwrap()
                .0
        };
        let tile = |storage: &TileStorage, x, y| {
            storage
                .get(&TilePos { x, y })
                .map(|entity| world.get::<TileTextureIndex>(entity).unwrap().0)
        };

        for y in 0..definition.size[1] {
            for x in 0..definition.size[0] {
                assert!(tile(layer(0.0), x, y).is_some());
            }
            assert!(tile(layer(0.2), definition.river.x + 1, y).is_some());
        }
        for x in 0..definition.size[0] {
            assert!(tile(layer(0.1), x, definition.road.y + 1).is_some());
        }
        for y in definition.camp.y - 1..=definition.road.y {
            assert!(tile(layer(0.1), 9, y).is_some());
        }
        assert_eq!(tile(layer(1.0), 13, 17), Some(atlas(6, 6, FOREST_COLUMNS)));
        assert_eq!(tile(layer(1.0), 15, 14), Some(atlas(8, 9, FOREST_COLUMNS)));
        assert!(tile(layer(0.3), 9, 6).is_some());
        assert_eq!(tile(layer(0.1), 9, 8), Some(atlas(4, 2, FARMLAND_COLUMNS)));
        assert_eq!(tile(layer(0.1), 7, 8), Some(atlas(4, 1, FARMLAND_COLUMNS)));
        for x in definition.river.x..definition.river.x + definition.river.width {
            for y in definition.road.y..definition.road.y + definition.road.height {
                assert!(tile(layer(0.2), x, y).is_some());
                assert!(tile(layer(1.0), x, y).is_some());
            }
        }
        assert!(tile(layer(1.0), 18, 12).is_none());
    }
}
