//! Where the points have come from so far, beside the board if there is room for it. If there isn't, only
//! replays have them, as a line or two below the board.

use bevy::{prelude::*, sprite::Anchor};

use crate::{
    appearance::Appearance,
    game::{
        pointers::player_color,
        squaregg::combo_points,
        team_stats::{PlayerStats, TeamStats, MOST_ROWS},
        view::{HudPosition, StatsPlace, View},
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
                place_below,
            )
                .run_if(in_state(SystemState::Game)),
        );
}

#[derive(Component)]
#[require(DespawnOnExit::<SystemState>(SystemState::Game))]
struct LiveStats;

/// The short version below the board.
#[derive(Component)]
#[require(DespawnOnExit::<SystemState>(SystemState::Game))]
struct ShortStats;

/// A line of that one.
#[derive(Component)]
struct InShort;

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
pub const ROOM: f32 = 230.;

const SHORT: [(Line, Color); 4] = [
    (Line::Combo, COMBO_COLOR),
    (Line::Eggs, EGGS_COLOR),
    (Line::Area, AREA_COLOR),
    (Line::Combos, COMBO_COLOR),
];
const BELOW_BOARD: f32 = 10.;

/// The board of a phone on its side is wider, and looks smaller.
fn short_size(layout: &Layout) -> f32 {
    if layout.is_low() {
        22.
    } else {
        FONT_SIZE
    }
}

/// How much room the short version needs.
pub fn height_below(team: &TeamStats, layout: &Layout) -> f32 {
    let lines = if team.is_team() { 2. } else { 1. };
    BELOW_BOARD + lines * 1.3 * short_size(layout)
}

fn setup(mut commands: Commands) {
    let team = || (0..MOST_ROWS).map(|row| (Line::Player(row), TITLE_COLOR));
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
            for (line, color) in ABOVE_TEAM.into_iter().chain(team()).chain(BELOW_TEAM) {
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
    commands
        .spawn((
            ShortStats,
            Text2d::default(),
            TextLayout::justify(Justify::Center),
            Anchor::TOP_CENTER,
            Visibility::Hidden,
        ))
        .with_children(|text| {
            for (line, color) in SHORT.into_iter().chain(team()) {
                let font = TextFont::from_font_size(FONT_SIZE);
                text.spawn((line, InShort, TextSpan::default(), font, TextColor(color)));
            }
        });
}

fn update(
    team: Res<TeamStats>,
    internal_game_state: Res<InternalGameState>,
    mut lines: Query<(&Line, Has<InShort>, &mut TextSpan, &mut TextColor)>,
) {
    let stats = team.everyone();
    let players = if team.is_team() {
        team.rows()
    } else {
        Vec::new()
    };
    let combo = internal_game_state.0.combo;
    for (line, short, mut span, mut color) in &mut lines {
        // the letters are all equally wide
        let text = match line {
            _ if short => short_text(*line, combo, &stats, &team, &players),
            Line::Combo => format!("COMBO {combo}\n"),
            Line::NextCombo => format!("the next gives {:+}\n\n", combo_points(combo + 1)),
            Line::Eggs => format!("Eggs {:5}\n", stats.eggs),
            Line::Area => format!("Area {:5}\n", stats.area),
            Line::Combos => format!("Combos {:5}\n\n", stats.combos),
            Line::Player(row) => match players.get(*row) {
                Some(player) => {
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
        if let Line::Player(row) = line {
            if let Some(player) = players.get(*row) {
                color.set_if_neq(TextColor(player_color(player.player)));
            }
        }
        if span.0 != text {
            span.0 = text;
        }
    }
}

/// All of the short version is in one line, and the team in another.
fn short_text(
    line: Line,
    combo: i32,
    stats: &PlayerStats,
    team: &TeamStats,
    players: &[&PlayerStats],
) -> String {
    match line {
        Line::Combo => format!("COMBO {combo}"),
        Line::Eggs => format!("  Eggs {}", stats.eggs),
        Line::Area => format!("  Area {}", stats.area),
        Line::Combos => format!("  Combos {}", stats.combos),
        Line::Player(row) => players.get(row).map_or_else(String::new, |player| {
            let before = if row == 0 { "\n" } else { "  " };
            format!("{before}{} {}", team.name(player.player), player.points)
        }),
        _ => String::new(),
    }
}

fn show_if_it_fits(
    view: Res<View>,
    team: Res<TeamStats>,
    game_state: Res<State<GameState>>,
    appearance: Res<Appearance>,
    mut beside: Single<&mut Visibility, With<LiveStats>>,
    mut below: Single<&mut Visibility, (With<ShortStats>, Without<LiveStats>)>,
) {
    // the results have their own
    let playing = *game_state.get() == GameState::Playing;
    let shown = playing && !team.is_empty() && appearance.stats;
    let visible = |place| match shown && view.stats == place {
        true => Visibility::Inherited,
        false => Visibility::Hidden,
    };
    beside.set_if_neq(visible(StatsPlace::Beside));
    below.set_if_neq(visible(StatsPlace::Below));
}

fn place_below(
    view: Res<View>,
    layout: Res<Layout>,
    mut stats: Single<&mut Transform, With<ShortStats>>,
    mut fonts: Query<&mut TextFont, With<InShort>>,
) {
    let place = view.to_world(Vec2::new(0., -view.board.y / 2. - BELOW_BOARD));
    let place = Transform::from_translation(place.extend(0.)).with_rotation(view.upright);
    stats.set_if_neq(place);
    for mut font in &mut fonts {
        font.set_if_neq(TextFont::from_font_size(short_size(&layout)));
    }
}
