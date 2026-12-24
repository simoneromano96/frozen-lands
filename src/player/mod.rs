mod movement;

use bevy::prelude::*;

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

#[derive(Component)]
struct AnimationTimer(Timer);

fn player_animations(
    time: Res<Time>,
    mut query: Query<(&Player, &mut AnimationTimer, &mut Sprite)>,
) {
    for (player, mut timer, mut sprite) in &mut query {
        timer.0.tick(time.delta());
        if timer.0.just_finished() {
            let Some(atlas) = &mut sprite.texture_atlas else {
                continue;
            };
            let row = match player.direction {
                Direction::Down => 0,
                Direction::Left => 3,
                Direction::Right => 6,
                Direction::Up => 9,
            };
            atlas.index = row
                + if player.status == PlayerStatus::Idle {
                    1
                } else {
                    (atlas.index + 1) % 3
                };
        }
    }
}

fn follow_player(
    player: Query<&Transform, With<Player>>,
    mut camera: Query<&mut Transform, (With<Camera2d>, Without<Player>)>,
) {
    if let (Ok(player), Ok(mut camera)) = (player.single(), camera.single_mut()) {
        camera.translation.x = player.translation.x;
        camera.translation.y = player.translation.y;
    }
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut texture_atlases: ResMut<Assets<TextureAtlasLayout>>,
) {
    let texture_handle = asset_server.load("player/spritesheet.png");
    let texture_atlas = TextureAtlasLayout::from_grid(UVec2::splat(48), 3, 4, None, None);
    let texture_atlas_handle = texture_atlases.add(texture_atlas);

    let player = Player {
        health: Health(100.0),
        name: Name(String::from("Default name")),
        status: PlayerStatus::Idle,
        direction: Direction::Down,
    };

    commands.spawn((
        Sprite::from_atlas_image(
            texture_handle,
            TextureAtlas {
                layout: texture_atlas_handle,
                index: 0,
            },
        ),
        Transform::from_xyz(0.0, 0.0, 2.0),
        player,
        AnimationTimer(Timer::from_seconds(0.1, TimerMode::Repeating)),
    ));
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(
            Update,
            (movement::move_player, follow_player, player_animations).chain(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn player() -> Player {
        Player {
            health: Health(100.0),
            name: Name("Default name".into()),
            status: PlayerStatus::Idle,
            direction: Direction::Down,
        }
    }

    #[test]
    fn movement_uses_wasd_and_shift() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, movement::move_player);
        let entity = app.world_mut().spawn((player(), Transform::default())).id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        assert_eq!(
            app.world().get::<Transform>(entity).unwrap().translation.y,
            8.0
        );
        assert_eq!(
            app.world().get::<Player>(entity).unwrap().status,
            PlayerStatus::Walking
        );
        assert!(matches!(
            app.world().get::<Player>(entity).unwrap().direction,
            Direction::Up
        ));

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        app.update();
        assert_eq!(
            app.world().get::<Transform>(entity).unwrap().translation.y,
            24.0
        );
        assert_eq!(
            app.world().get::<Player>(entity).unwrap().status,
            PlayerStatus::Running
        );

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyW);
        app.update();
        assert_eq!(
            app.world().get::<Player>(entity).unwrap().status,
            PlayerStatus::Idle
        );
    }

    #[test]
    fn camera_follows_player_after_movement_and_preserves_depth() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, (movement::move_player, follow_player).chain());
        app.world_mut()
            .spawn((player(), Transform::from_xyz(10.0, -20.0, 2.0)));
        let camera = app
            .world_mut()
            .spawn((Camera2d, Transform::from_xyz(0.0, 0.0, 1000.0)))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyD);
        app.update();
        assert_eq!(
            app.world().get::<Transform>(camera).unwrap().translation,
            Vec3::new(18.0, -20.0, 1000.0)
        );

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        assert_eq!(
            app.world().get::<Transform>(camera).unwrap().translation,
            Vec3::new(26.0, -12.0, 1000.0)
        );
    }

    #[test]
    fn animation_uses_direction_and_movement_state() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_systems(Update, player_animations);
        let mut player = player();
        player.direction = Direction::Left;
        let entity = app
            .world_mut()
            .spawn((
                player,
                AnimationTimer(Timer::from_seconds(0.1, TimerMode::Repeating)),
                Sprite::from_atlas_image(Handle::default(), TextureAtlas::default()),
            ))
            .id();

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(101));
        app.update();
        assert_eq!(
            app.world()
                .get::<Sprite>(entity)
                .unwrap()
                .texture_atlas
                .as_ref()
                .unwrap()
                .index,
            4
        );

        app.world_mut().get_mut::<Player>(entity).unwrap().status = PlayerStatus::Walking;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(101));
        app.update();
        assert_eq!(
            app.world()
                .get::<Sprite>(entity)
                .unwrap()
                .texture_atlas
                .as_ref()
                .unwrap()
                .index,
            5
        );
    }
}
