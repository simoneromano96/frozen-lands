mod test_level;
mod world1;

use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::TilemapPlugin;

use crate::{player::TrainingDummy, GameLevel};

pub(super) struct PropAssets {
    pub weapons_chest_image: Handle<Image>,
    pub clothing_chest_image: Handle<Image>,
    pub chest_layout: Handle<TextureAtlasLayout>,
    pub brazier_image: Handle<Image>,
    pub brazier_layout: Handle<TextureAtlasLayout>,
    pub weapon_rack: Handle<Image>,
    pub outfit_stand: Handle<Image>,
    pub training_dummy: Handle<Image>,
    pub ice_crystals: Handle<Image>,
    pub two_col_layout: Handle<TextureAtlasLayout>,
    pub crates_barrels: Handle<Image>,
}

impl PropAssets {
    pub(super) fn load(
        asset_server: &AssetServer,
        layouts: &mut Assets<TextureAtlasLayout>,
    ) -> Self {
        let two_col_layout = layouts.add(TextureAtlasLayout::from_grid(
            UVec2::splat(64),
            2,
            1,
            None,
            None,
        ));
        let brazier_layout = layouts.add(TextureAtlasLayout::from_grid(
            UVec2::splat(64),
            3,
            1,
            None,
            None,
        ));
        Self {
            weapons_chest_image: asset_server.load("props/weapons_chest.png"),
            clothing_chest_image: asset_server.load("props/clothing_chest.png"),
            chest_layout: two_col_layout.clone(),
            brazier_image: asset_server.load("props/brazier_sheet.png"),
            brazier_layout,
            weapon_rack: asset_server.load("props/weapon_rack.png"),
            outfit_stand: asset_server.load("props/outfit_stand.png"),
            training_dummy: asset_server.load("props/training_dummy.png"),
            ice_crystals: asset_server.load("props/ice_crystals.png"),
            two_col_layout,
            crates_barrels: asset_server.load("props/snow_crates_barrels.png"),
        }
    }

    #[cfg(test)]
    pub(super) fn placeholder(layouts: &mut Assets<TextureAtlasLayout>) -> Self {
        let two_col_layout = layouts.add(TextureAtlasLayout::from_grid(
            UVec2::splat(64),
            2,
            1,
            None,
            None,
        ));
        let brazier_layout = layouts.add(TextureAtlasLayout::from_grid(
            UVec2::splat(64),
            3,
            1,
            None,
            None,
        ));
        Self {
            weapons_chest_image: Handle::default(),
            clothing_chest_image: Handle::default(),
            chest_layout: two_col_layout.clone(),
            brazier_image: Handle::default(),
            brazier_layout,
            weapon_rack: Handle::default(),
            outfit_stand: Handle::default(),
            training_dummy: Handle::default(),
            ice_crystals: Handle::default(),
            two_col_layout,
            crates_barrels: Handle::default(),
        }
    }
}

#[derive(Component)]
pub(super) struct AnimatedProp {
    pub timer: Timer,
    pub frames: usize,
}

fn animate_props(time: Res<Time>, mut props: Query<(&mut AnimatedProp, &mut Sprite)>) {
    for (mut prop, mut sprite) in &mut props {
        prop.timer.tick(time.delta());
        if prop.timer.just_finished() {
            if let Some(atlas) = &mut sprite.texture_atlas {
                atlas.index = (atlas.index + 1) % prop.frames;
            }
        }
    }
}

fn animate_training_dummies(
    time: Res<Time>,
    mut dummies: Query<(&mut TrainingDummy, &mut Transform, &mut Sprite)>,
) {
    for (mut dummy, mut transform, mut sprite) in &mut dummies {
        if let Some(timer) = &mut dummy.hit_flash {
            let finished = timer.tick(time.delta()).just_finished();
            let remaining = 1.0 - timer.fraction();
            let wobble = (timer.elapsed_secs() * 48.0).sin() * 0.14 * remaining;
            transform.rotation = Quat::from_rotation_z(wobble);
            sprite.color = Color::srgb(1.0, 1.0 - 0.35 * remaining, 1.0 - 0.35 * remaining);
            if finished {
                transform.rotation = Quat::IDENTITY;
                sprite.color = Color::WHITE;
                dummy.hit_flash = None;
            }
        }
    }
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    level: Res<GameLevel>,
) {
    let farmland = asset_server.load("tiles/frostland_farmland_64x64.png");
    let props = PropAssets::load(&asset_server, &mut layouts);
    match *level {
        GameLevel::World => {
            let forest = asset_server.load("tiles/frostland_forest_64x64.png");
            world1::prepare_level(&mut commands, farmland, forest);
            world1::spawn_props(&mut commands, &props);
        }
        GameLevel::Test => test_level::prepare_level(&mut commands, farmland, &mut layouts, &props),
    }
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(TilemapPlugin)
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    test_level::update_enemies.after(crate::player::attack),
                    animate_props,
                    animate_training_dummies,
                ),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Chest;
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy_ecs_tilemap::prelude::TileStorage;

    #[test]
    fn setup_selects_the_requested_level() {
        for (level, expected_maps, expected_enemies, expected_chests) in [
            (GameLevel::World, 5, 0, 1),
            (GameLevel::Test, 2, 4, 2),
        ] {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_asset::<Image>()
                .init_asset::<TextureAtlasLayout>()
                .insert_resource(level)
                .add_systems(Startup, setup);
            app.update();

            let world = app.world_mut();
            let mut maps = world.query::<&TileStorage>();
            assert_eq!(maps.iter(world).count(), expected_maps);
            let mut enemies = world.query::<&test_level::Enemy>();
            assert_eq!(enemies.iter(world).count(), expected_enemies);
            let mut chests = world.query::<&Chest>();
            assert_eq!(chests.iter(world).count(), expected_chests);
        }
    }
}
