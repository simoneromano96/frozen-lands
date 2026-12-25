use std::{
    collections::{HashMap, HashSet},
    io,
};

use bevy::{
    asset::{io::Reader, AssetLoader, LoadContext},
    prelude::*,
    reflect::TypePath,
};
use serde::{Deserialize, Serialize};

use super::{ClothingSlot, Handedness, ItemAttributes, WeaponStats};

/// Stable, data-driven identifier for an equipment item.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(transparent)]
pub struct ItemId(pub String);

impl ItemId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for ItemId {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ItemRole {
    Melee,
    Bow,
    Shield,
    Lantern,
}

impl ItemRole {
    pub const fn is_weapon(self) -> bool {
        matches!(self, Self::Melee | Self::Bow)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct WeaponStatsDef {
    pub range: f32,
    pub close_range: f32,
    pub cone_dot: f32,
    pub swing_duration: f32,
    pub swing_arc: f32,
    pub sprite_size: f32,
    pub damage: f64,
    pub spark_color: [f32; 4],
}

impl WeaponStatsDef {
    pub fn to_stats(&self) -> WeaponStats {
        WeaponStats {
            range: self.range,
            close_range: self.close_range,
            cone_dot: self.cone_dot,
            swing_duration: self.swing_duration,
            swing_arc: self.swing_arc,
            sprite_size: self.sprite_size,
            damage: self.damage,
            spark_color: Color::srgba(
                self.spark_color[0],
                self.spark_color[1],
                self.spark_color[2],
                self.spark_color[3],
            ),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct HandDefinition {
    pub handedness: Handedness,
    pub role: ItemRole,
    pub armor: f64,
    pub warmth: i32,
    pub reach_bonus: f32,
    pub weapon: Option<WeaponStatsDef>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ClothingDefinition {
    pub slot: ClothingSlot,
    pub armor: f64,
    pub warmth: i32,
    pub sheet: String,
}

#[derive(Clone, Debug, Deserialize)]
enum ItemKindRaw {
    Hand {
        handedness: Handedness,
        role: ItemRole,
        armor: f64,
        warmth: i32,
        reach_bonus: f32,
        weapon: Option<WeaponStatsDef>,
    },
    Clothing {
        slot: ClothingSlot,
        armor: f64,
        warmth: i32,
        sheet: String,
    },
}

impl From<ItemKindRaw> for ItemKind {
    fn from(raw: ItemKindRaw) -> Self {
        match raw {
            ItemKindRaw::Hand {
                handedness,
                role,
                armor,
                warmth,
                reach_bonus,
                weapon,
            } => Self::Hand(HandDefinition {
                handedness,
                role,
                armor,
                warmth,
                reach_bonus,
                weapon,
            }),
            ItemKindRaw::Clothing {
                slot,
                armor,
                warmth,
                sheet,
            } => Self::Clothing(ClothingDefinition {
                slot,
                armor,
                warmth,
                sheet,
            }),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(from = "ItemKindRaw")]
pub enum ItemKind {
    Hand(HandDefinition),
    Clothing(ClothingDefinition),
}

#[derive(Clone, Debug, Deserialize)]
pub struct ItemDefinition {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub description: String,
    pub icon: String,
    pub kind: ItemKind,
}

impl ItemDefinition {
    pub fn weapon_stats(&self) -> Option<WeaponStats> {
        match &self.kind {
            ItemKind::Hand(hand) => hand.weapon.as_ref().map(WeaponStatsDef::to_stats),
            ItemKind::Clothing(_) => None,
        }
    }

    pub fn armor(&self) -> f64 {
        match &self.kind {
            ItemKind::Hand(hand) => hand.armor,
            ItemKind::Clothing(clothing) => clothing.armor,
        }
    }

    pub fn warmth(&self) -> i32 {
        match &self.kind {
            ItemKind::Hand(hand) => hand.warmth,
            ItemKind::Clothing(clothing) => clothing.warmth,
        }
    }

    pub fn reach_bonus(&self) -> f32 {
        match &self.kind {
            ItemKind::Hand(hand) => hand.reach_bonus,
            ItemKind::Clothing(_) => 0.0,
        }
    }

    #[allow(dead_code)]
    pub fn handedness(&self) -> Option<Handedness> {
        match &self.kind {
            ItemKind::Hand(hand) => Some(hand.handedness),
            ItemKind::Clothing(_) => None,
        }
    }

    pub fn role(&self) -> Option<ItemRole> {
        match &self.kind {
            ItemKind::Hand(hand) => Some(hand.role),
            ItemKind::Clothing(_) => None,
        }
    }

    #[allow(dead_code)]
    pub fn clothing_slot(&self) -> Option<ClothingSlot> {
        match &self.kind {
            ItemKind::Clothing(clothing) => Some(clothing.slot),
            ItemKind::Hand(_) => None,
        }
    }

    pub fn sheet_path(&self) -> Option<&str> {
        match &self.kind {
            ItemKind::Clothing(clothing) => Some(clothing.sheet.as_str()),
            ItemKind::Hand(_) => None,
        }
    }

    pub fn attributes(&self) -> ItemAttributes {
        match self.weapon_stats() {
            Some(ws) => ItemAttributes {
                damage: ws.damage,
                range: ws.range,
                swing_arc: ws.swing_arc,
                swing_duration: ws.swing_duration,
                armor: self.armor(),
                warmth: self.warmth(),
                reach_bonus: self.reach_bonus(),
            },
            None => ItemAttributes {
                damage: 0.0,
                range: 0.0,
                swing_arc: 0.0,
                swing_duration: 0.0,
                armor: self.armor(),
                warmth: self.warmth(),
                reach_bonus: self.reach_bonus(),
            },
        }
    }
}

#[derive(Asset, Clone, TypePath, Debug, Deserialize)]
pub struct ItemCatalog {
    pub id: String,
    #[allow(dead_code)]
    pub name: String,
    pub items: Vec<ItemDefinition>,
}

impl ItemCatalog {
    pub fn validate(&self) -> Result<(), io::Error> {
        if self.id.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "item catalog needs a non-empty id",
            ));
        }
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        let mut icons = HashSet::new();
        for item in &self.items {
            if item.id.trim().is_empty() || !ids.insert(item.id.as_str()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "item catalog '{}': duplicate or empty item id '{}'",
                        self.id, item.id
                    ),
                ));
            }
            if item.name.trim().is_empty() || !names.insert(item.name.as_str()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "item catalog '{}': duplicate or empty item name '{}'",
                        self.id, item.name
                    ),
                ));
            }
            if item.short_name.trim().is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "item catalog '{}': item '{}' needs a non-empty short name",
                        self.id, item.id
                    ),
                ));
            }
            if item.icon.trim().is_empty() || !icons.insert(item.icon.as_str()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "item catalog '{}': duplicate or empty icon path for item '{}'",
                        self.id, item.id
                    ),
                ));
            }
            match &item.kind {
                ItemKind::Hand(hand) => {
                    if !hand.armor.is_finite() || hand.armor < 0.0 {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!(
                                "item catalog '{}': item '{}' has invalid armor",
                                self.id, item.id
                            ),
                        ));
                    }
                    if !hand.reach_bonus.is_finite() {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!(
                                "item catalog '{}': item '{}' has non-finite reach_bonus",
                                self.id, item.id
                            ),
                        ));
                    }
                    match hand.role {
                        ItemRole::Melee | ItemRole::Bow if hand.weapon.is_none() => {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                format!(
                                    "item catalog '{}': melee/bow item '{}' must define weapon stats",
                                    self.id, item.id
                                ),
                            ));
                        }
                        ItemRole::Shield | ItemRole::Lantern if hand.weapon.is_some() => {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                format!(
                                    "item catalog '{}': shield/lantern item '{}' cannot define weapon stats",
                                    self.id, item.id
                                ),
                            ));
                        }
                        _ => {}
                    }
                    if hand.role == ItemRole::Bow && hand.handedness != Handedness::TwoHanded {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!(
                                "item catalog '{}': bow item '{}' must be TwoHanded",
                                self.id, item.id
                            ),
                        ));
                    }
                    if let Some(weapon) = &hand.weapon {
                        for (field, value) in [
                            ("range", weapon.range),
                            ("close_range", weapon.close_range),
                            ("swing_duration", weapon.swing_duration),
                            ("swing_arc", weapon.swing_arc),
                            ("sprite_size", weapon.sprite_size),
                        ] {
                            if !value.is_finite() || value < 0.0 {
                                return Err(io::Error::new(
                                    io::ErrorKind::InvalidData,
                                    format!(
                                        "item catalog '{}': item '{}' has invalid {field}",
                                        self.id, item.id
                                    ),
                                ));
                            }
                        }
                        if !weapon.damage.is_finite() || weapon.damage < 0.0 {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                format!(
                                    "item catalog '{}': item '{}' has invalid damage",
                                    self.id, item.id
                                ),
                            ));
                        }
                        if !weapon.cone_dot.is_finite()
                            || !(0.0..=1.0).contains(&weapon.cone_dot)
                        {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                format!(
                                    "item catalog '{}': item '{}' has cone_dot outside 0..=1",
                                    self.id, item.id
                                ),
                            ));
                        }
                        if weapon
                            .spark_color
                            .iter()
                            .any(|c| !c.is_finite() || !(0.0..=1.0).contains(c))
                        {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                format!(
                                    "item catalog '{}': item '{}' has spark_color outside 0..=1",
                                    self.id, item.id
                                ),
                            ));
                        }
                    }
                }
                ItemKind::Clothing(clothing) => {
                    if clothing.sheet.trim().is_empty() {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!(
                                "item catalog '{}': clothing item '{}' needs a sheet path",
                                self.id, item.id
                            ),
                        ));
                    }
                    if !clothing.armor.is_finite() || clothing.armor < 0.0 {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!(
                                "item catalog '{}': clothing item '{}' has invalid armor",
                                self.id, item.id
                            ),
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

pub fn parse_item_catalog(bytes: &[u8]) -> Result<ItemCatalog, io::Error> {
    let catalog = ron::de::from_bytes::<ItemCatalog>(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    catalog.validate()?;
    Ok(catalog)
}

#[derive(Default, TypePath)]
pub struct ItemCatalogLoader;

impl AssetLoader for ItemCatalogLoader {
    type Asset = ItemCatalog;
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
        parse_item_catalog(&bytes)
    }

    fn extensions(&self) -> &[&str] {
        &["items.ron"]
    }
}

#[derive(Resource, Debug, Clone)]
pub struct ItemRegistry {
    items: HashMap<ItemId, ItemDefinition>,
    order: Vec<ItemId>,
    generation: u64,
}

impl Default for ItemRegistry {
    fn default() -> Self {
        Self::load_default()
    }
}

impl ItemRegistry {
    pub const EMBEDDED_CATALOG: &'static str =
        include_str!("../../assets/items/equipment.items.ron");

    /// Loads the core catalog synchronously so startup systems and headless tests
    /// have every built-in item available on frame 0. If an editable copy exists on
    /// disk at `assets/items/equipment.items.ron`, it overrides the embedded copy.
    pub fn load_default() -> Self {
        let embedded = parse_item_catalog(Self::EMBEDDED_CATALOG.as_bytes())
            .expect("embedded assets/items/equipment.items.ron must be valid");
        let catalog = match std::fs::read("assets/items/equipment.items.ron") {
            Ok(bytes) => match parse_item_catalog(&bytes) {
                Ok(catalog) => catalog,
                Err(error) => {
                    warn!(
                        "Failed to parse runtime equipment catalog: {error}; using embedded copy"
                    );
                    embedded
                }
            },
            Err(_) => embedded,
        };
        Self::from_catalog(&catalog)
    }

    pub fn from_catalog(catalog: &ItemCatalog) -> Self {
        let mut registry = Self {
            items: HashMap::new(),
            order: Vec::new(),
            generation: 0,
        };
        for def in &catalog.items {
            let id = ItemId::new(def.id.clone());
            registry.order.push(id.clone());
            registry.items.insert(id, def.clone());
        }
        registry
    }

    /// Merges a catalog (for example a level `item_packs` entry) into the registry.
    /// Later entries override earlier ones, which allows mod packs to retexture or
    /// rebalance built-in items.
    #[allow(dead_code)]
    pub fn merge_catalog(&mut self, catalog: &ItemCatalog) {
        for def in &catalog.items {
            let id = ItemId::new(def.id.clone());
            if self.items.contains_key(&id) {
                warn!(
                    "Item '{}' from catalog '{}' overrides an existing definition",
                    def.id, catalog.id
                );
            } else {
                self.order.push(id.clone());
            }
            self.items.insert(id, def.clone());
        }
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn get(&self, id: &ItemId) -> Option<&ItemDefinition> {
        self.items.get(id)
    }

    pub fn hand_def(&self, id: &ItemId) -> Option<&HandDefinition> {
        match &self.get(id)?.kind {
            ItemKind::Hand(hand) => Some(hand),
            ItemKind::Clothing(_) => None,
        }
    }

    pub fn clothing_def(&self, id: &ItemId) -> Option<&ClothingDefinition> {
        match &self.get(id)?.kind {
            ItemKind::Clothing(clothing) => Some(clothing),
            ItemKind::Hand(_) => None,
        }
    }

    pub fn all_ids(&self) -> &[ItemId] {
        &self.order
    }

    pub fn is_bow(&self, id: &ItemId) -> bool {
        self.get(id)
            .and_then(ItemDefinition::role)
            .is_some_and(|role| role == ItemRole::Bow)
    }

    pub fn is_shield(&self, id: &ItemId) -> bool {
        self.get(id)
            .and_then(ItemDefinition::role)
            .is_some_and(|role| role == ItemRole::Shield)
    }

    #[allow(dead_code)]
    pub fn is_lantern(&self, id: &ItemId) -> bool {
        self.get(id)
            .and_then(ItemDefinition::role)
            .is_some_and(|role| role == ItemRole::Lantern)
    }

    pub fn is_weapon(&self, id: &ItemId) -> bool {
        self.get(id)
            .and_then(ItemDefinition::role)
            .is_some_and(ItemRole::is_weapon)
    }

    pub fn handedness(&self, id: &ItemId) -> Option<Handedness> {
        self.hand_def(id).map(|hand| hand.handedness)
    }

    pub fn clothing_slot(&self, id: &ItemId) -> Option<ClothingSlot> {
        self.clothing_def(id).map(|clothing| clothing.slot)
    }

    pub fn weapon_stats(&self, id: &ItemId) -> WeaponStats {
        self.hand_def(id)
            .and_then(|hand| hand.weapon.as_ref())
            .map(WeaponStatsDef::to_stats)
            .unwrap_or_else(WeaponStats::unarmed)
    }

    pub fn name<'a>(&'a self, id: &'a ItemId) -> &'a str {
        self.get(id)
            .map(|def| def.name.as_str())
            .unwrap_or(id.0.as_str())
    }

    pub fn short_name<'a>(&'a self, id: &'a ItemId) -> &'a str {
        self.get(id)
            .map(|def| def.short_name.as_str())
            .unwrap_or(id.0.as_str())
    }

    pub fn description<'a>(&'a self, id: &'a ItemId) -> &'a str {
        self.get(id).map(|def| def.description.as_str()).unwrap_or("")
    }

    pub fn icon_path<'a>(&'a self, id: &'a ItemId) -> &'a str {
        self.get(id).map(|def| def.icon.as_str()).unwrap_or("")
    }

    pub fn slot_label(&self, id: &ItemId) -> String {
        match self.get(id).map(|def| &def.kind) {
            Some(ItemKind::Hand(hand)) => hand.handedness.badge().to_string(),
            Some(ItemKind::Clothing(clothing)) => clothing.slot.label().to_string(),
            None => "Unknown".to_string(),
        }
    }

    pub fn attributes(&self, id: &ItemId) -> ItemAttributes {
        self.get(id)
            .map(ItemDefinition::attributes)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::Inventory, GameLevel};

    fn test_registry() -> ItemRegistry {
        ItemRegistry::load_default()
    }

    fn asset_exists(rel_path: &str) -> bool {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join(rel_path)
            .exists()
    }

    fn custom_pack_ron() -> &'static str {
        r#"(
            id: "frostbound_arsenal",
            name: "Frostbound Arsenal",
            items: [
                (
                    id: "ice_reaver",
                    name: "Ice Reaver Greataxe",
                    short_name: "Ice Reaver (2H)",
                    description: "A frost-etched two-handed greataxe.",
                    icon: "items/axe_bearded.png",
                    kind: Hand(
                        handedness: TwoHanded,
                        role: Melee,
                        armor: 0.0,
                        warmth: 4,
                        reach_bonus: 0.0,
                        weapon: Some((
                            range: 118.0,
                            close_range: 76.0,
                            cone_dot: 0.3,
                            swing_duration: 0.22,
                            swing_arc: 1.3,
                            sprite_size: 62.0,
                            damage: 44.0,
                            spark_color: (0.5, 0.85, 1.0, 1.0),
                        )),
                    ),
                ),
                (
                    id: "frost_crown",
                    name: "Frostbound Crown",
                    short_name: "Frost Crown",
                    description: "A rimed iron circlet.",
                    icon: "items/icon_head_helm.png",
                    kind: Clothing(
                        slot: Helmet,
                        armor: 4.0,
                        warmth: 20,
                        sheet: "player/clothing/head_helm.png",
                    ),
                ),
            ],
        )"#
    }

    #[test]
    fn equipment_catalog_parses_validates_and_references_existing_assets() {
        let catalog = parse_item_catalog(ItemRegistry::EMBEDDED_CATALOG.as_bytes()).unwrap();
        assert_eq!(catalog.id, "equipment");
        assert_eq!(catalog.items.len(), 22);

        let registry = test_registry();
        assert_eq!(registry.all_ids().len(), 22);

        let frostbrand = ItemId::new("frostbrand");
        assert_eq!(registry.name(&frostbrand), "Frostbrand Longsword");
        assert_eq!(registry.short_name(&frostbrand), "Frostbrand");
        assert_eq!(registry.handedness(&frostbrand), Some(Handedness::MainHand));
        assert!(registry.is_weapon(&frostbrand));
        assert!(!registry.is_bow(&frostbrand));
        let stats = registry.weapon_stats(&frostbrand);
        assert_eq!(stats.damage, 25.0);
        assert_eq!(stats.range, 96.0);
        assert_eq!(stats.swing_duration, 0.15);
        assert_eq!(stats.swing_arc, 0.9);
        assert_eq!(stats.sprite_size, 52.0);

        let claymore = ItemId::new("ember_claymore");
        assert_eq!(registry.handedness(&claymore), Some(Handedness::TwoHanded));
        assert_eq!(registry.weapon_stats(&claymore).damage, 52.0);
        assert_eq!(registry.get(&claymore).unwrap().warmth(), 6);

        let bow = ItemId::new("nordic_hunting_bow");
        assert!(registry.is_bow(&bow));
        assert_eq!(registry.weapon_stats(&bow).range, 360.0);

        let oak_shield = ItemId::new("nordic_oak_shield");
        assert!(registry.is_shield(&oak_shield));
        assert_eq!(registry.get(&oak_shield).unwrap().armor(), 3.5);
        assert_eq!(registry.get(&oak_shield).unwrap().warmth(), 2);

        let lantern = ItemId::new("frost_lantern");
        assert!(registry.is_lantern(&lantern));
        assert_eq!(registry.get(&lantern).unwrap().reach_bonus(), 8.0);
        assert_eq!(registry.name(&lantern), "Azurine Hearth Lantern");

        let bearcloak = ItemId::new("crimson_bearcloak");
        assert_eq!(registry.clothing_slot(&bearcloak), Some(ClothingSlot::OuterLayer));
        assert_eq!(registry.get(&bearcloak).unwrap().armor(), 2.5);
        assert_eq!(registry.get(&bearcloak).unwrap().warmth(), 30);
        assert_eq!(
            registry.get(&bearcloak).unwrap().sheet_path(),
            Some("player/clothing/outer_crimson.png")
        );

        for id in registry.all_ids() {
            let def = registry.get(id).unwrap();
            assert!(asset_exists(&def.icon), "missing icon {}", def.icon);
            if let Some(sheet) = def.sheet_path() {
                assert!(asset_exists(sheet), "missing sheet {sheet}");
            }
        }
    }

    #[test]
    fn catalog_validation_rejects_bad_definitions() {
        // Duplicate ids
        let dup = ItemRegistry::EMBEDDED_CATALOG.replace(
            "id: \"viking_bearded_axe\"",
            "id: \"frostbrand\"",
        );
        assert!(parse_item_catalog(dup.as_bytes()).is_err());

        // Empty icon path
        let empty_icon = ItemRegistry::EMBEDDED_CATALOG.replace(
            "icon: \"items/sword_frostbrand.png\"",
            "icon: \"\"",
        );
        assert!(parse_item_catalog(empty_icon.as_bytes()).is_err());

        // Empty clothing sheet path
        let empty_sheet = ItemRegistry::EMBEDDED_CATALOG.replace(
            "sheet: \"player/clothing/outer_crimson.png\"",
            "sheet: \"\"",
        );
        assert!(parse_item_catalog(empty_sheet.as_bytes()).is_err());

        // Negative damage
        let negative_damage = ItemRegistry::EMBEDDED_CATALOG.replace(
            "damage: 25.0,",
            "damage: -5.0,",
        );
        assert!(parse_item_catalog(negative_damage.as_bytes()).is_err());

        // Out-of-range cone_dot
        let bad_cone = ItemRegistry::EMBEDDED_CATALOG.replace(
            "cone_dot: 0.5,",
            "cone_dot: 1.5,",
        );
        assert!(parse_item_catalog(bad_cone.as_bytes()).is_err());

        // Out-of-range spark color
        let bad_spark = ItemRegistry::EMBEDDED_CATALOG.replace(
            "spark_color: (0.58, 0.86, 1.0, 1.0),",
            "spark_color: (1.58, 0.86, 1.0, 1.0),",
        );
        assert!(parse_item_catalog(bad_spark.as_bytes()).is_err());

        // Melee without weapon stats
        let melee_no_weapon = ItemRegistry::EMBEDDED_CATALOG.replace(
            "weapon: Some((",
            "weapon: None, //",
        );
        // The replacement leaves the weapon block dangling, so this must fail too;
        // also test a structurally valid catalog directly.
        assert!(parse_item_catalog(melee_no_weapon.as_bytes()).is_err());

        // Direct structural validation cases
        let base_item = ItemDefinition {
            id: "bad".into(),
            name: "Bad".into(),
            short_name: "Bad".into(),
            description: "".into(),
            icon: "items/sword_frostbrand.png".into(),
            kind: ItemKind::Hand(HandDefinition {
                handedness: Handedness::MainHand,
                role: ItemRole::Melee,
                armor: 0.0,
                warmth: 0,
                reach_bonus: 0.0,
                weapon: None,
            }),
        };
        let catalog = ItemCatalog {
            id: "test".into(),
            name: "Test".into(),
            items: vec![base_item.clone()],
        };
        assert!(catalog.validate().is_err());

        let mut nan_weapon = base_item.clone();
        if let ItemKind::Hand(hand) = &mut nan_weapon.kind {
            hand.weapon = Some(WeaponStatsDef {
                range: 10.0,
                close_range: 5.0,
                cone_dot: 0.5,
                swing_duration: 0.2,
                swing_arc: 1.0,
                sprite_size: 32.0,
                damage: f64::NAN,
                spark_color: [1.0, 1.0, 1.0, 1.0],
            });
        }
        let catalog = ItemCatalog {
            id: "test".into(),
            name: "Test".into(),
            items: vec![nan_weapon],
        };
        assert!(catalog.validate().is_err());

        let shield_with_weapon = ItemDefinition {
            id: "bad_shield".into(),
            name: "Bad Shield".into(),
            short_name: "Bad Shield".into(),
            description: "".into(),
            icon: "items/shield_nordic_oak.png".into(),
            kind: ItemKind::Hand(HandDefinition {
                handedness: Handedness::OffHand,
                role: ItemRole::Shield,
                armor: 1.0,
                warmth: 0,
                reach_bonus: 0.0,
                weapon: Some(WeaponStatsDef {
                    range: 10.0,
                    close_range: 5.0,
                    cone_dot: 0.5,
                    swing_duration: 0.2,
                    swing_arc: 1.0,
                    sprite_size: 32.0,
                    damage: 1.0,
                    spark_color: [1.0, 1.0, 1.0, 1.0],
                }),
            }),
        };
        let catalog = ItemCatalog {
            id: "test".into(),
            name: "Test".into(),
            items: vec![shield_with_weapon],
        };
        assert!(catalog.validate().is_err());

        let bow_main_hand = ItemDefinition {
            id: "bad_bow".into(),
            name: "Bad Bow".into(),
            short_name: "Bad Bow".into(),
            description: "".into(),
            icon: "items/bow_nordic.png".into(),
            kind: ItemKind::Hand(HandDefinition {
                handedness: Handedness::MainHand,
                role: ItemRole::Bow,
                armor: 0.0,
                warmth: 0,
                reach_bonus: 0.0,
                weapon: Some(WeaponStatsDef {
                    range: 200.0,
                    close_range: 50.0,
                    cone_dot: 0.5,
                    swing_duration: 0.2,
                    swing_arc: 0.4,
                    sprite_size: 40.0,
                    damage: 20.0,
                    spark_color: [1.0, 1.0, 1.0, 1.0],
                }),
            }),
        };
        let catalog = ItemCatalog {
            id: "test".into(),
            name: "Test".into(),
            items: vec![bow_main_hand],
        };
        assert!(catalog.validate().is_err());
    }

    #[test]
    fn custom_mod_pack_merges_and_equips_end_to_end() {
        let mut registry = test_registry();
        let before_generation = registry.generation();

        let catalog = parse_item_catalog(custom_pack_ron().as_bytes()).unwrap();
        registry.merge_catalog(&catalog);
        assert!(registry.generation() > before_generation);

        let axe = ItemId::new("ice_reaver");
        let crown = ItemId::new("frost_crown");
        assert_eq!(registry.all_ids().len(), 24);
        assert!(registry.get(&axe).is_some());
        assert_eq!(registry.weapon_stats(&axe).damage, 44.0);
        assert_eq!(registry.clothing_slot(&crown), Some(ClothingSlot::Helmet));

        let mut inv = Inventory::starter(&GameLevel::Test, &registry);
        inv.loot_items(&[axe.clone(), crown.clone()], &registry);
        assert_eq!(inv.equipped_hands.main_hand, Some(axe.clone()));
        assert_eq!(inv.equipped_clothing.helmet, Some(crown.clone()));

        let (weapon, stats) = inv.effective_weapon_stats(&registry);
        assert_eq!(weapon, Some(axe.clone()));
        assert_eq!(stats.damage, 44.0);
        assert_eq!(stats.range, 118.0);

        // Compare crown against the starter helmet (Frost Scarf: 0.5 armor / 14 warmth).
        let scarf = ItemId::new("frost_scarf");
        inv.loot_items(&[scarf.clone()], &registry);
        inv.toggle_equip(&scarf, &registry);
        let cmp = inv.compare_item(&crown, &registry);
        assert!(!cmp.is_equipped);
        assert_eq!(cmp.armor_delta, 3.5);
        assert_eq!(cmp.warmth_delta, 6);

        // Re-equip and check totals include the merged helmet + 2H axe warmth.
        inv.toggle_equip(&crown, &registry);
        // Test starter: Linen (0.5/10), Wool trousers (1.0/12), Fur boots (1.0/15)
        // plus Frost Crown (4.0/20) and Ice Reaver (0/4).
        assert_eq!(inv.total_armor(&registry), 6.5);
        assert_eq!(inv.total_warmth(&registry), 61);

        // Later catalogs override existing entries by id.
        let override_ron = custom_pack_ron().replace("damage: 44.0,", "damage: 60.0,");
        let override_catalog = parse_item_catalog(override_ron.as_bytes()).unwrap();
        registry.merge_catalog(&override_catalog);
        assert_eq!(registry.weapon_stats(&axe).damage, 60.0);
    }
}
