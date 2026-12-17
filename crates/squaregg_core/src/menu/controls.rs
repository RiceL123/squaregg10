//! Changing the keys and the gamepad buttons.

use bevy::{input_focus::AutoFocus, prelude::*, settings::SaveSettingsSync, ui_widgets::Activate};

use crate::{
    background::PANEL_COLOR,
    button::{
        button_list, button_size, spawn_back_button, spawn_button, spawn_row, RowValue, BUTTON_SIZE,
    },
    controls::{Action, Controls, Rebinding},
    layout::{Arranged, Layout},
};

use super::{title::title, MenuButtonAction, MenuState};

pub fn controls_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::Controls), setup)
        .add_systems(OnExit(MenuState::Controls), |mut commands: Commands| {
            commands.remove_resource::<Rebinding>()
        })
        .add_systems(Update, show_bindings.run_if(in_state(MenuState::Controls)))
        // after everything in Update has seen that the pressed key belongs to the rebinding
        .add_systems(PostUpdate, rebind.run_if(resource_exists::<Rebinding>))
        .add_observer(start_rebinding)
        .add_observer(reset_controls);
}

#[derive(Component)]
struct RebindButton(Action);

#[derive(Component)]
struct ResetButton;

/// On a phone on its side that leaves just enough for the longest ones.
const ROW_SIZE: Vec2 = Vec2::new(540., 48.);
const GAP: f32 = 8.;

fn setup(mut commands: Commands) {
    commands
        .spawn((
            DespawnOnExit(MenuState::Controls),
            Arranged::new(|layout| Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(if layout.is_phone() { 10. } else { 16. }),
                height: Val::Percent(100.),
                width: Val::Percent(100.),
                ..default()
            }),
        ))
        .with_children(|screen| {
            screen.spawn(title("Controls"));
            screen.spawn((
                Text::new("Pick one, then press its new key or gamepad button"),
                TextLayout::justify(Justify::Center),
                BackgroundColor(PANEL_COLOR),
                Arranged::new(|layout| Node {
                    padding: UiRect::axes(Val::Px(20.), Val::Px(6.)),
                    // in one line where that fits
                    width: Val::Px((layout.ui_size.x - 40.).min(660.)),
                    justify_content: JustifyContent::Center,
                    ..default()
                }),
            ));
            screen
                .spawn(button_list(Action::ALL.len(), GAP))
                .with_children(|list| {
                    for action in Action::ALL {
                        let size = |layout: &Layout| button_size(ROW_SIZE, layout);
                        // show_bindings fills in the value
                        let row = RebindButton(action);
                        match action == Action::ALL[0] {
                            true => spawn_row(list, (row, AutoFocus), size, action.label(), ""),
                            false => spawn_row(list, row, size, action.label(), ""),
                        }
                    }
                });
            screen.spawn(Arranged::new(below)).with_children(|below| {
                spawn_button(below, ResetButton, BUTTON_SIZE, "Reset controls");
                spawn_back_button(below, MenuButtonAction::Settings);
            });
        });
}

/// Beside each other if there is room for that, as there isn't much from top to bottom.
fn below(layout: &Layout) -> Node {
    Node {
        flex_direction: match layout.portrait {
            true => FlexDirection::Column,
            false => FlexDirection::Row,
        },
        row_gap: Val::Px(GAP),
        column_gap: Val::Px(16.),
        ..default()
    }
}

fn show_bindings(
    controls: Res<Controls>,
    rebinding: Option<Res<Rebinding>>,
    rows: Query<(&RebindButton, &Children)>,
    mut values: Query<&mut Text, With<RowValue>>,
) {
    for (RebindButton(action), children) in &rows {
        let binding = match &rebinding {
            Some(rebinding) if rebinding.0 == *action => "press a key or button...".to_string(),
            _ => controls.get(*action).label(),
        };
        for child in children {
            if let Ok(mut value) = values.get_mut(*child) {
                value.set_if_neq(Text(binding.clone()));
            }
        }
    }
}

fn start_rebinding(
    activate: On<Activate>,
    rows: Query<&RebindButton>,
    rebinding: Option<Res<Rebinding>>,
    mut commands: Commands,
) {
    if let Ok(RebindButton(action)) = rows.get(activate.entity) {
        // Binding Enter or Space also activates the row itself again, which must not restart it.
        if rebinding.is_none_or(|rebinding| rebinding.0 != *action) {
            commands.insert_resource(Rebinding(*action));
        }
    }
}

fn rebind(
    mut commands: Commands,
    rebinding: Res<Rebinding>,
    mut controls: ResMut<Controls>,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
) {
    // the press that started this is still going on
    if rebinding.is_changed() {
        return;
    }

    if let Some(key) = keys.get_just_pressed().next() {
        // Escape always leads back to the menu, so it only cancels here
        if *key != KeyCode::Escape {
            controls.bind_key(rebinding.0, *key);
        }
    } else if let Some(button) = gamepads
        .iter()
        .find_map(|pad| pad.get_just_pressed().next())
    {
        controls.bind_button(rebinding.0, *button);
    } else {
        return;
    }

    commands.remove_resource::<Rebinding>();
    commands.queue(SaveSettingsSync::IfChanged);
}

fn reset_controls(
    activate: On<Activate>,
    reset: Query<(), With<ResetButton>>,
    mut controls: ResMut<Controls>,
    mut commands: Commands,
) {
    if reset.contains(activate.entity) {
        *controls = Controls::default();
        commands.remove_resource::<Rebinding>();
        commands.queue(SaveSettingsSync::IfChanged);
    }
}
