use std::{collections::HashSet, io};

use bevy::{
    asset::{io::Reader, AssetLoader, LoadContext},
    prelude::*,
    reflect::TypePath,
};
use serde::Deserialize;
use std::collections::BTreeMap;

use crate::quest::{NpcAppearance, QuestDefinition};

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct LevelConnection {
    pub id: String,
    pub label: String,
    pub x: u32,
    pub y: u32,
    pub target_level: String,
    pub target_spawn: [u32; 2],
    #[serde(default)]
    pub auto_enter: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct NpcDefinition {
    pub id: String,
    pub name: String,
    pub role: String,
    pub appearance: NpcAppearance,
    pub x: u32,
    pub y: u32,
    #[serde(default)]
    pub greeting: Vec<String>,
    #[serde(default)]
    pub heals_player: bool,
}

#[derive(Asset, Clone, TypePath, Debug, Deserialize)]
pub(crate) struct LevelDefinition {
    pub title: String,
    pub introduction: String,
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
    #[serde(default)]
    pub tilesets: Vec<String>,
    pub size: [u32; 2],
    pub tile_size: [u32; 2],
    pub layers: Vec<TileLayer>,
    #[serde(default)]
    pub entities: Vec<LevelEntity>,
    #[serde(default)]
    pub connections: Vec<LevelConnection>,
    #[serde(default)]
    pub npcs: Vec<NpcDefinition>,
    #[serde(default)]
    pub quests: Vec<QuestDefinition>,
}

impl LevelDefinition {
    pub(crate) fn validate(&self) -> Result<(), io::Error> {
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

        let mut names = HashSet::new();
        for layer in &self.layers {
            let has_source = layer
                .tileset
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
                || layer
                    .texture
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty());
            if layer.name.trim().is_empty()
                || !has_source
                || !layer.depth.is_finite()
                || !names.insert(&layer.name)
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "tile layers need unique names, a tileset or texture path, and a finite depth",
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
                    || (fill.index.is_none() && fill.tile.is_none())
            }) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "tile fill in '{}' is empty, missing tile/index, or outside level bounds",
                        layer.name
                    ),
                ));
            }
            if layer.tiles.iter().any(|tile| {
                tile.x >= width || tile.y >= height || (tile.index.is_none() && tile.tile.is_none())
            }) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "tile placement in '{}' is missing tile/index or outside level bounds",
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

        let mut conn_ids = HashSet::new();
        for conn in &self.connections {
            if conn.id.trim().is_empty()
                || conn.target_level.trim().is_empty()
                || conn.x >= width
                || conn.y >= height
                || !conn_ids.insert(&conn.id)
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid level connection '{}'", conn.id),
                ));
            }
        }

        let mut npc_ids = HashSet::new();
        for npc in &self.npcs {
            if npc.id.trim().is_empty()
                || npc.x >= width
                || npc.y >= height
                || !npc_ids.insert(&npc.id)
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid NPC definition '{}'", npc.id),
                ));
            }
        }

        let mut quest_ids = HashSet::new();
        for q in &self.quests {
            if q.id.trim().is_empty() || q.title.trim().is_empty() || !quest_ids.insert(&q.id) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid quest definition '{}'", q.id),
                ));
            }
        }

        Ok(())
    }
}

pub(crate) fn parse_level(bytes: &[u8]) -> Result<LevelDefinition, io::Error> {
    let definition = ron::de::from_bytes::<LevelDefinition>(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    definition.validate()?;
    Ok(definition)
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct TileLayer {
    pub name: String,
    #[serde(default)]
    pub tileset: Option<String>,
    #[serde(default)]
    pub texture: Option<String>,
    pub depth: f32,
    #[serde(default)]
    pub fill: Option<u32>,
    #[serde(default)]
    pub fill_tile: Option<String>,
    #[serde(default)]
    pub fills: Vec<TileFill>,
    #[serde(default)]
    pub tiles: Vec<TilePlacement>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct TileFill {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub index: Option<u32>,
    #[serde(default)]
    pub tile: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct TilePlacement {
    pub x: u32,
    pub y: u32,
    #[serde(default)]
    pub index: Option<u32>,
    #[serde(default)]
    pub tile: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct LevelEntity {
    pub kind: EntityKind,
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) enum EntityKind {
    PlayerSpawn,
    Wolf,
    CampsiteChest,
    WeaponsChest,
    ClothingChest,
    HallArmoryChest,
    HallWardrobeChest,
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
pub(crate) struct LevelDefinitionLoader;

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
    fn rejects_invalid_level_dimensions_and_missing_player_spawn() {
        let ron = r#"(
            title: "Bad",
            introduction: "",
            size: (0, 10),
            tile_size: (64, 64),
            layers: [(name: "g", texture: Some("tiles/frostland_exterior.png"), depth: 0.0, tiles: [])],
            entities: [(kind: PlayerSpawn, x: 0, y: 0)],
        )"#;
        assert!(parse_level(ron.as_bytes()).is_err());

        let ron = r#"(
            title: "No Spawn",
            introduction: "",
            size: (4, 4),
            tile_size: (64, 64),
            layers: [(name: "g", texture: Some("tiles/frostland_exterior.png"), depth: 0.0, tiles: [])],
            entities: [],
        )"#;
        assert!(parse_level(ron.as_bytes()).is_err());
    }

    #[test]
    fn rejects_out_of_bounds_tiles_and_connections() {
        let ron = r#"(
            title: "OOB",
            introduction: "",
            size: (4, 4),
            tile_size: (64, 64),
            layers: [(name: "g", texture: Some("tiles/frostland_exterior.png"), depth: 0.0, tiles: [(x: 9, y: 0, index: Some(0))])],
            entities: [(kind: PlayerSpawn, x: 0, y: 0)],
        )"#;
        assert!(parse_level(ron.as_bytes()).is_err());

        let ron = r#"(
            title: "OOB Conn",
            introduction: "",
            size: (4, 4),
            tile_size: (64, 64),
            layers: [(name: "g", texture: Some("tiles/frostland_exterior.png"), depth: 0.0, tiles: [])],
            entities: [(kind: PlayerSpawn, x: 0, y: 0)],
            connections: [(id: "c", label: "Exit", x: 10, y: 0, target_level: "levels/intro.ron", target_spawn: (0, 0))],
        )"#;
        assert!(parse_level(ron.as_bytes()).is_err());
    }
}
