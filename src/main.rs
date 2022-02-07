mod player;
mod world;

use bevy::{prelude::*, input::system::exit_on_esc_system};
use player::PlayerPlugin;
use world::WorldPlugin;

fn setup_camera(mut commands: Commands) {
    commands.spawn_bundle(OrthographicCameraBundle::new_2d());
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_startup_system(setup_camera)
        .add_plugin(PlayerPlugin)
        .add_plugin(WorldPlugin)
        .add_system(exit_on_esc_system)
        .run();
}
