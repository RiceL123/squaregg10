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
    }],
};
/// The second area crosses the first one.
pub const COMBO: Demo = Demo {
    size: Vec2::new(3., 3.),
    eggs: &[
        (3, Vec2::new(1., 0.)),
        (1, Vec2::new(1., 1.)),
        (6, Vec2::new(1., 2.)),
        (8, Vec2::new(0., 1.)),
        (2, Vec2::new(2., 1.)),
    ],
    moves: &[
        Move {
            from: Vec2::new(1., 0.),
            to: Vec2::new(1., 2.),
            says: "",
            color: Color::WHITE,
        },
        Move {
            from: Vec2::new(0., 1.),
            to: Vec2::new(2., 1.),
            says: "COMBO +1",
            color: COMBO_COLOR,
        },
    ],
};

pub const SIZE: Vec2 = Vec2::new(200., 108.);
const BIGGEST_CELL: f32 = 50.;

// When everything happens in a move, in seconds.
const PRESS: f32 = 0.6;
const ARRIVE: f32 = 1.3;
const POP: f32 = 1.7;
const NEXT_MOVE: f32 = 2.4;
/// To look at what is left before it starts again.
const REST: f32 = 1.;
/// How long the eggs take to come back then.
const APPEAR: f32 = 0.25;

const SELECTED_SCALE: f32 = 1.27;
const FLIGHT: f32 = 0.7;
/// Per second, in cells.
const GRAVITY: f32 = 36.;
const WORDS_SIZE: f32 = 24.;
const WORDS_BACKING: Color = Color::srgba(0.05, 0.05, 0.07, 0.85);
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
        self.moves.len() as f32 * NEXT_MOVE + REST
    }

    /// The move that is being made, and since when. After the last one that just goes on.
    fn current(&self, age: f32) -> (usize, f32) {
        let index = ((age / NEXT_MOVE) as usize).min(self.moves.len() - 1);
        (index, age - index as f32 * NEXT_MOVE)
    }

    /// The first move that has this cell in its area pops what is there.
    fn popped_at(&self, cell: Vec2) -> f32 {
        let index = self
            .moves
            .iter()
            .position(|step| step.area().contains(cell + 0.5));
        index.map_or(f32::INFINITY, |index| index as f32 * NEXT_MOVE + POP)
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
    Words,
}

pub fn spawn(parent: &mut ChildSpawnerCommands<'_>, demo: &'static Demo, eggs: &EggImages) {
    let cell = BIGGEST_CELL.min(SIZE.y / demo.size.y);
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
                    board.spawn((
                        Part::Words,
                        Text::default(),
                        TextFont::from_font_size(WORDS_SIZE),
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
        Option<(&mut Text, &mut TextColor)>,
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
                        image.color.set_alpha(alpha);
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
                Part::Words => {
                    if let Some((mut text, mut color)) = words {
                        text.set_if_neq(Text::new(step.says));
                        color.set_if_neq(TextColor(step.color));
                    }
                    let grown = ((since - POP) / 0.2).clamp(0., 1.);
                    let scale = EaseFunction::BackOut.sample_clamped(grown);
                    (since >= POP && !step.says.is_empty())
                        .then(|| UiTransform::from_scale(Vec2::splat(scale)))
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
    use crate::game::squaregg::{combo_points, SUM_TARGET};

    #[test]
    fn every_move_pops_eggs_that_add_up() {
        for demo in [ADD_UP, AREA, COMBO] {
            for index in 0..demo.moves.len() {
                let pop = index as f32 * NEXT_MOVE + POP;
                let popped = demo.eggs.iter().filter(|egg| demo.popped_at(egg.1) == pop);
                assert_eq!(popped.map(|egg| egg.0).sum::<i32>(), SUM_TARGET);
            }
            assert!(demo
                .eggs
                .iter()
                .all(|egg| demo.popped_at(egg.1) < demo.seconds()));
        }
    }

    #[test]
    fn they_say_what_the_game_would_give() {
        assert_eq!(ADD_UP.moves[0].says, format!("+{}", ADD_UP.eggs.len()));
        let area = AREA.moves[0].area().size();
        assert_eq!(AREA.moves[0].says, format!("AREA +{}", area.x * area.y));
        assert_eq!(COMBO.moves[1].says, format!("COMBO +{}", combo_points(1)));
        let crossing = COMBO.moves[0].area().intersect(COMBO.moves[1].area());
        assert!(!crossing.is_empty());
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
