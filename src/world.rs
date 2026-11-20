use crate::TerrainParams;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct WorldFile {
    pub name: String,
    pub terrain: TerrainParams,
}

pub fn save_world(params: Res<TerrainParams>) {
    // if let Some(dirs) = ProjectDirs::from("", "", "citybuilder") {
    //     let world_path = dirs.data_dir().join("worlds");
    //     std::fs::create_dir_all(&world_path).unwrap();
    //     let file = world_path.join("test.ron");
    //     let text = ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default()).unwrap();
    //     std::fs::write("worlds/test.ron", text).unwrap();
    // }
    // TODO: This should be on startup. Run onlly once
    let world = WorldFile {
        name: "test".into(),
        terrain: *params,
    };
    let text = ron::ser::to_string_pretty(&world, ron::ser::PrettyConfig::default()).unwrap();
    std::fs::write("worlds/test.ron", text).unwrap();
}

pub fn load_world() -> TerrainParams {
    match std::env::var("WORLD") {
        Ok(path) => {
            let text = std::fs::read_to_string(&path).unwrap();
            let world: WorldFile = ron::de::from_str(&text).unwrap();
            world.terrain
        }
        Err(_) => TerrainParams::default(),
    }
}
pub fn watch_key(key_input: Res<ButtonInput<KeyCode>>, world: Res<TerrainParams>) {
    if key_input.just_pressed(KeyCode::F5) {
        save_world(world);
    }
}
