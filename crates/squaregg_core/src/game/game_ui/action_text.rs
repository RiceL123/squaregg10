//! Words that jump out of the board and fade away: what a pop earned, and the start of the round.

use bevy::prelude::*;

use crate::{
    appearance::{Appearance, WrongSums},
    game::{
        playing::{EggsShuffledEvent, SelectionRejected, TilesPoppedEvent},
        puzzle::PuzzleSolved,
        replay::BoardReplaced,
        session::Session,
        squaregg::SUM_TARGET,
        view::View,
        GameState, InternalGameState,
    },
    menu::settings::GameConfig,
    sfx::Sfx,
    SystemState,
};

use super::board::conversions::area_rect;

pub fn action_text_plugin(app: &mut App) {
    app.add_observer(show_pop)
        .add_observer(show_shuffle)
        .add_observer(show_rejected)
        .add_observer(show_solved)
        .add_observer(clear)
        .add_systems(OnEnter(GameState::Playing), show_go)
        .add_systems(Update, animate);
}

#[derive(Component)]
#[require(DespawnOnExit::<SystemState>(SystemState::Game))]
struct ActionText {
    age: f32,
    start: Vec2,
    /// How far it is above that.
    above: f32,
    half_width: f32,
}

#[derive(Component)]
struct RejectedText;

const SECONDS: f32 = 1.2;
const RISE: f32 = 50.;
/// In front of the eggs, including the ones flying away.
const Z: f32 = 700.;

pub const AREA_COLOR: Color = Color::srgb(1., 0.88, 0.3);
pub const COMBO_COLOR: Color = Color::srgb(1., 0.62, 0.23);
/// All of the font's letters are this wide, relative to their size.
const LETTER_WIDTH: f32 = 0.6;
const BACKING_COLOR: Color = Color::srgba(0.05, 0.05, 0.07, BACKING_ALPHA);
const BACKING_ALPHA: f32 = 0.8;
const REJECTED_COLOR: Color = Color::srgb(1., 0.42, 0.36);
const GO_COLOR: Color = Color::srgb(0.45, 0.95, 0.6);
/// The words that a puzzle begins and ends with have to fit on a phone held upright.
const PUZZLE_SIZE: f32 = 90.;
const SHUFFLE_SIZE: f32 = 76.;
const GO_SIZE: f32 = 160.;
/// What a pop earned comes in these sizes only. Every size of text needs its letters drawn into a texture
/// of its own, which takes a slow phone so long that the game stood still when the eggs should have flown.
const WORD_SIZES: [f32; 3] = [36., 46., 56.];
const WORD_LETTERS: &str = "AREA COMBO 0123456789+<>";
/// All of the sizes, with the letters that are used in them, to draw them before they are needed.
pub const LETTERS: [(f32, &str); 6] = [
    (WORD_SIZES[0], WORD_LETTERS),
    (WORD_SIZES[1], WORD_LETTERS),
    (WORD_SIZES[2], WORD_LETTERS),
    (SHUFFLE_SIZE, "SHUFFLE!"),
    (PUZZLE_SIZE, "GET SOLVED 0123456789!"),
    (GO_SIZE, "GO!"),
];
const SHUFFLE_COLOR: Color = Color::srgb(0.5, 0.8, 1.);

/// The closest one that there are letters for.
fn word_size(size: f32) -> f32 {
    let further = |a: &f32, b: &f32| (a - size).abs().total_cmp(&(b - size).abs());
    WORD_SIZES.into_iter().min_by(further).unwrap_or(size)
}

