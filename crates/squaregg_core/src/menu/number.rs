//! The screens on which a number of six digits is chosen: with the keyboard, or with a number pad on
//! a touchscreen.

use bevy::{
    input::{
        keyboard::{Key, KeyboardInput},
        ButtonState,
    },
    input_focus::AcquireFocus,
    picking::{events::PointerPress, hover::HoverMap},
    prelude::*,
};

use crate::{
    background::PANEL_COLOR,
    button::{BUTTON_SIZE, NORMAL_BUTTON, SELECTED_BUTTON},
    layout::{Arranged, Layout},
    sfx::Sfx,
};

pub fn number_plugin(app: &mut App) {
    app.add_systems(Update, (type_number, mark_touched_keys))
        .add_observer(touch_number);
}

#[derive(Component)]
pub struct Number {
    digits: String,
    /// The number that was already there makes way for the first digit.
    replace: bool,
}

impl Number {
    pub fn get(&self) -> Option<u32> {
        self.digits.parse().ok()
    }
}

/// What a number is changed with. On a touchscreen there is a pad of these.
#[derive(Component, Clone, Copy)]
enum NumberKey {
    Digit(char),
    Delete,
}

const PLACEHOLDER: &str = "------";

/// `explanation` goes below the number, and `buttons` spawns what there is to do with it.
pub fn spawn_number_screen(
    commands: &mut Commands,
    screen: impl Component,
    has_pad: bool,
    (title, number): (&str, u32),
    explanation: String,
    buttons: impl FnOnce(&mut ChildSpawnerCommands<'_>),
) {
    let digits = format!("{number:06}");
    commands
        .spawn((
            screen,
            Arranged::new(move |layout| background(layout, has_pad)),
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    BackgroundColor(PANEL_COLOR),
                    Arranged::new(move |layout| panel_node(layout, has_pad)),
                ))
                .with_children(|panel| {
                    panel.spawn(Text::new(title));
                    panel.spawn((
                        Text::new(digits.clone()),
                        Number {
                            digits,
                            replace: true,
                        },
                        TextFont {
                            font_size: FontSize::Px(72.),
                            ..default()
                        },
                    ));
                    panel.spawn((
                        Text::new(explanation),
                        TextLayout::justify(Justify::Center),
                        TextFont {
                            font_size: FontSize::Px(18.),
                            ..default()
                        },
                    ));
                });
            parent
                .spawn(Arranged::new(|layout| Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(gap(layout)),
                    ..default()
                }))
                .with_children(|below| {
                    if has_pad {
                        spawn_number_pad(below);
                    }
                    buttons(below);
                });
        });
}

/// The smallest phones have just enough room for the pad and everything else.
fn gap(layout: &Layout) -> f32 {
    if layout.is_phone() {
        12.
    } else {
        20.
    }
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
        row_gap: Val::Px(gap(layout)),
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
        height: Val::Px(BUTTON_SIZE.y),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(Val::Px(10.)),
        border: UiRect::all(Val::Px(5.)),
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
                        line.spawn((
                            key,
                            BackgroundColor(NORMAL_BUTTON),
                            BorderColor::all(Color::BLACK),
                            key_node(),
                        ))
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
    number: Single<(&mut Number, &mut Text)>,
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
    number: Single<(&mut Number, &mut Text)>,
    mut sfx: MessageWriter<Sfx>,
) {
    if let Ok(key) = keys.get(press.entity) {
        let (mut number, mut text) = number.into_inner();
        change_number(&mut number, &mut text, *key, &mut sfx);
    }
}

fn change_number(
    number: &mut Number,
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
