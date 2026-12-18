//! Selecting tiles: drag with the mouse or a finger, or select one corner and then the other with
//! clicks, taps, the keyboard or a gamepad. All of them end up in the same [`Selection`].

use std::time::Duration;

use bevy::prelude::*;

use crate::{
    controls::{Action, ActionInput},
    game::{
        playing::SelectionRejected,
        pointers::{OwnPointer, Pointer},
        puzzle::{solution::is_watching, Undo},
        session::{is_replay, Mode, Session},
        squaregg::{Area, COLS, ROWS},
        versus::Connection,
        view::{Pressing, View},
        GameState, InternalGameState,
    },
    menu::{no_menu, settings::GameConfig, MenuState},
    sfx::Sfx,
};

use super::{
    conversions::{area_rect, cell_at, cell_center, cells_in, cover, dragged_over, near_board},
    Rectangle, CURSOR_Z, RECTANGLE_Z,
};

/// After these it's known what is selected in this frame.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct SelectionSystems;

pub fn input_plugin(app: &mut App) {
    app.init_resource::<Selection>()
        .init_resource::<Cursor>()
        .add_systems(OnEnter(GameState::Playing), reset_selection)
        .add_systems(OnEnter(MenuState::InRound), reset_selection)
        .add_systems(
            Update,
            (
                (
                    // the menu that can be opened on top of the round has its own use for these
                    (select_with_pointer, select_with_keys)
                        .chain()
                        .run_if(no_menu)
                        .run_if(not(is_watching)),
                    share_pointer,
                    finish_selection,
                )
                    .chain()
                    .run_if(not(is_replay)),
                (show_selection, show_cursor),
            )
                .chain()
                .in_set(SelectionSystems)
                .run_if(in_state(GameState::Playing)),
        );
}

#[derive(Resource, Default)]
pub struct Selection {
    pub area: Option<Rect>,
    /// Where the mouse or a finger was pressed, while it still is.
    drag_start: Option<Vec2>,
    /// It has moved since, so it isn't a click.
    dragged: bool,
    /// The first corner was clicked with the mouse, which has a position in between clicks too.
    follows: bool,
    /// Set for the frame in which the selected tiles should be checked.
    finished: bool,
}

/// The cell that the keyboard and gamepad act on, and the first of two clicks.
#[derive(Resource)]
pub struct Cursor {
    pub cell: IVec2,
    /// The first corner of the selection, once there is one.
    corner: Option<IVec2>,
    /// Stays hidden for people who play with the mouse or by touch.
    visible: bool,
    /// Runs while a direction is held down.
    repeat: Timer,
}

impl Default for Cursor {
    fn default() -> Self {
        Self {
            cell: IVec2::new(COLS as i32, ROWS as i32) / 2,
            corner: None,
            visible: false,
            repeat: Timer::new(REPEAT_DELAY, TimerMode::Once),
        }
    }
}

#[derive(Component)]
pub struct CursorSprite;

/// How far a click or a tap may slip. An egg is 40 wide.
const CLICK_DISTANCE: f32 = 16.;
const REPEAT_DELAY: Duration = Duration::from_millis(220);
const REPEAT_INTERVAL: Duration = Duration::from_millis(60);

pub fn reset_selection(mut selection: ResMut<Selection>, mut cursor: ResMut<Cursor>) {
    *selection = Selection::default();
    // keyboard players keep their cursor when they play again
    cursor.corner = None;
}

/// Dragging from one corner to the other selects, and so does a click on each of them.
fn select_with_pointer(
    pressing: Pressing,
    config: Res<GameConfig>,
    view: Res<View>,
    mut selection: ResMut<Selection>,
    mut cursor: ResMut<Cursor>,
    mut sfx: MessageWriter<Sfx>,
) {
    let position = pressing.position();

    if pressing.just_pressed() {
        selection.drag_start = match pressing.pressed_at() {
            // a finger beside the board wants something else
            Some(position) if pressing.is_finger() && !near_board(position, &config) => None,
            position => position,
        };
        selection.dragged = false;
        cursor.visible = false;
    }

    if selection.drag_start.is_some() && pressing.cancelled() {
        selection.drag_start = None;
        selection.area = None;
        cursor.corner = None;
    }

    let between = |first, last| Some(area_rect(&Area::between(first, last), &config));

    let Some(start) = selection.drag_start else {
        // after the first click, the mouse shows what the second one would select
        if let (Some(corner), Some(position), true) = (cursor.corner, position, selection.follows) {
            selection.area = between(corner, cell_at(position, &config));
        }
        return;
    };
    let clicked = cell_at(start, &config);
    let on_board = near_board(start, &config);

    // outside of the window there is no position, so the last one stays
    if let Some(position) = position {
        selection.dragged |= start.distance(position) > CLICK_DISTANCE;
        selection.area = if selection.dragged {
            cursor.corner = None;
            match pressing.is_finger() {
                // fingers aren't precise, so every egg that they touch counts
                true => between(clicked, cell_at(position, &config)),
                false => dragged_over([start, position], &view, &config)
                    .map(|area| area_rect(&area, &config)),
            }
        } else if on_board {
            between(cursor.corner.unwrap_or(clicked), clicked)
        } else {
            None
        };
    }

    if pressing.pressed() {
        return;
    }
    selection.drag_start = None;
    if selection.dragged {
        selection.finished = true;
        return;
    }
    match cursor.corner.take() {
        None if on_board => {
            cursor.corner = Some(clicked);
            cursor.cell = clicked;
            selection.follows = !pressing.is_finger();
            sfx.write(Sfx::Select);
        }
        Some(corner) if on_board && corner != clicked => selection.finished = true,
        // the same egg again, or beside the board
        _ => selection.area = None,
    }
}

