mod catalog;
pub(crate) mod ui;

pub use catalog::{
    ItemCatalog, ItemCatalogLoader, ItemDefinition, ItemId, ItemRegistry, ItemRole,
};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EquippedHands {
    pub main_hand: Option<ItemId>,
    pub off_hand: Option<ItemId>,
}

impl EquippedHands {
    pub fn is_off_hand_occupied_by_two_handed(&self, registry: &ItemRegistry) -> Option<ItemId> {
        match &self.main_hand {
            Some(item) if registry.handedness(item) == Some(Handedness::TwoHanded) => {
                Some(item.clone())
            }
            _ => None,
        }
    }

    pub fn equip(&mut self, item: ItemId, registry: &ItemRegistry) {
        match registry.handedness(&item) {
            Some(Handedness::TwoHanded) => {
                self.main_hand = Some(item);
                self.off_hand = None;
            }
            Some(Handedness::MainHand) => {
                self.main_hand = Some(item);
            }
            Some(Handedness::OffHand) => {
                if self.is_off_hand_occupied_by_two_handed(registry).is_some() {
                    self.main_hand = None;
                }
                self.off_hand = Some(item);
            }
            None => {
                warn!("Cannot equip unknown hand item '{}'", item.as_str());
            }
        }
    }

    pub fn unequip_slot(&mut self, slot: HandSlot, registry: &ItemRegistry) -> Option<ItemId> {
        match slot {
            HandSlot::MainHand => self.main_hand.take(),
            HandSlot::OffHand => {
                if self.is_off_hand_occupied_by_two_handed(registry).is_some() {
                    self.main_hand.take()
                } else {
                    self.off_hand.take()
                }
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = ItemId> + '_ {
        self.main_hand.iter().chain(self.off_hand.iter()).cloned()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EquippedClothing {
    pub trousers: Option<ItemId>,
    pub shoes: Option<ItemId>,
    pub base_layer: Option<ItemId>,
    pub mid_layer: Option<ItemId>,
    pub outer_layer: Option<ItemId>,
    pub gloves: Option<ItemId>,
    pub helmet: Option<ItemId>,
}

impl EquippedClothing {
    pub fn get(&self, slot: ClothingSlot) -> Option<ItemId> {
        match slot {
            ClothingSlot::Trousers => self.trousers.clone(),
            ClothingSlot::Shoes => self.shoes.clone(),
            ClothingSlot::BaseLayer => self.base_layer.clone(),
            ClothingSlot::MidLayer => self.mid_layer.clone(),
            ClothingSlot::OuterLayer => self.outer_layer.clone(),
            ClothingSlot::Gloves => self.gloves.clone(),
            ClothingSlot::Helmet => self.helmet.clone(),
        }
    }

    pub fn set(&mut self, slot: ClothingSlot, item: Option<ItemId>) {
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

    pub fn iter(&self) -> impl Iterator<Item = (ClothingSlot, Option<ItemId>)> + '_ {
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
        Self::starter(
            &GameLevel::Ron("levels/intro.ron".into()),
            &ItemRegistry::load_default(),
        )
    }
}

impl Inventory {
    pub fn empty() -> Self {
        Self {
            items: Vec::new(),
            equipped_hands: EquippedHands::default(),
            equipped_clothing: EquippedClothing::default(),
        }
    }

    pub fn starter(level: &GameLevel, registry: &ItemRegistry) -> Self {
        let ids: &[&str] = match level {
            // Leaves MidLayer, Gloves, and OffHand open to upgrade via NPCs/quests/chests!
            GameLevel::Ron(_) => &[
                "frostbrand",
                "linen_undershirt",
                "woolen_trousers",
                "fur_boots",
                "frostfur_parka",
                "frost_scarf",
            ],
            GameLevel::Test => &["linen_undershirt", "woolen_trousers", "fur_boots"],
        };
        let items: Vec<ItemId> = ids.iter().map(|id| ItemId::new(*id)).collect();
        Self::from_starter_items(&items, registry)
    }

    pub fn from_starter_items(items: &[ItemId], registry: &ItemRegistry) -> Self {
        let mut inv = Self::empty();
        inv.loot_items(items, registry);
        inv
    }

    pub fn add_item(&mut self, item: ItemId) -> bool {
        if self.items.contains(&item) {
            return false;
        }
        self.items.push(item);
        true
    }

    pub fn loot_items(&mut self, loot: &[ItemId], registry: &ItemRegistry) -> Vec<ItemId> {
        let mut added = Vec::new();
        for item in loot {
            if self.add_item(item.clone()) {
                added.push(item.clone());
                match registry.handedness(item) {
                    Some(Handedness::TwoHanded) => {
                        if self.equipped_hands.main_hand.is_none()
                            && self.equipped_hands.off_hand.is_none()
                        {
                            self.equipped_hands.equip(item.clone(), registry);
                        }
                    }
                    Some(Handedness::MainHand) => {
                        if self.equipped_hands.main_hand.is_none() {
                            self.equipped_hands.equip(item.clone(), registry);
                        }
                    }
                    Some(Handedness::OffHand) => {
                        if self.equipped_hands.off_hand.is_none()
                            && self
                                .equipped_hands
                                .is_off_hand_occupied_by_two_handed(registry)
                                .is_none()
                        {
                            self.equipped_hands.equip(item.clone(), registry);
                        }
                    }
                    None => {
                        if let Some(slot) = registry.clothing_slot(item) {
                            if self.equipped_clothing.get(slot).is_none() {
                                self.equipped_clothing.set(slot, Some(item.clone()));
                            }
                        }
                    }
                }
            }
        }
        added
    }

    pub fn is_equipped(&self, item: &ItemId, registry: &ItemRegistry) -> bool {
        if self.equipped_hands.main_hand.as_ref() == Some(item)
            || self.equipped_hands.off_hand.as_ref() == Some(item)
        {
            return true;
        }
        if let Some(slot) = registry.clothing_slot(item) {
            return self.equipped_clothing.get(slot).as_ref() == Some(item);
        }
        false
    }

    pub fn toggle_equip(&mut self, item: &ItemId, registry: &ItemRegistry) -> bool {
        if !self.items.iter().any(|owned| owned == item) {
            return false;
        }
        if self.equipped_hands.main_hand.as_ref() == Some(item) {
            self.equipped_hands.main_hand = None;
        } else if self.equipped_hands.off_hand.as_ref() == Some(item) {
            self.equipped_hands.off_hand = None;
        } else if registry.handedness(item).is_some() {
            self.equipped_hands.equip(item.clone(), registry);
        } else if let Some(slot) = registry.clothing_slot(item) {
            if self.equipped_clothing.get(slot).as_ref() == Some(item) {
                self.equipped_clothing.set(slot, None);
            } else {
                self.equipped_clothing.set(slot, Some(item.clone()));
            }
        }
        true
    }

    pub fn unequip_clothing_slot(&mut self, slot: ClothingSlot) -> Option<ItemId> {
        let prev = self.equipped_clothing.get(slot);
        self.equipped_clothing.set(slot, None);
        prev
    }

    pub fn unequip_hand_slot(&mut self, slot: HandSlot, registry: &ItemRegistry) -> Option<ItemId> {
        self.equipped_hands.unequip_slot(slot, registry)
    }

    pub fn cycle_weapon(&mut self, registry: &ItemRegistry) -> Option<ItemId> {
        let weapons: Vec<ItemId> = self
            .items
            .iter()
            .filter(|item| registry.is_weapon(item))
            .cloned()
            .collect();
        if weapons.is_empty() {
            return None;
        }
        let next = match &self.equipped_hands.main_hand {
            Some(current) => {
                let idx = weapons.iter().position(|w| w == current).unwrap_or(0);
                weapons[(idx + 1) % weapons.len()].clone()
            }
            None => weapons[0].clone(),
        };
        self.equipped_hands.equip(next.clone(), registry);
        Some(next)
    }

    pub fn effective_weapon_stats(&self, registry: &ItemRegistry) -> (Option<ItemId>, WeaponStats) {
        let reach_bonus = self.equipped_hands.off_hand.as_ref().map_or(0.0, |id| {
            registry
                .get(id)
                .map(ItemDefinition::reach_bonus)
                .unwrap_or(0.0)
        });
        match &self.equipped_hands.main_hand {
            Some(item) => {
                let mut stats = registry.weapon_stats(item);
                stats.range += reach_bonus;
                (Some(item.clone()), stats)
            }
            None => {
                let mut stats = WeaponStats::unarmed();
                stats.range += reach_bonus;
                (None, stats)
            }
        }
    }

    pub fn total_armor(&self, registry: &ItemRegistry) -> f64 {
        let clothing_armor: f64 = self
            .equipped_clothing
            .iter()
            .filter_map(|(_, item)| item)
            .map(|id| registry.get(&id).map(ItemDefinition::armor).unwrap_or(0.0))
            .sum();
        let hand_armor: f64 = self
            .equipped_hands
            .iter()
            .map(|id| registry.get(&id).map(ItemDefinition::armor).unwrap_or(0.0))
            .sum();
        clothing_armor + hand_armor
    }

    pub fn total_warmth(&self, registry: &ItemRegistry) -> u32 {
        let clothing_warmth: i32 = self
            .equipped_clothing
            .iter()
            .filter_map(|(_, item)| item)
            .map(|id| registry.get(&id).map(ItemDefinition::warmth).unwrap_or(0))
            .sum();
        let hand_warmth: i32 = self
            .equipped_hands
            .iter()
            .map(|id| registry.get(&id).map(ItemDefinition::warmth).unwrap_or(0))
            .sum();
        (clothing_warmth + hand_warmth).max(0) as u32
    }

    pub fn compare_item(&self, item: &ItemId, registry: &ItemRegistry) -> ItemComparison {
        let item_attrs = registry.attributes(item);
        let is_equipped = self.is_equipped(item, registry);
        let label_for = |id: &ItemId| registry.name(id).to_string();
        let attrs_for = |id: &ItemId| registry.attributes(id);

        let (equipped_label, baseline) = if let Some(slot) = registry.clothing_slot(item) {
            match self.equipped_clothing.get(slot) {
                Some(current) => (label_for(&current), attrs_for(&current)),
                None => ("Empty slot".to_string(), ItemAttributes::default()),
            }
        } else {
            match registry.handedness(item) {
                Some(Handedness::MainHand) => match &self.equipped_hands.main_hand {
                    Some(current) => (label_for(current), attrs_for(current)),
                    None => ("Empty (Main Hand)".to_string(), ItemAttributes::default()),
                },
                Some(Handedness::OffHand) => {
                    if let Some(two_hand) =
                        self.equipped_hands.is_off_hand_occupied_by_two_handed(registry)
                    {
                        (
                            format!("{} (replaces 2H)", registry.name(&two_hand)),
                            attrs_for(&two_hand),
                        )
                    } else if let Some(current) = &self.equipped_hands.off_hand {
                        (label_for(current), attrs_for(current))
                    } else {
                        ("Empty (Off Hand)".to_string(), ItemAttributes::default())
                    }
                }
                Some(Handedness::TwoHanded) => match (
                    self.equipped_hands.main_hand.as_ref(),
                    self.equipped_hands.off_hand.as_ref(),
                ) {
                    (Some(m), Some(o)) => (
                        format!("{} + {}", registry.short_name(m), registry.short_name(o)),
                        attrs_for(m).add(attrs_for(o)),
                    ),
                    (Some(m), None) => (label_for(m), attrs_for(m)),
                    (None, Some(o)) => (label_for(o), attrs_for(o)),
                    (None, None) => ("Empty (Both Hands)".to_string(), ItemAttributes::default()),
                },
                None => ("Unknown item".to_string(), ItemAttributes::default()),
            }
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

pub(crate) fn sync_item_icons(
    asset_server: Res<AssetServer>,
    registry: Res<ItemRegistry>,
    mut icons: ResMut<ItemIcons>,
    mut last_generation: Local<Option<u64>>,
) {
    if *last_generation == Some(registry.generation()) {
        return;
    }
    *last_generation = Some(registry.generation());
    for id in registry.all_ids() {
        let path = registry.icon_path(id);
        if !path.is_empty() {
            icons.0.insert(id.clone(), asset_server.load(path.to_string()));
        }
    }
}

pub(crate) fn interact_with_chests(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    dialog: Option<Res<ActiveDialog>>,
    registry: Res<ItemRegistry>,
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
    let added = inventory.loot_items(&chest.contents, &registry);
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
                .map(|item| registry.name(item))
                .collect::<Vec<_>>()
                .join(", ");
            ui_state.show_notification(format!("Looted {}: {summary}", chest.label));
        }
    }
}

pub(crate) fn inventory_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    dialog: Option<Res<ActiveDialog>>,
    registry: Res<ItemRegistry>,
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
        if let Some(weapon) = inventory.cycle_weapon(&registry) {
            ui_state.show_notification(format!("Equipped {}", registry.name(&weapon)));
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
            if let Some(item) = inventory.items.get(idx).cloned() {
                let was_equipped = inventory.is_equipped(&item, &registry);
                inventory.toggle_equip(&item, &registry);
                ui_state.selected_index = idx;
                let verb = if was_equipped {
                    "Unequipped"
                } else {
                    "Equipped"
                };
                ui_state.show_notification(format!("{verb} {}", registry.name(&item)));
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
        let item = inventory.items[ui_state.selected_index].clone();
        let was_equipped = inventory.is_equipped(&item, &registry);
        inventory.toggle_equip(&item, &registry);
        let verb = if was_equipped {
            "Unequipped"
        } else {
            "Equipped"
        };
        ui_state.show_notification(format!("{verb} {}", registry.name(&item)));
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
        app.init_resource::<ItemRegistry>()
            .init_resource::<InventoryUiState>()
            .init_resource::<ItemIcons>()
            .add_systems(Startup, (sync_item_icons, ui::setup_ui).chain())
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
                    sync_item_icons,
                    tick_notification,
                    ui::update_hud_and_prompt,
                    ui::update_paper_doll,
                    ui::update_bag_and_preview,
                    ui::update_preview_popover_position,
                )
                    .chain()
                    .after(inventory_input),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> ItemId {
        ItemId::new(name)
    }

    #[test]
    fn loot_deduplicates_and_auto_equips_only_empty_slots() {
        let reg = ItemRegistry::load_default();
        let mut inv = Inventory::starter(&GameLevel::Test, &reg);
        assert_eq!(inv.equipped_hands.main_hand, None);
        assert_eq!(inv.equipped_hands.off_hand, None);
        assert_eq!(inv.equipped_clothing.base_layer, Some(id("linen_undershirt")));
        assert_eq!(inv.equipped_clothing.mid_layer, None);
        assert_eq!(inv.equipped_clothing.outer_layer, None);
        assert_eq!(inv.equipped_clothing.gloves, None);
        assert_eq!(inv.equipped_clothing.helmet, None);

        let added = inv.loot_items(
            &[
                id("frostbrand"),
                id("nordic_oak_shield"),
                id("ember_claymore"),
                id("frostbrand"),
                id("chainmail_hauberk"),
                id("frostfur_parka"),
                id("fur_mittens"),
                id("frost_scarf"),
            ],
            &reg,
        );
        assert_eq!(added.len(), 7);
        assert_eq!(inv.equipped_hands.main_hand, Some(id("frostbrand")));
        assert_eq!(inv.equipped_hands.off_hand, Some(id("nordic_oak_shield")));
        assert_eq!(inv.equipped_clothing.mid_layer, Some(id("chainmail_hauberk")));
        assert_eq!(
            inv.equipped_clothing.outer_layer,
            Some(id("frostfur_parka"))
        );
        assert_eq!(inv.equipped_clothing.gloves, Some(id("fur_mittens")));
        assert_eq!(inv.equipped_clothing.helmet, Some(id("frost_scarf")));
    }

    #[test]
    fn dual_hand_two_handed_rules_work_both_ways() {
        let reg = ItemRegistry::load_default();
        let mut inv = Inventory::starter(&GameLevel::Test, &reg);
        inv.loot_items(
            &[
                id("frostbrand"),
                id("nordic_oak_shield"),
                id("ember_claymore"),
                id("frost_lantern"),
            ],
            &reg,
        );
        assert_eq!(inv.equipped_hands.main_hand, Some(id("frostbrand")));
        assert_eq!(inv.equipped_hands.off_hand, Some(id("nordic_oak_shield")));

        // Equipping a 2H weapon clears the off-hand shield
        inv.toggle_equip(&id("ember_claymore"), &reg);
        assert_eq!(inv.equipped_hands.main_hand, Some(id("ember_claymore")));
        assert_eq!(inv.equipped_hands.off_hand, None);
        assert_eq!(
            inv.equipped_hands.is_off_hand_occupied_by_two_handed(&reg),
            Some(id("ember_claymore"))
        );

        // Equipping an off-hand lantern clears the 2H weapon from main hand
        inv.toggle_equip(&id("frost_lantern"), &reg);
        assert_eq!(inv.equipped_hands.main_hand, None);
        assert_eq!(inv.equipped_hands.off_hand, Some(id("frost_lantern")));

        // Re-equipping a 1H weapon preserves the off-hand lantern and grants reach bonus
        inv.toggle_equip(&id("frostbrand"), &reg);
        assert_eq!(inv.equipped_hands.main_hand, Some(id("frostbrand")));
        assert_eq!(inv.equipped_hands.off_hand, Some(id("frost_lantern")));
        assert_eq!(inv.effective_weapon_stats(&reg).1.range, 104.0);
    }

    #[test]
    fn compare_item_computes_accurate_deltas_for_clothing_and_2h_weapons() {
        let reg = ItemRegistry::load_default();
        let mut inv = Inventory::starter(&GameLevel::Ron("levels/intro.ron".into()), &reg);
        inv.loot_items(
            &[
                id("nordic_oak_shield"),
                id("ember_claymore"),
                id("crimson_bearcloak"),
            ],
            &reg,
        );

        let coat_cmp = inv.compare_item(&id("crimson_bearcloak"), &reg);
        assert!(!coat_cmp.is_equipped);
        assert_eq!(coat_cmp.equipped_label, "Frostfur Parka");
        assert_eq!(coat_cmp.armor_delta, 1.0);
        assert_eq!(coat_cmp.warmth_delta, 4);

        // Claymore replaces Frostbrand + Nordic Oak Shield!
        let two_h_cmp = inv.compare_item(&id("ember_claymore"), &reg);
        assert_eq!(two_h_cmp.damage_delta, 27.0);
        assert_eq!(two_h_cmp.range_delta, 32.0);
        assert_eq!(two_h_cmp.armor_delta, -3.5);
        assert_eq!(two_h_cmp.warmth_delta, 4);
        assert!(two_h_cmp.equipped_label.contains("Frostbrand"));
        assert!(two_h_cmp.equipped_label.contains("Oak Shield"));

        // Already equipped item has zero deltas
        let self_cmp = inv.compare_item(&id("frostbrand"), &reg);
        assert!(self_cmp.is_equipped);
        assert_eq!(self_cmp.damage_delta, 0.0);
    }

    #[test]
    fn armor_and_warmth_sum_across_all_nine_slots() {
        let reg = ItemRegistry::load_default();
        let mut inv = Inventory::starter(&GameLevel::Ron("levels/intro.ron".into()), &reg);
        // Starter Ron: linen_undershirt (0.5/10), woolen_trousers (1.0/12), fur_boots (1.0/15),
        // frostfur_parka (1.5/26), frost_scarf (0.5/14), frostbrand (0/0)
        assert_eq!(inv.total_armor(&reg), 4.5);
        assert_eq!(inv.total_warmth(&reg), 77);

        inv.loot_items(
            &[
                id("valkyrie_iron_shield"),
                id("chainmail_hauberk"),
                id("iron_gauntlets"),
                id("nordic_spangenhelm"),
            ],
            &reg,
        );
        inv.toggle_equip(&id("nordic_spangenhelm"), &reg);
        assert_eq!(inv.total_armor(&reg), 17.5);
        assert_eq!(inv.total_warmth(&reg), 86);
    }

    #[test]
    fn chest_interaction_respects_range_and_does_not_duplicate() {
        let reg = ItemRegistry::load_default();
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<InventoryUiState>()
            .insert_resource(reg.clone())
            .add_systems(Update, interact_with_chests);

        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Test),
                Inventory::starter(&GameLevel::Test, &reg),
                Transform::from_xyz(0.0, 0.0, 2.0),
            ))
            .id();
        let weapons_chest = app
            .world_mut()
            .spawn((
                Chest {
                    kind: ChestKind::Weapons,
                    label: "Weapons Chest".into(),
                    contents: vec![id("frostbrand"), id("ember_claymore")],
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
        assert_eq!(inv.equipped_hands.main_hand, Some(id("frostbrand")));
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

        let reg = ItemRegistry::load_default();
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<InventoryUiState>()
            .insert_resource(reg.clone())
            .add_systems(Startup, ui::setup_ui)
            .add_systems(Update, (tick_notification, ui::update_bag_and_preview).chain());

        app.world_mut().spawn((
            Player::new(&GameLevel::Test),
            Inventory::starter(&GameLevel::Test, &reg),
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
            .hovered_item = Some(id("woolen_trousers"));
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
    fn item_icons_refresh_when_registry_merges_a_pack() {
        use bevy::asset::{AssetApp, AssetPlugin};

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<ItemRegistry>()
            .init_resource::<ItemIcons>()
            .add_systems(Update, sync_item_icons);
        app.update();
        assert_eq!(app.world().resource::<ItemIcons>().0.len(), 22);

        let pack_ron = r#"(
            id: "icon_pack",
            name: "Icon Pack",
            items: [
                (
                    id: "test_relic",
                    name: "Test Relic",
                    short_name: "Relic",
                    description: "A test item.",
                    icon: "items/offhand_frost_lantern.png",
                    kind: Clothing((
                        slot: Gloves,
                        armor: 1.0,
                        warmth: 5,
                        sheet: "player/clothing/gloves_fur.png",
                    )),
                ),
            ],
        )"#;
        let catalog = super::catalog::parse_item_catalog(pack_ron.as_bytes()).unwrap();
        app.world_mut()
            .resource_mut::<ItemRegistry>()
            .merge_catalog(&catalog);
        app.update();

        let icons = app.world().resource::<ItemIcons>();
        assert_eq!(icons.0.len(), 23);
        assert!(icons.0.contains_key(&id("test_relic")));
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
        assert_eq!(read_png_dims("player/spritesheet.png"), (4608, 2048));
        assert_eq!(read_png_dims("player/sword.png"), (512, 512));
        assert_eq!(read_png_dims("enemies/frost_wolf.png"), (1536, 2048));

        let reg = ItemRegistry::load_default();
        for item in reg.all_ids() {
            let def = reg.get(item).unwrap();
            assert_eq!(read_png_dims(&def.icon), (512, 512));
            if let Some(sheet) = def.sheet_path() {
                assert_eq!(read_png_dims(sheet), (4608, 2048));
            }
        }
        for npc in [
            "npcs/elder_astrid.png",
            "npcs/blacksmith_torvald.png",
            "npcs/scout_freya.png",
            "npcs/healer_maeve.png",
        ] {
            assert_eq!(read_png_dims(npc), (512, 512));
        }
        for (path, expected) in [
            ("props/weapons_chest.png", (1024, 512)),
            ("props/clothing_chest.png", (1024, 512)),
            ("props/brazier_sheet.png", (1536, 512)),
            ("props/weapon_rack.png", (512, 512)),
            ("props/outfit_stand.png", (512, 512)),
            ("props/training_dummy.png", (512, 512)),
            ("props/ice_crystals.png", (1024, 512)),
            ("props/snow_crates_barrels.png", (1024, 512)),
        ] {
            assert_eq!(read_png_dims(path), expected, "unexpected dims for {path}");
        }
    }
}
