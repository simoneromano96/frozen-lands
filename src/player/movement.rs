use super::{CombatState, Direction, Player, PlayerStatus};
use crate::{quest::ActiveDialog, world::LevelWalkability};
use bevy::prelude::*;

const BASE_MOVEMENT_SPEED: f32 = 8.0;
const RUN_MULTIPLIER: f32 = 2.0;
const BOW_DRAW_SPEED_MUL: f32 = 0.65;

/// Basic WASD + Sprint player movement with soft axis-separated tile walkability collision
pub fn move_player(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    dialog: Option<Res<ActiveDialog>>,
    walkability: Option<Res<LevelWalkability>>,
    mut players: Query<(&mut Player, &mut Transform, Option<&CombatState>)>,
) {
    let Ok((mut player, mut transform, combat)) = players.single_mut() else {
        return;
    };

    if dialog.is_some() {
        player.status = PlayerStatus::Idle;
        return;
    }

    let mut delta = Vec2::ZERO;
    if keyboard_input.pressed(KeyCode::KeyW) {
        delta.y += 1.0;
        player.direction = Direction::Up;
    }
    if keyboard_input.pressed(KeyCode::KeyA) {
        delta.x -= 1.0;
        player.direction = Direction::Left;
    }
    if keyboard_input.pressed(KeyCode::KeyS) {
        delta.y -= 1.0;
        player.direction = Direction::Down;
    }
    if keyboard_input.pressed(KeyCode::KeyD) {
        delta.x += 1.0;
        player.direction = Direction::Right;
    }

    let moving = delta != Vec2::ZERO;
    let drawing = combat.is_some_and(|c| c.bow_drawing);
    let sprinting = moving && !drawing && keyboard_input.pressed(KeyCode::ShiftLeft);
    let speed = BASE_MOVEMENT_SPEED
        * if sprinting {
            RUN_MULTIPLIER
        } else if drawing {
            BOW_DRAW_SPEED_MUL
        } else {
            1.0
        };

    player.status = if sprinting {
        PlayerStatus::Running
    } else if moving {
        PlayerStatus::Walking
    } else {
        PlayerStatus::Idle
    };

    if !moving {
        return;
    }

    let step = delta * speed;
    if let Some(map) = walkability {
        let next_x = Vec2::new(transform.translation.x + step.x, transform.translation.y);
        if map.is_footprint_walkable(next_x) {
            transform.translation.x = next_x.x;
        }
        let next_y = Vec2::new(transform.translation.x, transform.translation.y + step.y);
        if map.is_footprint_walkable(next_y) {
            transform.translation.y = next_y.y;
        }
    } else {
        transform.translation.x += step.x;
        transform.translation.y += step.y;
    }
}
