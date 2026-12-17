//! Shakes eggs that add up to 10 when the player hasn't done anything for a while. `tiles.wesl` does
//! the shaking, and here it's decided which eggs and when.

use std::{cmp::Reverse, time::Duration};

use bevy::{prelude::*, render::render_resource::ShaderType};

use crate::{
    appearance::Appearance,
    game::{
        playing::TilesPoppedEvent,
        session::is_replay,
        squaregg::{Area, Squaregg, COLS, ROWS, SUM_TARGET},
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
                .run_if(|appearance: Res<Appearance>| appearance.hints),
        )
        .add_observer(drop_popped);
}

/// How long the player has to do nothing for the first hint.
const PATIENCE: Duration = Duration::from_secs(8);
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

    /// The area to shake now, if it's time for that and there is one.
    fn next(&mut self, delta: Duration, game: &Squaregg) -> Option<&Area> {
        if !self.wait.tick(delta).is_finished() {
            return None;
        }
        self.wait = Timer::new(INTERVAL, TimerMode::Once);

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
    time: Res<Time>,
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

    if let Some(area) = hint.next(time.delta(), &game.0) {
        let rect = area_rect(area, &config);
        hint.shake = Shake {
            area: Vec4::new(rect.min.x, rect.min.y, rect.max.x, rect.max.y),
            start: time.elapsed_secs_wrapped(),
            length: SHAKE_LENGTH,
            padding: Vec2::ZERO,
        };
    }
}

/// A teammate was faster.
fn drop_popped(popped: On<TilesPoppedEvent>, mut hint: ResMut<Hint>) {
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

/// Every area that adds up to the target, only as big as its eggs need it to be, and how many eggs
/// it has.
pub fn areas_to_pop(board: &[Vec<Option<i32>>]) -> Vec<(Area, i32)> {
    let mut areas = Vec::new();
    for lower in 0..ROWS {
        // what every column adds up to between the lower and the upper row, and its eggs
        let mut columns = [(0, 0); COLS];
        for upper in lower..ROWS {
            for (column, number) in columns.iter_mut().zip(&board[upper]) {
                column.0 += number.unwrap_or(0);
                column.1 += number.is_some() as i32;
            }

            for left in (0..COLS).filter(|col| columns[*col].1 > 0) {
                let (mut sum, mut eggs) = (0, 0);
                // the first one with enough always has an egg
                let Some(right) = (left..COLS).find(|col| {
                    sum += columns[*col].0;
                    eggs += columns[*col].1;
                    sum >= SUM_TARGET
                }) else {
                    break;
                };
                let has_eggs = |row: usize| board[row][left..=right].iter().any(Option::is_some);
                if sum == SUM_TARGET && has_eggs(lower) && has_eggs(upper) {
                    let corner = |col, row| IVec2::new(col as i32, row as i32);
                    let area = Area::between(corner(left, lower), corner(right, upper));
                    areas.push((area, eggs));
                }
            }
        }
    }
    areas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::session::Round;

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
        assert_eq!(
            hint.next(PATIENCE, &game(&[(0, 0, 4), (1, 0, 5), (3, 3, 9)])),
            None
        );
        assert_eq!(hint.next(PATIENCE, &game(&[])), None);
    }

    #[test]
    fn hints_come_after_a_while_and_take_turns() {
        let game = game(&[(0, 0, 4), (1, 0, 6), (5, 2, 3), (8, 2, 7)]);
        let (first, second) = (area(0, 0, 1, 0), area(5, 2, 8, 2));
        let mut hint = Hint::default();

        assert_eq!(hint.next(PATIENCE / 2, &game), None);
        hint.start_over();
        assert_eq!(hint.next(PATIENCE / 2, &game), None);
        assert_eq!(hint.next(PATIENCE / 2, &game), Some(&first));
        assert_eq!(hint.next(INTERVAL / 2, &game), None);
        for expected in [&first, &first, &second, &second, &second, &first] {
            assert_eq!(hint.next(INTERVAL, &game), Some(expected));
        }
    }

    #[test]
    fn a_shake_that_is_cut_short_fades() {
        let game = game(&[(0, 0, 4), (1, 0, 6)]);
        let mut hint = Hint::default();
        assert!(hint.next(PATIENCE, &game).is_some());
        hint.shake.length = SHAKE_LENGTH;

        assert_eq!(hint.next(Duration::from_millis(300), &game), None);
        hint.start_over();
        assert!((hint.shake.length - 0.3 - FADE).abs() < 0.001);
        // only the first time
        hint.start_over();
        assert!((hint.shake.length - 0.3 - FADE).abs() < 0.001);
    }
}
