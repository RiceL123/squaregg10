//! How long a puzzle took, and what else it needed.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::time_text;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Effort {
    /// Since the board is there. Starting over doesn't set it back, but nothing counts while a menu is
    /// open.
    pub time: Duration,
    /// How often something was taken back.
    pub undos: u32,
    /// How many hints there were.
    pub hints: u32,
    /// The bot has shown how it's solved.
    pub watched: bool,
}

impl Effort {
    pub fn seconds(&self) -> u32 {
        self.time.as_secs() as u32
    }

    /// What it wasn't solved without.
    pub fn help(&self) -> Option<String> {
        match self.hints {
            _ if self.watched => Some("the bot's solution".to_string()),
            0 => None,
            hints => Some(count(hints, "hint")),
        }
    }

    /// Such as "2:41 with 3 hints".
    pub fn time_and_help(&self) -> String {
        let time = time_text(self.seconds());
        match self.help() {
            None => time,
            Some(help) => format!("{time} with {help}"),
        }
    }

    /// For the results.
    pub fn summary(&self, best_time: Option<u32>) -> String {
        let time = self.time_and_help();
        let undos = match (self.undos, self.help()) {
            (0, None) => " without undoing".to_string(),
            (0, Some(_)) => String::new(),
            (undos, None) => format!(" with {}", count(undos, "undo")),
            (undos, Some(_)) => format!(" and {}", count(undos, "undo")),
        };
        match best_time.filter(|best| *best < self.seconds()) {
            Some(best) => format!("in {time}{undos}\nYour best time is {}", time_text(best)),
            None => format!("in {time}{undos}"),
        }
    }
}

/// Such as "1 undo" and "2 undos".
fn count(number: u32, what: &str) -> String {
    let s = if number == 1 { "" } else { "s" };
    format!("{number} {what}{s}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_results_say_how_it_went() {
        let mut effort = Effort {
            time: Duration::from_millis(161_900),
            ..Effort::default()
        };
        assert_eq!(effort.summary(Some(161)), "in 2:41 without undoing");
        effort.undos = 4;
        assert_eq!(
            effort.summary(Some(65)),
            "in 2:41 with 4 undos\nYour best time is 1:05"
        );
        effort.hints = 1;
        assert_eq!(effort.summary(None), "in 2:41 with 1 hint and 4 undos");
        assert_eq!(effort.time_and_help(), "2:41 with 1 hint");
        (effort.undos, effort.watched) = (0, true);
        assert_eq!(effort.summary(None), "in 2:41 with the bot's solution");
    }
}
