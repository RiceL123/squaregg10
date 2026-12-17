//! The bot shows how a puzzle is solved, from the start. Nothing of that counts for the player, whose own
//! board comes back afterwards.

use std::{collections::VecDeque, time::Duration};

use bevy::prelude::*;

use crate::{
    game::{
        bot::{hand, Bot},
        game_ui::board::input::reset_selection,
        playing::TilesPoppedEvent,
        pointers::{OtherPointers, Pointer, BOT},
        replay::BoardReplaced,
        session::{is_puzzle, Mode, Session},
        squaregg::Squaregg,
        team_stats::{PlayerStats, TeamStats, ALONE},
        GameState, InternalGameState,
    },
    menu::{no_menu, settings::GameConfig},
};

use super::{
    hints::Hints,
    way::{Outcome, Search},
    Attempt, ShowAttempt,
};

pub fn solution_plugin(app: &mut App) {
    app.init_resource::<Solution>()
        .add_observer(watch.run_if(is_puzzle))
        .add_observer(stop_watching.run_if(is_watching))
        .add_systems(
            Update,
            (look_for_way, perform.run_if(is_watching).run_if(no_menu))
                .chain()
                .run_if(is_puzzle)
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(OnExit(GameState::Playing), forget.run_if(is_puzzle));
}

#[derive(Event)]
pub struct WatchSolution;

/// Back to what the player had.
#[derive(Event)]
pub struct StopWatching;

/// From one pop to the next. It's slower than in a round, as it's there to learn from.
pub const PACE: Duration = Duration::from_millis(1600);

#[derive(Resource, Default)]
pub enum Solution {
    #[default]
    Hidden,
    Looking(Search),
    Shown(Performance),
}

#[derive(Default)]
pub struct Performance {
    pops: VecDeque<TilesPoppedEvent>,
    done: usize,
    /// Since the last pop.
    time: Duration,
    /// Where the bot pointed then.
    from: Vec2,
    paused: bool,
}

pub fn is_watching(solution: Res<Solution>) -> bool {
    matches!(*solution, Solution::Shown(_))
}

impl Solution {
    pub fn is_hidden(&self) -> bool {
        matches!(self, Self::Hidden)
    }

    /// As long as there is more to see, and whether it stands still.
    pub fn paused(&self) -> Option<bool> {
        match self {
            Self::Shown(shown) if !shown.is_over() => Some(shown.paused),
            _ => None,
        }
    }

    pub fn pause_or_play(&mut self) {
        if let Self::Shown(shown) = self {
            shown.paused = !shown.paused;
        }
    }

    /// Short enough to be beside the keys.
    pub fn text(&self) -> Option<String> {
        match self {
            Self::Hidden => None,
            Self::Looking(_) => Some("Looking for a way...".to_string()),
            Self::Shown(shown) if shown.is_over() => Some("Solved. Your turn!".to_string()),
            Self::Shown(shown) => Some(format!("Pop {} of {}", shown.done + 1, shown.pops.len())),
        }
    }
}

impl Performance {
    fn new(pops: VecDeque<TilesPoppedEvent>) -> Self {
        Self { pops, ..default() }
    }

    fn is_over(&self) -> bool {
        self.done == self.pops.len()
    }

    /// Where the bot points now, and what pops at this moment.
    fn go_on(
        &mut self,
        delta: Duration,
        config: &GameConfig,
    ) -> Option<(Pointer, Option<TilesPoppedEvent>)> {
        let next = self.pops.get(self.done).filter(|_| !self.paused)?;
        self.time += delta;
        let reach = hand::reach(PACE);
        let since = self.time.saturating_sub(PACE - reach);
        let progress = since.div_duration_f32(reach).min(1.);
        let pointer = hand::point(self.from, &next.area, progress, config);
        if self.time < PACE {
            return Some((pointer, None));
        }
        let popped = next.clone();
        self.done += 1;
        self.time = Duration::ZERO;
        self.from = pointer.position();
        Some((Pointer::new(self.from, None), Some(popped)))
    }
}

fn watch(
    _: On<WatchSolution>,
    session: Res<Session>,
    attempt: Res<Attempt>,
    mut bot: NonSendMut<Bot>,
    mut hints: ResMut<Hints>,
    mut solution: ResMut<Solution>,
) {
    let Mode::Puzzle(id) = session.mode else {
        return;
    };
    if attempt.solved.is_none() && solution.is_hidden() {
        hints.forget(&mut bot);
        let start = Squaregg::from_round(&session.round);
        *solution = Solution::Looking(Search::new(&mut bot, &start, id.puzzle().goal));
    }
}

fn look_for_way(
    mut commands: Commands,
    session: Res<Session>,
    mut bot: NonSendMut<Bot>,
    mut solution: ResMut<Solution>,
    mut hints: ResMut<Hints>,
    mut attempt: ResMut<Attempt>,
    mut state: ResMut<InternalGameState>,
    mut team: ResMut<TeamStats>,
) {
    // it only changes when there is something new to show
    let Solution::Looking(search) = solution.bypass_change_detection() else {
        return;
    };
    let Some(outcome) = search.go_on(&mut bot) else {
        return;
    };
    *solution = Solution::Hidden;
    match outcome {
        // the player was faster
        _ if attempt.solved.is_some() => {}
        Outcome::Way(pops) => {
            *solution = Solution::Shown(Performance::new(pops));
            attempt.effort.watched = true;
            state.0 = Squaregg::from_round(&session.round);
            *team = TeamStats::new(ALONE, [PlayerStats::new(ALONE)]);
            commands.run_system_cached(reset_selection);
            commands.trigger(BoardReplaced);
        }
        Outcome::Nowhere => hints.say("The bot can't solve it."),
        Outcome::Trouble(trouble) => hints.say(&trouble),
    }
}

fn perform(
    mut commands: Commands,
    time: Res<Time>,
    config: Res<GameConfig>,
    mut solution: ResMut<Solution>,
    mut pointers: ResMut<OtherPointers>,
) {
    let Solution::Shown(shown) = solution.bypass_change_detection() else {
        return;
    };
    let Some((pointer, popped)) = shown.go_on(time.delta(), &config) else {
        return;
    };
    pointers.0.insert(BOT, pointer);
    if let Some(popped) = popped {
        commands.trigger(popped);
        solution.set_changed();
    }
}

fn stop_watching(
    _: On<StopWatching>,
    mut commands: Commands,
    mut solution: ResMut<Solution>,
    mut pointers: ResMut<OtherPointers>,
) {
    *solution = Solution::Hidden;
    pointers.0.remove(&BOT);
    commands.trigger(ShowAttempt);
}

/// Everything else on the board goes away by itself.
fn forget(mut bot: NonSendMut<Bot>, mut solution: ResMut<Solution>) {
    if matches!(*solution, Solution::Looking(_)) {
        bot.stop();
    }
    *solution = Solution::Hidden;
}

#[cfg(test)]
mod tests {
    use super::{super::way::tests::some_pops, *};

    const FRAME: Duration = Duration::from_millis(50);

    #[test]
    fn the_bot_pops_one_after_another_and_then_it_is_over() {
        let pops = some_pops(3);
        let config = GameConfig::default();
        let mut solution = Solution::Shown(Performance::new(pops.clone().into()));
        assert_eq!(solution.text().as_deref(), Some("Pop 1 of 3"));

        let mut popped = Vec::new();
        for frame in 1..=200 {
            let Solution::Shown(shown) = &mut solution else {
                unreachable!()
            };
            let Some((_, Some(pop))) = shown.go_on(FRAME, &config) else {
                continue;
            };
            assert_eq!(FRAME * frame, PACE * (popped.len() as u32 + 1));
            popped.push(pop);
        }
        assert_eq!(popped, pops);
        assert_eq!(solution.text().as_deref(), Some("Solved. Your turn!"));
        assert_eq!(solution.paused(), None);
    }

    #[test]
    fn it_can_stand_still() {
        let config = GameConfig::default();
        let mut solution = Solution::Shown(Performance::new(some_pops(1).into()));
        solution.pause_or_play();
        assert_eq!(solution.paused(), Some(true));
        let Solution::Shown(shown) = &mut solution else {
            unreachable!()
        };
        assert!((0..100).all(|_| shown.go_on(FRAME, &config).is_none()));
    }
}
