use std::time::Duration;

use bevy::{
    clipboard::Clipboard,
    input_focus::AutoFocus,
    prelude::*,
    ui_widgets::{Activate, ActivateOnPress},
};

use crate::{
    button::{spawn_button, GoesBack, BUTTON_SIZE as SIZE},
    layout::{Arranged, Layout, Touchscreen},
    menu::{puzzles::puzzle_list, MenuState},
    route::{OpenRoute, Route},
    SystemState,
};

use super::{
    puzzle::{effort::Effort, puzzle_name, Attempt, SolvedPuzzles},
    replay::{LeaveReplay, OpenedFrom, Playback, Recording},
    session::{map_name, random_map, Mode, Session},
    squaregg::PuzzleId,
    team_stats::{spawn_team_stats, TeamStats},
    versus::{Connection, Status},
    GameState, InternalGameState,
};

pub fn finished_plugin(app: &mut App) {
    app.add_computed_state::<ResultsShown>()
        .add_systems(
            OnEnter(ResultsShown),
            (
                game_finished_setup,
                share_when_lifted.run_if(|touchscreen: Res<Touchscreen>| touchscreen.0),
            )
                .chain(),
        )
        .add_observer(results_action);
}

/// The round is over, and there is no menu on top of it. The results make room for that, and come back
/// afterwards.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct ResultsShown;

impl ComputedStates for ResultsShown {
    type SourceStates = (GameState, MenuState);

    fn compute(states: (GameState, MenuState)) -> Option<Self> {
        (states == (GameState::Finished, MenuState::Disabled)).then_some(Self)
    }
}

#[derive(Component)]
#[require(DespawnOnExit::<ResultsShown>(ResultsShown))]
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
    attempt: Res<Attempt>,
    solved: Res<SolvedPuzzles>,
) {
    let score = internal_game_state.0.score;
    let map = map_name(session.round.map);
    let is_replay = matches!(session.mode, Mode::Replay(_));
    let bot = playback.only_bot().filter(|_| is_replay);
    let way_back = playback.way_back(true).filter(|_| is_replay);
    let solve = solve(&session, &attempt, &playback);
    let (title, verdict) = match solve {
        Some((id, effort)) => {
            let (name, puzzle) = (puzzle_name(id), id.puzzle());
            let (difficulty, goal) = (puzzle.difficulty.name(), puzzle.goal);
            let summary = effort.summary(solved.best_time(id));
            (
                "Solved!".to_string(),
                format!("{name}, {difficulty}\n{score} points, {goal} needed\n{summary}"),
            )
        }
        None => {
            let verdict = match bot {
                Some(bot) => format!("That was {}. Can you beat it?", bot.name),
                None => "good job?? or bad job nice".to_string(),
            };
            (format!("Score: {score}"), format!("{verdict}\nMap {map}"))
        }
    };
    let buttons: Vec<_> = match solve {
        Some((id, _)) => {
            let again = [
                (ReultsButtonAction::Replay, "Watch replay"),
                (ReultsButtonAction::PlayPuzzle(id), "Play again"),
            ];
            // a phone has no room for another one, and the way to the menu is also at the top
            let others = [
                match way_back {
                    Some(text) => (ReultsButtonAction::LeaveReplay, text),
                    None => (ReultsButtonAction::AllPuzzles(id), "All puzzles"),
                },
                (ReultsButtonAction::Share, "Share"),
            ];
            let next = solved.next_after(id);
            let next_text = match next {
                PuzzleId::Random(_) => "Random puzzle",
                _ => "Next puzzle",
            };
            // after a replay from the menu it isn't about going on with the next one
            let goes_on = !is_replay || playback.is_from_results();
            let next = goes_on.then_some((ReultsButtonAction::PlayPuzzle(next), next_text));
            next.into_iter().chain(again).chain(others).collect()
        }
        None => vec![
            (
                ReultsButtonAction::Retry,
                if bot.is_some() {
                    "Play this map"
                } else {
                    "Retry"
                },
            ),
            (ReultsButtonAction::NewMap, "New map"),
            (ReultsButtonAction::Replay, "Watch replay"),
            (ReultsButtonAction::Share, "Share"),
            match way_back {
                Some(text) => (ReultsButtonAction::LeaveReplay, text),
                None => (ReultsButtonAction::Menu, "Menu"),
            },
        ],
    };

    let shown_at = time.elapsed();
    commands
        .spawn((OnFinished { shown_at }, background(!team.is_empty())))
        .with_children(|parent| {
            parent.spawn(column()).with_children(|texts| {
                if team.is_team() {
                    // smaller, as the stats need room. The map is at the top, too.
                    texts.spawn((Text::new(team.winner()), TextFont::from_font_size(48.)));
                    spawn_team_stats(texts, &team);
                    return;
                }
                texts.spawn((Text::new(title), TextFont::from_font_size(64.)));
                texts.spawn((Text::new(verdict), TextLayout::justify(Justify::Center)));
                if !team.is_empty() {
                    spawn_team_stats(texts, &team);
                }
            });
            parent.spawn(column()).with_children(|list| {
                for (index, (action, text)) in buttons.into_iter().enumerate() {
                    match action {
                        _ if index == 0 => spawn_button(list, (action, AutoFocus), SIZE, text),
                        ReultsButtonAction::LeaveReplay
                        | ReultsButtonAction::AllPuzzles(_)
                        | ReultsButtonAction::Menu => {
                            spawn_button(list, (action, GoesBack), SIZE, text)
                        }
                        _ => spawn_button(list, action, SIZE, text),
                    }
                }
            });
        });
}

