mod camera;
mod chunk;
mod config;
mod menu;
mod sky;
mod utils;
mod world;

use crate::camera::*;
use crate::chunk::*;
use crate::config::*;
use crate::sky::*;
use crate::utils::*;
use crate::world::*;
use bevy::{
    dev_tools::fps_overlay::FpsOverlayPlugin,
    image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    light::CascadeShadowConfigBuilder,
    picking::backend::ray::RayMap,
    prelude::*,
    tasks::{futures::check_ready, AsyncComputeTaskPool, ComputeTaskPool, Task},
};
use bevy_inspector_egui::bevy_egui::EguiPlugin;
use bevy_inspector_egui::quick::ResourceInspectorPlugin;
use noise::Perlin;

// Coordinate System reference:
//  +/- X = East/West
//  +/- Y = Up/Down
//  +/- Z = South/North
// Pitch = vertical movement (Pitcher of water goes up/down)
// Yaw = horizontal movement
// 1 unit = 1 meter

#[derive(Resource)]
pub struct WorldMousePosition {
    pub val: Vec3,
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "My City Builder".into(),
                resolution: (WINDOW_WIDTH, WINDOW_HEIGHT).into(),
                present_mode: bevy::window::PresentMode::Mailbox,
                ..default()
            }),
            ..Default::default()
        }))
        .add_systems(Startup, startup)
        .init_resource::<ChunkMap>()
        .add_systems(
            Update,
            (
                watch_key,
                update_chunks,
                finish_chunks,
                update_sky,
                update_lod,
                finish_lod,
                raycast,
                place_cube,
            ),
        )
        .add_plugins(bevy::diagnostic::FrameTimeDiagnosticsPlugin::default())
        .add_plugins(bevy::diagnostic::SystemInformationDiagnosticsPlugin)
        .add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin)
        .add_plugins(camera::CameraPlugin)
        .add_plugins(menu::MenuPlugin)
        .insert_resource(world::load_world())
        .insert_resource(WorldMousePosition { val: Vec3::ZERO })
        .add_plugins(EguiPlugin::default())
        .add_plugins(ResourceInspectorPlugin::<TerrainParams>::default())
        .add_plugins(FpsOverlayPlugin::default())
        .add_systems(
            Update,
            regenerate_chunks.run_if(
                resource_changed::<TerrainParams>.and_then(not(resource_added::<TerrainParams>)),
            ),
        )
        .run();
}

fn startup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut gizmo_assets: ResMut<Assets<GizmoAsset>>,
) {
    let grass_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.62, 0.26), // green tint over the gray bitmap
        base_color_texture: Some(load_grass_texture(&asset_server)),
        perceptual_roughness: 1.0, // Prevents map from looking shiny
        ..Default::default()
    });
    commands.insert_resource(GrassMaterial(grass_material));
    // Sky color
    commands.insert_resource(ClearColor(Color::srgb(0.4, 0.6, 0.9)));
    commands.spawn((
        Camera3d { ..default() }, // Spawn a new camera
        FreeCamera { ..default() },
        OrbitCamera { ..default() },
    ));
    // Test cube
    let mut gizmo = GizmoAsset::new();
    gizmo
        .rounded_cuboid(Isometry3d::IDENTITY, Vec3::ONE, Color::WHITE)
        .edge_radius(0.25);
    commands.spawn((
        Gizmo {
            handle: gizmo_assets.add(gizmo),
            line_config: GizmoLineConfig::default(),
            depth_bias: 0.0,
        },
        Transform::from_xyz(0.0, 1.0, 0.0),
    ));
    // commands.spawn((
    //     Mesh3d(asset_server.add(Cuboid::new(1., 2., 1.).mesh().into())),
    //     MeshMaterial3d(asset_server.add(StandardMaterial::default())),
    //     Transform::from_xyz(100.0, 40.0, 100.0),
    // ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.95, 0.8), // slightly warm sunlight
            illuminance: 10000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(-0.3, -0.5, -0.3), Vec3::Y),
        CascadeShadowConfigBuilder {
            first_cascade_far_bound: 50.0,
            maximum_distance: 1000.0,
            ..default()
        }
        .build(),
    ));
}

