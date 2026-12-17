use bevy::{input_focus::AutoFocus, prelude::*, settings::SaveSettingsSync, ui_widgets::Activate};

use crate::{
    background::PANEL_COLOR,
    button::{button_list, spawn_button, BUTTON_SIZE},
    controls::{Action, Controls, Rebinding},
    despawn_screen,
};

use super::{MenuButtonAction, MenuState};

pub fn settings_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::Settings), settings_setup)
        .add_systems(
            OnExit(MenuState::Settings),
            (
                despawn_screen::<OnSettingsMenuScreen>,
                |mut commands: Commands| commands.remove_resource::<Rebinding>(),
            ),
        )
        .add_systems(Update, show_bindings.run_if(in_state(MenuState::Settings)))
        // after everything in Update has seen that the pressed key belongs to the rebinding
        .add_systems(PostUpdate, rebind.run_if(resource_exists::<Rebinding>))
        .add_observer(start_rebinding)
        .add_observer(reset_controls)
        .insert_resource(GameConfig::default());
}

#[derive(Component)]
struct OnSettingsMenuScreen;

#[derive(Component)]
struct RebindButton(Action);

#[derive(Component)]
struct ResetButton;

#[derive(Resource, Debug)]
pub struct GameConfig {
    pub tile_size: f32,
    pub tile_gap: f32,
    pub tile_text_color: Color,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            tile_size: 40.,
            tile_gap: 5.,
            tile_text_color: Color::hsl(0., 0., 0.1),
        }
    }
}

const ROW_SIZE: Vec2 = Vec2::new(620., 48.);
const GAP: f32 = 10.;

fn settings_setup(mut commands: Commands) {
    commands
        .spawn((OnSettingsMenuScreen, background()))
        .with_children(|parent| {
            let back = (MenuButtonAction::MainMenu, AutoFocus);
            spawn_button(parent, back, BUTTON_SIZE, "Back To Menu");
            parent.spawn((
                Text::new("Pick a control, then press the new key or gamepad button for it"),
                TextLayout::justify(Justify::Center),
                BackgroundColor(PANEL_COLOR),
                Node {
                    padding: UiRect::axes(Val::Px(20.), Val::Px(10.)),
                    ..default()
                },
            ));
            parent
                .spawn(button_list(Action::ALL.len() + 1, GAP))
                .with_children(|list| {
                    for action in Action::ALL {
                        // show_bindings fills in the text
                        spawn_button(list, RebindButton(action), ROW_SIZE, "");
                    }
                    spawn_button(list, ResetButton, ROW_SIZE, "Reset controls");
                });
        });
}

fn background() -> Node {
    Node {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: Val::Px(GAP),
        padding: UiRect::horizontal(Val::Px(20.)),
        height: Val::Percent(100.),
        width: Val::Percent(100.),
        ..default()
    }
}

fn show_bindings(
    controls: Res<Controls>,
    rebinding: Option<Res<Rebinding>>,
    rows: Query<(&RebindButton, &Children)>,
    mut texts: Query<&mut Text>,
) {
    for (RebindButton(action), children) in &rows {
        let binding = match &rebinding {
            Some(rebinding) if rebinding.0 == *action => "press a key or button...".to_string(),
            _ => controls.get(*action).label(),
        };
        let mut texts = texts.iter_many_mut(children);
        if let Some(Ok(mut text)) = texts.fetch_next() {
            text.set_if_neq(Text(format!("{}: {binding}", action.label())));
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
