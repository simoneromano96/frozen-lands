mod ui;

use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    inventory::{Inventory, InventoryUiState, ItemRegistry},
    player::Player,
    world::LevelPortal,
};

pub const NPC_INTERACT_RANGE: f32 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum NpcAppearance {
    ElderAstrid,
    BlacksmithTorvald,
    ScoutFreya,
    HealerMaeve,
}

impl NpcAppearance {
    pub(crate) const fn texture_path(self) -> &'static str {
        match self {
            Self::ElderAstrid => "npcs/elder_astrid.png",
            Self::BlacksmithTorvald => "npcs/blacksmith_torvald.png",
            Self::ScoutFreya => "npcs/scout_freya.png",
            Self::HealerMaeve => "npcs/healer_maeve.png",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct DialogLine {
    pub speaker: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum QuestObjective {
    TalkToNpc { npc_id: String },
    DefeatWolves { count: u32 },
    LootChest { chest_label: String },
    VisitLevel { level_path: String },
}

impl QuestObjective {
    pub(crate) fn target(&self) -> u32 {
        match self {
            Self::TalkToNpc { .. } | Self::LootChest { .. } | Self::VisitLevel { .. } => 1,
            Self::DefeatWolves { count } => (*count).max(1),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct QuestDefinition {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub giver_npc: String,
    #[serde(default)]
    pub turn_in_npc: Option<String>,
    #[serde(default)]
    pub prerequisite_quest: Option<String>,
    pub objective: QuestObjective,
    pub offer_dialog: Vec<DialogLine>,
    #[serde(default)]
    pub progress_dialog: Vec<DialogLine>,
    pub complete_dialog: Vec<DialogLine>,
    #[serde(default)]
    pub rewards: Vec<crate::inventory::ItemId>,
}

impl QuestDefinition {
    pub(crate) fn resolved_turn_in_npc(&self) -> &str {
        self.turn_in_npc.as_deref().unwrap_or(&self.giver_npc)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum QuestStatus {
    Available,
    Active { progress: u32, target: u32 },
    ReadyToTurnIn,
    Completed,
}

#[derive(Resource, Default, Debug)]
pub(crate) struct QuestJournal {
    pub definitions: HashMap<String, QuestDefinition>,
    pub order: Vec<String>,
    pub statuses: HashMap<String, QuestStatus>,
}

impl QuestJournal {
    pub(crate) fn register_level_quests(&mut self, quests: &[QuestDefinition]) {
        for q in quests {
            if !self.definitions.contains_key(&q.id) {
                self.order.push(q.id.clone());
                self.definitions.insert(q.id.clone(), q.clone());
                self.statuses.insert(q.id.clone(), QuestStatus::Available);
            }
        }
    }

    pub(crate) fn is_prerequisite_met(&self, def: &QuestDefinition) -> bool {
        match &def.prerequisite_quest {
            None => true,
            Some(prereq) => matches!(self.statuses.get(prereq), Some(QuestStatus::Completed)),
        }
    }

    pub(crate) fn accept_quest(&mut self, quest_id: &str) {
        let Some(def) = self.definitions.get(quest_id) else {
            return;
        };
        if matches!(self.statuses.get(quest_id), Some(QuestStatus::Available)) {
            self.statuses.insert(
                quest_id.to_string(),
                QuestStatus::Active {
                    progress: 0,
                    target: def.objective.target(),
                },
            );
        }
    }

    pub(crate) fn complete_quest(&mut self, quest_id: &str) -> Vec<crate::inventory::ItemId> {
        let Some(def) = self.definitions.get(quest_id) else {
            return Vec::new();
        };
        if matches!(self.statuses.get(quest_id), Some(QuestStatus::ReadyToTurnIn)) {
            self.statuses
                .insert(quest_id.to_string(), QuestStatus::Completed);
            return def.rewards.clone();
        }
        Vec::new()
    }

    pub(crate) fn on_npc_talked(&mut self, npc_id: &str) {
        let updates: Vec<String> = self
            .definitions
            .iter()
            .filter(|(id, def)| {
                matches!(self.statuses.get(*id), Some(QuestStatus::Active { .. }))
                    && matches!(&def.objective, QuestObjective::TalkToNpc { npc_id: target } if target == npc_id)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in updates {
            self.statuses.insert(id, QuestStatus::ReadyToTurnIn);
        }
    }

    pub(crate) fn on_wolf_defeated(&mut self) {
        let ids: Vec<String> = self.definitions.keys().cloned().collect();
        for id in ids {
            let is_wolf_quest = matches!(
                self.definitions.get(&id).map(|d| &d.objective),
                Some(QuestObjective::DefeatWolves { .. })
            );
            if !is_wolf_quest {
                continue;
            }
            if let Some(QuestStatus::Active { progress, target }) = self.statuses.get_mut(&id) {
                *progress = (*progress + 1).min(*target);
                if *progress >= *target {
                    self.statuses.insert(id, QuestStatus::ReadyToTurnIn);
                }
            }
        }
    }

    pub(crate) fn on_chest_opened(&mut self, chest_label: &str) {
        let updates: Vec<String> = self
            .definitions
            .iter()
            .filter(|(id, def)| {
                matches!(self.statuses.get(*id), Some(QuestStatus::Active { .. }))
                    && matches!(&def.objective, QuestObjective::LootChest { chest_label: target } if target == chest_label)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in updates {
            self.statuses.insert(id, QuestStatus::ReadyToTurnIn);
        }
    }

    pub(crate) fn on_level_visited(&mut self, level_path: &str) {
        let updates: Vec<String> = self
            .definitions
            .iter()
            .filter(|(id, def)| {
                matches!(self.statuses.get(*id), Some(QuestStatus::Active { .. }))
                    && matches!(&def.objective, QuestObjective::VisitLevel { level_path: target } if target == level_path)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in updates {
            self.statuses.insert(id, QuestStatus::ReadyToTurnIn);
        }
    }

    pub(crate) fn marker_for_npc(&self, npc_id: &str) -> Option<(&'static str, Color)> {
        // Priority 1: Ready to turn in -> golden '?'
        for id in &self.order {
            if let (Some(def), Some(QuestStatus::ReadyToTurnIn)) =
                (self.definitions.get(id), self.statuses.get(id))
            {
                if def.resolved_turn_in_npc() == npc_id {
                    return Some(("?", Color::srgb(1.0, 0.84, 0.28)));
                }
            }
        }
        // Priority 2: Available quest -> bright cyan '!'
        for id in &self.order {
            if let (Some(def), Some(QuestStatus::Available)) =
                (self.definitions.get(id), self.statuses.get(id))
            {
                if def.giver_npc == npc_id && self.is_prerequisite_met(def) {
                    return Some(("!", Color::srgb(0.46, 0.94, 1.0)));
                }
            }
        }
        None
    }
}

#[derive(Component, Debug, Clone)]
pub(crate) struct Npc {
    pub id: String,
    pub name: String,
    pub role: String,
    pub greeting: Vec<String>,
    pub heals_player: bool,
}

#[derive(Component)]
pub(crate) struct NpcQuestMarker(pub String);

#[derive(Clone, Debug)]
pub(crate) enum DialogAction {
    None,
    AcceptQuest(String),
    CompleteQuest(String),
}

#[derive(Resource, Debug)]
pub(crate) struct ActiveDialog {
    pub npc_role: String,
    pub lines: Vec<DialogLine>,
    pub line_index: usize,
    pub on_finish: DialogAction,
}

#[derive(Resource, Default, Debug)]
pub(crate) struct NearbyPrompt {
    pub text: Option<String>,
}

fn update_nearby_prompt(
    mut prompt: ResMut<NearbyPrompt>,
    dialog: Option<Res<ActiveDialog>>,
    players: Query<&Transform, With<Player>>,
    npcs: Query<(&Npc, &Transform)>,
    portals: Query<(&LevelPortal, &Transform)>,
) {
    if dialog.is_some() {
        prompt.text = None;
        return;
    }
    let Ok(player_t) = players.single() else {
        prompt.text = None;
        return;
    };
    let pos = player_t.translation.truncate();

    if let Some((_, npc)) = npcs
        .iter()
        .filter_map(|(npc, t)| {
            let d = pos.distance(t.translation.truncate());
            (d <= NPC_INTERACT_RANGE).then_some((d, npc))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
    {
        prompt.text = Some(format!("[E] Talk to {} ({})", npc.name, npc.role));
        return;
    }

    if let Some((_, portal)) = portals
        .iter()
        .filter_map(|(p, t)| {
            let d = pos.distance(t.translation.truncate());
            (d <= crate::world::PORTAL_INTERACT_RANGE).then_some((d, p))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
    {
        prompt.text = Some(format!("[E] {}", portal.label));
        return;
    }

    prompt.text = None;
}

pub(crate) fn interact_with_npcs(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    registry: Res<ItemRegistry>,
    mut journal: ResMut<QuestJournal>,
    mut dialog: Option<ResMut<ActiveDialog>>,
    mut ui_state: Option<ResMut<InventoryUiState>>,
    mut players: Query<(&mut Player, &Transform, &mut Inventory), Without<Npc>>,
    npcs: Query<(&Npc, &Transform), Without<Player>>,
) {
    // Advance currently open dialog
    if let Some(ref mut active) = dialog {
        if keyboard.just_pressed(KeyCode::KeyE)
            || keyboard.just_pressed(KeyCode::Space)
            || keyboard.just_pressed(KeyCode::Enter)
        {
            if active.line_index + 1 < active.lines.len() {
                active.line_index += 1;
            } else {
                let action = active.on_finish.clone();
                commands.remove_resource::<ActiveDialog>();
                match action {
                    DialogAction::AcceptQuest(id) => {
                        journal.accept_quest(&id);
                        if let (Some(def), Some(ui)) =
                            (journal.definitions.get(&id), ui_state.as_mut())
                        {
                            ui.show_notification(format!("Quest Accepted: {}", def.title));
                        }
                    }
                    DialogAction::CompleteQuest(id) => {
                        let rewards = journal.complete_quest(&id);
                        let title = journal
                            .definitions
                            .get(&id)
                            .map(|d| d.title.clone())
                            .unwrap_or(id);
                        if let Ok((_, _, mut inv)) = players.single_mut() {
                            let added = inv.loot_items(&rewards, &registry);
                            if let Some(ui) = ui_state.as_mut() {
                                if added.is_empty() {
                                    ui.show_notification(format!("Quest Complete: {title}"));
                                } else {
                                    let names = added
                                        .iter()
                                        .map(|i| registry.name(i))
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    ui.show_notification(format!(
                                        "Quest Complete: {title}! Received: {names}"
                                    ));
                                }
                            }
                        }
                    }
                    DialogAction::None => {}
                }
            }
        }
        return;
    }

    if !keyboard.just_pressed(KeyCode::KeyE) {
        return;
    }
    let Ok((mut player, player_t, _)) = players.single_mut() else {
        return;
    };
    let pos = player_t.translation.truncate();

    let Some((_, npc)) = npcs
        .iter()
        .filter_map(|(npc, t)| {
            let d = pos.distance(t.translation.truncate());
            (d <= NPC_INTERACT_RANGE).then_some((d, npc))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
    else {
        return;
    };

    // Notify quest journal that player spoke to this NPC (may advance TalkToNpc objectives!)
    journal.on_npc_talked(&npc.id);
    player.trigger_interact();

    if npc.heals_player {
        player.health.heal_full();
        if let Some(ui) = ui_state.as_mut() {
            ui.show_notification(format!("{} restored Cassian's health!", npc.name));
        }
    }

    // 1. Any quest ready to turn in at this NPC?
    let turn_in_id = journal
        .order
        .iter()
        .find(|id| {
            matches!(journal.statuses.get(*id), Some(QuestStatus::ReadyToTurnIn))
                && journal
                    .definitions
                    .get(*id)
                    .is_some_and(|d| d.resolved_turn_in_npc() == npc.id)
        })
        .cloned();
    if let Some(id) = turn_in_id {
        if let Some(def) = journal.definitions.get(&id) {
            commands.insert_resource(ActiveDialog {
                npc_role: npc.role.clone(),
                lines: def.complete_dialog.clone(),
                line_index: 0,
                on_finish: DialogAction::CompleteQuest(id),
            });
            return;
        }
    }

    // 2. Any new available quest from this NPC?
    let offer_id = journal
        .order
        .iter()
        .find(|id| {
            matches!(journal.statuses.get(*id), Some(QuestStatus::Available))
                && journal
                    .definitions
                    .get(*id)
                    .is_some_and(|d| d.giver_npc == npc.id && journal.is_prerequisite_met(d))
        })
        .cloned();
    if let Some(id) = offer_id {
        if let Some(def) = journal.definitions.get(&id) {
            commands.insert_resource(ActiveDialog {
                npc_role: npc.role.clone(),
                lines: def.offer_dialog.clone(),
                line_index: 0,
                on_finish: DialogAction::AcceptQuest(id),
            });
            return;
        }
    }

    // 3. Any active quest progress reminder from this NPC?
    let progress_id = journal
        .order
        .iter()
        .find(|id| {
            matches!(journal.statuses.get(*id), Some(QuestStatus::Active { .. }))
                && journal
                    .definitions
                    .get(*id)
                    .is_some_and(|d| d.giver_npc == npc.id && !d.progress_dialog.is_empty())
        })
        .cloned();
    if let Some(id) = progress_id {
        if let Some(def) = journal.definitions.get(&id) {
            commands.insert_resource(ActiveDialog {
                npc_role: npc.role.clone(),
                lines: def.progress_dialog.clone(),
                line_index: 0,
                on_finish: DialogAction::None,
            });
            return;
        }
    }

    // 4. Fallback cozy greeting
    let lines = if npc.greeting.is_empty() {
        vec![DialogLine {
            speaker: npc.name.clone(),
            text: "Stay warm out there, Cassian.".into(),
        }]
    } else {
        npc.greeting
            .iter()
            .map(|text| DialogLine {
                speaker: npc.name.clone(),
                text: text.clone(),
            })
            .collect()
    };
    commands.insert_resource(ActiveDialog {
        npc_role: npc.role.clone(),
        lines,
        line_index: 0,
        on_finish: DialogAction::None,
    });
}

fn update_npc_quest_markers(
    journal: Res<QuestJournal>,
    mut markers: Query<(&NpcQuestMarker, &mut Text2d, &mut TextColor, &mut Visibility)>,
) {
    for (marker, mut text, mut color, mut vis) in &mut markers {
        match journal.marker_for_npc(&marker.0) {
            Some((glyph, c)) => {
                if text.0 != glyph {
                    text.0 = glyph.to_string();
                }
                color.0 = c;
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
}

pub struct QuestPlugin;

impl Plugin for QuestPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<QuestJournal>()
            .init_resource::<NearbyPrompt>()
            .add_systems(Startup, ui::setup_quest_ui)
            .add_systems(
                Update,
                (
                    interact_with_npcs,
                    update_nearby_prompt,
                    update_npc_quest_markers,
                    ui::update_quest_ui,
                )
                    .chain()
                    .after(crate::player::move_player),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::ItemId;

    #[test]
    fn quest_lifecycle_accept_progress_turn_in_and_rewards() {
        let mut journal = QuestJournal::default();
        journal.register_level_quests(&[QuestDefinition {
            id: "wolves".into(),
            title: "Shadows on the Ice".into(),
            summary: "Clear 2 frost wolves.".into(),
            giver_npc: "freya".into(),
            turn_in_npc: None,
            prerequisite_quest: None,
            objective: QuestObjective::DefeatWolves { count: 2 },
            offer_dialog: vec![DialogLine {
                speaker: "Freya".into(),
                text: "Wolves near the bridge.".into(),
            }],
            progress_dialog: vec![],
            complete_dialog: vec![DialogLine {
                speaker: "Freya".into(),
                text: "Well fought, Cassian.".into(),
            }],
            rewards: vec![
                ItemId::new("ember_claymore"),
                ItemId::new("crimson_bearcloak"),
            ],
        }]);

        assert!(journal.marker_for_npc("freya").is_some_and(|(g, _)| g == "!"));
        journal.accept_quest("wolves");
        assert_eq!(
            journal.statuses.get("wolves"),
            Some(&QuestStatus::Active {
                progress: 0,
                target: 2
            })
        );
        journal.on_wolf_defeated();
        assert_eq!(
            journal.statuses.get("wolves"),
            Some(&QuestStatus::Active {
                progress: 1,
                target: 2
            })
        );
        journal.on_wolf_defeated();
        assert_eq!(
            journal.statuses.get("wolves"),
            Some(&QuestStatus::ReadyToTurnIn)
        );
        assert!(journal.marker_for_npc("freya").is_some_and(|(g, _)| g == "?"));

        let rewards = journal.complete_quest("wolves");
        assert_eq!(rewards.len(), 2);
        assert_eq!(journal.statuses.get("wolves"), Some(&QuestStatus::Completed));
        assert!(journal.marker_for_npc("freya").is_none());
    }

    #[test]
    fn both_shipped_levels_resolve_all_quest_rewards() {
        let registry = ItemRegistry::load_default();
        for shipped in [
            include_str!("../../assets/levels/intro.ron"),
            include_str!("../../assets/levels/longhouse_interior.ron"),
        ] {
            let def = crate::world::parse_level(shipped.as_bytes()).unwrap();
            def.validate_against_catalog(&registry).unwrap();
            for quest in &def.quests {
                for reward in &quest.rewards {
                    assert!(
                        registry.get(reward).is_some(),
                        "quest '{}' reward '{}' missing from registry",
                        quest.id,
                        reward.as_str()
                    );
                }
            }
        }
    }
}
