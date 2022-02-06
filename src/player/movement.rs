use super::{Player, PlayerStatus, Direction};
use bevy::{asset::LoadState, prelude::*};

const BASE_MOVEMENT_SPEED: f32 = 8.0;
const RUN_MULTIPLIER: f32 = 2.0;

/// Basic WASD + Sprint player movement
pub fn move_player(
    keyboard_input: Res<Input<KeyCode>>,
    texture_atlases: Res<Assets<TextureAtlas>>,
    mut player_positions: Query<&mut Transform, With<Player>>,
    mut player: Query<&mut Player>,
) {
    // Get player
    if let Ok(mut player) = player.get_single_mut() {
        // Handle translations
        for mut transform in player_positions.iter_mut() {
            let mut speed_multiplier = 1.0;

            // Add walking
            if keyboard_input.pressed(KeyCode::W)
                || keyboard_input.pressed(KeyCode::A)
                || keyboard_input.pressed(KeyCode::S)
                || keyboard_input.pressed(KeyCode::D)
            {
                player.status = PlayerStatus::Walking;
            }
            if keyboard_input.pressed(KeyCode::LShift) {
                speed_multiplier = RUN_MULTIPLIER;
                player.status = PlayerStatus::Running;
            }
            if keyboard_input.pressed(KeyCode::W) {
                transform.translation.y += BASE_MOVEMENT_SPEED * speed_multiplier;
                player.direction = Direction::Up;
            }
            if keyboard_input.pressed(KeyCode::A) {
                transform.translation.x -= BASE_MOVEMENT_SPEED * speed_multiplier;
                player.direction = Direction::Left;
            }
            if keyboard_input.pressed(KeyCode::S) {
                transform.translation.y -= BASE_MOVEMENT_SPEED * speed_multiplier;
                player.direction = Direction::Down;
            }
            if keyboard_input.pressed(KeyCode::D) {
                transform.translation.x += BASE_MOVEMENT_SPEED * speed_multiplier;
                player.direction = Direction::Right;
            }
        }

        // When movement input has been released, go back to idle state
        if keyboard_input.just_released(KeyCode::W)
            || keyboard_input.just_released(KeyCode::A)
            || keyboard_input.just_released(KeyCode::S)
            || keyboard_input.just_released(KeyCode::D)
        {
            player.status = PlayerStatus::Idle;
        }
    }
}
