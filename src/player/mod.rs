mod movement;

use std::path::{Path, PathBuf};

use bevy::{asset::LoadState, prelude::*};

#[derive(Component, Debug)]
pub struct Health(f64);

#[derive(Component, Debug)]
pub struct Name(String);

#[derive(Debug, PartialEq)]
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

#[derive(Component, Debug)]
pub struct Player {
    pub health: Health,
    pub name: Name,
    pub status: PlayerStatus,
    pub direction: Direction,
}

/// Player animations
/// TODO: sync the animations 😅
fn player_animations(
    time: Res<Time>,
    mut query: Query<(&mut Timer, &mut TextureAtlasSprite)>,
    player: Query<&Player>,
) {
    // Get player
    if let Ok(player) = player.get_single() {
        // Tick tock motherfucker
        for (mut timer, mut sprite) in query.iter_mut() {
            timer.tick(time.delta());
            if timer.finished() {
                match player.status {
                    PlayerStatus::Idle => {
                        match player.direction {
                            Direction::Down => sprite.index = (1) % 3,
                            Direction::Left => sprite.index = (1) % 3 + 3,
                            Direction::Right => sprite.index = (1) % 3 + 6,
                            Direction::Up => sprite.index = (1) % 3 + 9,
                        }    
                    },
                    _ => {
                        match player.direction {
                            Direction::Down => sprite.index = (sprite.index + 1) % 3,
                            Direction::Left => sprite.index = (sprite.index + 1) % 3 + 3,
                            Direction::Right => sprite.index = (sprite.index + 1) % 3 + 6,
                            Direction::Up => sprite.index = (sprite.index + 1) % 3 + 9,
                        }
                    }
                }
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
                scale: Vec3::splat(1.0),
                translation: Vec3::new(0.0, 0.0, 2.0),
                ..Default::default()
            },
            ..Default::default()
        })
        .insert(player)
        .insert(Timer::from_seconds(0.1, true));
}

/// A system to query for every "player".
fn log_player(player: Query<&Player>) {
    // Get player
    if let Ok(player) = player.get_single() {
        println!("Player: {:?}", player.status);
    }
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_startup_system(setup)
            .add_system(movement::move_player)
            .add_system(player_animations);
    }
}
