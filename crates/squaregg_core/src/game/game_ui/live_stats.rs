//! Where the points have come from so far, beside the board if there is room for it. A phone only has
//! the score: the board needs all of the attention there.

use bevy::{prelude::*, sprite::Anchor};

use crate::{
    appearance::Appearance,
    game::{
        pointers::player_color,
        session::{Mode, Session},
        squaregg::combo_points,
        team_stats::{TeamStats, MOST_ROWS},
        view::{HudPosition, View},
        GameState, InternalGameState,
    },
    layout::Layout,
    SystemState,
};

use super::action_text::{AREA_COLOR, COMBO_COLOR};

pub fn live_stats_plugin(app: &mut App) {
    app.add_systems(OnEnter(SystemState::Game), setup)
        .add_systems(
            Update,
            (
                update.run_if(resource_changed::<TeamStats>),
                show_if_it_fits,
            )
                .run_if(in_state(SystemState::Game)),
        );
}

#[derive(Component)]
#[require(DespawnOnExit::<SystemState>(SystemState::Game))]
struct LiveStats;

/// A line of it, which is a span of its own for the colour.
#[derive(Component, Clone, Copy)]
enum Line {
    Combo,
    NextCombo,
    Eggs,
    Area,
    Combos,
    /// A row of the team, from the most points on.
    Player(usize),
    HighestCombo,
    BiggestArea,
    Pops,
}

const TITLE_COLOR: Color = Color::srgb(0.6, 0.6, 0.62);
pub const EGGS_COLOR: Color = Color::srgb(0.96, 0.86, 0.74);

const ABOVE_TEAM: [(Line, Color); 5] = [
    (Line::Combo, COMBO_COLOR),
    (Line::NextCombo, TITLE_COLOR),
    (Line::Eggs, EGGS_COLOR),
    (Line::Area, AREA_COLOR),
    (Line::Combos, COMBO_COLOR),
];
const BELOW_TEAM: [(Line, Color); 3] = [
    (Line::HighestCombo, TITLE_COLOR),
    (Line::BiggestArea, TITLE_COLOR),
    (Line::Pops, TITLE_COLOR),
];

const FONT_SIZE: f32 = 18.;
const COMBO_SIZE: f32 = 30.;
const FROM_BOARD: f32 = 28.;
/// The longest line, and something on both sides of it.
const ROOM: f32 = 230.;

fn setup(mut commands: Commands) {
    commands
        .spawn((
            LiveStats,
            Text2d::default(),
            TextLayout::justify(Justify::Right),
            Anchor::TOP_RIGHT,
            HudPosition {
                side: -1.,
                offset: Vec2::new(-FROM_BOARD, 0.),
                stretch: None,
            },
        ))
        .with_children(|text| {
            let team = (0..MOST_ROWS).map(|row| (Line::Player(row), TITLE_COLOR));
            for (line, color) in ABOVE_TEAM.into_iter().chain(team).chain(BELOW_TEAM) {
                let size = match line {
                    Line::Combo => COMBO_SIZE,
                    _ => FONT_SIZE,
                };
                text.spawn((
                    line,
                    TextSpan::default(),
                    TextFont::from_font_size(size),
                    TextColor(color),
                ));
            }
        });
}

fn update(
    team: Res<TeamStats>,
    internal_game_state: Res<InternalGameState>,
    mut lines: Query<(&Line, &mut TextSpan, &mut TextColor)>,
) {
    let stats = team.everyone();
    let players = if team.is_team() {
        team.rows()
    } else {
        Vec::new()
    };
    let combo = internal_game_state.0.combo;
    for (line, mut span, mut color) in &mut lines {
        // the letters are all equally wide
        let text = match line {
            Line::Combo => format!("COMBO {combo}\n"),
            Line::NextCombo => format!("the next gives {:+}\n\n", combo_points(combo + 1)),
            Line::Eggs => format!("Eggs {:5}\n", stats.eggs),
            Line::Area => format!("Area {:5}\n", stats.area),
            Line::Combos => format!("Combos {:5}\n\n", stats.combos),
            Line::Player(row) => match players.get(*row) {
                Some(player) => {
                    color.set_if_neq(TextColor(player_color(player.player)));
                    let name = team.name(player.player);
                    let percent = 100 * player.points / stats.points.max(1);
                    let end = if row + 1 == players.len() {
                        "\n\n"
                    } else {
                        "\n"
                    };
                    format!("{name} {:5} {percent:3}%{end}", player.points)
                }
                None => String::new(),
            },
            Line::HighestCombo => format!("Highest combo {:3}\n", stats.best_combo),
            Line::BiggestArea => format!("Biggest area {:3}\n", stats.biggest_area),
            Line::Pops => format!("Pops {:3}", stats.pops),
        };
        if span.0 != text {
            span.0 = text;
        }
    }
}

fn show_if_it_fits(
    view: Res<View>,
    layout: Res<Layout>,
    team: Res<TeamStats>,
    session: Res<Session>,
    game_state: Res<State<GameState>>,
    appearance: Res<Appearance>,
    mut stats: Single<&mut Visibility, With<LiveStats>>,
) {
    let fits = !layout.is_phone() && (view.size.x - view.board.x) / 2. >= ROOM;
    // the results have their own
    let playing = *game_state.get() == GameState::Playing;
    // recordings don't say which of the players popped something
    let known = team.alone().is_some() || (session.mode == Mode::Coop && team.is_team());
    stats.set_if_neq(match fits && playing && known && appearance.stats {
        true => Visibility::Inherited,
        false => Visibility::Hidden,
    });
}
