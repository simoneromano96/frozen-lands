use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;

const SIZE: TilemapSize = TilemapSize { x: 36, y: 26 };
const FARMLAND_COLUMNS: u32 = 32;
const FOREST_COLUMNS: u32 = 26;
const RIVER_LEFT: u32 = 23;
const ROAD_BOTTOM: u32 = 11;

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

fn dirt(x: u32, y: u32) -> Option<u32> {
    let tile = if (ROAD_BOTTOM..=ROAD_BOTTOM + 2).contains(&y) {
        let row = if (y == ROAD_BOTTOM + 2 && (13..=15).contains(&x))
            || (y == ROAD_BOTTOM && (8..=10).contains(&x))
        {
            2
        } else {
            3 - (y - ROAD_BOTTOM)
        };
        Some((4, row))
    } else if (8..=10).contains(&x) && (9..=10).contains(&y) {
        Some((3 + x - 8, 2))
    } else if (6..=12).contains(&x) && (5..=8).contains(&y) {
        let column = if x == 6 {
            3
        } else if x == 12 {
            5
        } else {
            4
        };
        let row = if y == 8 && !(8..=10).contains(&x) {
            1
        } else if y == 5 {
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

fn river(x: u32, _y: u32) -> Option<u32> {
    (RIVER_LEFT..=RIVER_LEFT + 2)
        .contains(&x)
        .then(|| atlas(23 + x - RIVER_LEFT, 1, FOREST_COLUMNS))
}

fn crops(x: u32, y: u32) -> Option<u32> {
    let tile = match (x, y) {
        (7 | 9 | 11, 6) => Some((14, 5)),
        (7 | 9 | 11, 7) => Some((14, 4)),
        (8 | 10, 6) => Some((14, 3)),
        (8 | 10, 7) => Some((29, 2)),
        (5, 6) => Some((6, 4)),
        (5, 7) => Some((7, 4)),
        _ => None,
    };
    tile.map(|(column, row)| atlas(column, row, FARMLAND_COLUMNS))
}

fn forest_objects(x: u32, y: u32) -> Option<u32> {
    if (RIVER_LEFT..=RIVER_LEFT + 2).contains(&x) && (ROAD_BOTTOM..=ROAD_BOTTOM + 2).contains(&y) {
        return Some(atlas(17, 6, FOREST_COLUMNS));
    }

    // Sprite sheet rows run downwards, while tilemap coordinates run upwards.
    for (left, bottom, source_x, source_y) in [
        (13, 14, 6, 6),
        (2, 19, 0, 5),
        (6, 20, 0, 5),
        (18, 20, 0, 5),
        (28, 20, 0, 5),
        (32, 19, 0, 5),
        (1, 4, 0, 5),
        (14, 2, 0, 5),
        (19, 3, 0, 5),
        (28, 3, 0, 5),
        (32, 5, 0, 5),
    ] {
        if (left..left + 3).contains(&x) && (bottom..bottom + 4).contains(&y) {
            return Some(atlas(
                source_x + x - left,
                source_y + 3 - (y - bottom),
                FOREST_COLUMNS,
            ));
        }
    }

    match (x, y) {
        (18, 16) => Some(atlas(11, 3, FOREST_COLUMNS)),
        (18, 15) => Some(atlas(11, 4, FOREST_COLUMNS)),
        (20, 16) => Some(atlas(9, 4, FOREST_COLUMNS)),
        (10, 16) | (27, 16) | (30, 8) | (4, 10) => Some(atlas(9, 1, FOREST_COLUMNS)),
        _ => None,
    }
}

pub(super) fn spawn_layer(
    commands: &mut Commands,
    texture: Handle<Image>,
    depth: f32,
    tile_at: impl Fn(u32, u32) -> Option<u32>,
) {
    let tilemap = commands.spawn_empty().id();
    let mut storage = TileStorage::empty(SIZE);
    for y in 0..SIZE.y {
        for x in 0..SIZE.x {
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
        size: SIZE,
        storage,
        texture: TilemapTexture::Single(texture),
        tile_size,
        anchor: TilemapAnchor::Center,
        transform: Transform::from_xyz(0.0, 0.0, depth),
        ..default()
    });
}

pub fn prepare_level(commands: &mut Commands, farmland: Handle<Image>, forest: Handle<Image>) {
    spawn_layer(commands, farmland.clone(), 0.0, ground);
    spawn_layer(commands, farmland.clone(), 0.1, dirt);
    spawn_layer(commands, forest.clone(), 0.2, river);
    spawn_layer(commands, farmland, 0.3, crops);
    spawn_layer(commands, forest, 1.0, forest_objects);
}

pub(super) fn spawn_props(commands: &mut Commands, props: &super::PropAssets) {
    use crate::inventory::{Chest, ChestKind, ClothingItem, ItemId, SwordVariant};

    // Campsite chest beside the tent holding the alternate sword and heavy winter gear
    commands.spawn((
        Sprite::from_atlas_image(
            props.weapons_chest_image.clone(),
            TextureAtlas {
                layout: props.chest_layout.clone(),
                index: 0,
            },
        ),
        Transform::from_xyz(-224.0, 56.0, 1.5),
        Chest {
            kind: ChestKind::Weapons,
            label: "Campsite Chest",
            contents: vec![
                ItemId::Weapon(SwordVariant::EmberClaymore),
                ItemId::Clothing(ClothingItem::CrimsonBearcloak),
                ItemId::Clothing(ClothingItem::WolfpeltHood),
                ItemId::Clothing(ClothingItem::ChainmailHauberk),
                ItemId::Clothing(ClothingItem::RangerGreaves),
                ItemId::Clothing(ClothingItem::IronshodBoots),
            ],
            opened: false,
        },
    ));

    commands.spawn((
        Sprite::from_image(props.weapon_rack.clone()),
        Transform::from_xyz(-296.0, 112.0, 1.4),
    ));
    commands.spawn((
        Sprite::from_atlas_image(
            props.crates_barrels.clone(),
            TextureAtlas {
                layout: props.two_col_layout.clone(),
                index: 0,
            },
        ),
        Transform::from_xyz(-148.0, 112.0, 1.4),
    ));
    commands.spawn((
        Sprite::from_atlas_image(
            props.crates_barrels.clone(),
            TextureAtlas {
                layout: props.two_col_layout.clone(),
                index: 1,
            },
        ),
        Transform::from_xyz(-420.0, -240.0, 1.4),
    ));

    for (x, y) in [
        (-120.0, 64.0),
        (-320.0, 64.0),
        (310.0, 64.0),
        (310.0, -110.0),
    ] {
        commands.spawn((
            Sprite::from_atlas_image(
                props.brazier_image.clone(),
                TextureAtlas {
                    layout: props.brazier_layout.clone(),
                    index: 0,
                },
            ),
            Transform::from_xyz(x, y, 1.45),
            super::AnimatedProp {
                timer: Timer::from_seconds(0.14, TimerMode::Repeating),
                frames: 3,
            },
        ));
    }

    for (frame, (x, y)) in [
        (0, (290.0, 180.0)),
        (1, (515.0, 150.0)),
        (0, (290.0, -240.0)),
    ] {
        commands.spawn((
            Sprite::from_atlas_image(
                props.ice_crystals.clone(),
                TextureAtlas {
                    layout: props.two_col_layout.clone(),
                    index: frame,
                },
            ),
            Transform::from_xyz(x, y, 1.35),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_layered_level_with_camp_fields_road_and_river() {
        let mut app = App::new();
        app.add_systems(Startup, |mut commands: Commands| {
            prepare_level(&mut commands, Handle::default(), Handle::default());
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

        for y in 0..SIZE.y {
            for x in 0..SIZE.x {
                assert!(tile(layer(0.0), x, y).is_some());
            }
            assert!(tile(layer(0.2), RIVER_LEFT + 1, y).is_some());
        }
        for x in 0..SIZE.x {
            assert!(tile(layer(0.1), x, ROAD_BOTTOM + 1).is_some());
        }
        for y in 8..=ROAD_BOTTOM {
            assert!(tile(layer(0.1), 9, y).is_some());
        }
        assert_eq!(tile(layer(1.0), 13, 17), Some(atlas(6, 6, FOREST_COLUMNS)));
        assert_eq!(tile(layer(1.0), 15, 14), Some(atlas(8, 9, FOREST_COLUMNS)));
        assert!(tile(layer(0.3), 9, 6).is_some());
        for x in RIVER_LEFT..=RIVER_LEFT + 2 {
            for y in ROAD_BOTTOM..=ROAD_BOTTOM + 2 {
                assert!(tile(layer(0.2), x, y).is_some());
                assert!(tile(layer(1.0), x, y).is_some());
            }
        }
        assert!(tile(layer(1.0), 18, 12).is_none());
    }
}
