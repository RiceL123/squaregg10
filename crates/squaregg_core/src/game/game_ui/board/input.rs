//! Selecting tiles: drag with the mouse or a finger, or move the cursor with the keyboard or a
//! gamepad and select one corner and then the other. All of them end up in the same [`Selection`].

use std::time::Duration;

use bevy::prelude::*;

use crate::{
    controls::{Action, ActionInput},
    game::{
        coop::Connection,
        playing::SelectionRejected,
        pointers::{OwnPointer, Pointer},
        session::{is_replay, Mode, Session},
        squaregg::{Area, COLS, ROWS},
        view::{Pressing, View},
        GameState, InternalGameState,
    },
    menu::{settings::GameConfig, MenuState},
    sfx::Sfx,
};

use super::{
    conversions::{area_rect, cell_at, cell_center, cells_in, cover, near_board},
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
                    (drag, select_with_keys)
                        .chain()
                        .run_if(in_state(MenuState::Disabled)),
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
    /// Set for the frame in which the selected tiles should be checked.
    finished: bool,
}

/// The cell that the keyboard and gamepad act on.
#[derive(Resource)]
struct Cursor {
    cell: IVec2,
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

const REPEAT_DELAY: Duration = Duration::from_millis(220);
const REPEAT_INTERVAL: Duration = Duration::from_millis(60);

fn reset_selection(mut selection: ResMut<Selection>, mut cursor: ResMut<Cursor>) {
    *selection = Selection::default();
    // keyboard players keep their cursor when they play again
    cursor.corner = None;
}

fn drag(
    pressing: Pressing,
    config: Res<GameConfig>,
    mut selection: ResMut<Selection>,
    mut cursor: ResMut<Cursor>,
) {
    let position = pressing.position();

    if pressing.just_pressed() {
        selection.drag_start = match position {
            // a finger beside the board wants something else
            Some(position) if pressing.is_finger() && !near_board(position, &config) => None,
            position => position,
        };
        cursor.visible = false;
        cursor.corner = None;
    }

    if selection.drag_start.is_some() && pressing.cancelled() {
        selection.drag_start = None;
        selection.area = None;
    }

    let Some(start) = selection.drag_start else {
        return;
    };

    // outside of the window there is no position, so the last one stays
    if let Some(position) = position {
        selection.area = Some(if pressing.is_finger() {
            // fingers aren't precise, so every egg that they touch counts
            let (first, last) = (cell_at(start, &config), cell_at(position, &config));
            area_rect(&Area::between(first, last), &config)
        } else {
            Rect::from_corners(start, position)
        });
    }

    if !pressing.pressed() {
        selection.drag_start = None;
        selection.finished = true;
    }
}

fn select_with_keys(
    input: ActionInput,
    time: Res<Time>,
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
    cursor.visible = true;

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
    visibility.set_if_neq(match cursor.visible && session.mode != Mode::Replay {
        true => Visibility::Visible,
        false => Visibility::Hidden,
    });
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
    mut coop: NonSendMut<Connection>,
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
        // a teammate may have been faster, so that isn't up to this player
        Mode::Coop => coop.pop(&area),
        _ => commands.trigger(popped),
    }
}