fn spawn(
    commands: &mut Commands,
    text: String,
    color: Color,
    size: f32,
    start: Vec2,
    above: f32,
) -> Entity {
    let font = TextFont {
        font_size: FontSize::Px(size),
        ..default()
    };
    commands
        .spawn((
            ActionText {
                age: 0.,
                start,
                above,
                half_width: text.len() as f32 * size * LETTER_WIDTH / 2.,
            },
            Text2d::new(text.clone()),
            font.clone(),
            TextColor(color),
            Transform::from_scale(Vec3::splat(0.)),
        ))
        // An outline, to be readable on top of the eggs. Text2dShadow would have the same depth as its
        // text, and sometimes end up in front of it.
        .with_children(|outline| {
            for (x, y) in [(-2., -2.), (-2., 2.), (2., 2.), (2., -3.)] {
                outline.spawn((
                    Text2d::new(text.clone()),
                    font.clone(),
                    TextColor(Color::BLACK),
                    Transform::from_xyz(x, y, -1.),
                ));
            }
        })
        .id()
}

fn show_pop(
    popped: On<TilesPoppedEvent>,
    mut commands: Commands,
    config: Res<GameConfig>,
    appearance: Res<Appearance>,
) {
    if popped.late {
        return;
    }
    let center = area_rect(&popped.area, &config).center();

    // bigger areas and longer combos get bigger words
    let size = word_size(32. + popped.area_points.min(20) as f32);
    if appearance.area_text {
        let text = format!("AREA +{}", popped.area_points);
        spawn(&mut commands, text, AREA_COLOR, size, center, 0.);
    }

    if popped.combo > 0 && appearance.combo_text {
        let combo_size = word_size(38. + 2. * popped.combo.min(10) as f32);
        let text = format!("{} COMBO +{}", popped.combo, popped.combo_points);
        let above = match appearance.area_text {
            true => (size + combo_size) * 0.6,
            false => 0.,
        };
        spawn(&mut commands, text, COMBO_COLOR, combo_size, center, above);
    }
}

fn show_shuffle(_: On<EggsShuffledEvent>, mut commands: Commands) {
    let text = "SHUFFLE!".to_string();
    spawn(
        &mut commands,
        text,
        SHUFFLE_COLOR,
        SHUFFLE_SIZE,
        Vec2::ZERO,
        0.,
    );
}

fn rejected_text(sum: i32, wrong_sums: WrongSums) -> Option<String> {
    let sign = if sum < SUM_TARGET { '<' } else { '>' };
    match wrong_sums {
        WrongSums::Compared => Some(format!("{sum} {sign} {SUM_TARGET}")),
        WrongSums::Sum => Some(sum.to_string()),
        WrongSums::Nothing => None,
    }
}

/// Says what was wrong with a selection, such as "7 < 10".
fn show_rejected(
    rejected: On<SelectionRejected>,
    mut commands: Commands,
    config: Res<GameConfig>,
    appearance: Res<Appearance>,
    shown: Query<Entity, With<RejectedText>>,
) {
    // a few quick tries in the same place would be impossible to read
    for entity in &shown {
        commands.entity(entity).despawn();
    }

    let Some(text) = rejected_text(rejected.sum, appearance.wrong_sums) else {
        return;
    };
    let center = area_rect(&rejected.area, &config).center();
    let size = WORD_SIZES[0];
    let width = text.len() as f32 * size * LETTER_WIDTH;
    let entity = spawn(&mut commands, text, REJECTED_COLOR, size, center, 0.);
    commands
        .entity(entity)
        .insert(RejectedText)
        // numbers on top of numbers would be hard to read
        .with_child((
            Sprite::from_color(BACKING_COLOR, Vec2::new(width + 20., size * 1.15)),
            Transform::from_xyz(0., 0., -2.),
        ));
}

/// What they were about isn't there any more.
fn clear(_: On<BoardReplaced>, mut commands: Commands, texts: Query<Entity, With<ActionText>>) {
    for entity in &texts {
        commands.entity(entity).despawn();
    }
}

fn show_go(
    mut commands: Commands,
    session: Res<Session>,
    appearance: Res<Appearance>,
    mut sfx: MessageWriter<Sfx>,
) {
    let (text, size) = match session.mode.puzzle() {
        Some(id) => (format!("GET {}!", id.puzzle().goal), PUZZLE_SIZE),
        None => ("GO!".to_string(), GO_SIZE),
    };
    if appearance.go {
        spawn(&mut commands, text, GO_COLOR, size, Vec2::ZERO, 0.);
    }
    sfx.write(Sfx::Go);
}

