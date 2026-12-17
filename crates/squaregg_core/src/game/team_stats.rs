//! Where the points of a round came from, and who in a team got them, for the results.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::background::PANEL_COLOR;

use super::{
    game_ui::{
        action_text::{AREA_COLOR, COMBO_COLOR},
        live_stats::EGGS_COLOR,
    },
    playing::TilesPoppedEvent,
    pointers::{player_color, player_name},
    replay::{BoardReplaced, Playback, StatsChanged},
    session::{is_replay, Mode, Session},
    GameState,
};

pub fn team_stats_plugin(app: &mut App) {
    app.init_resource::<TeamStats>()
        .add_systems(OnEnter(GameState::Starting), forget_last_round)
        .add_systems(OnEnter(GameState::Finished), show_the_end.run_if(is_replay))
        .add_observer(count_own)
        .add_observer(count_again::<BoardReplaced>.run_if(is_replay))
        .add_observer(count_again::<StatsChanged>.run_if(is_replay));
}

/// A team hears about them along with the round.
fn forget_last_round(mut team: ResMut<TeamStats>, session: Res<Session>, playback: Res<Playback>) {
    *team = match session.mode {
        Mode::Replay(_) => playback.so_far(),
        Mode::Solo | Mode::Puzzle(_) => TeamStats::new(ALONE, [PlayerStats::new(ALONE)]),
        Mode::Coop => return,
    };
}

fn count_own(popped: On<TilesPoppedEvent>, mut team: ResMut<TeamStats>, session: Res<Session>) {
    if matches!(session.mode, Mode::Coop | Mode::Replay(_)) {
        return;
    }
    if let [own] = team.players.as_mut_slice() {
        own.count(&popped);
    }
}

/// Something popped in the replay, or it goes on from another moment.
fn count_again<E: Event>(_: On<E>, mut team: ResMut<TeamStats>, playback: Res<Playback>) {
    team.set_if_neq(playback.so_far());
}

/// The results are about the whole round, even if the replay didn't know everything on the way.
fn show_the_end(mut team: ResMut<TeamStats>, playback: Res<Playback>) {
    team.set_if_neq(playback.team());
}

/// The number of a player without a team.
pub const ALONE: i32 = 1;

/// The Phoenix app counts these too, in `site/lib/squaregg_site/coop/room.ex`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerStats {
    pub player: i32,
    /// The sum of the next three.
    pub points: i32,
    pub eggs: i32,
    pub area: i32,
    pub combos: i32,
    pub pops: i32,
    pub best_combo: i32,
    pub biggest_area: i32,
}

impl PlayerStats {
    pub fn new(player: i32) -> Self {
        Self {
            player,
            ..default()
        }
    }

    pub fn count(&mut self, popped: &TilesPoppedEvent) {
        let eggs = popped.tiles.len() as i32;
        self.points += eggs + popped.area_points + popped.combo_points;
        self.eggs += eggs;
        self.area += popped.area_points;
        self.combos += popped.combo_points;
        self.pops += 1;
        self.best_combo = self.best_combo.max(popped.combo);
        self.biggest_area = self.biggest_area.max(popped.area_points);
    }

    fn add(&mut self, other: &PlayerStats) {
        self.points += other.points;
        self.eggs += other.eggs;
        self.area += other.area;
        self.combos += other.combos;
        self.pops += other.pops;
        self.best_combo = self.best_combo.max(other.best_combo);
        self.biggest_area = self.biggest_area.max(other.biggest_area);
    }
}

/// Of the round so far. Someone who plays alone is the only one in it. It's empty in the replay of an old
/// recording that doesn't have all of it.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TeamStats {
    /// The number of the player who sees this.
    own: i32,
    /// With the most points first.
    players: Vec<PlayerStats>,
}

impl TeamStats {
    /// Someone who came back is there more than once with the same number.
    pub fn new(own: i32, players: impl IntoIterator<Item = PlayerStats>) -> Self {
        let mut team = BTreeMap::<i32, PlayerStats>::new();
        for stats in players {
            let player = team.entry(stats.player).or_default();
            player.player = stats.player;
            player.add(&stats);
        }
        let mut players: Vec<_> = team.into_values().collect();
        players.sort_by_key(|stats| -stats.points);
        Self { own, players }
    }

    /// When nobody had popped anything yet.
    pub fn at_the_start(&self) -> Self {
        let players = self.players.iter();
        Self::new(
            self.own,
            players.map(|stats| PlayerStats::new(stats.player)),
        )
    }

    /// With someone else.
    pub fn and(mut self, other: PlayerStats) -> Self {
        self.players.push(other);
        Self::new(self.own, self.players)
    }

    #[cfg(test)]
    pub fn own(&self) -> i32 {
        self.own
    }

    #[cfg(test)]
    pub fn players(&self) -> &[PlayerStats] {
        &self.players
    }

