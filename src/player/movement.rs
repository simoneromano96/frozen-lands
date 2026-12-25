use super::{CombatState, Direction, Player, PlayerStatus};
use crate::{quest::ActiveDialog, world::LevelWalkability};
use bevy::prelude::*;

const BASE_MOVEMENT_SPEED: f32 = 8.0;
const RUN_MULTIPLIER: f32 = 2.0;
const BOW_DRAW_SPEED_MUL: f32 = 0.65;

/// 8-direction WASD + Sprint player movement with normalized diagonal speed
/// and smooth walkmask sliding along curved shorelines and angled walls.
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
    }
    if keyboard_input.pressed(KeyCode::KeyA) {
        delta.x -= 1.0;
    }
    if keyboard_input.pressed(KeyCode::KeyS) {
        delta.y -= 1.0;
    }
    if keyboard_input.pressed(KeyCode::KeyD) {
        delta.x += 1.0;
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

    let dir = delta.normalize();
    player.direction = Direction::from_vec(dir);
    let step = dir * speed;

    if let Some(map) = walkability {
        let start = transform.translation.truncate();
        let full = start + step;
        if map.is_footprint_walkable(full) {
            transform.translation.x = full.x;
            transform.translation.y = full.y;
            return;
        }

        // Axis-separated sliding fallback
        let mut slid = start;
        let next_x = Vec2::new(start.x + step.x, start.y);
        if map.is_footprint_walkable(next_x) {
            slid.x = next_x.x;
        }
        let next_y = Vec2::new(slid.x, start.y + step.y);
        if map.is_footprint_walkable(next_y) {
            slid.y = next_y.y;
        }
        if slid.distance_squared(start) > 1e-4 {
            transform.translation.x = slid.x;
            transform.translation.y = slid.y;
            return;
        }

        // Diagonal deflection for smooth gliding along curved riverbanks and cliffs
        let angle = std::f32::consts::FRAC_PI_4;
        for sign in [angle, -angle] {
            let rotated = step.rotate(Vec2::from_angle(sign)) * 0.75;
            let alt = start + rotated;
            if map.is_footprint_walkable(alt) {
                transform.translation.x = alt.x;
                transform.translation.y = alt.y;
                return;
            }
        }
    } else {
        transform.translation.x += step.x;
        transform.translation.y += step.y;
    }
}
