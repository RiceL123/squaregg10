use bevy::prelude::*;
use conversions::{area_rect, cover};
use input::CursorSprite;

use crate::appearance::Appearance;
use crate::game::playing::{BoardCorrectedEvent, EggsShuffledEvent, TilesPoppedEvent};
use crate::game::pointers::player_color;
use crate::game::replay::BoardReplaced;
use crate::game::session::{Mode, Session};
use crate::game::squaregg::Area;
use crate::game::versus::VersusPlayers;
use crate::game::GameState;
use crate::game::InternalGameState;
use crate::menu::settings::GameConfig;
use crate::sfx::Sfx;

pub mod conversions;
pub mod hint;
pub mod input;
mod tiles;

pub fn board_plugin(app: &mut App) {
    // if board_setup scheduled on OnEnter(SystemState::Playing), tiles might render previous board
    app.add_systems(OnEnter(GameState::Playing), (board_setup, last_area_setup))
        .add_systems(
            Update,
            last_area_setup
                .run_if(resource_changed::<Appearance>)
                .run_if(in_state(GameState::Playing)),
        )
        .add_plugins((input::input_plugin, hint::hint_plugin, tiles::tiles_plugin))
        .add_observer(pop_tiles)
        .add_observer(shuffle_eggs)
        .add_observer(correct_board)
        .add_observer(show_popped_area)
        .add_observer(show_last_area);
}

/// The current selection.
#[derive(Component)]
#[require(DespawnOnExit::<GameState>(GameState::Playing))]
struct Rectangle;

/// The area that was popped last, which the next one has to touch for a combo.
#[derive(Component)]
#[require(DespawnOnExit::<GameState>(GameState::Playing))]
struct PrevRectangle;

pub const SELECTION_COLOR: Color = Color::srgba(0.2, 0.8, 0.7, 0.55);
pub const PREV_AREA_COLOR: Color = Color::srgba(0.9, 0.8, 0.2, 0.55);

const CURSOR_Z: f32 = -1.;
const PREV_RECTANGLE_Z: f32 = -2.;
const RECTANGLE_Z: f32 = -3.;

fn board_setup(
    mut commands: Commands,
    config: Res<GameConfig>,
    session: Res<Session>,
    versus: Res<VersusPlayers>,
) {
    // in versus, the others see the selection in this colour too
    let selection_color = match session.mode {
        Mode::Versus => player_color(versus.own_number).with_alpha(0.55),
        _ => SELECTION_COLOR,
    };

    // All of these are 1x1 sprites behind the eggs, so their scale is their size in pixels.
    commands.spawn((
        Rectangle,
        Sprite::from_color(selection_color, Vec2::ONE),
        Visibility::Hidden,
    ));
    commands.spawn((
        CursorSprite,
        DespawnOnExit(GameState::Playing),
        Sprite::from_color(Color::srgb(1., 0.88, 0.45), Vec2::ONE),
        Transform::from_scale(Vec2::splat(config.tile_size + config.tile_gap).extend(1.)),
        Visibility::Hidden,
    ));
}

/// Also when the player changes their mind about seeing it.
fn last_area_setup(
    mut commands: Commands,
    appearance: Res<Appearance>,
    config: Res<GameConfig>,
    internal_game_state: Res<InternalGameState>,
    before: Query<Entity, With<PrevRectangle>>,
) {
    for rectangle in &before {
        commands.entity(rectangle).despawn();
    }
    if !appearance.last_area {
        return;
    }
    let (mut transform, mut visibility) = (Transform::default(), Visibility::Hidden);
    let area = &internal_game_state.0.prev_area;
    place_last_area(area, &config, &mut transform, &mut visibility);
    commands.spawn((
        PrevRectangle,
        Sprite::from_color(PREV_AREA_COLOR, Vec2::ONE),
        transform,
        visibility,
    ));
}

fn pop_tiles(
    popped: On<TilesPoppedEvent>,
    mut internal_game_state: ResMut<InternalGameState>,
    mut sfx: MessageWriter<Sfx>,
) {
    internal_game_state.0.apply(&popped);

    if popped.late {
        return;
    }
    sfx.write(Sfx::Pop);
    if popped.combo > 0 {
        sfx.write(Sfx::Combo(popped.combo));
    }
}

fn shuffle_eggs(
    shuffled: On<EggsShuffledEvent>,
    mut internal_game_state: ResMut<InternalGameState>,
    mut sfx: MessageWriter<Sfx>,
) {
    internal_game_state.0.shuffle(&shuffled);
    sfx.write(Sfx::Move);
}

/// Someone else was faster, so some eggs come back.
fn correct_board(
    corrected: On<BoardCorrectedEvent>,
    mut internal_game_state: ResMut<InternalGameState>,
    config: Res<GameConfig>,
    mut prev_area: Query<(&mut Transform, &mut Visibility), With<PrevRectangle>>,
) {
    internal_game_state.0.correct(&corrected);

    for (mut transform, mut visibility) in &mut prev_area {
        place_last_area(&corrected.area, &config, &mut transform, &mut visibility);
    }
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

fn show_last_area(
    _: On<BoardReplaced>,
    internal_game_state: Res<InternalGameState>,
    config: Res<GameConfig>,
    prev_area: Single<(&mut Transform, &mut Visibility), With<PrevRectangle>>,
) {
    let (mut transform, mut visibility) = prev_area.into_inner();
    let area = &internal_game_state.0.prev_area;
    place_last_area(area, &config, &mut transform, &mut visibility);
}

fn place_last_area(
    area: &Area,
    config: &GameConfig,
    transform: &mut Transform,
    visibility: &mut Visibility,
) {
    if *area == Area::default() {
        *visibility = Visibility::Hidden;
        return;
    }
    *transform = cover(area_rect(area, config), PREV_RECTANGLE_Z);
    *visibility = Visibility::Visible;
}
