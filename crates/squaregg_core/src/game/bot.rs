//! Bots that play Squaregg. They run outside of the game, and the two talk as it's written down in
//! `docs/bot-protocol.md`. Watching one, the hints and the replays share one: whoever needs it says
//! which, and starts it with a position. The bots in the slots of a versus room have their own.

use std::time::Duration;

use bevy::prelude::*;

use list::ListedBot;
use protocol::{FromBot, Suggestion, ToBot, VERSION};

use super::squaregg::Squaregg;

pub mod advice;
pub mod hand;
pub mod list;
pub mod plan;
mod protocol;

#[cfg(not(target_arch = "wasm32"))]
#[path = "bot/program.rs"]
mod link;
#[cfg(target_arch = "wasm32")]
#[path = "bot/worker.rs"]
mod link;

pub fn bot_plugin(app: &mut App) {
    app.init_non_send::<Bot>()
        .add_plugins(advice::advice_plugin)
        // what it says is known before anything asks for it
        .add_systems(PreUpdate, tick);
}

/// What a bot is connected with.
trait Link {
    fn say(&mut self, message: &ToBot);
    fn hear(&mut self) -> Option<Heard>;
}

enum Heard {
    Message(String),
    /// It ended, or never began.
    Gone,
}

/// Loading one takes a while on a slow connection.
const PATIENCE: Duration = Duration::from_secs(20);
/// How much later than it should a bot may answer.
const GRACE: Duration = Duration::from_secs(5);
/// A page in the background or a phone that is locked has no frames, and that isn't the bot's fault.
const LONGEST_FRAME: Duration = Duration::from_millis(250);

// what players read, after the name of the bot
const NOT_LOADED: &str = "couldn't be loaded.";
const SILENT: &str = "doesn't answer.";
const CRASHED: &str = "crashed.";
const BROKEN: &str = "gives answers that make no sense.";
const OTHER_VERSION: &str = "needs another version of the game.";
const OTHER_RULES: &str = "doesn't know these rules.";
const IMPOSSIBLE: &str = "suggests moves that aren't possible.";

/// Not a resource, as what a browser connects with has to stay on one thread.
#[derive(Default)]
pub struct Bot {
    /// The one that is awake, or on its way.
    who: Option<&'static ListedBot>,
    link: Option<Box<dyn Link>>,
    /// It knows the rules.
    ready: bool,
    /// What it's told once it's ready.
    later: Vec<ToBot>,
    position: u32,
    /// How much longer to wait for what it should say next, if it should.
    patience: Option<Duration>,
    answer: Option<Suggestion>,
    /// The one that was given up, and what to tell the player.
    trouble: Option<(&'static ListedBot, String)>,
}

impl Bot {
    /// Loads this one, unless it's there already. It takes the place of the one before, which ends.
    pub fn wake(&mut self, who: &'static ListedBot) {
        self.trouble = None;
        if self.who != Some(who) {
            *self = Self {
                who: Some(who),
                position: self.position,
                patience: Some(PATIENCE),
                ..default()
            };
        }
    }

    /// Makes this one think about a position. It makes a move about every `pace`.
    pub fn start(&mut self, who: &'static ListedBot, game: &Squaregg, pace: Duration) {
        self.wake(who);
        self.forget();
        self.position += 1;
        self.say(ToBot::start(self.position, game, pace));
    }

    pub fn suggest(&mut self, think: Duration) {
        self.say(ToBot::Suggest {
            position: self.position,
            think_ms: think.as_millis() as u64,
        });
    }

    /// Something popped, and now the game looks like this.
    pub fn popped(&mut self, game: &Squaregg, own: bool) {
        self.answer = None;
        self.position += 1;
        self.say(ToBot::popped(self.position, game, own));
    }

    pub fn stop(&mut self) {
        self.forget();
        self.say(ToBot::Stop);
    }

