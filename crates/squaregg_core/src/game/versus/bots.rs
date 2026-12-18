//! The bots in the slots of a room. Each one runs in the game of the player who put it there, and pops
//! eggs like any other player in the room.

use std::{collections::HashMap, time::Duration};

use bevy::prelude::*;
use rand::RngExt;

use crate::{
    game::{
        bot::{
            hand,
            list::{find_bot, ListedBot},
            Bot,
        },
        new_round,
        playing::{BoardCorrectedEvent, EggsShuffledEvent, TilesPoppedEvent},
        pointers::{Pointer, BOT},
        squaregg::Area,
        GameState, InternalGameState,
    },
    menu::settings::GameConfig,
};

use super::{is_versus, receive, Connection, VersusPlayers, POINTER_INTERVAL};

pub fn bots_plugin(app: &mut App) {
    app.init_resource::<BotSettings>()
        .init_non_send::<SlotBots>()
        // what they say is known before anything asks for it
        .add_systems(PreUpdate, tick)
        .add_systems(
            OnEnter(GameState::Starting),
            start.after(new_round).run_if(is_versus),
        )
        .add_systems(
            Update,
            (
                follow_slots,
                play.run_if(in_state(GameState::Playing)).run_if(is_versus),
                leave_when_broken,
            )
                .chain()
                .after(receive),
        )
        .add_systems(OnExit(GameState::Playing), stop.run_if(is_versus))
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
            Speed::Slow => "Slow",
            Speed::Normal => "Normal",
            Speed::Fast => "Fast",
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

/// For the bots that this player put in slots.
#[derive(Resource, Default)]
pub struct BotSettings {
    /// By their random numbers. Each one starts out slow.
    speeds: HashMap<u32, Speed>,
    /// Why one of them is gone, for the player.
    pub trouble: Option<String>,
}

impl BotSettings {
    pub fn speed(&self, bot: u32) -> Speed {
        self.speeds.get(&bot).copied().unwrap_or_default()
    }

    /// After the fastest comes the slowest again.
    pub fn change_speed(&mut self, bot: u32) {
        self.speeds.insert(bot, self.speed(bot).next());
    }

    /// When this player leaves the room, and their bots with them.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

/// The ones that run here. Not a resource, as what a browser runs a bot in has to stay on one thread.
#[derive(Default)]
pub struct SlotBots(Vec<SlotBot>);

impl SlotBots {
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

struct SlotBot {
    /// Its random number in the room.
    id: u32,
    who: &'static ListedBot,
    bot: Bot,
    turn: Turn,
}

/// What it's doing in the round.
#[derive(Default)]
struct Turn {
    /// It knows the board of this round.
    started: bool,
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

fn tick(mut bots: NonSendMut<SlotBots>, time: Res<Time<Real>>) {
    for slot_bot in &mut bots.0 {
        slot_bot.bot.tick(time.delta());
    }
}

/// Loads the bots that the room says run here, and ends the ones that left.
fn follow_slots(players: Res<VersusPlayers>, mut bots: NonSendMut<SlotBots>) {
    if !players.is_changed() {
        return;
    }
    let here = players.players.iter();
    let wanted: Vec<_> = here
        .filter_map(|player| Some((player.runs_here?, find_bot(player.bot.as_deref()?)?)))
        .collect();
    bots.0
        .retain(|bot| wanted.iter().any(|(id, _)| *id == bot.id));
    for (id, who) in wanted {
        match bots.0.iter_mut().find(|bot| bot.id == id) {
            Some(bot) if bot.who != who => {
                bot.who = who;
                bot.bot.wake(who);
                bot.turn = Turn::default();
            }
            Some(_) => {}
            None => {
                let mut bot = Bot::default();
                bot.wake(who);
                let turn = Turn::default();
                bots.0.push(SlotBot { id, who, bot, turn });
            }
        }
    }
}

/// They can already think during the countdown.
fn start(
    mut bots: NonSendMut<SlotBots>,
    settings: Res<BotSettings>,
    state: Res<InternalGameState>,
) {
    for slot_bot in &mut bots.0 {
        begin(slot_bot, settings.speed(slot_bot.id), &state);
    }
}

fn begin(slot_bot: &mut SlotBot, speed: Speed, state: &InternalGameState) {
    slot_bot.bot.start(slot_bot.who, &state.0, speed.pause());
    slot_bot.turn = Turn {
        started: true,
        ..default()
    };
    slot_bot.turn.rest(speed);
}

fn stop(mut bots: NonSendMut<SlotBots>) {
    for slot_bot in &mut bots.0 {
        slot_bot.bot.stop();
    }
}

fn notice_pop(popped: On<TilesPoppedEvent>, mut bots: NonSendMut<SlotBots>) {
    for slot_bot in &mut bots.0 {
        let turn = &mut slot_bot.turn;
        let own = turn.popped.as_ref() == Some(&popped.area);
        if own {
            turn.popped = None;
        }
        turn.pops.push(own);
    }
}

fn notice_shuffle(_: On<EggsShuffledEvent>, mut bots: NonSendMut<SlotBots>) {
    for slot_bot in &mut bots.0 {
        slot_bot.turn.corrected = true;
    }
}

fn notice_correction(_: On<BoardCorrectedEvent>, mut bots: NonSendMut<SlotBots>) {
    for slot_bot in &mut bots.0 {
        slot_bot.turn.corrected = true;
    }
}

fn play(
    mut bots: NonSendMut<SlotBots>,
    mut connection: NonSendMut<Connection>,
    settings: Res<BotSettings>,
    state: Res<InternalGameState>,
    config: Res<GameConfig>,
    time: Res<Time<Real>>,
) {
    let Some(transport) = &mut connection.0 else {
        return;
    };
    for slot_bot in &mut bots.0 {
        let speed = settings.speed(slot_bot.id);
        // one that came during the round
        if !slot_bot.turn.started {
            begin(slot_bot, speed, &state);
        }
        let SlotBot { id, who, bot, turn } = slot_bot;
        let game = &state.0;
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
                transport.pop_as_bot(*id, &area);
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
            transport.point_as_bot(*id, pointer);
        }
    }
}

/// A bot that broke leaves its slot, and the player hears why.
fn leave_when_broken(
    mut bots: NonSendMut<SlotBots>,
    mut settings: ResMut<BotSettings>,
    players: Res<VersusPlayers>,
    mut connection: NonSendMut<Connection>,
) {
    let mut broken = Vec::new();
    bots.0
        .retain(|slot_bot| match slot_bot.bot.trouble(slot_bot.who) {
            Some(trouble) => {
                settings.trouble = Some(trouble.to_string());
                broken.push(slot_bot.id);
                false
            }
            None => true,
        });
    let Some(transport) = &mut connection.0 else {
        return;
    };
    for player in &players.players {
        if player.runs_here.is_some_and(|id| broken.contains(&id)) {
            transport.set_bot(player.number - BOT, None);
        }
    }
}