    /// Old recordings of a team don't have any.
    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }

    pub fn is_team(&self) -> bool {
        self.players.len() > 1
    }

    pub fn everyone(&self) -> PlayerStats {
        let mut everyone = PlayerStats::default();
        for stats in &self.players {
            everyone.add(stats);
        }
        everyone
    }

    pub fn total(&self) -> i32 {
        self.everyone().points
    }

    pub fn name(&self, player: i32) -> String {
        match player {
            _ if player == self.own => "You".to_string(),
            // someone whose number never got here
            0 => "P?".to_string(),
            _ => player_name(player),
        }
    }

    fn headline(&self) -> String {
        let total = self.total();
        if total == 0 {
            return "Nobody popped anything".to_string();
        }
        let most = self.players[0].points;
        let best = self.players.iter().filter(|stats| stats.points == most);
        let names: Vec<_> = best.map(|stats| self.name(stats.player)).collect();
        let percent = (most as f32 / total as f32 * 100.).round() as i32;
        match names.as_slice() {
            [one] if percent >= CARRIED => format!("{one} carried with {percent}%!!"),
            [one] => format!("{one} got the most with {percent}%!!"),
            tied => format!("{} tied with {percent}%!!", tied.join(" and ")),
        }
    }

    /// The place of someone with so many points. The same points are the same place, and without any
    /// there is none.
    fn rank(&self, points: i32) -> Option<usize> {
        let better = self.players.iter().filter(|stats| stats.points > points);
        (points > 0).then(|| better.count() + 1)
    }

    /// The best ones and this player, as there isn't room for a big team.
    pub fn rows(&self) -> Vec<&PlayerStats> {
        let mut rows: Vec<_> = self.players.iter().take(MOST_ROWS).collect();
        if rows.iter().all(|stats| stats.player != self.own) {
            if let Some(own) = self.players.iter().find(|stats| stats.player == self.own) {
                rows.pop();
                rows.push(own);
            }
        }
        rows
    }
}

/// Percent of the points, from where on it isn't teamwork any more.
const CARRIED: i32 = 60;
pub const MOST_ROWS: usize = 4;
/// With this, the table is just narrow enough for a phone held upright.
const COLUMN_GAP: f32 = 8.;
const BAR_HEIGHT: f32 = 12.;
const HEADER_COLOR: Color = Color::srgb(0.7, 0.7, 0.72);
const BEST_COLOR: Color = AREA_COLOR;
/// Gold, silver and bronze.
const MEDALS: [Color; 3] = [
    Color::srgb(1., 0.82, 0.25),
    Color::srgb(0.8, 0.84, 0.9),
    Color::srgb(0.87, 0.58, 0.36),
];

/// Such as "1st", "2nd", "3rd" and "11th".
fn ordinal(number: usize) -> String {
    let ending = match (number % 10, number % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{number}{ending}")
}

pub fn spawn_team_stats(parent: &mut ChildSpawnerCommands<'_>, team: &TeamStats) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(8.),
                padding: UiRect::all(Val::Px(10.)),
                ..default()
            },
            BackgroundColor(PANEL_COLOR),
        ))
        .with_children(|panel| match team.players.as_slice() {
            [] => {}
            [alone] => spawn_own_stats(panel, alone),
            _ => spawn_comparison(panel, team),
        });
}

/// Where the points came from, when there is nobody to compare with.
fn spawn_own_stats(panel: &mut ChildSpawnerCommands<'_>, stats: &PlayerStats) {
    let sources = [
        ("Eggs", stats.eggs, EGGS_COLOR),
        ("Area", stats.area, AREA_COLOR),
        ("Combos", stats.combos, COMBO_COLOR),
    ];
    let others = [
        ("Pops", stats.pops),
        ("Highest combo", stats.best_combo),
        ("Biggest area", stats.biggest_area),
    ];
    spawn_bar(panel, sources.map(|(_, points, color)| (points, color)));
    panel.spawn(table(4)).with_children(|table| {
        for ((source, points, color), (other, value)) in sources.into_iter().zip(others) {
            spawn_cell(table, source, color);
            spawn_cell(table, points.to_string(), Color::WHITE);
            spawn_cell(table, other, HEADER_COLOR);
            spawn_cell(table, value.to_string(), Color::WHITE);
        }
    });
}

/// What to show of everyone, with its title.
const COLUMNS: [(&str, fn(&PlayerStats) -> i32); 7] = [
    ("Points", |stats| stats.points),
    ("Eggs", |stats| stats.eggs),
    ("Area", |stats| stats.area),
    ("Combo", |stats| stats.combos),
    ("Pops", |stats| stats.pops),
    ("Top\ncombo", |stats| stats.best_combo),
    ("Top\narea", |stats| stats.biggest_area),
];

