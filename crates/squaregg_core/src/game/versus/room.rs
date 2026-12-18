//! A versus room without a server: every player has one of these, and they keep each other up to date.
//!
//! Nobody is in charge. Everyone collects the moves of everyone, and they all have the same place in
//! the same order, whenever they arrive. So the same moves make the same board for everyone, and it
//! doesn't matter who leaves or whose phone is locked. When two players go for the same eggs, the
//! one whose pop comes later in that order doesn't get them, and has that board corrected.
//!
//! Everyone has a slot, and so does every bot. A bot plays in the game of the player who put it
//! there. Whoever was in a slot first keeps it, but someone who comes when all slots are taken gets
//! the one of the last bot, which leaves.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::Duration,
};

use bevy::platform::time::Instant;
use rand::random;
use serde::{Deserialize, Serialize};

use crate::game::{
    playing::BoardCorrectedEvent,
    pointers::{Pointer, BOT},
    session::{random_map, Round},
    squaregg::{Area, Squaregg, COLS, DURATION, MAPS, ROWS},
    team_stats::{PlayerStats, TeamStats},
};

use super::{bot_of, Message, Player, RoomName, FIRST_SLOTS, MOST_SLOTS};

/// Changes when the players of two versions wouldn't understand each other.
pub const VERSION: u32 = 4;

const COUNTDOWN: Duration = Duration::from_secs(3);
/// Pops from just before the end may still be on their way when the time is up.
const LAST_POPS: Duration = Duration::from_millis(400);
/// Without frames for this long, the tab was in the background and may have missed something.
const MISSED: Duration = Duration::from_secs(1);

/// More than fit on a board. They come from others, so there has to be an end to it.
const MAX_MOVES: usize = 400;
/// From [`BOT`] on they are those of bots.
const MAX_NUMBER: i32 = 2 * BOT - 1;
/// Well outside the board, but not so far that it can't be drawn.
const MAX_DISTANCE: f32 = 10_000.;
/// The ids of the bots in the list are shorter.
const LONGEST_KIND: usize = 40;

/// When someone came here, by their own clock, and a random number as two can come at once.
type Since = (u64, u32);

/// The place of a pop in the order: it comes after everything that its player had seen. The second
/// one is the random number of that player.
type Turn = (u32, u32);

/// When there are two rounds, everyone goes on with the one that is greater.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
struct RoundKey {
    /// 1 is the first round in a room.
    count: u32,
    /// The older one wins, as it got further.
    started: Reverse<u64>,
    id: u32,
}

/// What changes the board. All of them have their place in the same order.
#[derive(Clone, Serialize, Deserialize)]
enum Move {
    Pop(Area),
    /// The player found nothing to pop for a while.
    Shuffle,
}

/// A bot in a slot. Its number is that of the slot plus [`BOT`].
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct RoomBot {
    /// Its random number, which its pops are known by.
    id: u32,
    slot: i32,
    /// The id of one of the bots in the list.
    kind: String,
    /// When it came into its slot, by the clock of the player who put it there.
    since: Since,
}

/// What the players say to each other, as JSON.
#[derive(Serialize, Deserialize)]
enum Say {
    Hello {
        number: i32,
        since: Since,
        /// The ones that this player put in slots.
        #[serde(default)]
        bots: Vec<RoomBot>,
        #[serde(default)]
        slots: i32,
    },
    /// The answer is the round that is going on, if there is one.
    Ask,
    Round {
        key: RoundKey,
        map: u32,
        /// Since the countdown began.
        passed_ms: u64,
        moves: Vec<(Turn, Move)>,
        /// The random numbers and the numbers of the players, also of those who left.
        #[serde(default)]
        names: Vec<(u32, i32)>,
    },
    Pop {
        round: u32,
        turn: Turn,
        area: Area,
        /// The number of its player.
        #[serde(default)]
        number: i32,
    },
    Shuffle {
        round: u32,
        turn: Turn,
    },
    Pointer(Pointer),
    /// Of a bot that this player put in a slot.
    BotPointer {
        bot: u32,
        pointer: Pointer,
    },
}

struct Shared {
    key: RoundKey,
    map: u32,
    /// How far the round was at some moment.
    clock: (Duration, Instant),
    moves: BTreeMap<Turn, Move>,
    /// What the moves come down to.
    game: Squaregg,
    /// What the player has been shown so far.
    shown: Squaregg,
    finished: bool,
}

impl Shared {
    fn new(key: RoundKey, map: u32, passed: Duration, now: Instant) -> Self {
        let game = Squaregg::from_round(&Round::new(map));
        Self {
            key,
            map,
            clock: (passed, now),
            moves: BTreeMap::new(),
            shown: Squaregg::from_round(&Round::new(map)),
            game,
            finished: false,
        }
    }

    fn passed(&self, now: Instant) -> Duration {
        self.clock.0 + now.saturating_duration_since(self.clock.1)
    }

    fn is_over(&self, now: Instant) -> bool {
        self.passed(now) >= COUNTDOWN + DURATION + LAST_POPS
    }

    fn to_say(&self, names: Vec<(u32, i32)>, now: Instant) -> Say {
        Say::Round {
            key: self.key,
            map: self.map,
            passed_ms: self.passed(now).as_millis() as u64,
            moves: self.moves.iter().map(|(t, m)| (*t, m.clone())).collect(),
            names,
        }
    }

    /// The round as it is now, to begin with from here.
    fn show(&mut self, now: Instant) -> Message {
        let round = Round {
            board: self.game.board.clone(),
            score: self.game.score,
            ..Round::new(self.map).after(self.passed(now))
        };
        self.shown = Squaregg::from_round(&round);
        Message::Round(round)
    }

    /// Adds the ones that are new, and returns those.
    fn add(&mut self, moves: Vec<(Turn, Move)>) -> Vec<(Turn, Move)> {
        let mut new = moves;
        new.retain(|(turn, what)| {
            let is_possible = match what {
                Move::Pop(area) => on_board(area),
                Move::Shuffle => true,
            };
            let is_new = self.moves.len() < MAX_MOVES && !self.moves.contains_key(turn);
            is_possible && is_new && {
                self.moves.insert(*turn, what.clone());
                true
            }
        });
        new
    }

    /// Goes through all moves again, and says what that changes for the player.
    fn replay(&mut self, new: &[(Turn, Move)]) -> Vec<Message> {
        let mut messages = Vec::new();
        self.game = Squaregg::from_round(&Round::new(self.map));
        for (turn, what) in &self.moves {
            let is_new = new.iter().any(|(new, _)| new == turn);
            let area = match what {
                Move::Pop(area) => area,
                Move::Shuffle => {
                    // someone else may have been faster with that, too
                    let Some(shuffled) = self.game.try_shuffle() else {
                        continue;
                    };
                    // where the player sees the eggs in other places, that's corrected below
                    if is_new && self.shown.board == self.game.board {
                        self.shown.shuffle(&shuffled);
                        messages.push(Message::Shuffled(shuffled.clone()));
                    }
                    self.game.shuffle(&shuffled);
                    continue;
                }
            };
            let Some(mut popped) = self.game.try_pop(area) else {
                continue;
            };
            self.game.apply(&popped);

            let board = &self.shown.board;
            popped.tiles.retain(|t| board[t.row][t.col].is_some());
            if is_new && !popped.tiles.is_empty() {
                // many at once aren't from now
                popped.late = new.len() > 2;
                self.shown.apply(&popped);
                messages.push(Message::Popped(popped));
            }
        }
        if let Some(corrected) = BoardCorrectedEvent::between(&self.shown, &self.game) {
            self.shown.correct(&corrected);
            messages.push(Message::Corrected(corrected));
        }
        messages
    }
}

