mod ui;

use std::collections::HashMap;

use bevy::prelude::*;

use crate::{
    player::{spawn_hit_effect, Player},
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
pub enum SwordVariant {
    Frostbrand,
    EmberClaymore,
}

impl SwordVariant {
    pub const ALL: [Self; 2] = [Self::Frostbrand, Self::EmberClaymore];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Frostbrand => "Frostbrand Longsword",
            Self::EmberClaymore => "Hearthfire Claymore",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Frostbrand => "Swift crystalline blade tuned for nimble slashes and crisp reach.",
            Self::EmberClaymore => {
                "Heavy rune-forged claymore with a sweeping ember cleave and high damage."
            }
        }
    }

    pub const fn asset_path(self) -> &'static str {
        match self {
            Self::Frostbrand => "items/sword_frostbrand.png",
            Self::EmberClaymore => "items/sword_ember_claymore.png",
        }
    }

    pub const fn stats(self) -> WeaponStats {
        match self {
            Self::Frostbrand => WeaponStats {
                range: 96.0,
                close_range: 64.0,
                cone_dot: 0.5,
                swing_duration: 0.15,
                swing_arc: 0.9,
                sprite_size: 48.0,
                damage: 25.0,
                spark_color: Color::srgba(0.58, 0.86, 1.0, 1.0),
            },
            Self::EmberClaymore => WeaponStats {
                range: 128.0,
                close_range: 80.0,
                cone_dot: 0.25,
                swing_duration: 0.24,
                swing_arc: 1.45,
                sprite_size: 62.0,
                damage: 50.0,
                spark_color: Color::srgba(1.0, 0.62, 0.22, 1.0),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ClothingSlot {
    Trousers,
    Boots,
    Tunic,
    Mail,
    Coat,
    Headgear,
}

impl ClothingSlot {
    /// Anatomical rendering order from inner/lower garments to outer/upper layers.
    pub const ALL: [Self; 6] = [
        Self::Trousers,
        Self::Boots,
        Self::Tunic,
        Self::Mail,
        Self::Coat,
        Self::Headgear,
    ];

    pub const fn z_offset(self) -> f32 {
        match self {
            Self::Trousers => 0.01,
            Self::Boots => 0.02,
            Self::Tunic => 0.03,
            Self::Mail => 0.04,
            Self::Coat => 0.05,
            Self::Headgear => 0.06,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Trousers => "Trousers",
            Self::Boots => "Boots",
            Self::Tunic => "Base Layer",
            Self::Mail => "Middle Layer",
            Self::Coat => "Outer Layer",
            Self::Headgear => "Headgear",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClothingItem {
    WoolenTrousers,
    RangerGreaves,
    FurBoots,
    IronshodBoots,
    LinenTunic,
    ChainmailHauberk,
    FrostfurParka,
    CrimsonBearcloak,
    FrostScarf,
    WolfpeltHood,
}

impl ClothingItem {
    pub const ALL: [Self; 10] = [
        Self::WoolenTrousers,
        Self::RangerGreaves,
        Self::FurBoots,
        Self::IronshodBoots,
        Self::LinenTunic,
        Self::ChainmailHauberk,
        Self::FrostfurParka,
        Self::CrimsonBearcloak,
        Self::FrostScarf,
        Self::WolfpeltHood,
    ];

    pub const fn slot(self) -> ClothingSlot {
        match self {
            Self::WoolenTrousers | Self::RangerGreaves => ClothingSlot::Trousers,
            Self::FurBoots | Self::IronshodBoots => ClothingSlot::Boots,
            Self::LinenTunic => ClothingSlot::Tunic,
            Self::ChainmailHauberk => ClothingSlot::Mail,
            Self::FrostfurParka | Self::CrimsonBearcloak => ClothingSlot::Coat,
            Self::FrostScarf | Self::WolfpeltHood => ClothingSlot::Headgear,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::WoolenTrousers => "Woolen Trousers",
            Self::RangerGreaves => "Ranger Leather Trousers",
            Self::FurBoots => "Fur-Trimmed Boots",
            Self::IronshodBoots => "Ironshod Marchers",
            Self::LinenTunic => "Quilted Linen Tunic",
            Self::ChainmailHauberk => "Mithril Chain Hauberk",
            Self::FrostfurParka => "Frostfur Parka",
            Self::CrimsonBearcloak => "Crimson Bearcloak",
            Self::FrostScarf => "Azure Frost Scarf",
            Self::WolfpeltHood => "Snow-Wolf Hood",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::WoolenTrousers => "Thick slate-blue stitched wool built for biting winds.",
            Self::RangerGreaves => "Reinforced espresso leather trousers with riveted knee pads.",
            Self::FurBoots => "Warm leather winter boots cuffed in plush white sheep fur.",
            Self::IronshodBoots => "Heavy iron-plated marchers with steel buckles for protection.",
            Self::LinenTunic => "Cream and teal quilted gambeson worn beneath outer coats.",
            Self::ChainmailHauberk => "Dithered silver-blue chainmail shirt offering strong defense.",
            Self::FrostfurParka => "Deep pine-navy coat with fur collar and parted front lapels.",
            Self::CrimsonBearcloak => "Royal crimson greatcoat draped in a wolf-fur shoulder mantle.",
            Self::FrostScarf => "Woven cobalt scarf with a trailing tail against drifting snow.",
            Self::WolfpeltHood => "Arctic fur-lined hood that frames the face in harsh blizzards.",
        }
    }

    pub const fn armor(self) -> f64 {
        match self {
            Self::WoolenTrousers => 1.0,
            Self::RangerGreaves => 2.0,
            Self::FurBoots => 1.0,
            Self::IronshodBoots => 2.0,
            Self::LinenTunic => 1.0,
            Self::ChainmailHauberk => 3.0,
            Self::FrostfurParka => 1.0,
            Self::CrimsonBearcloak => 2.0,
            Self::FrostScarf => 0.5,
            Self::WolfpeltHood => 1.5,
        }
    }

    pub const fn warmth(self) -> u32 {
        match self {
            Self::WoolenTrousers => 12,
            Self::RangerGreaves => 10,
            Self::FurBoots => 15,
            Self::IronshodBoots => 8,
            Self::LinenTunic => 14,
            Self::ChainmailHauberk => 6,
            Self::FrostfurParka => 26,
            Self::CrimsonBearcloak => 30,
            Self::FrostScarf => 14,
            Self::WolfpeltHood => 22,
        }
    }

    pub const fn sheet_path(self) -> &'static str {
        match self {
            Self::WoolenTrousers => "player/clothing/trousers_wool.png",
            Self::RangerGreaves => "player/clothing/trousers_ranger.png",
            Self::FurBoots => "player/clothing/boots_fur.png",
            Self::IronshodBoots => "player/clothing/boots_iron.png",
            Self::LinenTunic => "player/clothing/tunic_linen.png",
            Self::ChainmailHauberk => "player/clothing/tunic_chainmail.png",
            Self::FrostfurParka => "player/clothing/coat_frostfur.png",
            Self::CrimsonBearcloak => "player/clothing/coat_crimson.png",
            Self::FrostScarf => "player/clothing/head_scarf.png",
            Self::WolfpeltHood => "player/clothing/head_hood.png",
        }
    }

    pub const fn icon_path(self) -> &'static str {
        match self {
            Self::WoolenTrousers => "items/icon_trousers_wool.png",
            Self::RangerGreaves => "items/icon_trousers_ranger.png",
            Self::FurBoots => "items/icon_boots_fur.png",
            Self::IronshodBoots => "items/icon_boots_iron.png",
            Self::LinenTunic => "items/icon_tunic_linen.png",
            Self::ChainmailHauberk => "items/icon_tunic_chainmail.png",
            Self::FrostfurParka => "items/icon_coat_frostfur.png",
            Self::CrimsonBearcloak => "items/icon_coat_crimson.png",
            Self::FrostScarf => "items/icon_head_scarf.png",
            Self::WolfpeltHood => "items/icon_head_hood.png",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemId {
    Weapon(SwordVariant),
    Clothing(ClothingItem),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EquipmentSlot {
    Weapon,
    Clothing(ClothingSlot),
}

impl EquipmentSlot {
    pub const ALL: [Self; 7] = [
        Self::Clothing(ClothingSlot::Headgear),
        Self::Clothing(ClothingSlot::Tunic),
        Self::Clothing(ClothingSlot::Mail),
        Self::Clothing(ClothingSlot::Coat),
        Self::Clothing(ClothingSlot::Trousers),
        Self::Clothing(ClothingSlot::Boots),
        Self::Weapon,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Weapon => "Weapon",
            Self::Clothing(slot) => slot.label(),
        }
    }
}

impl ItemId {
    pub const fn slot(self) -> EquipmentSlot {
        match self {
            Self::Weapon(_) => EquipmentSlot::Weapon,
            Self::Clothing(item) => EquipmentSlot::Clothing(item.slot()),
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Weapon(sword) => sword.name(),
            Self::Clothing(item) => item.name(),
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Weapon(sword) => sword.description(),
            Self::Clothing(item) => item.description(),
        }
    }

    pub const fn icon_path(self) -> &'static str {
        match self {
            Self::Weapon(sword) => sword.asset_path(),
            Self::Clothing(item) => item.icon_path(),
        }
    }

    pub const fn slot_label(self) -> &'static str {
        self.slot().label()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EquippedClothing {
    pub trousers: Option<ClothingItem>,
    pub boots: Option<ClothingItem>,
    pub tunic: Option<ClothingItem>,
    pub mail: Option<ClothingItem>,
    pub coat: Option<ClothingItem>,
    pub headgear: Option<ClothingItem>,
}

impl EquippedClothing {
    pub const fn get(self, slot: ClothingSlot) -> Option<ClothingItem> {
        match slot {
            ClothingSlot::Trousers => self.trousers,
            ClothingSlot::Boots => self.boots,
            ClothingSlot::Tunic => self.tunic,
            ClothingSlot::Mail => self.mail,
            ClothingSlot::Coat => self.coat,
            ClothingSlot::Headgear => self.headgear,
        }
    }

    pub fn set(&mut self, slot: ClothingSlot, item: Option<ClothingItem>) {
        match slot {
            ClothingSlot::Trousers => self.trousers = item,
            ClothingSlot::Boots => self.boots = item,
            ClothingSlot::Tunic => self.tunic = item,
            ClothingSlot::Mail => self.mail = item,
            ClothingSlot::Coat => self.coat = item,
            ClothingSlot::Headgear => self.headgear = item,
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
    pub equipped_weapon: Option<SwordVariant>,
    pub equipped_clothing: EquippedClothing,
}

impl Default for Inventory {
    fn default() -> Self {
        Self::starter(&GameLevel::Ron("levels/intro.ron".into()))
    }
}

impl Inventory {
    pub fn equipped_in(&self, slot: EquipmentSlot) -> Option<ItemId> {
        match slot {
            EquipmentSlot::Weapon => self.equipped_weapon.map(ItemId::Weapon),
            EquipmentSlot::Clothing(slot) => {
                self.equipped_clothing.get(slot).map(ItemId::Clothing)
            }
        }
    }

    pub fn equip_in(&mut self, item: ItemId, slot: EquipmentSlot) -> bool {
        if item.slot() != slot || !self.items.contains(&item) {
            return false;
        }
        match item {
            ItemId::Weapon(weapon) => self.equipped_weapon = Some(weapon),
            ItemId::Clothing(clothing) => {
                self.equipped_clothing.set(clothing.slot(), Some(clothing));
            }
        }
        true
    }

    pub fn unequip_from(&mut self, slot: EquipmentSlot, item: ItemId) -> bool {
        if self.equipped_in(slot) != Some(item) {
            return false;
        }
        match slot {
            EquipmentSlot::Weapon => self.equipped_weapon = None,
            EquipmentSlot::Clothing(slot) => self.equipped_clothing.set(slot, None),
        }
        true
    }

    pub fn starter(level: &GameLevel) -> Self {
        match level {
            GameLevel::Ron(_) => {
                let mut inv = Self {
                    items: Vec::new(),
                    equipped_weapon: None,
                    equipped_clothing: EquippedClothing::default(),
                };
                inv.loot_items(&[
                    ItemId::Weapon(SwordVariant::Frostbrand),
                    ItemId::Clothing(ClothingItem::WoolenTrousers),
                    ItemId::Clothing(ClothingItem::FurBoots),
                    ItemId::Clothing(ClothingItem::LinenTunic),
                    ItemId::Clothing(ClothingItem::FrostfurParka),
                    ItemId::Clothing(ClothingItem::FrostScarf),
                ]);
                inv
            }
            GameLevel::Test => {
                let mut inv = Self {
                    items: Vec::new(),
                    equipped_weapon: None,
                    equipped_clothing: EquippedClothing::default(),
                };
                inv.loot_items(&[
                    ItemId::Clothing(ClothingItem::WoolenTrousers),
                    ItemId::Clothing(ClothingItem::FurBoots),
                    ItemId::Clothing(ClothingItem::LinenTunic),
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
                    ItemId::Weapon(sword) if self.equipped_weapon.is_none() => {
                        self.equipped_weapon = Some(sword);
                    }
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
            ItemId::Weapon(sword) => self.equipped_weapon == Some(sword),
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
            ItemId::Weapon(sword) => {
                if self.equipped_weapon == Some(sword) {
                    self.equipped_weapon = None;
                } else {
                    self.equipped_weapon = Some(sword);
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

    pub fn cycle_weapon(&mut self) -> Option<SwordVariant> {
        let weapons: Vec<SwordVariant> = self
            .items
            .iter()
            .filter_map(|item| match *item {
                ItemId::Weapon(sword) => Some(sword),
                ItemId::Clothing(_) => None,
            })
            .collect();
        if weapons.is_empty() {
            return None;
        }
        let next = match self.equipped_weapon {
            Some(current) => {
                let idx = weapons.iter().position(|&w| w == current).unwrap_or(0);
                weapons[(idx + 1) % weapons.len()]
            }
            None => weapons[0],
        };
        self.equipped_weapon = Some(next);
        Some(next)
    }

    pub fn total_armor(&self) -> f64 {
        self.equipped_clothing
            .iter()
            .filter_map(|(_, item)| item.map(ClothingItem::armor))
            .sum()
    }

    pub fn total_warmth(&self) -> u32 {
        self.equipped_clothing
            .iter()
            .filter_map(|(_, item)| item.map(ClothingItem::warmth))
            .sum()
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
    pub label: &'static str,
    pub contents: Vec<ItemId>,
    pub opened: bool,
}

#[derive(Resource, Debug)]
pub struct InventoryUiState {
    pub open: bool,
    pub selected_index: usize,
    dragging: Option<Entity>,
    pub notification: Option<String>,
    pub notification_timer: Timer,
}

impl Default for InventoryUiState {
    fn default() -> Self {
        Self {
            open: false,
            selected_index: 0,
            dragging: None,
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
    for sword in SwordVariant::ALL {
        let id = ItemId::Weapon(sword);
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
    mut players: Query<(&mut Player, &Transform, &mut Inventory), Without<Chest>>,
    mut chests: Query<(&mut Chest, &Transform, &mut Sprite), Without<Player>>,
    mut ui_state: Option<ResMut<InventoryUiState>>,
) {
    if !keyboard.just_pressed(KeyCode::KeyE) {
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
    mut ui_state: ResMut<InventoryUiState>,
    mut players: Query<&mut Inventory, With<Player>>,
) {
    if keyboard.just_pressed(KeyCode::KeyI) || keyboard.just_pressed(KeyCode::Tab) {
        ui_state.open = !ui_state.open;
        if !ui_state.open {
            ui_state.dragging = None;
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
                let verb = if was_equipped { "Unequipped" } else { "Equipped" };
                ui_state.show_notification(format!("{verb} {}", item.name()));
            }
        }
    }

    if !inventory.items.is_empty() && ui_state.selected_index >= inventory.items.len() {
        ui_state.selected_index = inventory.items.len() - 1;
    }

    if !ui_state.open || inventory.items.is_empty() {
        return;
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
        let verb = if was_equipped { "Unequipped" } else { "Equipped" };
        ui_state.show_notification(format!("{verb} {}", item.name()));
    }
}

fn tick_notification(time: Res<Time>, mut ui_state: ResMut<InventoryUiState>) {
    if ui_state.notification.is_some() && ui_state.notification_timer.tick(time.delta()).just_finished()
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
                (tick_notification, ui::update_ui)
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
        assert_eq!(inv.equipped_weapon, None);
        assert_eq!(inv.equipped_clothing.tunic, Some(ClothingItem::LinenTunic));
        assert_eq!(inv.equipped_clothing.mail, None);
        assert_eq!(inv.equipped_clothing.coat, None);
        assert_eq!(inv.equipped_clothing.headgear, None);

        let added = inv.loot_items(&[
            ItemId::Weapon(SwordVariant::Frostbrand),
            ItemId::Weapon(SwordVariant::EmberClaymore),
            ItemId::Weapon(SwordVariant::Frostbrand),
            ItemId::Clothing(ClothingItem::ChainmailHauberk),
            ItemId::Clothing(ClothingItem::FrostfurParka),
            ItemId::Clothing(ClothingItem::CrimsonBearcloak),
            ItemId::Clothing(ClothingItem::FrostScarf),
        ]);
        assert_eq!(added.len(), 6);
        assert_eq!(inv.equipped_weapon, Some(SwordVariant::Frostbrand));
        assert_eq!(inv.equipped_clothing.tunic, Some(ClothingItem::LinenTunic));
        assert_eq!(
            inv.equipped_clothing.mail,
            Some(ClothingItem::ChainmailHauberk)
        );
        assert_eq!(inv.equipped_clothing.coat, Some(ClothingItem::FrostfurParka));
        assert_eq!(inv.equipped_clothing.headgear, Some(ClothingItem::FrostScarf));
    }

    #[test]
    fn toggle_equip_swaps_variants_and_unequips() {
        let mut inv = Inventory::starter(&GameLevel::Test);
        inv.loot_items(&[
            ItemId::Clothing(ClothingItem::FrostfurParka),
            ItemId::Clothing(ClothingItem::CrimsonBearcloak),
        ]);
        assert_eq!(inv.equipped_clothing.coat, Some(ClothingItem::FrostfurParka));

        inv.toggle_equip(ItemId::Clothing(ClothingItem::CrimsonBearcloak));
        assert_eq!(
            inv.equipped_clothing.coat,
            Some(ClothingItem::CrimsonBearcloak)
        );

        inv.toggle_equip(ItemId::Clothing(ClothingItem::CrimsonBearcloak));
        assert_eq!(inv.equipped_clothing.coat, None);

        assert!(!inv.toggle_equip(ItemId::Weapon(SwordVariant::EmberClaymore)));
    }

    #[test]
    fn slot_operations_reject_unowned_or_incompatible_items_and_preserve_gear() {
        let mut inv = Inventory::starter(&GameLevel::Test);
        let tunic = ItemId::Clothing(ClothingItem::LinenTunic);
        let coat = ItemId::Clothing(ClothingItem::FrostfurParka);
        let tunic_slot = EquipmentSlot::Clothing(ClothingSlot::Tunic);
        let coat_slot = EquipmentSlot::Clothing(ClothingSlot::Coat);

        assert!(!inv.equip_in(coat, coat_slot));
        inv.add_item(coat);
        assert!(!inv.equip_in(coat, tunic_slot));
        assert_eq!(inv.equipped_in(tunic_slot), Some(tunic));
        assert!(!inv.unequip_from(tunic_slot, coat));
        assert!(inv.equip_in(coat, coat_slot));
        assert!(inv.unequip_from(coat_slot, coat));
        assert!(inv.items.contains(&coat));
        assert_eq!(inv.equipped_in(tunic_slot), Some(tunic));
    }

    #[test]
    fn cycle_weapon_switches_between_owned_swords() {
        let mut inv = Inventory::starter(&GameLevel::Test);
        assert_eq!(inv.cycle_weapon(), None);

        inv.loot_items(&[
            ItemId::Weapon(SwordVariant::Frostbrand),
            ItemId::Weapon(SwordVariant::EmberClaymore),
        ]);
        assert_eq!(inv.equipped_weapon, Some(SwordVariant::Frostbrand));
        assert_eq!(inv.cycle_weapon(), Some(SwordVariant::EmberClaymore));
        assert_eq!(inv.cycle_weapon(), Some(SwordVariant::Frostbrand));
    }

    #[test]
    fn armor_and_warmth_sum_across_all_six_slots() {
        let mut inv = Inventory::starter(&GameLevel::Ron("levels/intro.ron".into()));
        assert_eq!(inv.total_armor(), 4.5);
        assert_eq!(inv.total_warmth(), 81);

        inv.loot_items(&[
            ItemId::Clothing(ClothingItem::RangerGreaves),
            ItemId::Clothing(ClothingItem::IronshodBoots),
            ItemId::Clothing(ClothingItem::ChainmailHauberk),
            ItemId::Clothing(ClothingItem::CrimsonBearcloak),
            ItemId::Clothing(ClothingItem::WolfpeltHood),
        ]);
        inv.toggle_equip(ItemId::Clothing(ClothingItem::RangerGreaves));
        inv.toggle_equip(ItemId::Clothing(ClothingItem::IronshodBoots));
        inv.toggle_equip(ItemId::Clothing(ClothingItem::CrimsonBearcloak));
        inv.toggle_equip(ItemId::Clothing(ClothingItem::WolfpeltHood));
        assert_eq!(inv.total_armor(), 11.5);
        assert_eq!(inv.total_warmth(), 90);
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
                    label: "Weapons Chest",
                    contents: vec![
                        ItemId::Weapon(SwordVariant::Frostbrand),
                        ItemId::Weapon(SwordVariant::EmberClaymore),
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
        assert_eq!(app.world().get::<Inventory>(player).unwrap().equipped_weapon, None);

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
        assert_eq!(
            app.world()
                .get::<Sprite>(weapons_chest)
                .unwrap()
                .texture_atlas
                .as_ref()
                .unwrap()
                .index,
            1
        );
        let inv = app.world().get::<Inventory>(player).unwrap();
        assert_eq!(inv.equipped_weapon, Some(SwordVariant::Frostbrand));
        let item_count = inv.items.len();
        assert!(inv.items.contains(&ItemId::Weapon(SwordVariant::EmberClaymore)));
        assert!(matches!(
            app.world().get::<Player>(player).unwrap().action,
            Some(crate::player::PlayerAction::Interact(_))
        ));

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();
        assert_eq!(app.world().get::<Inventory>(player).unwrap().items.len(), item_count);
    }

    #[test]
    fn notification_tick_does_not_rebuild_inventory_rows() {
        use std::time::Duration;

        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<InventoryUiState>()
            .add_systems(Startup, ui::setup_ui)
            .add_systems(Update, (tick_notification, ui::update_ui).chain());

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

        // Advance notification timer while modal stays open — row entities must stay stable
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(500));
        app.update();
        let after_tick_rows: Vec<Entity> = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<&Children, With<ui::ItemListContainer>>();
            q.single(world).unwrap().iter().collect()
        };
        assert_eq!(after_tick_rows, initial_rows);

        // Changing selection rebuilds rows with updated highlight
        app.world_mut().resource_mut::<InventoryUiState>().selected_index = 1;
        app.update();
        let after_select_rows: Vec<Entity> = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<&Children, With<ui::ItemListContainer>>();
            q.single(world).unwrap().iter().collect()
        };
        assert_eq!(after_select_rows.len(), 3);
        assert_ne!(after_select_rows, initial_rows);
    }

    #[test]
    fn all_generated_png_assets_exist_with_expected_dimensions() {
        fn read_png_dims(rel_path: &str) -> (u32, u32) {
            let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets")
                .join(rel_path);
            let bytes = std::fs::read(&full)
                .unwrap_or_else(|err| panic!("missing asset {}: {err}", full.display()));
            assert!(bytes.len() >= 24, "truncated PNG: {}", full.display());
            assert_eq!(&bytes[0..8], b"\x89PNG\r\n\x1a\n", "bad PNG sig: {}", full.display());
            let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
            let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
            (width, height)
        }

        assert_eq!(read_png_dims("player/spritesheet.png"), (864, 192));
        for clothing in ClothingItem::ALL {
            assert_eq!(read_png_dims(clothing.sheet_path()), (864, 192));
            assert_eq!(read_png_dims(clothing.icon_path()), (32, 32));
        }
        for sword in SwordVariant::ALL {
            assert_eq!(read_png_dims(sword.asset_path()), (64, 64));
        }
        assert_eq!(read_png_dims("player/sword.png"), (64, 64));

        for (path, expected) in [
            ("props/weapons_chest.png", (128, 64)),
            ("props/clothing_chest.png", (128, 64)),
            ("props/brazier_sheet.png", (192, 64)),
            ("props/weapon_rack.png", (64, 64)),
            ("props/outfit_stand.png", (64, 64)),
            ("props/training_dummy.png", (64, 64)),
            ("props/ice_crystals.png", (128, 64)),
            ("props/snow_crates_barrels.png", (128, 64)),
        ] {
            assert_eq!(read_png_dims(path), expected, "unexpected dims for {path}");
        }
    }
}
