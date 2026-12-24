use super::{Direction, Player, PlayerStatus};
use bevy::prelude::*;

const BASE_MOVEMENT_SPEED: f32 = 8.0;
const RUN_MULTIPLIER: f32 = 2.0;

/// Basic WASD + Sprint player movement
pub fn move_player(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut players: Query<(&mut Player, &mut Transform)>,
) {
    if let Ok((mut player, mut transform)) = players.single_mut() {
        // Handle translations
        let mut speed_multiplier = 1.0;

        // Add walking
        if keyboard_input.any_pressed([KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD])
        {
            player.status = PlayerStatus::Walking;
        }
        if keyboard_input.pressed(KeyCode::ShiftLeft) {
            speed_multiplier = RUN_MULTIPLIER;
            player.status = PlayerStatus::Running;
        }
        if keyboard_input.pressed(KeyCode::KeyW) {
            transform.translation.y += BASE_MOVEMENT_SPEED * speed_multiplier;
            player.direction = Direction::Up;
        }
        if keyboard_input.pressed(KeyCode::KeyA) {
            transform.translation.x -= BASE_MOVEMENT_SPEED * speed_multiplier;
            player.direction = Direction::Left;
        }
        if keyboard_input.pressed(KeyCode::KeyS) {
            transform.translation.y -= BASE_MOVEMENT_SPEED * speed_multiplier;
            player.direction = Direction::Down;
        }
        if keyboard_input.pressed(KeyCode::KeyD) {
            transform.translation.x += BASE_MOVEMENT_SPEED * speed_multiplier;
            player.direction = Direction::Right;
        }
        // When movement input has been released, go back to idle state
        if keyboard_input.any_just_released([
            KeyCode::KeyW,
            KeyCode::KeyA,
            KeyCode::KeyS,
            KeyCode::KeyD,
        ]) {
            player.status = PlayerStatus::Idle;
        }
    }
}
