//! Playing a map by its number, or from a link that ends in `?map=123456`.

use bevy::{
    input::{
        keyboard::{Key, KeyboardInput},
        ButtonState,
    },
    input_focus::AutoFocus,
    prelude::*,
    ui_widgets::Activate,
};

use crate::{
    background::PANEL_COLOR,
    button::{spawn_button, BUTTON_SIZE},
    despawn_screen,
    game::{
        session::{map_name, Session},
        squaregg::MAPS,
    },
    sfx::Sfx,
    SystemState,
};

use super::{MenuButtonAction, MenuState};

pub fn maps_plugin(app: &mut App) {
    app.insert_resource(MapFromLink(map_from_link()))
        .add_systems(OnEnter(MenuState::Maps), maps_setup)
        .add_systems(OnExit(MenuState::Maps), despawn_screen::<OnMapsScreen>)
        .add_systems(Update, type_number.run_if(in_state(MenuState::Maps)))
        .add_observer(play_map);
}

/// Until it has been shown.
#[derive(Resource)]
pub struct MapFromLink(pub Option<u32>);

#[derive(Component)]
struct OnMapsScreen;

#[derive(Component)]
struct MapNumber {
    digits: String,
    /// The number that was already there makes way for the first digit.
    replace: bool,
}

#[derive(Component)]
struct PlayMapButton;

const PLACEHOLDER: &str = "------";

#[cfg(target_arch = "wasm32")]
fn map_from_link() -> Option<u32> {
    let query = web_sys::window()?.location().search().ok()?;
    parse_link(&query)
}

#[cfg(not(target_arch = "wasm32"))]
fn map_from_link() -> Option<u32> {
    None
}

#[cfg(any(target_arch = "wasm32", test))]
fn parse_link(query: &str) -> Option<u32> {
    let parameters = query.trim_start_matches('?').split('&');
    let map = parameters
        .filter_map(|parameter| parameter.strip_prefix("map="))
        .next()?;
    map.parse().ok().filter(|map| *map < MAPS)
}

fn maps_setup(mut commands: Commands, session: Res<Session>, mut link: ResMut<MapFromLink>) {
    let digits = map_name(link.0.take().unwrap_or(session.round.map));
    commands
        .spawn((
            OnMapsScreen,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(20.),
                height: Val::Percent(100.),
                width: Val::Percent(100.),
                ..default()
            },
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    BackgroundColor(PANEL_COLOR),
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(12.),
                        padding: UiRect::all(Val::Px(24.)),
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    panel.spawn(Text::new("Map"));
                    panel.spawn((
                        Text::new(digits.clone()),
                        MapNumber {
                            digits,
                            replace: true,
                        },
                        TextFont {
                            font_size: FontSize::Px(72.),
                            ..default()
                        },
                    ));
                    panel.spawn((
                        Text::new(
                            "Type a number to change it.\n\
                            The same number is the same map for everyone, so take one from a friend\n\
                            and beat their score.",
                        ),
                        TextLayout::justify(Justify::Center),
                        TextFont {
                            font_size: FontSize::Px(18.),
                            ..default()
                        },
                    ));
                });
            let play = (PlayMapButton, AutoFocus);
            spawn_button(parent, play, BUTTON_SIZE, "Play this map");
            spawn_button(parent, MenuButtonAction::MainMenu, BUTTON_SIZE, "Back To Menu");
        });
}

fn type_number(
    mut keys: MessageReader<KeyboardInput>,
    number: Single<(&mut MapNumber, &mut Text)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let (mut number, mut text) = number.into_inner();
    for key in keys.read().filter(|key| key.state == ButtonState::Pressed) {
        match &key.logical_key {
            Key::Character(digit) if digit.chars().all(|c| c.is_ascii_digit()) => {
                if number.replace {
                    number.digits.clear();
                }
                if number.digits.len() < PLACEHOLDER.len() {
                    number.digits.push_str(digit);
                }
            }
            Key::Backspace => {
                number.digits.pop();
            }
            _ => continue,
        }
        number.replace = false;
        sfx.write(Sfx::Move);

        let missing = &PLACEHOLDER[number.digits.len().min(PLACEHOLDER.len())..];
        text.0 = format!("{}{missing}", number.digits);
    }
}

fn play_map(
    activate: On<Activate>,
    button: Query<(), With<PlayMapButton>>,
    number: Query<&MapNumber>,
    mut session: ResMut<Session>,
    mut menu_state: ResMut<NextState<MenuState>>,
    mut system_state: ResMut<NextState<SystemState>>,
) {
    if !button.contains(activate.entity) {
        return;
    }
    if let Some(map) = number.iter().find_map(|number| number.digits.parse().ok()) {
        *session = Session::solo(map);
        menu_state.set(MenuState::Disabled);
        system_state.set(SystemState::Game);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_can_name_a_map() {
        assert_eq!(parse_link("?map=004213"), Some(4213));
        assert_eq!(parse_link("?utm_source=chat&map=7"), Some(7));
        assert_eq!(parse_link("?map=1000000"), None);
        assert_eq!(parse_link("?map=egg"), None);
        assert_eq!(parse_link(""), None);
    }
}
