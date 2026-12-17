//! What replays and puzzles have below the board: a line of text, and buttons with icons beside it.

use bevy::{
    picking::hover::{HoverMap, Hovered},
    prelude::*,
};

use crate::icons::{Icon, IconImages};

pub fn bar_plugin(app: &mut App) {
    app.add_systems(
        Update,
        mark_touched_keys.run_if(any_with_component::<BarKey>),
    )
    // after everything that changes what's on them
    .add_systems(PostUpdate, draw_keys.before(bevy::ui::UiSystems::Prepare));
}

/// Something to click or tap, and what's on it. These aren't buttons that can be selected, as the
/// keyboard and the gamepad play the round and have their own keys for them.
#[derive(Component, Clone, PartialEq, Debug)]
pub struct BarKey {
    pub icon: Icon,
    /// Beside the icon, if there is something to say.
    pub label: String,
    /// What it does and the key for that, for a mouse that is on it.
    pub tip: String,
}

#[derive(Component)]
struct KeyIcon;

#[derive(Component)]
struct KeyLabel;

#[derive(Component)]
struct KeyTip;

pub const FONT_SIZE: f32 = 20.;
pub const KEY_HEIGHT: f32 = 46.;
const ICON_SIZE: f32 = 24.;

// lighter than the buttons of the menu, as there is nothing but a plain background around them
const KEY_COLOR: Color = Color::srgb(0.29, 0.29, 0.32);
const TOUCHED_COLOR: Color = Color::srgb(0.4, 0.4, 0.44);
/// The edge is light at the top and dark at the bottom, so that they stand out like something to
/// press.
const EDGE: BorderColor = BorderColor {
    top: Color::srgb(0.47, 0.47, 0.51),
    right: Color::srgb(0.38, 0.38, 0.42),
    bottom: Color::srgb(0.09, 0.09, 0.1),
    left: Color::srgb(0.38, 0.38, 0.42),
};

/// The text and the keys are beside each other if there is room for that.
pub fn bar() -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(4.),
            width: Val::Percent(100.),
            padding: UiRect::horizontal(Val::Px(6.)),
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            column_gap: Val::Px(12.),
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
        column_gap: Val::Px(8.),
        ..default()
    }
}

pub fn spawn_key(
    bar: &mut ChildSpawnerCommands<'_>,
    action: impl Component,
    key: BarKey,
    height: f32,
) {
    bar.spawn((
        action,
        key,
        Hovered::default(),
        BackgroundColor(KEY_COLOR),
        EDGE,
        Node {
            height: Val::Px(height),
            min_width: Val::Px(56.),
            padding: UiRect::horizontal(Val::Px(12.)),
            border: UiRect {
                bottom: Val::Px(5.),
                ..UiRect::all(Val::Px(2.))
            },
            column_gap: Val::Px(8.),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(Val::Px(10.)),
            ..default()
        },
    ))
    .with_children(|key| {
        key.spawn((
            KeyIcon,
            ImageNode::default(),
            Pickable::IGNORE,
            Node {
                width: Val::Px(ICON_SIZE),
                height: Val::Px(ICON_SIZE),
                ..default()
            },
        ));
        key.spawn((
            KeyLabel,
            Text::default(),
            TextFont::from_font_size(FONT_SIZE),
            TextLayout::no_wrap(),
            Pickable::IGNORE,
            Node::default(),
        ));
        key.spawn((
            KeyTip,
            Text::default(),
            TextFont::from_font_size(16.),
            TextLayout::no_wrap(),
            BackgroundColor(Color::srgb(0.08, 0.08, 0.09)),
            Pickable::IGNORE,
            // in the middle above the key
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(50.),
                bottom: Val::Percent(100.),
                margin: UiRect::bottom(Val::Px(10.)),
                padding: UiRect::axes(Val::Px(10.), Val::Px(5.)),
                border_radius: BorderRadius::all(Val::Px(6.)),
                ..default()
            },
            UiTransform::from_translation(Val2::percent(-50., 0.)),
        ));
    });
}

fn shown_if(condition: bool) -> Display {
    match condition {
        true => Display::Flex,
        false => Display::None,
    }
}

fn draw_keys(
    images: Res<IconImages>,
    keys: Query<(&BarKey, &Children), Changed<BarKey>>,
    mut icons: Query<&mut ImageNode, With<KeyIcon>>,
    mut labels: Query<(&mut Text, &mut Node), With<KeyLabel>>,
    mut tips: Query<&mut Text, (With<KeyTip>, Without<KeyLabel>)>,
) {
    for (key, children) in &keys {
        for child in children {
            if let Ok(mut icon) = icons.get_mut(*child) {
                icon.image = images.get(key.icon);
            } else if let Ok((mut text, mut node)) = labels.get_mut(*child) {
                node.display = shown_if(!key.label.is_empty());
                text.set_if_neq(Text::new(&key.label));
            } else if let Ok(mut text) = tips.get_mut(*child) {
                text.set_if_neq(Text::new(&key.tip));
            }
        }
    }
}

fn mark_touched_keys(
    touches: Res<HoverMap>,
    mut keys: Query<(Entity, &Hovered, &Children, &mut BackgroundColor), With<BarKey>>,
    mut tips: Query<&mut Node, With<KeyTip>>,
) {
    for (key, hovered, children, mut color) in &mut keys {
        let touched = touches.values().any(|touch| touch.contains_key(&key));
        color.set_if_neq(BackgroundColor(match touched {
            true => TOUCHED_COLOR,
            false => KEY_COLOR,
        }));
        // a finger would be on top of it
        let display = shown_if(hovered.get());
        for child in children {
            if let Ok(mut tip) = tips.get_mut(*child) {
                if tip.display != display {
                    tip.display = display;
                }
            }
        }
    }
}
