//! A bot that plays along. It runs in the game of the player who brought it, and pops eggs like any
//! other player in the room.

use std::time::Duration;

use bevy::prelude::*;
use rand::RngExt;

use crate::{
    game::{
        bot::{hand, list::ListedBot, Bot},
        new_round,
        playing::{BoardCorrectedEvent, EggsShuffledEvent, TilesPoppedEvent},
        pointers::Pointer,
        squaregg::Area,
        GameState, InternalGameState,
    },
    menu::settings::GameConfig,
};

use super::{is_coop, receive, Connection, POINTER_INTERVAL};

pub fn teammate_plugin(app: &mut App) {
    app.init_resource::<Teammate>()
        .add_systems(
            OnEnter(GameState::Starting),
            start.after(new_round).run_if(is_coop).run_if(is_here),
        )
        .add_systems(
            Update,
            (
                play.after(receive)
                    .run_if(in_state(GameState::Playing))
                    .run_if(is_coop),
                leave_when_broken,
            )
                .chain()
                .run_if(is_here),
        )
        .add_systems(
            OnExit(GameState::Playing),
            (|mut bot: NonSendMut<Bot>| bot.stop())
                .run_if(is_coop)
                .run_if(is_here),
        )
        .add_observer(notice_pop)
        .add_observer(notice_shuffle)
        .add_observer(notice_correction);
}

/// How often it pops something.
#[derive(Clone, Copy, Default)]
pub enum Speed {
    #[default]
    Slow,
    Normal,
    Fast,
}

impl Speed {
    pub fn name(self) -> &'static str {
        match self {
            Speed::Slow => "slow",
            Speed::Normal => "normal",
            Speed::Fast => "fast",
        }
    }

    /// After the fastest comes the slowest again.
    pub fn next(self) -> Self {
        match self {
            Speed::Slow => Speed::Normal,
            Speed::Normal => Speed::Fast,
            Speed::Fast => Speed::Slow,
        }
    }

    fn pause(self) -> Duration {
        Duration::from_millis(match self {
            Speed::Slow => 5000,
            Speed::Normal => 2500,
            Speed::Fast => 1000,
        })
    }
}

/// Nobody is perfectly regular.
const IRREGULAR: std::ops::Range<f32> = 0.7..1.3;
const SHORTEST_THINK: Duration = Duration::from_millis(100);

#[derive(Resource, Default)]
pub struct Teammate {
    /// `None` if nobody brought one.
    pub bot: Option<&'static ListedBot>,
    pub speed: Speed,
    /// Why it's gone, for the player.
    pub trouble: Option<String>,
    turn: Turn,
}

/// What it's doing in the round.
#[derive(Default)]
struct Turn {
    /// Where its cursor was after the last pop.
    place: Vec2,
    /// Since it began to move from there, once it does.
    reaching: Option<(Area, Duration)>,
    next: Option<Area>,
    asked: bool,
    /// Between the last pop and the next one, and how much of that is left.
    pause: Duration,
    left: Duration,
    /// What it popped last, until everyone's board shows that.
    popped: Option<Area>,
    /// What happened on the board since the bot last heard about it: whose pops, and other changes.
    pops: Vec<bool>,
    corrected: bool,
    last_pointer: (Duration, Pointer),
}

impl Turn {
    fn rest(&mut self, speed: Speed) {
        self.pause = speed.pause().mul_f32(rand::rng().random_range(IRREGULAR));
        self.left = self.pause;
    }
}

fn is_here(teammate: Res<Teammate>) -> bool {
    teammate.bot.is_some()
}

/// It can already think during the countdown.
fn start(mut teammate: ResMut<Teammate>, mut bot: NonSendMut<Bot>, state: Res<InternalGameState>) {
    let speed = teammate.speed;
    if let Some(who) = teammate.bot {
        bot.start(who, &state.0, speed.pause());
        teammate.turn = Turn::default();
        teammate.turn.rest(speed);
    }
}

fn notice_pop(popped: On<TilesPoppedEvent>, mut teammate: ResMut<Teammate>) {
    let turn = &mut teammate.turn;
    let own = turn.popped.as_ref() == Some(&popped.area);
    if own {
        turn.popped = None;
    }
    turn.pops.push(own);
}

fn notice_shuffle(_: On<EggsShuffledEvent>, mut teammate: ResMut<Teammate>) {
    teammate.turn.corrected = true;
}

fn notice_correction(_: On<BoardCorrectedEvent>, mut teammate: ResMut<Teammate>) {
    teammate.turn.corrected = true;
}

fn play(
    mut teammate: ResMut<Teammate>,
    mut bot: NonSendMut<Bot>,
    mut connection: NonSendMut<Connection>,
    state: Res<InternalGameState>,
    config: Res<GameConfig>,
    time: Res<Time<Real>>,
) {
    let (Some(who), Some(transport)) = (teammate.bot, &mut connection.0) else {
        return;
    };
    let speed = teammate.speed;
    let game = &state.0;
    let turn = &mut teammate.turn;
    turn.left = turn.left.saturating_sub(time.delta());

    let pops = std::mem::take(&mut turn.pops);
    if std::mem::take(&mut turn.corrected) || pops.len() > 1 {
        bot.start(who, game, speed.pause());
        (turn.next, turn.asked) = (None, false);
    } else if let [own] = pops[..] {
        bot.popped(game, own);
        (turn.next, turn.asked) = (None, false);
    }

    // someone else may have been faster
    let possible = |area: &Area| game.try_pop(area).map(|popped| popped.area);
    let reach = hand::reach(turn.pause);
    let mut pointer = Pointer::new(turn.place, None);
    if let Some((area, since)) = turn
        .reaching
        .take()
        .filter(|(area, _)| possible(area).is_some())
    {
        let since = since + time.delta();
        let progress = since.as_secs_f32() / reach.as_secs_f32();
        pointer = hand::point(turn.place, &area, progress.min(1.), &config);
        if progress < 1. {
            turn.reaching = Some((area, since));
        } else {
            turn.place = pointer.position();
            pointer.selection = None;
            transport.pop_as_bot(&area);
            turn.popped = Some(area);
            turn.asked = false;
            turn.rest(speed);
        }
    } else if !turn.asked {
        bot.suggest(turn.left.saturating_sub(reach).max(SHORTEST_THINK));
        turn.asked = true;
    } else if let Some(answer) = bot.answer() {
        // if there are none it waits for the board to change
        turn.next = answer.moves.iter().find_map(possible);
        if turn.next.is_none() && !answer.moves.is_empty() {
            bot.give_up_impossible();
        }
    }
    if turn.reaching.is_none() && turn.left <= reach {
        turn.reaching = turn.next.take().map(|area| (area, Duration::ZERO));
    }

    let (last, shown) = turn.last_pointer;
    let changed_selection = shown.selection.is_some() != pointer.selection.is_some();
    let is_due = shown != pointer && time.elapsed() - last > POINTER_INTERVAL;
    if changed_selection || is_due {
        turn.last_pointer = (time.elapsed(), pointer);
        transport.point_as_bot(pointer);
    }
}

fn leave_when_broken(
    mut teammate: ResMut<Teammate>,
    bot: NonSend<Bot>,
    mut connection: NonSendMut<Connection>,
) {
    if let Some(trouble) = teammate.bot.and_then(|who| bot.trouble(who)) {
        teammate.bot = None;
        teammate.trouble = Some(trouble.to_string());
        if let Some(transport) = &mut connection.0 {
            transport.bring_bot(false);
        }
    }
}