fn regenerate_chunks(
    params: Res<TerrainParams>,
    mut chunks: Query<(
        &Chunk,
        &Mesh3d,
        &Transform,
        &mut ChunkLod,
        &mut ChunkHeights,
    )>,
    camera: Single<&Transform, With<Camera3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let params = &*params;
    let camera_pos = camera.translation;
    let generated: Vec<(Mesh, Vec<f32>)> = ComputeTaskPool::get().scope(|scope| {
        for (chunk, _, _, _, _) in &chunks {
            scope
                .spawn(async move { load_chunk(CHUNK_SIZE, chunk.x, chunk.z, params, camera_pos) });
        }
        // TODO: iterates the query twice and zips the results (once to start the tasks, once to write the meshes). That only works if both passes return entities in the same order. It does today, but nothing guarantees it. Have each task return the mesh paired with what it belongs to, such as a cloned Handle<Mesh> moved into the async move block. Then there's no order to depend on.
    });
    for ((_, mesh3d, trans, mut lod, mut heights), (mesh, new_heights)) in
        chunks.iter_mut().zip(generated)
    {
        *meshes.get_mut(&mesh3d.0).unwrap() = mesh;
        lod.level = calculate_lod(camera.translation, trans.translation, 0.0);
        heights.0 = new_heights;
    }
}

/// Loads the grass tile with a Repeat sampler so UVs past 1.0 wrap around
/// instead of clamping to the edge pixel. The settings closure runs as part
/// of the load itself, so no follow-up system is needed.
fn load_grass_texture(asset_server: &AssetServer) -> Handle<Image> {
    asset_server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..default()
            });
        })
        .load("grass_tile.png")
}

fn update_lod(
    mut commands: Commands,
    params: Res<TerrainParams>,
    camera: Single<&Transform, With<Camera3d>>,
    mut chunks: Query<(Entity, &Transform, &ChunkHeights, &mut ChunkLod), Without<LodTask>>,
) {
    for (entity, transform, heights, mut lod) in &mut chunks {
        let raw: f32 = calculate_lod(camera.translation, transform.translation, 0.0);
        let camera_pos = camera.translation;
        let margin = 1.25;
        let current = lod.level;
        if raw > current / margin && raw < current * margin {
            continue;
        }
        lod.level = raw;

        let heights: Vec<f32> = heights.0.clone();
        let seed = params.seed;
        let x = transform.translation.x as i64;
        let z = transform.translation.z as i64;
        let task: Task<Mesh> = AsyncComputeTaskPool::get().spawn(async move {
            let perlin = Perlin::new(seed);
            build_mesh(CHUNK_SIZE, x, z, &heights, &perlin, camera_pos)
        });
        commands.entity(entity).insert(LodTask(task));
    }
}

pub fn finish_lod(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lod_tasks: Query<(Entity, &Mesh3d, &mut LodTask)>,
) {
    for (entity, mesh3d, mut task) in &mut lod_tasks {
        if let Some(mesh) = check_ready(&mut task.0) {
            *meshes.get_mut(&mesh3d.0).unwrap() = mesh;
            commands.entity(entity).remove::<LodTask>();
        }
    }
}
pub fn raycast(
    mut ray_cast: MeshRayCast,
    ray_map: Res<RayMap>,
    mut gizmo: Single<&mut Transform, With<Gizmo>>,
    mut world_mouse_position: ResMut<WorldMousePosition>,
) {
    for (_, ray) in ray_map.iter() {
        let Some((_, hit)) = ray_cast
            .cast_ray(*ray, &MeshRayCastSettings::default())
            .first()
        else {
            break;
        };
        world_mouse_position.val = hit.point.trunc();
        gizmo.translation = hit.point;
    }
}
pub fn place_cube(
    world_mouse_position: Res<WorldMousePosition>,
    mouse_input: Res<ButtonInput<MouseButton>>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
) {
    if mouse_input.just_pressed(MouseButton::Left) {
        commands.spawn((
            Mesh3d(asset_server.add(Cuboid::new(1., 2., 1.).mesh().build())),
            MeshMaterial3d(asset_server.add(StandardMaterial::default())),
            Transform::from_translation(world_mouse_position.val),
        ));
    }
}