fn spawn_comparison(panel: &mut ChildSpawnerCommands<'_>, team: &TeamStats) {
    spawn_cell(panel, team.headline(), BEST_COLOR);
    let shares = team.players.iter();
    spawn_bar(
        panel,
        shares.map(|stats| (stats.points, player_color(stats.player))),
    );

    // the place and the name come first
    let columns = COLUMNS.len() as u16 + 2;
    panel.spawn(table(columns)).with_children(|table| {
        for title in ["", ""] {
            spawn_cell(table, title, HEADER_COLOR);
        }
        for (title, _) in COLUMNS {
            spawn_cell(table, title, HEADER_COLOR);
        }
        for stats in team.rows() {
            let rank = team.rank(stats.points);
            let medal = rank.and_then(|rank| MEDALS.get(rank - 1));
            let place = rank.map_or_else(|| "-".to_string(), ordinal);
            spawn_cell(table, place, *medal.unwrap_or(&HEADER_COLOR));
            spawn_cell(table, team.name(stats.player), player_color(stats.player));
            for (_, column) in COLUMNS {
                let value = column(stats);
                let best = team.players.iter().map(column).max();
                let is_best = value > 0 && Some(value) == best;
                let color = if is_best { BEST_COLOR } else { Color::WHITE };
                spawn_cell(table, value.to_string(), color);
            }
        }
        spawn_cell(table, "", HEADER_COLOR);
        spawn_cell(table, "All", HEADER_COLOR);
        let everyone = team.everyone();
        for (_, column) in COLUMNS {
            spawn_cell(table, column(&everyone).to_string(), HEADER_COLOR);
        }
    });

    let more = team.players.len().saturating_sub(MOST_ROWS);
    if more > 0 {
        spawn_cell(panel, format!("and {more} more"), HEADER_COLOR);
    }
}

/// A bar that is divided like the points are.
fn spawn_bar(panel: &mut ChildSpawnerCommands<'_>, parts: impl IntoIterator<Item = (i32, Color)>) {
    panel
        .spawn(Node {
            width: Val::Percent(100.),
            height: Val::Px(BAR_HEIGHT),
            ..default()
        })
        .with_children(|bar| {
            for (points, color) in parts {
                let part = Node {
                    flex_grow: points as f32,
                    ..default()
                };
                bar.spawn((part, BackgroundColor(color)));
            }
        });
}

fn table(columns: u16) -> Node {
    Node {
        display: Display::Grid,
        grid_template_columns: RepeatedGridTrack::auto(columns),
        justify_items: JustifyItems::End,
        align_items: AlignItems::End,
        row_gap: Val::Px(3.),
        column_gap: Val::Px(COLUMN_GAP),
        ..default()
    }
}

fn spawn_cell(parent: &mut ChildSpawnerCommands<'_>, text: impl Into<String>, color: Color) {
    parent.spawn((
        Text::new(text),
        TextFont::from_font_size(16.),
        TextColor(color),
        TextLayout::justify(Justify::Right),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team(own: i32, points: &[(i32, i32)]) -> TeamStats {
        TeamStats::new(
            own,
            points.iter().map(|(player, points)| PlayerStats {
                player: *player,
                points: *points,
                pops: 1,
                ..default()
            }),
        )
    }

    #[test]
    fn the_headline_says_who_got_the_most() {
        let says = |points: &[(i32, i32)]| team(1, points).headline();
        assert_eq!(says(&[(1, 30), (2, 60), (3, 10)]), "P2 carried with 60%!!");
        assert_eq!(says(&[(1, 55), (2, 45)]), "You got the most with 55%!!");
        assert_eq!(says(&[(1, 30), (2, 30)]), "You and P2 tied with 50%!!");
        assert_eq!(says(&[(1, 0), (2, 0)]), "Nobody popped anything");
    }

    #[test]
    fn everyone_gets_a_place() {
        let team = team(1, &[(1, 30), (2, 60), (3, 30), (4, 10), (5, 0)]);
        let ranks: Vec<_> = team.players.iter().map(|s| team.rank(s.points)).collect();
        assert_eq!(ranks, [Some(1), Some(2), Some(2), Some(4), None]);
        let places = [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 111].map(ordinal);
        assert_eq!(
            places.join(" "),
            "1st 2nd 3rd 4th 11th 12th 13th 21st 22nd 23rd 111th"
        );
    }

    #[test]
    fn someone_who_came_back_is_one_player() {
        let team = team(1, &[(1, 30), (2, 25), (2, 20)]);
        let numbers: Vec<_> = team
            .players
            .iter()
            .map(|s| (s.player, s.points, s.pops))
            .collect();
        assert_eq!(numbers, [(2, 45, 2), (1, 30, 1)]);
    }

    #[test]
    fn players_always_see_themselves() {
        let points = [
            (1, 70),
            (2, 60),
            (3, 50),
            (4, 40),
            (5, 30),
            (6, 20),
            (7, 10),
        ];
        let rows = |own| -> Vec<_> {
            let team = team(own, &points);
            team.rows().iter().map(|s| s.player).collect()
        };
        assert_eq!(rows(2), [1, 2, 3, 4]);
        assert_eq!(rows(7), [1, 2, 3, 7]);
    }
}
