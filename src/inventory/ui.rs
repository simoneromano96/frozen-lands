use bevy::{
    picking::Pickable,
    prelude::*,
    ui_widgets::{ControlOrientation, ScrollArea, Scrollbar, ScrollbarThumb},
    window::PrimaryWindow,
};

use crate::{
    player::{HeroVisualAssets, Player},
    quest::NearbyPrompt,
};

use super::{
    Chest, ClothingSlot, HandSlot, Inventory, InventoryUiState, ItemIcons, ItemId, ItemRegistry,
    CHEST_INTERACT_RANGE,
};

#[derive(Component)]
pub(super) struct EquipmentHudUi;

#[derive(Component)]
pub(super) struct ChestPromptUi;

#[derive(Component)]
pub(super) struct InventoryModalUi;

#[derive(Component)]
pub(super) struct PaperDollStatsText;

#[derive(Component)]
pub(super) struct HeroPreviewBase;

#[derive(Component)]
pub(super) struct HeroPreviewClothing(ClothingSlot);

#[derive(Component)]
pub(super) struct HeroPreviewHand(HandSlot);

#[derive(Component, Clone, Copy)]
pub(super) enum EquipSlotId {
    Clothing(ClothingSlot),
    Hand(HandSlot),
}

#[derive(Component)]
pub(super) struct SlotIcon(EquipSlotId);

#[derive(Component)]
pub(super) struct SlotValueText(EquipSlotId);

#[derive(Component)]
pub(super) struct ItemListContainer;

#[derive(Component)]
pub(super) struct PreviewPopoverUi;

#[derive(Component)]
pub(super) struct PreviewCardIcon;

#[derive(Component)]
pub(super) struct PreviewCardTitle;

#[derive(Component)]
pub(super) struct PreviewCardMeta;

#[derive(Component)]
pub(super) struct PreviewCardDesc;

#[derive(Component)]
pub(super) struct PreviewDiffContainer;

fn spawn_slot_box(
    parent: &mut ChildSpawnerCommands,
    slot_id: EquipSlotId,
    slot_label: &str,
    width_px: f32,
) {
    parent
        .spawn((
            slot_id,
            Node {
                width: px(width_px),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(6),
                padding: UiRect::axes(px(7), px(6)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.48, 0.66, 0.84, 0.65)),
            BackgroundColor(Color::srgba(0.09, 0.13, 0.21, 0.92)),
        ))
        .observe(
            move |_: On<PointerOver>,
                  players: Query<&Inventory, With<Player>>,
                  registry: Res<ItemRegistry>,
                  mut state: ResMut<InventoryUiState>| {
                if let Ok(inv) = players.single() {
                    let item = match slot_id {
                        EquipSlotId::Clothing(s) => inv.equipped_clothing.get(s),
                        EquipSlotId::Hand(HandSlot::MainHand) => {
                            inv.equipped_hands.main_hand.clone()
                        }
                        EquipSlotId::Hand(HandSlot::OffHand) => inv
                            .equipped_hands
                            .off_hand
                            .clone()
                            .or_else(|| {
                                inv.equipped_hands
                                    .is_off_hand_occupied_by_two_handed(&registry)
                            }),
                    };
                    if item.is_some() {
                        state.hovered_item = item;
                    }
                }
            },
        )
        .observe(
            move |_: On<PointerOut>, mut state: ResMut<InventoryUiState>| {
                state.hovered_item = None;
            },
        )
        .observe(
            move |_: On<PointerClick>,
                  mut players: Query<&mut Inventory, With<Player>>,
                  registry: Res<ItemRegistry>,
                  mut state: ResMut<InventoryUiState>| {
                if let Ok(mut inv) = players.single_mut() {
                    let removed = match slot_id {
                        EquipSlotId::Clothing(s) => inv.unequip_clothing_slot(s),
                        EquipSlotId::Hand(s) => inv.unequip_hand_slot(s, &registry),
                    };
                    if let Some(removed) = removed {
                        state.hovered_item = None;
                        state.show_notification(format!(
                            "Unequipped {}",
                            registry.name(&removed)
                        ));
                    }
                }
            },
        )
        .with_children(|box_node| {
            box_node.spawn((
                SlotIcon(slot_id),
                ImageNode::default(),
                Node {
                    width: px(32),
                    height: px(32),
                    flex_shrink: 0.0,
                    ..default()
                },
                Visibility::Hidden,
            ));
            box_node
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::clip(),
                    ..default()
                })
                .with_children(|text_col| {
                    text_col.spawn((
                        Text::new(slot_label),
                        TextFont::from_font_size(10.0),
                        TextColor(Color::srgb(0.68, 0.84, 0.98)),
                    ));
                    text_col.spawn((
                        SlotValueText(slot_id),
                        Text::new("Empty"),
                        TextFont::from_font_size(11.0),
                        TextColor(Color::srgb(0.76, 0.80, 0.88)),
                    ));
                });
        });
}

