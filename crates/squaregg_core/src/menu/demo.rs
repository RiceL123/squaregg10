//! The examples in how to play: a finger selects some eggs, they pop, and then it starts again.

use bevy::prelude::*;

use crate::{
    eggs::EggImages,
    game::game_ui::{
        action_text::{AREA_COLOR, COMBO_COLOR},
        board::{PREV_AREA_COLOR, SELECTION_COLOR},
    },
    layout::Arranged,
};

pub fn demo_plugin(app: &mut App) {
    app.add_systems(Update, play);
}

/// A piece of the board. Positions are in cells from its top left.
pub struct Demo {
    size: Vec2,
    eggs: &'static [(i32, Vec2)],
    moves: &'static [Move],
}

/// Dragging from one cell to another, which pops what is in between.
struct Move {
    from: Vec2,
    to: Vec2,
    says: &'static str,
    color: Color,
    speed: f32,
}

pub const ADD_UP: Demo = Demo {
    size: Vec2::new(3., 1.),
    eggs: &[
        (3, Vec2::new(0., 0.)),
        (2, Vec2::new(1., 0.)),
        (5, Vec2::new(2., 0.)),
    ],
    moves: &[Move {
        from: Vec2::new(0., 0.),
        to: Vec2::new(2., 0.),
        says: "+3",
        color: Color::WHITE,
        speed: 1.,
    }],
};
pub const AREA: Demo = Demo {
    size: Vec2::new(3., 2.),
    eggs: &[(6, Vec2::new(2., 0.)), (4, Vec2::new(0., 1.))],
    moves: &[Move {
        from: Vec2::new(0., 1.),
        to: Vec2::new(2., 0.),
        says: "AREA +6",
        color: AREA_COLOR,
        speed: 1.,
    }],
};
/// Every area overlaps the one before it, which begins as a cross.
pub const COMBO: Demo = Demo {
    size: Vec2::new(6., 3.),
    eggs: &[
        (9, Vec2::new(0., 0.)),
        (3, Vec2::new(1., 0.)),
        (7, Vec2::new(2., 0.)),
        (7, Vec2::new(3., 0.)),
        (1, Vec2::new(4., 0.)),
        (4, Vec2::new(5., 0.)),
        (8, Vec2::new(0., 1.)),
        (1, Vec2::new(1., 1.)),
        (2, Vec2::new(2., 1.)),
        (2, Vec2::new(3., 1.)),
        (3, Vec2::new(4., 1.)),
        (5, Vec2::new(5., 1.)),
        (4, Vec2::new(0., 2.)),
        (6, Vec2::new(1., 2.)),
        (3, Vec2::new(2., 2.)),
        (6, Vec2::new(3., 2.)),
        (5, Vec2::new(4., 2.)),
        (8, Vec2::new(5., 2.)),
    ],
    moves: &[
        combo_move((1., 0.), (1., 2.), "", 1.5),
        combo_move((0., 1.), (2., 1.), "COMBO +1", 1.5),
        combo_move((2., 0.), (2., 2.), "COMBO +2", 2.),
        combo_move((0., 2.), (3., 2.), "COMBO +5", 2.4),
        combo_move((3., 1.), (4., 2.), "COMBO +8", 2.4),
        combo_move((4., 1.), (5., 0.), "COMBO +11", 2.4),
    ],
};

const fn combo_move(from: (f32, f32), to: (f32, f32), says: &'static str, speed: f32) -> Move {
    Move {
        from: Vec2::new(from.0, from.1),
        to: Vec2::new(to.0, to.1),
        says,
        color: COMBO_COLOR,
        speed,
    }
}

pub const SIZE: Vec2 = Vec2::new(200., 108.);
const BIGGEST_CELL: f32 = 50.;

// When everything happens in a move, in seconds if its speed is 1.
const PRESS: f32 = 0.6;
const ARRIVE: f32 = 1.3;
const POP: f32 = 1.7;
const NEXT_MOVE: f32 = 2.4;
/// To look at what is left before it starts again.
const REST: f32 = 1.4;
/// How long the eggs take to come back then.
const APPEAR: f32 = 0.25;

