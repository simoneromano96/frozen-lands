mod ui;

use bevy::prelude::*;

use crate::{
    inventory::InventoryUiState,
    player::{
        apply_damage_to_target, direction_from_vec, spawn_hit_effect, spawn_projectile,
        vec_from_direction, Attackable, CursorWorldPos, Player, ProjectileKind, TrainingDummy,
    },
    quest::{ActiveDialog, QuestJournal},
    world::Enemy,
};

pub const HOTBAR_SLOTS: usize = 10;
pub const HOTBAR_KEYS: [KeyCode; HOTBAR_SLOTS] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::Digit0,
];
pub const HOTBAR_LABELS: [&str; HOTBAR_SLOTS] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AbilityId {
    FrostBolt,
    HearthSpark,
    FrostNova,
    ValkyrieWard,
}

impl AbilityId {
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::FrostBolt => "Frost\nBolt",
            Self::HearthSpark => "Hearth\nSpark",
            Self::FrostNova => "Frost\nNova",
            Self::ValkyrieWard => "Valkyrie\nWard",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::FrostBolt => "Frost Bolt",
            Self::HearthSpark => "Hearth Spark",
            Self::FrostNova => "Frost Nova",
            Self::ValkyrieWard => "Valkyrie Ward",
        }
    }

    pub const fn mana_cost(self) -> f32 {
        match self {
            Self::FrostBolt => 15.0,
            Self::HearthSpark => 20.0,
            Self::FrostNova => 25.0,
            Self::ValkyrieWard => 30.0,
        }
    }

    pub const fn cooldown_secs(self) -> f32 {
        match self {
            Self::FrostBolt => 2.0,
            Self::HearthSpark => 3.5,
            Self::FrostNova => 6.0,
            Self::ValkyrieWard => 8.0,
        }
    }

    pub const fn accent_color(self) -> Color {
        match self {
            Self::FrostBolt => Color::srgb(0.42, 0.88, 1.0),
            Self::HearthSpark => Color::srgb(1.0, 0.62, 0.24),
            Self::FrostNova => Color::srgb(0.62, 0.94, 1.0),
            Self::ValkyrieWard => Color::srgb(0.98, 0.84, 0.36),
        }
    }
}

#[derive(Clone, Debug)]
pub struct AbilitySlot {
    pub ability: AbilityId,
    pub cooldown: Timer,
}

impl AbilitySlot {
    pub fn ready(ability: AbilityId) -> Self {
        let mut cooldown = Timer::from_seconds(ability.cooldown_secs(), TimerMode::Once);
        cooldown.set_elapsed(cooldown.duration());
        Self { ability, cooldown }
    }

    pub fn is_ready(&self) -> bool {
        self.cooldown.is_finished()
    }
}

#[derive(Resource, Debug)]
pub struct AbilityBar {
    pub slots: [Option<AbilitySlot>; HOTBAR_SLOTS],
    pub mana: f32,
    pub max_mana: f32,
    pub mana_regen_per_sec: f32,
}

impl Default for AbilityBar {
    fn default() -> Self {
        Self {
            slots: [
                Some(AbilitySlot::ready(AbilityId::FrostBolt)),
                Some(AbilitySlot::ready(AbilityId::HearthSpark)),
                Some(AbilitySlot::ready(AbilityId::FrostNova)),
                Some(AbilitySlot::ready(AbilityId::ValkyrieWard)),
                None,
                None,
                None,
                None,
                None,
                None,
            ],
            mana: 100.0,
            max_mana: 100.0,
            mana_regen_per_sec: 8.0,
        }
    }
}

