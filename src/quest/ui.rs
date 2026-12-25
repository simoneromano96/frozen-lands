use bevy::prelude::*;

use super::{ActiveDialog, DialogAction, QuestJournal, QuestStatus};

#[derive(Component)]
pub(super) struct QuestTrackerUi;

#[derive(Component)]
pub(super) struct DialogBoxUi;

#[derive(Component)]
pub(super) struct DialogSpeakerText;

#[derive(Component)]
pub(super) struct DialogBodyText;

#[derive(Component)]
pub(super) struct DialogHintText;

pub(super) fn setup_quest_ui(mut commands: Commands) {
    // Top-right quest tracker beneath level title banner
    commands.spawn((
        QuestTrackerUi,
        Text::new(""),
        TextFont::from_font_size(13.0),
        TextColor(Color::srgb(0.95, 0.92, 0.80)),
        Node {
            position_type: PositionType::Absolute,
            top: px(96),
            right: px(12),
            max_width: px(340),
            padding: UiRect::all(px(10)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(8)),
            ..default()
        },
        BorderColor::all(Color::srgba(0.92, 0.78, 0.42, 0.55)),
        BackgroundColor(Color::srgba(0.06, 0.08, 0.14, 0.82)),
        Visibility::Hidden,
    ));

    // Bottom dialog modal
    let dialog_box = commands
        .spawn((
            DialogBoxUi,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(28),
                left: percent(14),
                right: percent(14),
                min_height: px(124),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::all(px(16)),
                row_gap: px(8),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.94, 0.78, 0.42, 0.82)),
            BackgroundColor(Color::srgba(0.07, 0.09, 0.16, 0.94)),
            GlobalZIndex(12),
            Visibility::Hidden,
        ))
        .id();

    commands.entity(dialog_box).with_children(|root| {
        root.spawn((
            DialogSpeakerText,
            Text::new(""),
            TextFont::from_font_size(16.0),
            TextColor(Color::srgb(1.0, 0.86, 0.48)),
        ));
        root.spawn((
            DialogBodyText,
            Text::new(""),
            TextFont::from_font_size(15.0),
            TextColor(Color::srgb(0.95, 0.96, 0.99)),
        ));
        root.spawn((
            DialogHintText,
            Text::new(""),
            TextFont::from_font_size(12.0),
            TextColor(Color::srgb(0.70, 0.84, 0.98)),
        ));
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update_quest_ui(
    journal: Res<QuestJournal>,
    dialog: Option<Res<ActiveDialog>>,
    mut tracker: Query<
        (&mut Text, &mut Visibility),
        (With<QuestTrackerUi>, Without<DialogBoxUi>),
    >,
    mut dialog_vis: Query<
        &mut Visibility,
        (With<DialogBoxUi>, Without<QuestTrackerUi>),
    >,
    mut speaker_text: Query<
        &mut Text,
        (
            With<DialogSpeakerText>,
            Without<QuestTrackerUi>,
            Without<DialogBodyText>,
            Without<DialogHintText>,
        ),
    >,
    mut body_text: Query<
        &mut Text,
        (
            With<DialogBodyText>,
            Without<QuestTrackerUi>,
            Without<DialogSpeakerText>,
            Without<DialogHintText>,
        ),
    >,
    mut hint_text: Query<
        &mut Text,
        (
            With<DialogHintText>,
            Without<QuestTrackerUi>,
            Without<DialogSpeakerText>,
            Without<DialogBodyText>,
        ),
    >,
) {
    // Update Quest Tracker HUD
    let mut lines = Vec::new();
    for id in &journal.order {
        let Some(def) = journal.definitions.get(id) else {
            continue;
        };
        match journal.statuses.get(id) {
            Some(QuestStatus::Active { progress, target }) => {
                if *target > 1 {
                    lines.push(format!("• {} ({progress}/{target})\n  {}", def.title, def.summary));
                } else {
                    lines.push(format!("• {}\n  {}", def.title, def.summary));
                }
            }
            Some(QuestStatus::ReadyToTurnIn) => {
                lines.push(format!("? {} — Ready to turn in!", def.title));
            }
            _ => {}
        }
    }

    for (mut text, mut vis) in &mut tracker {
        if lines.is_empty() {
            *vis = Visibility::Hidden;
        } else {
            let content = format!("QUESTS\n{}", lines.join("\n"));
            if text.0 != content {
                text.0 = content;
            }
            *vis = Visibility::Visible;
        }
    }

    // Update Dialog Modal
    let Some(active) = dialog else {
        for mut vis in &mut dialog_vis {
            *vis = Visibility::Hidden;
        }
        return;
    };

    for mut vis in &mut dialog_vis {
        *vis = Visibility::Visible;
    }

    let line = &active.lines[active.line_index.min(active.lines.len().saturating_sub(1))];
    let header = format!("{} — {}", line.speaker, active.npc_role);
    let is_last = active.line_index + 1 >= active.lines.len();
    let hint = if !is_last {
        "[E / Space / Enter] Next"
    } else {
        match active.on_finish {
            DialogAction::AcceptQuest(_) => "[E / Space / Enter] Accept Quest",
            DialogAction::CompleteQuest(_) => "[E / Space / Enter] Complete Quest & Claim Reward",
            DialogAction::None => "[E / Space / Enter] Close",
        }
    };

    for mut t in &mut speaker_text {
        if t.0 != header {
            t.0 = header.clone();
        }
    }
    for mut t in &mut body_text {
        if t.0 != line.text {
            t.0 = line.text.clone();
        }
    }
    for mut t in &mut hint_text {
        if t.0 != hint {
            t.0 = hint.to_string();
        }
    }
}
