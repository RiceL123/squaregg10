//! The buttons used on every screen. Bevy's input focus is the selection: hovering, the arrow keys
//! and the d-pad move it, the button widget itself handles clicks, Enter and Space, and the
//! selected button gets an egg on each side.

use bevy::{
    input_focus::{AutoFocus, FocusCause, InputFocus},
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, ActivateOnPress, Button},
};

use crate::{controls::Rebinding, eggs::EggImages, sfx::Sfx};

pub fn button_plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            // while a control is being changed, every key and button belongs to that
            (select_hovered, select_with_keys)
                .chain()
                .run_if(not(resource_exists::<Rebinding>)),
            mark_selected,
            bob_eggs,
        )
            .chain(),
    )
    .add_observer(|_: On<Activate>, mut sfx: MessageWriter<Sfx>| {
        sfx.write(Sfx::Select);
    });
}

const NORMAL_BUTTON: Color = Color::srgb(0.15, 0.15, 0.15);
const SELECTED_BUTTON: Color = Color::srgb(0.25, 0.25, 0.25);

const EGG_SIZE: f32 = 80.;
/// Between an egg and the inside of the button's border.
const EGG_GAP: f32 = 65.;

pub const BUTTON_SIZE: Vec2 = Vec2::new(300., 80.);
/// For the screens with many buttons.
pub const COMPACT_BUTTON_SIZE: Vec2 = Vec2::new(300., 62.);

/// An egg beside the selected button, on the left (-1) or the right (1).
#[derive(Component)]
struct SideEgg(f32);

/// `action` is what tells the buttons apart when one is activated. Add `AutoFocus` to it to make
/// the button the one that starts out selected.
pub fn spawn_button(
    parent: &mut ChildSpawnerCommands<'_>,
    action: impl Bundle,
    size: Vec2,
    text: impl Into<String>,
) {
    parent
        .spawn((
            action,
            Button,
            ActivateOnPress,
            Hovered::default(),
            Node {
                width: Val::Px(size.x),
                height: Val::Px(size.y),
                border: UiRect::all(Val::Px(5.)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(10.)),
                ..default()
            },
            BackgroundColor(NORMAL_BUTTON),
            BorderColor::all(Color::BLACK),
        ))
        .with_child(Text::new(text));
}

fn select_hovered(
    buttons: Query<(Entity, &Hovered), (Changed<Hovered>, With<Button>)>,
    mut focus: ResMut<InputFocus>,
    mut sfx: MessageWriter<Sfx>,
) {
    for (button, hovered) in &buttons {
        if hovered.get() && focus.get() != Some(button) {
            focus.set(button, FocusCause::Navigated);
            sfx.write(Sfx::Move);
        }
    }
}

fn select_with_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    first: Query<Entity, (With<Button>, With<AutoFocus>)>,
    buttons: Query<&ChildOf, With<Button>>,
    children: Query<&Children>,
    mut focus: ResMut<InputFocus>,
    mut sfx: MessageWriter<Sfx>,
) {
    let pressed = |button| gamepads.iter().any(|pad| pad.just_pressed(button));
    let up =
        keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) || pressed(GamepadButton::DPadUp);
    let down = keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS])
        || pressed(GamepadButton::DPadDown);

    let Some(selected) = focus.get().filter(|entity| buttons.contains(*entity)) else {
        // clicking beside the buttons takes the focus away from them
        if let (true, Some(first)) = (up || down, first.iter().next()) {
            focus.set(first, FocusCause::Navigated);
            sfx.write(Sfx::Move);
        }
        return;
    };

    if pressed(GamepadButton::South) {
        commands.trigger(Activate { entity: selected });
        return;
    }
    if up == down {
        return;
    }

    let Ok(siblings) = buttons
        .get(selected)
        .and_then(|child_of| children.get(child_of.parent()))
    else {
        return;
    };

    let column: Vec<Entity> = siblings.iter().filter(|e| buttons.contains(*e)).collect();
    if let Some(index) = column.iter().position(|e| *e == selected) {
        let step = if down { 1 } else { column.len() - 1 };
        let next = column[(index + step) % column.len()];
        if next != selected {
            focus.set(next, FocusCause::Navigated);
            sfx.write(Sfx::Move);
        }
    }
}

fn mark_selected(
    mut commands: Commands,
    focus: Res<InputFocus>,
    images: Option<Res<EggImages>>,
    mut buttons: Query<(Entity, &mut BackgroundColor), With<Button>>,
    eggs: Query<Entity, With<SideEgg>>,
) {
    // the first menu is already there before the eggs have loaded
    let Some(images) = images else { return };
    if !focus.is_changed() && !images.is_added() {
        return;
    }

    for egg in &eggs {
        commands.entity(egg).despawn();
    }

    for (button, mut color) in &mut buttons {
        if focus.get() != Some(button) {
            color.set_if_neq(BackgroundColor(NORMAL_BUTTON));
            continue;
        }

        color.set_if_neq(BackgroundColor(SELECTED_BUTTON));
        commands.entity(button).with_children(|parent| {
            for side in [-1., 1.] {
                // just outside the button, halfway down
                let mut node = Node {
                    position_type: PositionType::Absolute,
                    top: Val::Percent(50.),
                    margin: UiRect {
                        top: Val::Px(-EGG_SIZE / 2.),
                        ..UiRect::horizontal(Val::Px(EGG_GAP))
                    },
                    width: Val::Px(EGG_SIZE),
                    height: Val::Px(EGG_SIZE),
                    ..default()
                };
                if side < 0. {
                    node.right = Val::Percent(100.);
                } else {
                    node.left = Val::Percent(100.);
                }

                parent.spawn((
                    SideEgg(side),
                    ImageNode::new(images.egg.clone()),
                    Pickable::IGNORE,
                    node,
                ));
            }
        });
    }
}

fn bob_eggs(time: Res<Time>, mut eggs: Query<(&mut UiTransform, &SideEgg)>) {
    let offset = 15. * f32::sin(time.elapsed_secs() * 4.);
    for (mut transform, SideEgg(side)) in &mut eggs {
        transform.translation = Val2::px(side * offset, 0.);
    }
}
