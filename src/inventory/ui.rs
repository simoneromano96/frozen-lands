use bevy::{input::mouse::MouseScrollUnit, prelude::*};

use crate::player::Player;

use super::{
    Chest, EquipmentSlot, Inventory, InventoryUiState, ItemIcons, ItemId, CHEST_INTERACT_RANGE,
};

#[derive(Component)]
pub(super) struct EquipmentHudUi;

#[derive(Component)]
pub(super) struct ChestPromptUi;

#[derive(Component)]
pub(super) struct InventoryModalUi;

#[derive(Component)]
pub(super) struct EquippedSummaryText;

#[derive(Component)]
pub(super) struct ItemListContainer;

#[derive(Component)]
pub(super) struct EquipmentSlotsContainer;

#[derive(Component)]
pub(super) struct SelectedDescriptionText;

#[derive(Component, Clone, Copy)]
enum DragSource {
    Bag(ItemId),
    Equipped(EquipmentSlot, ItemId),
}

impl DragSource {
    fn item(self) -> ItemId {
        match self {
            Self::Bag(item) | Self::Equipped(_, item) => item,
        }
    }

    fn is_valid(self, inventory: &Inventory) -> bool {
        match self {
            Self::Bag(item) => inventory.items.contains(&item),
            Self::Equipped(slot, item) => inventory.equipped_in(slot) == Some(item),
        }
    }
}

#[derive(Component)]
pub(super) struct DragPreview;

fn drag_start(
    event: On<PointerDragStart>,
    sources: Query<&DragSource>,
    icons: Option<Res<ItemIcons>>,
    mut state: ResMut<InventoryUiState>,
    mut preview: Query<(&mut Node, &mut ImageNode, &mut Visibility), With<DragPreview>>,
) {
    if event.button != PointerButton::Primary || !state.open {
        return;
    }
    let (Ok(source), Ok((mut node, mut image, mut visibility))) =
        (sources.get(event.entity), preview.single_mut())
    else {
        return;
    };
    state.dragging = Some(event.entity);
    image.image = icons
        .as_ref()
        .and_then(|icons| icons.0.get(&source.item()))
        .cloned()
        .unwrap_or_default();
    node.left = px(event.pointer.position.x + 12.0);
    node.top = px(event.pointer.position.y + 12.0);
    *visibility = Visibility::Visible;
}

fn drag_move(event: On<PointerDrag>, mut preview: Query<&mut Node, With<DragPreview>>) {
    if event.button == PointerButton::Primary {
        if let Ok(mut node) = preview.single_mut() {
            node.left = px(event.pointer.position.x + 12.0);
            node.top = px(event.pointer.position.y + 12.0);
        }
    }
}

fn drag_end(
    event: On<PointerDragEnd>,
    mut preview: Query<&mut Visibility, With<DragPreview>>,
    mut state: ResMut<InventoryUiState>,
) {
    if event.button == PointerButton::Primary {
        state.dragging = None;
        if let Ok(mut visibility) = preview.single_mut() {
            *visibility = Visibility::Hidden;
        }
    }
}

fn drag_cancel(
    _: On<PointerCancel>,
    mut preview: Query<&mut Visibility, With<DragPreview>>,
    mut state: ResMut<InventoryUiState>,
) {
    state.dragging = None;
    if let Ok(mut visibility) = preview.single_mut() {
        *visibility = Visibility::Hidden;
    }
}

fn drop_on_equipment(
    mut event: On<PointerDragDrop>,
    slots: Query<&EquipmentSlotUi>,
    sources: Query<&DragSource>,
    mut players: Query<&mut Inventory, With<Player>>,
    mut state: ResMut<InventoryUiState>,
) {
    event.propagate(false);
    if event.button != PointerButton::Primary
        || !state.open
        || state.dragging != Some(event.dropped)
    {
        return;
    }
    let (Ok(slot), Ok(source), Ok(mut inventory)) = (
        slots.get(event.entity),
        sources.get(event.dropped),
        players.single_mut(),
    ) else {
        return;
    };
    let item = source.item();
    if !source.is_valid(&inventory) {
        return;
    }
    if inventory.equip_in(item, slot.0) {
        state.show_notification(format!("Equipped {}", item.name()));
    } else {
        state.show_notification(format!("{} belongs in {}", item.name(), item.slot_label()));
    }
}

