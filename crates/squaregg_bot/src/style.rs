//! The different bots. They only differ in how they choose what to pop.

use squaregg_rules::Area;

use crate::{
    board::Rect,
    evaluation::Goal,
    greedy::Greedy,
    protocol::Points,
    search::{Search, Situation},
};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Style {
    /// Plans the whole round, and clears the way for long combos.
    #[default]
    Strongest,
    /// Always pops the biggest area there is.
    Area,
    /// Goes for the longest combo from here, and once that's over for the next one. It never
    /// prepares anything.
    Combo,
}

impl Style {
    pub const ALL: [Self; 3] = [Self::Strongest, Self::Area, Self::Combo];

    /// By what `bots.json` calls it. The strongest has no name there, as it's the normal one.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "area" => Some(Self::Area),
            "combo" => Some(Self::Combo),
            _ => None,
        }
    }

    pub fn bot_name(self) -> &'static str {
        match self {
            Self::Strongest => "Squaregg Bot",
            Self::Area => "Area Bot",
            Self::Combo => "Combo Bot",
        }
    }

    /// `None` if it isn't a position that can be played.
    pub fn player(self, situation: Situation) -> Option<Player> {
        match self {
            Self::Strongest => Search::new(situation, Goal::Points).map(Player::Search),
            Self::Combo => Search::new(situation, Goal::Combo).map(Player::Search),
            Self::Area => Greedy::new(situation).map(Player::Greedy),
        }
    }
}

/// Plays one round.
pub enum Player {
    Search(Search),
    Greedy(Greedy),
}

impl Player {
    pub fn popped(&mut self, area: &Area, combo: i32, pops_left: usize) {
        match self {
            Self::Search(search) => search.popped(area, combo, pops_left),
            Self::Greedy(greedy) => greedy.popped(area, combo, pops_left),
        }
    }

    pub fn think(&mut self, until: f64) {
        if let Self::Search(search) = self {
            search.think(until);
        }
    }

    /// Whether it has something to answer.
    pub fn has_answer(&self) -> bool {
        match self {
            Self::Search(search) => search.has_answer(),
            Self::Greedy(_) => true,
        }
    }

    /// Whether more time wouldn't change anything.
    pub fn is_done(&self) -> bool {
        match self {
            Self::Search(search) => search.is_done(),
            Self::Greedy(_) => true,
        }
    }

    /// The moves to make now, with the best one first.
    pub fn moves(&self) -> Vec<Area> {
        match self {
            Self::Search(search) => areas(&search.moves()),
            Self::Greedy(greedy) => greedy.moves(),
        }
    }

    /// How it wants to play on, as far as it has looked.
    pub fn line(&self) -> Vec<Area> {
        match self {
            Self::Search(search) => areas(search.line()),
            Self::Greedy(greedy) => greedy.line().to_vec(),
        }
    }

    /// What that brings.
    pub fn expected(&self) -> Points {
        match self {
            Self::Search(search) => search.expected(),
            Self::Greedy(greedy) => greedy.expected(),
        }
    }
}

fn areas(rects: &[Rect]) -> Vec<Area> {
    rects.iter().copied().map(Area::from).collect()
}
