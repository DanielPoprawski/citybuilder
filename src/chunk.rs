use crate::{
    calculate_lod, config::SKIRT_DEPTH, CHUNK_SIZE, GRASS_TILE_WORLD_SIZE, LOAD_RADIUS, MAX_CHUNKS,
};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, Mesh, PrimitiveTopology},
    platform::collections::HashMap,
    tasks::{futures::check_ready, AsyncComputeTaskPool, Task},
};
use noise::{NoiseFn, Perlin};
use serde::{Deserialize, Serialize};

use bevy::prelude::*;
use bevy_inspector_egui::inspector_options::std_options::NumberDisplay;
use bevy_inspector_egui::prelude::*;
use rand::random;

const GRID: usize = CHUNK_SIZE as usize;
const TILE_SIZE: usize = GRID - 1;

#[derive(Resource, Reflect, InspectorOptions, Clone, Copy, Serialize, Deserialize)]
#[reflect(Resource, InspectorOptions)]
pub struct TerrainParams {
    #[inspector(min = 500.0, max = 5000.0, display = NumberDisplay::Slider, speed = 50_f32)]
    pub continentality: f64,
    pub seed: u32,
    #[inspector(min = 0.0, max = 1.0, display = NumberDisplay::Slider, speed = 0.01_f32)]
    pub edge0: f64,
    #[inspector(min = 0.0, max = 1.0, display = NumberDisplay::Slider, speed = 0.01_f32)]
    pub edge1: f64,
    pub crease: f64,
    pub weight_gain: f64,
    pub plains: Biome,
    pub mountains: Biome,
}

#[derive(Serialize, Deserialize, Reflect, InspectorOptions, Clone, Copy)]
#[reflect(InspectorOptions)]
pub struct Biome {
    #[inspector(min = 1, max = 12, display = NumberDisplay::Slider)]
    pub octaves: u32,
    #[inspector(min = 1., max = 300., display = NumberDisplay::Slider)]
    pub amplitude: f32,
    #[inspector(min = 0., max = 1., display = NumberDisplay::Slider, speed = 0.01_f32)]
    pub gain: f64,
    #[inspector(min = 1.5, max = 3.0, display = NumberDisplay::Slider, speed = 0.01_f32)]
    pub lacunarity: f64,
    #[inspector(min = 0., max = 0.02, display = NumberDisplay::Slider, speed = 0.001_f32)]
    pub frequency: f64,
    pub noise_shape: NoiseShape,
}
#[derive(Serialize, Deserialize, Clone, Copy, Reflect, PartialEq)]
pub enum NoiseShape {
    Standard,
    Ridged,
}

#[derive(Component)]
pub struct Chunk {
    pub x: i64,
    pub z: i64,
}

#[derive(Resource, Clone)]
pub struct GrassMaterial(pub Handle<StandardMaterial>);

#[derive(Resource, Default)]
pub struct ChunkMap(HashMap<IVec2, Entity>);

#[derive(Component)]
pub struct ChunkTask(pub Task<(Mesh, Vec<f32>)>);

#[derive(Component)]
pub struct ChunkHeights(pub Vec<f32>);

#[derive(Component)]
pub struct ChunkLod {
    pub level: f32,
}
#[derive(Component)]
pub struct LodTask(pub Task<Mesh>);

impl Default for TerrainParams {
    fn default() -> Self {
        Self {
            continentality: 2500.,
            plains: Biome {
                octaves: 6,
                gain: 0.42,
                frequency: 0.0012,
                lacunarity: 2.0,
                amplitude: 18.,
                noise_shape: NoiseShape::Standard,
            },
            mountains: Biome {
                octaves: 8,
                gain: 0.42,
                frequency: 0.0008,
                lacunarity: 2.1,
                amplitude: 160.,
                noise_shape: NoiseShape::Ridged,
            },
            edge0: 0.52,
            edge1: 0.78,
            crease: 0.0001,
            weight_gain: 2.0,
            seed: random(),
        }
    }
}

pub fn load_chunk(
    size: i64,
    x: i64,
    z: i64,
    params: &TerrainParams,
    camera_pos: Vec3,
) -> (Mesh, Vec<f32>) {
    let perlin = Perlin::new(params.seed);
    let heights = sample_heights(size, x * (size - 1), z * (size - 1), params, &perlin);

    let mesh = build_mesh(
        size,
        x * (size - 1),
        z * (size - 1),
        &heights,
        &perlin,
        camera_pos,
    );
    (mesh, heights)
}

