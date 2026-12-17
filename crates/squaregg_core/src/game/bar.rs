//! What replays and puzzles have below the board: a line of text, and keys to click or tap beside it.

use bevy::{picking::hover::HoverMap, prelude::*};

use crate::button::{NORMAL_BUTTON, SELECTED_BUTTON};

pub fn bar_plugin(app: &mut App) {
    app.add_systems(
        Update,
        mark_touched_keys.run_if(any_with_component::<BarKey>),
    );
}

/// Something to click or tap. These aren't buttons that can be selected, as the keyboard and the
/// gamepad play the round and have their own keys for them.
#[derive(Component)]
pub struct BarKey;

pub const FONT_SIZE: f32 = 20.;
pub const KEY_HEIGHT: f32 = 44.;

/// The text and the keys are beside each other if there is room for that.
pub fn bar() -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(2.),
            width: Val::Percent(100.),
            padding: UiRect::horizontal(Val::Px(12.)),
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            column_gap: Val::Px(20.),
            row_gap: Val::Px(6.),
            ..default()
        },
        // behind the menu that can be opened on top of the round
        GlobalZIndex(-2),
    )
}

pub fn bar_text() -> impl Bundle {
    (
        Text::default(),
        TextFont::from_font_size(FONT_SIZE),
        TextLayout::justify(Justify::Center),
    )
}

/// The keys have a node of their own, so that they stay together when there isn't room beside the
/// text.
pub fn bar_keys() -> Node {
    Node {
        column_gap: Val::Px(12.),
        ..default()
    }
}

pub fn spawn_key(
    bar: &mut ChildSpawnerCommands<'_>,
    key: impl Component,
    label: &str,
    height: f32,
) {
    bar.spawn((
        key,
        BarKey,
        BackgroundColor(NORMAL_BUTTON),
        BorderColor::all(Color::BLACK),
        Node {
            height: Val::Px(height),
            padding: UiRect::horizontal(Val::Px(16.)),
            border: UiRect::all(Val::Px(4.)),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(Val::Px(10.)),
            ..default()
        },
    ))
    .with_child((
        Text::new(label),
        TextFont::from_font_size(FONT_SIZE),
        Pickable::IGNORE,
    ));
}

fn mark_touched_keys(
    touches: Res<HoverMap>,
    mut keys: Query<(Entity, &mut BackgroundColor), With<BarKey>>,
) {
    for (key, mut color) in &mut keys {
        let touched = touches.values().any(|touch| touch.contains_key(&key));
        color.set_if_neq(BackgroundColor(match touched {
            true => SELECTED_BUTTON,
            false => NORMAL_BUTTON,
        }));
    }
}
