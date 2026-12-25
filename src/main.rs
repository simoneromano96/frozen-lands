mod abilities;
mod inventory;
mod player;
mod quest;
mod world;

use abilities::AbilityPlugin;
use bevy::{app::AppExit, prelude::*};
use inventory::InventoryPlugin;
use player::PlayerPlugin;
use quest::QuestPlugin;
use std::ffi::OsString;
use world::{FrostShaderPlugin, WorldPlugin};

#[derive(Resource, Clone, Debug, PartialEq, Eq)]
enum GameLevel {
    Ron(String),
    Test,
}

fn select_level(args: impl Iterator<Item = OsString>) -> Result<GameLevel, String> {
    let mut args = args.peekable();
    let mut selected = None;

    while let Some(argument) = args.next() {
        match argument.to_str() {
            Some("--test-level") => {
                if selected.replace(GameLevel::Test).is_some() {
                    return Err("choose either --test-level or --level, not both".into());
                }
            }
            Some("--level") => {
                if selected.is_some() {
                    return Err("choose either --test-level or --level, not both".into());
                }
                let path = args
                    .next()
                    .and_then(|value| value.into_string().ok())
                    .ok_or_else(|| "--level requires a UTF-8 asset path".to_string())?;
                selected = Some(GameLevel::Ron(path));
            }
            _ => {}
        }
    }

    Ok(selected.unwrap_or_else(|| GameLevel::Ron("levels/intro.ron".into())))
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
    let level = match select_level(std::env::args_os().skip(1)) {
        Ok(level) => level,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };

    App::new()
        .insert_resource(level)
        .add_plugins(DefaultPlugins.set(ImagePlugin::default_linear()))
        .add_plugins((
            PlayerPlugin,
            InventoryPlugin,
            AbilityPlugin,
            QuestPlugin,
            WorldPlugin,
            FrostShaderPlugin,
        ))
        .add_systems(Startup, setup_camera)
        .add_systems(Update, exit_on_escape)
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_external_levels_or_the_hard_coded_test_arena() {
        assert_eq!(
            select_level(
                ["--level", "levels/custom.ron"]
                    .into_iter()
                    .map(OsString::from)
            ),
            Ok(GameLevel::Ron("levels/custom.ron".into()))
        );
        assert_eq!(
            select_level(["--test-level"].into_iter().map(OsString::from)),
            Ok(GameLevel::Test)
        );
        assert_eq!(
            select_level(std::iter::empty()),
            Ok(GameLevel::Ron("levels/intro.ron".into()))
        );
        assert!(select_level(
            ["--level", "levels/custom.ron", "--test-level"]
                .into_iter()
                .map(OsString::from)
        )
        .is_err());
    }
}
