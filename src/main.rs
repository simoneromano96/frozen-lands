mod inventory;
mod player;
mod world;

use bevy::{app::AppExit, prelude::*};
use inventory::InventoryPlugin;
use player::PlayerPlugin;
use world::WorldPlugin;

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
enum GameLevel {
    World,
    Test,
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn exit_on_escape(keyboard: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if keyboard.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}

fn main() {
    let level = if std::env::args_os().skip(1).any(|arg| arg == "--test-level") {
        GameLevel::Test
    } else {
        GameLevel::World
    };

    App::new()
        .insert_resource(level)
        .add_plugins(DefaultPlugins.set(ImagePlugin::default_nearest()))
        .add_plugins((PlayerPlugin, InventoryPlugin, WorldPlugin))
        .add_systems(Startup, setup_camera)
        .add_systems(Update, exit_on_escape)
        .run();
}
