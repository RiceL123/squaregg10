//! Shakes eggs that add up to 10 when the player hasn't done anything for a while. `tiles.wesl` does
//! the shaking, and here it's decided which eggs and when. If there are none at that moment, the eggs
//! that are left shuffle instead.

use std::{cmp::Reverse, time::Duration};

use bevy::{prelude::*, render::render_resource::ShaderType};

use crate::{
    appearance::Appearance,
    game::{
        playing::{BoardCorrectedEvent, EggsShuffledEvent, TilesPoppedEvent},
        session::{is_puzzle, is_replay, Mode, Session},
        squaregg::{areas_to_pop, Area, Squaregg},
        versus::Connection,
        GameState, InternalGameState,
    },
    menu::{settings::GameConfig, MenuState},
};

use super::{
    conversions::area_rect,
    input::{Cursor, Selection, SelectionSystems},
};

pub fn hint_plugin(app: &mut App) {
    app.init_resource::<Hint>()
        .add_systems(OnEnter(GameState::Playing), forget)
        .add_systems(OnEnter(MenuState::InRound), interrupt)
        .add_systems(
            Update,
            give_hints
                .after(SelectionSystems)
                .run_if(in_state(GameState::Playing))
                .run_if(in_state(MenuState::Disabled))
                .run_if(not(is_replay))
                // what is easy to spot is often not what solves it
                .run_if(not(is_puzzle)),
        )
        .add_observer(drop_popped)
        .add_observer(|_: On<BoardCorrectedEvent>, mut hint: ResMut<Hint>| hint.is_new_board = true)
        .add_observer(|_: On<EggsShuffledEvent>, hint: ResMut<Hint>| interrupt(hint));
}

/// How long the player has to do nothing for the first hint, or for the eggs to shuffle.
pub const PATIENCE: Duration = Duration::from_secs(8);
/// From one shake to the next.
const INTERVAL: Duration = Duration::from_millis(3600);
/// After this many shakes it's the turn of other eggs.
const SHAKES: u32 = 3;
/// In seconds, for all of the eggs together.
const SHAKE_LENGTH: f32 = 1.1;
/// A shake that is cut short calms down in this many seconds. `tiles.wesl` has the same number.
const FADE: f32 = 0.15;
/// The eggs on both sides of a popped pair are as easy as two that are next to each other.
const COMBO_BONUS: i32 = 2;

/// What the shader needs to know.
#[derive(ShaderType, Clone, PartialEq)]
pub struct Shake {
    /// Left, bottom, right and top.
    area: Vec4,
    /// On the same clock as the shader's.
    start: f32,
    length: f32,
    padding: Vec2,
}

#[derive(Resource)]
pub struct Hint {
    pub shake: Shake,
    /// The eggs that are hinted at, and how often they have been shaken.
    area: Option<Area>,
    shakes: u32,
    /// All of the hints since the player did something.
    given: Vec<Area>,
    /// Runs until the next shake.
    wait: Timer,
    /// The selection and the keyboard's cell, to notice when the player does something.
    seen: (Option<Rect>, IVec2),
    /// Whether eggs are gone since the last look at the board, also because of the others.
    is_new_board: bool,
}

impl Default for Hint {
    fn default() -> Self {
        Self {
            shake: Shake {
                area: Vec4::ZERO,
                start: 0.,
                length: 0.,
                padding: Vec2::ZERO,
            },
            area: None,
            shakes: 0,
            given: Vec::new(),
            wait: Timer::new(PATIENCE, TimerMode::Once),
            seen: default(),
            is_new_board: false,
        }
    }
}

impl Hint {
    /// The waiting goes on, but for other eggs.
    fn drop_area(&mut self) {
        if self.area.take().is_some() {
            // the last shake started together with the timer
            let since = self.wait.elapsed_secs();
            self.shake.length = self.shake.length.min(since + FADE);
        }
    }

    fn start_over(&mut self) {
        self.drop_area();
        self.given.clear();
        self.wait = Timer::new(PATIENCE, TimerMode::Once);
    }

    /// When someone else popped the last eggs that added up, everyone gets to see that before they shuffle.
    fn look_at(&mut self, game: &Squaregg) {
        if std::mem::take(&mut self.is_new_board) && game.try_shuffle().is_some() {
            self.start_over();
        }
    }

    /// Whether it's time for a hint.
    fn is_due(&mut self, delta: Duration) -> bool {
        let is_due = self.wait.tick(delta).is_finished();
        if is_due {
            self.wait = Timer::new(INTERVAL, TimerMode::Once);
        }
        is_due
    }

