use bevy::prelude::*;

use super::{Direction, Player};

const ATTACK_RANGE: f32 = 96.0;

#[derive(Component)]
pub(crate) struct Attackable;

#[derive(Component)]
pub(super) struct AttackEffect(Timer);

pub(crate) fn attack(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    player: Query<(&Player, &Transform)>,
    targets: Query<(Entity, &Transform), (With<Attackable>, Without<Player>)>,
) {
    if !keyboard.just_pressed(KeyCode::Space) {
        return;
    }
    let Ok((player, transform)) = player.single() else {
        return;
    };
    let direction = match player.direction {
        Direction::Down => Vec2::NEG_Y,
        Direction::Left => Vec2::NEG_X,
        Direction::Right => Vec2::X,
        Direction::Up => Vec2::Y,
    };
    let origin = transform.translation.truncate();
    for (entity, target) in &targets {
        let offset = target.translation.truncate() - origin;
        let distance = offset.length();
        if distance <= ATTACK_RANGE && direction.dot(offset) >= distance * 0.5 {
            commands.entity(entity).despawn();
        }
    }

    let position = origin + direction * 38.0;
    commands.spawn((
        Sprite::from_color(Color::srgba(1.0, 0.9, 0.4, 0.9), Vec2::new(44.0, 8.0)),
        Transform::from_xyz(position.x, position.y, 3.0).with_rotation(Quat::from_rotation_z(
            direction.y.atan2(direction.x) + std::f32::consts::FRAC_PI_2,
        )),
        AttackEffect(Timer::from_seconds(0.15, TimerMode::Once)),
    ));
}

pub(super) fn expire_effects(
    mut commands: Commands,
    time: Res<Time>,
    mut effects: Query<(Entity, &mut AttackEffect)>,
) {
    for (entity, mut effect) in &mut effects {
        if effect.0.tick(time.delta()).just_finished() {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameLevel;
    use std::time::Duration;

    #[test]
    fn attack_hits_only_nearby_targets_in_front_and_effect_expires() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time>()
            .add_systems(Update, (attack, expire_effects).chain());
        let mut player = Player::new(GameLevel::Test);
        player.direction = Direction::Right;
        app.world_mut().spawn((player, Transform::default()));
        let target = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(70.0, 0.0, 0.0)))
            .id();
        let behind = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(-20.0, 0.0, 0.0)))
            .id();
        let side = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(0.0, 50.0, 0.0)))
            .id();
        let distant = app
            .world_mut()
            .spawn((Attackable, Transform::from_xyz(110.0, 0.0, 0.0)))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        assert!(app.world().get_entity(target).is_err());
        for entity in [behind, side, distant] {
            assert!(app.world().get_entity(entity).is_ok());
        }
        let world = app.world_mut();
        let mut effects = world.query::<&AttackEffect>();
        assert_eq!(effects.iter(world).count(), 1);
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(200));
        app.update();
        let world = app.world_mut();
        let mut effects = world.query::<&AttackEffect>();
        assert_eq!(effects.iter(world).count(), 0);
    }
}
