use std::{collections::HashSet, io};

use bevy::{
    asset::{io::Reader, AssetLoader, LoadContext},
    prelude::*,
    reflect::TypePath,
};
use serde::Deserialize;
use std::collections::BTreeMap;

use crate::{
    inventory::{ItemId, ItemRegistry},
    quest::{NpcAppearance, QuestDefinition},
};

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct PaintedScene {
    #[serde(default)]
    pub background: String,
    pub walkmask: String,
    #[serde(default)]
    pub foreground: String,
    #[serde(default)]
    pub layers: Vec<PaintedLayer>,
    pub world_size: [f32; 2],
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct PaintedLayer {
    pub image: String,
    #[serde(default)]
    pub sort: LayerSort,
}

#[derive(Clone, Debug, Deserialize, Default, PartialEq)]
pub(crate) enum LayerSort {
    #[default]
    Background,
    Overlay,
    GroundLine(Vec<[f32; 2]>),
}

impl PaintedScene {
    /// Resolve legacy `background`/`foreground` shorthands and explicit
    /// `layers` into one ordered list of `(image path, sort mode)`.
    pub(crate) fn resolved_layers(&self) -> Vec<(String, LayerSort)> {
        let mut layers = Vec::new();
        if !self.background.trim().is_empty() {
            layers.push((self.background.clone(), LayerSort::Background));
        }
        for layer in &self.layers {
            layers.push((layer.image.clone(), layer.sort.clone()));
        }
        if !self.foreground.trim().is_empty() {
            layers.push((self.foreground.clone(), LayerSort::Overlay));
        }
        layers
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct LevelConnection {
    pub id: String,
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub target_level: String,
    pub target_spawn: [f32; 2],
    #[serde(default)]
    pub auto_enter: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct NpcDefinition {
    pub id: String,
    pub name: String,
    pub role: String,
    pub appearance: NpcAppearance,
    pub x: f32,
    pub y: f32,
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
    pub scene: Option<PaintedScene>,
    #[serde(default)]
    pub tilesets: Vec<String>,
    #[serde(default)]
    pub item_packs: Vec<String>,
    #[serde(default)]
    pub starter_items: Option<Vec<ItemId>>,
    #[serde(default)]
    pub size: [u32; 2],
    #[serde(default)]
    pub tile_size: [u32; 2],
    #[serde(default)]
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
    /// Convert level-authored coordinates into centered Bevy 2D world coordinates.
    /// - For painted scenes: top-left image pixels `(x, y)` inside `world_size`.
    /// - For legacy tilemaps: tile coordinates `(x, y)` inside `size × tile_size`.
    pub(crate) fn point_to_world(&self, x: f32, y: f32) -> Vec2 {
        if let Some(scene) = &self.scene {
            Vec2::new(x - scene.world_size[0] * 0.5, scene.world_size[1] * 0.5 - y)
        } else {
            Vec2::new(
                (x + 0.5 - self.size[0] as f32 * 0.5) * self.tile_size[0] as f32,
                (y + 0.5 - self.size[1] as f32 * 0.5) * self.tile_size[1] as f32,
            )
        }
    }

    fn in_bounds(&self, x: f32, y: f32) -> bool {
        if !x.is_finite() || !y.is_finite() || x < 0.0 || y < 0.0 {
            return false;
        }
        if let Some(scene) = &self.scene {
            x <= scene.world_size[0] && y <= scene.world_size[1]
        } else {
            x < self.size[0] as f32 && y < self.size[1] as f32
        }
    }

    pub(crate) fn validate(&self) -> Result<(), io::Error> {
        if let Some(scene) = &self.scene {
            if scene.walkmask.trim().is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "painted scene requires a non-empty walkmask path",
                ));
            }
            let (ww, wh) = (scene.world_size[0], scene.world_size[1]);
            if !ww.is_finite()
                || !wh.is_finite()
                || ww <= 0.0
                || wh <= 0.0
                || ww > 16384.0
                || wh > 16384.0
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "painted scene world_size must be finite and within (0, 16384]",
                ));
            }
            let layers = scene.resolved_layers();
            if layers.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "painted scene requires at least one layer",
                ));
            }
            let mut has_background = false;
            for (image, sort) in &layers {
                if image.trim().is_empty() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "painted scene layer image path cannot be empty",
                    ));
                }
                match sort {
                    LayerSort::Background => has_background = true,
                    LayerSort::Overlay => {},
                    LayerSort::GroundLine(points) => {
                        if points.is_empty()
                            || points.iter().any(|[x, y]| {
                                !x.is_finite()
                                    || !y.is_finite()
                                    || *x < 0.0
                                    || *y < 0.0
                                    || *x > ww
                                    || *y > wh
                            })
                        {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                "painted scene ground line needs at least one finite in-bounds point",
                            ));
                        }
                    },
                }
            }
            if !has_background {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "painted scene requires a background layer",
                ));
            }
        } else {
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
                    "level must define either a painted scene or at least one tile layer",
                ));
            }

            let mut names = HashSet::new();
            for layer in &self.layers {
                let has_source = layer.tileset.as_deref().is_some_and(|s| !s.trim().is_empty())
                    || layer.texture.as_deref().is_some_and(|s| !s.trim().is_empty());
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
                    tile.x >= width
                        || tile.y >= height
                        || (tile.index.is_none() && tile.tile.is_none())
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
        if self.entities.iter().any(|entity| !self.in_bounds(entity.x, entity.y)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "entity is outside the level bounds",
            ));
        }

        let mut conn_ids = HashSet::new();
        for conn in &self.connections {
            if conn.id.trim().is_empty()
                || conn.target_level.trim().is_empty()
                || !self.in_bounds(conn.x, conn.y)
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
            if npc.id.trim().is_empty() || !self.in_bounds(npc.x, npc.y) || !npc_ids.insert(&npc.id)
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

        if self.item_packs.iter().any(|pack| pack.trim().is_empty()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "item_packs entries must be non-empty asset paths",
            ));
        }

        Ok(())
    }

    /// Cross-validates every item reference in this level against the registry.
    /// Call after merging this level's `item_packs` into the registry.
    pub(crate) fn validate_against_catalog(
        &self,
        registry: &ItemRegistry,
    ) -> Result<(), io::Error> {
        for pack in &self.item_packs {
            if !asset_file_exists(pack) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("item pack '{pack}' does not exist under assets/"),
                ));
            }
        }
        let check = |id: &ItemId, context: &str| -> Result<(), io::Error> {
            if registry.get(id).is_none() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "level '{}': {context} references unknown item '{}'",
                        self.title,
                        id.as_str()
                    ),
                ));
            }
            Ok(())
        };
        if let Some(items) = &self.starter_items {
            for item in items {
                check(item, "starter_items")?;
            }
        }
        for entity in &self.entities {
            if let Some(items) = &entity.items {
                for item in items {
                    check(item, "entity items")?;
                }
            }
        }
        for quest in &self.quests {
            for reward in &quest.rewards {
                check(reward, &format!("quest '{}' reward", quest.id))?;
            }
        }
        Ok(())
    }
}