fn drop_on_bag(
    mut event: On<PointerDragDrop>,
    sources: Query<&DragSource>,
    mut players: Query<&mut Inventory, With<Player>>,
    mut state: ResMut<InventoryUiState>,
) {
    event.propagate(false);
    if event.button != PointerButton::Primary
        || !state.open
        || state.dragging != Some(event.dropped)
    {
        return;
    }
    if let (Ok(DragSource::Equipped(slot, item)), Ok(mut inventory)) =
        (sources.get(event.dropped), players.single_mut())
    {
        if inventory.unequip_from(*slot, *item) {
            state.show_notification(format!("Unequipped {}", item.name()));
        }
    }
}

fn scroll_panel(event: On<PointerScroll>, mut panels: Query<(&mut ScrollPosition, &ComputedNode)>) {
    if let Ok((mut position, node)) = panels.get_mut(event.entity) {
        let delta = match event.unit {
            MouseScrollUnit::Line => event.y * 20.0,
            MouseScrollUnit::Pixel => event.y,
        };
        let range = (node.content_size.y - node.size.y).max(0.0) * node.inverse_scale_factor;
        position.y = (position.y - delta).clamp(0.0, range);
    }
}

#[derive(Component)]
struct EquipmentSlotUi(EquipmentSlot);

pub(super) fn setup_ui(mut commands: Commands) {
    commands.spawn((
        DragPreview,
        ImageNode::default(),
        Node {
            position_type: PositionType::Absolute,
            width: px(40),
            height: px(40),
            ..default()
        },
        Pickable::IGNORE,
        GlobalZIndex(100),
        Visibility::Hidden,
    ));
    // Top-left equipment status HUD beneath HealthUi
    commands.spawn((
        EquipmentHudUi,
        Text::new(""),
        TextFont::from_font_size(14.0),
        TextColor(Color::srgb(0.92, 0.96, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            top: px(58),
            left: px(12),
            padding: UiRect::all(px(8)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BorderColor::all(Color::srgba(0.55, 0.78, 0.95, 0.45)),
        BackgroundColor(Color::srgba(0.05, 0.08, 0.14, 0.78)),
    ));

    // Bottom-center chest prompt & loot notification toast
    commands.spawn((
        ChestPromptUi,
        Text::new(""),
        TextFont::from_font_size(15.0),
        TextColor(Color::srgb(1.0, 0.94, 0.76)),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(20),
            left: percent(20),
            right: percent(20),
            padding: UiRect::axes(px(14), px(8)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        TextLayout::justify(Justify::Center),
        BorderColor::all(Color::srgba(0.95, 0.78, 0.36, 0.7)),
        BackgroundColor(Color::srgba(0.07, 0.09, 0.15, 0.88)),
        GlobalZIndex(5),
        Visibility::Hidden,
    ));

    // Centered inventory overlay modal
    let modal = commands
        .spawn((
            InventoryModalUi,
            Node {
                position_type: PositionType::Absolute,
                top: percent(10),
                bottom: percent(10),
                left: percent(12),
                right: percent(12),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(16)),
                row_gap: px(12),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.58, 0.82, 0.98, 0.7)),
            BackgroundColor(Color::srgba(0.06, 0.09, 0.15, 0.94)),
            GlobalZIndex(10),
            Visibility::Hidden,
        ))
        .id();

    commands.entity(modal).with_children(|root| {
        root.spawn((
            Text::new("INVENTORY & EQUIPMENT"),
            TextFont::from_font_size(20.0),
            TextColor(Color::srgb(0.86, 0.95, 1.0)),
        ));

        root.spawn(Node {
            flex_direction: FlexDirection::Row,
            flex_grow: 1.0,
            column_gap: px(16),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|columns| {
            // Left column: equipped slots & stats summary
            columns
                .spawn((
                    Node {
                        width: percent(42),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(px(12)),
                        row_gap: px(8),
                        overflow: Overflow::scroll_y(),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(0.45, 0.62, 0.78, 0.45)),
                    BackgroundColor(Color::srgba(0.10, 0.14, 0.22, 0.85)),
                ))
                .observe(scroll_panel)
                .with_children(|left| {
                    left.spawn((
                        Text::new("Equipped Layers & Weapon"),
                        TextFont::from_font_size(16.0),
                        TextColor(Color::srgb(1.0, 0.88, 0.56)),
                    ));
                    left.spawn((
                        EquipmentSlotsContainer,
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(4),
                            ..default()
                        },
                    ));
                    left.spawn((
                        EquippedSummaryText,
                        Text::new(""),
                        TextFont::from_font_size(14.0),
                        TextColor(Color::srgb(0.92, 0.95, 0.99)),
                    ));
                });

            // Right column: owned items list
            columns
                .spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(px(12)),
                        row_gap: px(6),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(6)),
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(0.45, 0.62, 0.78, 0.45)),
                    BackgroundColor(Color::srgba(0.10, 0.14, 0.22, 0.85)),
                ))
                .observe(drop_on_bag)
                .observe(scroll_panel)
                .with_children(|right| {
                    right.spawn((
                        Text::new("Owned Gear / Bag"),
                        TextFont::from_font_size(16.0),
                        TextColor(Color::srgb(0.68, 0.88, 1.0)),
                    ));
                    right.spawn((
                        ItemListContainer,
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(4),
                            ..default()
                        },
                    ));
                });
        });

        root.spawn((
            SelectedDescriptionText,
            Text::new(""),
            TextFont::from_font_size(13.0),
            TextColor(Color::srgb(0.80, 0.86, 0.94)),
        ));
    });
}

