use bevy::prelude::*;

use crate::player::{CombatState, Player};

use super::{AbilityBar, HOTBAR_LABELS, HOTBAR_SLOTS};

#[derive(Component)]
pub(super) struct AbilityStatusText;

#[derive(Component)]
pub(super) struct AbilitySlotBox(usize);

#[derive(Component)]
pub(super) struct AbilitySlotLabel(usize);

pub(super) fn setup_hotbar_ui(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(12),
                left: percent(10),
                right: percent(10),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(5),
                ..default()
            },
            GlobalZIndex(6),
        ))
        .with_children(|root| {
            // Compact Mana & Combat Status strip above the 1-0 slots
            root.spawn((
                Node {
                    padding: UiRect::axes(px(12), px(4)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BorderColor::all(Color::srgba(0.45, 0.72, 0.96, 0.55)),
                BackgroundColor(Color::srgba(0.06, 0.09, 0.16, 0.86)),
            ))
            .with_children(|strip| {
                strip.spawn((
                    AbilityStatusText,
                    Text::new("Mana: 100/100   |   PARRY READY"),
                    TextFont::from_font_size(12.0),
                    TextColor(Color::srgb(0.84, 0.94, 1.0)),
                ));
            });

            // 10-slot Ability Bar (1..9, 0)
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: px(5),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                for idx in 0..HOTBAR_SLOTS {
                    row.spawn((
                        AbilitySlotBox(idx),
                        Node {
                            width: px(58),
                            height: px(54),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            padding: UiRect::all(px(4)),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(6)),
                            ..default()
                        },
                        BorderColor::all(Color::srgba(0.42, 0.52, 0.66, 0.55)),
                        BackgroundColor(Color::srgba(0.07, 0.09, 0.15, 0.86)),
                    ))
                    .with_children(|slot| {
                        slot.spawn((
                            Text::new(HOTBAR_LABELS[idx]),
                            TextFont::from_font_size(10.0),
                            TextColor(Color::srgb(0.76, 0.86, 0.98)),
                        ));
                        slot.spawn((
                            AbilitySlotLabel(idx),
                            Text::new("—"),
                            TextFont::from_font_size(10.0),
                            TextColor(Color::srgb(0.60, 0.66, 0.76)),
                            TextLayout::justify(Justify::Center),
                        ));
                    });
                }
            });
        });
}

pub(super) fn update_hotbar_ui(
    bar: Res<AbilityBar>,
    players: Query<&CombatState, With<Player>>,
    mut status_q: Query<&mut Text, (With<AbilityStatusText>, Without<AbilitySlotLabel>)>,
    mut slot_boxes: Query<(&AbilitySlotBox, &mut BorderColor, &mut BackgroundColor)>,
    mut slot_labels: Query<
        (&AbilitySlotLabel, &mut Text, &mut TextColor),
        Without<AbilityStatusText>,
    >,
) {
    let combat_state = match players.single() {
        Ok(c) if c.bow_drawing => format!("DRAWING BOW {:.0}%", c.bow_charge * 100.0),
        Ok(c) if c.is_parrying() => "PARRYING!".to_string(),
        Ok(c) if !c.parry_cooldown.is_finished() => {
            format!("PARRY {:.1}s", c.parry_cooldown.remaining_secs())
        }
        _ => "PARRY READY".to_string(),
    };
    let status = format!(
        "Mana: {:.0}/{:.0}   |   {}   |   [LMB] Attack  [RMB] Parry/Bow",
        bar.mana, bar.max_mana, combat_state
    );
    for mut text in &mut status_q {
        if text.0 != status {
            text.0.clone_from(&status);
        }
    }

    for (box_id, mut border, mut bg) in &mut slot_boxes {
        match &bar.slots[box_id.0] {
            Some(slot) if slot.is_ready() && bar.mana >= slot.ability.mana_cost() => {
                *border = BorderColor::all(slot.ability.accent_color());
                *bg = BackgroundColor(Color::srgba(0.10, 0.15, 0.24, 0.92));
            }
            Some(_) => {
                *border = BorderColor::all(Color::srgba(0.45, 0.50, 0.58, 0.52));
                *bg = BackgroundColor(Color::srgba(0.06, 0.08, 0.12, 0.86));
            }
            None => {
                *border = BorderColor::all(Color::srgba(0.32, 0.38, 0.48, 0.36));
                *bg = BackgroundColor(Color::srgba(0.05, 0.07, 0.12, 0.72));
            }
        }
    }

    for (label_id, mut text, mut color) in &mut slot_labels {
        let (next_text, next_color) = match &bar.slots[label_id.0] {
            Some(slot) if !slot.is_ready() => (
                format!("{:.1}s", slot.cooldown.remaining_secs()),
                Color::srgb(0.96, 0.78, 0.42),
            ),
            Some(slot) => (
                slot.ability.short_name().to_string(),
                if bar.mana >= slot.ability.mana_cost() {
                    Color::srgb(0.95, 0.97, 1.0)
                } else {
                    Color::srgb(0.58, 0.64, 0.74)
                },
            ),
            None => ("—".to_string(), Color::srgb(0.46, 0.52, 0.62)),
        };
        if text.0 != next_text {
            text.0 = next_text;
        }
        color.0 = next_color;
    }
}
