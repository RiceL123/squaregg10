//! Playing a map by its number, or from a link that ends in `?map=123456`.

use bevy::{
    input::{
        keyboard::{Key, KeyboardInput},
        ButtonState,
    },
    input_focus::{AcquireFocus, AutoFocus},
    picking::{events::PointerPress, hover::HoverMap},
    prelude::*,
    ui_widgets::Activate,
};

use crate::{
    background::PANEL_COLOR,
    button::{spawn_button, BUTTON_SIZE, COMPACT_BUTTON_SIZE, NORMAL_BUTTON, SELECTED_BUTTON},
    despawn_screen,
    game::{
        session::{map_name, Session},
        squaregg::MAPS,
    },
    layout::{Arranged, Layout, Touchscreen},
    sfx::Sfx,
    SystemState,
};

use super::{MenuButtonAction, MenuState};

pub fn maps_plugin(app: &mut App) {
    app.insert_resource(MapFromLink(map_from_link()))
        .add_systems(OnEnter(MenuState::Maps), maps_setup)
        .add_systems(OnExit(MenuState::Maps), despawn_screen::<OnMapsScreen>)
        .add_systems(
            Update,
            (type_number, mark_touched_keys).run_if(in_state(MenuState::Maps)),
        )
        .add_observer(touch_number)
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

/// What a number is changed with. On a touchscreen there is a pad of these.
#[derive(Component, Clone, Copy)]
enum NumberKey {
    Digit(char),
    Delete,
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

fn maps_setup(
    mut commands: Commands,
    session: Res<Session>,
    touchscreen: Res<Touchscreen>,
    mut link: ResMut<MapFromLink>,
) {
    let digits = map_name(link.0.take().unwrap_or(session.round.map));
    let has_pad = touchscreen.0;
    let how = if has_pad { "Tap" } else { "Type" };

    commands
        .spawn((
            OnMapsScreen,
            Arranged::new(move |layout| background(layout, has_pad)),
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    BackgroundColor(PANEL_COLOR),
                    Arranged::new(move |layout| panel_node(layout, has_pad)),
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
                        Text::new(format!(
                            "{how} a number to change it.\n\
                            The same number is the same map for everyone, so take one from a friend\n\
                            and beat their score.",
                        )),
                        TextLayout::justify(Justify::Center),
                        TextFont {
                            font_size: FontSize::Px(18.),
                            ..default()
                        },
                    ));
                });
            parent
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(20.),
                    ..default()
                })
                .with_children(|below| {
                    if has_pad {
                        spawn_number_pad(below);
                    }
                    let play = (PlayMapButton, AutoFocus);
                    spawn_button(below, play, BUTTON_SIZE, "Play this map");
                    spawn_button(below, MenuButtonAction::MainMenu, BUTTON_SIZE, "Back To Menu");
                });
        });
}

fn background(layout: &Layout, has_pad: bool) -> Node {
    // with the pad it's too high for a screen that is wide
    let (flex_direction, justify_content) = match has_pad && !layout.portrait {
        true => (FlexDirection::Row, JustifyContent::SpaceEvenly),
        false => (FlexDirection::Column, JustifyContent::Center),
    };
    Node {
        flex_direction,
        align_items: AlignItems::Center,
        justify_content,
        row_gap: Val::Px(20.),
        height: Val::Percent(100.),
        width: Val::Percent(100.),
        ..default()
    }
}

fn panel_node(layout: &Layout, has_pad: bool) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(12.),
        padding: UiRect::all(Val::Px(24.)),
        max_width: match layout.is_phone() || has_pad {
            true => Val::Px(440.),
            false => Val::Auto,
        },
        ..default()
    }
}

const PAD: [[Option<NumberKey>; 3]; 4] = {
    use NumberKey::*;
    [
        [Some(Digit('1')), Some(Digit('2')), Some(Digit('3'))],
        [Some(Digit('4')), Some(Digit('5')), Some(Digit('6'))],
        [Some(Digit('7')), Some(Digit('8')), Some(Digit('9'))],
        [None, Some(Digit('0')), Some(Delete)],
    ]
};

/// Its keys aren't buttons, so that the arrow keys pass them by.
fn spawn_number_pad(parent: &mut ChildSpawnerCommands<'_>) {
    let gap = Val::Px(8.);
    let key_node = || Node {
        width: Val::Px(90.),
        height: Val::Px(COMPACT_BUTTON_SIZE.y),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(Val::Px(10.)),
        ..default()
    };

    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: gap,
            ..default()
        })
        // touching it leaves the selected button selected
        .observe(|mut focus: On<AcquireFocus>| focus.propagate(false))
        .with_children(|pad| {
            for row in PAD {
                pad.spawn(Node {
                    column_gap: gap,
                    ..default()
                })
                .with_children(|line| {
                    for key in row {
                        let Some(key) = key else {
                            line.spawn(key_node());
                            continue;
                        };
                        let label = match key {
                            NumberKey::Digit(digit) => digit.to_string(),
                            NumberKey::Delete => "Del".to_string(),
                        };
                        line.spawn((key, BackgroundColor(NORMAL_BUTTON), key_node()))
                            .with_child((Text::new(label), Pickable::IGNORE));
                    }
                });
            }
        });
}

fn mark_touched_keys(
    touches: Res<HoverMap>,
    mut keys: Query<(Entity, &mut BackgroundColor), With<NumberKey>>,
) {
    for (key, mut color) in &mut keys {
        let touched = touches.values().any(|touch| touch.contains_key(&key));
        color.set_if_neq(BackgroundColor(match touched {
            true => SELECTED_BUTTON,
            false => NORMAL_BUTTON,
        }));
    }
}

fn type_number(
    mut keys: MessageReader<KeyboardInput>,
    number: Single<(&mut MapNumber, &mut Text)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let (mut number, mut text) = number.into_inner();
    for key in keys.read().filter(|key| key.state == ButtonState::Pressed) {
        let key = match &key.logical_key {
            Key::Character(typed) => match typed.parse() {
                Ok(digit) => NumberKey::Digit(digit),
                Err(_) => continue,
            },
            Key::Backspace => NumberKey::Delete,
            _ => continue,
        };
        change_number(&mut number, &mut text, key, &mut sfx);
    }
}

fn touch_number(
    press: On<PointerPress>,
    keys: Query<&NumberKey>,
    number: Single<(&mut MapNumber, &mut Text)>,
    mut sfx: MessageWriter<Sfx>,
) {
    if let Ok(key) = keys.get(press.entity) {
        let (mut number, mut text) = number.into_inner();
        change_number(&mut number, &mut text, *key, &mut sfx);
    }
}

fn change_number(
    number: &mut MapNumber,
    text: &mut Text,
    key: NumberKey,
    sfx: &mut MessageWriter<Sfx>,
) {
    match key {
        NumberKey::Digit(digit) if digit.is_ascii_digit() => {
            if number.replace {
                number.digits.clear();
            }
            if number.digits.len() < PLACEHOLDER.len() {
                number.digits.push(digit);
            }
        }
        NumberKey::Digit(_) => return,
        NumberKey::Delete => {
            number.digits.pop();
        }
    }
    number.replace = false;
    sfx.write(Sfx::Move);

    let missing = &PLACEHOLDER[number.digits.len()..];
    text.0 = format!("{}{missing}", number.digits);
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