pub(super) fn setup_ui(mut commands: Commands) {
    // Top-left equipment HUD cleanly below HealthUi
    commands.spawn((
        EquipmentHudUi,
        Text::new(""),
        TextFont::from_font_size(13.0),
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
        BackgroundColor(Color::srgba(0.05, 0.08, 0.14, 0.80)),
    ));

    // Bottom-center interaction prompt & toast banner
    commands.spawn((
        ChestPromptUi,
        Text::new(""),
        TextFont::from_font_size(15.0),
        TextColor(Color::srgb(1.0, 0.94, 0.76)),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(98),
            left: percent(18),
            right: percent(18),
            padding: UiRect::axes(px(14), px(8)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        TextLayout::justify(Justify::Center),
        BorderColor::all(Color::srgba(0.95, 0.78, 0.36, 0.72)),
        BackgroundColor(Color::srgba(0.07, 0.09, 0.15, 0.90)),
        GlobalZIndex(5),
        Visibility::Hidden,
    ));

    // Centered Inventory & Paper-Doll Equipment Modal
    let modal = commands
        .spawn((
            InventoryModalUi,
            Node {
                position_type: PositionType::Absolute,
                top: percent(6),
                bottom: percent(6),
                left: percent(6),
                right: percent(6),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(14)),
                row_gap: px(10),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.62, 0.82, 0.98, 0.75)),
            BackgroundColor(Color::srgba(0.06, 0.08, 0.14, 0.96)),
            GlobalZIndex(10),
            Visibility::Hidden,
        ))
        .id();

    commands.entity(modal).with_children(|root| {
        root.spawn((
            Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|hdr| {
            hdr.spawn((
                Text::new("CASSIAN — INVENTORY & EQUIPMENT"),
                TextFont::from_font_size(19.0),
                TextColor(Color::srgb(0.96, 0.89, 0.68)),
            ));
            hdr.spawn((
                Text::new("[Hover] Preview Diff   [Click/Enter] Equip   [Click Slot] Unequip   [I/Tab] Close"),
                TextFont::from_font_size(12.0),
                TextColor(Color::srgb(0.70, 0.80, 0.92)),
            ));
        });

        root.spawn(Node {
            flex_direction: FlexDirection::Row,
            flex_grow: 1.0,
            column_gap: px(14),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|cols| {
            // LEFT PANEL: Paper-Doll Character Preview + All 9 Equipment Slots
            cols.spawn((
                Node {
                    width: percent(48),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    padding: UiRect::all(px(12)),
                    row_gap: px(10),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BorderColor::all(Color::srgba(0.45, 0.62, 0.78, 0.45)),
                BackgroundColor(Color::srgba(0.09, 0.12, 0.20, 0.88)),
            ))
            .with_children(|left| {
                left.spawn((
                    PaperDollStatsText,
                    Text::new(""),
                    TextFont::from_font_size(13.0),
                    TextColor(Color::srgb(0.92, 0.95, 1.0)),
                ));

                // 3-Column Paper-Doll Layout
                left.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    column_gap: px(10),
                    flex_grow: 1.0,
                    ..default()
                })
                .with_children(|doll| {
                    // Left slot column: 3 Torso Layers + Gloves
                    doll.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(8),
                        ..default()
                    })
                    .with_children(|c| {
                        spawn_slot_box(c, EquipSlotId::Clothing(ClothingSlot::BaseLayer), "LAYER 1: BASE", 148.0);
                        spawn_slot_box(c, EquipSlotId::Clothing(ClothingSlot::MidLayer), "LAYER 2: MID", 148.0);
                        spawn_slot_box(c, EquipSlotId::Clothing(ClothingSlot::OuterLayer), "LAYER 3: OUTER", 148.0);
                        spawn_slot_box(c, EquipSlotId::Clothing(ClothingSlot::Gloves), "GLOVES", 148.0);
                    });

                    // Center column: Helmet -> Live Hero Preview -> Trousers -> Shoes
                    doll.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(8),
                        ..default()
                    })
                    .with_children(|c| {
                        spawn_slot_box(c, EquipSlotId::Clothing(ClothingSlot::Helmet), "HELMET", 148.0);

                        // Framed 144x144 Live Layered Cassian Preview
                        c.spawn((
                            Node {
                                width: px(144),
                                height: px(144),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(2)),
                                border_radius: BorderRadius::all(px(10)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BorderColor::all(Color::srgba(0.68, 0.84, 0.98, 0.65)),
                            BackgroundColor(Color::srgba(0.14, 0.20, 0.30, 0.94)),
                        ))
                        .with_children(|frame| {
                            frame.spawn((
                                HeroPreviewBase,
                                ImageNode::default(),
                                Node {
                                    position_type: PositionType::Absolute,
                                    width: px(128),
                                    height: px(128),
                                    left: px(8),
                                    top: px(8),
                                    ..default()
                                },
                            ));
                            for slot in ClothingSlot::ALL {
                                frame.spawn((
                                    HeroPreviewClothing(slot),
                                    ImageNode::default(),
                                    Node {
                                        position_type: PositionType::Absolute,
                                        width: px(128),
                                        height: px(128),
                                        left: px(8),
                                        top: px(8),
                                        ..default()
                                    },
                                    Visibility::Hidden,
                                ));
                            }
                            frame.spawn((
                                HeroPreviewHand(HandSlot::MainHand),
                                ImageNode::default(),
                                Node {
                                    position_type: PositionType::Absolute,
                                    width: px(42),
                                    height: px(42),
                                    right: px(4),
                                    bottom: px(14),
                                    ..default()
                                },
                                Visibility::Hidden,
                            ));
                            frame.spawn((
                                HeroPreviewHand(HandSlot::OffHand),
                                ImageNode::default(),
                                Node {
                                    position_type: PositionType::Absolute,
                                    width: px(38),
                                    height: px(38),
                                    left: px(4),
                                    bottom: px(14),
                                    ..default()
                                },
                                Visibility::Hidden,
                            ));
                        });

                        spawn_slot_box(c, EquipSlotId::Clothing(ClothingSlot::Trousers), "TROUSERS", 148.0);
                        spawn_slot_box(c, EquipSlotId::Clothing(ClothingSlot::Shoes), "SHOES", 148.0);
                    });

                    // Right slot column: Main Hand + Off Hand
                    doll.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(12),
                        ..default()
                    })
                    .with_children(|c| {
                        spawn_slot_box(c, EquipSlotId::Hand(HandSlot::MainHand), "MAIN HAND", 148.0);
                        spawn_slot_box(c, EquipSlotId::Hand(HandSlot::OffHand), "OFF HAND", 148.0);
                    });
                });
            });

            // RIGHT PANEL: Scrollable Owned Bag
            cols.spawn((
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                    flex_direction: FlexDirection::Row,
                    column_gap: px(8),
                    padding: UiRect::all(px(10)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(8)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BorderColor::all(Color::srgba(0.45, 0.62, 0.78, 0.45)),
                BackgroundColor(Color::srgba(0.09, 0.12, 0.20, 0.88)),
            ))
            .with_children(|bag_frame| {
                let scroll_area = bag_frame
                    .spawn((
                        Node {
                            flex_grow: 1.0,
                            min_width: px(0),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(6),
                            overflow: Overflow::scroll_y(),
                            ..default()
                        },
                        ScrollArea,
                        ScrollPosition::default(),
                    ))
                    .with_children(|bag| {
                        bag.spawn((
                            Text::new(
                                "OWNED GEAR (Hover to Compare, Click/Enter/1–9 to Equip)",
                            ),
                            TextFont::from_font_size(14.0),
                            TextColor(Color::srgb(0.68, 0.88, 1.0)),
                        ));
                        bag.spawn((
                            ItemListContainer,
                            Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: px(4),
                                ..default()
                            },
                        ));
                    })
                    .id();

                bag_frame
                    .spawn((
                        Node {
                            width: px(10),
                            flex_shrink: 0.0,
                            border_radius: BorderRadius::all(px(5)),
                            ..default()
                        },
                        Scrollbar {
                            orientation: ControlOrientation::Vertical,
                            target: scroll_area,
                            min_thumb_length: 24.0,
                        },
                        BackgroundColor(Color::srgba(0.16, 0.22, 0.32, 0.75)),
                    ))
                    .with_children(|track| {
                        track.spawn((
                            ScrollbarThumb {
                                border_radius: BorderRadius::all(px(5)),
                                border: px(1).all(),
                            },
                            BorderColor::all(Color::srgba(0.62, 0.82, 0.98, 0.55)),
                            BackgroundColor(Color::srgba(0.48, 0.68, 0.88, 0.85)),
                        ));
                    });
            });
        });
    });

    // Hover Item Preview Popover (positioned near the cursor)
    commands
        .spawn((
            PreviewPopoverUi,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: px(360),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(12)),
                row_gap: px(6),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.95, 0.78, 0.42, 0.75)),
            BackgroundColor(Color::srgba(0.11, 0.14, 0.22, 0.97)),
            GlobalZIndex(20),
            Visibility::Hidden,
        ))
        .with_children(|card| {
            card.spawn((
                Pickable::IGNORE,
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(10),
                    ..default()
                },
            ))
            .with_children(|hdr| {
                hdr.spawn((
                    PreviewCardIcon,
                    Pickable::IGNORE,
                    ImageNode::default(),
                    Node {
                        width: px(48),
                        height: px(48),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Visibility::Hidden,
                ));
                hdr.spawn((
                    Pickable::IGNORE,
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(2),
                        ..default()
                    },
                ))
                .with_children(|titles| {
                    titles.spawn((
                        PreviewCardTitle,
                        Pickable::IGNORE,
                        Text::new(""),
                        TextFont::from_font_size(16.0),
                        TextColor(Color::srgb(1.0, 0.90, 0.62)),
                    ));
                    titles.spawn((
                        PreviewCardMeta,
                        Pickable::IGNORE,
                        Text::new(""),
                        TextFont::from_font_size(12.0),
                        TextColor(Color::srgb(0.72, 0.86, 0.98)),
                    ));
                });
            });
            card.spawn((
                PreviewCardDesc,
                Pickable::IGNORE,
                Text::new(""),
                TextFont::from_font_size(12.0),
                TextColor(Color::srgb(0.84, 0.88, 0.94)),
            ));
            card.spawn((
                PreviewDiffContainer,
                Pickable::IGNORE,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    ..default()
                },
            ));
        });
}

