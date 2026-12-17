//! In a replay the strongest bot can be asked at any moment what it would do with the board. The
//! replay waits for as long as the answer is shown.

use std::time::Duration;

use bevy::prelude::*;

use crate::{
    game::{
        game_ui::board::conversions::area_rect,
        playing::TilesPoppedEvent,
        pointers::{player_color, OtherPointers, BOT},
        replay::{BoardReplaced, Playback},
        session::is_replay,
        squaregg::Area,
        view::View,
        GameState, InternalGameState,
    },
    menu::settings::GameConfig,
};

use super::{hand, list::strongest, plan::Plan, Bot};

pub fn advice_plugin(app: &mut App) {
    app.add_observer(ask)
        .add_observer(ask_again)
        .add_systems(
            Update,
            (
                think,
                show_moves.run_if(resource_exists_and_changed::<Advice>),
                turn_labels,
            )
                .chain()
                .run_if(is_replay)
                .run_if(in_state(GameState::Playing))
                .run_if(resource_exists::<Advice>),
        )
        .add_systems(
            Update,
            hide_moves
                .run_if(resource_removed::<Advice>)
                // the bot may already have something else to do afterwards
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            OnExit(GameState::Playing),
            (hide_moves, |mut commands: Commands| {
                commands.remove_resource::<Advice>();
            })
                .run_if(resource_exists::<Advice>),
        );
}

/// Pauses the replay for this.
#[derive(Event)]
pub struct AskBot;

/// The replay is paused for as long as there is one.
#[derive(Resource)]
pub struct Advice {
    plan: Plan,
    /// How often it was asked about this board.
    asked: usize,
    /// The moves that make the most points so far, once there are some.
    best: Option<Vec<TilesPoppedEvent>>,
    /// Whether those can still get better.
    is_done: bool,
    trouble: Option<String>,
    score: i32,
    /// What was made from here on in the round, and by whom.
    made: i32,
    player: &'static str,
    /// Scrubbing would ask about more boards than the bot can keep up with.
    wait: Timer,
}

/// The first answer should come at once, and then it gets better.
const THINK: [Duration; 3] = [
    Duration::from_millis(300),
    Duration::from_millis(1500),
    Duration::from_secs(5),
];
const BETWEEN_BOARDS: Duration = Duration::from_millis(120);
/// How many moves are shown.
const MOVES: usize = 4;

impl Advice {
    fn new(bot: &mut Bot, state: &InternalGameState, playback: &Playback) -> Self {
        let score = state.0.score;
        Self {
            plan: Plan::new(bot, strongest(), &state.0, THINK[0]),
            asked: 1,
            best: None,
            is_done: false,
            trouble: None,
            score,
            made: playback.score() - score,
            player: if playback.had_team() {
                "Your team"
            } else {
                "You"
            },
            wait: Timer::new(BETWEEN_BOARDS, TimerMode::Once),
        }
    }

    pub fn has_moves(&self) -> bool {
        self.best.as_ref().is_some_and(|best| !best.is_empty())
    }

    pub fn moves(&self) -> Vec<TilesPoppedEvent> {
        self.best.clone().unwrap_or_default()
    }

    pub fn text(&self) -> String {
        if let Some(trouble) = &self.trouble {
            return trouble.clone();
        }
        match self.best.as_deref() {
            None => "The bot is thinking...".to_string(),
            Some([]) => "The bot can't pop anything from here.".to_string(),
            Some([.., last]) => {
                let Self { player, made, .. } = self;
                let more = if self.is_done { "" } else { "..." };
                let points = last.score - self.score;
                format!("{player} made {made} from here, the bot would make {points}{more}")
            }
        }
    }
}

fn ask(
    _: On<AskBot>,
    mut commands: Commands,
    mut bot: NonSendMut<Bot>,
    state: Res<InternalGameState>,
    playback: Res<Playback>,
) {
    commands.insert_resource(Advice::new(&mut bot, &state, &playback));
}

/// Someone looks at another moment while it's paused.
fn ask_again(_: On<BoardReplaced>, advice: Option<ResMut<Advice>>, mut bot: NonSendMut<Bot>) {
    if let Some(mut advice) = advice {
        advice.asked = 0;
        advice.best = None;
        bot.stop();
    }
}

