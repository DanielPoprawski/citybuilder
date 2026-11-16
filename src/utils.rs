use crate::{CHUNK_SIZE, LOD_DETAIL};
use bevy::math::Vec3;
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn chunk_lod(camera: Vec3, chunk_pos: Vec3) -> f32 {
    let chunk_len = (CHUNK_SIZE - 1) as f32;
    let center = chunk_pos + Vec3::new(chunk_len / 2., 0., chunk_len / 2.);
    (camera.distance(center) / LOD_DETAIL).ln().max(0.0)
}
