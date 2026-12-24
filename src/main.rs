mod player;
mod world;

use bevy::{app::AppExit, prelude::*};
use player::PlayerPlugin;
use world::WorldPlugin;

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn exit_on_escape(keyboard: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if keyboard.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(ImagePlugin::default_nearest()))
        .add_plugins((PlayerPlugin, WorldPlugin))
        .add_systems(Startup, setup_camera)
        .add_systems(Update, exit_on_escape)
        .run();
}
