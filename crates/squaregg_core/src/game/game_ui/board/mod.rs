use animate_tiles::StartTileAnimationEvent;
use bevy::prelude::*;
use conversions::{area_rect, cell_center, cover};
use input::CursorSprite;

use crate::despawn_screen;
use crate::eggs::{relative_size, EggImages};
use crate::game::coop::CoopPlayers;
use crate::game::playing::TilesPoppedEvent;
use crate::game::pointers::player_color;
use crate::game::session::{Mode, Session};
use crate::game::squaregg::{Position, COLS, ROWS};
use crate::game::GameState;
use crate::game::InternalGameState;
use crate::menu::settings::GameConfig;
use crate::sfx::Sfx;

mod animate_tiles;
pub mod conversions;
mod input;

pub fn board_plugin(app: &mut App) {
    // if board_setup scheduled on OnEnter(SystemState::Playing), tiles might render previous board
    app.add_systems(OnEnter(GameState::Playing), board_setup)
        .add_systems(OnExit(GameState::Playing), despawn_screen::<OnBoard>)
        .add_plugins((input::input_plugin, animate_tiles::animate_plugin))
        .add_observer(pop_tiles)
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

pub const SELECTION_COLOR: Color = Color::srgba(0.2, 0.8, 0.7, 0.55);
pub const PREV_AREA_COLOR: Color = Color::srgba(0.9, 0.8, 0.2, 0.55);

/// The egg art is square with the egg filling its height, so this is the egg's height.
const EGG_SIZE: f32 = 44.;

impl Tile {
    /// Eggs that overlap need a depth of their own, or it is up to chance which one is in front.
    fn depth(&self) -> f32 {
        (self.row * COLS as i32 + self.col) as f32 / (ROWS * COLS) as f32
    }
}

/// Numbers are this far in front of their egg, so a selected egg also covers its neighbours'.
const NUMBER_Z: f32 = 1.;
const SELECTED_Z: f32 = 3.;
const FLYING_Z: f32 = 100.;

const CURSOR_Z: f32 = -1.;
const PREV_RECTANGLE_Z: f32 = -2.;
const RECTANGLE_Z: f32 = -3.;

fn board_setup(
    mut commands: Commands,
    internal_game_state: Res<InternalGameState>,
    config: Res<GameConfig>,
    eggs: Res<EggImages>,
    session: Res<Session>,
    coop: Res<CoopPlayers>,
) {
    for (row, numbers) in internal_game_state.0.board.iter().enumerate() {
        for (col, number) in numbers.iter().enumerate() {
            let Some(number) = number else { continue };
            let (row, col) = (row as i32, col as i32);
            let size = EGG_SIZE * relative_size(*number);

            let tile = Tile { row, col, size };
            commands
                .spawn((
                    eggs.sprite(*number, size),
                    Transform::from_translation(
                        cell_center(col, row, &config).extend(tile.depth()),
                    ),
                    tile,
                ))
                .with_child((
                    Text2d::new(number.to_string()),
                    TextColor(config.tile_text_color),
                    // an egg is widest just below its middle
                    Transform::from_xyz(0., -2., NUMBER_Z),
                ));
        }
    }

    // in co-op, teammates see the selection in this colour too
    let selection_color = match session.mode {
        Mode::Coop => player_color(coop.own_number).with_alpha(0.55),
        _ => SELECTION_COLOR,
    };

    // All of these are 1x1 sprites behind the eggs, so their scale is their size in pixels.
    commands.spawn((
        Rectangle,
        Sprite::from_color(selection_color, Vec2::ONE),
        Visibility::Hidden,
    ));
    commands.spawn((
        PrevRectangle,
        Sprite::from_color(PREV_AREA_COLOR, Vec2::ONE),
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

fn pop_tiles(
    popped: On<TilesPoppedEvent>,
    mut internal_game_state: ResMut<InternalGameState>,
    tiles: Query<(Entity, &Transform, &Tile)>,
    mut animations: MessageWriter<StartTileAnimationEvent>,
    mut sfx: MessageWriter<Sfx>,
) {
    internal_game_state.0.apply(&popped);

    if !popped.late {
        sfx.write(Sfx::Pop);
        if popped.combo > 0 {
            sfx.write(Sfx::Combo(popped.combo));
        }
    }

    let is_popped = |tile: &Tile| {
        let position = Position {
            row: tile.row as usize,
            col: tile.col as usize,
        };
        popped.tiles.contains(&position)
    };
    animations.write(StartTileAnimationEvent(
        tiles
            .iter()
            .filter(|(_, _, tile)| is_popped(tile))
            .map(|(entity, transform, _)| (entity, *transform))
            .collect(),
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
