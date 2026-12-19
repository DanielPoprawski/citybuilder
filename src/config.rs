use std::f32::consts::PI;
pub const DAY_LENGTH: f32 = 300.0; // 24 hour period represented in seconds
pub const LATITUDE: f32 = 39.74 * PI / 180.; // Latitude used to calculate length of day
pub const DAY_OF_YEAR: f32 = 172.0;
pub const WINDOW_WIDTH: u32 = 2440;
pub const WINDOW_HEIGHT: u32 = 1440;
pub const CHUNK_SIZE: i64 = 257; // Chunk size in points (vertices) must be 2^n + 1
pub const LOAD_RADIUS: i32 = 16;
pub const LOD_DETAIL_PIXELS: f32 = 2.;
pub const FOV: f32 = PI / 4.;
pub const MAX_CHUNKS: i32 = 1024;
pub const GRASS_TILE_WORLD_SIZE: f32 = 8.0; // World units covered by one repeat of the grass texture
pub const SKIRT_DEPTH: f32 = 10.;
