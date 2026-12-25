mod enemy;
mod level;
mod test_level;
mod tilemap;

use bevy::asset::LoadState;
use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::TilemapPlugin;

use crate::{
    inventory::{Chest, ChestKind, ClothingItem, ItemId, SwordVariant},
    player::{Attackable, Player, TrainingDummy},
    GameLevel,
};
use level::{EntityKind, LevelDefinition, LevelDefinitionLoader};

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

#[derive(Resource)]
struct PendingWorldLevel {
    definition: Handle<LevelDefinition>,
    path: String,
}

#[derive(Resource)]
struct ActiveWorldLevel {
    _definition: Handle<LevelDefinition>,
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    level: Res<GameLevel>,
) {
    match level.as_ref() {
        GameLevel::Ron(path) => {
            commands.insert_resource(PendingWorldLevel {
                definition: asset_server.load(path.clone()),
                path: path.clone(),
            });
        }
        GameLevel::Test => {
            let props = PropAssets::load(&asset_server, &mut layouts);
            test_level::prepare_level(
                &mut commands,
                asset_server.load(enemy::WOLF_TEXTURE_PATH),
                &mut layouts,
                &props,
            );
        }
    }
}

fn setup_loaded_world(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    definitions: Res<Assets<LevelDefinition>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut player: Query<&mut Transform, With<Player>>,
    pending: Option<Res<PendingWorldLevel>>,
) {
    let Some(pending) = pending else {
        return;
    };

    if let Some(definition) = definitions.get(&pending.definition) {
        info!(
            "Loaded level '{}' from '{}' with metadata {:?}",
            definition.title, pending.path, definition.metadata
        );
        tilemap::render_level(&mut commands, &asset_server, definition);
        commands.spawn((
            Text::new(format!("{}\n{}", definition.title, definition.introduction)),
            Node {
                position_type: PositionType::Absolute,
                top: px(12),
                right: px(12),
                max_width: px(420),
                padding: UiRect::all(px(8)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
        ));
        let wolf_layout = definition
            .entities
            .iter()
            .any(|entity| matches!(entity.kind, EntityKind::Wolf))
            .then(|| enemy::wolf_layout(&mut layouts));
        let wolf_texture = wolf_layout
            .as_ref()
            .map(|_| asset_server.load(enemy::WOLF_TEXTURE_PATH));
        let props = definition
            .entities
            .iter()
            .any(|entity| {
                !matches!(entity.kind, EntityKind::PlayerSpawn | EntityKind::Wolf)
            })
            .then(|| PropAssets::load(&asset_server, &mut layouts));
        for entity in &definition.entities {
            let position = Vec3::new(
                (entity.x as f32 + 0.5 - definition.size[0] as f32 / 2.0)
                    * definition.tile_size[0] as f32,
                (entity.y as f32 + 0.5 - definition.size[1] as f32 / 2.0)
                    * definition.tile_size[1] as f32,
                0.0,
            );
            match entity.kind {
                EntityKind::PlayerSpawn => match player.single_mut() {
                    Ok(mut transform) => {
                        transform.translation.x = position.x;
                        transform.translation.y = position.y;
                    }
                    Err(error) => error!("Unable to place level player spawn: {error}"),
                },
                EntityKind::Wolf => match (&wolf_texture, &wolf_layout) {
                    (Some(texture), Some(layout)) => enemy::spawn_wolf(
                        &mut commands,
                        texture.clone(),
                        layout.clone(),
                        position.x,
                        position.y,
                    ),
                    _ => error!("Unable to initialize wolf entity from level data"),
                },
                EntityKind::CampsiteChest => {
                    if let Some(props) = &props {
                        commands.spawn((
                            Sprite::from_atlas_image(
                                props.weapons_chest_image.clone(),
                                TextureAtlas {
                                    layout: props.chest_layout.clone(),
                                    index: 0,
                                },
                            ),
                            Transform::from_xyz(position.x, position.y, 1.5),
                            Chest {
                                kind: ChestKind::Weapons,
                                label: "Campsite Chest",
                                contents: vec![
                                    ItemId::Weapon(SwordVariant::EmberClaymore),
                                    ItemId::Clothing(ClothingItem::CrimsonBearcloak),
                                    ItemId::Clothing(ClothingItem::WolfpeltHood),
                                    ItemId::Clothing(ClothingItem::ChainmailHauberk),
                                    ItemId::Clothing(ClothingItem::RangerGreaves),
                                    ItemId::Clothing(ClothingItem::IronshodBoots),
                                ],
                                opened: false,
                            },
                        ));
                    }
                }
                EntityKind::WeaponsChest => {
                    if let Some(props) = &props {
                        commands.spawn((
                            Sprite::from_atlas_image(
                                props.weapons_chest_image.clone(),
                                TextureAtlas {
                                    layout: props.chest_layout.clone(),
                                    index: 0,
                                },
                            ),
                            Transform::from_xyz(position.x, position.y, 1.5),
                            Chest {
                                kind: ChestKind::Weapons,
                                label: "Weapons Chest",
                                contents: vec![
                                    ItemId::Weapon(SwordVariant::Frostbrand),
                                    ItemId::Weapon(SwordVariant::EmberClaymore),
                                ],
                                opened: false,
                            },
                        ));
                    }
                }
                EntityKind::ClothingChest => {
                    if let Some(props) = &props {
                        commands.spawn((
                            Sprite::from_atlas_image(
                                props.clothing_chest_image.clone(),
                                TextureAtlas {
                                    layout: props.chest_layout.clone(),
                                    index: 0,
                                },
                            ),
                            Transform::from_xyz(position.x, position.y, 1.5),
                            Chest {
                                kind: ChestKind::Clothing,
                                label: "Clothing Chest",
                                contents: vec![
                                    ItemId::Clothing(ClothingItem::FrostfurParka),
                                    ItemId::Clothing(ClothingItem::CrimsonBearcloak),
                                    ItemId::Clothing(ClothingItem::FrostScarf),
                                    ItemId::Clothing(ClothingItem::WolfpeltHood),
                                    ItemId::Clothing(ClothingItem::ChainmailHauberk),
                                    ItemId::Clothing(ClothingItem::RangerGreaves),
                                    ItemId::Clothing(ClothingItem::IronshodBoots),
                                ],
                                opened: false,
                            },
                        ));
                    }
                }
                EntityKind::WeaponRack => {
                    if let Some(props) = &props {
                        commands.spawn((
                            Sprite::from_image(props.weapon_rack.clone()),
                            Transform::from_xyz(position.x, position.y, 1.4),
                        ));
                    }
                }
                EntityKind::OutfitStand => {
                    if let Some(props) = &props {
                        commands.spawn((
                            Sprite::from_image(props.outfit_stand.clone()),
                            Transform::from_xyz(position.x, position.y, 1.4),
                        ));
                    }
                }
                EntityKind::TrainingDummy => {
                    if let Some(props) = &props {
                        commands.spawn((
                            Sprite::from_image(props.training_dummy.clone()),
                            Transform::from_xyz(position.x, position.y, 1.45),
                            Attackable,
                            TrainingDummy::default(),
                        ));
                    }
                }
                EntityKind::Brazier => {
                    if let Some(props) = &props {
                        commands.spawn((
                            Sprite::from_atlas_image(
                                props.brazier_image.clone(),
                                TextureAtlas {
                                    layout: props.brazier_layout.clone(),
                                    index: 0,
                                },
                            ),
                            Transform::from_xyz(position.x, position.y, 1.45),
                            AnimatedProp {
                                timer: Timer::from_seconds(0.14, TimerMode::Repeating),
                                frames: 3,
                            },
                        ));
                    }
                }
                EntityKind::Crate => {
                    if let Some(props) = &props {
                        commands.spawn((
                            Sprite::from_atlas_image(
                                props.crates_barrels.clone(),
                                TextureAtlas {
                                    layout: props.two_col_layout.clone(),
                                    index: 0,
                                },
                            ),
                            Transform::from_xyz(position.x, position.y, 1.4),
                        ));
                    }
                }
                EntityKind::Barrel => {
                    if let Some(props) = &props {
                        commands.spawn((
                            Sprite::from_atlas_image(
                                props.crates_barrels.clone(),
                                TextureAtlas {
                                    layout: props.two_col_layout.clone(),
                                    index: 1,
                                },
                            ),
                            Transform::from_xyz(position.x, position.y, 1.4),
                        ));
                    }
                }
                EntityKind::IceCrystal => {
                    if let Some(props) = &props {
                        commands.spawn((
                            Sprite::from_atlas_image(
                                props.ice_crystals.clone(),
                                TextureAtlas {
                                    layout: props.two_col_layout.clone(),
                                    index: 0,
                                },
                            ),
                            Transform::from_xyz(position.x, position.y, 1.35),
                        ));
                    }
                }
                EntityKind::IceCrystalAlt => {
                    if let Some(props) = &props {
                        commands.spawn((
                            Sprite::from_atlas_image(
                                props.ice_crystals.clone(),
                                TextureAtlas {
                                    layout: props.two_col_layout.clone(),
                                    index: 1,
                                },
                            ),
                            Transform::from_xyz(position.x, position.y, 1.35),
                        ));
                    }
                }
            }
        }
        commands.insert_resource(ActiveWorldLevel {
            _definition: pending.definition.clone(),
        });
        commands.remove_resource::<PendingWorldLevel>();
    } else if let LoadState::Failed(error) = asset_server.load_state(pending.definition.id()) {
        error!("Failed to load level '{}': {error}", pending.path);
        commands.remove_resource::<PendingWorldLevel>();
    }
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<LevelDefinition>()
            .register_asset_loader(LevelDefinitionLoader)
            .add_plugins(TilemapPlugin)
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    setup_loaded_world,
                    enemy::update_enemies.after(crate::player::attack),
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
    use std::time::Duration;

    #[test]
    fn loads_the_ron_world_once_and_keeps_the_hard_coded_test_level() {
        let mut test_app = App::new();
        test_app
            .add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .init_asset::<LevelDefinition>()
            .register_asset_loader(LevelDefinitionLoader)
            .insert_resource(GameLevel::Test)
            .add_systems(Startup, setup)
            .add_systems(Update, setup_loaded_world);
        test_app.update();
        let world = test_app.world_mut();
        let mut maps = world.query::<&TileStorage>();
        assert_eq!(maps.iter(world).count(), 2);
        let mut enemies = world.query::<&enemy::Enemy>();
        assert_eq!(enemies.iter(world).count(), 4);
        let mut chests = world.query::<&Chest>();
        assert_eq!(chests.iter(world).count(), 2);
        let mut dummies = world.query::<&TrainingDummy>();
        assert_eq!(dummies.iter(world).count(), 1);
        let mut braziers = world.query::<&AnimatedProp>();
        assert_eq!(braziers.iter(world).count(), 4);
        assert!(world.get_resource::<PendingWorldLevel>().is_none());

        let mut world_app = App::new();
        world_app
            .add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .init_asset::<LevelDefinition>()
            .register_asset_loader(LevelDefinitionLoader)
            .insert_resource(GameLevel::Ron("levels/intro.ron".into()))
            .add_systems(Startup, setup)
            .add_systems(Update, setup_loaded_world);
        world_app.world_mut().spawn((
            Player::new(&GameLevel::Ron("levels/intro.ron".into())),
            Transform::default(),
        ));

        for _ in 0..200 {
            world_app.update();
            let world = world_app.world_mut();
            let mut maps = world.query::<&TileStorage>();
            if maps.iter(world).count() == 5 {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }

        let world = world_app.world_mut();
        let mut maps = world.query::<&TileStorage>();
        assert_eq!(maps.iter(world).count(), 5);
        let mut wolves = world.query::<&enemy::Enemy>();
        assert_eq!(wolves.iter(world).count(), 2);
        let mut chests = world.query::<&Chest>();
        assert_eq!(chests.iter(world).count(), 1);
        let mut braziers = world.query::<&AnimatedProp>();
        assert_eq!(braziers.iter(world).count(), 4);
        let mut players = world.query_filtered::<&Transform, With<Player>>();
        let player = players.single(world).unwrap();
        assert_eq!(player.translation.x, 32.0);
        assert_eq!(player.translation.y, -32.0);
        assert!(world.get_resource::<PendingWorldLevel>().is_none());
        assert!(world.get_resource::<ActiveWorldLevel>().is_some());

        for _ in 0..3 {
            world_app.update();
        }
        let world = world_app.world_mut();
        let mut maps = world.query::<&TileStorage>();
        assert_eq!(maps.iter(world).count(), 5);
        let mut wolves = world.query::<&enemy::Enemy>();
        assert_eq!(wolves.iter(world).count(), 2);
    }
}
