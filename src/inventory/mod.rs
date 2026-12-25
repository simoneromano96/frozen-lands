pub(crate) mod ui;

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    player::{spawn_hit_effect, Player},
    quest::{ActiveDialog, QuestJournal},
    GameLevel,
};

pub const CHEST_INTERACT_RANGE: f32 = 84.0;
const NOTIFICATION_SECONDS: f32 = 3.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponStats {
    pub range: f32,
    pub close_range: f32,
    pub cone_dot: f32,
    pub swing_duration: f32,
    pub swing_arc: f32,
    pub sprite_size: f32,
    pub damage: f64,
    pub spark_color: Color,
}

impl WeaponStats {
    pub const fn unarmed() -> Self {
        Self {
            range: 72.0,
            close_range: 52.0,
            cone_dot: 0.5,
            swing_duration: 0.12,
            swing_arc: 0.7,
            sprite_size: 30.0,
            damage: 10.0,
            spark_color: Color::srgba(0.84, 0.94, 1.0, 0.95),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HandSlot {
    MainHand,
    OffHand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Handedness {
    MainHand,
    OffHand,
    TwoHanded,
}

impl Handedness {
    pub const fn badge(self) -> &'static str {
        match self {
            Self::MainHand => "1H Main",
            Self::OffHand => "Off Hand",
            Self::TwoHanded => "2H Weapon",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum HandItem {
    Frostbrand,
    VikingBeardedAxe,
    EmberClaymore,
    NordicHuntingBow,
    NordicOakShield,
    ValkyrieIronShield,
    FrostLantern,
}

impl HandItem {
    pub const ALL: [Self; 7] = [
        Self::Frostbrand,
        Self::VikingBeardedAxe,
        Self::EmberClaymore,
        Self::NordicHuntingBow,
        Self::NordicOakShield,
        Self::ValkyrieIronShield,
        Self::FrostLantern,
    ];

    pub const fn handedness(self) -> Handedness {
        match self {
            Self::Frostbrand | Self::VikingBeardedAxe => Handedness::MainHand,
            Self::EmberClaymore | Self::NordicHuntingBow => Handedness::TwoHanded,
            Self::NordicOakShield | Self::ValkyrieIronShield | Self::FrostLantern => {
                Handedness::OffHand
            }
        }
    }

    pub const fn is_bow(self) -> bool {
        matches!(self, Self::NordicHuntingBow)
    }

    pub const fn is_weapon(self) -> bool {
        matches!(
            self.handedness(),
            Handedness::MainHand | Handedness::TwoHanded
        )
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Frostbrand => "Frostbrand Longsword",
            Self::VikingBeardedAxe => "Viking Bearded Axe",
            Self::EmberClaymore => "Hearthfire Claymore",
            Self::NordicHuntingBow => "Nordic Hunting Bow",
            Self::NordicOakShield => "Nordic Oak Shield",
            Self::ValkyrieIronShield => "Valkyrie Iron Shield",
            Self::FrostLantern => "Azurine Hearth Lantern",
        }
    }

    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Frostbrand => "Frostbrand",
            Self::VikingBeardedAxe => "Bearded Axe",
            Self::EmberClaymore => "Claymore (2H)",
            Self::NordicHuntingBow => "Hunting Bow (2H)",
            Self::NordicOakShield => "Oak Shield",
            Self::ValkyrieIronShield => "Valkyrie Shield",
            Self::FrostLantern => "Frost Lantern",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Frostbrand => {
                "Swift crystalline blade tuned for nimble slashes and crisp reach."
            }
            Self::VikingBeardedAxe => {
                "Heavy Nordic bearded axe built for biting close-quarters cleaves."
            }
            Self::EmberClaymore => {
                "Massive two-handed rune claymore with a broad ember cleave and warm core."
            }
            Self::NordicHuntingBow => {
                "Recurve yew bow built for frostland hunts. Hold [Right Click] to draw, release or [Left Click] to loose an arrow."
            }
            Self::NordicOakShield => {
                "Painted pine-plank round shield bound in iron for sturdy defense."
            }
            Self::ValkyrieIronShield => {
                "Reinforced steel Viking shield inset with a protective Azurine core."
            }
            Self::FrostLantern => {
                "Warm storm lantern fueled by glowing Azurine — wards off chill and extends sight."
            }
        }
    }

    pub const fn icon_path(self) -> &'static str {
        match self {
            Self::Frostbrand => "items/sword_frostbrand.png",
            Self::VikingBeardedAxe => "items/axe_bearded.png",
            Self::EmberClaymore => "items/sword_ember_claymore.png",
            Self::NordicHuntingBow => "items/bow_nordic.png",
            Self::NordicOakShield => "items/shield_nordic_oak.png",
            Self::ValkyrieIronShield => "items/shield_valkyrie_iron.png",
            Self::FrostLantern => "items/offhand_frost_lantern.png",
        }
    }

    pub const fn weapon_stats(self) -> Option<WeaponStats> {
        match self {
            Self::Frostbrand => Some(WeaponStats {
                range: 96.0,
                close_range: 64.0,
                cone_dot: 0.5,
                swing_duration: 0.15,
                swing_arc: 0.9,
                sprite_size: 52.0,
                damage: 25.0,
                spark_color: Color::srgba(0.58, 0.86, 1.0, 1.0),
            }),
            Self::VikingBeardedAxe => Some(WeaponStats {
                range: 86.0,
                close_range: 62.0,
                cone_dot: 0.4,
                swing_duration: 0.18,
                swing_arc: 1.05,
                sprite_size: 54.0,
                damage: 32.0,
                spark_color: Color::srgba(0.76, 0.9, 1.0, 1.0),
            }),
            Self::EmberClaymore => Some(WeaponStats {
                range: 128.0,
                close_range: 80.0,
                cone_dot: 0.25,
                swing_duration: 0.24,
                swing_arc: 1.45,
                sprite_size: 66.0,
                damage: 52.0,
                spark_color: Color::srgba(1.0, 0.62, 0.22, 1.0),
            }),
            Self::NordicHuntingBow => Some(WeaponStats {
                range: 360.0,
                close_range: 64.0,
                cone_dot: 0.75,
                swing_duration: 0.20,
                swing_arc: 0.4,
                sprite_size: 48.0,
                damage: 42.0,
                spark_color: Color::srgba(0.76, 0.92, 1.0, 1.0),
            }),
            Self::NordicOakShield | Self::ValkyrieIronShield | Self::FrostLantern => None,
        }
    }

    pub const fn armor(self) -> f64 {
        match self {
            Self::Frostbrand
            | Self::VikingBeardedAxe
            | Self::EmberClaymore
            | Self::NordicHuntingBow => 0.0,
            Self::NordicOakShield => 3.5,
            Self::ValkyrieIronShield => 5.0,
            Self::FrostLantern => 0.5,
        }
    }

    pub const fn warmth(self) -> u32 {
        match self {
            Self::EmberClaymore => 6,
            Self::NordicOakShield | Self::ValkyrieIronShield => 2,
            Self::FrostLantern => 18,
            Self::Frostbrand | Self::VikingBeardedAxe | Self::NordicHuntingBow => 0,
        }
    }

    pub const fn reach_bonus(self) -> f32 {
        match self {
            Self::FrostLantern => 8.0,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ClothingSlot {
    Trousers,
    Shoes,
    BaseLayer,
    MidLayer,
    OuterLayer,
    Gloves,
    Helmet,
}

impl ClothingSlot {
    /// Anatomical rendering order from inner/lower garments to outer/upper layers.
    pub const ALL: [Self; 7] = [
        Self::Trousers,
        Self::Shoes,
        Self::BaseLayer,
        Self::MidLayer,
        Self::OuterLayer,
        Self::Gloves,
        Self::Helmet,
    ];

    pub const fn z_offset(self) -> f32 {
        match self {
            Self::Trousers => 0.01,
            Self::Shoes => 0.02,
            Self::BaseLayer => 0.03,
            Self::MidLayer => 0.04,
            Self::OuterLayer => 0.05,
            Self::Gloves => 0.06,
            Self::Helmet => 0.07,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Trousers => "Trousers",
            Self::Shoes => "Shoes",
            Self::BaseLayer => "Layer 1: Base",
            Self::MidLayer => "Layer 2: Mid",
            Self::OuterLayer => "Layer 3: Outer",
            Self::Gloves => "Gloves",
            Self::Helmet => "Helmet",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum ClothingItem {
    WoolenTrousers,
    RangerGreaves,
    FurBoots,
    IronshodBoots,
    LinenUndershirt,
    WoolBaseShirt,
    QuiltedDoublet,
    ChainmailHauberk,
    FrostfurParka,
    CrimsonBearcloak,
    FurMittens,
    IronGauntlets,
    FrostScarf,
    WolfpeltHood,
    NordicSpangenhelm,
}

impl ClothingItem {
    pub const ALL: [Self; 15] = [
        Self::WoolenTrousers,
        Self::RangerGreaves,
        Self::FurBoots,
        Self::IronshodBoots,
        Self::LinenUndershirt,
        Self::WoolBaseShirt,
        Self::QuiltedDoublet,
        Self::ChainmailHauberk,
        Self::FrostfurParka,
        Self::CrimsonBearcloak,
        Self::FurMittens,
        Self::IronGauntlets,
        Self::FrostScarf,
        Self::WolfpeltHood,
        Self::NordicSpangenhelm,
    ];

    pub const fn slot(self) -> ClothingSlot {
        match self {
            Self::WoolenTrousers | Self::RangerGreaves => ClothingSlot::Trousers,
            Self::FurBoots | Self::IronshodBoots => ClothingSlot::Shoes,
            Self::LinenUndershirt | Self::WoolBaseShirt => ClothingSlot::BaseLayer,
            Self::QuiltedDoublet | Self::ChainmailHauberk => ClothingSlot::MidLayer,
            Self::FrostfurParka | Self::CrimsonBearcloak => ClothingSlot::OuterLayer,
            Self::FurMittens | Self::IronGauntlets => ClothingSlot::Gloves,
            Self::FrostScarf | Self::WolfpeltHood | Self::NordicSpangenhelm => ClothingSlot::Helmet,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::WoolenTrousers => "Woolen Trousers",
            Self::RangerGreaves => "Ranger Leather Trousers",
            Self::FurBoots => "Fur-Trimmed Boots",
            Self::IronshodBoots => "Ironshod Marchers",
            Self::LinenUndershirt => "Soft Linen Undershirt",
            Self::WoolBaseShirt => "Heavy Wool Base Shirt",
            Self::QuiltedDoublet => "Quilted Leather Doublet",
            Self::ChainmailHauberk => "Mithril Chain Hauberk",
            Self::FrostfurParka => "Frostfur Parka",
            Self::CrimsonBearcloak => "Crimson Bearcloak",
            Self::FurMittens => "Fur-Trimmed Mittens",
            Self::IronGauntlets => "Iron-Studded Gauntlets",
            Self::FrostScarf => "Azure Frost Scarf",
            Self::WolfpeltHood => "Snow-Wolf Hood",
            Self::NordicSpangenhelm => "Nordic Spangenhelm",
        }
    }

    pub const fn short_name(self) -> &'static str {
        match self {
            Self::WoolenTrousers => "Wool Trousers",
            Self::RangerGreaves => "Ranger Greaves",
            Self::FurBoots => "Fur Boots",
            Self::IronshodBoots => "Ironshod Boots",
            Self::LinenUndershirt => "Linen Shirt",
            Self::WoolBaseShirt => "Wool Shirt",
            Self::QuiltedDoublet => "Leather Doublet",
            Self::ChainmailHauberk => "Chain Hauberk",
            Self::FrostfurParka => "Frostfur Parka",
            Self::CrimsonBearcloak => "Bearcloak",
            Self::FurMittens => "Fur Mittens",
            Self::IronGauntlets => "Iron Gauntlets",
            Self::FrostScarf => "Frost Scarf",
            Self::WolfpeltHood => "Wolf Hood",
            Self::NordicSpangenhelm => "Spangenhelm",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::WoolenTrousers => "Thick slate-blue stitched wool built for biting winds.",
            Self::RangerGreaves => "Reinforced espresso leather trousers with riveted knee pads.",
            Self::FurBoots => "Warm leather winter boots cuffed in plush white sheep fur.",
            Self::IronshodBoots => "Heavy iron-plated marchers with steel buckles for protection.",
            Self::LinenUndershirt => "Soft cream woven base layer worn next to the skin.",
            Self::WoolBaseShirt => "Ribbed Nordic wool sweater offering cozy extra insulation.",
            Self::QuiltedDoublet => "Padded chestnut leather jerkin worn over base shirts.",
            Self::ChainmailHauberk => "Riveted silver-blue chainmail shirt for reliable defense.",
            Self::FrostfurParka => "Deep pine-teal greatcoat with parted lapels showing inner layers.",
            Self::CrimsonBearcloak => "Royal crimson Viking coat draped in a lush bear-fur mantle.",
            Self::FurMittens => "Cozy leather winter gloves cuffed in thick cream shearling.",
            Self::IronGauntlets => "Sturdy steel-plated gauntlets forged by Blacksmith Torvald.",
            Self::FrostScarf => "Woven cobalt scarf with pale Azurine weave against drifting snow.",
            Self::WolfpeltHood => "Arctic fur-lined hood that frames the face in harsh blizzards.",
            Self::NordicSpangenhelm => "Rounded Viking iron helmet with brass nasal guard and fur trim.",
        }
    }

    pub const fn armor(self) -> f64 {
        match self {
            Self::WoolenTrousers => 1.0,
            Self::RangerGreaves => 2.0,
            Self::FurBoots => 1.0,
            Self::IronshodBoots => 2.0,
            Self::LinenUndershirt => 0.5,
            Self::WoolBaseShirt => 1.0,
            Self::QuiltedDoublet => 2.0,
            Self::ChainmailHauberk => 3.5,
            Self::FrostfurParka => 1.5,
            Self::CrimsonBearcloak => 2.5,
            Self::FurMittens => 0.5,
            Self::IronGauntlets => 2.0,
            Self::FrostScarf => 0.5,
            Self::WolfpeltHood => 1.5,
            Self::NordicSpangenhelm => 3.0,
        }
    }

    pub const fn warmth(self) -> u32 {
        match self {
            Self::WoolenTrousers => 12,
            Self::RangerGreaves => 10,
            Self::FurBoots => 15,
            Self::IronshodBoots => 8,
            Self::LinenUndershirt => 10,
            Self::WoolBaseShirt => 18,
            Self::QuiltedDoublet => 14,
            Self::ChainmailHauberk => 6,
            Self::FrostfurParka => 26,
            Self::CrimsonBearcloak => 30,
            Self::FurMittens => 14,
            Self::IronGauntlets => 5,
            Self::FrostScarf => 14,
            Self::WolfpeltHood => 22,
            Self::NordicSpangenhelm => 10,
        }
    }

    pub const fn sheet_path(self) -> &'static str {
        match self {
            Self::WoolenTrousers => "player/clothing/trousers_wool.png",
            Self::RangerGreaves => "player/clothing/trousers_ranger.png",
            Self::FurBoots => "player/clothing/boots_fur.png",
            Self::IronshodBoots => "player/clothing/boots_iron.png",
            Self::LinenUndershirt => "player/clothing/base_linen.png",
            Self::WoolBaseShirt => "player/clothing/base_wool.png",
            Self::QuiltedDoublet => "player/clothing/mid_doublet.png",
            Self::ChainmailHauberk => "player/clothing/mid_chainmail.png",
            Self::FrostfurParka => "player/clothing/outer_frostfur.png",
            Self::CrimsonBearcloak => "player/clothing/outer_crimson.png",
            Self::FurMittens => "player/clothing/gloves_fur.png",
            Self::IronGauntlets => "player/clothing/gloves_iron.png",
            Self::FrostScarf => "player/clothing/head_scarf.png",
            Self::WolfpeltHood => "player/clothing/head_hood.png",
            Self::NordicSpangenhelm => "player/clothing/head_helm.png",
        }
    }

    pub const fn icon_path(self) -> &'static str {
        match self {
            Self::WoolenTrousers => "items/icon_trousers_wool.png",
            Self::RangerGreaves => "items/icon_trousers_ranger.png",
            Self::FurBoots => "items/icon_boots_fur.png",
            Self::IronshodBoots => "items/icon_boots_iron.png",
            Self::LinenUndershirt => "items/icon_base_linen.png",
            Self::WoolBaseShirt => "items/icon_base_wool.png",
            Self::QuiltedDoublet => "items/icon_mid_doublet.png",
            Self::ChainmailHauberk => "items/icon_mid_chainmail.png",
            Self::FrostfurParka => "items/icon_outer_frostfur.png",
            Self::CrimsonBearcloak => "items/icon_outer_crimson.png",
            Self::FurMittens => "items/icon_gloves_fur.png",
            Self::IronGauntlets => "items/icon_gloves_iron.png",
            Self::FrostScarf => "items/icon_head_scarf.png",
            Self::WolfpeltHood => "items/icon_head_hood.png",
            Self::NordicSpangenhelm => "items/icon_head_helm.png",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum ItemId {
    Hand(HandItem),
    Clothing(ClothingItem),
}

impl ItemId {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hand(item) => item.name(),
            Self::Clothing(item) => item.name(),
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Hand(item) => item.description(),
            Self::Clothing(item) => item.description(),
        }
    }

    pub const fn icon_path(self) -> &'static str {
        match self {
            Self::Hand(item) => item.icon_path(),
            Self::Clothing(item) => item.icon_path(),
        }
    }

    pub const fn slot_label(self) -> &'static str {
        match self {
            Self::Hand(item) => item.handedness().badge(),
            Self::Clothing(item) => item.slot().label(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemAttributes {
    pub damage: f64,
    pub range: f32,
    pub swing_arc: f32,
    pub swing_duration: f32,
    pub armor: f64,
    pub warmth: i32,
    pub reach_bonus: f32,
}

impl ItemAttributes {
    pub const fn from_item(item: ItemId) -> Self {
        match item {
            ItemId::Clothing(c) => Self {
                damage: 0.0,
                range: 0.0,
                swing_arc: 0.0,
                swing_duration: 0.0,
                armor: c.armor(),
                warmth: c.warmth() as i32,
                reach_bonus: 0.0,
            },
            ItemId::Hand(h) => {
                if let Some(ws) = h.weapon_stats() {
                    Self {
                        damage: ws.damage,
                        range: ws.range,
                        swing_arc: ws.swing_arc,
                        swing_duration: ws.swing_duration,
                        armor: h.armor(),
                        warmth: h.warmth() as i32,
                        reach_bonus: h.reach_bonus(),
                    }
                } else {
                    Self {
                        damage: 0.0,
                        range: 0.0,
                        swing_arc: 0.0,
                        swing_duration: 0.0,
                        armor: h.armor(),
                        warmth: h.warmth() as i32,
                        reach_bonus: h.reach_bonus(),
                    }
                }
            }
        }
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            damage: self.damage + other.damage,
            range: self.range + other.range,
            swing_arc: self.swing_arc + other.swing_arc,
            swing_duration: self.swing_duration + other.swing_duration,
            armor: self.armor + other.armor,
            warmth: self.warmth + other.warmth,
            reach_bonus: self.reach_bonus + other.reach_bonus,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemComparison {
    pub item_attrs: ItemAttributes,
    pub equipped_label: String,
    pub is_equipped: bool,
    pub damage_delta: f64,
    pub range_delta: f32,
    pub arc_delta: f32,
    pub swing_delta: f32,
    pub armor_delta: f64,
    pub warmth_delta: i32,
    pub reach_bonus_delta: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EquippedHands {
    pub main_hand: Option<HandItem>,
    pub off_hand: Option<HandItem>,
}

impl EquippedHands {
    pub const fn is_off_hand_occupied_by_two_handed(&self) -> Option<HandItem> {
        match self.main_hand {
            Some(item) if matches!(item.handedness(), Handedness::TwoHanded) => Some(item),
            _ => None,
        }
    }

    pub fn equip(&mut self, item: HandItem) {
        match item.handedness() {
            Handedness::TwoHanded => {
                self.main_hand = Some(item);
                self.off_hand = None;
            }
            Handedness::MainHand => {
                self.main_hand = Some(item);
            }
            Handedness::OffHand => {
                if self.is_off_hand_occupied_by_two_handed().is_some() {
                    self.main_hand = None;
                }
                self.off_hand = Some(item);
            }
        }
    }

    pub fn unequip_slot(&mut self, slot: HandSlot) -> Option<HandItem> {
        match slot {
            HandSlot::MainHand => self.main_hand.take(),
            HandSlot::OffHand => {
                if self.is_off_hand_occupied_by_two_handed().is_some() {
                    self.main_hand.take()
                } else {
                    self.off_hand.take()
                }
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = HandItem> {
        self.main_hand.into_iter().chain(self.off_hand)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EquippedClothing {
    pub trousers: Option<ClothingItem>,
    pub shoes: Option<ClothingItem>,
    pub base_layer: Option<ClothingItem>,
    pub mid_layer: Option<ClothingItem>,
    pub outer_layer: Option<ClothingItem>,
    pub gloves: Option<ClothingItem>,
    pub helmet: Option<ClothingItem>,
}

impl EquippedClothing {
    pub const fn get(self, slot: ClothingSlot) -> Option<ClothingItem> {
        match slot {
            ClothingSlot::Trousers => self.trousers,
            ClothingSlot::Shoes => self.shoes,
            ClothingSlot::BaseLayer => self.base_layer,
            ClothingSlot::MidLayer => self.mid_layer,
            ClothingSlot::OuterLayer => self.outer_layer,
            ClothingSlot::Gloves => self.gloves,
            ClothingSlot::Helmet => self.helmet,
        }
    }

    pub fn set(&mut self, slot: ClothingSlot, item: Option<ClothingItem>) {
        match slot {
            ClothingSlot::Trousers => self.trousers = item,
            ClothingSlot::Shoes => self.shoes = item,
            ClothingSlot::BaseLayer => self.base_layer = item,
            ClothingSlot::MidLayer => self.mid_layer = item,
            ClothingSlot::OuterLayer => self.outer_layer = item,
            ClothingSlot::Gloves => self.gloves = item,
            ClothingSlot::Helmet => self.helmet = item,
        }
    }

    pub fn iter(self) -> impl Iterator<Item = (ClothingSlot, Option<ClothingItem>)> {
        ClothingSlot::ALL
            .into_iter()
            .map(move |slot| (slot, self.get(slot)))
    }
}

#[derive(Component, Debug, Clone)]
pub struct Inventory {
    pub items: Vec<ItemId>,
    pub equipped_hands: EquippedHands,
    pub equipped_clothing: EquippedClothing,
}

impl Default for Inventory {
    fn default() -> Self {
        Self::starter(&GameLevel::Ron("levels/intro.ron".into()))
    }
}

impl Inventory {
    pub fn starter(level: &GameLevel) -> Self {
        match level {
            GameLevel::Ron(_) => {
                let mut inv = Self {
                    items: Vec::new(),
                    equipped_hands: EquippedHands::default(),
                    equipped_clothing: EquippedClothing::default(),
                };
                // Leaves MidLayer, Gloves, and OffHand open to upgrade via NPCs/quests/chests!
                inv.loot_items(&[
                    ItemId::Hand(HandItem::Frostbrand),
                    ItemId::Clothing(ClothingItem::LinenUndershirt),
                    ItemId::Clothing(ClothingItem::WoolenTrousers),
                    ItemId::Clothing(ClothingItem::FurBoots),
                    ItemId::Clothing(ClothingItem::FrostfurParka),
                    ItemId::Clothing(ClothingItem::FrostScarf),
                ]);
                inv
            }
            GameLevel::Test => {
                let mut inv = Self {
                    items: Vec::new(),
                    equipped_hands: EquippedHands::default(),
                    equipped_clothing: EquippedClothing::default(),
                };
                inv.loot_items(&[
                    ItemId::Clothing(ClothingItem::LinenUndershirt),
                    ItemId::Clothing(ClothingItem::WoolenTrousers),
                    ItemId::Clothing(ClothingItem::FurBoots),
                ]);
                inv
            }
        }
    }

    pub fn add_item(&mut self, item: ItemId) -> bool {
        if self.items.contains(&item) {
            return false;
        }
        self.items.push(item);
        true
    }

    pub fn loot_items(&mut self, loot: &[ItemId]) -> Vec<ItemId> {
        let mut added = Vec::new();
        for &item in loot {
            if self.add_item(item) {
                added.push(item);
                match item {
                    ItemId::Hand(hand) => match hand.handedness() {
                        Handedness::TwoHanded => {
                            if self.equipped_hands.main_hand.is_none()
                                && self.equipped_hands.off_hand.is_none()
                            {
                                self.equipped_hands.equip(hand);
                            }
                        }
                        Handedness::MainHand => {
                            if self.equipped_hands.main_hand.is_none() {
                                self.equipped_hands.equip(hand);
                            }
                        }
                        Handedness::OffHand => {
                            if self.equipped_hands.off_hand.is_none()
                                && self
                                    .equipped_hands
                                    .is_off_hand_occupied_by_two_handed()
                                    .is_none()
                            {
                                self.equipped_hands.equip(hand);
                            }
                        }
                    },
                    ItemId::Clothing(clothing)
                        if self.equipped_clothing.get(clothing.slot()).is_none() =>
                    {
                        self.equipped_clothing.set(clothing.slot(), Some(clothing));
                    }
                    _ => {}
                }
            }
        }
        added
    }

    pub fn is_equipped(&self, item: ItemId) -> bool {
        match item {
            ItemId::Hand(hand) => {
                self.equipped_hands.main_hand == Some(hand)
                    || self.equipped_hands.off_hand == Some(hand)
            }
            ItemId::Clothing(clothing) => {
                self.equipped_clothing.get(clothing.slot()) == Some(clothing)
            }
        }
    }

    pub fn toggle_equip(&mut self, item: ItemId) -> bool {
        if !self.items.contains(&item) {
            return false;
        }
        match item {
            ItemId::Hand(hand) => {
                if self.equipped_hands.main_hand == Some(hand) {
                    self.equipped_hands.main_hand = None;
                } else if self.equipped_hands.off_hand == Some(hand) {
                    self.equipped_hands.off_hand = None;
                } else {
                    self.equipped_hands.equip(hand);
                }
            }
            ItemId::Clothing(clothing) => {
                let slot = clothing.slot();
                if self.equipped_clothing.get(slot) == Some(clothing) {
                    self.equipped_clothing.set(slot, None);
                } else {
                    self.equipped_clothing.set(slot, Some(clothing));
                }
            }
        }
        true
    }

    pub fn unequip_clothing_slot(&mut self, slot: ClothingSlot) -> Option<ClothingItem> {
        let prev = self.equipped_clothing.get(slot);
        self.equipped_clothing.set(slot, None);
        prev
    }

    pub fn unequip_hand_slot(&mut self, slot: HandSlot) -> Option<HandItem> {
        self.equipped_hands.unequip_slot(slot)
    }

    pub fn cycle_weapon(&mut self) -> Option<HandItem> {
        let weapons: Vec<HandItem> = self
            .items
            .iter()
            .filter_map(|item| match *item {
                ItemId::Hand(h) if h.is_weapon() => Some(h),
                _ => None,
            })
            .collect();
        if weapons.is_empty() {
            return None;
        }
        let next = match self.equipped_hands.main_hand {
            Some(current) => {
                let idx = weapons.iter().position(|&w| w == current).unwrap_or(0);
                weapons[(idx + 1) % weapons.len()]
            }
            None => weapons[0],
        };
        self.equipped_hands.equip(next);
        Some(next)
    }

    pub fn effective_weapon_stats(&self) -> (Option<HandItem>, WeaponStats) {
        let reach_bonus = self.equipped_hands.off_hand.map_or(0.0, HandItem::reach_bonus);
        match self.equipped_hands.main_hand {
            Some(item) => {
                let mut stats = item.weapon_stats().unwrap_or_else(WeaponStats::unarmed);
                stats.range += reach_bonus;
                (Some(item), stats)
            }
            None => {
                let mut stats = WeaponStats::unarmed();
                stats.range += reach_bonus;
                (None, stats)
            }
        }
    }

    pub fn total_armor(&self) -> f64 {
        let clothing_armor: f64 = self
            .equipped_clothing
            .iter()
            .filter_map(|(_, item)| item.map(ClothingItem::armor))
            .sum();
        let hand_armor: f64 = self.equipped_hands.iter().map(HandItem::armor).sum();
        clothing_armor + hand_armor
    }

    pub fn total_warmth(&self) -> u32 {
        let clothing_warmth: u32 = self
            .equipped_clothing
            .iter()
            .filter_map(|(_, item)| item.map(ClothingItem::warmth))
            .sum();
        let hand_warmth: u32 = self.equipped_hands.iter().map(HandItem::warmth).sum();
        clothing_warmth + hand_warmth
    }

    pub fn compare_item(&self, item: ItemId) -> ItemComparison {
        let item_attrs = ItemAttributes::from_item(item);
        let is_equipped = self.is_equipped(item);

        let (equipped_label, baseline) = match item {
            ItemId::Clothing(clothing) => match self.equipped_clothing.get(clothing.slot()) {
                Some(current) => (
                    current.name().to_string(),
                    ItemAttributes::from_item(ItemId::Clothing(current)),
                ),
                None => ("Empty slot".to_string(), ItemAttributes::default()),
            },
            ItemId::Hand(hand) => match hand.handedness() {
                Handedness::MainHand => match self.equipped_hands.main_hand {
                    Some(current) => (
                        current.name().to_string(),
                        ItemAttributes::from_item(ItemId::Hand(current)),
                    ),
                    None => ("Empty (Main Hand)".to_string(), ItemAttributes::default()),
                },
                Handedness::OffHand => {
                    if let Some(two_hand) = self.equipped_hands.is_off_hand_occupied_by_two_handed()
                    {
                        (
                            format!("{} (replaces 2H)", two_hand.name()),
                            ItemAttributes::from_item(ItemId::Hand(two_hand)),
                        )
                    } else if let Some(current) = self.equipped_hands.off_hand {
                        (
                            current.name().to_string(),
                            ItemAttributes::from_item(ItemId::Hand(current)),
                        )
                    } else {
                        ("Empty (Off Hand)".to_string(), ItemAttributes::default())
                    }
                }
                Handedness::TwoHanded => match (
                    self.equipped_hands.main_hand,
                    self.equipped_hands.off_hand,
                ) {
                    (Some(m), Some(o)) => (
                        format!("{} + {}", m.short_name(), o.short_name()),
                        ItemAttributes::from_item(ItemId::Hand(m))
                            .add(ItemAttributes::from_item(ItemId::Hand(o))),
                    ),
                    (Some(m), None) => (
                        m.name().to_string(),
                        ItemAttributes::from_item(ItemId::Hand(m)),
                    ),
                    (None, Some(o)) => (
                        o.name().to_string(),
                        ItemAttributes::from_item(ItemId::Hand(o)),
                    ),
                    (None, None) => ("Empty (Both Hands)".to_string(), ItemAttributes::default()),
                },
            },
        };

        let (damage_delta, range_delta, arc_delta, swing_delta, armor_delta, warmth_delta, reach_bonus_delta) =
            if is_equipped {
                (0.0, 0.0, 0.0, 0.0, 0.0, 0, 0.0)
            } else {
                (
                    item_attrs.damage - baseline.damage,
                    item_attrs.range - baseline.range,
                    item_attrs.swing_arc - baseline.swing_arc,
                    item_attrs.swing_duration - baseline.swing_duration,
                    item_attrs.armor - baseline.armor,
                    item_attrs.warmth - baseline.warmth,
                    item_attrs.reach_bonus - baseline.reach_bonus,
                )
            };

        ItemComparison {
            item_attrs,
            equipped_label,
            is_equipped,
            damage_delta,
            range_delta,
            arc_delta,
            swing_delta,
            armor_delta,
            warmth_delta,
            reach_bonus_delta,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestKind {
    Weapons,
    Clothing,
}

#[derive(Component, Debug)]
pub struct Chest {
    pub kind: ChestKind,
    pub label: String,
    pub contents: Vec<ItemId>,
    pub opened: bool,
}

#[derive(Resource, Debug)]
pub struct InventoryUiState {
    pub open: bool,
    pub selected_index: usize,
    pub hovered_item: Option<ItemId>,
    pub notification: Option<String>,
    pub notification_timer: Timer,
}

impl Default for InventoryUiState {
    fn default() -> Self {
        Self {
            open: false,
            selected_index: 0,
            hovered_item: None,
            notification: None,
            notification_timer: Timer::from_seconds(NOTIFICATION_SECONDS, TimerMode::Once),
        }
    }
}

impl InventoryUiState {
    pub fn show_notification(&mut self, message: impl Into<String>) {
        self.notification = Some(message.into());
        self.notification_timer.reset();
    }
}

#[derive(Resource, Default)]
pub struct ItemIcons(pub HashMap<ItemId, Handle<Image>>);

fn load_item_icons(mut commands: Commands, asset_server: Res<AssetServer>) {
    let mut icons = HashMap::new();
    for hand in HandItem::ALL {
        let id = ItemId::Hand(hand);
        icons.insert(id, asset_server.load(id.icon_path()));
    }
    for clothing in ClothingItem::ALL {
        let id = ItemId::Clothing(clothing);
        icons.insert(id, asset_server.load(id.icon_path()));
    }
    commands.insert_resource(ItemIcons(icons));
}

pub(crate) fn interact_with_chests(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    dialog: Option<Res<ActiveDialog>>,
    mut quest_journal: Option<ResMut<QuestJournal>>,
    mut players: Query<(&mut Player, &Transform, &mut Inventory), Without<Chest>>,
    mut chests: Query<(&mut Chest, &Transform, &mut Sprite), Without<Player>>,
    mut ui_state: Option<ResMut<InventoryUiState>>,
) {
    if dialog.is_some() || !keyboard.just_pressed(KeyCode::KeyE) {
        return;
    }
    let Ok((mut player, player_transform, mut inventory)) = players.single_mut() else {
        return;
    };
    let player_pos = player_transform.translation.truncate();

    let mut nearest: Option<(f32, Mut<'_, Chest>, Vec2, Mut<'_, Sprite>)> = None;
    for (chest, transform, sprite) in &mut chests {
        if chest.opened {
            continue;
        }
        let chest_pos = transform.translation.truncate();
        let distance = player_pos.distance(chest_pos);
        if distance <= CHEST_INTERACT_RANGE
            && nearest.as_ref().is_none_or(|(best, _, _, _)| distance < *best)
        {
            nearest = Some((distance, chest, chest_pos, sprite));
        }
    }

    let Some((_, mut chest, chest_pos, mut sprite)) = nearest else {
        return;
    };

    chest.opened = true;
    if let Some(atlas) = &mut sprite.texture_atlas {
        atlas.index = 1;
    }
    let added = inventory.loot_items(&chest.contents);
    player.trigger_interact();

    if let Some(journal) = &mut quest_journal {
        journal.on_chest_opened(&chest.label);
    }

    let spark_color = match chest.kind {
        ChestKind::Weapons => Color::srgba(1.0, 0.84, 0.36, 1.0),
        ChestKind::Clothing => Color::srgba(0.66, 0.9, 1.0, 1.0),
    };
    spawn_hit_effect(&mut commands, chest_pos + Vec2::new(0.0, 10.0), spark_color);

    if let Some(ui_state) = &mut ui_state {
        if added.is_empty() {
            ui_state.show_notification(format!("Opened {} (already owned)", chest.label));
        } else {
            let summary = added
                .iter()
                .map(|item| item.name())
                .collect::<Vec<_>>()
                .join(", ");
            ui_state.show_notification(format!("Looted {}: {summary}", chest.label));
        }
    }
}

pub(crate) fn inventory_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    dialog: Option<Res<ActiveDialog>>,
    mut ui_state: ResMut<InventoryUiState>,
    mut players: Query<&mut Inventory, With<Player>>,
) {
    if dialog.is_some() {
        return;
    }
    if keyboard.just_pressed(KeyCode::KeyI) || keyboard.just_pressed(KeyCode::Tab) {
        ui_state.open = !ui_state.open;
        if !ui_state.open {
            ui_state.hovered_item = None;
        }
    }

    let Ok(mut inventory) = players.single_mut() else {
        return;
    };

    if keyboard.just_pressed(KeyCode::KeyQ) {
        if let Some(weapon) = inventory.cycle_weapon() {
            ui_state.show_notification(format!("Equipped {}", weapon.name()));
        }
    }

    if !inventory.items.is_empty() && ui_state.selected_index >= inventory.items.len() {
        ui_state.selected_index = inventory.items.len() - 1;
    }

    // Only allow digit quick-equip while the inventory modal is open so 1–0 trigger abilities during gameplay!
    if !ui_state.open || inventory.items.is_empty() {
        return;
    }

    let digit_keys = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    for (idx, key) in digit_keys.into_iter().enumerate() {
        if keyboard.just_pressed(key) {
            if let Some(&item) = inventory.items.get(idx) {
                let was_equipped = inventory.is_equipped(item);
                inventory.toggle_equip(item);
                ui_state.selected_index = idx;
                let verb = if was_equipped {
                    "Unequipped"
                } else {
                    "Equipped"
                };
                ui_state.show_notification(format!("{verb} {}", item.name()));
            }
        }
    }

    let len = inventory.items.len();
    if keyboard.just_pressed(KeyCode::ArrowDown) {
        ui_state.selected_index = (ui_state.selected_index + 1) % len;
    }
    if keyboard.just_pressed(KeyCode::ArrowUp) {
        ui_state.selected_index = (ui_state.selected_index + len - 1) % len;
    }
    if keyboard.just_pressed(KeyCode::Enter) {
        let item = inventory.items[ui_state.selected_index];
        let was_equipped = inventory.is_equipped(item);
        inventory.toggle_equip(item);
        let verb = if was_equipped {
            "Unequipped"
        } else {
            "Equipped"
        };
        ui_state.show_notification(format!("{verb} {}", item.name()));
    }
}

fn tick_notification(time: Res<Time>, mut ui_state: ResMut<InventoryUiState>) {
    if ui_state.notification.is_some()
        && ui_state.notification_timer.tick(time.delta()).just_finished()
    {
        ui_state.notification = None;
    }
}

pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InventoryUiState>()
            .init_resource::<ItemIcons>()
            .add_systems(Startup, (load_item_icons, ui::setup_ui).chain())
            .add_systems(
                Update,
                (interact_with_chests, inventory_input)
                    .chain()
                    .after(crate::player::move_player)
                    .before(crate::player::player_animations),
            )
            .add_systems(
                Update,
                (
                    tick_notification,
                    ui::update_hud_and_prompt,
                    ui::update_paper_doll,
                    ui::update_bag_and_preview,
                )
                    .chain()
                    .after(inventory_input),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loot_deduplicates_and_auto_equips_only_empty_slots() {
        let mut inv = Inventory::starter(&GameLevel::Test);
        assert_eq!(inv.equipped_hands.main_hand, None);
        assert_eq!(inv.equipped_hands.off_hand, None);
        assert_eq!(
            inv.equipped_clothing.base_layer,
            Some(ClothingItem::LinenUndershirt)
        );
        assert_eq!(inv.equipped_clothing.mid_layer, None);
        assert_eq!(inv.equipped_clothing.outer_layer, None);
        assert_eq!(inv.equipped_clothing.gloves, None);
        assert_eq!(inv.equipped_clothing.helmet, None);

        let added = inv.loot_items(&[
            ItemId::Hand(HandItem::Frostbrand),
            ItemId::Hand(HandItem::NordicOakShield),
            ItemId::Hand(HandItem::EmberClaymore),
            ItemId::Hand(HandItem::Frostbrand),
            ItemId::Clothing(ClothingItem::ChainmailHauberk),
            ItemId::Clothing(ClothingItem::FrostfurParka),
            ItemId::Clothing(ClothingItem::FurMittens),
            ItemId::Clothing(ClothingItem::FrostScarf),
        ]);
        assert_eq!(added.len(), 7);
        assert_eq!(inv.equipped_hands.main_hand, Some(HandItem::Frostbrand));
        assert_eq!(inv.equipped_hands.off_hand, Some(HandItem::NordicOakShield));
        assert_eq!(
            inv.equipped_clothing.mid_layer,
            Some(ClothingItem::ChainmailHauberk)
        );
        assert_eq!(
            inv.equipped_clothing.outer_layer,
            Some(ClothingItem::FrostfurParka)
        );
        assert_eq!(inv.equipped_clothing.gloves, Some(ClothingItem::FurMittens));
        assert_eq!(inv.equipped_clothing.helmet, Some(ClothingItem::FrostScarf));
    }

    #[test]
    fn dual_hand_two_handed_rules_work_both_ways() {
        let mut inv = Inventory::starter(&GameLevel::Test);
        inv.loot_items(&[
            ItemId::Hand(HandItem::Frostbrand),
            ItemId::Hand(HandItem::NordicOakShield),
            ItemId::Hand(HandItem::EmberClaymore),
            ItemId::Hand(HandItem::FrostLantern),
        ]);
        assert_eq!(inv.equipped_hands.main_hand, Some(HandItem::Frostbrand));
        assert_eq!(inv.equipped_hands.off_hand, Some(HandItem::NordicOakShield));

        // Equipping a 2H weapon clears the off-hand shield
        inv.toggle_equip(ItemId::Hand(HandItem::EmberClaymore));
        assert_eq!(inv.equipped_hands.main_hand, Some(HandItem::EmberClaymore));
        assert_eq!(inv.equipped_hands.off_hand, None);
        assert_eq!(
            inv.equipped_hands.is_off_hand_occupied_by_two_handed(),
            Some(HandItem::EmberClaymore)
        );

        // Equipping an off-hand lantern clears the 2H weapon from main hand
        inv.toggle_equip(ItemId::Hand(HandItem::FrostLantern));
        assert_eq!(inv.equipped_hands.main_hand, None);
        assert_eq!(inv.equipped_hands.off_hand, Some(HandItem::FrostLantern));

        // Re-equipping a 1H weapon preserves the off-hand lantern and grants reach bonus
        inv.toggle_equip(ItemId::Hand(HandItem::Frostbrand));
        assert_eq!(inv.equipped_hands.main_hand, Some(HandItem::Frostbrand));
        assert_eq!(inv.equipped_hands.off_hand, Some(HandItem::FrostLantern));
        assert_eq!(inv.effective_weapon_stats().1.range, 104.0);
    }

    #[test]
    fn compare_item_computes_accurate_deltas_for_clothing_and_2h_weapons() {
        let mut inv = Inventory::starter(&GameLevel::Ron("levels/intro.ron".into()));
        inv.loot_items(&[
            ItemId::Hand(HandItem::NordicOakShield),
            ItemId::Hand(HandItem::EmberClaymore),
            ItemId::Clothing(ClothingItem::CrimsonBearcloak),
        ]);

        let coat_cmp = inv.compare_item(ItemId::Clothing(ClothingItem::CrimsonBearcloak));
        assert!(!coat_cmp.is_equipped);
        assert_eq!(coat_cmp.equipped_label, "Frostfur Parka");
        assert_eq!(coat_cmp.armor_delta, 1.0);
        assert_eq!(coat_cmp.warmth_delta, 4);

        // Claymore replaces Frostbrand + Nordic Oak Shield!
        let two_h_cmp = inv.compare_item(ItemId::Hand(HandItem::EmberClaymore));
        assert_eq!(two_h_cmp.damage_delta, 27.0);
        assert_eq!(two_h_cmp.range_delta, 32.0);
        assert_eq!(two_h_cmp.armor_delta, -3.5);
        assert_eq!(two_h_cmp.warmth_delta, 4);
        assert!(two_h_cmp.equipped_label.contains("Frostbrand"));
        assert!(two_h_cmp.equipped_label.contains("Oak Shield"));

        // Already equipped item has zero deltas
        let self_cmp = inv.compare_item(ItemId::Hand(HandItem::Frostbrand));
        assert!(self_cmp.is_equipped);
        assert_eq!(self_cmp.damage_delta, 0.0);
    }

    #[test]
    fn armor_and_warmth_sum_across_all_nine_slots() {
        let mut inv = Inventory::starter(&GameLevel::Ron("levels/intro.ron".into()));
        // Starter Ron: LinenUndershirt (0.5/10), WoolenTrousers (1.0/12), FurBoots (1.0/15),
        // FrostfurParka (1.5/26), FrostScarf (0.5/14), Frostbrand (0/0)
        assert_eq!(inv.total_armor(), 4.5);
        assert_eq!(inv.total_warmth(), 77);

        inv.loot_items(&[
            ItemId::Hand(HandItem::ValkyrieIronShield),
            ItemId::Clothing(ClothingItem::ChainmailHauberk),
            ItemId::Clothing(ClothingItem::IronGauntlets),
            ItemId::Clothing(ClothingItem::NordicSpangenhelm),
        ]);
        inv.toggle_equip(ItemId::Clothing(ClothingItem::NordicSpangenhelm));
        assert_eq!(inv.total_armor(), 17.5);
        assert_eq!(inv.total_warmth(), 86);
    }

    #[test]
    fn chest_interaction_respects_range_and_does_not_duplicate() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<InventoryUiState>()
            .add_systems(Update, interact_with_chests);

        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Test),
                Inventory::starter(&GameLevel::Test),
                Transform::from_xyz(0.0, 0.0, 2.0),
            ))
            .id();
        let weapons_chest = app
            .world_mut()
            .spawn((
                Chest {
                    kind: ChestKind::Weapons,
                    label: "Weapons Chest".into(),
                    contents: vec![
                        ItemId::Hand(HandItem::Frostbrand),
                        ItemId::Hand(HandItem::EmberClaymore),
                    ],
                    opened: false,
                },
                Transform::from_xyz(200.0, 0.0, 1.5),
                Sprite::from_atlas_image(Handle::default(), TextureAtlas::default()),
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();
        assert!(!app.world().get::<Chest>(weapons_chest).unwrap().opened);

        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation = Vec3::new(150.0, 0.0, 2.0);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();

        assert!(app.world().get::<Chest>(weapons_chest).unwrap().opened);
        let inv = app.world().get::<Inventory>(player).unwrap();
        assert_eq!(inv.equipped_hands.main_hand, Some(HandItem::Frostbrand));
        let count = inv.items.len();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();
        assert_eq!(app.world().get::<Inventory>(player).unwrap().items.len(), count);
    }

    #[test]
    fn hover_and_notification_ticks_do_not_rebuild_inventory_rows() {
        use std::time::Duration;

        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<InventoryUiState>()
            .add_systems(Startup, ui::setup_ui)
            .add_systems(Update, (tick_notification, ui::update_bag_and_preview).chain());

        app.world_mut().spawn((
            Player::new(&GameLevel::Test),
            Inventory::starter(&GameLevel::Test),
            Transform::default(),
        ));
        {
            let mut ui_state = app.world_mut().resource_mut::<InventoryUiState>();
            ui_state.open = true;
            ui_state.show_notification("Looted Weapons Chest");
        }
        app.update();

        let initial_rows: Vec<Entity> = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<&Children, With<ui::ItemListContainer>>();
            q.single(world).unwrap().iter().collect()
        };
        assert_eq!(initial_rows.len(), 3);

        // Notification tick + hover change must NOT rebuild row entities
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(500));
        app.world_mut()
            .resource_mut::<InventoryUiState>()
            .hovered_item = Some(ItemId::Clothing(ClothingItem::WoolenTrousers));
        app.update();
        let after_rows: Vec<Entity> = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<&Children, With<ui::ItemListContainer>>();
            q.single(world).unwrap().iter().collect()
        };
        assert_eq!(after_rows, initial_rows);

        // Changing selection rebuilds rows cleanly
        app.world_mut()
            .resource_mut::<InventoryUiState>()
            .selected_index = 1;
        app.update();
        let after_select: Vec<Entity> = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<&Children, With<ui::ItemListContainer>>();
            q.single(world).unwrap().iter().collect()
        };
        assert_eq!(after_select.len(), 3);
        assert_ne!(after_select, initial_rows);
    }

    #[test]
    fn all_reworked_png_assets_exist_with_expected_dimensions() {
        fn read_png_dims(rel_path: &str) -> (u32, u32) {
            let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets")
                .join(rel_path);
            let bytes = std::fs::read(&full)
                .unwrap_or_else(|err| panic!("missing asset {}: {err}", full.display()));
            assert!(bytes.len() >= 24, "truncated PNG: {}", full.display());
            assert_eq!(
                &bytes[0..8],
                b"\x89PNG\r\n\x1a\n",
                "bad PNG sig: {}",
                full.display()
            );
            let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
            let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
            (width, height)
        }

        assert_eq!(read_png_dims("tiles/frostland_exterior.png"), (1024, 1024));
        assert_eq!(read_png_dims("tiles/viking_interior.png"), (1024, 1024));
        assert_eq!(read_png_dims("player/spritesheet.png"), (2304, 512));
        assert_eq!(read_png_dims("player/sword.png"), (128, 128));
        assert_eq!(read_png_dims("enemies/frost_wolf.png"), (384, 512));

        for clothing in ClothingItem::ALL {
            assert_eq!(read_png_dims(clothing.sheet_path()), (2304, 512));
            assert_eq!(read_png_dims(clothing.icon_path()), (128, 128));
        }
        for hand in HandItem::ALL {
            assert_eq!(read_png_dims(hand.icon_path()), (128, 128));
        }
        for npc in [
            "npcs/elder_astrid.png",
            "npcs/blacksmith_torvald.png",
            "npcs/scout_freya.png",
            "npcs/healer_maeve.png",
        ] {
            assert_eq!(read_png_dims(npc), (128, 128));
        }
        for (path, expected) in [
            ("props/weapons_chest.png", (256, 128)),
            ("props/clothing_chest.png", (256, 128)),
            ("props/brazier_sheet.png", (384, 128)),
            ("props/weapon_rack.png", (128, 128)),
            ("props/outfit_stand.png", (128, 128)),
            ("props/training_dummy.png", (128, 128)),
            ("props/ice_crystals.png", (256, 128)),
            ("props/snow_crates_barrels.png", (256, 128)),
        ] {
            assert_eq!(read_png_dims(path), expected, "unexpected dims for {path}");
        }
    }
}