    /// The area to shake then, if there is one.
    fn next(&mut self, game: &Squaregg) -> Option<&Area> {
        if self.area.is_none() || self.shakes == SHAKES {
            let area = easiest(game, &self.given)?;
            if self.given.contains(&area) {
                // there are no others
                self.given.clear();
            }
            self.given.push(area.clone());
            self.area = Some(area);
            self.shakes = 0;
        }
        self.shakes += 1;
        self.area.as_ref()
    }
}

fn forget(mut hint: ResMut<Hint>) {
    *hint = Hint::default();
}

fn interrupt(mut hint: ResMut<Hint>) {
    hint.start_over();
}

pub fn give_hints(
    mut commands: Commands,
    time: Res<Time>,
    appearance: Res<Appearance>,
    session: Res<Session>,
    mut versus: NonSendMut<Connection>,
    selection: Res<Selection>,
    cursor: Res<Cursor>,
    game: Res<InternalGameState>,
    config: Res<GameConfig>,
    mut hint: ResMut<Hint>,
) {
    // every pop and every miss ends a selection, so this notices those too
    let seen = (selection.area, cursor.cell);
    if hint.seen != seen {
        hint.seen = seen;
        hint.start_over();
        return;
    }

    hint.look_at(&game.0);
    if !hint.is_due(time.delta()) {
        return;
    }
    if let Some(shuffled) = game.0.try_shuffle() {
        match session.mode {
            // everyone's board has to be the same one afterwards
            Mode::Versus => versus.shuffle(),
            _ => commands.trigger(shuffled),
        }
        return;
    }
    // also without hints the eggs shuffle
    if !appearance.hints {
        return;
    }
    if let Some(area) = hint.next(&game.0) {
        let rect = area_rect(area, &config);
        hint.shake = Shake {
            area: Vec4::new(rect.min.x, rect.min.y, rect.max.x, rect.max.y),
            start: time.elapsed_secs_wrapped(),
            length: SHAKE_LENGTH,
            padding: Vec2::ZERO,
        };
    }
}

/// Someone else was faster.
fn drop_popped(popped: On<TilesPoppedEvent>, mut hint: ResMut<Hint>) {
    hint.is_new_board = true;
    let hinted = |area: &Area| popped.tiles.iter().any(|t| area.contains(t.row, t.col));
    if hint.area.as_ref().is_some_and(hinted) {
        hint.drop_area();
    }
}

