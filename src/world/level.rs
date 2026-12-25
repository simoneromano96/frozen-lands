use bevy::{
    asset::{io::Reader, AssetLoader, LoadContext},
    prelude::*,
    reflect::TypePath,
};
use serde::Deserialize;
use std::{collections::BTreeMap, io};

#[derive(Asset, Clone, TypePath, Debug, Deserialize)]
pub(super) struct LevelDefinition {
    pub title: String,
    pub introduction: String,
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
    pub size: [u32; 2],
    pub tile_size: [u32; 2],
    pub layers: Vec<TileLayer>,
    pub entities: Vec<LevelEntity>,
}

impl LevelDefinition {
    fn validate(&self) -> Result<(), io::Error> {
        let (width, height) = (self.size[0], self.size[1]);
        if width == 0 || height == 0 || width > 128 || height > 128 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "level size must be between 1 and 128 tiles per axis",
            ));
        }
        if self.tile_size[0] == 0
            || self.tile_size[1] == 0
            || self.tile_size[0] > 1024
            || self.tile_size[1] > 1024
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "tile dimensions must be between 1 and 1024 pixels",
            ));
        }
        if self.layers.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "level must contain at least one tile layer",
            ));
        }

        let mut names = std::collections::HashSet::new();
        for layer in &self.layers {
            if layer.name.trim().is_empty()
                || layer.texture.trim().is_empty()
                || !layer.depth.is_finite()
                || !names.insert(&layer.name)
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "tile layers need unique names, a texture path, and a finite depth",
                ));
            }
            if layer.tiles.len() > (width * height) as usize {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("tile layer '{}' contains too many placements", layer.name),
                ));
            }
            if layer.fills.iter().any(|fill| {
                fill.width == 0
                    || fill.height == 0
                    || fill.x.saturating_add(fill.width) > width
                    || fill.y.saturating_add(fill.height) > height
            }) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "tile fill in '{}' is empty or outside the level bounds",
                        layer.name
                    ),
                ));
            }
            if layer
                .tiles
                .iter()
                .any(|tile| tile.x >= width || tile.y >= height)
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "tile placement in '{}' is outside the level bounds",
                        layer.name
                    ),
                ));
            }
        }

        let player_spawns = self
            .entities
            .iter()
            .filter(|entity| matches!(entity.kind, EntityKind::PlayerSpawn))
            .count();
        if player_spawns != 1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "level must contain exactly one player spawn",
            ));
        }
        if self
            .entities
            .iter()
            .any(|entity| entity.x >= width || entity.y >= height)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "entity is outside the level bounds",
            ));
        }

        Ok(())
    }
}

pub(super) fn parse_level(bytes: &[u8]) -> Result<LevelDefinition, io::Error> {
    let definition = ron::de::from_bytes::<LevelDefinition>(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    definition.validate()?;
    Ok(definition)
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct TileLayer {
    pub name: String,
    pub texture: String,
    pub depth: f32,
    pub fill: Option<u32>,
    #[serde(default)]
    pub fills: Vec<TileFill>,
    #[serde(default)]
    pub tiles: Vec<TilePlacement>,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct TileFill {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub index: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct TilePlacement {
    pub x: u32,
    pub y: u32,
    pub index: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct LevelEntity {
    pub kind: EntityKind,
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) enum EntityKind {
    PlayerSpawn,
    Wolf,
    CampsiteChest,
    WeaponsChest,
    ClothingChest,
    WeaponRack,
    OutfitStand,
    TrainingDummy,
    Brazier,
    Crate,
    Barrel,
    IceCrystal,
    IceCrystalAlt,
}

#[derive(Default, TypePath)]
pub(super) struct LevelDefinitionLoader;

impl AssetLoader for LevelDefinitionLoader {
    type Asset = LevelDefinition;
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
        parse_level(&bytes)
    }

    fn extensions(&self) -> &[&str] {
        &["ron"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_validates_the_external_intro_level() {
        let definition = parse_level(include_bytes!("../../assets/levels/intro.ron")).unwrap();
        assert_eq!(definition.title, "The Frozen Crossing");
        assert_eq!(definition.size, [36, 26]);
        assert_eq!(definition.layers.len(), 5);
        assert_eq!(definition.entities.len(), 14);
        assert!(definition
            .entities
            .iter()
            .any(|entity| matches!(entity.kind, EntityKind::CampsiteChest)));
        assert_eq!(definition.metadata["region"], "Frostland");
    }

    #[test]
    fn rejects_invalid_level_dimensions_and_missing_player_spawn() {
        let ron = include_str!("../../assets/levels/intro.ron")
            .replace("size: (36, 26)", "size: (0, 26)");
        assert!(parse_level(ron.as_bytes()).is_err());

        let ron = include_str!("../../assets/levels/intro.ron")
            .replace("(kind: PlayerSpawn, x: 18, y: 12),", "");
        assert!(parse_level(ron.as_bytes()).is_err());
    }

    #[test]
    fn rejects_tile_positions_outside_the_level() {
        let ron = include_str!("../../assets/levels/intro.ron")
            .replace("(x: 0, y: 0, index: 0)", "(x: 36, y: 0, index: 0)");
        assert!(parse_level(ron.as_bytes()).is_err());

        let mut definition = parse_level(include_bytes!("../../assets/levels/intro.ron")).unwrap();
        definition.layers[0].fills.push(TileFill {
            x: 35,
            y: 0,
            width: 2,
            height: 1,
            index: 12,
        });
        assert!(definition.validate().is_err());
    }
}
