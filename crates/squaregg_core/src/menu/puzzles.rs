//! Choosing a puzzle: the one of today, a random one, or one of those that were picked. All of them can
//! be played from the start, and the solved ones show the best time, if there is one without help.

use bevy::{input_focus::AutoFocus, prelude::*, ui_widgets::Activate};

use crate::{
    background::PANEL_COLOR,
    button::{button, spawn_button, InGrid, COMPACT_BUTTON_SIZE},
    game::{
        puzzle::{kind_name, random_puzzle, short_name, today, SolvedPuzzles},
        session::Session,
        squaregg::{Kind, PuzzleId},
    },
    layout::{Arranged, Layout},
    route::Route,
    SystemState,
};

use super::{MenuButtonAction, MenuState};

pub fn puzzles_plugin(app: &mut App) {
    app.init_resource::<PuzzleToShow>()
        .add_systems(OnEnter(MenuState::Puzzles), setup)
        .add_observer(play);
}

/// The one from a link, or the one that was played last, until it has been shown.
#[derive(Resource, Default)]
pub struct PuzzleToShow(pub Option<PuzzleId>);

/// The list, after this one was played. A random one isn't needed any more.
pub fn puzzle_list(played: PuzzleId) -> Route {
    match played {
        PuzzleId::Random(_) => Route::Puzzles,
        _ => Route::Puzzle(played),
    }
}

#[derive(Component)]
struct PuzzleCard(PuzzleId);

const COLUMNS: u16 = 4;
const CARD_SIZE: Vec2 = Vec2::new(98., 62.);
const CARD_GAP: f32 = 8.;
/// As wide as two of the others.
const WIDE_CARD_SIZE: Vec2 = Vec2::new(2. * CARD_SIZE.x + CARD_GAP, CARD_SIZE.y);
const SOLVED_COLOR: Color = Color::srgb(0.45, 0.95, 0.6);
const NOTE_COLOR: Color = Color::srgb(0.7, 0.7, 0.72);

fn setup(mut commands: Commands, solved: Res<SolvedPuzzles>, mut linked: ResMut<PuzzleToShow>) {
    let linked = linked.0.take();
    // a link can also lead to another day, or to a certain random one
    let daily = linked.filter(|id| matches!(id, PuzzleId::Daily(_)));
    let daily = daily.unwrap_or(PuzzleId::Daily(today()));
    let random = linked.filter(|id| matches!(id, PuzzleId::Random(_)));
    let random = random.unwrap_or_else(random_puzzle);

    let mut all = [daily].into_iter().chain(PuzzleId::all_picked());
    let selected = linked.or_else(|| all.find(|id| !solved.contains(*id)));
    let selected = selected.unwrap_or(random);
    let (count, picked) = (
        PuzzleId::all_picked()
            .filter(|id| solved.contains(*id))
            .count(),
        PuzzleId::all_picked().count(),
    );

    commands
        .spawn((
            DespawnOnExit(MenuState::Puzzles),
            Arranged::new(|layout| Node {
                // percentages would let the text stretch the whole screen
                height: Val::Vh(100.),
                width: Val::Vw(100.),
                ..column(if layout.is_phone() { 10. } else { 20. })
            }),
        ))
        .with_children(|screen| {
            screen.spawn(Arranged::new(top)).with_children(|top| {
                let back = MenuButtonAction::MainMenu;
                spawn_button(top, back, COMPACT_BUTTON_SIZE, "Back To Menu");
                top.spawn(Node {
                    column_gap: Val::Px(CARD_GAP),
                    ..default()
                })
                .with_children(|cards| {
                    for (id, title) in [(daily, "Daily puzzle"), (random, "Random puzzle")] {
                        let best = solved.note(id);
                        let is_solved = best.is_some();
                        let note = match best {
                            Some(best) => format!("{}, {best}", short_name(id)),
                            None => short_name(id),
                        };
                        let card = Card {
                            id,
                            size: WIDE_CARD_SIZE,
                            title: title.to_string(),
                            note,
                            solved: is_solved,
                            selected: selected == id,
                        };
                        card.spawn(cards);
                    }
                });
            });
            screen.spawn((
                Text::new(format!(
                    "Get enough points to solve a puzzle. Take your time:\n\
                    every pop can be taken back. Solved: {count} of {picked}"
                )),
                TextFont::from_font_size(18.),
                TextLayout::justify(Justify::Center),
                BackgroundColor(PANEL_COLOR),
                Node {
                    padding: UiRect::axes(Val::Px(16.), Val::Px(8.)),
                    max_width: Val::Percent(96.),
                    ..default()
                },
            ));
            screen.spawn(Arranged::new(kinds)).with_children(|kinds| {
                for kind in Kind::ALL {
                    kinds.spawn(column(6.)).with_children(|column| {
                        column.spawn(Text::new(kind_name(kind)));
                        column.spawn(grid()).with_children(|grid| {
                            for (index, id) in PuzzleId::all_picked_of(kind).enumerate() {
                                let best = solved.note(id);
                                let is_solved = best.is_some();
                                let difficulty = id.puzzle().difficulty.name();
                                let card = Card {
                                    id,
                                    size: CARD_SIZE,
                                    title: (index + 1).to_string(),
                                    note: best.unwrap_or_else(|| difficulty.to_string()),
                                    solved: is_solved,
                                    selected: selected == id,
                                };
                                card.spawn(grid);
                            }
                        });
                    });
                }
            });
        });
}

