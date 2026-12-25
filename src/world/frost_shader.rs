use bevy::{
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
    window::PrimaryWindow,
};

use crate::{
    inventory::{Inventory, ItemId},
    player::{Player, PlayerProjectile, ProjectileKind},
};

pub const MAX_WARM_SPOTS: usize = 8;

/// Strength of the full-screen cold layer (glacial veil + drifting mist).
const COLD_VEIL_STRENGTH: f32 = 1.0;
/// Density multiplier for wind-driven snow streaks and flakes.
const SNOW_DENSITY: f32 = 1.0;
/// Base travel angle of the blizzard wind in radians (down-and-right).
const WIND_BASE_ANGLE: f32 = -0.42;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct FrostUniforms {
    /// x = time, y = intensity (0..=1), z = aspect (w/h), w = warm_count
    pub params: Vec4,
    /// x = cold veil strength, y = snow density, z = wind angle (rad), w = wind speed
    pub extras: Vec4,
    /// xy = screen UV (0..1), z = radius (aspect-corrected UV), w = melt strength (0..1)
    pub warm_spots: [Vec4; MAX_WARM_SPOTS],
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct FrostOverlayMaterial {
    #[uniform(0)]
    pub uniforms: FrostUniforms,
}

impl Material2d for FrostOverlayMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/frost_overlay.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// World-space heat source that melts away the freezing-cold exterior frost shader.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct WarmLightSource {
    pub radius: f32,
    pub strength: f32,
}

/// Tracks whether the active level is outdoors and smoothly blends frost intensity.
#[derive(Resource, Debug, Clone)]
pub(crate) struct FrostZoneState {
    pub exterior: bool,
    pub intensity: f32,
}

impl Default for FrostZoneState {
    fn default() -> Self {
        Self {
            exterior: true,
            intensity: 1.0,
        }
    }
}

impl FrostZoneState {
    pub fn step_toward_target(&mut self, dt: f32) {
        let target = if self.exterior { 1.0 } else { 0.0 };
        let rate = 3.2 * dt.max(0.0);
        if self.intensity < target {
            self.intensity = (self.intensity + rate).min(target);
        } else {
            self.intensity = (self.intensity - rate).max(target);
        }
    }
}

#[derive(Component)]
struct FrostOverlayQuad;

/// Projects a world-space warm spot into `(uv_x, uv_y, radius_uv, strength)`.
pub(crate) fn pack_warm_spot(
    camera: &Camera,
    cam_tf: &GlobalTransform,
    world_pos: Vec2,
    world_radius: f32,
    strength: f32,
    view_world_height: f32,
) -> Option<Vec4> {
    let ndc = camera.world_to_ndc(cam_tf, world_pos.extend(0.0))?;
    // Bevy NDC is (-1..1) with +Y up; fragment UV is (0..1) with +Y down.
    let uv = Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let radius_uv = (world_radius / view_world_height.max(1.0)).max(0.01);
    if uv.x < -radius_uv - 0.1
        || uv.x > 1.0 + radius_uv + 0.1
        || uv.y < -radius_uv - 0.1
        || uv.y > 1.0 + radius_uv + 0.1
    {
        return None;
    }
    Some(Vec4::new(uv.x, uv.y, radius_uv, strength.clamp(0.0, 1.0)))
}

fn spawn_frost_overlay(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FrostOverlayMaterial>>,
    cameras: Query<Entity, With<Camera2d>>,
) {
    let Ok(cam_entity) = cameras.single() else {
        return;
    };
    let mesh = meshes.add(Rectangle::new(1.0, 1.0));
    let material = materials.add(FrostOverlayMaterial {
        uniforms: FrostUniforms {
            params: Vec4::new(0.0, 1.0, 16.0 / 9.0, 0.0),
            extras: Vec4::new(COLD_VEIL_STRENGTH, SNOW_DENSITY, WIND_BASE_ANGLE, 1.0),
            warm_spots: [Vec4::ZERO; MAX_WARM_SPOTS],
        },
    });
    commands.spawn((
        ChildOf(cam_entity),
        FrostOverlayQuad,
        Mesh2d(mesh),
        MeshMaterial2d(material),
        Transform::from_xyz(0.0, 0.0, 900.0),
    ));
}