    /// What it suggests for the current position, once.
    pub fn answer(&mut self) -> Option<Suggestion> {
        self.answer.take()
    }

    /// Why this one isn't there, for the player.
    pub fn trouble(&self, who: &ListedBot) -> Option<&str> {
        let (broken, trouble) = self.trouble.as_ref()?;
        (*broken == who).then_some(trouble)
    }

    /// None of the moves that it suggested can be popped.
    pub fn give_up_impossible(&mut self) {
        self.give_up(IMPOSSIBLE);
    }

    /// The next one that needs a bot gets a new one.
    fn give_up(&mut self, why: &str) {
        let trouble = |who: &'static ListedBot| (who, format!("{} {why}", who.name));
        *self = Self {
            trouble: self.who.map(trouble),
            position: self.position,
            ..default()
        };
    }

    /// What it was asked before doesn't matter any more.
    fn forget(&mut self) {
        self.answer = None;
        self.later.clear();
        if self.ready {
            self.patience = None;
        }
    }

    fn say(&mut self, message: ToBot) {
        if !self.ready {
            if self.who.is_some() {
                self.later.push(message);
            }
            return;
        }
        if let ToBot::Suggest { think_ms, .. } = message {
            self.patience = Some(Duration::from_millis(think_ms) + GRACE);
        }
        if let Some(link) = &mut self.link {
            link.say(&message);
        }
    }

    /// Once per frame, with how long that took: loads the one that is needed, and hears what it says.
    pub fn tick(&mut self, delta: Duration) {
        link::open_link(self);
        self.listen(delta);
    }

    fn listen(&mut self, delta: Duration) {
        while let Some(heard) = self.link.as_mut().and_then(|link| link.hear()) {
            let message = match heard {
                Heard::Message(text) => FromBot::read(&text),
                Heard::Gone if self.ready => return self.give_up(CRASHED),
                Heard::Gone => return self.give_up(NOT_LOADED),
            };
            match message {
                Ok(Some(FromBot::Info { protocol: VERSION })) => {
                    if let Some(link) = &mut self.link {
                        link.say(&ToBot::rules());
                    }
                }
                Ok(Some(FromBot::Info { .. })) => return self.give_up(OTHER_VERSION),
                Ok(Some(FromBot::Ready)) if !self.ready => {
                    self.ready = true;
                    self.patience = None;
                    for message in std::mem::take(&mut self.later) {
                        self.say(message);
                    }
                }
                Ok(Some(FromBot::Suggestion(answer))) if answer.position == self.position => {
                    self.patience = None;
                    self.answer = Some(answer);
                }
                Ok(Some(FromBot::Error { reason })) => {
                    return match reason.as_str() {
                        "unsupported_rules" => self.give_up(OTHER_RULES),
                        _ => {
                            let reason: String = reason.chars().take(80).collect();
                            self.give_up(&format!("says: {reason}"));
                        }
                    };
                }
                Ok(_) => {}
                Err(_) => return self.give_up(BROKEN),
            }
        }

        if let Some(patience) = &mut self.patience {
            *patience = patience.saturating_sub(delta.min(LONGEST_FRAME));
            if patience.is_zero() {
                self.give_up(SILENT);
            }
        }
    }
}

fn tick(mut bot: NonSendMut<Bot>, time: Res<Time<Real>>) {
    bot.tick(time.delta());
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};

    use super::{
        list::{bots, strongest},
        plan::Plan,
        *,
    };
    use crate::game::{
        session::Round,
        squaregg::{areas_to_pop, Area},
    };

    /// What was said to it, and what it's going to say.
    #[derive(Default, Clone)]
    struct FakeLink {
        heard: Rc<RefCell<Vec<ToBot>>>,
        says: Rc<RefCell<VecDeque<Heard>>>,
    }

    impl Link for FakeLink {
        fn say(&mut self, message: &ToBot) {
            self.heard.borrow_mut().push(message.clone());
        }

