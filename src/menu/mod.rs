mod paused;
use bevy::prelude::*;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, States)]
pub enum MenuState {
    Paused,
    #[default]
    Playing,
}

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<MenuState>()
            .add_systems(Update, toggle_menu)
            .add_systems(OnEnter(MenuState::Paused), paused::spawn_pause_menu);
    }
}

fn toggle_menu(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<MenuState>>,
    mut next_state: ResMut<NextState<MenuState>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next_state.set(match *state.get() {
            MenuState::Paused => MenuState::Playing,
            MenuState::Playing => MenuState::Paused,
        });
    }
}
