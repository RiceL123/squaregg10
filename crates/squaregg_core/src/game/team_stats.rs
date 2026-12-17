//! Who did what in a co-op round, for the results.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::background::PANEL_COLOR;

use super::{
    game_ui::action_text::AREA_COLOR as BEST_COLOR,
    playing::TilesPoppedEvent,
    pointers::player_color,
    replay::Playback,
    session::{Mode, Session},
    GameState,
};

pub fn team_stats_plugin(app: &mut App) {
    app.init_resource::<TeamStats>()
        .add_systems(OnEnter(GameState::Starting), forget_last_round);
}

/// They come when the round ends, but a replay already has them.
fn forget_last_round(mut team: ResMut<TeamStats>, session: Res<Session>, playback: Res<Playback>) {
    *team = match session.mode {
        Mode::Replay => playback.team().clone(),
        Mode::Solo | Mode::Coop => TeamStats::default(),
    };
}

/// The Phoenix app counts these too, in `site/lib/squaregg_site/coop/room.ex`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerStats {
    pub player: i32,
    pub points: i32,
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

    // the server does this for the native build
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn count(&mut self, popped: &TilesPoppedEvent) {
        self.points += popped.tiles.len() as i32 + popped.area_points + popped.combo_points;
        self.pops += 1;
        self.best_combo = self.best_combo.max(popped.combo);
        self.biggest_area = self.biggest_area.max(popped.area_points);
    }

    fn add(&mut self, other: &PlayerStats) {
        self.points += other.points;
        self.pops += other.pops;
        self.best_combo = self.best_combo.max(other.best_combo);
        self.biggest_area = self.biggest_area.max(other.biggest_area);
    }
}

/// Of the round that just ended. Nobody is in it after playing alone.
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

    #[cfg(test)]
    pub fn own(&self) -> i32 {
        self.own
    }

    #[cfg(test)]
    pub fn players(&self) -> &[PlayerStats] {
        &self.players
    }

    /// There is nobody to compare with when playing alone.
    pub fn is_team(&self) -> bool {
        self.players.len() > 1
    }

    pub fn total(&self) -> i32 {
        self.players.iter().map(|stats| stats.points).sum()
    }

    fn headline(&self) -> String {
        let total = self.total();
        if total == 0 {
            return "Nobody popped anything".to_string();
        }
        let most = self.players[0].points;
        let best = self.players.iter().filter(|stats| stats.points == most);
        let names: Vec<_> = best
            .map(|stats| match stats.player == self.own {
                true => "You".to_string(),
                false => name(stats.player),
            })
            .collect();
        let percent = (most as f32 / total as f32 * 100.).round() as i32;
        match names.as_slice() {
            [one] if percent >= CARRIED => format!("{one} carried with {percent}%!!"),
            [one] => format!("{one} got the most with {percent}%!!"),
            tied => format!("{} tied with {percent}%!!", tied.join(" and ")),
        }
    }

    /// The best ones and this player, as there isn't room for a big team.
    fn rows(&self) -> Vec<&PlayerStats> {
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

fn name(player: i32) -> String {
    match player {
        // someone whose number never got here
        0 => "P?".to_string(),
        _ => format!("P{player}"),
    }
}

/// Percent of the points, from where on it isn't teamwork any more.
const CARRIED: i32 = 60;
const MOST_ROWS: usize = 5;
const WIDTH: f32 = 320.;
const BAR_HEIGHT: f32 = 12.;
const HEADER_COLOR: Color = Color::srgb(0.7, 0.7, 0.72);

pub fn spawn_team_stats(parent: &mut ChildSpawnerCommands<'_>, team: &TeamStats) {
    let font = TextFont::from_font_size(16.);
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
        .with_children(|panel| {
            panel.spawn((
                Text::new(team.headline()),
                font.clone(),
                TextColor(BEST_COLOR),
            ));
            panel
                .spawn(Node {
                    width: Val::Px(WIDTH),
                    height: Val::Px(BAR_HEIGHT),
                    ..default()
                })
                .with_children(|bar| {
                    for stats in &team.players {
                        bar.spawn((
                            Node {
                                flex_grow: stats.points as f32,
                                ..default()
                            },
                            BackgroundColor(player_color(stats.player)),
                        ));
                    }
                });
            panel
                .spawn(Node {
                    display: Display::Grid,
                    grid_template_columns: RepeatedGridTrack::auto(5),
                    justify_content: JustifyContent::SpaceBetween,
                    justify_items: JustifyItems::End,
                    row_gap: Val::Px(3.),
                    width: Val::Px(WIDTH),
                    ..default()
                })
                .with_children(|table| {
                    let mut cell = |text: String, color: Color| {
                        table.spawn((Text::new(text), font.clone(), TextColor(color)));
                    };
                    for title in ["", "Points", "Pops", "Combo", "Area"] {
                        cell(title.to_string(), HEADER_COLOR);
                    }

                    let columns: [fn(&PlayerStats) -> i32; 4] = [
                        |stats| stats.points,
                        |stats| stats.pops,
                        |stats| stats.best_combo,
                        |stats| stats.biggest_area,
                    ];
                    let best = columns.map(|column| team.players.iter().map(column).max());
                    for stats in team.rows() {
                        let you = if stats.player == team.own {
                            " (you)"
                        } else {
                            ""
                        };
                        cell(name(stats.player) + you, player_color(stats.player));
                        for (column, best) in columns.iter().zip(best) {
                            let value = column(stats);
                            let is_best = value > 0 && Some(value) == best;
                            cell(
                                value.to_string(),
                                if is_best { BEST_COLOR } else { Color::WHITE },
                            );
                        }
                    }
                });
            let more = team.players.len().saturating_sub(MOST_ROWS);
            if more > 0 {
                let text = Text::new(format!("and {more} more"));
                panel.spawn((text, font.clone(), TextColor(HEADER_COLOR)));
            }
        });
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
        assert_eq!(rows(2), [1, 2, 3, 4, 5]);
        assert_eq!(rows(7), [1, 2, 3, 4, 7]);
    }
}
