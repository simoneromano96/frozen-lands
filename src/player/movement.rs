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
        let moving = keyboard_input.any_pressed([
            KeyCode::KeyW,
            KeyCode::KeyA,
            KeyCode::KeyS,
            KeyCode::KeyD,
        ]);
        let sprinting = moving && keyboard_input.pressed(KeyCode::ShiftLeft);
        let speed_multiplier = if sprinting { RUN_MULTIPLIER } else { 1.0 };

        player.status = if sprinting {
            PlayerStatus::Running
        } else if moving {
            PlayerStatus::Walking
        } else {
            PlayerStatus::Idle
        };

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
    }
}
