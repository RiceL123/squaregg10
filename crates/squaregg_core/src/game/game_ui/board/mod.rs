use bevy::prelude::*;
use conversions::{area_rect, board_size, cell_center, cover};
use input::CursorSprite;

use crate::background::PANEL_COLOR;
use crate::despawn_screen;
use crate::eggs::{relative_size, EggImages};
use crate::game::playing::TilesPoppedEvent;
use crate::game::GameState;
use crate::game::InternalGameState;
use crate::menu::settings::GameConfig;

use super::HUD_HEIGHT;

mod animate_tiles;
pub mod conversions;
mod input;

pub fn board_plugin(app: &mut App) {
    // if board_setup scheduled on OnEnter(SystemState::Playing), tiles might render previous board
    app.add_systems(OnEnter(GameState::Playing), board_setup)
        .add_systems(OnExit(GameState::Playing), despawn_screen::<OnBoard>)
        .add_plugins((input::input_plugin, animate_tiles::animate_plugin))
        .add_observer(show_popped_area);
}

/// Everything that is cleared away when the round ends.
#[derive(Component, Default)]
struct OnBoard;

/// The current selection.
#[derive(Component)]
#[require(OnBoard)]
struct Rectangle;

/// The area that was popped last, which the next one has to touch for a combo.
#[derive(Component)]
#[require(OnBoard)]
struct PrevRectangle;

#[derive(Component)]
#[require(OnBoard)]
struct Tile {
    row: i32,
    col: i32,
    size: f32,
}

/// How much an egg grows while it is selected.
const SELECTED_SCALE: f32 = 1.27;

/// The egg art is square with the egg filling its height, so this is the egg's height.
const EGG_SIZE: f32 = 44.;

const CURSOR_Z: f32 = -1.;
const PREV_RECTANGLE_Z: f32 = -2.;
const RECTANGLE_Z: f32 = -3.;
const PANEL_Z: f32 = -10.;

fn board_setup(
    mut commands: Commands,
    internal_game_state: Res<InternalGameState>,
    config: Res<GameConfig>,
    eggs: Res<EggImages>,
) {
    for (row, numbers) in internal_game_state.0.board.iter().enumerate() {
        for (col, number) in numbers.iter().enumerate() {
            let Some(number) = number else { continue };
            let (row, col) = (row as i32, col as i32);
            let size = EGG_SIZE * relative_size(*number);

            commands
                .spawn((
                    Tile { row, col, size },
                    eggs.sprite(*number, size),
                    Transform::from_translation(cell_center(col, row, &config).extend(0.)),
                ))
                .with_child((
                    Text2d::new(number.to_string()),
                    TextColor(config.tile_text_color),
                    // an egg is widest just below its middle
                    Transform::from_xyz(0., -2., 1.),
                ));
        }
    }

    // also behind the score and the clock
    let edge = board_size(&config) / 2. + 15.;
    let panel = Rect::from_corners(-edge, edge + Vec2::Y * (HUD_HEIGHT + 10.));
    commands.spawn((
        OnBoard,
        Sprite::from_color(PANEL_COLOR, panel.size()),
        Transform::from_translation(panel.center().extend(PANEL_Z)),
    ));

    // All of these are 1x1 sprites behind the eggs, so their scale is their size in pixels.
    commands.spawn((
        Rectangle,
        Sprite::from_color(Color::srgba(0.2, 0.8, 0.7, 0.55), Vec2::ONE),
        Visibility::Hidden,
    ));
    commands.spawn((
        PrevRectangle,
        Sprite::from_color(Color::srgba(0.9, 0.8, 0.2, 0.3), Vec2::ONE),
        Visibility::Hidden,
    ));
    commands.spawn((
        CursorSprite,
        OnBoard,
        Sprite::from_color(Color::srgb(1., 0.88, 0.45), Vec2::ONE),
        Transform::from_scale(Vec2::splat(config.tile_size + config.tile_gap).extend(1.)),
        Visibility::Hidden,
    ));
}

fn show_popped_area(
    popped: On<TilesPoppedEvent>,
    config: Res<GameConfig>,
    prev_area: Single<(&mut Transform, &mut Visibility), With<PrevRectangle>>,
) {
    let (mut transform, mut visibility) = prev_area.into_inner();
    *transform = cover(area_rect(&popped.area, &config), PREV_RECTANGLE_Z);
    *visibility = Visibility::Visible;
}
