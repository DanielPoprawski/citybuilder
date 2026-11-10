use crate::LOD_DETAIL;
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn lod_level(dist: f32) -> u32 {
    (dist / LOD_DETAIL).ln().max(0.0) as u32
}
