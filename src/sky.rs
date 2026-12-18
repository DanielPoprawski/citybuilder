use crate::config::*;
use crate::utils::smoothstep;
use bevy::prelude::*;
use std::f32::consts::PI;
pub fn update_sky(
    mut query: Query<(&mut DirectionalLight, &mut Transform)>,
    time: Res<Time>,
    mut sky: ResMut<ClearColor>,
) {
    let time = time.elapsed_secs() + DAY_OF_YEAR * DAY_LENGTH;
    let date = time / DAY_LENGTH;
    let decl = (-23.44 * PI / 180.) * (2. * PI * (date + 10.) / 365.0).cos();
    let time_of_day = (time * 2. * PI) / (DAY_LENGTH);
    let sun = LATITUDE.sin() * decl.sin() + LATITUDE.cos() * decl.cos() * time_of_day.cos();

    let g_value = 0.85;
    let b_value = 0.70;

    let x = -(decl).cos() * time_of_day.sin();
    let y = sun;
    let z = LATITUDE.sin() * decl.cos() * time_of_day.cos() - LATITUDE.cos() * decl.sin();
    let sun_dir = Vec3::new(x, y, z);

    if let Ok((mut light, mut transform)) = query.single_mut() {
        light.illuminance = sun.max(0.0) * 8_000.0 + 2_000.0; // INFO: extra 2k is moonlight, remove when
                                                              // adding moon
        light.color = Color::srgb(
            1.0,
            (1. - g_value) * sun.clamp(0., 1.) + g_value,
            (1. - b_value) * sun.clamp(0., 1.) + b_value,
        );
        transform.look_to(-sun_dir, Vec3::Y);
    }

    let to_horizon = smoothstep(-0.1, 0.0, sun);
    let to_day = smoothstep(0.0, 0.25, sun);

    let night = Color::srgb(0.03, 0.03, 0.12);
    let horizon = Color::srgb(0.01, 0.01, 0.04);
    let daylight = Color::srgb(0.46, 0.66, 0.9);
    sky.0 = night.mix(&horizon, to_horizon).mix(&daylight, to_day);
}
