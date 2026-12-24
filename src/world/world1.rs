use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;

pub fn prepare_level(
    commands: &mut Commands,
    tilemap: Entity,
    storage: &mut TileStorage,
    size: TilemapSize,
) {
    for y in 0..size.y {
        for x in 0..size.x {
            let position = TilePos { x, y };
            // The original layer used Morton order for the first three tiles.
            let texture_index = match (x, y) {
                (0, 0) | (0, 1) => 2,
                (1, 0) => 64,
                _ => 0,
            };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_legacy_map_tiles() {
        let mut app = App::new();
        app.add_systems(Startup, |mut commands: Commands| {
            let size = TilemapSize { x: 10, y: 10 };
            let tilemap = commands.spawn_empty().id();
            let mut storage = TileStorage::empty(size);
            prepare_level(&mut commands, tilemap, &mut storage, size);
            commands.entity(tilemap).insert(storage);
        });
        app.update();

        let world = app.world_mut();
        let mut maps = world.query::<(Entity, &TileStorage)>();
        let map = maps.single(world).unwrap().0;
        let mut query = world.query::<(Entity, &TilePos, &TileTextureIndex, &TilemapId)>();
        let (_, storage) = maps.get(world, map).unwrap();
        let tiles: Vec<_> = query.iter(world).collect();
        assert_eq!(tiles.len(), 100);
        for (entity, position, texture, tilemap_id) in tiles {
            let expected = match (position.x, position.y) {
                (0, 0) | (0, 1) => 2,
                (1, 0) => 64,
                _ => 0,
            };
            assert_eq!(texture.0, expected);
            assert_eq!(tilemap_id.0, map);
            assert_eq!(storage.get(position), Some(entity));
        }
    }
}