pub(crate) fn tick_abilities_and_mana(time: Res<Time>, mut bar: ResMut<AbilityBar>) {
    let dt = time.delta();
    bar.mana = (bar.mana + bar.mana_regen_per_sec * time.delta_secs()).min(bar.max_mana);
    for slot in bar.slots.iter_mut().flatten() {
        slot.cooldown.tick(dt);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn cast_abilities(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    dialog: Option<Res<ActiveDialog>>,
    mut ui_state: Option<ResMut<InventoryUiState>>,
    cursor_world: Option<Res<CursorWorldPos>>,
    mut quest_journal: Option<ResMut<QuestJournal>>,
    mut bar: ResMut<AbilityBar>,
    mut players: Query<(&mut Player, &Transform)>,
    mut targets: Query<
        (
            Entity,
            &Transform,
            Option<&mut TrainingDummy>,
            Option<&mut Enemy>,
        ),
        (With<Attackable>, Without<Player>),
    >,
) {
    let ui_blocked = dialog.is_some() || ui_state.as_ref().is_some_and(|u| u.open);
    if ui_blocked {
        return;
    }

    let Some(slot_idx) = HOTBAR_KEYS.iter().position(|k| keyboard.just_pressed(*k)) else {
        return;
    };

    let Ok((mut player, player_tf)) = players.single_mut() else {
        return;
    };

    let Some(ability) = bar.slots[slot_idx].as_ref().map(|s| s.ability) else {
        if let Some(ui) = ui_state.as_mut() {
            ui.show_notification(format!("Ability slot {} is empty", HOTBAR_LABELS[slot_idx]));
        }
        return;
    };

    if let Some(slot) = bar.slots[slot_idx].as_ref() {
        if !slot.is_ready() {
            if let Some(ui) = ui_state.as_mut() {
                ui.show_notification(format!(
                    "{} recharging ({:.1}s)",
                    ability.name(),
                    slot.cooldown.remaining_secs()
                ));
            }
            return;
        }
    }

    let cost = ability.mana_cost();
    if bar.mana < cost {
        if let Some(ui) = ui_state.as_mut() {
            ui.show_notification(format!(
                "Not enough mana for {} ({cost:.0} needed)",
                ability.name()
            ));
        }
        return;
    }

    bar.mana -= cost;
    if let Some(slot) = bar.slots[slot_idx].as_mut() {
        slot.cooldown.reset();
    }

    let origin = player_tf.translation.truncate();
    let aim = cursor_world
        .as_deref()
        .and_then(|c| c.0)
        .map(|c| c - origin)
        .filter(|v| v.length_squared() > 1.0)
        .unwrap_or_else(|| vec_from_direction(player.direction));
    player.direction = direction_from_vec(aim);
    player.trigger_interact();

    match ability {
        AbilityId::FrostBolt => {
            spawn_projectile(
                &mut commands,
                ProjectileKind::FrostBolt,
                origin,
                aim,
                460.0,
                28.0,
                2.5,
                Color::srgba(0.45, 0.90, 1.0, 1.0),
            );
        }
        AbilityId::HearthSpark => {
            spawn_projectile(
                &mut commands,
                ProjectileKind::HearthSpark,
                origin,
                aim,
                420.0,
                38.0,
                0.0,
                Color::srgba(1.0, 0.62, 0.22, 1.0),
            );
        }
        AbilityId::FrostNova => {
            let nova_radius = 125.0;
            spawn_hit_effect(&mut commands, origin, Color::srgba(0.56, 0.94, 1.0, 1.0));
            for (entity, target_tf, mut dummy, mut enemy) in &mut targets {
                let target_pos = target_tf.translation.truncate();
                if target_pos.distance(origin) <= nova_radius {
                    apply_damage_to_target(
                        &mut commands,
                        &mut quest_journal,
                        entity,
                        target_pos,
                        20.0,
                        2.5,
                        0.9,
                        Color::srgba(0.56, 0.94, 1.0, 1.0),
                        dummy.as_deref_mut(),
                        enemy.as_deref_mut(),
                    );
                }
            }
        }
        AbilityId::ValkyrieWard => {
            player.health.heal(25.0);
            spawn_hit_effect(&mut commands, origin, Color::srgba(1.0, 0.88, 0.36, 1.0));
            if let Some(ui) = ui_state.as_mut() {
                ui.show_notification("Valkyrie Ward restored +25 Health!");
            }
        }
    }
}

pub struct AbilityPlugin;

impl Plugin for AbilityPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AbilityBar>()
            .add_systems(Startup, ui::setup_hotbar_ui)
            .add_systems(
                Update,
                (tick_abilities_and_mana, cast_abilities, ui::update_hotbar_ui)
                    .chain()
                    .after(crate::player::attack),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{PlayerProjectile, CombatState};
    use crate::GameLevel;
    use std::time::Duration;

    fn test_ability_app() -> App {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time>()
            .init_resource::<AbilityBar>()
            .init_resource::<CursorWorldPos>()
            .init_resource::<InventoryUiState>()
            .add_systems(
                Update,
                (tick_abilities_and_mana, cast_abilities).chain(),
            );
        app
    }

    #[test]
    fn digit_keys_cast_spells_enforce_cooldown_and_mana_and_ignore_empty_slots() {
        let mut app = test_ability_app();
        let player = app
            .world_mut()
            .spawn((
                Player::new(&GameLevel::Ron("levels/intro.ron".into())),
                CombatState::default(),
                Transform::default(),
            ))
            .id();
        app.world_mut()
            .get_mut::<Player>(player)
            .unwrap()
            .health
            .damage(50.0);
        let wolf = app
            .world_mut()
            .spawn((
                Attackable,
                Enemy::default(),
                Transform::from_xyz(80.0, 0.0, 1.9),
            ))
            .id();

        // Key 1 -> FrostBolt projectile & deducts 15 mana
        app.world_mut().resource_mut::<CursorWorldPos>().0 = Some(Vec2::new(120.0, 0.0));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Digit1);
        app.update();
        assert_eq!(app.world().resource::<AbilityBar>().mana, 85.0);
        assert_eq!(
            app.world_mut()
                .query::<&PlayerProjectile>()
                .iter(app.world())
                .count(),
            1
        );

        // Pressing 1 again on cooldown does NOT spawn another bolt or spend mana
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Digit1);
        app.update();
        assert_eq!(app.world().resource::<AbilityBar>().mana, 85.0);

        // Key 3 -> FrostNova damages, chills & staggers nearby wolf!
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Digit3);
        app.update();
        assert_eq!(app.world().resource::<AbilityBar>().mana, 60.0);
        let e = app.world().get::<Enemy>(wolf).unwrap();
        assert_eq!(e.hp, 30.0);
        assert!(e.is_chilled());
        assert!(e.is_staggered());

        // Key 4 -> ValkyrieWard heals Cassian (+25 HP: 50 -> 75)
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Digit4);
        app.update();
        assert_eq!(app.world().resource::<AbilityBar>().mana, 30.0);
        assert_eq!(
            app.world().get::<Player>(player).unwrap().health,
            crate::player::Health::Finite(75.0)
        );

        // Empty slot 5/0 does nothing harmful and spends no mana
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Digit0);
        app.update();
        assert_eq!(app.world().resource::<AbilityBar>().mana, 30.0);

        // Opening inventory blocks ability casting
        app.world_mut().resource_mut::<InventoryUiState>().open = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Digit2);
        app.update();
        assert_eq!(app.world().resource::<AbilityBar>().mana, 30.0);

        // Mana regenerates & cooldown ticks down over time
        app.world_mut().resource_mut::<InventoryUiState>().open = false;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(3));
        app.update();
        assert!(app.world().resource::<AbilityBar>().mana > 50.0);
        assert!(app.world().resource::<AbilityBar>().slots[0]
            .as_ref()
            .unwrap()
            .is_ready());
    }
}