fn think(
    time: Res<Time<Real>>,
    state: Res<InternalGameState>,
    playback: Res<Playback>,
    mut bot: NonSendMut<Bot>,
    mut advice: ResMut<Advice>,
) {
    // it's only changed when there is something new to show
    let now = advice.bypass_change_detection();
    now.wait.tick(time.delta());
    if now.asked == 0 {
        if now.wait.is_finished() {
            *advice = Advice::new(&mut bot, &state, &playback);
        }
        return;
    }

    let trouble = bot.trouble(strongest());
    if trouble != now.trouble.as_deref() {
        advice.trouble = trouble.map(str::to_string);
        return;
    }
    if !now.plan.go_on(&mut bot) {
        return;
    }
    let points = |pops: &[TilesPoppedEvent]| pops.last().map_or(0, |last| last.score);
    let pops = std::mem::take(&mut advice.plan.pops);
    if points(&pops) >= points(advice.best.as_deref().unwrap_or_default()) {
        advice.best = Some(pops);
    }
    match THINK.get(advice.asked) {
        Some(longer) => {
            advice.asked += 1;
            advice.plan.think_longer(&mut bot, &state.0, *longer);
        }
        None => advice.is_done = true,
    }
}

/// Around one of the next moves.
#[derive(Component)]
struct MoveFrame;

#[derive(Component)]
struct MoveLabel;

const FRAME_WIDTH: f32 = 4.;
/// In front of the eggs, and behind the cursors.
pub const FRAME_Z: f32 = 300.;
const LABEL_SIZE: Vec2 = Vec2::new(22., 24.);

/// The first move is selected like a teammate would do it, and the ones after it get numbers.
fn show_moves(
    mut commands: Commands,
    advice: Res<Advice>,
    state: Res<InternalGameState>,
    config: Res<GameConfig>,
    mut pointers: ResMut<OtherPointers>,
    frames: Query<Entity, With<MoveFrame>>,
) {
    for frame in &frames {
        commands.entity(frame).despawn();
    }
    pointers.0.remove(&BOT);

    // the eggs are in other places once they have shuffled
    let mut game = state.0.clone();
    let best = advice.best.as_deref().unwrap_or_default().iter();
    let moves: Vec<_> = best
        .take(MOVES)
        .map_while(|next| {
            let popped = game.try_pop(&next.area)?;
            game.apply(&popped);
            Some(popped)
        })
        .collect();
    if let Some(first) = moves.first() {
        let pointer = hand::point(Vec2::ZERO, &first.area, 1., &config);
        pointers.0.insert(BOT, pointer);
    }
    for (index, popped) in moves.iter().enumerate() {
        let color = player_color(BOT).with_alpha(1. - 0.2 * index as f32);
        // moves often begin in the same corner, so the numbers take turns
        let side = [(-1., 1.), (1., 1.), (-1., -1.), (1., -1.)][index % 4];
        let corner = area_rect(&popped.area, &config).size() / 2. * Vec2::from(side);

        // the first ones are in front
        let z = FRAME_Z - 10. * index as f32;
        spawn_frame(&mut commands, &popped.area, color, z, &config)
            .insert(MoveFrame)
            .with_children(|frame| {
                frame
                    .spawn((
                        MoveLabel,
                        Sprite::from_color(player_color(BOT), LABEL_SIZE),
                        Transform::from_translation(corner.extend(1.)),
                    ))
                    .with_child((
                        Text2d::new((index + 1).to_string()),
                        TextFont::from_font_size(20.),
                        TextColor(Color::BLACK),
                        Transform::from_xyz(0., 0., 1.),
                    ));
            });
    }
}

/// Only the edges of an area, so that its eggs can be seen.
pub fn spawn_frame<'a>(
    commands: &'a mut Commands,
    area: &Area,
    color: Color,
    z: f32,
    config: &GameConfig,
) -> EntityCommands<'a> {
    let rect = area_rect(area, config);
    let half = (rect.size() - FRAME_WIDTH) / 2.;
    let (wide, high) = (
        Vec2::new(rect.width(), FRAME_WIDTH),
        Vec2::new(FRAME_WIDTH, rect.height() - 2. * FRAME_WIDTH),
    );
    let mut frame = commands.spawn((
        Visibility::default(),
        Transform::from_translation(rect.center().extend(z)),
    ));
    frame.with_children(|frame| {
        for (size, place) in [
            (wide, Vec2::Y * half.y),
            (wide, Vec2::NEG_Y * half.y),
            (high, Vec2::X * half.x),
            (high, Vec2::NEG_X * half.x),
        ] {
            frame.spawn((
                Sprite::from_color(color, size),
                Transform::from_translation(place.extend(0.)),
            ));
        }
    });
    frame
}

fn turn_labels(view: Res<View>, mut labels: Query<&mut Transform, With<MoveLabel>>) {
    for mut label in &mut labels {
        label.rotation = view.upright;
    }
}

fn hide_moves(
    mut commands: Commands,
    mut bot: NonSendMut<Bot>,
    mut pointers: ResMut<OtherPointers>,
    frames: Query<Entity, With<MoveFrame>>,
) {
    bot.stop();
    pointers.0.remove(&BOT);
    for frame in &frames {
        commands.entity(frame).despawn();
    }
}
