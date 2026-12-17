//! Hints for a puzzle. Each one tells more about the next pop: its combo, then how big its area is, and
//! then where it is. The strongest bot looks for a way to the goal from here, and that's the first pop
//! of it. If there is no way any more, the hint is that something has to be taken back.

use std::collections::VecDeque;

use bevy::prelude::*;

use crate::{
    controls::{Action, ActionInput},
    game::{
        bot::{
            advice::{spawn_frame, FRAME_Z},
            Bot,
        },
        playing::TilesPoppedEvent,
        pointers::{player_color, BOT},
        replay::BoardReplaced,
        session::{is_puzzle, Mode, Session},
        GameState, InternalGameState,
    },
    icons::Icon,
    menu::settings::GameConfig,
    sfx::Sfx,
};

use super::{
    solution::Solution,
    way::{Outcome, Search},
    Attempt, BarKey,
};

pub fn hints_plugin(app: &mut App) {
    app.init_resource::<Hints>()
        .add_observer(give_hint.run_if(is_puzzle))
        .add_observer(go_along.run_if(is_puzzle))
        .add_observer(begin_again.run_if(is_puzzle))
        .add_systems(OnEnter(GameState::Playing), forget.run_if(is_puzzle))
        .add_systems(OnExit(GameState::Playing), forget.run_if(is_puzzle))
        .add_systems(
            Update,
            (look_for_way, show_move.run_if(resource_changed::<Hints>))
                .chain()
                .run_if(is_puzzle)
                .run_if(in_state(GameState::Playing)),
        );
}

/// Tells more about the next pop.
#[derive(Event)]
pub struct GiveHint;

#[derive(Resource, Default)]
pub struct Hints {
    way: Way,
    told: Told,
}

/// How the goal can be reached from here.
#[derive(Default)]
enum Way {
    #[default]
    Unknown,
    Looking(Search),
    /// The pops that are still to come.
    Found(VecDeque<TilesPoppedEvent>),
    Nowhere,
    /// What went wrong.
    Trouble(String),
}

/// What the player knows about the next pop. Each one includes those before it.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Told {
    #[default]
    Nothing,
    Combo,
    Area,
    Place,
}

impl Hints {
    /// Says whether there was more to tell.
    fn tell_more(&mut self, is_first_pop: bool) -> bool {
        self.told = match self.told {
            // everyone knows that this one can't be a combo
            Told::Nothing if is_first_pop => Told::Area,
            Told::Nothing => Told::Combo,
            Told::Combo => Told::Area,
            Told::Area => Told::Place,
            Told::Place => return false,
        };
        true
    }

    /// If it was the next pop, the rest of the way is still right.
    fn popped(&mut self, popped: &TilesPoppedEvent) {
        self.told = Told::Nothing;
        match &mut self.way {
            Way::Found(pops) if pops.front().is_some_and(|next| next.area == popped.area) => {
                pops.pop_front();
            }
            way => *way = Way::Unknown,
        }
    }

    pub fn forget(&mut self, bot: &mut Bot) {
        if matches!(self.way, Way::Looking(_)) {
            bot.stop();
        }
        *self = Self::default();
    }

    /// Instead of a hint, until something else happens.
    pub fn say(&mut self, trouble: &str) {
        self.way = Way::Trouble(trouble.to_string());
    }

    fn next_pop(&self) -> Option<&TilesPoppedEvent> {
        match &self.way {
            Way::Found(pops) => pops.front(),
            _ => None,
        }
    }

    /// Instead of how many points are missing, if there is something to say. It's short enough to be
    /// beside the keys.
    pub fn text(&self) -> Option<String> {
        match &self.way {
            Way::Unknown => None,
            Way::Looking(_) => Some("Looking for a way...".to_string()),
            Way::Nowhere => Some("No way from here, undo".to_string()),
            Way::Trouble(trouble) => Some(trouble.clone()),
            Way::Found(pops) => {
                let next = pops.front()?;
                let combo = match next.combo {
                    0 => "no combo".to_string(),
                    combo => format!("{combo} combo"),
                };
                match self.told {
                    Told::Nothing => None,
                    Told::Combo => Some(format!("Next: {combo}")),
                    Told::Area | Told::Place => {
                        Some(format!("Next: {combo}, area {}", next.area_points))
                    }
                }
            }
        }
    }

    /// It says what the next hint is about. All of the labels are as long as each other, so that the key
    /// stays where it is while someone clicks it again and again.
    pub fn key(&self, input: &ActionInput) -> BarKey {
        let (label, tip) = match self.told {
            Told::Nothing => ("Hint", "What the next pop is like"),
            Told::Combo => ("Area", "How big its area is"),
            Told::Area => ("Show", "Where it is"),
            Told::Place => ("Hint", "That's all about this pop"),
        };
        BarKey {
            icon: Icon::Idea,
            label: label.to_string(),
            tip: format!("{tip} ({})", input.key_name(Action::Hint)),
        }
    }
}

