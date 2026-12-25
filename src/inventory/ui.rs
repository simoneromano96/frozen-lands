use bevy::prelude::*;

use crate::player::Player;

use super::{
    Chest, ClothingSlot, Inventory, InventoryUiState, ItemIcons, ItemId, CHEST_INTERACT_RANGE,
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
pub(super) struct SelectedDescriptionText;

pub(super) fn setup_ui(mut commands: Commands) {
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
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(0.45, 0.62, 0.78, 0.45)),
                    BackgroundColor(Color::srgba(0.10, 0.14, 0.22, 0.85)),
                ))
                .with_children(|left| {
                    left.spawn((
                        Text::new("Equipped Layers & Weapon"),
                        TextFont::from_font_size(16.0),
                        TextColor(Color::srgb(1.0, 0.88, 0.56)),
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
                .with_children(|right| {
                    right.spawn((
                        Text::new("Owned Gear (Click, Enter, or 1-9)"),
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
    ui_state: Res<InventoryUiState>,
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
    mut modal_vis: Query<
        &mut Visibility,
        (With<InventoryModalUi>, Without<ChestPromptUi>),
    >,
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
    mut last_rendered_selection: Local<Option<usize>>,
) {
    let Ok((inventory, player_transform)) = players.single() else {
        return;
    };

    // Update top-left compact HUD
    let weapon_name = inventory
        .equipped_weapon
        .map_or("Unarmed", |w| w.name());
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
        return;
    }

    // Rebuild modal summary and list only when inventory or UI selection changed
    if !inventory.is_changed() && *last_rendered_selection == Some(ui_state.selected_index) {
        return;
    }
    *last_rendered_selection = Some(ui_state.selected_index);

    let weapon_stats_line = match inventory.equipped_weapon {
        Some(sword) => {
            let stats = sword.stats();
            format!(
                "{} (Dmg {:.0}, Reach {:.0})",
                sword.name(),
                stats.damage,
                stats.range
            )
        }
        None => String::from("Unarmed (Dmg 10, Reach 72)"),
    };

    let mut summary_lines = vec![format!("Weapon: {weapon_stats_line}"), String::new()];
    for slot in ClothingSlot::ALL.into_iter().rev() {
        let value = inventory
            .equipped_clothing
            .get(slot)
            .map_or("None", |item| item.name());
        summary_lines.push(format!("{}: {value}", slot.label()));
    }
    summary_lines.push(String::new());
    summary_lines.push(format!(
        "Total Armor: {:.1}\nTotal Warmth: {}",
        inventory.total_armor(),
        inventory.total_warmth()
    ));
    let summary = summary_lines.join("\n");
    for mut text in &mut summary_text {
        if text.0 != summary {
            text.0.clone_from(&summary);
        }
    }

    let footer = if let Some(&item) = inventory.items.get(ui_state.selected_index) {
        format!(
            "{} [{}]: {}   |   [Up/Down] Select  [Enter/Click] Equip  [I/Tab] Close",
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

            let row_text = format!(
                "{hotkey}{} ({}){badge}",
                item.name(),
                item.slot_label()
            );

            parent
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: px(10),
                        padding: UiRect::axes(px(8), px(6)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BorderColor::all(border),
                    BackgroundColor(bg),
                ))
                .observe(
                    move |_: On<PointerClick>,
                          mut players: Query<&mut Inventory, With<Player>>,
                          mut state: ResMut<InventoryUiState>| {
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
                    ));
                    row.spawn((
                        Text::new(row_text),
                        TextFont::from_font_size(14.0),
                        TextColor(if equipped {
                            Color::srgb(0.84, 1.0, 0.88)
                        } else {
                            Color::srgb(0.92, 0.95, 1.0)
                        }),
                    ));
                });
        }
    });
}