        fn hear(&mut self) -> Option<Heard> {
            self.says.borrow_mut().pop_front()
        }
    }

    struct Talk {
        bot: Bot,
        link: FakeLink,
    }

    impl Talk {
        fn new() -> Self {
            let mut bot = Bot::default();
            let link = FakeLink::default();
            bot.wake(strongest());
            bot.link = Some(Box::new(link.clone()));
            Self { bot, link }
        }

        fn start(&mut self) {
            self.bot.start(strongest(), &game(), SECOND);
        }

        fn plan(&mut self) -> Plan {
            Plan::new(&mut self.bot, strongest(), &game(), SECOND)
        }

        /// Without its name.
        fn trouble(&self) -> Option<&str> {
            let trouble = self.bot.trouble(strongest())?;
            trouble.strip_prefix("Squaregg Bot ")
        }

        fn ready() -> Self {
            let mut talk = Self::new();
            talk.hears(r#"{"type":"info","protocol":1}"#);
            talk.hears(r#"{"type":"ready"}"#);
            talk
        }

        fn hears(&mut self, text: &str) {
            let heard = Heard::Message(text.to_string());
            self.link.says.borrow_mut().push_back(heard);
            self.bot.listen(Duration::ZERO);
        }

        fn wait(&mut self, seconds: f32) {
            for _ in 0..(seconds / 0.05) as usize {
                self.bot.listen(Duration::from_millis(50));
            }
        }

        /// The types of everything that was said.
        fn said(&self) -> Vec<String> {
            let heard = self.link.heard.borrow();
            let text = heard.iter().map(|m| serde_json::to_value(m).unwrap());
            text.map(|m| m["type"].as_str().unwrap().to_string())
                .collect()
        }

        fn suggests(&mut self, position: u32) {
            let moves = r#"[{"left":0,"right":1,"lower":0,"upper":0}]"#;
            self.hears(&format!(
                r#"{{"type":"suggestion","position":{position},"moves":{moves}}}"#
            ));
        }
    }

    fn game() -> Squaregg {
        Squaregg::from_round(&Round::new(7))
    }

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_bot_gets_to_know_the_rules_before_anything_else() {
        let mut talk = Talk::new();
        talk.start();
        talk.bot.suggest(SECOND);
        assert!(talk.said().is_empty());
        talk.hears(r#"{"type":"info","name":"Egg","protocol":1}"#);
        assert_eq!(talk.said(), ["rules"]);
        talk.hears(r#"{"type":"ready"}"#);
        assert_eq!(talk.said(), ["rules", "start", "suggest"]);

        talk.suggests(1);
        let answer = talk.bot.answer().unwrap();
        assert_eq!(
            answer.moves,
            [Area {
                upper: 0,
                lower: 0,
                left: 0,
                right: 1
            }]
        );
        assert_eq!(talk.bot.answer(), None);
    }

    #[test]
    fn only_the_last_position_before_it_is_ready_matters() {
        let mut talk = Talk::new();
        for _ in 0..3 {
            talk.start();
            talk.bot.suggest(SECOND);
        }
        talk.hears(r#"{"type":"info","protocol":1}"#);
        talk.hears(r#"{"type":"ready"}"#);
        assert_eq!(talk.said(), ["rules", "start", "suggest"]);
        talk.suggests(3);
        assert!(talk.bot.answer().is_some());
    }

    #[test]
    fn suggestions_for_another_position_are_ignored() {
        let mut talk = Talk::ready();
        talk.start();
        talk.bot.suggest(SECOND);
        talk.bot.popped(&game(), false);
        talk.suggests(1);
        assert!(talk.bot.answer().is_none());
        talk.bot.suggest(SECOND);
        talk.suggests(2);
        assert!(talk.bot.answer().is_some());
        // it also isn't there any more once something popped
        talk.suggests(2);
        talk.bot.popped(&game(), true);
        assert!(talk.bot.answer().is_none());
        assert_eq!(talk.trouble(), None);
    }

    #[test]
    fn a_silent_bot_is_given_up() {
        let mut never_loads = Talk::new();
        never_loads.wait(19.);
        assert_eq!(never_loads.trouble(), None);
        never_loads.wait(2.);
        assert_eq!(never_loads.trouble(), Some(SILENT));

        let mut never_answers = Talk::ready();
        never_answers.start();
        never_answers.wait(60.);
        assert_eq!(never_answers.trouble(), None);
        never_answers.bot.suggest(SECOND);
        // the page was in the background for long
        never_answers.bot.listen(Duration::from_secs(1000));
        never_answers.wait(5.);
        assert_eq!(never_answers.trouble(), None);
        never_answers.wait(2.);
        assert_eq!(never_answers.trouble(), Some(SILENT));
        assert!(never_answers.bot.link.is_none());

        // the next one gets another chance
        never_answers.start();
        assert_eq!(never_answers.trouble(), None);
        assert_eq!(never_answers.bot.who, Some(strongest()));
    }

    #[test]
    fn another_bot_takes_the_place_of_the_one_before() {
        let [first, second, ..] = bots() else {
            panic!("there are more than one");
        };
        let mut talk = Talk::ready();
        talk.start();
        talk.suggests(1);
        assert!(talk.bot.link.is_some() && talk.bot.ready);
        talk.bot.start(second, &game(), SECOND);
        talk.bot.suggest(SECOND);
        // the old one is gone with its answer, and the new one is on its way
        assert!(talk.bot.link.is_none() && talk.bot.answer().is_none());
        assert_eq!(Rc::strong_count(&talk.link.heard), 1);
        assert_eq!(talk.bot.who, Some(second));

        talk.bot.link = Some(Box::new(talk.link.clone()));
        talk.link.heard.borrow_mut().clear();
        talk.hears(r#"{"type":"info","protocol":1}"#);
        talk.hears(r#"{"type":"ready"}"#);
        assert_eq!(talk.said(), ["rules", "start", "suggest"]);
        talk.suggests(2);
        assert!(talk.bot.answer().is_some());
        // asking the same one again doesn't load it again
        talk.bot.start(second, &game(), SECOND);
        assert!(talk.bot.link.is_some());

        // what went wrong with one isn't about the others
        talk.hears("egg");
        let trouble = format!("{} {BROKEN}", second.name);
        assert_eq!(talk.bot.trouble(second), Some(trouble.as_str()));
        assert_eq!(talk.bot.trouble(first), None);
        talk.bot.wake(first);
        assert_eq!(talk.bot.trouble(second), None);
    }

    #[test]
    fn broken_bots_are_given_up() {
        let trouble = |says: &str| {
            let mut talk = Talk::ready();
            talk.hears(says);
            talk.trouble().map(str::to_string)
        };
        assert_eq!(trouble("[1,2"), Some(BROKEN.to_string()));
        assert_eq!(
            trouble(r#"{"type":"suggestion","moves":"all"}"#),
            Some(BROKEN.to_string())
        );
        assert_eq!(
            trouble(r#"{"type":"error","reason":"unsupported_rules"}"#),
            Some(OTHER_RULES.to_string())
        );
        assert_eq!(
            trouble(r#"{"type":"error","reason":"no memory"}"#),
            Some("says: no memory".to_string())
        );
        assert_eq!(trouble(r#"{"type":"joke"}"#), None);

        let mut newer = Talk::new();
        newer.hears(r#"{"type":"info","protocol":2}"#);
        assert_eq!(newer.trouble(), Some(OTHER_VERSION));

        for (mut talk, why) in [(Talk::new(), NOT_LOADED), (Talk::ready(), CRASHED)] {
            talk.link.says.borrow_mut().push_back(Heard::Gone);
            talk.bot.listen(Duration::ZERO);
            assert_eq!(talk.trouble(), Some(why));
        }
    }

    /// What can be popped until nothing adds up, and then the same after every shuffle.
    fn lines(mut game: Squaregg) -> Vec<Vec<Area>> {
        let mut lines = vec![Vec::new()];
        loop {
            if let Some((area, _)) = areas_to_pop(&game.board).first() {
                game.apply(&game.try_pop(area).unwrap());
                lines.last_mut().unwrap().push(area.clone());
            } else if let Some(shuffled) = game.try_shuffle() {
                game.shuffle(&shuffled);
                lines.push(Vec::new());
            } else {
                return lines;
            }
        }
    }

    fn suggestion(position: u32, moves: &[Area], line: Option<&[Area]>) -> String {
        let suggestion = serde_json::json!({
            "type": "suggestion", "position": position, "moves": moves, "line": line,
        });
        suggestion.to_string()
    }

    fn areas(plan: &Plan) -> Vec<Area> {
        plan.pops.iter().map(|pop| pop.area.clone()).collect()
    }

    #[test]
    fn a_whole_line_is_taken_as_it_is_and_can_get_better() {
        let (mut talk, lines) = (Talk::ready(), lines(game()));
        assert!(lines.len() > 1);
        let mut plan = talk.plan();
        assert!(!plan.go_on(&mut talk.bot));
        let mut position = 0;
        for _ in 0..2 {
            for (index, line) in lines.iter().enumerate() {
                // every shuffle is another position
                position += 1;
                talk.hears(&suggestion(position, &line[..1], Some(line)));
                let is_last = index == lines.len() - 1;
                assert_eq!(plan.go_on(&mut talk.bot), is_last);
            }
            assert_eq!(areas(&plan), lines.concat());
            plan.pops.clear();
            plan.think_longer(&mut talk.bot, &game(), SECOND);
        }
    }

    #[test]
    fn a_bot_is_asked_again_until_there_is_nothing_left() {
        let (mut talk, line) = (Talk::ready(), lines(game()).concat());
        let mut plan = talk.plan();
        let (first, rest) = line.split_at(5);
        talk.hears(&suggestion(1, &first[..1], Some(first)));
        for (index, area) in rest.iter().enumerate() {
            assert!(!plan.go_on(&mut talk.bot));
            // the first one isn't possible
            let moves = [Area::between(IVec2::ZERO, IVec2::ZERO), area.clone()];
            talk.hears(&suggestion(index as u32 + 2, &moves, None));
        }
        assert!(plan.go_on(&mut talk.bot));
        assert_eq!(areas(&plan), line);
    }

    #[test]
    fn a_bot_goes_on_when_there_is_nothing_to_pop_before_the_eggs_shuffle() {
        let (mut talk, lines) = (Talk::ready(), lines(game()));
        let mut stuck = game();
        for area in &lines[0] {
            stuck.apply(&stuck.try_pop(area).unwrap());
        }
        let mut plan = Plan::new(&mut talk.bot, strongest(), &stuck, SECOND);
        talk.hears(&suggestion(1, &[], None));
        assert!(!plan.go_on(&mut talk.bot));
        for (index, line) in lines[1..].iter().enumerate() {
            talk.hears(&suggestion(index as u32 + 2, &line[..1], Some(line)));
            assert_eq!(plan.go_on(&mut talk.bot), index == lines.len() - 2);
        }
        assert_eq!(areas(&plan), lines[1..].concat());
    }

    #[test]
    fn a_bot_whose_moves_are_impossible_is_given_up() {
        let mut talk = Talk::ready();
        let mut plan = talk.plan();
        let egg = Area::between(IVec2::ZERO, IVec2::ZERO);
        talk.hears(&suggestion(1, &[egg.clone()], Some(&[egg])));
        assert!(!plan.go_on(&mut talk.bot));
        assert_eq!(talk.trouble(), Some(IMPOSSIBLE));
    }
}
