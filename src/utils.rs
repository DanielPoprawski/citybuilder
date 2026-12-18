use crate::{CHUNK_SIZE, LOD_DETAIL};
use bevy::math::Vec3;
use std::f32::consts::PI;

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    6. * t.powf(5.) - 15. * t.powf(4.) + 10. * t.powf(3.)
}
pub fn chunk_lod(camera: Vec3, chunk_pos: Vec3) -> f32 {
    let chunk_len = (CHUNK_SIZE - 1) as f32;
    let center = chunk_pos + Vec3::new(chunk_len / 2., 0., chunk_len / 2.);
    (camera.distance(center) / LOD_DETAIL).ln().max(0.0)
}
#[allow(dead_code)]
pub fn fast_sin(x: f32) -> f32 {
    let u: f32 = x * (PI - x);
    u * (0.318_309_16 + 0.032_254_513 * u + 0.001_156_779_8 * u * u + 0.000_023_179_657 * u * u * u)
}
#[allow(dead_code)]
pub fn fast_cos(x: f32) -> f32 {
    let u: f32 = (PI * PI) / 4. - (x * x);
    u * (0.318_309_16 + 0.032_254_513 * u + 0.001_156_779_8 * u * u + 0.000_023_179_657 * u * u * u)
}
