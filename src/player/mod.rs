use std::path::{Path, PathBuf};

use bevy::prelude::*;

#[derive(Component)]
struct Health(f64);

#[derive(Component)]
struct Name(String);

#[derive(Debug)]
enum PlayerStatus {
    Idle,
    Walking,
    Running,
}

#[derive(Component)]
struct Player {
    pub health: Health,
    pub name: Name,
    pub status: PlayerStatus,
}


const BASE_MOVEMENT_SPEED: f32 = 8.0;
const IDLE_FRAMES: usize = 18;
const RUNNING_FRAMES: usize = 12;
const WALKING_FRAMES: usize = 24;

/// Basic WASD player
fn player_movement(
    keyboard_input: Res<Input<KeyCode>>,
    texture_atlases: Res<Assets<TextureAtlas>>,
    mut player_positions: Query<&mut Transform, With<Player>>,
    mut player: Query<&mut Player>,
) {
    // Get player
    let mut player = player.single_mut();

    // Handle translations
    for mut transform in player_positions.iter_mut() {
        let mut run_multiplier = 1.0;

        // Add walking
        if keyboard_input.pressed(KeyCode::W)
            || keyboard_input.pressed(KeyCode::A)
            || keyboard_input.pressed(KeyCode::S)
            || keyboard_input.pressed(KeyCode::D)
        {
            player.status = PlayerStatus::Walking;
        }
        if keyboard_input.pressed(KeyCode::LShift) {
            run_multiplier = 2.0;
            player.status = PlayerStatus::Running;
        }
        if keyboard_input.pressed(KeyCode::W) {
            transform.translation.y += BASE_MOVEMENT_SPEED * run_multiplier;
        }
        if keyboard_input.pressed(KeyCode::A) {
            transform.translation.x -= BASE_MOVEMENT_SPEED * run_multiplier;
        }
        if keyboard_input.pressed(KeyCode::S) {
            transform.translation.y -= BASE_MOVEMENT_SPEED * run_multiplier;
        }
        if keyboard_input.pressed(KeyCode::D) {
            transform.translation.x += BASE_MOVEMENT_SPEED * run_multiplier;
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

/// Idle animations
fn player_animations(
    time: Res<Time>,
    texture_atlases: Res<Assets<TextureAtlas>>,
    mut query: Query<(&mut Timer, &mut TextureAtlasSprite, &Handle<TextureAtlas>)>,
    player: Query<&Player>,
) {
    // Get player
    let player = player.single();

    // Tick tock motherfucker
    for (mut timer, mut sprite, texture_atlas_handle) in query.iter_mut() {
        timer.tick(time.delta());
        if timer.finished() {
            let texture_atlas = texture_atlases.get(texture_atlas_handle).unwrap();
            match player.status {
                // Idle animations go from 0 to IDLE_FRAMES
                PlayerStatus::Idle => sprite.index = (sprite.index + 1) % IDLE_FRAMES,
                // Running animations go from IDLE_FRAMES to IDLE_FRAMES + RUNNING_FRAMES
                PlayerStatus::Running => sprite.index = ((sprite.index + 1) % RUNNING_FRAMES) + IDLE_FRAMES,
                // Walking animations go from IDLE_FRAMES + RUNNING_FRAMES to WALKING_FRAMES + IDLE_FRAMES + RUNNING_FRAMES
                PlayerStatus::Walking => {
                    sprite.index = ((sprite.index + 1) % WALKING_FRAMES) + IDLE_FRAMES + RUNNING_FRAMES
                }
            }
        }
    }
}

/// A system to spawn a player with a default health and name.
/// Takes asset_server which Loads assets from the filesystem on background threads
fn spawn_player(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut texture_atlases: ResMut<Assets<TextureAtlas>>,
) {
    let player = Player {
        health: Health(100.0),
        name: Name(String::from("Default name")),
        status: PlayerStatus::Idle,
    };

    let mut base_path = PathBuf::new();
    base_path.push("player");
    base_path.push("idle_running_walking_x512.png");
    let idle_texture_handle = asset_server.load(base_path);
    let idle_texture_atlas = TextureAtlas::from_grid(idle_texture_handle, Vec2::splat(512.0), 24, 3);

    let idle_atlas_handle = texture_atlases.add(idle_texture_atlas);

    commands
        .spawn_bundle(SpriteSheetBundle {
            texture_atlas: idle_atlas_handle,
            transform: Transform {
                scale: Vec3::splat(1.0),
                ..Default::default()
            },
            ..Default::default()
        })
        .insert(player)
        .insert(Timer::from_seconds(0.1, true));
}

/// A system to query for every "player" that has a name.
/// "iterate over every Name component for entities that also have a Player component"
fn log_player(player: Query<&Player>) {
    // Get player
    let player = player.single();

    println!(
        "Player: {}, {}, {:?}",
        player.health.0, player.name.0, player.status
    );
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_startup_system(spawn_player)
            .add_system(player_animations)
            .add_system(player_movement)
            .add_system(log_player);
    }
}
