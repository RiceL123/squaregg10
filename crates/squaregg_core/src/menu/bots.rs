//! Choosing the bot that plays a map.

use bevy::{input_focus::AutoFocus, prelude::*, ui_widgets::Activate};

use crate::{
    background::PANEL_COLOR,
    button::{button, button_columns, button_node, button_size, spawn_button, BUTTON_SIZE},
    game::{
        bot::list::{bots, ListedBot},
        session::map_name,
    },
    layout::Layout,
};

use super::{maps::MapToShow, watch_bot::BotRound, MenuButtonAction, MenuState};

pub fn bots_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::Bots), setup)
        .add_observer(watch);
}

#[derive(Component)]
struct BotCard(&'static ListedBot);

const CARD_SIZE: Vec2 = Vec2::new(530., 62.);
const GAP: f32 = 12.;
const ABOUT_COLOR: Color = Color::srgb(0.7, 0.7, 0.72);

fn setup(mut commands: Commands, round: Res<BotRound>, mut map_to_show: ResMut<MapToShow>) {
    // for the way back
    map_to_show.0 = Some(round.map);
    commands
        .spawn((
            DespawnOnExit(MenuState::Bots),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(20.),
                height: Val::Percent(100.),
                width: Val::Percent(100.),
                ..default()
            },
        ))
        .with_children(|screen| {
            screen.spawn((
                Text::new(format!("Map {}\nWho should play it?", map_name(round.map))),
                TextLayout::justify(Justify::Center),
                BackgroundColor(PANEL_COLOR),
                Node {
                    padding: UiRect::axes(Val::Px(20.), Val::Px(10.)),
                    ..default()
                },
            ));
            // a few of them fit below each other everywhere
            let columns = |layout: &Layout| {
                if layout.is_low() && bots().len() > 4 {
                    2
                } else {
                    1
                }
            };
            screen
                .spawn(button_columns(bots().len(), GAP, columns))
                .with_children(|list| {
                    for bot in bots() {
                        spawn_card(list, bot, round.bot == bot);
                    }
                });
            let back = MenuButtonAction::Maps;
            spawn_button(screen, back, BUTTON_SIZE, "Back");
        });
}

fn spawn_card(list: &mut ChildSpawnerCommands<'_>, bot: &'static ListedBot, selected: bool) {
    let node = |layout: &Layout| Node {
        flex_direction: FlexDirection::Column,
        ..button_node(button_size(CARD_SIZE, layout))
    };
    let mut card = list.spawn((BotCard(bot), button(node)));
    if selected {
        card.insert(AutoFocus);
    }
    card.with_children(|card| {
        card.spawn(Text::new(&bot.name));
        if !bot.about.is_empty() {
            card.spawn((
                Text::new(&bot.about),
                TextLayout::justify(Justify::Center),
                TextFont::from_font_size(15.),
                TextColor(ABOUT_COLOR),
            ));
        }
    });
}

fn watch(
    activate: On<Activate>,
    cards: Query<&BotCard>,
    mut round: Option<ResMut<BotRound>>,
    mut menu_state: ResMut<NextState<MenuState>>,
) {
    if let (Ok(BotCard(bot)), Some(round)) = (cards.get(activate.entity), &mut round) {
        round.bot = bot;
        menu_state.set(MenuState::WatchBot);
    }
}
