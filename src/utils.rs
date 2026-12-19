use crate::{
    config::{FOV, WINDOW_HEIGHT},
    LOD_DETAIL_PIXELS,
};
use bevy::math::Vec3;
use std::f32::consts::PI;

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    6. * t.powf(5.) - 15. * t.powf(4.) + 10. * t.powf(3.)
}
pub fn calculate_lod(camera: Vec3, point_pos: Vec3, radius: f32) -> f32 {
    let lod_scale_factor: f32 = WINDOW_HEIGHT as f32 / (2. * (FOV / 2.).tan());
    let distance = (camera.distance(point_pos) - radius).max(0.0);
    (distance * LOD_DETAIL_PIXELS / lod_scale_factor).max(0.05)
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
