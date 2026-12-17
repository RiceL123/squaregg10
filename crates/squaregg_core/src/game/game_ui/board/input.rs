//! Selecting tiles: drag with the mouse, or move the cursor with the keyboard or a gamepad and
//! select one corner and then the other. Both end up in the same [`Selection`].

use std::time::Duration;

use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    controls::{Action, ActionInput},
    game::{
        squaregg::{Area, Position, COLS, ROWS},
        GameState, InternalGameState,
    },
    menu::settings::GameConfig,
    sfx::Sfx,
};

use super::{
    animate_tiles::{StartTileAnimationEvent, TileAnimating},
    conversions::{area_rect, cell_center, cover},
    Rectangle, Tile, CURSOR_Z, RECTANGLE_Z, SELECTED_SCALE,
};

pub fn input_plugin(app: &mut App) {
    app.init_resource::<Selection>()
        .init_resource::<Cursor>()
        .add_systems(OnEnter(GameState::Playing), reset_selection)
        .add_systems(
            Update,
            (
                drag_with_mouse,
                select_with_keys,
                (show_selection, show_cursor),
                finish_selection,
            )
                .chain()
                .run_if(in_state(GameState::Playing)),
        );
}

#[derive(Resource, Default)]
struct Selection {
    area: Option<Rect>,
    /// Where the mouse was pressed, while it still is.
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
    /// Stays hidden for people who play with the mouse.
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

fn drag_with_mouse(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut selection: ResMut<Selection>,
    mut cursor: ResMut<Cursor>,
) {
    let (camera, camera_transform) = *camera;
    let position = window
        .cursor_position()
        .and_then(|position| camera.viewport_to_world_2d(camera_transform, position).ok());

    if mouse.just_pressed(MouseButton::Left) {
        selection.drag_start = position;
        cursor.visible = false;
        cursor.corner = None;
    }

    let Some(start) = selection.drag_start else {
        return;
    };

    // outside of the window there is no position, so the last one stays
    if let Some(position) = position {
        selection.area = Some(Rect::from_corners(start, position));
    }

    if !mouse.pressed(MouseButton::Left) {
        selection.drag_start = None;
        selection.finished = true;
    }
}

fn select_with_keys(
    input: ActionInput,
    time: Res<Time>,
    config: Res<GameConfig>,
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

    let last = IVec2::new(COLS as i32, ROWS as i32) - 1;
    let cell = (cursor.cell + step).clamp(IVec2::ZERO, last);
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
    mut tiles: Query<
        (&Tile, &Transform, &mut Sprite),
        (Without<Rectangle>, Without<TileAnimating>),
    >,
) {
    let (mut transform, mut visibility) = rectangle.into_inner();
    match selection.area {
        Some(area) => {
            *transform = cover(area, RECTANGLE_Z);
            *visibility = Visibility::Visible;
        }
        None => *visibility = Visibility::Hidden,
    }

    for (tile, transform, mut sprite) in &mut tiles {
        let selected = selection
            .area
            .is_some_and(|area| area.contains(transform.translation.xy()));
        let scale = if selected { SELECTED_SCALE } else { 1. };
        sprite.custom_size = Some(Vec2::splat(tile.size * scale));
    }
}

fn show_cursor(
    cursor: Res<Cursor>,
    config: Res<GameConfig>,
    sprite: Single<(&mut Transform, &mut Visibility), With<CursorSprite>>,
) {
    let (mut transform, mut visibility) = sprite.into_inner();
    let center = cell_center(cursor.cell.x, cursor.cell.y, &config);
    transform.translation = center.extend(CURSOR_Z);
    *visibility = if cursor.visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
}

fn finish_selection(
    mut commands: Commands,
    mut selection: ResMut<Selection>,
    // popped tiles keep flying for a moment and must not be selectable again
    tiles: Query<(Entity, &Transform, &Tile), Without<TileAnimating>>,
    mut internal_game_state: ResMut<InternalGameState>,
    mut animations: MessageWriter<StartTileAnimationEvent>,
    mut sfx: MessageWriter<Sfx>,
) {
    if !selection.finished {
        return;
    }
    selection.finished = false;
    let Some(area) = selection.area.take() else {
        return;
    };

    let selected: Vec<_> = tiles
        .iter()
        .filter(|(_, transform, _)| area.contains(transform.translation.xy()))
        .collect();
    if selected.is_empty() {
        return;
    }

    let positions: Vec<_> = selected
        .iter()
        .map(|(_, _, tile)| Position {
            row: tile.row as usize,
            col: tile.col as usize,
        })
        .collect();

    let Some(popped) = internal_game_state.0.try_pop_tiles(&positions) else {
        sfx.write(Sfx::Miss);
        return;
    };

    sfx.write(Sfx::Pop);
    if popped.combo > 0 {
        sfx.write(Sfx::Combo(popped.combo));
    }
    commands.trigger(popped);
    animations.write(StartTileAnimationEvent(
        selected
            .iter()
            .map(|(entity, transform, _)| (*entity, **transform))
            .collect(),
    ));
}