/// There is no room for another row on a phone on its side.
fn top(layout: &Layout) -> Node {
    Node {
        flex_direction: match layout.is_low() {
            true => FlexDirection::Row,
            false => FlexDirection::Column,
        },
        align_items: AlignItems::Center,
        row_gap: Val::Px(if layout.is_phone() { 10. } else { 20. }),
        column_gap: Val::Px(20.),
        ..default()
    }
}

fn column(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: Val::Px(gap),
        ..default()
    }
}

/// Beside each other if there is room for that.
fn kinds(layout: &Layout) -> Node {
    Node {
        flex_direction: match layout.portrait {
            true => FlexDirection::Column,
            false => FlexDirection::Row,
        },
        row_gap: Val::Px(12.),
        column_gap: Val::Px(if layout.is_low() { 20. } else { 60. }),
        ..default()
    }
}

fn grid() -> Node {
    Node {
        display: Display::Grid,
        grid_template_columns: RepeatedGridTrack::auto(COLUMNS),
        row_gap: Val::Px(CARD_GAP),
        column_gap: Val::Px(CARD_GAP),
        ..default()
    }
}

struct Card {
    id: PuzzleId,
    size: Vec2,
    title: String,
    note: String,
    solved: bool,
    selected: bool,
}

impl Card {
    fn spawn(self, parent: &mut ChildSpawnerCommands<'_>) {
        let size = self.size;
        let node = move |_: &Layout| Node {
            width: Val::Px(size.x),
            height: Val::Px(size.y),
            border: UiRect::all(Val::Px(4.)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(Val::Px(10.)),
            ..default()
        };
        let mut card = parent.spawn((PuzzleCard(self.id), InGrid, button(node)));
        if self.selected {
            card.insert(AutoFocus);
        }
        if self.solved {
            card.insert(BorderColor::all(SOLVED_COLOR));
        }
        card.with_children(|card| {
            card.spawn((Text::new(self.title), TextFont::from_font_size(22.)));
            card.spawn((
                Text::new(self.note),
                TextFont::from_font_size(15.),
                TextColor(match self.solved {
                    true => SOLVED_COLOR,
                    false => NOTE_COLOR,
                }),
            ));
        });
    }
}

fn play(
    activate: On<Activate>,
    cards: Query<&PuzzleCard>,
    mut session: ResMut<Session>,
    mut menu_state: ResMut<NextState<MenuState>>,
    mut system_state: ResMut<NextState<SystemState>>,
) {
    if let Ok(PuzzleCard(id)) = cards.get(activate.entity) {
        *session = Session::puzzle(*id);
        menu_state.set(MenuState::Disabled);
        system_state.set(SystemState::Game);
    }
}
