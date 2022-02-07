use super::{Direction, Player, PlayerStatus};
use bevy::{asset::LoadState, prelude::*};

const BASE_MOVEMENT_SPEED: f32 = 8.0;
const RUN_MULTIPLIER: f32 = 2.0;

// mut query: Query<(&mut Transform, &mut OrthographicProjection), With<Camera>>,

/// Basic WASD + Sprint player movement
pub fn move_player(
    keyboard_input: Res<Input<KeyCode>>,
    mut query_set: QuerySet<(
        QueryState<&mut Transform, With<Player>>,
        QueryState<(&mut Transform, &mut OrthographicProjection), With<Camera>>,
    )>,
    mut player: Query<&mut Player>,
) {
    // Get player
    if let Ok(mut player) = player.get_single_mut() {
        // Handle translations
        for mut transform in query_set.q0().iter_mut() {
            let mut speed_multiplier = 1.0;

            // Add walking
            if keyboard_input.any_pressed([KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D]) {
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
        if keyboard_input.any_just_released([KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D]) {
            player.status = PlayerStatus::Idle;
        }
    }
}
