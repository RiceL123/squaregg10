//! What the bot does with the messages of the game, no matter how they get here.

use serde_json::Value;
use squaregg_rules::{Area, COLS, ROWS, SUM_TARGET};

use crate::{
    board::Rect,
    clock::now,
    protocol::{FromBot, FromGame, Points, VERSION},
    search::{Search, Situation},
};

/// An answer needs some time to get to the game.
const DELIVERY_MS: f64 = 8.;
/// For how long it goes on thinking when the game doesn't ask for anything.
const IDLE_MS: f64 = 30_000.;

/// The game wants moves by then.
struct Asked {
    position: u64,
    until: f64,
}

#[derive(Default)]
pub struct Bot {
    /// `None` until the game starts one.
    position: Option<u64>,
    pace_ms: u64,
    /// `None` if it isn't a position that can be played.
    search: Option<Search>,
    asked: Option<Asked>,
    /// When it stops thinking if it doesn't hear anything.
    awake_until: f64,
}

impl Bot {
    /// The first message.
    pub fn info() -> String {
        to_json(&FromBot::Info {
            name: "Squaregg Bot",
            version: env!("CARGO_PKG_VERSION"),
            author: "Squaregg",
            protocol: VERSION,
            features: Vec::new(),
        })
    }

    /// Takes a message as JSON, and returns the answers. It ignores what it can't read.
    pub fn receive(&mut self, message: &str) -> Vec<String> {
        let Ok(message) = serde_json::from_str::<Value>(message) else {
            return Vec::new();
        };
        let is_rules = message["type"] == "rules";
        self.awake_until = now() + IDLE_MS;
        match serde_json::from_value(message) {
            Ok(FromGame::Rules {
                rows: ROWS,
                cols: COLS,
                target: SUM_TARGET,
                scoring,
                ..
            }) if scoring == "standard" => vec![to_json(&FromBot::Ready)],
            Ok(FromGame::Rules { .. }) => vec![unsupported()],
            Err(_) if is_rules => vec![unsupported()],
            Ok(message) => {
                self.play(message);
                self.answer()
            }
            Err(_) => Vec::new(),
        }
    }

    fn play(&mut self, message: FromGame) {
        match message {
            FromGame::Start {
                position,
                board,
                last_area,
                combo,
                left_ms,
                pace_ms,
                ..
            } => {
                self.position = Some(position);
                self.pace_ms = pace_ms;
                self.search = Search::new(Situation {
                    board,
                    last_area,
                    combo,
                    pops: self.pops_in(left_ms),
                });
                self.forget_old_question();
            }
            FromGame::Popped {
                position,
                area,
                combo,
                left_ms,
                ..
            } if self.position.is_some() => {
                self.position = Some(position);
                let pops = self.pops_in(left_ms);
                if let Some(search) = &mut self.search {
                    search.popped(&area, combo, pops);
                }
                self.forget_old_question();
            }
            FromGame::Suggest { position, think_ms } => {
                // the position may still be on its way, but an old one doesn't come back
                if self.position.is_none_or(|current| position >= current) {
                    let until = now() + (think_ms as f64 - DELIVERY_MS).max(0.);
                    self.asked = Some(Asked { position, until });
                }
            }
            FromGame::Stop => (self.position, self.search, self.asked) = (None, None, None),
            _ => {}
        }
    }

    /// How many pops this bot still gets to make.
    fn pops_in(&self, left_ms: u64) -> usize {
        match self.pace_ms {
            0 => usize::MAX,
            pace => (left_ms / pace) as usize,
        }
    }

    fn forget_old_question(&mut self) {
        let current = self.position;
        self.asked.take_if(|asked| Some(asked.position) < current);
    }

    pub fn wants_to_think(&self) -> bool {
        let can = self.search.as_ref().is_some_and(|search| !search.is_done());
        can && (self.asked.is_some() || now() < self.awake_until)
    }