const SELECTED_SCALE: f32 = 1.27;
const FLIGHT: f32 = 0.7;
/// Per second, in cells.
const GRAVITY: f32 = 36.;
const WORDS_SIZE: f32 = 24.;
const WORDS_BACKING: Color = Color::srgba(0.05, 0.05, 0.07, WORDS_BACKING_ALPHA);
const WORDS_BACKING_ALPHA: f32 = 0.85;
/// How long they stay if there is another move, and how far they rise meanwhile.
const WORDS_SECONDS: f32 = 0.9;
const WORDS_RISE: f32 = 24.;
/// In cells, and beside the numbers, so that they can still be read.
const FINGER_SIZE: f32 = 0.4;
const FINGER_BESIDE: Vec2 = Vec2::new(0.2, 0.34);

impl Move {
    fn area(&self) -> Rect {
        cells_between(self.from, self.to)
    }

    /// Where the finger is, in cells.
    fn finger(&self, age: f32) -> Vec2 {
        let way = ((age - PRESS) / (ARRIVE - PRESS)).clamp(0., 1.);
        let way = EaseFunction::SineInOut.sample_clamped(way);
        self.from.lerp(self.to, way)
    }

    /// Like in the game it snaps to whole cells.
    fn selection(&self, age: f32) -> Option<Rect> {
        let reached = self.finger(age).round();
        (PRESS..POP)
            .contains(&age)
            .then(|| cells_between(self.from, reached))
    }
}

/// All of both cells and what is in between.
fn cells_between(a: Vec2, b: Vec2) -> Rect {
    Rect {
        min: a.min(b),
        max: a.max(b) + 1.,
    }
}

impl Demo {
    fn seconds(&self) -> f32 {
        self.starts_at(self.moves.len()) + REST
    }

    fn starts_at(&self, index: usize) -> f32 {
        let before = &self.moves[..index];
        before.iter().map(|step| NEXT_MOVE / step.speed).sum()
    }

    fn pops_at(&self, index: usize) -> f32 {
        self.starts_at(index) + POP / self.moves[index].speed
    }

    /// The move that is being made, and how far it is. After the last one that just goes on.
    fn current(&self, age: f32) -> (usize, f32) {
        let index = (1..self.moves.len())
            .take_while(|index| self.starts_at(*index) <= age)
            .count();
        let since = age - self.starts_at(index);
        (index, since * self.moves[index].speed)
    }

    /// The first move that has this cell in its area pops what is there.
    fn popped_at(&self, cell: Vec2) -> f32 {
        let index = self
            .moves
            .iter()
            .position(|step| step.area().contains(cell + 0.5));
        index.map_or(f32::INFINITY, |index| self.pops_at(index))
    }
}

#[derive(Component)]
struct Playing {
    demo: &'static Demo,
    cell: f32,
    age: f32,
}

#[derive(Component)]
enum Part {
    /// What is selected, and what popped last. Both are nodes of one cell that get stretched.
    Selection,
    LastArea,
    Egg(usize),
    Finger,
    /// What this move earned.
    Words(usize),
}

