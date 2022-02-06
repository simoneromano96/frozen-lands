mod movement;

use std::path::{Path, PathBuf};

use bevy::{asset::LoadState, prelude::*};

#[derive(Component)]
pub struct Health(f64);

#[derive(Component)]
pub struct Name(String);

#[derive(Debug)]
pub enum PlayerStatus {
    Idle,
    Walking,
    Running,
}

#[derive(Debug)]
pub enum Direction {
    Down,
    Left,
    Right,
    Up,
}

#[derive(Component)]
pub struct Player {
    pub health: Health,
    pub name: Name,
    pub status: PlayerStatus,
    pub direction: Direction,
}

const IDLE_FRAMES: usize = 18;
const RUNNING_FRAMES: usize = 12;
const WALKING_FRAMES: usize = 24;

/// Idle animations
fn player_animations(
    time: Res<Time>,
    texture_atlases: Res<Assets<TextureAtlas>>,
    mut query: Query<(&mut Timer, &mut TextureAtlasSprite)>,
    player: Query<&Player>,
) {
    // Get player
    if let Ok(player) = player.get_single() {
        // Tick tock motherfucker
        for (mut timer, mut sprite) in query.iter_mut() {
            timer.tick(time.delta());
            if timer.finished() {
                match player.direction {
                    Direction::Down => sprite.index = (sprite.index + 1) % 3,
                    Direction::Left => sprite.index = (sprite.index + 1) % 3 + 3,
                    Direction::Right => sprite.index = (sprite.index + 1) % 3 + 6,
                    Direction::Up => sprite.index = (sprite.index + 1) % 3 + 9,
                }
                // match player.status {
                //     // Idle animations go from 0 to IDLE_FRAMES
                //     PlayerStatus::Idle => {
                //         info!("Player is idle");
                //         info!("{:?}", sprite.index);
                //         sprite.index = (sprite.index + 1) % IDLE_FRAMES;
                //     },
                //     // Running animations go from IDLE_FRAMES to IDLE_FRAMES + RUNNING_FRAMES
                //     PlayerStatus::Running => {
                //         info!("Player is running");
                //         info!("{:?}", sprite.index);
                //         sprite.index = ((sprite.index + 1) % RUNNING_FRAMES) + IDLE_FRAMES;
                //     }
                //     // Walking animations go from IDLE_FRAMES + RUNNING_FRAMES to WALKING_FRAMES + IDLE_FRAMES + RUNNING_FRAMES
                //     PlayerStatus::Walking => {
                //         info!("Player is walking");
                //         info!("{:?}", sprite.index);
                //         sprite.index =
                //             ((sprite.index + 1) % WALKING_FRAMES) + IDLE_FRAMES + RUNNING_FRAMES;
                //     }
                // }
            }
        }
    }
}

/// A system to spawn a player with a default health and name.
/// Takes asset_server which Loads assets from the filesystem on background threads
fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut texture_atlases: ResMut<Assets<TextureAtlas>>,
) {
    let mut player_spritesheet_path = PathBuf::new();
    player_spritesheet_path.push("player");
    player_spritesheet_path.push("spritesheet.png");

    let texture_handle = asset_server.load(player_spritesheet_path);
    let texture_atlas = TextureAtlas::from_grid(texture_handle, Vec2::splat(48.0), 3, 4);
    let texture_atlas_handle = texture_atlases.add(texture_atlas);

    let player = Player {
        health: Health(100.0),
        name: Name(String::from("Default name")),
        status: PlayerStatus::Idle,
        direction: Direction::Down,
    };

    commands
        .spawn_bundle(SpriteSheetBundle {
            texture_atlas: texture_atlas_handle,
            transform: Transform {
                scale: Vec3::splat(1),
                ..Default::default()
            },
            ..Default::default()
        })
        .insert(player)
        .insert(Timer::from_seconds(0.5, true));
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
        app.add_startup_system(setup)
            .add_system(movement::move_player)
            .add_system(player_animations);
    }
}