pub fn sample_heights(
    size: i64,
    x: i64,
    z: i64,
    params: &TerrainParams,
    perlin: &Perlin,
) -> Vec<f32> {
    let w = size as usize + 2;
    let mut heights = vec![0.0_f32; w * w];
    for i in 0..w {
        for j in 0..w {
            heights[i * w + j] =
                height_at(perlin, params, x as f64 + i as f64, z as f64 + j as f64);
        }
    }
    heights
}

pub fn build_mesh(
    size: i64,
    x: i64,
    z: i64,
    heights: &[f32],
    perlin: &Perlin,
    camera_pos: Vec3,
) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();

    let h = |i: usize, j: usize| -> f32 { heights[i * (size as usize + 2) + j] };

    // Index loop: RTIN

    let (errors, radii) = get_errors(heights);

    process_triangle(
        0,
        0,
        TILE_SIZE,
        TILE_SIZE,
        TILE_SIZE,
        0,
        heights,
        &errors,
        &radii,
        &mut indices,
        camera_pos,
        (x as f32, z as f32),
    );
    process_triangle(
        TILE_SIZE,
        TILE_SIZE,
        0,
        0,
        0,
        TILE_SIZE,
        heights,
        &errors,
        &radii,
        &mut indices,
        camera_pos,
        (x as f32, z as f32),
    );

    let mut remap = vec![u32::MAX; GRID * GRID];
    for idx in indices.iter_mut() {
        let g = *idx as usize;
        if remap[g] == u32::MAX {
            remap[g] = positions.len() as u32;
            let (i, j) = (g / GRID, g % GRID);
            let world_i = x + i as i64; // Offset from local to global coordinates
            let world_j = z + j as i64;

            let gi = i + 1;
            let gj = j + 1;

            let neighbor_north = h(gi, gj - 1);
            let neighbor_south = h(gi, gj + 1);
            let neighbor_east = h(gi + 1, gj);
            let neighbor_west = h(gi - 1, gj);
            let normal_vec = Vec3::new(
                neighbor_west - neighbor_east,
                2.0,
                neighbor_north - neighbor_south,
            )
            .normalize();
            normals.push(normal_vec.into());

            positions.push([i as f32, h(gi, gj), j as f32]); // local coordinates

            uvs.push([
                world_i as f32 / GRASS_TILE_WORLD_SIZE,
                world_j as f32 / GRASS_TILE_WORLD_SIZE,
            ]);

            let patch =
                perlin.get([world_i as f64 * 0.011 + 97.3, world_j as f64 * 0.011 + 30.9]) as f32;
            let shade = 0.88 + 0.12 * (patch * 0.5 + 0.5);
            let dry = Vec3::new(1.0, 0.85, 0.6);
            let lush = Vec3::new(0.8, 1.0, 0.8);
            let t: f32 = perlin.get([
                world_i as f64 * 0.0017 + 596.2,
                world_j as f64 * 0.0017 + 13.9,
            ]) as f32;
            let tint = dry.lerp(lush, t) * shade;
            colors.push([tint.x, tint.y, tint.z, 1.]);
        }
        *idx = remap[g];
    }
    let border = (0..TILE_SIZE)
        .map(|k| (0, k))
        .chain((0..TILE_SIZE).map(|k| (k, TILE_SIZE)))
        .chain((0..TILE_SIZE).map(|k| (TILE_SIZE, TILE_SIZE - k)))
        .chain((0..TILE_SIZE).map(|k| (TILE_SIZE - k, 0)));

    let tops: Vec<u32> = border
        .map(|(i, j)| remap[i * GRID + j])
        .filter(|&v| v != u32::MAX)
        .collect();
    let first_low = positions.len() as u32;
    for &top in &tops {
        let t = top as usize;
        let [px, py, pz] = positions[t];
        positions.push([px, py - SKIRT_DEPTH, pz]);
        normals.push(normals[t]);
        uvs.push(uvs[t]);
        colors.push(colors[t]);
    }
    for n in 0..tops.len() {
        let next = (n + 1) % tops.len();
        let (p, q) = (tops[n], tops[next]);
        let (p_low, q_low) = (first_low + n as u32, first_low + next as u32);
        indices.extend([p, p_low, q, q, p_low, q_low]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

pub fn get_errors(heights: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut errors: Vec<f32> = vec![0.0; GRID * GRID];

    const NUM_SMALLEST_TRIANGLES: usize = TILE_SIZE * TILE_SIZE;
    const NUM_TRIANGLES: usize = NUM_SMALLEST_TRIANGLES * 2 - 2;
    const LAST_LEVEL_INDEX: usize = NUM_TRIANGLES - NUM_SMALLEST_TRIANGLES;

    let w = GRID + 2;
    let h = |x: usize, y: usize| heights[(y + 1) * w + (x + 1)];
    let e = |x: usize, y: usize| y * GRID + x;

    let mut radii: Vec<f32> = vec![0.0; GRID * GRID];
    let point = |x: usize, y: usize| Vec3::new(x as f32, h(x, y), y as f32);

    for i in (0..NUM_TRIANGLES).rev() {
        let mut id = i + 2;
        let mut ax = 0;
        let mut ay = 0;
        let mut bx = 0;
        let mut by = 0;
        let mut cx = 0;
        let mut cy = 0;

        if id % 2 == 1 {
            cx = TILE_SIZE;
            bx = TILE_SIZE;
            by = TILE_SIZE;
        } else {
            ax = TILE_SIZE;
            ay = TILE_SIZE;
            cy = TILE_SIZE;
        }
        while {
            id >>= 1;
            id > 1
        } {
            let mx: usize = (ax + bx) >> 1;
            let my: usize = (ay + by) >> 1;

            if id % 2 == 1 {
                bx = ax;
                by = ay;
                ax = cx;
                ay = cy;
            } else {
                ax = bx;
                ay = by;
                bx = cx;
                by = cy;
            }
            cx = mx;
            cy = my;
        }
        let mx = (ax + bx) >> 1;
        let my = (ay + by) >> 1;

        let interpolated_height = (h(ax, ay) + h(bx, by)) / 2.;
        let middle_index = my * GRID + mx;
        // let on_border = mx == 0 || my == 0 || mx == TILE_SIZE || my == TILE_SIZE;
        // let middle_error = if on_border {
        //     f32::INFINITY
        // } else {
        //     (interpolated_height - h(mx, my)).abs()
        // };
        let middle_error = (interpolated_height - h(mx, my)).abs();

        if i >= LAST_LEVEL_INDEX {
            errors[middle_index] = middle_error;
        } else {
            let (lx, ly) = ((ax + cx) >> 1, (ay + cy) >> 1); // L
            let (rx, ry) = ((bx + cx) >> 1, (by + cy) >> 1); // R
            let mid = point(mx, my); // M

            let left_reach = mid.distance(point(lx, ly)) + radii[e(lx, ly)];
            let right_reach = mid.distance(point(rx, ry)) + radii[e(rx, ry)];

            radii[middle_index] = radii[middle_index].max(left_reach).max(right_reach);
            errors[middle_index] = errors[middle_index]
                .max(middle_error)
                .max(errors[e(lx, ly)])
                .max(errors[e(rx, ry)])
        }
    }
    (errors, radii)
}

// pub fn rtin_pass_1(heights: &Vec<f32>, row_size: usize) -> Vec<f32> {
//     let row_width = heights.len() / row_size - 1;
//     for i in 0..row_width {
//         for j in 0..row_width {}
//     }
//
//     return Vec::new();
// }
// pub fn midpoint(ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
//     ((ax + bx) / 2., (ay + by) / 2.)
// }
//
pub fn process_triangle(
    ax: usize,
    ay: usize,
    bx: usize,
    by: usize,
    cx: usize,
    cy: usize,
    heights: &[f32],
    errors: &[f32],
    radii: &[f32],
    indices: &mut Vec<u32>,
    camera_pos: Vec3,
    chunk_pos: (f32, f32),
) {
    let mx = (ax + bx) >> 1;
    let my = (ay + by) >> 1;
    let can_split = ax.abs_diff(cx) + ay.abs_diff(cy) > 1;

    let world_mid = Vec3::new(
        chunk_pos.0 + my as f32,
        heights[(my + 1) * (GRID + 2) + (mx + 1)],
        chunk_pos.1 + mx as f32,
    );

    let max_error = calculate_lod(camera_pos, world_mid, radii[my * GRID + mx]);
    if can_split && errors[my * GRID + mx] > max_error {
        process_triangle(
            cx, cy, ax, ay, mx, my, heights, errors, radii, indices, camera_pos, chunk_pos,
        );
        process_triangle(
            bx, by, cx, cy, mx, my, heights, errors, radii, indices, camera_pos, chunk_pos,
        );
    } else {
        indices.push((ay * GRID + ax) as u32);
        indices.push((cy * GRID + cx) as u32);
        indices.push((by * GRID + bx) as u32);
    }
}

pub fn height_at(perlin: &Perlin, params: &TerrainParams, x: f64, z: f64) -> f32 {
    let warp = 120.0;
    let (x, z) = (
        x + warp * perlin.get([x * 0.0007 + 13.7, z * 0.0007 + 5.1]),
        z + warp * perlin.get([z * 0.0007 + 41.3, x * 0.0007 + 71.9]),
    );
    let mask: f64 =
        1. - ((perlin.get([x / params.continentality, z / params.continentality]) / 2.) + 0.5);
    let t: f64 = ((mask - params.edge0) / (params.edge1 - params.edge0)).clamp(0., 1.);

    let plains = fbm(perlin, &params.plains, x, z, params);
    let blend = t * t * (3. - 2. * t);
    let y = if blend > 0. {
        let mountains = fbm(perlin, &params.mountains, x, z, params);
        plains + blend * (mountains - plains)
    } else {
        plains
    };

    y as f32
}

fn fbm(perlin: &Perlin, biome: &Biome, x: f64, z: f64, params: &TerrainParams) -> f64 {
    let mut y: f64 = 0.0;
    let mut frequency = biome.frequency;
    let mut amplitude: f64 = biome.amplitude as f64;
    let mut weight: f64 = 1.0;

    for i in 0..biome.octaves {
        let o: f64 = i as f64 * 503.2099;
        let perlin_x = x * frequency + o;
        let perlin_z = z * frequency - o;
        let perlin_result = perlin.get([perlin_x, perlin_z]);
        if biome.noise_shape == NoiseShape::Standard {
            y += perlin_result * amplitude;
        } else if biome.noise_shape == NoiseShape::Ridged {
            if i < 2 {
                let soft_abs =
                    (perlin_result * perlin_result + params.crease * (i + 1) as f64).sqrt();
                let ridge = (1. - soft_abs).powi(2);
                let signal = ridge * weight;
                y += signal * amplitude;
                weight = (signal * params.weight_gain).clamp(0., 1.);
            } else {
                y += perlin_result * weight * amplitude;
            }
        }
        amplitude *= biome.gain;
        frequency *= biome.lacunarity;
    }
    y
}
pub fn update_chunks(
    mut commands: Commands,
    params: Res<TerrainParams>,
    mut chunk_map: ResMut<ChunkMap>,
    camera: Single<&Transform, With<Camera3d>>,
    chunks: Query<(Entity, &Chunk)>,
) {
    let chunk_len = (CHUNK_SIZE - 1) as f32;
    let center = IVec2::new(
        (camera.translation.x / chunk_len).floor() as i32,
        (camera.translation.z / chunk_len).floor() as i32, // IVec2's .y holds z
    );

    for (entity, chunk) in chunks.iter() {
        let coord = IVec2::new(chunk.x as i32, chunk.z as i32);
        let distance = (center - coord).abs().max_element();
        if (distance > (LOAD_RADIUS * 4)) & (chunk_map.0.len() > MAX_CHUNKS as usize) {
            commands.entity(entity).despawn();
            chunk_map.0.remove(&coord);
        }
    }

    for i in -LOAD_RADIUS..=LOAD_RADIUS {
        for j in -LOAD_RADIUS..=LOAD_RADIUS {
            let coord = center + IVec2::new(i, j);
            if chunk_map.0.contains_key(&coord) {
                continue;
            }
            let (x, z) = (coord.x as i64, coord.y as i64);
            let params = *params;
            let pos = Vec3::new(coord.x as f32 * chunk_len, 0.0, coord.y as f32 * chunk_len);
            let camera_pos = camera.translation;
            let level = calculate_lod(camera_pos, pos, 0.0);
            let task = AsyncComputeTaskPool::get()
                .spawn(async move { load_chunk(CHUNK_SIZE, x, z, &params, camera_pos) });
            let entity = commands
                .spawn((
                    Chunk { x, z },
                    ChunkTask(task),
                    Transform::from_translation(pos),
                    ChunkLod { level },
                ))
                .id();
            chunk_map.0.insert(coord, entity);
        }
    }
}

pub fn finish_chunks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut chunk_tasks: Query<(Entity, &mut ChunkTask)>,
    grass_material: Res<GrassMaterial>,
) {
    for (entity, mut task) in &mut chunk_tasks {
        if let Some((mesh, heights)) = check_ready(&mut task.0) {
            commands.entity(entity).remove::<ChunkTask>();
            commands.entity(entity).insert((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(grass_material.0.clone()),
                ChunkHeights(heights),
            ));
        }
    }
}
