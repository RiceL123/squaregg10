//! The messages of `docs/bot-protocol.md`, as JSON.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::game::squaregg::{Area, Squaregg, COLS, DURATION, ROWS, SUM_TARGET};

pub const VERSION: u32 = 1;

/// What the game says.
#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToBot {
    Rules {
        rows: usize,
        cols: usize,
        target: i32,
        seconds: u64,
        scoring: &'static str,
    },
    Start {
        position: u32,
        board: Vec<Vec<Option<i32>>>,
        last_area: Option<Area>,
        combo: i32,
        score: i32,
        left_ms: u64,
        pace_ms: u64,
    },
    Suggest {
        position: u32,
        think_ms: u64,
    },
    Popped {
        position: u32,
        area: Area,
        own: bool,
        combo: i32,
        score: i32,
        left_ms: u64,
    },
    Stop,
}

impl ToBot {
    pub fn rules() -> Self {
        Self::Rules {
            rows: ROWS,
            cols: COLS,
            target: SUM_TARGET,
            seconds: DURATION.as_secs(),
            scoring: "standard",
        }
    }

    pub fn start(position: u32, game: &Squaregg, pace: Duration) -> Self {
        Self::Start {
            position,
            board: game.board.clone(),
            last_area: Some(game.prev_area.clone()).filter(|area| *area != Area::default()),
            combo: game.combo,
            score: game.score,
            left_ms: game.timer.remaining().as_millis() as u64,
            pace_ms: pace.as_millis() as u64,
        }
    }

    /// With the game as it is after that.
    pub fn popped(position: u32, game: &Squaregg, own: bool) -> Self {
        Self::Popped {
            position,
            area: game.prev_area.clone(),
            own,
            combo: game.combo,
            score: game.score,
            left_ms: game.timer.remaining().as_millis() as u64,
        }
    }
}

/// What a bot says.
#[derive(Deserialize, PartialEq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromBot {
    Info { protocol: u32 },
    Ready,
    Error { reason: String },
    Suggestion(Suggestion),
}

#[derive(Deserialize, PartialEq, Debug, Default)]
pub struct Suggestion {
    pub position: u32,
    /// With the best one first.
    pub moves: Vec<Area>,
    /// What it expects to pop from here to the end.
    #[serde(default)]
    pub line: Option<Vec<Area>>,
}

impl FromBot {
    /// Nothing if it's a message that this version doesn't know, and an error if it's a broken one.
    pub fn read(text: &str) -> Result<Option<Self>, serde_json::Error> {
        const KNOWN: [&str; 4] = ["info", "ready", "error", "suggestion"];
        let message: Value = serde_json::from_str(text)?;
        match message["type"].as_str() {
            Some(name) if KNOWN.contains(&name) => serde_json::from_value(message).map(Some),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::session::Round;

    #[test]
    fn messages_look_like_in_the_document() {
        let json = |message: &ToBot| serde_json::to_string(message).unwrap();
        assert_eq!(
            json(&ToBot::rules()),
            r#"{"type":"rules","rows":11,"cols":18,"target":10,"seconds":200,"scoring":"standard"}"#
        );
        let mut game = Squaregg::from_round(&Round::new(0));
        let start = json(&ToBot::start(1, &game, Duration::from_millis(1500)));
        assert!(start.starts_with(r#"{"type":"start","position":1,"board":[[4,8,7,5,"#));
        assert!(start
            .ends_with(r#""last_area":null,"combo":0,"score":0,"left_ms":200000,"pace_ms":1500}"#));

        game.prev_area = Area {
            upper: 0,
            lower: 0,
            left: 0,
            right: 1,
        };
        game.score = 4;
        let popped: Value = serde_json::from_str(&json(&ToBot::popped(2, &game, true))).unwrap();
        let expected = r#"{"type":"popped","position":2,"area":{"left":0,"right":1,"lower":0,"upper":0},"own":true,"combo":0,"score":4,"left_ms":200000}"#;
        assert_eq!(popped, serde_json::from_str::<Value>(expected).unwrap());
        assert_eq!(json(&ToBot::Stop), r#"{"type":"stop"}"#);
    }

    #[test]
    fn unknown_messages_and_fields_are_ignored_and_broken_ones_are_not() {
        let read = |text| FromBot::read(text).ok();
        assert_eq!(
            read(
                r#"{"type":"info","name":"Example","version":"1","author":"You","protocol":1,"features":[]}"#
            ),
            Some(Some(FromBot::Info { protocol: 1 }))
        );
        assert_eq!(
            read(r#"{"type":"ready","mood":"good"}"#),
            Some(Some(FromBot::Ready))
        );
        let suggestion = r#"{"type":"suggestion","position":3,"moves":[{"left":0,"right":1,"lower":0,"upper":0}],"expected":{"eggs":2}}"#;
        let Some(Some(FromBot::Suggestion(suggestion))) = read(suggestion) else {
            panic!("it's a suggestion");
        };
        assert_eq!((suggestion.position, suggestion.moves.len()), (3, 1));
        assert_eq!(suggestion.line, None);

        for ignored in [r#"{"type":"mood"}"#, r#"{"cmd":"loaded"}"#, "7", "null"] {
            assert_eq!(read(ignored), Some(None));
        }
        for broken in [
            "",
            r#"{"type":"suggestion"}"#,
            r#"{"type":"suggestion","position":1,"moves":[{"left":1e99}]}"#,
        ] {
            assert_eq!(read(broken), None);
        }
    }
}