#[allow(clippy::too_many_arguments)]
fn update_frost_overlay(
    time: Res<Time>,
    mut zone: ResMut<FrostZoneState>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform, Option<&Projection>), With<Camera2d>>,
    warm_sources: Query<(&GlobalTransform, &WarmLightSource)>,
    players: Query<(&GlobalTransform, Option<&Inventory>), With<Player>>,
    projectiles: Query<(&GlobalTransform, &PlayerProjectile)>,
    mut quads: Query<(&mut Transform, &MeshMaterial2d<FrostOverlayMaterial>), With<FrostOverlayQuad>>,
    mut materials: ResMut<Assets<FrostOverlayMaterial>>,
) {
    zone.step_toward_target(time.delta_secs());

    let (Ok(window), Ok((camera, cam_tf, projection))) = (windows.single(), cameras.single()) else {
        return;
    };
    let scale = projection
        .and_then(|p| match p {
            Projection::Orthographic(o) => Some(o.scale),
            _ => None,
        })
        .unwrap_or(1.0);
    let view_w = window.width().max(1.0) * scale;
    let view_h = window.height().max(1.0) * scale;
    let aspect = view_w / view_h;

    let mut spots = [Vec4::ZERO; MAX_WARM_SPOTS];
    let mut count = 0usize;

    // 1. World warm light sources (braziers, Astrid's lantern, glowing longhouse windows)
    for (tf, src) in &warm_sources {
        if count >= MAX_WARM_SPOTS {
            break;
        }
        if let Some(packed) = pack_warm_spot(
            camera,
            cam_tf,
            tf.translation().truncate(),
            src.radius,
            src.strength,
            view_h,
        ) {
            spots[count] = packed;
            count += 1;
        }
    }

    // 2. Player carrying a warm lantern or Hearthfire Claymore
    if count < MAX_WARM_SPOTS {
        if let Ok((p_tf, Some(inv))) = players.single() {
            let carries_lantern = inv.equipped_hands.off_hand.as_ref()
                == Some(&ItemId::new("frost_lantern"));
            let carries_claymore = inv.equipped_hands.main_hand.as_ref()
                == Some(&ItemId::new("ember_claymore"));
            if carries_lantern || carries_claymore {
                let (radius, strength) = if carries_lantern {
                    (210.0, 0.90)
                } else {
                    (175.0, 0.72)
                };
                if let Some(packed) = pack_warm_spot(
                    camera,
                    cam_tf,
                    p_tf.translation().truncate(),
                    radius,
                    strength,
                    view_h,
                ) {
                    spots[count] = packed;
                    count += 1;
                }
            }
        }
    }

    // 3. Active HearthSpark fire projectiles
    for (tf, proj) in &projectiles {
        if count >= MAX_WARM_SPOTS {
            break;
        }
        if proj.kind == ProjectileKind::HearthSpark {
            if let Some(packed) = pack_warm_spot(
                camera,
                cam_tf,
                tf.translation().truncate(),
                125.0,
                0.70,
                view_h,
            ) {
                spots[count] = packed;
                count += 1;
            }
        }
    }

    // Blizzard wind slowly swings and gusts over time (the shader adds spatial gusts)
    let elapsed = time.elapsed_secs();
    let wind_angle = WIND_BASE_ANGLE + 0.12 * (elapsed * 0.045).sin();
    let wind_speed = 1.0 + 0.3 * (elapsed * 0.031 + 2.0).sin();

    let uniforms = FrostUniforms {
        params: Vec4::new(elapsed, zone.intensity, aspect, count as f32),
        extras: Vec4::new(COLD_VEIL_STRENGTH, SNOW_DENSITY, wind_angle, wind_speed),
        warm_spots: spots,
    };

    for (mut quad_tf, mat_handle) in &mut quads {
        quad_tf.scale = Vec3::new(view_w * 1.04, view_h * 1.04, 1.0);
        if let Some(mut mat) = materials.get_mut(&mat_handle.0) {
            mat.uniforms = uniforms;
        }
    }
}

pub struct FrostShaderPlugin;

impl Plugin for FrostShaderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<FrostOverlayMaterial>::default())
            .init_resource::<FrostZoneState>()
            .add_systems(PostStartup, spawn_frost_overlay)
            .add_systems(
                Update,
                update_frost_overlay.after(crate::player::move_player),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frost_zone_intensity_blends_smoothly_between_exterior_and_interior() {
        let mut zone = FrostZoneState::default();
        assert_eq!(zone.intensity, 1.0);

        zone.exterior = false;
        zone.step_toward_target(0.125);
        assert!((zone.intensity - 0.6).abs() < 1e-4);
        zone.step_toward_target(1.0);
        assert_eq!(zone.intensity, 0.0);

        zone.exterior = true;
        zone.step_toward_target(0.2);
        assert!((zone.intensity - 0.64).abs() < 1e-4);
        zone.step_toward_target(1.0);
        assert_eq!(zone.intensity, 1.0);
    }

    #[test]
    fn frost_uniforms_carry_cold_layer_and_wind_tuning() {
        let elapsed = 12.5_f32;
        let wind_angle = WIND_BASE_ANGLE + 0.12 * (elapsed * 0.045).sin();
        let wind_speed = 1.0 + 0.3 * (elapsed * 0.031 + 2.0).sin();
        let uniforms = FrostUniforms {
            params: Vec4::new(elapsed, 1.0, 16.0 / 9.0, 2.0),
            extras: Vec4::new(COLD_VEIL_STRENGTH, SNOW_DENSITY, wind_angle, wind_speed),
            warm_spots: [Vec4::ZERO; MAX_WARM_SPOTS],
        };

        // Cold layer and snow are on by default
        assert!((uniforms.extras.x - 1.0).abs() < 1e-6);
        assert!((uniforms.extras.y - 1.0).abs() < 1e-6);
        // Wind blows down-and-right and swings only mildly around its base angle
        assert!(uniforms.extras.z < 0.0);
        assert!((uniforms.extras.z - WIND_BASE_ANGLE).abs() <= 0.13);
        // Wind speed stays inside its gust envelope
        assert!((0.7..=1.3).contains(&uniforms.extras.w));
    }
}