fn diff_color(delta: f64, invert: bool) -> Color {
    let eff = if invert { -delta } else { delta };
    if eff > 0.001 {
        Color::srgb(0.46, 0.92, 0.62)
    } else if eff < -0.001 {
        Color::srgb(0.98, 0.50, 0.46)
    } else {
        Color::srgb(0.82, 0.86, 0.92)
    }
}

fn fmt_delta_f(delta: f64, digits: usize) -> String {
    if delta.abs() < 0.001 {
        String::from("(=)")
    } else if delta > 0.0 {
        format!("(+{delta:.digits$})")
    } else {
        format!("({delta:.digits$})")
    }
}

pub(super) fn update_hud_and_prompt(
    ui_state: Res<InventoryUiState>,
    registry: Res<ItemRegistry>,
    nearby_prompt: Option<Res<NearbyPrompt>>,
    players: Query<(&Inventory, &Transform), With<Player>>,
    chests: Query<(&Chest, &Transform)>,
    mut hud_text: Query<&mut Text, With<EquipmentHudUi>>,
    mut prompt_query: Query<
        (&mut Text, &mut Visibility),
        (With<ChestPromptUi>, Without<EquipmentHudUi>),
    >,
    mut modal_vis: Query<&mut Visibility, (With<InventoryModalUi>, Without<ChestPromptUi>)>,
) {
    let Ok((inventory, player_transform)) = players.single() else {
        return;
    };

    let main_name = inventory
        .equipped_hands
        .main_hand
        .as_ref()
        .map_or("Unarmed", |id| registry.short_name(id));
    let off_name = if inventory
        .equipped_hands
        .is_off_hand_occupied_by_two_handed(&registry)
        .is_some()
    {
        "(2H)"
    } else {
        inventory
            .equipped_hands
            .off_hand
            .as_ref()
            .map_or("Empty", |id| registry.short_name(id))
    };
    let hud_label = format!(
        "Main: {main_name}  |  Off: {off_name}\nArmor: {:.1}  Warmth: {}  Bag: {}\n[LMB] Attack (Point)  [RMB] Parry / Bow  [1-0] Abilities\n[E] Interact  [I/Tab] Inventory  [Q] Swap Weapon",
        inventory.total_armor(&registry),
        inventory.total_warmth(&registry),
        inventory.items.len()
    );
    for mut text in &mut hud_text {
        if text.0 != hud_label {
            text.0.clone_from(&hud_label);
        }
    }

    let player_pos = player_transform.translation.truncate();
    let nearby_chest = chests
        .iter()
        .filter(|(chest, _)| !chest.opened)
        .filter_map(|(chest, transform)| {
            let d = player_pos.distance(transform.translation.truncate());
            (d <= CHEST_INTERACT_RANGE).then_some((d, chest.label.as_str()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, label)| format!("[E] Open {label}"));

    for (mut text, mut visibility) in &mut prompt_query {
        if let Some(note) = &ui_state.notification {
            if text.0 != *note {
                text.0.clone_from(note);
            }
            *visibility = Visibility::Visible;
        } else if let Some(chest_msg) = &nearby_chest {
            if text.0 != *chest_msg {
                text.0.clone_from(chest_msg);
            }
            *visibility = Visibility::Visible;
        } else if let Some(other) = nearby_prompt.as_ref().and_then(|p| p.text.as_deref()) {
            if text.0 != other {
                text.0.clone_from(&other.to_string());
            }
            *visibility = Visibility::Visible;
        } else {
            *visibility = Visibility::Hidden;
        }
    }

    for mut vis in &mut modal_vis {
        *vis = if ui_state.open {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

pub(super) fn update_paper_doll(
    ui_state: Res<InventoryUiState>,
    registry: Res<ItemRegistry>,
    icons: Option<Res<ItemIcons>>,
    hero_visuals: Option<Res<HeroVisualAssets>>,
    players: Query<Ref<'_, Inventory>, With<Player>>,
    mut doll_stats_text: Query<&mut Text, (With<PaperDollStatsText>, Without<SlotValueText>)>,
    mut preview_base: Query<
        &mut ImageNode,
        (
            With<HeroPreviewBase>,
            Without<HeroPreviewClothing>,
            Without<HeroPreviewHand>,
            Without<SlotIcon>,
        ),
    >,
    mut preview_clothing: Query<
        (&HeroPreviewClothing, &mut ImageNode, &mut Visibility),
        (
            Without<HeroPreviewBase>,
            Without<HeroPreviewHand>,
            Without<SlotIcon>,
        ),
    >,
    mut preview_hands: Query<
        (&HeroPreviewHand, &mut ImageNode, &mut Visibility),
        (
            Without<HeroPreviewBase>,
            Without<HeroPreviewClothing>,
            Without<SlotIcon>,
        ),
    >,
    mut slot_icons: Query<
        (&SlotIcon, &mut ImageNode, &mut Visibility),
        (
            Without<HeroPreviewBase>,
            Without<HeroPreviewClothing>,
            Without<HeroPreviewHand>,
        ),
    >,
    mut slot_texts: Query<(&SlotValueText, &mut Text), Without<PaperDollStatsText>>,
    mut last_doll_dirty: Local<bool>,
    mut last_registry_generation: Local<Option<u64>>,
) {
    if !ui_state.open {
        *last_doll_dirty = true;
        return;
    }
    let Ok(inventory) = players.single() else {
        return;
    };
    let registry_changed = *last_registry_generation != Some(registry.generation());
    if registry_changed {
        *last_registry_generation = Some(registry.generation());
    }
    if !inventory.is_changed() && !*last_doll_dirty && !registry_changed {
        return;
    }
    *last_doll_dirty = false;

    let (_, stats) = inventory.effective_weapon_stats(&registry);
    let doll_stats = format!(
        "DMG {:.0}   Reach {:.0}   Armor {:.1}   Warmth {}",
        stats.damage,
        stats.range,
        inventory.total_armor(&registry),
        inventory.total_warmth(&registry)
    );
    for mut text in &mut doll_stats_text {
        text.0 = doll_stats.clone();
    }

    if let Some(visuals) = &hero_visuals {
        for mut img in &mut preview_base {
            *img = ImageNode::from_atlas_image(
                visuals.base_sheet.clone(),
                TextureAtlas {
                    layout: visuals.atlas_layout.clone(),
                    index: 0,
                },
            );
        }
        for (layer, mut img, mut vis) in &mut preview_clothing {
            match inventory.equipped_clothing.get(layer.0) {
                Some(item) => {
                    if let Some(sheet) = visuals.clothing_sheets.get(&item) {
                        *img = ImageNode::from_atlas_image(
                            sheet.clone(),
                            TextureAtlas {
                                layout: visuals.atlas_layout.clone(),
                                index: 0,
                            },
                        );
                    }
                    *vis = Visibility::Inherited;
                }
                None => *vis = Visibility::Hidden,
            }
        }
    }

    for (hand_layer, mut img, mut vis) in &mut preview_hands {
        let item = match hand_layer.0 {
            HandSlot::MainHand => inventory.equipped_hands.main_hand.clone(),
            HandSlot::OffHand => inventory.equipped_hands.off_hand.clone(),
        };
        match item {
            Some(h) => {
                if let Some(hndl) = icons.as_ref().and_then(|res| res.0.get(&h).cloned()) {
                    img.image = hndl;
                }
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }

    for (slot_icon, mut img, mut vis) in &mut slot_icons {
        let (item_opt, dimmed) = match slot_icon.0 {
            EquipSlotId::Clothing(s) => (inventory.equipped_clothing.get(s), false),
            EquipSlotId::Hand(HandSlot::MainHand) => {
                (inventory.equipped_hands.main_hand.clone(), false)
            }
            EquipSlotId::Hand(HandSlot::OffHand) => {
                if let Some(two_h) = inventory
                    .equipped_hands
                    .is_off_hand_occupied_by_two_handed(&registry)
                {
                    (Some(two_h), true)
                } else {
                    (inventory.equipped_hands.off_hand.clone(), false)
                }
            }
        };
        match item_opt {
            Some(id) => {
                if let Some(hndl) = icons.as_ref().and_then(|res| res.0.get(&id).cloned()) {
                    img.image = hndl;
                }
                img.color = if dimmed {
                    Color::srgba(1.0, 1.0, 1.0, 0.42)
                } else {
                    Color::WHITE
                };
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }

    for (slot_text, mut text) in &mut slot_texts {
        text.0 = match slot_text.0 {
            EquipSlotId::Clothing(s) => inventory
                .equipped_clothing
                .get(s)
                .map_or_else(|| "Empty".to_string(), |id| registry.short_name(&id).to_string()),
            EquipSlotId::Hand(HandSlot::MainHand) => inventory
                .equipped_hands
                .main_hand
                .as_ref()
                .map_or_else(|| "Unarmed".to_string(), |id| registry.short_name(id).to_string()),
            EquipSlotId::Hand(HandSlot::OffHand) => {
                if inventory
                    .equipped_hands
                    .is_off_hand_occupied_by_two_handed(&registry)
                    .is_some()
                {
                    "2H Occupied".to_string()
                } else {
                    inventory
                        .equipped_hands
                        .off_hand
                        .as_ref()
                        .map_or_else(|| "Empty".to_string(), |id| registry.short_name(id).to_string())
                }
            }
        };
    }
}

pub(super) fn update_bag_and_preview(
    mut commands: Commands,
    ui_state: Res<InventoryUiState>,
    registry: Res<ItemRegistry>,
    icons: Option<Res<ItemIcons>>,
    players: Query<Ref<'_, Inventory>, With<Player>>,
    item_list_query: Query<(Entity, Option<&Children>), With<ItemListContainer>>,
    mut card_icon: Query<(&mut ImageNode, &mut Visibility), With<PreviewCardIcon>>,
    mut card_title: Query<
        &mut Text,
        (
            With<PreviewCardTitle>,
            Without<PreviewCardMeta>,
            Without<PreviewCardDesc>,
        ),
    >,
    mut card_meta: Query<
        &mut Text,
        (
            With<PreviewCardMeta>,
            Without<PreviewCardTitle>,
            Without<PreviewCardDesc>,
        ),
    >,
    mut card_desc: Query<
        &mut Text,
        (
            With<PreviewCardDesc>,
            Without<PreviewCardTitle>,
            Without<PreviewCardMeta>,
        ),
    >,
    diff_container_query: Query<(Entity, Option<&Children>), With<PreviewDiffContainer>>,
    mut popover_visibility: Query<
        &mut Visibility,
        (With<PreviewPopoverUi>, Without<PreviewCardIcon>),
    >,
    mut last_rendered_selection: Local<Option<usize>>,
    mut last_rendered_preview: Local<Option<(ItemId, bool)>>,
    mut last_registry_generation: Local<Option<u64>>,
) {
    if !ui_state.open {
        *last_rendered_selection = None;
        *last_rendered_preview = None;
        for mut vis in &mut popover_visibility {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
        return;
    }
    let Ok(inventory) = players.single() else {
        return;
    };
    let registry_changed = *last_registry_generation != Some(registry.generation());
    if registry_changed {
        *last_registry_generation = Some(registry.generation());
    }

    // Rebuild Owned Gear rows ONLY when inventory or keyboard selection changed
    // (NEVER on hover or notification timer ticks!)
    if inventory.is_changed()
        || registry_changed
        || *last_rendered_selection != Some(ui_state.selected_index)
    {
        *last_rendered_selection = Some(ui_state.selected_index);
        if let Ok((container, children)) = item_list_query.single() {
            if let Some(children) = children {
                for child in children.iter() {
                    commands.entity(child).despawn();
                }
            }

            let items: Vec<(usize, ItemId, bool)> = inventory
                .items
                .iter()
                .cloned()
                .enumerate()
                .map(|(idx, item)| {
                    let equipped = inventory.is_equipped(&item, &registry);
                    (idx, item, equipped)
                })
                .collect();

            commands.entity(container).with_children(|parent| {
                for (idx, item, equipped) in items {
                    let selected = idx == ui_state.selected_index;
                    let bg = if selected {
                        Color::srgba(0.20, 0.34, 0.50, 0.96)
                    } else if equipped {
                        Color::srgba(0.14, 0.24, 0.34, 0.90)
                    } else {
                        Color::srgba(0.10, 0.14, 0.22, 0.85)
                    };
                    let border = if selected {
                        Color::srgba(0.98, 0.82, 0.36, 0.95)
                    } else if equipped {
                        Color::srgba(0.42, 0.84, 0.66, 0.78)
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
                        registry.name(&item),
                        registry.slot_label(&item)
                    );
                    let hover_item = item.clone();
                    let out_item = item.clone();
                    let click_item = item.clone();

                    parent
                        .spawn((
                            Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: px(10),
                                padding: UiRect::axes(px(8), px(5)),
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::all(px(4)),
                                ..default()
                            },
                            BorderColor::all(border),
                            BackgroundColor(bg),
                        ))
                        .observe(
                            move |_: On<PointerOver>, mut state: ResMut<InventoryUiState>| {
                                state.hovered_item = Some(hover_item.clone());
                            },
                        )
                        .observe(
                            move |_: On<PointerOut>, mut state: ResMut<InventoryUiState>| {
                                if state.hovered_item.as_ref() == Some(&out_item) {
                                    state.hovered_item = None;
                                }
                            },
                        )
                        .observe(
                            move |_: On<PointerClick>,
                                  mut players: Query<&mut Inventory, With<Player>>,
                                  registry: Res<ItemRegistry>,
                                  mut state: ResMut<InventoryUiState>| {
                                if let Ok(mut inv) = players.single_mut() {
                                    let was_equipped = inv.is_equipped(&click_item, &registry);
                                    inv.toggle_equip(&click_item, &registry);
                                    state.selected_index = idx;
                                    let verb = if was_equipped {
                                        "Unequipped"
                                    } else {
                                        "Equipped"
                                    };
                                    state.show_notification(format!(
                                        "{verb} {}",
                                        registry.name(&click_item)
                                    ));
                                }
                            },
                        )
                        .with_children(|row| {
                            row.spawn((
                                ImageNode::new(icon_handle),
                                Node {
                                    width: px(28),
                                    height: px(28),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                            ));
                            row.spawn((
                                Text::new(row_text),
                                TextFont::from_font_size(13.0),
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
    }

    // Update Hover Preview Popover ONLY when the hovered item or inventory changes
    let Some(item) = ui_state.hovered_item.clone() else {
        *last_rendered_preview = None;
        for mut vis in &mut popover_visibility {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
        return;
    };
    for mut vis in &mut popover_visibility {
        if *vis != Visibility::Visible {
            *vis = Visibility::Visible;
        }
    }

    let key = Some((item.clone(), inventory.is_equipped(&item, &registry)));
    if !inventory.is_changed() && !registry_changed && *last_rendered_preview == key {
        return;
    }
    *last_rendered_preview = key;

    let cmp = inventory.compare_item(&item, &registry);
    for (mut img, mut vis) in &mut card_icon {
        if let Some(hndl) = icons.as_ref().and_then(|res| res.0.get(&item).cloned()) {
            img.image = hndl;
        }
        *vis = Visibility::Inherited;
    }
    for mut t in &mut card_title {
        t.0 = registry.name(&item).to_string();
    }
    let slot_label = registry.slot_label(&item);
    for mut t in &mut card_meta {
        t.0 = if cmp.is_equipped {
            format!("{slot_label}  •  Currently Equipped")
        } else {
            format!("{slot_label}  •  vs. {}", cmp.equipped_label)
        };
    }
    for mut t in &mut card_desc {
        t.0 = registry.description(&item).to_string();
    }

    let mut stat_lines: Vec<(String, Color)> = Vec::new();
    let a = cmp.item_attrs;
    if a.damage > 0.0 || cmp.damage_delta.abs() > 0.001 {
        stat_lines.push((
            format!("Damage: {:.0} {}", a.damage, fmt_delta_f(cmp.damage_delta, 0)),
            diff_color(cmp.damage_delta, false),
        ));
    }
    if a.range > 0.0 || cmp.range_delta.abs() > 0.001 {
        stat_lines.push((
            format!("Reach: {:.0} {}", a.range, fmt_delta_f(cmp.range_delta as f64, 0)),
            diff_color(cmp.range_delta as f64, false),
        ));
    }
    if a.swing_arc > 0.0 || cmp.arc_delta.abs() > 0.001 {
        stat_lines.push((
            format!("Cleave Arc: {:.2} {}", a.swing_arc, fmt_delta_f(cmp.arc_delta as f64, 2)),
            diff_color(cmp.arc_delta as f64, false),
        ));
    }
    if a.swing_duration > 0.0 || cmp.swing_delta.abs() > 0.001 {
        stat_lines.push((
            format!(
                "Swing Time: {:.2}s {}",
                a.swing_duration,
                fmt_delta_f(cmp.swing_delta as f64, 2)
            ),
            diff_color(cmp.swing_delta as f64, true),
        ));
    }
    if a.reach_bonus > 0.0 || cmp.reach_bonus_delta.abs() > 0.001 {
        stat_lines.push((
            format!(
                "Reach Bonus: +{:.0} {}",
                a.reach_bonus,
                fmt_delta_f(cmp.reach_bonus_delta as f64, 0)
            ),
            diff_color(cmp.reach_bonus_delta as f64, false),
        ));
    }
    if a.armor > 0.0 || cmp.armor_delta.abs() > 0.001 {
        stat_lines.push((
            format!("Armor: {:.1} {}", a.armor, fmt_delta_f(cmp.armor_delta, 1)),
            diff_color(cmp.armor_delta, false),
        ));
    }
    if a.warmth != 0 || cmp.warmth_delta != 0 {
        stat_lines.push((
            format!(
                "Warmth: {} {}",
                a.warmth,
                fmt_delta_f(cmp.warmth_delta as f64, 0)
            ),
            diff_color(cmp.warmth_delta as f64, false),
        ));
    }

    if let Ok((container, children)) = diff_container_query.single() {
        if let Some(children) = children {
            for child in children.iter() {
                commands.entity(child).despawn();
            }
        }
        commands.entity(container).with_children(|parent| {
            for (line, color) in stat_lines {
                parent.spawn((
                    Pickable::IGNORE,
                    Text::new(line),
                    TextFont::from_font_size(13.0),
                    TextColor(color),
                ));
            }
        });
    }
}

pub(super) fn update_preview_popover_position(
    ui_state: Res<InventoryUiState>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut popover: Query<(&ComputedNode, &mut Node), With<PreviewPopoverUi>>,
) {
    if !ui_state.open || ui_state.hovered_item.is_none() {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let Ok((computed, mut node)) = popover.single_mut() else {
        return;
    };

    let size = computed.size() * computed.inverse_scale_factor();
    let gap = 16.0;
    let margin = 8.0;
    let mut x = cursor.x + gap;
    let mut y = cursor.y + gap;
    if x + size.x > window.width() - margin {
        x = cursor.x - size.x - gap;
    }
    if y + size.y > window.height() - margin {
        y = cursor.y - size.y - gap;
    }
    let x = x.clamp(margin, (window.width() - size.x - margin).max(margin));
    let y = y.clamp(margin, (window.height() - size.y - margin).max(margin));

    let left = px(x);
    let top = px(y);
    if node.left != left {
        node.left = left;
    }
    if node.top != top {
        node.top = top;
    }
}
