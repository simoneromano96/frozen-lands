use std::{
    collections::{HashMap, HashSet},
    io,
};

use bevy::{
    asset::{io::Reader, AssetLoader, LoadContext},
    prelude::*,
    reflect::TypePath,
};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum TileKind {
    Ground,
    Road,
    Floor,
    Water,
    Wall,
    Roof,
    Door,
    Structure,
    Foliage,
    Furniture,
    Rug,
    Prop,
    Void,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct TileMetadata {
    pub index: u32,
    pub name: String,
    pub kind: TileKind,
    pub walkable: bool,
    #[allow(dead_code)]
    pub description: String,
}

#[derive(Asset, Clone, TypePath, Debug, Deserialize)]
pub(crate) struct TilesetDefinition {
    pub id: String,
    #[allow(dead_code)]
    pub name: String,
    pub texture: String,
    #[allow(dead_code)]
    pub tile_size: [u32; 2],
    pub columns: u32,
    pub rows: u32,
    pub tiles: Vec<TileMetadata>,
}

impl TilesetDefinition {
    pub(crate) fn validate(&self) -> Result<(), io::Error> {
        if self.id.trim().is_empty() || self.texture.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "tileset needs non-empty id and texture path",
            ));
        }
        if self.columns == 0 || self.rows == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "tileset columns and rows must be non-zero",
            ));
        }
        let max_tiles = self.columns.saturating_mul(self.rows);
        let mut indices = HashSet::new();
        let mut names = HashSet::new();
        for tile in &self.tiles {
            if tile.index >= max_tiles {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "tileset '{}': tile '{}' index {} out of bounds (max {})",
                        self.id,
                        tile.name,
                        tile.index,
                        max_tiles - 1
                    ),
                ));
            }
            if tile.name.trim().is_empty() || !names.insert(&tile.name) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("tileset '{}': duplicate or empty tile name '{}'", self.id, tile.name),
                ));
            }
            if !indices.insert(tile.index) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("tileset '{}': duplicate tile index {}", self.id, tile.index),
                ));
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn index_by_name(&self, name: &str) -> Option<u32> {
        self.tiles.iter().find(|t| t.name == name).map(|t| t.index)
    }

    pub(crate) fn metadata_by_index(&self, index: u32) -> Option<&TileMetadata> {
        self.tiles.iter().find(|t| t.index == index)
    }

    pub(crate) fn lookup_table(&self) -> HashMap<&str, u32> {
        self.tiles.iter().map(|t| (t.name.as_str(), t.index)).collect()
    }
}

pub(crate) fn parse_tileset(bytes: &[u8]) -> Result<TilesetDefinition, io::Error> {
    let def = ron::de::from_bytes::<TilesetDefinition>(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    def.validate()?;
    Ok(def)
}

#[derive(Default, TypePath)]
pub(crate) struct TilesetDefinitionLoader;

impl AssetLoader for TilesetDefinitionLoader {
    type Asset = TilesetDefinition;
    type Settings = ();
    type Error = io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        parse_tileset(&bytes)
    }

    fn extensions(&self) -> &[&str] {
        &["tileset.ron"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exterior_and_interior_tileset_manifests() {
        let ext = parse_tileset(include_bytes!(
            "../../assets/tiles/frostland_exterior.tileset.ron"
        ))
        .unwrap();
        assert_eq!(ext.id, "frostland_exterior");
        assert_eq!(ext.index_by_name("viking_door"), Some(36));
        assert_eq!(ext.metadata_by_index(16).map(|t| t.walkable), Some(false));
        assert_eq!(ext.metadata_by_index(20).map(|t| t.walkable), Some(true));
        assert_eq!(ext.tiles.len(), 64);

        let intr = parse_tileset(include_bytes!(
            "../../assets/tiles/viking_interior.tileset.ron"
        ))
        .unwrap();
        assert_eq!(intr.id, "viking_interior");
        assert_eq!(intr.index_by_name("hearth_fire"), Some(25));
        assert_eq!(intr.index_by_name("door_exit_arch"), Some(20));
        assert_eq!(intr.metadata_by_index(0).map(|t| t.walkable), Some(true));
        assert_eq!(intr.metadata_by_index(25).map(|t| t.walkable), Some(false));
        assert_eq!(intr.tiles.len(), 48);
    }

    #[test]
    fn rejects_out_of_bounds_and_duplicate_tiles() {
        let raw = include_str!("../../assets/tiles/viking_interior.tileset.ron")
            .replace("index: 47,", "index: 99,");
        assert!(parse_tileset(raw.as_bytes()).is_err());

        let dup = include_str!("../../assets/tiles/viking_interior.tileset.ron")
            .replace("name: \"plank_floor_knot\"", "name: \"plank_floor\"");
        assert!(parse_tileset(dup.as_bytes()).is_err());
    }
}