/// The area that is the easiest to spot, if possible one that wasn't given before.
fn easiest(game: &Squaregg, given: &[Area]) -> Option<Area> {
    let areas = areas_to_pop(&game.board).into_iter();
    areas
        .min_by_key(|(area, eggs)| {
            let cells = (area.right - area.left + 1) * (area.upper - area.lower + 1);
            let combo = area.intersect(&game.prev_area);
            let bonus = if combo { COMBO_BONUS } else { 0 };
            (
                given.contains(area),
                2 * eggs + cells - bonus,
                Reverse(combo),
                rand::random::<u32>(),
            )
        })
        .map(|(area, _)| area)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{
        session::Round,
        squaregg::{COLS, ROWS},
    };

    fn game(eggs: &[(usize, usize, i32)]) -> Squaregg {
        let mut game = Squaregg::from_round(&Round::new(0));
        for row in &mut game.board {
            row.fill(None);
        }
        for (col, row, number) in eggs {
            game.board[*row][*col] = Some(*number);
        }
        game
    }

    fn area(left: i32, lower: i32, right: i32, upper: i32) -> Area {
        Area::between(IVec2::new(left, lower), IVec2::new(right, upper))
    }

    #[test]
    fn finds_everything_that_can_be_popped() {
        let mut game = Squaregg::from_round(&Round::new(123456));
        for step in 0..40 {
            let mut expected = Vec::new();
            for (lower, left) in
                (0..ROWS as i32).flat_map(|row| (0..COLS as i32).map(move |col| (row, col)))
            {
                for (upper, right) in (lower..ROWS as i32)
                    .flat_map(|row| (left..COLS as i32).map(move |col| (row, col)))
                {
                    let area = area(left, lower, right, upper);
                    let popped = game.try_pop(&area).filter(|popped| popped.area == area);
                    expected.extend(popped.map(|popped| (area, popped.tiles.len() as i32)));
                }
            }
            let found = areas_to_pop(&game.board);
            assert_eq!(found.len(), expected.len(), "after {step} pops");
            assert!(expected.iter().all(|area| found.contains(area)));

            let Some(area) = easiest(&game, &[]) else {
                return;
            };
            let popped = game.try_pop(&area).unwrap();
            game.apply(&popped);
        }
    }

    #[test]
    fn prefers_few_eggs_that_are_close_together() {
        // a pair, one with a gap, three in a row and a square
        let pair = [(0, 0, 4), (1, 0, 6)];
        let gap = [(5, 2, 3), (8, 2, 7)];
        let row = [(12, 4, 3), (13, 4, 3), (14, 4, 4)];
        let square = [(2, 8, 3), (3, 8, 2), (2, 9, 1), (3, 9, 4)];
        let game = game(&[&pair[..], &gap, &row, &square].concat());

        let mut given = Vec::new();
        for expected in [
            area(0, 0, 1, 0),
            area(5, 2, 8, 2),
            area(12, 4, 14, 4),
            area(2, 8, 3, 9),
        ] {
            let next = easiest(&game, &given).unwrap();
            assert_eq!(next, expected);
            given.push(next);
        }
        // and once all of them were given, from the start
        let all = areas_to_pop(&game.board).into_iter();
        let all: Vec<_> = all.map(|(area, _)| area).collect();
        assert_eq!(easiest(&game, &all), Some(area(0, 0, 1, 0)));
    }

    #[test]
    fn prefers_a_combo_that_is_as_easy() {
        let mut game = game(&[
            (0, 0, 4),
            (1, 0, 6),
            (5, 2, 3),
            (8, 2, 7),
            (12, 9, 9),
            (16, 9, 1),
        ]);
        game.prev_area = area(6, 2, 7, 2);
        assert_eq!(easiest(&game, &[]), Some(area(5, 2, 8, 2)));
        // too far apart to be worth it
        game.prev_area = area(13, 9, 15, 9);
        assert_eq!(easiest(&game, &[]), Some(area(0, 0, 1, 0)));
    }

    #[test]
    fn there_is_no_hint_without_anything_to_pop() {
        let mut hint = Hint::default();
        assert_eq!(hint.next(&game(&[(0, 0, 4), (1, 0, 5), (3, 3, 9)])), None);
        assert_eq!(hint.next(&game(&[])), None);
    }

    #[test]
    fn hints_come_after_a_while_and_take_turns() {
        let game = game(&[(0, 0, 4), (1, 0, 6), (5, 2, 3), (8, 2, 7)]);
        let (first, second) = (area(0, 0, 1, 0), area(5, 2, 8, 2));
        let mut hint = Hint::default();

        assert!(!hint.is_due(PATIENCE / 2));
        hint.start_over();
        assert!(!hint.is_due(PATIENCE / 2));
        assert!(hint.is_due(PATIENCE / 2));
        assert_eq!(hint.next(&game), Some(&first));
        assert!(!hint.is_due(INTERVAL / 2));
        for expected in [&first, &first, &second, &second, &second, &first] {
            assert!(hint.is_due(INTERVAL));
            assert_eq!(hint.next(&game), Some(expected));
        }
    }

    #[test]
    fn a_shake_that_is_cut_short_fades() {
        let game = game(&[(0, 0, 4), (1, 0, 6)]);
        let mut hint = Hint::default();
        assert!(hint.is_due(PATIENCE) && hint.next(&game).is_some());
        hint.shake.length = SHAKE_LENGTH;

        assert!(!hint.is_due(Duration::from_millis(300)));
        hint.start_over();
        assert!((hint.shake.length - 0.3 - FADE).abs() < 0.001);
        // only the first time
        hint.start_over();
        assert!((hint.shake.length - 0.3 - FADE).abs() < 0.001);
    }

    #[test]
    fn eggs_never_shuffle_right_after_the_last_pop_of_someone_else() {
        let stuck = game(&[(0, 0, 5), (4, 4, 9), (9, 9, 5)]);
        assert!(stuck.try_shuffle().is_some());
        let mut hint = Hint::default();
        hint.look_at(&stuck);
        assert!(!hint.is_due(PATIENCE - INTERVAL / 2));
        hint.is_new_board = true;
        hint.look_at(&stuck);
        assert!(!hint.is_due(PATIENCE / 2));
        hint.look_at(&stuck);
        assert!(hint.is_due(PATIENCE / 2));

        // as long as there is something to pop, the others don't keep the hints away
        let mut hint = Hint::default();
        assert!(!hint.is_due(PATIENCE / 2));
        hint.is_new_board = true;
        hint.look_at(&game(&[(0, 0, 5), (1, 0, 5)]));
        assert!(hint.is_due(PATIENCE / 2));
    }
}