fn give_hint(
    _: On<GiveHint>,
    session: Res<Session>,
    state: Res<InternalGameState>,
    solution: Res<Solution>,
    mut bot: NonSendMut<Bot>,
    mut hints: ResMut<Hints>,
    mut attempt: ResMut<Attempt>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Mode::Puzzle(id) = session.mode else {
        return;
    };
    if attempt.solved.is_some() || !solution.is_hidden() {
        return;
    }
    if matches!(hints.way, Way::Unknown | Way::Trouble(_)) {
        let search = Search::new(&mut bot, &state.0, id.puzzle().goal);
        hints.way = Way::Looking(search);
    } else if hints.next_pop().is_some() && hints.tell_more(attempt.pops.is_empty()) {
        attempt.effort.hints += 1;
    } else {
        return;
    }
    sfx.write(Sfx::Select);
}

fn look_for_way(mut bot: NonSendMut<Bot>, mut hints: ResMut<Hints>, mut attempt: ResMut<Attempt>) {
    // it only changes when there is something new to show
    let Way::Looking(search) = &mut hints.bypass_change_detection().way else {
        return;
    };
    let Some(outcome) = search.go_on(&mut bot) else {
        return;
    };
    match outcome {
        Outcome::Way(pops) => {
            hints.way = Way::Found(pops);
            hints.tell_more(attempt.pops.is_empty());
            attempt.effort.hints += 1;
        }
        Outcome::Nowhere => {
            hints.way = Way::Nowhere;
            attempt.effort.hints += 1;
        }
        Outcome::Trouble(trouble) => hints.say(&trouble),
    }
}

fn go_along(popped: On<TilesPoppedEvent>, mut bot: NonSendMut<Bot>, mut hints: ResMut<Hints>) {
    if matches!(hints.way, Way::Looking(_)) {
        bot.stop();
    }
    hints.popped(&popped);
}

/// Something was taken back.
fn begin_again(_: On<BoardReplaced>, bot: NonSendMut<Bot>, hints: ResMut<Hints>) {
    forget(bot, hints);
}

fn forget(mut bot: NonSendMut<Bot>, mut hints: ResMut<Hints>) {
    hints.forget(&mut bot);
}

/// Around the next pop.
#[derive(Component)]
struct HintFrame;

fn show_move(
    mut commands: Commands,
    hints: Res<Hints>,
    config: Res<GameConfig>,
    frames: Query<Entity, With<HintFrame>>,
) {
    for frame in &frames {
        commands.entity(frame).despawn();
    }
    if let Some(next) = hints.next_pop().filter(|_| hints.told == Told::Place) {
        spawn_frame(
            &mut commands,
            &next.area,
            player_color(BOT),
            FRAME_Z,
            &config,
        )
        .insert((HintFrame, DespawnOnExit(GameState::Playing)));
    }
}

#[cfg(test)]
mod tests {
    use super::{super::way::tests::some_pops, *};

    fn found(pops: Vec<TilesPoppedEvent>) -> Hints {
        Hints {
            way: Way::Found(pops.into()),
            told: Told::Nothing,
        }
    }

    #[test]
    fn every_hint_tells_more() {
        let mut pops = some_pops(1);
        (pops[0].combo, pops[0].area_points) = (3, 12);
        let mut hints = found(pops);
        assert_eq!(hints.text(), None);
        for text in ["Next: 3 combo", "Next: 3 combo, area 12"] {
            assert!(hints.tell_more(false));
            assert_eq!(hints.text().as_deref(), Some(text));
        }
        assert!(hints.tell_more(false));
        assert_eq!(hints.told, Told::Place);
        assert!(!hints.tell_more(false));
    }

    #[test]
    fn the_first_pop_is_never_a_combo() {
        let mut pops = some_pops(1);
        pops[0].area_points = 6;
        let mut hints = found(pops);
        assert!(hints.tell_more(true));
        assert_eq!(hints.text().as_deref(), Some("Next: no combo, area 6"));
    }

    #[test]
    fn the_way_goes_on_after_the_right_pop() {
        let pops = some_pops(3);
        let mut hints = found(pops.clone());
        hints.tell_more(false);
        hints.popped(&pops[0]);
        assert_eq!(hints.next_pop(), Some(&pops[1]));
        // the next one is still a secret
        assert_eq!(hints.text(), None);

        hints.popped(&pops[2]);
        assert!(matches!(hints.way, Way::Unknown));
    }
}