    /// Thinks for this long, or until it's time for an answer, and returns that.
    pub fn think(&mut self, ms: f64) -> Vec<String> {
        let mut until = now() + ms;
        let is_current = |asked: &&Asked| Some(asked.position) == self.position;
        if let Some(asked) = self.asked.as_ref().filter(is_current) {
            until = until.min(asked.until);
        }
        if let Some(search) = &mut self.search {
            search.think(until);
        }
        self.answer()
    }

    /// The answer, if there is a question and it's time for it.
    fn answer(&mut self) -> Vec<String> {
        let search = self.search.as_ref();
        let is_due = |asked: &mut Asked| {
            let is_ready = |s: &Search| s.is_done() || (s.has_answer() && now() >= asked.until);
            Some(asked.position) == self.position && search.is_none_or(is_ready)
        };
        let Some(asked) = self.asked.take_if(is_due) else {
            return Vec::new();
        };
        let areas = |rects: &[Rect]| rects.iter().copied().map(Area::from).collect();
        vec![to_json(&FromBot::Suggestion {
            position: asked.position,
            moves: search.map_or_else(Vec::new, |search| areas(&search.moves())),
            line: search.map_or_else(Vec::new, |search| areas(search.line())),
            expected: search.map_or_else(Points::default, Search::expected),
        })]
    }

    /// Whether the game is waiting for an answer.
    pub fn is_asked(&self) -> bool {
        self.asked.is_some()
    }
}

fn unsupported() -> String {
    to_json(&FromBot::Error {
        reason: "unsupported_rules".to_string(),
    })
}