fn to_say(round: u32, turn: Turn, what: Move, number: i32) -> Say {
    match what {
        Move::Pop(area) => Say::Pop {
            round,
            turn,
            area,
            number,
        },
        Move::Shuffle => Say::Shuffle { round, turn },
    }
}

fn on_board(area: &Area) -> bool {
    let within = |low, high, size| 0 <= low && low <= high && high < size as i32;
    within(area.left, area.right, COLS) && within(area.lower, area.upper, ROWS)
}

fn is_near(pointer: &Pointer) -> bool {
    let sides = pointer.selection.unwrap_or_default();
    let mut all = sides.iter().chain([&pointer.x, &pointer.y]);
    all.all(|value| value.abs() <= MAX_DISTANCE)
}

/// Something to send to these players.
pub struct Letter {
    pub to: Vec<String>,
    pub text: String,
}

/// Someone there is a connection with.
#[derive(Default)]
struct Peer {
    /// Their number and when they came, once they said it.
    person: Option<(i32, Since)>,
    bots: Vec<RoomBot>,
}

pub struct Room {
    number: i32,
    since: Since,
    /// The ones that this player put in slots.
    bots: Vec<RoomBot>,
    /// How many there are. Everyone goes along with whoever has the most.
    slots: i32,
    opened: Instant,
    peers: BTreeMap<String, Peer>,
    /// The numbers of everyone who ever was here, by their random ones.
    names: BTreeMap<u32, i32>,
    round: Option<Shared>,
    /// How many there have been.
    rounds: u32,
    /// Others may still be playing these for a moment.
    finished: BTreeSet<u32>,
    last_frame: Instant,
    letters: Vec<Letter>,
    messages: VecDeque<(Instant, Message)>,
}

impl Room {
    /// `time` is in milliseconds since 1970.
    pub fn new(time: u64, now: Instant) -> Self {
        Self {
            number: 1,
            since: (time, random()),
            bots: Vec::new(),
            slots: FIRST_SLOTS,
            opened: now,
            peers: BTreeMap::new(),
            names: BTreeMap::new(),
            round: None,
            rounds: 0,
            finished: BTreeSet::new(),
            last_frame: now,
            letters: Vec::new(),
            messages: VecDeque::new(),
        }
    }

    /// Without a name nobody else can come here.
    pub fn open(&mut self, name: Option<RoomName>, now: Instant) {
        self.tell(Message::Joined(name), now);
        self.tell_players(now);
    }

    pub fn tell(&mut self, message: Message, now: Instant) {
        self.messages.push_back((now, message));
    }

    fn tell_stats(&mut self, now: Instant) {
        if self.live().is_some() {
            self.messages
                .retain(|(_, message)| !matches!(message, Message::Stats(_)));
            self.tell(Message::Stats(self.team_stats()), now);
        }
    }

    pub fn next_message(&mut self) -> Option<(Instant, Message)> {
        self.messages.pop_front()
    }

    pub fn take_letters(&mut self) -> Vec<Letter> {
        std::mem::take(&mut self.letters)
    }

    pub fn is_alone(&self) -> bool {
        self.peers.is_empty()
    }

    fn say(&mut self, to: Vec<String>, what: &Say) {
        if let (false, Ok(text)) = (to.is_empty(), serde_json::to_string(what)) {
            self.letters.push(Letter { to, text });
        }
    }

    fn everyone(&self) -> Vec<String> {
        self.peers.keys().cloned().collect()
    }

    /// Two players may not be able to connect to each other, but both to a third one.
    fn pass_on(&mut self, from: &str, what: &Say) {
        let mut others = self.everyone();
        others.retain(|id| id != from);
        self.say(others, what);
    }

    fn hello(&self) -> Say {
        Say::Hello {
            number: self.number,
            since: self.since,
            bots: self.bots.clone(),
            slots: self.slots,
        }
    }

    /// In milliseconds since 1970, like `since`.
    fn clock(&self, now: Instant) -> u64 {
        let since_opened = now.saturating_duration_since(self.opened).as_millis() as u64;
        self.since.0.saturating_add(since_opened)
    }

    fn tell_players(&mut self, now: Instant) {
        let mut all = Vec::new();
        let others = self.peers.iter();
        let people =
            others.filter_map(|(id, peer)| Some((id.as_str(), peer.person?.0, &peer.bots)));
        for (id, number, bots) in people.chain([("", self.number, &self.bots)]) {
            all.push(Player::person(id, number));
            for bot in bots {
                let runs_here = id.is_empty().then_some(bot.id);
                all.push(Player::bot(
                    bot_of(id, bot.id),
                    bot.slot,
                    &bot.kind,
                    runs_here,
                ));
            }
        }
        let (own, slots) = (self.number, self.slots);
        self.tell(Message::Players { own, all, slots }, now);
        self.tell_stats(now);
    }