/// The puzzle that was solved just now or in the replay, and what that took.
fn solve<'a>(
    session: &Session,
    attempt: &'a Attempt,
    playback: &'a Playback,
) -> Option<(PuzzleId, &'a Effort)> {
    match session.mode {
        Mode::Puzzle(id) => Some((id, &attempt.effort)),
        Mode::Replay(Some(_)) => playback.puzzle(),
        _ => None,
    }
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
    /// The same puzzle again, or another one.
    PlayPuzzle(PuzzleId),
    /// Back to where this one was chosen.
    AllPuzzles(PuzzleId),
    Replay,
    /// Back to where that was opened.
    LeaveReplay,
    Share,
    Menu,
}

fn results_action(
    activate: On<Activate>,
    mut commands: Commands,
    actions: Query<(&ReultsButtonAction, &Children)>,
    screen: Single<&OnFinished>,
    time: Res<Time>,
    internal_game_state: Res<InternalGameState>,
    recording: Res<Recording>,
    attempt: Res<Attempt>,
    mut playback: ResMut<Playback>,
    mut session: ResMut<Session>,
    (versus_status, team): (Res<Status>, Res<TeamStats>),
    mut versus: NonSendMut<Connection>,
    mut clipboard: ResMut<Clipboard>,
    mut texts: Query<&mut Text>,
    mut open: ResMut<OpenRoute>,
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
        ReultsButtonAction::AllPuzzles(id) => {
            open.0 = Some(puzzle_list(*id));
            system_state.set(SystemState::Menu);
        }
        ReultsButtonAction::PlayPuzzle(id) => {
            *session = Session::puzzle(*id);
            game_state.set(GameState::Starting);
        }
        ReultsButtonAction::Retry | ReultsButtonAction::NewMap => {
            let map = match action {
                ReultsButtonAction::Retry => session.round.map,
                _ => random_map(),
            };
            if *versus_status == Status::Joined {
                // the round begins for everyone once the server says so
                versus.start(Some(map));
            } else {
                *session = Session::solo(map);
                game_state.set(GameState::Starting);
            }
        }
        ReultsButtonAction::Replay => {
            // after a replay that's the same one again, and otherwise the round that just ended
            match session.mode {
                Mode::Replay(_) => playback.watch_again(&mut session),
                _ => playback.watch(recording.clone(), OpenedFrom::Results, &mut session),
            }
            game_state.set(GameState::Starting);
        }
        ReultsButtonAction::LeaveReplay => commands.trigger(LeaveReplay),
        ReultsButtonAction::Share => {
            let score = match session.mode {
                // the points of the others are theirs
                Mode::Versus => team.own_points(),
                _ => internal_game_state.0.score,
            };
            let text = match solve(&session, &attempt, &playback) {
                Some((id, effort)) => {
                    let (name, path) = (puzzle_name(id), Route::Puzzle(id).path());
                    let difficulty = id.puzzle().difficulty.name();
                    let time = effort.time_and_help();
                    format!(
                        "I solved a Squaregg puzzle in {time}! {name}, {difficulty}. Can you? \
                        {WEBSITE}{path}"
                    )
                }
                None => {
                    let map = map_name(session.round.map);
                    let path = Route::Maps(Some(session.round.map)).path();
                    let is_replay = matches!(session.mode, Mode::Replay(_));
                    let bot = playback.bot().filter(|_| is_replay);
                    let (who, whom) = match bot {
                        Some(bot) if playback.only_bot().is_some() => (bot.name.clone(), "it"),
                        Some(bot) => (format!("{} and I", bot.name), "us"),
                        None => ("I".to_string(), "me"),
                    };
                    format!(
                        "{who} scored {score} on map {map} in Squaregg! Beat {whom}: \
                        {WEBSITE}{path}"
                    )
                }
            };
            let copied = clipboard.set_text(text);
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

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;

    #[test]
    fn the_results_make_room_for_the_menu_and_come_back() {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .insert_state(SystemState::Game)
            .insert_state(MenuState::Disabled)
            .add_sub_state::<GameState>()
            .add_computed_state::<ResultsShown>();
        app.update();
        let mut shown = |game, menu| {
            app.world_mut()
                .resource_mut::<NextState<GameState>>()
                .set(game);
            app.world_mut()
                .resource_mut::<NextState<MenuState>>()
                .set(menu);
            app.update();
            app.world().contains_resource::<State<ResultsShown>>()
        };
        assert!(!shown(GameState::Playing, MenuState::Disabled));
        // the menu closes by itself then
        assert!(!shown(GameState::Finished, MenuState::InRound));
        assert!(shown(GameState::Finished, MenuState::Disabled));
        for menu in [MenuState::InRound, MenuState::Skins, MenuState::InRound] {
            assert!(!shown(GameState::Finished, menu));
        }
        assert!(shown(GameState::Finished, MenuState::Disabled));
        assert!(!shown(GameState::Starting, MenuState::Disabled));
    }
}
