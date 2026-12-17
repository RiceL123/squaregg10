use std::time::Duration;

use bevy::{clipboard::Clipboard, input_focus::AutoFocus, prelude::*, ui_widgets::Activate};

use crate::{
    button::{spawn_button, BUTTON_SIZE},
    despawn_screen, SystemState,
};

use super::{GameState, InternalGameState};

pub fn finished_plugin(app: &mut App) {
    app.add_systems(OnEnter(GameState::Finished), game_finished_setup)
        .add_systems(OnExit(GameState::Finished), despawn_screen::<OnFinished>)
        .add_observer(results_action);
}

// recurisvely despawn onFinished elements on exit
#[derive(Component)]
struct OnFinished {
    shown_at: Duration,
}

/// Right after the time is up, a click was still meant for the board.
const IGNORE_CLICKS: Duration = Duration::from_millis(600);

const WEBSITE: &str = "https://ricel123.github.io/squaregg10/";

fn game_finished_setup(
    mut commands: Commands,
    time: Res<Time>,
    internal_game_state: Res<InternalGameState>,
) {
    let shown_at = time.elapsed();
    commands
        .spawn((OnFinished { shown_at }, background()))
        .with_children(|parent| {
            parent.spawn((
                Text::new(format!("Score: {}", internal_game_state.0.score)),
                TextFont {
                    font_size: FontSize::Px(64.),
                    ..default()
                },
            ));
            parent.spawn(Text::new("good job?? or bad job nice"));
            let retry = (ReultsButtonAction::Play, AutoFocus);
            spawn_button(parent, retry, BUTTON_SIZE, "Retry");
            spawn_button(parent, ReultsButtonAction::Menu, BUTTON_SIZE, "Menu");
            spawn_button(parent, ReultsButtonAction::Share, BUTTON_SIZE, "Share");
        });
}

fn background() -> (Node, ZIndex, BackgroundColor) {
    (
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(20.),
            height: Val::Percent(100.),
            width: Val::Percent(100.),
            ..default()
        },
        ZIndex(50),
        BackgroundColor(Color::srgba(0.05, 0.12, 0.12, 0.7)),
    )
}

// All actions that can be triggered from a button click
#[derive(Component)]
enum ReultsButtonAction {
    Play,
    Menu,
    Share,
}

fn results_action(
    activate: On<Activate>,
    actions: Query<(&ReultsButtonAction, &Children)>,
    screen: Single<&OnFinished>,
    time: Res<Time>,
    internal_game_state: Res<InternalGameState>,
    mut clipboard: ResMut<Clipboard>,
    mut texts: Query<&mut Text>,
    mut game_state: ResMut<NextState<GameState>>,
    mut system_state: ResMut<NextState<SystemState>>,
) {
    let Ok((action, children)) = actions.get(activate.entity) else {
        return;
    };
    if time.elapsed() - screen.shown_at < IGNORE_CLICKS {
        return;
    }

    match action {
        ReultsButtonAction::Menu => {
            system_state.set(SystemState::Menu);
        }
        ReultsButtonAction::Play => {
            game_state.set(GameState::Starting);
        }
        ReultsButtonAction::Share => {
            let score = internal_game_state.0.score;
            let copied = clipboard.set_text(format!("I scored {score} in Squaregg! {WEBSITE}"));
            let mut texts = texts.iter_many_mut(children);
            if let Some(Ok(mut text)) = texts.fetch_next() {
                text.0 = if copied.is_ok() {
                    "Copied!"
                } else {
                    "Couldn't copy"
                }
                .to_string();
            }
        }
    }
}