    /// The people here and when they came, this player too.
    fn people(&self) -> impl Iterator<Item = (i32, Since)> + '_ {
        let others = self.peers.values().filter_map(|peer| peer.person);
        others.chain([(self.number, self.since)])
    }

    /// Also the ones of this player.
    fn all_bots(&self) -> impl Iterator<Item = &RoomBot> {
        let others = self.peers.values().flat_map(|peer| &peer.bots);
        others.chain(&self.bots)
    }

    /// Someone other than this player is in it.
    fn is_taken(&self, slot: i32) -> bool {
        let others = self.peers.values().filter_map(|peer| peer.person);
        let mut people = others.map(|(number, _)| number);
        people.any(|number| number == slot) || self.all_bots().any(|bot| bot.slot == slot)
    }

    /// The first one where nobody is, also not this player unless they are left out.
    fn free_slot(&self, but_this_player: bool) -> Option<i32> {
        let is_free =
            |slot: &i32| !self.is_taken(*slot) && (but_this_player || *slot != self.number);
        (1..=self.slots).find(is_free)
    }

    /// The first free slot, or else the one of the last bot, or else one after all of them.
    fn slot_for_person(&self) -> i32 {
        let others = self.peers.values().filter_map(|peer| peer.person);
        let people: Vec<i32> = others.map(|(number, _)| number).collect();
        let no_person = |slot: &i32| !people.contains(slot);
        let last_bot = || (1..=self.slots).rev().find(no_person);
        let after = || (self.slots + 1..BOT).find(no_person).unwrap_or(BOT - 1);
        self.free_slot(true).or_else(last_bot).unwrap_or_else(after)
    }

    /// Everyone in a slot of their own. Whoever was there first keeps it, but people go before bots when
    /// there is no other slot for them. Tells everyone if that changed something here.
    fn settle(&mut self, now: Instant) {
        let before = (self.number, self.bots.clone());
        let others = self.peers.values();
        let earlier = |slot: i32, since: Since| {
            let mut people = others.clone().filter_map(|peer| peer.person);
            let mut bots = others.clone().flat_map(|peer| &peer.bots);
            let person = people.any(|(number, other)| number == slot && other < since);
            (
                person,
                bots.any(|bot| bot.slot == slot && bot.since < since),
            )
        };
        let (person, bot) = earlier(self.number, self.since);
        if person || (bot && self.free_slot(true).is_some()) {
            self.number = self.slot_for_person();
        }

        let mut oldest_first: Vec<usize> = (0..self.bots.len()).collect();
        oldest_first.sort_by_key(|index| self.bots[*index].since);
        for index in oldest_first {
            let bot = &self.bots[index];
            let people = self.people().filter(|(number, _)| *number == bot.slot);
            let first_person = people.map(|(_, since)| since).min();
            let earlier_bot = self
                .all_bots()
                .any(|other| other.slot == bot.slot && other.since < bot.since);
            let free = self.free_slot(false);
            let gives_way = earlier_bot
                || first_person.is_some_and(|since| since < bot.since || free.is_none());
            if gives_way {
                let since = (self.clock(now), bot.id);
                // no slot is 0, so it's gone
                let slot = free.unwrap_or(0);
                self.bots[index] = RoomBot {
                    slot,
                    since,
                    ..bot.clone()
                };
            }
        }
        self.bots.retain(|bot| bot.slot > 0);

        if (self.number, &self.bots) != (before.0, &before.1) {
            self.name_bots();
            self.say(self.everyone(), &self.hello());
        }
    }

    fn name_bots(&mut self) {
        for bot in &self.bots {
            self.names.insert(bot.id, BOT + bot.slot);
        }
    }

    /// Puts a bot of this kind in a free slot, or changes the one that this player has there. Without a
    /// kind it leaves. It plays here, and everyone gets to see it.
    pub fn set_bot(&mut self, slot: i32, kind: Option<&str>, now: Instant) {
        let own = self.bots.iter().position(|bot| bot.slot == slot);
        let is_free =
            (1..=self.slots).contains(&slot) && slot != self.number && !self.is_taken(slot);
        match (own, kind) {
            (Some(index), Some(kind)) => self.bots[index].kind = kind.to_string(),
            (Some(index), None) => {
                self.bots.remove(index);
            }
            (None, Some(kind)) if is_free => {
                let id = random();
                let since = (self.clock(now), id);
                let kind = kind.to_string();
                self.bots.push(RoomBot {
                    id,
                    slot,
                    kind,
                    since,
                });
            }
            (None, _) => return,
        }
        self.name_bots();
        self.say(self.everyone(), &self.hello());
        self.tell_players(now);
    }

    /// One more for everyone, unless there are as many as there can be.
    pub fn add_slot(&mut self, now: Instant) {
        if self.slots < MOST_SLOTS {
            self.slots += 1;
            self.say(self.everyone(), &self.hello());
            self.tell_players(now);
        }
    }

    /// The round that is going on.
    fn live(&self) -> Option<&Shared> {
        self.round.as_ref().filter(|round| !round.finished)
    }

    /// Once per frame.
    pub fn frame(&mut self, now: Instant) {
        if now.saturating_duration_since(self.last_frame) > MISSED {
            self.say(self.everyone(), &Say::Ask);
        }
        self.last_frame = now;
        self.finish(now);
    }

    fn finish(&mut self, now: Instant) {
        let over = self
            .round
            .as_mut()
            .filter(|round| !round.finished && round.is_over(now));
        if let Some(round) = over {
            round.finished = true;
            self.finished.insert(round.key.id);
            self.tell(Message::Finished(self.team_stats()), now);
        }
    }

    fn learn(&mut self, player: u32, number: i32) {
        let is_known = self.names.contains_key(&player);
        if (1..=MAX_NUMBER).contains(&number) && (is_known || self.names.len() < MAX_MOVES) {
            self.names.insert(player, number);
        }
    }

    fn name(&self, player: u32) -> i32 {
        match player == self.since.1 {
            true => self.number,
            false => self.names.get(&player).copied().unwrap_or_default(),
        }
    }

    fn names(&self) -> Vec<(u32, i32)> {
        let known = self.names.keys().chain([&self.since.1]);
        known.map(|player| (*player, self.name(*player))).collect()
    }

    /// Everyone who popped something in this round or is here now.
    fn team_stats(&self) -> TeamStats {
        let people = self.people().map(|(number, _)| number);
        let bots = self.all_bots().map(|bot| BOT + bot.slot);
        let mut players: Vec<_> = people.chain(bots).map(PlayerStats::new).collect();
        if let Some(round) = &self.round {
            let mut game = Squaregg::from_round(&Round::new(round.map));
            for ((_, player), what) in &round.moves {
                match what {
                    Move::Pop(area) => {
                        if let Some(popped) = game.try_pop(area) {
                            game.apply(&popped);
                            let mut stats = PlayerStats::new(self.name(*player));
                            stats.count(&popped);
                            players.push(stats);
                        }
                    }
                    Move::Shuffle => {
                        if let Some(shuffled) = game.try_shuffle() {
                            game.shuffle(&shuffled);
                        }
                    }
                }
            }
        }
        TeamStats::new(self.number, players)
    }

    pub fn connected(&mut self, id: &str, now: Instant) {
        self.peers.insert(id.to_string(), Peer::default());
        self.say(vec![id.to_string()], &self.hello());
        self.say_round(id, now);
    }

    fn say_round(&mut self, to: &str, now: Instant) {
        if let Some(round) = self.live().map(|round| round.to_say(self.names(), now)) {
            self.say(vec![to.to_string()], &round);
        }
    }

    pub fn disconnected(&mut self, id: &str, now: Instant) {
        if self.peers.remove(id).is_some() {
            self.tell_players(now);
        }
    }

    /// Starts a round, unless there already is one.
    pub fn start(&mut self, map: Option<u32>, now: Instant) {
        self.finish(now);
        if self.live().is_some() {
            return;
        }
        self.rounds = self.rounds.saturating_add(1);
        let key = RoundKey {
            count: self.rounds,
            started: Reverse(self.clock(now)),
            id: random(),
        };
        let mut round = Shared::new(key, map.unwrap_or_else(random_map), Duration::ZERO, now);
        self.say(self.everyone(), &round.to_say(self.names(), now));
        self.tell(round.show(now), now);
        self.round = Some(round);
        self.tell_stats(now);
    }

    pub fn pop(&mut self, area: &Area, now: Instant) {
        if !self.play(self.since.1, self.number, Move::Pop(area.clone()), now) {
            self.tell(Message::Refused, now);
        }
    }

    /// Nothing happens if someone else was faster with that.
    pub fn shuffle(&mut self, now: Instant) {
        self.play(self.since.1, self.number, Move::Shuffle, now);
    }

    /// For one of the bots that this player put in a slot.
    pub fn pop_as_bot(&mut self, bot: u32, area: &Area, now: Instant) {
        if let Some(slot) = self
            .bots
            .iter()
            .find(|own| own.id == bot)
            .map(|own| own.slot)
        {
            self.play(bot, BOT + slot, Move::Pop(area.clone()), now);
        }
    }

    /// Says whether that's possible.
    fn play(&mut self, player: u32, number: i32, what: Move, now: Instant) -> bool {
        let playing = COUNTDOWN..COUNTDOWN + DURATION;
        let round = self.round.as_mut().filter(|round| {
            playing.contains(&round.passed(now))
                && match &what {
                    Move::Pop(area) => round.game.try_pop(area).is_some(),
                    Move::Shuffle => round.game.try_shuffle().is_some(),
                }
        });
        let Some(round) = round else {
            return false;
        };

        let last = round.moves.last_key_value().map_or(0, |(turn, _)| turn.0);
        let turn = (last.saturating_add(1), player);
        let new = round.add(vec![(turn, what)]);
        let messages = round.replay(&new);
        let round = round.key.id;
        for (turn, what) in new {
            self.say(self.everyone(), &to_say(round, turn, what, number));
        }
        for message in messages {
            self.tell(message, now);
        }
        self.tell_stats(now);
        true
    }

    pub fn point(&mut self, pointer: Pointer) {
        self.say(self.everyone(), &Say::Pointer(pointer));
    }

    /// The player who put it there sees it like everyone else.
    pub fn point_as_bot(&mut self, bot: u32, pointer: Pointer, now: Instant) {
        if self.bots.iter().any(|own| own.id == bot) {
            self.say(self.everyone(), &Say::BotPointer { bot, pointer });
            self.hear_pointer(bot_of("", bot), pointer, now);
        }
    }

    /// From another player, so it can be anything.
    pub fn receive(&mut self, from: &str, text: &str, now: Instant) {
        if !self.peers.contains_key(from) {
            return;
        }
        self.finish(now);
        match serde_json::from_str(text) {
            Ok(Say::Hello {
                number,
                since,
                bots,
                slots,
            }) => self.hear_hello(from, number, since, bots, slots, now),
            Ok(Say::Ask) => self.say_round(from, now),
            Ok(Say::Round {
                key,
                map,
                passed_ms,
                moves,
                names,
            }) if map < MAPS => {
                for (player, number) in names {
                    self.learn(player, number);
                }
                let passed = Duration::from_millis(passed_ms);
                self.hear_round(from, Shared::new(key, map, passed, now), moves, now);
            }
            Ok(Say::Pop {
                round,
                turn,
                area,
                number,
            }) => {
                self.learn(turn.1, number);
                self.hear_move(from, round, turn, Move::Pop(area), now);
            }
            Ok(Say::Shuffle { round, turn }) => {
                self.hear_move(from, round, turn, Move::Shuffle, now);
            }
            Ok(Say::Pointer(pointer)) if is_near(&pointer) => {
                self.hear_pointer(from.to_string(), pointer, now);
            }
            Ok(Say::BotPointer { bot, pointer }) if is_near(&pointer) => {
                self.hear_pointer(bot_of(from, bot), pointer, now);
            }
            _ => {}
        }
    }

    fn hear_hello(
        &mut self,
        from: &str,
        number: i32,
        since: Since,
        mut bots: Vec<RoomBot>,
        slots: i32,
        now: Instant,
    ) {
        if !(1..BOT).contains(&number) {
            return;
        }
        bots.retain(|bot| (1..=MOST_SLOTS).contains(&bot.slot) && bot.kind.len() <= LONGEST_KIND);
        bots.sort_by_key(|bot| bot.slot);
        bots.dedup_by_key(|bot| bot.slot);
        self.learn(since.1, number);
        for bot in &bots {
            self.learn(bot.id, BOT + bot.slot);
        }
        let person = Some((number, since));
        self.peers.insert(from.to_string(), Peer { person, bots });
        self.slots = self.slots.max(slots.min(MOST_SLOTS));
        self.settle(now);
        self.tell_players(now);
    }

    fn hear_move(&mut self, from: &str, round: u32, turn: Turn, what: Move, now: Instant) {
        match &self.round {
            Some(current) if current.key.id == round => {
                self.hear_moves(from, vec![(turn, what)], now);
            }
            // of a round that this player hasn't heard of yet
            _ if !self.finished.contains(&round) => self.say(vec![from.into()], &Say::Ask),
            _ => {}
        }
    }

    fn hear_round(&mut self, from: &str, heard: Shared, moves: Vec<(Turn, Move)>, now: Instant) {
        self.rounds = self.rounds.max(heard.key.count);
        if heard.is_over(now) || self.finished.contains(&heard.key.id) {
            return;
        }

        match &mut self.round {
            Some(round) if round.key == heard.key => {
                // Messages take a while, so whoever is ahead is right. A tab that was frozen can
                // be far behind.
                let ahead = heard.passed(now).saturating_sub(round.passed(now));
                round.clock.0 += ahead;
                if ahead > MISSED {
                    let new = round.add(moves);
                    round.replay(&new);
                    let message = round.show(now);
                    self.tell(message, now);
                    self.tell_stats(now);
                } else {
                    self.hear_moves(from, moves, now);
                }
            }
            Some(round) if !round.finished && round.key > heard.key => self.say_round(from, now),
            _ => {
                let mut round = heard;
                let new = round.add(moves);
                round.replay(&new);
                self.pass_on(from, &round.to_say(self.names(), now));
                self.tell(round.show(now), now);
                self.round = Some(round);
                self.tell_stats(now);
            }
        }
    }

    fn hear_moves(&mut self, from: &str, moves: Vec<(Turn, Move)>, now: Instant) {
        let Some(round) = self.round.as_mut().filter(|round| !round.finished) else {
            return;
        };
        let new = round.add(moves);
        if new.is_empty() {
            return;
        }
        let messages = round.replay(&new);
        let round = round.key.id;
        for (turn, what) in new {
            let number = self.name(turn.1);
            self.pass_on(from, &to_say(round, turn, what, number));
        }
        for message in messages {
            self.tell(message, now);
        }
        self.tell_stats(now);
    }

    fn hear_pointer(&mut self, from: String, pointer: Pointer, now: Instant) {
        // without frames nobody takes the messages out, and only the last one matters
        self.messages.retain(
            |(_, message)| !matches!(message, Message::Pointer { from: f, .. } if *f == from),
        );
        self.tell(Message::Pointer { from, pointer }, now);
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::IVec2;
    use rand::{rngs::StdRng, RngExt, SeedableRng};

    use super::*;
    use crate::game::squaregg::areas_to_pop;

    fn secs(secs: f32) -> Duration {
        Duration::from_secs_f32(secs)
    }

    /// Players with a network between them that takes its time.
    struct Net {
        /// When it began.
        start: Instant,
        now: Instant,
        random: StdRng,
        delay: Duration,
        players: Vec<TestPlayer>,
        /// When it arrives, from whom, to whom and what.
        underway: Vec<(Instant, usize, usize, String)>,
    }

    struct TestPlayer {
        room: Room,
        screen: Option<Squaregg>,
        number: i32,
        rounds: usize,
        finished: usize,
        stats: TeamStats,
        /// The numbers of everyone who is here, also the bots.
        here: Vec<i32>,
        slots: i32,
        pointing: BTreeMap<String, Pointer>,
        live_stats: TeamStats,
        refused: usize,
        shuffles: usize,
        left: bool,
        /// Nothing happens there until then.
        frozen: Option<Instant>,
    }

    impl Net {
        fn new(players: usize) -> Self {
            let now = Instant::now();
            let mut net = Self {
                start: now,
                now,
                random: StdRng::seed_from_u64(1),
                delay: secs(0.05),
                players: Vec::new(),
                underway: Vec::new(),
            };
            for _ in 0..players {
                net.enter();
                net.run(0.5);
            }
            net
        }

        /// A new player, who isn't connected to anyone yet.
        fn enter_alone(&mut self) -> usize {
            // everyone's clock is about right, and two who come at once don't come at once
            let since_start = self.now.duration_since(self.start).as_millis() as u64;
            let time = 1_000_000 + since_start + self.players.len() as u64;
            self.players.push(TestPlayer {
                room: Room::new(time, self.now),
                screen: None,
                number: 0,
                rounds: 0,
                finished: 0,
                stats: TeamStats::default(),
                here: Vec::new(),
                slots: 0,
                pointing: BTreeMap::new(),
                live_stats: TeamStats::default(),
                refused: 0,
                shuffles: 0,
                left: false,
                frozen: None,
            });
            self.players.len() - 1
        }

        fn enter(&mut self) -> usize {
            let new = self.enter_alone();
            for other in 0..new {
                if !self.players[other].left {
                    self.connect(new, other);
                }
            }
            new
        }

        fn connect(&mut self, a: usize, b: usize) {
            let now = self.now;
            self.players[a].room.connected(&b.to_string(), now);
            self.players[b].room.connected(&a.to_string(), now);
            self.deliver(a);
            self.deliver(b);
        }

        fn disconnect(&mut self, a: usize, b: usize) {
            let now = self.now;
            self.players[a].room.disconnected(&b.to_string(), now);
            self.players[b].room.disconnected(&a.to_string(), now);
            self.underway
                .retain(|(_, from, to, _)| ![(a, b), (b, a)].contains(&(*from, *to)));
        }

        fn leave(&mut self, player: usize) {
            self.players[player].left = true;
            for other in 0..self.players.len() {
                self.disconnect(player, other);
            }
        }

        fn deliver(&mut self, from: usize) {
            for letter in self.players[from].room.take_letters() {
                for to in letter.to {
                    let delay = self.delay.mul_f32(self.random.random_range(0.5..1.5));
                    let to = to.parse().unwrap();
                    let before = self.underway.iter().filter(|u| (u.1, u.2) == (from, to));
                    // what is sent first also arrives first
                    let earliest = before.map(|u| u.0).max().unwrap_or(self.now);
                    let at = earliest.max(self.now + delay);
                    self.underway.push((at, from, to, letter.text.clone()));
                }
            }
        }

        fn run(&mut self, seconds: f32) {
            let end = self.now + secs(seconds);
            while self.now < end {
                self.now += secs(0.01);
                self.step();
            }
        }

        fn step(&mut self) {
            for to in 0..self.players.len() {
                let player = &mut self.players[to];
                if player.left || player.frozen.is_some_and(|until| self.now < until) {
                    continue;
                }
                player.frozen = None;
                let (now, mut arrived) = (self.now, Vec::new());
                self.underway.retain(|(at, from, t, text)| {
                    let has_arrived = *t == to && *at <= now;
                    if has_arrived {
                        arrived.push((*at, *from, text.clone()));
                    }
                    !has_arrived
                });
                arrived.sort_by_key(|(at, ..)| *at);
                for (_, from, text) in arrived {
                    player.room.receive(&from.to_string(), &text, now);
                }
                player.room.frame(now);
                player.look();
                self.deliver(to);
            }
        }

        fn start(&mut self, player: usize, map: u32) {
            self.players[player].room.start(Some(map), self.now);
            self.players[player].look();
            self.deliver(player);
        }

        /// Pops something that this player sees, if there is anything.
        fn pop(&mut self, player: usize) -> Option<Area> {
            let areas = poppable(self.players[player].screen.as_ref()?);
            let area = areas.get(self.random.random_range(0..areas.len().max(1)))?;
            self.pop_area(player, area);
            Some(area.clone())
        }

        fn pop_area(&mut self, player: usize, area: &Area) {
            self.players[player].room.pop(area, self.now);
            self.players[player].look();
            self.deliver(player);
        }

        /// This player found nothing for a while.
        fn shuffle(&mut self, player: usize) {
            self.players[player].room.shuffle(self.now);
            self.players[player].look();
            self.deliver(player);
        }

        /// Puts a bot in this slot, or changes it, or sends it away without a kind.
        fn set_bot(&mut self, player: usize, slot: i32, kind: Option<&str>) {
            self.players[player].room.set_bot(slot, kind, self.now);
            self.players[player].look();
            self.deliver(player);
        }

        fn add_bot(&mut self, player: usize, slot: i32) {
            self.set_bot(player, slot, Some("area-bot"));
        }

        fn add_slot(&mut self, player: usize) {
            self.players[player].room.add_slot(self.now);
            self.players[player].look();
            self.deliver(player);
        }

        /// The first bot of this player pops something.
        fn pop_as_bot(&mut self, player: usize) {
            let Some(bot) = self.players[player].room.bots.first().map(|bot| bot.id) else {
                return;
            };
            let areas = poppable(self.players[player].screen.as_ref().unwrap());
            let area = areas.get(self.random.random_range(0..areas.len().max(1)));
            if let Some(area) = area {
                self.players[player].room.pop_as_bot(bot, area, self.now);
                self.players[player].look();
                self.deliver(player);
            }
        }

        /// Of everyone who is still here, which is the same for all of them.
        fn here(&self) -> Vec<i32> {
            let here = self.players.iter().filter(|player| !player.left);
            let all: Vec<_> = here.map(|player| player.here.clone()).collect();
            for here in &all {
                assert_eq!(*here, all[0], "the players see different slots");
            }
            all[0].clone()
        }

        fn assert_same(&self) {
            let here = self.players.iter().filter(|player| !player.left);
            let mut states = Vec::new();
            for player in here {
                let (screen, round) = (player.screen.as_ref(), player.room.round.as_ref());
                let (screen, game) = (screen.unwrap(), &round.unwrap().game);
                let state = |game: &Squaregg| {
                    let left = game.board.iter().flatten().flatten().count();
                    (game.board.clone(), game.score, left)
                };
                assert_eq!(state(screen), state(game), "the screen isn't up to date");
                // who came after the last pop isn't told that it was a combo
                if screen.prev_area != Area::default() {
                    assert_eq!(screen.combo, game.combo, "the combo isn't up to date");
                }
                states.push((state(game), game.combo));
            }
            for state in &states {
                assert_eq!(*state, states[0], "the players see different things");
            }
        }

        fn numbers(&self) -> Vec<i32> {
            let here = self.players.iter().filter(|player| !player.left);
            here.map(|player| player.number).collect()
        }
    }

    impl TestPlayer {
        /// What the game does with the messages.
        fn look(&mut self) {
            while let Some((_, message)) = self.room.next_message() {
                match message {
                    Message::Players { own, all, slots } => {
                        assert!(all.iter().any(|player| player.number == own));
                        self.number = own;
                        self.slots = slots;
                        self.here = all.iter().map(|player| player.number).collect();
                        self.here.sort();
                    }
                    Message::Round(round) => {
                        self.rounds += 1;
                        self.screen = Some(Squaregg::from_round(&round));
                    }
                    Message::Popped(popped) => self.screen.as_mut().unwrap().apply(&popped),
                    Message::Shuffled(shuffled) => {
                        self.shuffles += 1;
                        self.screen.as_mut().unwrap().shuffle(&shuffled);
                    }
                    Message::Corrected(corrected) => {
                        self.screen.as_mut().unwrap().correct(&corrected);
                    }
                    Message::Stats(stats) => self.live_stats = stats,
                    Message::Finished(stats) => {
                        self.finished += 1;
                        self.stats = stats;
                    }
                    Message::Pointer { from, pointer } => {
                        self.pointing.insert(from, pointer);
                    }
                    Message::Refused => self.refused += 1,
                    _ => {}
                }
            }
        }
    }

    fn poppable(game: &Squaregg) -> Vec<Area> {
        let mut areas = Vec::new();
        for lower in 0..ROWS as i32 {
            for left in 0..COLS as i32 {
                for (height, width) in [(0, 1), (1, 0), (0, 2), (2, 0), (1, 1), (0, 4), (4, 0)] {
                    let area = Area {
                        lower,
                        left,
                        upper: lower + height,
                        right: left + width,
                    };
                    if on_board(&area) && game.try_pop(&area).is_some() {
                        areas.push(area);
                    }
                }
            }
        }
        areas
    }

    #[test]
    fn numbers_stay_with_whoever_was_here_first() {
        let mut net = Net::new(3);
        assert_eq!(net.numbers(), [1, 2, 3]);
        net.leave(0);
        net.run(1.);
        assert_eq!(net.numbers(), [2, 3]);
        net.enter();
        net.run(1.);
        assert_eq!(net.numbers(), [2, 3, 1]);
    }

    #[test]
    fn a_round_is_everyones_and_ends_for_everyone() {
        let mut net = Net::new(3);
        net.start(0, 7);
        net.run(0.5);
        // there is one already
        net.start(1, 8);
        net.run(3.);
        net.pop(0).unwrap();
        net.run(1.);
        net.pop(2).unwrap();
        net.run(1.);
        net.assert_same();
        net.run(200.);
        for player in &net.players {
            assert_eq!((player.rounds, player.finished), (1, 1));
            assert_eq!(player.room.round.as_ref().unwrap().map, 7);
        }

        net.start(2, 9);
        net.run(1.);
        assert!(net.players.iter().all(|player| player.rounds == 2));
    }

    #[test]
    fn nothing_pops_during_the_countdown_or_after_the_end() {
        let mut net = Net::new(1);
        net.start(0, 7);
        net.run(1.);
        net.pop(0).unwrap();
        assert_eq!(net.players[0].refused, 1);
        net.run(202.3);
        net.pop(0).unwrap();
        assert_eq!(net.players[0].refused, 2);
        assert_eq!(net.players[0].screen.as_ref().unwrap().score, 0);
    }

    #[test]
    fn the_same_eggs_only_count_once() {
        let mut net = Net::new(3);
        net.start(0, 7);
        net.run(3.5);
        let area = net.pop(0).unwrap();
        net.pop_area(1, &area);
        net.pop_area(2, &area);
        net.run(1.);
        net.assert_same();
        let game = net.players[0].screen.as_ref().unwrap();
        let mut alone = Squaregg::from_round(&Round::new(7));
        alone.apply(&alone.try_pop(&area).unwrap());
        assert_eq!((game.score, &game.board), (alone.score, &alone.board));
    }

    #[test]
    fn eggs_come_back_when_someone_else_got_one_of_them() {
        let mut net = Net::new(2);
        net.start(0, 7);
        net.run(3.5);
        let areas = poppable(net.players[0].screen.as_ref().unwrap());
        let mut pairs = areas.iter().flat_map(|a| areas.iter().map(move |b| (a, b)));
        let (a, b) = pairs.find(|(a, b)| a != b && a.intersect(b)).unwrap();
        net.pop_area(0, a);
        net.pop_area(1, b);
        net.run(1.);
        net.assert_same();
        assert_eq!(net.players[0].room.round.as_ref().unwrap().moves.len(), 2);
    }

    #[test]
    fn joining_midway_shows_what_is_left() {
        let mut net = Net::new(2);
        net.start(0, 7);
        net.run(4.);
        for player in [0, 1, 0, 1] {
            net.pop(player);
            net.run(0.1);
        }
        net.pop(0);
        net.enter();
        net.pop(1);
        net.run(1.);
        net.assert_same();
        let round = net.players[2].room.round.as_ref().unwrap();
        assert!(round.passed(net.now) > secs(5.));
    }

    #[test]
    fn the_round_goes_on_without_the_one_who_started_it() {
        let mut net = Net::new(3);
        net.start(0, 7);
        net.run(4.);
        net.pop(0);
        net.leave(0);
        net.run(1.);
        net.pop(1);
        net.pop(2);
        net.run(1.);
        net.assert_same();
        net.run(200.);
        assert_eq!(net.players[1].finished, 1);
        net.start(1, 8);
        net.run(1.);
        assert_eq!(net.players[2].rounds, 2);
    }

    #[test]
    fn a_frozen_tab_catches_up() {
        let mut net = Net::new(3);
        net.players[1].frozen = Some(net.now + secs(20.));
        net.start(0, 7);
        net.run(4.);
        for _ in 0..10 {
            net.pop(0);
            net.pop(2);
            net.run(0.3);
        }
        net.run(20.);
        net.assert_same();
        let passed = |player: usize| {
            let round = net.players[player].room.round.as_ref().unwrap();
            round.passed(net.now).as_secs_f32()
        };
        assert!((passed(0) - passed(1)).abs() < 0.2);

        // also when it slept through the end and the beginning of the next one
        net.players[1].frozen = Some(net.now + secs(200.));
        net.run(190.);
        net.start(2, 8);
        net.run(20.);
        net.assert_same();
        assert_eq!(net.players[1].room.round.as_ref().unwrap().map, 8);
    }

    #[test]
    fn two_rounds_become_one() {
        let mut net = Net::new(0);
        for player in 0..3 {
            net.enter_alone();
            net.start(player, player as u32);
            net.run(1.);
        }
        net.run(3.);
        for player in 0..3 {
            net.pop(player);
        }
        net.connect(0, 1);
        net.connect(1, 2);
        net.run(1.);
        net.assert_same();
        // the oldest one
        assert_eq!(net.players[2].room.round.as_ref().unwrap().map, 0);
    }

    #[test]
    fn two_can_press_retry_at_once() {
        let mut net = Net::new(3);
        net.start(0, 7);
        net.run(204.);
        net.start(1, 1);
        net.start(2, 2);
        net.run(1.);
        net.assert_same();
    }

    #[test]
    fn players_who_are_only_connected_to_the_same_one_play_together() {
        let mut net = Net::new(0);
        for _ in 0..3 {
            net.enter_alone();
        }
        net.connect(0, 1);
        net.connect(1, 2);
        net.run(1.);
        net.start(0, 7);
        net.run(4.);
        for player in [0, 2, 1, 2, 0] {
            net.pop(player);
        }
        net.run(1.);
        net.assert_same();
        assert!(net.players[2].screen.as_ref().unwrap().score > 0);
    }

    #[test]
    fn everyone_always_ends_up_with_the_same_board() {
        for seed in 0..60 {
            let mut net = Net::new(2);
            net.random = StdRng::seed_from_u64(seed);
            net.delay = secs(net.random.random_range(0.01..0.6));
            net.add_bot(0, 3);
            net.start(0, seed as u32);
            net.run(4.);
            let mut cut = None;
            for _ in 0..60 {
                let count = net.players.len();
                let player = net.random.random_range(0..count);
                match net.random.random_range(0..20) {
                    0 if count < 5 => {
                        net.enter();
                    }
                    1 => {
                        let until = net.now + secs(net.random.random_range(0.0..5.));
                        net.players[player].frozen = Some(until);
                    }
                    2 if cut.is_none() => {
                        let other = (player + 1) % count;
                        net.disconnect(player, other);
                        cut = Some((player, other));
                    }
                    3 | 4 => {
                        if let Some((a, b)) = cut.take() {
                            net.connect(a, b);
                        }
                    }
                    5 | 6 if net.players[0].frozen.is_none() => net.pop_as_bot(0),
                    _ if net.players[player].frozen.is_none() => {
                        net.pop(player);
                    }
                    _ => {}
                }
                let pause = net.random.random_range(0.0..0.3);
                net.run(pause);
            }
            if let Some((a, b)) = cut {
                net.connect(a, b);
            }
            net.run(8.);
            net.assert_same();
        }
    }

    #[test]
    fn the_eggs_shuffle_in_the_same_way_for_everyone() {
        let mut shuffles = 0;
        for map in 0..6 {
            let mut net = Net::new(3);
            net.start(0, map);
            net.run(3.5);
            // all of them pop at once, also while the pops of the others are still on their way
            for _ in 0..400 {
                for player in 0..3 {
                    let screen = net.players[player].screen.as_ref().unwrap();
                    let areas = areas_to_pop(&screen.board);
                    let area = areas.get(net.random.random_range(0..areas.len().max(1)));
                    match area {
                        Some((area, _)) => net.pop_area(player, area),
                        // often more than one of them says so, and only the first one counts
                        None => net.shuffle(player),
                    }
                    net.run(0.02);
                }
            }
            net.run(1.);
            net.assert_same();
            let end = net.players[0].screen.as_ref().unwrap();
            // whatever could still be popped after a shuffle was popped
            assert!(areas_to_pop(&end.board).is_empty() && end.try_shuffle().is_none());
            shuffles += net.players[0].shuffles;
            for player in &net.players {
                assert_eq!(player.live_stats.total(), end.score);
            }
        }
        assert!(shuffles > 6, "only {shuffles} of them");
    }

    #[test]
    fn everyone_sees_the_same_stats() {
        for seed in 0..20 {
            let mut net = Net::new(3);
            net.random = StdRng::seed_from_u64(seed);
            net.start(0, seed as u32);
            net.run(4.);
            let pop = |net: &mut Net, players: &[usize]| {
                for player in players {
                    net.pop(*player);
                    net.run(0.1);
                }
            };
            pop(&mut net, &[0, 1, 2, 1, 1]);
            // the pops of who left still count, and who comes later hears whose they were
            net.leave(2);
            net.run(1.);
            net.enter();
            net.run(1.);
            pop(&mut net, &[3, 0, 1]);
            net.run(1.);
            let live = [0, 1, 3].map(|player| net.players[player].live_stats.clone());
            net.run(200.);

            let screen = net.players[0].screen.as_ref().unwrap();
            let stats = |player: usize| &net.players[player].stats;
            assert_eq!(stats(0).total(), screen.score);
            for player in [0, 1, 3] {
                assert_eq!(net.players[player].finished, 1);
                assert_eq!(stats(player).players(), stats(0).players());
                assert_eq!(stats(player).own(), net.players[player].number);
            }
            // nobody popped anything since
            assert_eq!(live, [0, 1, 3].map(|player| stats(player).clone()));
            let mut pops: Vec<_> = stats(0)
                .players()
                .iter()
                .map(|s| (s.player, s.pops))
                .collect();
            pops.sort();
            // the one who came last got the number that was free again
            assert_eq!(pops, [(1, 2), (2, 4), (3, 2)]);
        }
    }

    #[test]
    fn a_bot_plays_alone_with_the_player_who_put_it_there() {
        let mut net = Net::new(1);
        net.add_bot(0, 2);
        assert_eq!(net.players[0].here, [1, 102]);
        net.start(0, 7);
        net.run(1.);
        // not before the round has begun, and nobody hears that
        net.pop_as_bot(0);
        assert_eq!(net.players[0].screen.as_ref().unwrap().score, 0);
        net.run(3.);
        net.pop(0).unwrap();
        for _ in 0..3 {
            net.pop_as_bot(0);
            net.run(1.);
        }
        net.assert_same();
        net.run(200.);
        let TestPlayer { stats, refused, .. } = &net.players[0];
        let mut pops: Vec<_> = stats.players().iter().map(|s| (s.player, s.pops)).collect();
        pops.sort();
        assert_eq!((pops, *refused), (vec![(1, 1), (102, 3)], 0));
        assert_eq!(stats.total(), net.players[0].screen.as_ref().unwrap().score);
    }

    #[test]
    fn a_bot_is_there_for_everyone_until_its_player_leaves() {
        let mut net = Net::new(2);
        net.add_bot(1, 3);
        net.run(1.);
        // also for someone who comes later, who gets the slot after it
        net.enter();
        net.run(1.);
        assert_eq!(net.here(), [1, 2, 4, 103]);

        net.start(0, 7);
        net.run(4.);
        net.pop(0).unwrap();
        net.pop_as_bot(1);
        let bot = net.players[1].room.bots[0].id;
        let pointer = Pointer::new(bevy::math::Vec2::new(10., 20.), None);
        net.players[1].room.point_as_bot(bot, pointer, net.now);
        net.players[1].look();
        net.deliver(1);
        net.run(1.);
        net.assert_same();
        for (player, from) in [(0, "1"), (1, ""), (2, "1")] {
            let pointing = &net.players[player].pointing;
            assert_eq!(pointing.get(&bot_of(from, bot)), Some(&pointer));
        }

        net.leave(1);
        net.run(1.);
        assert_eq!(net.here(), [1, 4]);
        net.run(200.);
        for player in [0, 2] {
            // what it popped still counts
            let stats = net.players[player].stats.players();
            assert!(stats.iter().any(|s| (s.player, s.pops) == (103, 1)));
        }
    }

    #[test]
    fn a_player_can_put_bots_in_all_the_open_slots() {
        let mut net = Net::new(2);
        for slot in [3, 4] {
            net.add_bot(0, slot);
        }
        net.run(1.);
        // the slot of someone, one that is taken, and one that isn't there
        for slot in [2, 3, 5] {
            net.add_bot(1, slot);
        }
        net.run(1.);
        assert_eq!(net.here(), [1, 2, 103, 104]);
        assert!(net.players[1].room.bots.is_empty());

        // the next kind, and then away
        net.set_bot(0, 4, Some("combo-bot"));
        net.run(1.);
        let kinds = |net: &Net| -> Vec<String> {
            let room = &net.players[1].room;
            let peer = room.peers.values().next().unwrap();
            peer.bots.iter().map(|bot| bot.kind.clone()).collect()
        };
        assert_eq!(kinds(&net), ["area-bot", "combo-bot"]);
        net.set_bot(0, 3, None);
        net.run(1.);
        assert_eq!(net.here(), [1, 2, 104]);

        net.start(0, 7);
        net.run(4.);
        for _ in 0..3 {
            net.pop_as_bot(0);
            net.run(0.5);
        }
        net.run(200.);
        let stats = net.players[1].stats.players();
        assert!(stats.iter().any(|s| (s.player, s.pops) == (104, 3)));
    }

    #[test]
    fn someone_who_comes_takes_a_free_slot_and_not_one_of_a_bot() {
        let mut net = Net::new(2);
        net.leave(0);
        net.run(1.);
        // the first one, where someone who comes is at first
        net.add_bot(1, 1);
        net.run(1.);
        net.enter();
        net.run(1.);
        assert_eq!(net.here(), [2, 3, 101]);
    }

    #[test]
    fn someone_who_comes_to_a_full_room_takes_the_place_of_the_last_bot() {
        let mut net = Net::new(2);
        net.add_bot(0, 3);
        net.add_bot(1, 4);
        net.run(1.);
        net.enter();
        net.run(1.);
        assert_eq!(net.here(), [1, 2, 4, 103]);
        assert!(net.players[1].room.bots.is_empty());

        // only people, and the one after them gets a slot of their own
        net.set_bot(0, 3, None);
        net.run(1.);
        for _ in 0..2 {
            net.enter();
            net.run(1.);
        }
        assert_eq!(net.here(), [1, 2, 3, 4, 5]);
        assert!(net.players.iter().all(|player| player.slots == FIRST_SLOTS));
    }

    #[test]
    fn of_two_bots_in_one_slot_the_first_one_stays() {
        let mut net = Net::new(2);
        net.add_bot(1, 3);
        // before they hear about it
        net.run(0.01);
        net.add_bot(0, 3);
        net.run(1.);
        // the other one goes to the next free slot
        assert_eq!(net.here(), [1, 2, 103, 104]);
        assert_eq!(net.players[1].room.bots[0].slot, 3);

        // and without one, it leaves
        let mut net = Net::new(2);
        net.add_bot(1, 4);
        net.add_bot(0, 3);
        net.run(0.01);
        net.add_bot(1, 3);
        net.run(1.);
        assert_eq!(net.here(), [1, 2, 103, 104]);
        assert_eq!(net.players[1].room.bots.len(), 1);
    }

    #[test]
    fn players_who_were_alone_with_bots_share_the_slots() {
        let mut net = Net::new(0);
        for player in 0..2 {
            net.enter_alone();
            net.add_bot(player, 2);
        }
        net.start(1, 7);
        net.run(4.);
        net.pop_as_bot(1);
        net.connect(0, 1);
        net.run(1.);
        net.assert_same();
        net.pop_as_bot(0);
        net.pop_as_bot(1);
        net.run(1.);
        net.assert_same();
        net.run(200.);
        // the one who came later also gets a new slot for their bot, and its pops go along
        assert_eq!(net.here(), [1, 3, 102, 104]);
        for player in &net.players {
            let stats = player.stats.players().iter();
            let mut pops: Vec<_> = stats.map(|s| (s.player, s.pops)).collect();
            pops.sort();
            assert_eq!(pops, [(1, 0), (3, 0), (102, 1), (104, 2)]);
        }
    }

    #[test]
    fn the_plus_adds_a_slot_for_everyone_up_to_eight() {
        let mut net = Net::new(2);
        assert_eq!(net.players[1].slots, FIRST_SLOTS);
        for _ in 0..6 {
            net.add_slot(1);
        }
        net.run(1.);
        // also for who comes later, and after the one who added them left
        net.leave(1);
        net.enter();
        net.run(1.);
        for player in [0, 2] {
            assert_eq!(net.players[player].slots, MOST_SLOTS);
        }
        net.add_bot(0, 8);
        net.run(1.);
        assert_eq!(net.here(), [1, 2, 108]);
    }

    #[test]
    fn stats_also_know_players_who_are_only_connected_to_someone_else() {
        let mut net = Net::new(0);
        for _ in 0..3 {
            net.enter_alone();
        }
        net.connect(0, 1);
        net.run(1.);
        net.start(0, 7);
        net.run(4.);
        net.pop(0).unwrap();
        net.connect(1, 2);
        net.run(1.);
        net.pop(2).unwrap();
        net.run(1.);
        net.pop(1).unwrap();
        net.run(200.);
        let total = net.players[0].screen.as_ref().unwrap().score;
        for player in &net.players {
            assert_eq!(player.stats.total(), total);
            assert!(player.stats.players().iter().all(|stats| stats.player > 0));
        }
    }

    #[test]
    fn nonsense_from_others_changes_nothing() {
        let mut net = Net::new(2);
        net.start(0, 7);
        net.run(4.);
        net.pop(0);
        net.run(1.);

        let mut random = StdRng::seed_from_u64(3);
        let round = net.players[0].room.round.as_ref().unwrap();
        let id = round.key.id;
        let mut texts = vec![
            String::new(),
            "null".into(),
            "{\"Pop\":{}}".into(),
            format!(r#"{{"Pop":{{"round":{id},"turn":[1,1],"area":{{"upper":2147483647,"lower":-2147483648,"left":-2147483648,"right":2147483647}}}}}}"#),
            format!(r#"{{"Pop":{{"round":{id},"turn":[4294967295,1],"area":{{"upper":3,"lower":9,"left":9,"right":3}}}}}}"#),
            r#"{"Pointer":{"x":1e300,"y":0,"selection":null}}"#.into(),
            r#"{"Pointer":{"x":0,"y":0,"selection":[0,0,1e30,0]}}"#.into(),
            r#"{"Hello":{"number":-2147483648,"since":[0,0]}}"#.into(),
            r#"{"Round":{"key":{"count":9,"started":0,"id":5},"map":4000000000,"passed_ms":0,"moves":[]}}"#.into(),
            r#"{"Round":{"key":{"count":9,"started":0,"id":5},"map":1,"passed_ms":18446744073709551615,"moves":[]}}"#.into(),
        ];
        let real = serde_json::to_string(&round.to_say(Vec::new(), net.now)).unwrap();
        for _ in 0..300 {
            let mut broken = real.clone().into_bytes();
            broken.truncate(random.random_range(0..broken.len()));
            texts.push(String::from_utf8(broken).unwrap());
        }
        for text in texts {
            net.players[1].room.receive("0", &text, net.now);
            net.players[1].look();
        }
        net.assert_same();
        assert_eq!(net.players[1].rounds, 1);

        // from someone who isn't here
        net.players[1].room.receive("9", &real, net.now);

        // these are fine one by one, but there are a lot of them
        for turn in 0..2000 {
            let say = Say::Pop {
                round: id,
                turn: (turn + 10, 1),
                area: Area::between(IVec2::ZERO, IVec2::new(17, 10)),
                number: 5,
            };
            let text = serde_json::to_string(&say).unwrap();
            net.players[1].room.receive("0", &text, net.now);
        }
        let moves = &net.players[1].room.round.as_ref().unwrap().moves;
        assert_eq!(moves.len(), MAX_MOVES);
    }
}
