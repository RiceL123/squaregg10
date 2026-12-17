//! The bots that there are. They are written down in `web/bots/bots.json`, which is built into the
//! game, so that links to them and their names are known from the start.

use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Deserialize, Debug, PartialEq)]
pub struct ListedBot {
    /// For links.
    pub id: String,
    pub name: String,
    /// What it does, for players. Up to 45 characters fit on one line on a phone.
    #[serde(default)]
    pub about: String,
    /// The script that browsers run, from the folder of the list.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub worker: String,
    /// What the desktop runs: a program next to the game's own, and what to start it with. A bot
    /// without one is only there in browsers.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub program: Vec<String>,
}

static BOTS: LazyLock<Vec<ListedBot>> =
    LazyLock::new(|| read(include_str!("../../../../../web/bots/bots.json")));

fn read(json: &str) -> Vec<ListedBot> {
    let mut bots: Vec<ListedBot> = serde_json::from_str(json).expect("the tests read it too");
    if cfg!(not(target_arch = "wasm32")) {
        bots.retain(|bot| !bot.program.is_empty());
    }
    bots
}

pub fn bots() -> &'static [ListedBot] {
    &BOTS
}

/// The first one in the list. It's the one to ask when a good move is all that matters.
pub fn strongest() -> &'static ListedBot {
    &bots()[0]
}

// only browsers have links
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn find_bot(id: &str) -> Option<&'static ListedBot> {
    bots().iter().find(|bot| bot.id == id)
}

/// For going through all of them, beginning and ending without one.
pub fn bot_after(bot: Option<&ListedBot>) -> Option<&'static ListedBot> {
    let mut rest = bots().iter();
    match bot {
        None => rest.next(),
        Some(bot) => rest.skip_while(|other| *other != bot).nth(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bot_can_be_found_by_its_id() {
        assert_eq!(strongest().id, "squaregg-bot");
        for bot in bots() {
            assert_eq!(find_bot(&bot.id), Some(bot));
            // for links
            let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            assert!(bot.id.chars().all(is_plain), "{}", bot.id);
            assert!(bot.about.chars().count() <= 45, "{}", bot.about);
        }
        assert_eq!(find_bot("scrambled-bot"), None);
    }

    #[test]
    fn all_bots_come_one_after_another() {
        let all = std::iter::successors(bot_after(None), |bot| bot_after(Some(bot)));
        assert!(all.eq(bots()));
    }

    #[test]
    fn the_scripts_of_all_bots_are_there() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/bots/");
        for bot in bots() {
            let script = bot.worker.split('?').next().unwrap();
            assert!(std::fs::exists(format!("{folder}{script}")).unwrap());
        }
    }

    #[test]
    fn a_bot_only_has_to_say_what_it_is_called_and_where_it_is() {
        let json = r#"[
            {"id": "a", "name": "A", "author": "You", "worker": "a/worker.js", "program": ["a"]},
            {"id": "b", "name": "B", "author": "You", "worker": "b/worker.js"}
        ]"#;
        // the second one is only there in browsers
        let [bot] = &read(json)[..] else {
            panic!("there is one for the desktop");
        };
        assert_eq!((bot.id.as_str(), bot.about.as_str()), ("a", ""));
    }
}