fn asset_file_exists(rel_path: &str) -> bool {
    std::path::Path::new("assets").join(rel_path).exists()
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(rel_path).exists()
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
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub items: Option<Vec<ItemId>>,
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

    #[test]
    fn level_cross_validation_catches_unknown_reward_and_pack_ids() {
        let registry = ItemRegistry::load_default();

        let unknown_reward = r#"(
            title: "Bad Reward",
            introduction: "",
            size: (4, 4),
            tile_size: (64, 64),
            layers: [(name: "g", texture: Some("tiles/frostland_exterior.png"), depth: 0.0, tiles: [])],
            entities: [(kind: PlayerSpawn, x: 0, y: 0)],
            quests: [(
                id: "q",
                title: "Q",
                summary: "",
                giver_npc: "n",
                objective: TalkToNpc(npc_id: "n"),
                offer_dialog: [],
                complete_dialog: [],
                rewards: ["not_a_real_item"],
            )],
        )"#;
        let def = parse_level(unknown_reward.as_bytes()).unwrap();
        assert!(def.validate_against_catalog(&registry).is_err());

        let unknown_chest_item = r#"(
            title: "Bad Chest",
            introduction: "",
            size: (4, 4),
            tile_size: (64, 64),
            layers: [(name: "g", texture: Some("tiles/frostland_exterior.png"), depth: 0.0, tiles: [])],
            entities: [
                (kind: PlayerSpawn, x: 0, y: 0),
                (kind: CampsiteChest, x: 1, y: 1, label: Some("Custom Chest"), items: Some(["ghost_sword"])),
            ],
        )"#;
        let def = parse_level(unknown_chest_item.as_bytes()).unwrap();
        assert!(def.validate_against_catalog(&registry).is_err());

        let missing_pack = r#"(
            title: "Missing Pack",
            introduction: "",
            size: (4, 4),
            tile_size: (64, 64),
            item_packs: ["items/does_not_exist.items.ron"],
            layers: [(name: "g", texture: Some("tiles/frostland_exterior.png"), depth: 0.0, tiles: [])],
            entities: [(kind: PlayerSpawn, x: 0, y: 0)],
        )"#;
        let def = parse_level(missing_pack.as_bytes()).unwrap();
        assert!(def.validate_against_catalog(&registry).is_err());

        for shipped in [
            include_str!("../../assets/levels/intro.ron"),
            include_str!("../../assets/levels/longhouse_interior.ron"),
        ] {
            let def = parse_level(shipped.as_bytes()).unwrap();
            def.validate_against_catalog(&registry)
                .expect("shipped level must resolve against core registry");
        }
    }

    #[test]
    fn validates_layered_painted_scenes_with_ground_lines() {
        let layered = r#"(
            title: "Layered Crossing",
            introduction: "Test",
            scene: Some((
                walkmask: "levels/walk.png",
                world_size: (800.0, 600.0),
                layers: [
                    (image: "levels/bg.png", sort: Background),
                    (image: "levels/fg.png", sort: GroundLine([(100.0, 400.0), (500.0, 300.0)])),
                    (image: "levels/overlay.png", sort: Overlay),
                ],
            )),
            entities: [(kind: PlayerSpawn, x: 400.0, y: 300.0)],
        )"#;
        let def = parse_level(layered.as_bytes()).unwrap();
        let scene = def.scene.as_ref().unwrap();
        let layers = scene.resolved_layers();
        assert_eq!(layers.len(), 3);
        assert_eq!(layers[0].1, LayerSort::Background);
        assert!(matches!(layers[1].1, LayerSort::GroundLine(_)));
        assert_eq!(layers[2].1, LayerSort::Overlay);

        let missing_background = r#"(
            title: "No Background",
            introduction: "",
            scene: Some((
                walkmask: "levels/walk.png",
                world_size: (800.0, 600.0),
                layers: [(image: "levels/fg.png", sort: Overlay)],
            )),
            entities: [(kind: PlayerSpawn, x: 400.0, y: 300.0)],
        )"#;
        assert!(parse_level(missing_background.as_bytes()).is_err());

        let bad_ground_line = r#"(
            title: "Bad Ground Line",
            introduction: "",
            scene: Some((
                walkmask: "levels/walk.png",
                world_size: (800.0, 600.0),
                layers: [
                    (image: "levels/bg.png", sort: Background),
                    (image: "levels/fg.png", sort: GroundLine([(100.0, 900.0)])),
                ],
            )),
            entities: [(kind: PlayerSpawn, x: 400.0, y: 300.0)],
        )"#;
        assert!(parse_level(bad_ground_line.as_bytes()).is_err());
    }

    #[test]
    fn validates_painted_scene_and_preserves_legacy_tilemap_levels() {
        let painted = r#"(
            title: "Painted Crossing",
            introduction: "Test",
            scene: Some((
                background: "levels/bg.png",
                walkmask: "levels/walk.png",
                world_size: (1920.0, 1440.0),
            )),
            entities: [(kind: PlayerSpawn, x: 400.0, y: 600.0)],
            connections: [(id: "door", label: "Enter", x: 300.0, y: 400.0, target_level: "levels/in.ron", target_spawn: (500.0, 700.0))],
        )"#;
        let def = parse_level(painted.as_bytes()).unwrap();
        assert_eq!(def.point_to_world(960.0, 720.0), Vec2::ZERO);
        assert_eq!(def.point_to_world(0.0, 0.0), Vec2::new(-960.0, 720.0));

        let bad_painted = r#"(
            title: "Bad Painted",
            introduction: "",
            scene: Some((
                background: "levels/bg.png",
                walkmask: "levels/walk.png",
                world_size: (800.0, 600.0),
            )),
            entities: [(kind: PlayerSpawn, x: 900.0, y: 100.0)],
        )"#;
        assert!(parse_level(bad_painted.as_bytes()).is_err());

        let legacy = r#"(
            title: "Legacy Tilemap",
            introduction: "",
            size: (4, 4),
            tile_size: (64, 64),
            layers: [(name: "g", texture: Some("tiles/frostland_exterior.png"), depth: 0.0, tiles: [(x: 1, y: 2, index: Some(0))])],
            entities: [(kind: PlayerSpawn, x: 1, y: 2)],
        )"#;
        assert!(parse_level(legacy.as_bytes()).is_ok());
    }
}