pub(super) fn update_ui(
    mut commands: Commands,
    mut ui_state: ResMut<InventoryUiState>,
    icons: Option<Res<ItemIcons>>,
    players: Query<(Ref<'_, Inventory>, &Transform), With<Player>>,
    chests: Query<(&Chest, &Transform)>,
    mut hud_text: Query<
        &mut Text,
        (
            With<EquipmentHudUi>,
            Without<ChestPromptUi>,
            Without<EquippedSummaryText>,
            Without<SelectedDescriptionText>,
        ),
    >,
    mut prompt_query: Query<
        (&mut Text, &mut Visibility),
        (
            With<ChestPromptUi>,
            Without<EquipmentHudUi>,
            Without<InventoryModalUi>,
            Without<EquippedSummaryText>,
            Without<SelectedDescriptionText>,
        ),
    >,
    mut modal_vis: Query<&mut Visibility, (With<InventoryModalUi>, Without<ChestPromptUi>)>,
    mut summary_text: Query<
        &mut Text,
        (
            With<EquippedSummaryText>,
            Without<EquipmentHudUi>,
            Without<ChestPromptUi>,
            Without<SelectedDescriptionText>,
        ),
    >,
    mut desc_text: Query<
        &mut Text,
        (
            With<SelectedDescriptionText>,
            Without<EquipmentHudUi>,
            Without<ChestPromptUi>,
            Without<EquippedSummaryText>,
        ),
    >,
    item_list_query: Query<(Entity, Option<&Children>), With<ItemListContainer>>,
    slot_list_query: Query<(Entity, Option<&Children>), With<EquipmentSlotsContainer>>,
    mut preview_visibility: Query<
        &mut Visibility,
        (
            With<DragPreview>,
            Without<ChestPromptUi>,
            Without<InventoryModalUi>,
        ),
    >,
    mut last_rendered_selection: Local<Option<usize>>,
) {
    let Ok((inventory, player_transform)) = players.single() else {
        return;
    };

    // Update top-left compact HUD
    let weapon_name = inventory.equipped_weapon.map_or("Unarmed", |w| w.name());
    let hud_label = format!(
        "Weapon: {weapon_name}\nArmor: {:.1}  Warmth: {}  Bag: {}\n[E] Chest  [I/Tab] Inventory  [Q] Swap Sword",
        inventory.total_armor(),
        inventory.total_warmth(),
        inventory.items.len()
    );
    for mut text in &mut hud_text {
        if text.0 != hud_label {
            text.0.clone_from(&hud_label);
        }
    }

    // Update chest interaction prompt / toast notification
    let player_pos = player_transform.translation.truncate();
    let nearby_chest = chests
        .iter()
        .filter(|(chest, _)| !chest.opened)
        .filter_map(|(chest, transform)| {
            let d = player_pos.distance(transform.translation.truncate());
            (d <= CHEST_INTERACT_RANGE).then_some((d, chest.label))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, label)| label);

    for (mut text, mut visibility) in &mut prompt_query {
        if let Some(note) = &ui_state.notification {
            if text.0 != *note {
                text.0.clone_from(note);
            }
            *visibility = Visibility::Visible;
        } else if let Some(label) = nearby_chest {
            let msg = format!("[E] Open {label}");
            if text.0 != msg {
                text.0.clone_from(&msg);
            }
            *visibility = Visibility::Visible;
        } else {
            *visibility = Visibility::Hidden;
        }
    }

    // Toggle inventory modal visibility
    for mut vis in &mut modal_vis {
        *vis = if ui_state.open {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    if !ui_state.open {
        *last_rendered_selection = None;
        if let Ok(mut visibility) = preview_visibility.single_mut() {
            *visibility = Visibility::Hidden;
        }
        return;
    }

    // Rebuild modal summary and list only when inventory or UI selection changed
    if !inventory.is_changed() && *last_rendered_selection == Some(ui_state.selected_index) {
        return;
    }
    if ui_state.dragging.take().is_some() {
        if let Ok(mut visibility) = preview_visibility.single_mut() {
            *visibility = Visibility::Hidden;
        }
    }
    *last_rendered_selection = Some(ui_state.selected_index);

    let weapon_stats = inventory.equipped_weapon.map_or_else(
        || String::from("Unarmed: Dmg 10, Reach 72"),
        |weapon| {
            let stats = weapon.stats();
            format!("Dmg {:.0}, Reach {:.0}", stats.damage, stats.range)
        },
    );
    let summary = format!(
        "{weapon_stats}\nArmor: {:.1}   Warmth: {}",
        inventory.total_armor(),
        inventory.total_warmth()
    );
    for mut text in &mut summary_text {
        if text.0 != summary {
            text.0.clone_from(&summary);
        }
    }

    let footer = if let Some(&item) = inventory.items.get(ui_state.selected_index) {
        format!(
            "{} [{}]: {}   |   Drag to a slot or bag; click/Enter to toggle; I/Tab closes",
            item.name(),
            item.slot_label(),
            item.description()
        )
    } else {
        String::from("Your bag is empty. Open chests in the level with [E].   |   [I/Tab] Close")
    };
    for mut text in &mut desc_text {
        if text.0 != footer {
            text.0.clone_from(&footer);
        }
    }

    let Ok((slots_container, slot_children)) = slot_list_query.single() else {
        return;
    };
    if let Some(children) = slot_children {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }
    commands.entity(slots_container).with_children(|parent| {
        for slot in EquipmentSlot::ALL {
            let item = inventory.equipped_in(slot);
            let mut row = parent.spawn((
                EquipmentSlotUi(slot),
                Node {
                    min_height: px(38),
                    flex_shrink: 0.0,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    padding: UiRect::axes(px(6), px(3)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BorderColor::all(Color::srgba(0.55, 0.72, 0.85, 0.7)),
                BackgroundColor(Color::srgba(0.13, 0.21, 0.29, 0.95)),
            ));
            row.observe(drop_on_equipment)
                .observe(drag_start)
                .observe(drag_move)
                .observe(drag_end)
                .observe(drag_cancel);
            if let Some(item) = item {
                row.insert(DragSource::Equipped(slot, item)).observe(
                    move |event: On<PointerClick>,
                          mut players: Query<&mut Inventory, With<Player>>,
                          mut state: ResMut<InventoryUiState>| {
                        if event.button == PointerButton::Primary
                            && state.open
                            && state.dragging.is_none()
                        {
                            if let Ok(mut inventory) = players.single_mut() {
                                if inventory.unequip_from(slot, item) {
                                    state.show_notification(format!("Unequipped {}", item.name()));
                                }
                            }
                        }
                    },
                );
            }

            row.with_children(|row| {
                if let Some(item) = item {
                    let icon = icons
                        .as_ref()
                        .and_then(|icons| icons.0.get(&item))
                        .cloned()
                        .unwrap_or_default();
                    row.spawn((
                        ImageNode::new(icon),
                        Node {
                            width: px(28),
                            height: px(28),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                }
                row.spawn((
                    Text::new(format!(
                        "{}: {}",
                        slot.label(),
                        item.map_or("Empty", ItemId::name)
                    )),
                    TextFont::from_font_size(13.0),
                    TextColor(Color::srgb(0.92, 0.95, 0.99)),
                    Pickable::IGNORE,
                ));
            });
        }
    });

    let Ok((container, children)) = item_list_query.single() else {
        return;
    };
    if let Some(children) = children {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    let items: Vec<(usize, ItemId, bool)> = inventory
        .items
        .iter()
        .copied()
        .enumerate()
        .map(|(idx, item)| (idx, item, inventory.is_equipped(item)))
        .collect();

    commands.entity(container).with_children(|parent| {
        for (idx, item, equipped) in items {
            let selected = idx == ui_state.selected_index;
            let bg = if selected {
                Color::srgba(0.20, 0.34, 0.50, 0.96)
            } else if equipped {
                Color::srgba(0.14, 0.24, 0.34, 0.9)
            } else {
                Color::srgba(0.10, 0.14, 0.22, 0.85)
            };
            let border = if selected {
                Color::srgba(0.98, 0.82, 0.36, 0.95)
            } else if equipped {
                Color::srgba(0.42, 0.84, 0.66, 0.75)
            } else {
                Color::srgba(0.35, 0.45, 0.58, 0.45)
            };
            let hotkey = if idx < 9 {
                format!("[{}] ", idx + 1)
            } else {
                String::new()
            };
            let badge = if equipped { " [EQUIPPED]" } else { "" };
            let icon_handle = icons
                .as_ref()
                .and_then(|res| res.0.get(&item).cloned())
                .unwrap_or_default();

            let row_text = format!("{hotkey}{} ({}){badge}", item.name(), item.slot_label());

            parent
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: px(10),
                        flex_shrink: 0.0,
                        padding: UiRect::axes(px(8), px(6)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BorderColor::all(border),
                    BackgroundColor(bg),
                    DragSource::Bag(item),
                ))
                .observe(drag_start)
                .observe(drag_move)
                .observe(drag_end)
                .observe(drag_cancel)
                .observe(
                    move |event: On<PointerClick>,
                          mut players: Query<&mut Inventory, With<Player>>,
                          mut state: ResMut<InventoryUiState>| {
                        if event.button == PointerButton::Primary
                            && state.open
                            && state.dragging.is_none()
                        {
                            if let Ok(mut inv) = players.single_mut() {
                                let was_equipped = inv.is_equipped(item);
                                inv.toggle_equip(item);
                                state.selected_index = idx;
                                let verb = if was_equipped {
                                    "Unequipped"
                                } else {
                                    "Equipped"
                                };
                                state.show_notification(format!("{verb} {}", item.name()));
                            }
                        }
                    },
                )
                .with_children(|row| {
                    row.spawn((
                        ImageNode::new(icon_handle),
                        Node {
                            width: px(28),
                            height: px(28),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    row.spawn((
                        Text::new(row_text),
                        TextFont::from_font_size(14.0),
                        TextColor(if equipped {
                            Color::srgb(0.84, 1.0, 0.88)
                        } else {
                            Color::srgb(0.92, 0.95, 1.0)
                        }),
                        Pickable::IGNORE,
                    ));
                });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::ClothingItem, GameLevel};
    use bevy::{
        camera::NormalizedRenderTarget,
        picking::{
            backend::HitData,
            events::Pointer,
            pointer::{Location, PointerId},
        },
    };
    use std::time::Duration;

    fn pointer() -> Pointer {
        Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 800,
                    height: 600,
                },
                position: Vec2::new(100.0, 100.0),
            },
        )
    }

    fn hit() -> HitData {
        HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
    }

    fn start(world: &mut World, source: Entity) {
        world.trigger(PointerDragStart {
            entity: source,
            pointer: pointer(),
            button: PointerButton::Primary,
            hit: hit(),
        });
    }

    fn drop_and_end(world: &mut World, source: Entity, target: Entity) {
        world.trigger(PointerDragDrop {
            entity: target,
            pointer: pointer(),
            button: PointerButton::Primary,
            dropped: source,
            hit: hit(),
        });
        world.trigger(PointerDragEnd {
            entity: source,
            pointer: pointer(),
            button: PointerButton::Primary,
            distance: Vec2::new(10.0, 10.0),
        });
    }

    fn bag_item(world: &mut World, item: ItemId) -> Entity {
        world
            .query::<(Entity, &DragSource)>()
            .iter(world)
            .find_map(|(entity, source)| {
                matches!(source, DragSource::Bag(found) if *found == item).then_some(entity)
            })
            .unwrap()
    }

    fn slot(world: &mut World, target: EquipmentSlot) -> Entity {
        world
            .query::<(Entity, &EquipmentSlotUi)>()
            .iter(world)
            .find_map(|(entity, slot)| (slot.0 == target).then_some(entity))
            .unwrap()
    }

    #[test]
    fn dragging_equips_swaps_rejects_mismatches_and_unequips_to_bag() {
        let mut app = App::new();
        app.world_mut().register_component::<Window>();
        app.init_resource::<InventoryUiState>()
            .add_systems(Startup, setup_ui)
            .add_systems(Update, update_ui);
        let mut inventory = Inventory::starter(&GameLevel::Test);
        let first = ItemId::Clothing(ClothingItem::FrostfurParka);
        let second = ItemId::Clothing(ClothingItem::CrimsonBearcloak);
        inventory.add_item(first);
        inventory.add_item(second);
        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Test),
                inventory,
                Transform::default(),
            ))
            .id();
        app.world_mut().resource_mut::<InventoryUiState>().open = true;
        app.update();

        let source = bag_item(app.world_mut(), first);
        let wrong_slot = slot(app.world_mut(), EquipmentSlot::Weapon);
        start(app.world_mut(), source);
        app.update();
        assert_eq!(
            app.world().resource::<InventoryUiState>().dragging,
            Some(source)
        );
        app.world_mut().trigger(PointerClick {
            entity: source,
            pointer: pointer(),
            button: PointerButton::Primary,
            hit: hit(),
            duration: Duration::from_millis(100),
            count: 1,
        });
        drop_and_end(app.world_mut(), source, wrong_slot);
        assert_eq!(
            app.world()
                .get::<Inventory>(player)
                .unwrap()
                .equipped_in(first.slot()),
            None
        );
        assert!(app
            .world()
            .resource::<InventoryUiState>()
            .notification
            .as_ref()
            .unwrap()
            .contains("belongs in"));
        app.update();

        let source = bag_item(app.world_mut(), first);
        let target = slot(app.world_mut(), first.slot());
        start(app.world_mut(), source);
        drop_and_end(app.world_mut(), source, target);
        assert_eq!(
            app.world()
                .get::<Inventory>(player)
                .unwrap()
                .equipped_in(first.slot()),
            Some(first)
        );
        app.update();

        let source = bag_item(app.world_mut(), second);
        let target = slot(app.world_mut(), second.slot());
        start(app.world_mut(), source);
        drop_and_end(app.world_mut(), source, target);
        let inventory = app.world().get::<Inventory>(player).unwrap();
        assert_eq!(inventory.equipped_in(second.slot()), Some(second));
        assert!(inventory.items.contains(&first));
        app.update();

        let source = slot(app.world_mut(), second.slot());
        let bag_row = bag_item(app.world_mut(), first);
        start(app.world_mut(), source);
        assert_eq!(
            app.world().resource::<InventoryUiState>().dragging,
            Some(source)
        );
        drop_and_end(app.world_mut(), source, bag_row);
        let inventory = app.world().get::<Inventory>(player).unwrap();
        assert_eq!(inventory.equipped_in(second.slot()), None);
        assert!(inventory.items.contains(&second));
        app.update();

        let source = bag_item(app.world_mut(), first);
        start(app.world_mut(), source);
        let preview = app
            .world_mut()
            .query_filtered::<Entity, With<DragPreview>>()
            .single(app.world())
            .unwrap();
        assert_eq!(
            *app.world().get::<Visibility>(preview).unwrap(),
            Visibility::Visible
        );
        app.world_mut()
            .resource_mut::<InventoryUiState>()
            .selected_index = 1;
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(preview).unwrap(),
            Visibility::Hidden
        );
        assert_eq!(app.world().resource::<InventoryUiState>().dragging, None);
    }
}
