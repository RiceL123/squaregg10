use std::time::Duration;

use bevy::{
    clipboard::Clipboard,
    input_focus::AutoFocus,
    prelude::*,
    ui_widgets::{Activate, ActivateOnPress},
};

use crate::{
    button::{spawn_button, COMPACT_BUTTON_SIZE as SIZE},
    despawn_screen,
    layout::{Arranged, Layout, Touchscreen},
    route::Route,
    SystemState,
};

use super::{
    coop::{Connection, Status},
    replay::{Playback, Recording},
    session::{map_name, random_map, Mode, Session},
    team_stats::{spawn_team_stats, TeamStats},
    GameState, InternalGameState,
};

pub fn finished_plugin(app: &mut App) {
    app.add_systems(
        OnEnter(GameState::Finished),
        (
            game_finished_setup,
            share_when_lifted.run_if(|touchscreen: Res<Touchscreen>| touchscreen.0),
        )
            .chain(),
    )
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
    session: Res<Session>,
    team: Res<TeamStats>,
    playback: Res<Playback>,
) {
    let was_bot = session.mode == Mode::Replay && playback.is_all_bots();
    let (verdict, retry_text) = match was_bot {
        true => ("That was the bot. Can you beat it?", "Play this map"),
        false => ("good job?? or bad job nice", "Retry"),
    };
    let shown_at = time.elapsed();
    commands
        .spawn((OnFinished { shown_at }, background(!team.is_empty())))
        .with_children(|parent| {
            parent.spawn(column()).with_children(|texts| {
                let score = Text::new(format!("Score: {}", internal_game_state.0.score));
                if team.is_team() {
                    // smaller, as the stats need room. The map is at the top, too.
                    texts.spawn((score, TextFont::from_font_size(48.)));
                    spawn_team_stats(texts, &team);
                    return;
                }
                texts.spawn((score, TextFont::from_font_size(64.)));
                let map = map_name(session.round.map);
                texts.spawn((
                    Text::new(format!("{verdict}\nMap {map}")),
                    TextLayout::justify(Justify::Center),
                ));
                if !team.is_empty() {
                    spawn_team_stats(texts, &team);
                }
            });
            parent.spawn(column()).with_children(|buttons| {
                let retry = (ReultsButtonAction::Retry, AutoFocus);
                spawn_button(buttons, retry, SIZE, retry_text);
                for (action, text) in [
                    (ReultsButtonAction::NewMap, "New map"),
                    (ReultsButtonAction::Replay, "Watch replay"),
                    (ReultsButtonAction::Share, "Share"),
                    (ReultsButtonAction::Menu, "Menu"),
                ] {
                    spawn_button(buttons, action, SIZE, text);
                }
            });
        });
}

/// A phone's browser doesn't let the page copy anything yet when a finger has only just come down.
fn share_when_lifted(mut commands: Commands, buttons: Query<(Entity, &ReultsButtonAction)>) {
    for (button, action) in &buttons {
        if matches!(action, ReultsButtonAction::Share) {
            commands.entity(button).remove::<ActivateOnPress>();
        }
    }
}

const GAP: f32 = 14.;

fn column() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(GAP),
        ..default()
    }
}

fn background(has_stats: bool) -> (Arranged, ZIndex, BackgroundColor) {
    (
        Arranged::new(move |layout: &Layout| {
            // the buttons are beside the score where they wouldn't fit below it
            let beside = layout.is_low() || (has_stats && !layout.portrait);
            let (flex_direction, justify_content) = match beside {
                true => (FlexDirection::Row, JustifyContent::SpaceEvenly),
                false => (FlexDirection::Column, JustifyContent::Center),
            };
            Node {
                display: Display::Flex,
                flex_direction,
                align_items: AlignItems::Center,
                justify_content,
                row_gap: Val::Px(GAP),
                height: Val::Percent(100.),
                width: Val::Percent(100.),
                ..default()
            }
        }),
        ZIndex(50),
        BackgroundColor(Color::srgba(0., 0.2, 0.2, 0.2)),
    )
}

// All actions that can be triggered from a button click
#[derive(Component)]
enum ReultsButtonAction {
    /// The same map again.
    Retry,
    NewMap,
    Replay,
    Share,
    Menu,
}

fn results_action(
    activate: On<Activate>,
    actions: Query<(&ReultsButtonAction, &Children)>,
    screen: Single<&OnFinished>,
    time: Res<Time>,
    internal_game_state: Res<InternalGameState>,
    recording: Res<Recording>,
    mut playback: ResMut<Playback>,
    mut session: ResMut<Session>,
    coop_status: Res<Status>,
    mut coop: NonSendMut<Connection>,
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
        ReultsButtonAction::Retry | ReultsButtonAction::NewMap => {
            let map = match action {
                ReultsButtonAction::Retry => session.round.map,
                _ => random_map(),
            };
            if *coop_status == Status::Joined {
                // the round begins for everyone once the server says so
                coop.start(Some(map));
            } else {
                *session = Session::solo(map);
                game_state.set(GameState::Starting);
            }
        }
        ReultsButtonAction::Replay => {
            // after a replay that's the same one again, and otherwise the round that just ended
            match session.mode {
                Mode::Replay => playback.watch_again(&mut session),
                _ => playback.watch(recording.clone(), &mut session),
            }
            game_state.set(GameState::Starting);
        }
        ReultsButtonAction::Share => {
            let score = internal_game_state.0.score;
            let map = map_name(session.round.map);
            let path = Route::Maps(Some(session.round.map)).path();
            let (who, whom) = match session.mode {
                Mode::Replay if playback.is_all_bots() => ("The bot", "it"),
                Mode::Replay if playback.is_bots() => ("The bot and I", "us"),
                _ => ("I", "me"),
            };
            let copied = clipboard.set_text(format!(
                "{who} scored {score} on map {map} in Squaregg! Beat {whom}: {WEBSITE}{path}"
            ));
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
