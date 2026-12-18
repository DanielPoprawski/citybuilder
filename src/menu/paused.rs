use crate::menu::MenuState;
use bevy::prelude::*;
pub struct Paused;

impl Paused {
    pub fn update(mut commands: Commands) {
        commands.spawn((DespawnOnExit(MenuState::Paused), Text::new("Paused")));
    }
}

fn pause_menu() -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7))
        Children [
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
            }
            Children [
                Text("Paused")
                TextFont {
                    font_size: FontSize::Px(67.0),
                }
            ]
        ]
    }
}
pub fn spawn_pause_menu(mut commands: Commands) {
    commands
        .spawn_scene(pause_menu())
        .insert(DespawnOnExit(MenuState::Paused));
}