pub fn spawn(parent: &mut ChildSpawnerCommands<'_>, demo: &'static Demo, eggs: &EggImages) {
    let cell = (SIZE / demo.size).min_element().min(BIGGEST_CELL);
    let place = |position: Vec2, size: f32| Node {
        position_type: PositionType::Absolute,
        left: Val::Px(position.x),
        top: Val::Px(position.y),
        width: Val::Px(size),
        height: Val::Px(size),
        ..default()
    };

    parent
        .spawn(Arranged::new(|layout| Node {
            // the same for all of them where they are in line, so that the explanations are too
            width: Val::Px(SIZE.x),
            height: match layout.is_low() {
                true => Val::Px(SIZE.y),
                false => Val::Auto,
            },
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.,
            ..default()
        }))
        .with_children(|middle| {
            middle
                .spawn((
                    Playing {
                        demo,
                        cell,
                        age: 0.,
                    },
                    Node {
                        width: Val::Px(demo.size.x * cell),
                        height: Val::Px(demo.size.y * cell),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                ))
                .with_children(|board| {
                    for (part, color) in [
                        (Part::Selection, SELECTION_COLOR),
                        (Part::LastArea, PREV_AREA_COLOR),
                    ] {
                        let node = place(Vec2::ZERO, cell);
                        board.spawn((part, node, BackgroundColor(color), Visibility::Hidden));
                    }
                    for (index, (number, position)) in demo.eggs.iter().enumerate() {
                        let node = place(*position * cell, cell);
                        board.spawn((Part::Egg(index), node, eggs.image_node(*number)));
                    }
                    board.spawn((
                        Part::Finger,
                        Node {
                            border: UiRect::all(Val::Px(2.)),
                            border_radius: BorderRadius::MAX,
                            ..place(
                                Vec2::splat((1. - FINGER_SIZE) / 2. * cell),
                                FINGER_SIZE * cell,
                            )
                        },
                        BackgroundColor(Color::srgba(1., 1., 1., 0.55)),
                        BorderColor::all(Color::srgba(0., 0., 0., 0.7)),
                        Visibility::Hidden,
                    ));
                    for (index, step) in demo.moves.iter().enumerate() {
                        board.spawn((
                            Part::Words(index),
                            Text::new(step.says),
                            TextFont::from_font_size(WORDS_SIZE),
                            TextColor(step.color),
                            TextLayout::no_wrap(),
                            // yellow words on a yellow area would be hard to read
                            BackgroundColor(WORDS_BACKING),
                            Node {
                                position_type: PositionType::Absolute,
                                padding: UiRect::horizontal(Val::Px(8.)),
                                border_radius: BorderRadius::all(Val::Px(5.)),
                                ..default()
                            },
                            Visibility::Hidden,
                        ));
                    }
                });
        });
}

/// Only transforms and colours change, so that nothing has to be laid out again.
fn play(
    time: Res<Time>,
    mut demos: Query<(&mut Playing, &Children)>,
    mut parts: Query<(
        &Part,
        &mut UiTransform,
        &mut Visibility,
        Option<&mut ImageNode>,
        Option<(&mut TextColor, &mut BackgroundColor)>,
    )>,
) {
    for (mut playing, children) in &mut demos {
        playing.age = (playing.age + time.delta_secs()) % playing.demo.seconds();
        let Playing { demo, cell, age } = *playing;
        let (index, since) = demo.current(age);
        let step = &demo.moves[index];

        let mut parts = parts.iter_many_mut(children);
        while let Some(Ok((part, mut transform, mut visibility, image, words))) = parts.fetch_next()
        {
            // where it is now, or nothing if it isn't there
            let shown = match part {
                Part::Selection => step.selection(since).map(|area| stretched(area, cell)),
                Part::LastArea => {
                    let last = if since >= POP {
                        Some(index)
                    } else {
                        index.checked_sub(1)
                    };
                    last.map(|last| stretched(demo.moves[last].area(), cell))
                }
                Part::Egg(egg) => {
                    let position = demo.eggs[*egg].1;
                    let flying = age - demo.popped_at(position);
                    if let Some(mut image) = image {
                        let alpha = ((FLIGHT - flying) / (FLIGHT / 2.)).clamp(0., 1.);
                        // an image that changes is laid out again
                        if image.color.alpha() != alpha {
                            image.color.set_alpha(alpha);
                        }
                    }
                    if flying >= 0. {
                        (flying < FLIGHT).then(|| flight(*egg, flying, cell))
                    } else {
                        let selected = step
                            .selection(since)
                            .is_some_and(|area| area.contains(position + 0.5));
                        let appeared = EaseFunction::BackOut.sample_clamped((age / APPEAR).min(1.));
                        let scale = if selected { SELECTED_SCALE } else { appeared };
                        Some(UiTransform::from_scale(Vec2::splat(scale)))
                    }
                }
                Part::Finger => (since < POP).then(|| {
                    let position = (step.finger(since) + FINGER_BESIDE) * cell;
                    // it comes down onto the first egg
                    let up = 1. - (since / PRESS).min(1.);
                    UiTransform {
                        translation: Val2::px(position.x + 14. * up, position.y + 24. * up),
                        scale: Vec2::splat(1. + 0.6 * up),
                        ..default()
                    }
                }),
                Part::Words(of) => {
                    let since = age - demo.pops_at(*of);
                    let stays = of + 1 == demo.moves.len();
                    let gone = if stays { 0. } else { since / WORDS_SECONDS };
                    if let Some((mut color, mut backing)) = words {
                        let alpha = ((1. - gone) / 0.4).clamp(0., 1.);
                        color.set_if_neq(TextColor(color.0.with_alpha(alpha)));
                        let behind = backing.0.with_alpha(alpha * WORDS_BACKING_ALPHA);
                        backing.set_if_neq(BackgroundColor(behind));
                    }
                    let said = since >= 0. && gone < 1. && !demo.moves[*of].says.is_empty();
                    said.then(|| demo.words(*of, since, gone, cell))
                }
            };

            visibility.set_if_neq(match shown {
                Some(_) => Visibility::Inherited,
                None => Visibility::Hidden,
            });
            if let Some(shown) = shown {
                transform.set_if_neq(shown);
            }
        }
    }
}

impl Demo {
    /// In the middle of what popped, as long as that isn't too far to the side. Later ones are bigger.
    fn words(&self, index: usize, since: f32, gone: f32, cell: f32) -> UiTransform {
        let step = &self.moves[index];
        let size = 0.7 + 0.3 * (index + 1) as f32 / self.moves.len() as f32;
        let half_width = (step.says.len() as f32 * WORDS_SIZE * 0.6 / 2. + 8.) * size;
        let room = (SIZE.x / 2. - half_width).max(0.);
        let middle = (step.area().center() - self.size / 2.) * cell;
        let grown = EaseFunction::BackOut.sample_clamped((since / 0.15).min(1.));
        UiTransform {
            translation: Val2::px(middle.x.clamp(-room, room), middle.y - WORDS_RISE * gone),
            scale: Vec2::splat(size * grown),
            ..default()
        }
    }
}

/// Makes the cell in the top left cover this area.
fn stretched(area: Rect, cell: f32) -> UiTransform {
    let moved = (area.center() - 0.5) * cell;
    UiTransform {
        translation: Val2::px(moved.x, moved.y),
        scale: area.size(),
        ..default()
    }
}

/// Up and to one side or the other, and then down.
fn flight(egg: usize, seconds: f32, cell: f32) -> UiTransform {
    let side = [-2.5, 0.8, 1.2, -1.5][egg % 4];
    let up = [9., 11., 8.][egg % 3];
    let moved = Vec2::new(side, GRAVITY / 2. * seconds - up) * seconds * cell;
    UiTransform {
        translation: Val2::px(moved.x, moved.y),
        scale: Vec2::splat(1. + 0.6 * seconds),
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{
        playing::TilesPoppedEvent,
        session::Round,
        squaregg::{Area, Squaregg},
    };

    /// Plays it with the rules of the game.
    fn pops(demo: &Demo) -> Vec<TilesPoppedEvent> {
        let mut game = Squaregg::from_round(&Round::new(0));
        for number in game.board.iter_mut().flatten() {
            *number = None;
        }
        for (number, position) in demo.eggs {
            game.board[position.y as usize][position.x as usize] = Some(*number);
        }
        let pop = |step: &Move| {
            let area = Area::between(step.from.as_ivec2(), step.to.as_ivec2());
            let popped = game.try_pop(&area).expect("it doesn't add up to 10");
            game.apply(&popped);
            popped
        };
        demo.moves.iter().map(pop).collect()
    }

    #[test]
    fn they_say_what_the_game_gives() {
        assert_eq!(pops(&ADD_UP)[0].tiles.len(), 3);
        assert_eq!(ADD_UP.moves[0].says, "+3");
        let says = format!("AREA +{}", pops(&AREA)[0].area_points);
        assert_eq!(AREA.moves[0].says, says);

        for (index, popped) in pops(&COMBO).iter().enumerate().skip(1) {
            assert_eq!(popped.combo, index as i32);
            let says = format!("COMBO +{}", popped.combo_points);
            assert_eq!(COMBO.moves[index].says, says);
        }
    }

    #[test]
    fn eggs_pop_when_the_finger_is_lifted() {
        for demo in [ADD_UP, AREA, COMBO] {
            for (index, popped) in pops(&demo).iter().enumerate() {
                for tile in &popped.tiles {
                    let cell = Vec2::new(tile.col as f32, tile.row as f32);
                    assert_eq!(demo.popped_at(cell), demo.pops_at(index));
                }
                let (current, since) = demo.current(demo.pops_at(index) + 0.001);
                assert_eq!(current, index);
                assert!((since - POP).abs() < 0.01);
            }
        }
    }

    #[test]
    fn the_selection_ends_up_covering_the_area() {
        let step = &AREA.moves[0];
        assert_eq!(
            step.selection(PRESS),
            Some(cells_between(step.from, step.from))
        );
        assert_eq!(step.selection(POP - 0.01), Some(step.area()));
        assert_eq!(step.selection(POP), None);
    }
}