fn select_with_keys(
    mut commands: Commands,
    input: ActionInput,
    time: Res<Time>,
    session: Res<Session>,
    config: Res<GameConfig>,
    view: Res<View>,
    mut cursor: ResMut<Cursor>,
    mut selection: ResMut<Selection>,
    mut sfx: MessageWriter<Sfx>,
) {
    if selection.drag_start.is_some() {
        return;
    }

    let direction = |active: &dyn Fn(Action) -> bool| {
        IVec2::new(
            active(Action::Right) as i32 - active(Action::Left) as i32,
            active(Action::Up) as i32 - active(Action::Down) as i32,
        )
    };
    let mut step = direction(&|action| input.just_pressed(action));
    if step != IVec2::ZERO {
        cursor.repeat = Timer::new(REPEAT_DELAY, TimerMode::Once);
    } else {
        let held = direction(&|action| input.pressed(action));
        if held != IVec2::ZERO && cursor.repeat.tick(time.delta()).just_finished() {
            cursor.repeat = Timer::new(REPEAT_INTERVAL, TimerMode::Once);
            step = held;
        }
    }

    let select = input.just_pressed(Action::Select);
    let cancel = input.just_pressed(Action::Cancel);
    if step == IVec2::ZERO && !select && !cancel {
        return;
    }
    if cancel && cursor.corner.is_none() && matches!(session.mode, Mode::Puzzle(_)) {
        // there is no selection to cancel, so it's about the last pop
        commands.trigger(Undo);
        return;
    }
    cursor.visible = true;
    selection.follows = false;

    // off one side of the board comes back on at the other
    let step = view.to_world(step.as_vec2()).round().as_ivec2();
    let cell = (cursor.cell + step).rem_euclid(IVec2::new(COLS as i32, ROWS as i32));
    if cell != cursor.cell {
        cursor.cell = cell;
        sfx.write(Sfx::Move);
    }

    if cancel {
        cursor.corner = None;
        selection.area = None;
        return;
    }

    if let Some(corner) = cursor.corner {
        selection.area = Some(area_rect(&Area::between(corner, cell), &config));
        if select {
            cursor.corner = None;
            selection.finished = true;
        }
    } else if select {
        cursor.corner = Some(cell);
        selection.area = Some(area_rect(&Area::between(cell, cell), &config));
        sfx.write(Sfx::Select);
    }
}

fn show_selection(
    selection: Res<Selection>,
    rectangle: Single<(&mut Transform, &mut Visibility), With<Rectangle>>,
) {
    let (mut transform, mut visibility) = rectangle.into_inner();
    match selection.area {
        Some(area) => {
            transform.set_if_neq(cover(area, RECTANGLE_Z));
            visibility.set_if_neq(Visibility::Visible);
        }
        None => {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

fn show_cursor(
    cursor: Res<Cursor>,
    session: Res<Session>,
    config: Res<GameConfig>,
    sprite: Single<(&mut Transform, &mut Visibility), With<CursorSprite>>,
) {
    let (mut transform, mut visibility) = sprite.into_inner();
    let center = cell_center(cursor.cell.x, cursor.cell.y, &config);
    transform.set_if_neq(transform.with_translation(center.extend(CURSOR_Z)));
    visibility.set_if_neq(
        match cursor.visible && !matches!(session.mode, Mode::Replay(_)) {
            true => Visibility::Visible,
            false => Visibility::Hidden,
        },
    );
}

fn share_pointer(
    pressing: Pressing,
    config: Res<GameConfig>,
    cursor: Res<Cursor>,
    selection: Res<Selection>,
    mut own: ResMut<OwnPointer>,
) {
    let position = if cursor.visible {
        Some(cell_center(cursor.cell.x, cursor.cell.y, &config))
    } else {
        pressing.position()
    };
    own.0 = Pointer::new(position.unwrap_or(own.0.position()), selection.area);
}

fn finish_selection(
    mut commands: Commands,
    mut selection: ResMut<Selection>,
    config: Res<GameConfig>,
    session: Res<Session>,
    internal_game_state: Res<InternalGameState>,
    mut versus: NonSendMut<Connection>,
    mut sfx: MessageWriter<Sfx>,
) {
    if !selection.finished {
        return;
    }
    selection.finished = false;

    let game = &internal_game_state.0;
    let area = selection.area.take().and_then(|r| cells_in(r, &config));
    let Some(area) = area.filter(|area| !game.tiles_in(area).is_empty()) else {
        return;
    };

    let Some(popped) = game.try_pop(&area) else {
        let sum = game.sum(&area);
        commands.trigger(SelectionRejected { area, sum });
        sfx.write(Sfx::Miss);
        return;
    };
    match session.mode {
        // someone else may have been faster, so that isn't up to this player
        Mode::Versus => versus.pop(&area),
        _ => commands.trigger(popped),
    }
}