/// How far above the middle of the board words don't cover what a pop here earned.
fn away_from(center: Vec2, view: &View) -> f32 {
    match view.to_screen(center).y < -60. {
        true => 130.,
        false => -200.,
    }
}

fn show_solved(
    _: On<PuzzleSolved>,
    mut commands: Commands,
    view: Res<View>,
    config: Res<GameConfig>,
    internal_game_state: Res<InternalGameState>,
) {
    let last = area_rect(&internal_game_state.0.prev_area, &config).center();
    let above = away_from(last, &view);
    let text = "SOLVED!".to_string();
    spawn(
        &mut commands,
        text,
        GO_COLOR,
        PUZZLE_SIZE,
        Vec2::ZERO,
        above,
    );
}

fn animate(
    mut commands: Commands,
    time: Res<Time>,
    view: Res<View>,
    mut texts: Query<(Entity, &mut ActionText, &mut Transform, &Children)>,
    mut colors: Query<&mut TextColor>,
    mut backings: Query<&mut Sprite>,
) {
    for (entity, mut text, mut transform, shadow) in &mut texts {
        text.age += time.delta_secs();
        let progress = text.age / SECONDS;
        if progress >= 1. {
            commands.entity(entity).despawn();
            continue;
        }

        // overshoots a little before it settles
        let scale = EaseFunction::BackOut.sample_clamped((progress / 0.2).min(1.));
        let rise = RISE * EaseFunction::CubicOut.sample_clamped(progress);
        let mut position = view.to_screen(text.start) + Vec2::Y * (text.above + rise);
        // near the side of a narrow screen it would be cut off
        let room = (view.size.x / 2. - text.half_width).max(0.);
        position.x = position.x.clamp(-room, room);
        transform.translation = view.to_world(position).extend(Z);
        transform.rotation = view.upright;
        transform.scale = Vec3::new(scale, scale, 1.);

        let alpha = ((1. - progress) / 0.4).min(1f32);
        for entity in std::iter::once(entity).chain(shadow.iter()) {
            if let Ok(mut color) = colors.get_mut(entity) {
                color.set_if_neq(TextColor(color.0.with_alpha(alpha)));
            }
            // a sprite that changes gets a new material
            let alpha = alpha * BACKING_ALPHA;
            if let Ok(mut backing) = backings.get_mut(entity) {
                if backing.color.alpha() != alpha {
                    backing.color.set_alpha(alpha);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_only_come_in_sizes_that_there_are_letters_for() {
        for points in 0..=20 {
            assert!(WORD_SIZES.contains(&word_size(32. + points as f32)));
        }
        assert_eq!(word_size(33.), WORD_SIZES[0]);
        assert_eq!(word_size(58.), WORD_SIZES[2]);

        let has_letters = |size: f32, text: &str| {
            let (_, letters) = LETTERS.iter().find(|(of, _)| *of == size).unwrap();
            text.chars().all(|letter| letters.contains(letter))
        };
        for size in WORD_SIZES {
            for text in ["AREA +1234567890", "7 COMBO +14", "7 < 10", "12 > 10"] {
                assert!(has_letters(size, text), "{text}");
            }
        }
        assert!(has_letters(SHUFFLE_SIZE, "SHUFFLE!"));
        assert!(has_letters(PUZZLE_SIZE, "GET 1234567890!"));
        assert!(has_letters(PUZZLE_SIZE, "SOLVED!"));
        assert!(has_letters(GO_SIZE, "GO!"));
    }

    #[test]
    fn a_wrong_sum_says_as_much_as_the_player_wants() {
        for (sum, compared) in [(7, "7 < 10"), (12, "12 > 10")] {
            let text = |wrong_sums| rejected_text(sum, wrong_sums);
            assert_eq!(text(WrongSums::Compared).as_deref(), Some(compared));
            assert_eq!(text(WrongSums::Sum), Some(sum.to_string()));
            assert_eq!(text(WrongSums::Nothing), None);
        }
    }
}