fn to_json(message: &FromBot) -> String {
    serde_json::to_string(message).expect("every message has a JSON form")
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use squaregg_rules::{generate_board, Board, Game};

    use super::*;
    use crate::board::{left_on, Eggs};

    /// The game's side of a round, which checks everything that the bot says.
    struct Round {
        bot: Bot,
        game: Game,
        position: u64,
        pace_ms: u64,
        left_ms: u64,
    }

    impl Round {
        fn new(board: Board, left_ms: u64, pace_ms: u64) -> Self {
            let mut round = Self {
                bot: Bot::default(),
                game: Game::new(board),
                position: 1,
                pace_ms,
                left_ms,
            };
            round.start();
            round
        }

        fn say(&mut self, message: Value) -> Vec<Value> {
            let answers = self.bot.receive(&message.to_string());
            answers
                .iter()
                .map(|a| serde_json::from_str(a).unwrap())
                .collect()
        }

        fn start(&mut self) {
            let last = (self.game.prev_area != Area::default()).then_some(&self.game.prev_area);
            let start = json!({
                "type": "start", "position": self.position, "board": self.game.board,
                "last_area": last, "combo": self.game.combo, "score": self.game.score,
                "left_ms": self.left_ms, "pace_ms": self.pace_ms,
            });
            assert!(self.say(start).is_empty());
        }

        /// Checks that the line is what the rules allow and brings what it says.
        fn suggestion(&mut self, think_ms: u64) -> Value {
            let ask = json!({"type": "suggest", "position": self.position, "think_ms": think_ms});
            let mut answers = self.say(ask);
            while answers.is_empty() {
                assert!(self.bot.wants_to_think(), "it would never answer");
                let more = self.bot.think(5.);
                answers = more
                    .iter()
                    .map(|a| serde_json::from_str(a).unwrap())
                    .collect();
            }
            let [answer] = answers.as_slice() else {
                panic!("one answer is enough");
            };
            assert_eq!(answer["type"], "suggestion");
            assert_eq!(answer["position"], self.position);

            for area in areas(&answer["moves"]) {
                assert_eq!(self.game.try_pop(&area).expect("it can't pop").area, area);
            }
            let (mut game, mut points) = (self.game.clone(), [0; 3]);
            for area in areas(&answer["line"]) {
                let pop = game.try_pop(&area).expect("it can't pop");
                points[0] += pop.tiles.len() as i32;
                points[1] += pop.area_points;
                points[2] += pop.combo_points;
                game.apply(&pop);
            }
            let pops = areas(&answer["line"]).len() as u64;
            let is_over = pops * self.pace_ms + self.pace_ms > self.left_ms;
            assert!(
                (self.pace_ms > 0 && is_over) || !can_pop(&game),
                "it ends too soon"
            );
            let [eggs, area, combos] = points;
            let expected = json!({"eggs": eggs, "area": area, "combos": combos});
            assert_eq!(answer["expected"], expected);
            assert_eq!(answer["line"][0], answer["moves"][0]);
            answer.clone()
        }

        fn pop(&mut self, area: &Area, own: bool) -> Vec<Value> {
            let pop = self.game.try_pop(area).unwrap();
            self.game.apply(&pop);
            self.position += 1;
            self.left_ms -= self.pace_ms;
            self.say(json!({
                "type": "popped", "position": self.position, "area": pop.area, "own": own,
                "combo": pop.combo, "score": pop.score, "left_ms": self.left_ms,
            }))
        }

        /// Something that isn't what the bot would do.
        fn other_area(&self, not: &Value) -> Option<Area> {
            let cells =
                (0..ROWS as i32).flat_map(|row| (0..COLS as i32).map(move |col| (col, row)));
            let pairs = cells.flat_map(|(c, r)| [((c, r), (c + 1, r)), ((c, r), (c, r + 1))]);
            let mut areas = pairs.map(|(a, b)| Area::between(a, b));
            areas.find(|area| {
                let pop = self.game.try_pop(area);
                pop.is_some_and(|pop| json!(pop.area) != *not)
            })
        }
    }

    fn can_pop(game: &Game) -> bool {
        let eggs = Eggs::new(&game.board).unwrap();
        eggs.can_pop(&left_on(&game.board), Rect::EVERYWHERE)
    }

    fn areas(list: &Value) -> Vec<Area> {
        serde_json::from_value(list.clone()).unwrap()
    }

    fn sum(suggestion: &Value) -> i64 {
        let points = suggestion["expected"].as_object().unwrap();
        points.values().map(|p| p.as_i64().unwrap()).sum()
    }

    const RULES: &str = r#"{"type": "rules", "rows": 11, "cols": 18, "target": 10, "seconds": 200,
        "scoring": "standard", "something": "new"}"#;

    #[test]
    fn it_only_plays_by_the_rules_it_knows() {
        let mut bot = Bot::default();
        assert_eq!(bot.receive(RULES), [r#"{"type":"ready"}"#]);
        let no = r#"{"type":"error","reason":"unsupported_rules"}"#;
        assert_eq!(bot.receive(&RULES.replace("11", "12")), [no]);
        assert_eq!(bot.receive(&RULES.replace("standard", "double")), [no]);
        assert_eq!(bot.receive(r#"{"type": "rules"}"#), [no]);
    }

    #[test]
    fn it_plays_a_whole_round() {
        let mut round = Round::new(generate_board(42), 200_000, 0);
        let mut expected = 0;
        loop {
            let suggestion = round.suggestion(3);
            let Some(area) = areas(&suggestion["moves"]).first().cloned() else {
                break;
            };
            // it never goes back to something worse
            assert!(round.game.score as i64 + sum(&suggestion) >= expected);
            expected = round.game.score as i64 + sum(&suggestion);
            round.pop(&area, true);
        }
        assert_eq!(round.game.score as i64, expected);
        assert!(expected > 300, "{expected}");
    }

    #[test]
    fn it_goes_on_from_the_middle_of_a_round_and_after_teammates() {
        let mut round = Round::new(generate_board(777), 200_000, 0);
        for turn in 0.. {
            let suggestion = round.suggestion(2);
            let own = areas(&suggestion["moves"]).first().cloned();
            let Some(area) = own.filter(|_| turn % 3 > 0).or_else(|| {
                let own = &suggestion["moves"][0];
                round.other_area(own)
            }) else {
                break;
            };
            // a pop can come while it is thinking about the answer
            let ask = json!({"type": "suggest", "position": round.position, "think_ms": 500});
            assert!(turn % 5 > 0 || round.say(ask).is_empty());
            assert!(round.pop(&area, turn % 3 > 0).is_empty());
            assert!(!round.bot.is_asked());
            if turn % 7 == 0 {
                round.start();
            }
        }
        assert!(round.position > 20);
    }

    #[test]
    fn more_time_only_makes_it_better() {
        let mut round = Round::new(generate_board(0), 200_000, 1000);
        let mut before = 0;
        for think_ms in [0, 5, 50, 200] {
            let points = sum(&round.suggestion(think_ms));
            assert!(points >= before);
            before = points;
        }
    }

    #[test]
    fn it_plans_for_the_time_that_is_left() {
        for (left_ms, pops) in [(10_000, 4), (2499, 0)] {
            let mut round = Round::new(generate_board(0), left_ms, 2500);
            let suggestion = round.suggestion(20);
            assert_eq!(areas(&suggestion["line"]).len(), pops);
        }
    }

    #[test]
    fn a_question_can_come_before_its_position() {
        let mut round = Round::new(generate_board(5), 200_000, 0);
        let first = round.suggestion(0)["moves"][0].clone();
        let early = json!({"type": "suggest", "position": 2, "think_ms": 0});
        assert!(round.say(early).is_empty());
        round.bot.think(1.);
        assert!(round.bot.is_asked());

        let mut answers = round.pop(&serde_json::from_value(first).unwrap(), true);
        if answers.is_empty() {
            let thought = round.bot.think(1000.);
            answers = thought
                .iter()
                .map(|a| serde_json::from_str(a).unwrap())
                .collect();
        }
        assert_eq!(answers[0]["position"], 2);

        let old = json!({"type": "suggest", "position": 1, "think_ms": 0});
        assert!(round.say(old).is_empty());
        assert!(!round.bot.is_asked());
    }

    #[test]
    fn an_empty_board_has_no_moves() {
        let mut round = Round::new(vec![vec![None; COLS]; ROWS], 200_000, 0);
        let suggestion = round.suggestion(5000);
        assert_eq!((&suggestion["moves"], sum(&suggestion)), (&json!([]), 0));
    }

    #[test]
    fn it_survives_whatever_comes() {
        let mut bot = Bot::default();
        let board = |number: Value| json!(vec![vec![number; COLS]; ROWS]);
        let start = |board: Value, last_area: Value, combo: Value| {
            json!({"type": "start", "position": 3, "board": board, "last_area": last_area,
                "combo": combo, "score": 0, "left_ms": 1000, "pace_ms": 0})
        };
        let area =
            |left: i64, right: i64| json!({"left": left, "right": right, "lower": 0, "upper": 0});
        let popped = |area: Value| {
            json!({"type": "popped", "position": 4, "area": area, "own": true, "combo": -5,
                "score": 1, "left_ms": 10})
        };
        let max = i32::MAX as i64;
        let messages = [
            json!(null),
            json!([1, 2]),
            json!({"type": 7}),
            json!({"type": "from the future", "position": 3}),
            json!({"type": "popped"}),
            popped(area(0, 1)),
            json!({"type": "stop"}),
            start(json!([]), json!(null), json!(0)),
            start(board(json!(77)), json!(null), json!(0)),
            start(board(json!(-1)), json!(null), json!(0)),
            start(board(json!(5)), area(7, 3), json!(max)),
            popped(area(-max, max)),
            start(board(json!(5)), area(-9, 500), json!(-max)),
            popped(area(5, 2)),
            popped(area(100, 200)),
        ];
        for text in ["", "{", "\u{0}", "nonsense"] {
            assert!(bot.receive(text).is_empty());
        }
        for message in messages {
            assert!(bot.receive(&message.to_string()).is_empty(), "{message}");
            let position = bot.position;
            let ask = json!({"type": "suggest", "position": position.unwrap_or(9), "think_ms": 1});
            let mut answers = bot.receive(&ask.to_string());
            if answers.is_empty() {
                answers = bot.think(1000.);
            }
            assert_eq!(answers.len(), position.is_some() as usize, "{message}");
            bot.receive(r#"{"type": "stop"}"#);
            if position.is_some() {
                bot.receive(&start(board(json!(5)), json!(null), json!(0)).to_string());
            }
        }
    }
}
