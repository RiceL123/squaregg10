use bevy::{
    asset::RenderAssetUsages,
    image::{ImageLoaderSettings, ImageSampler},
    input_focus::AutoFocus,
    prelude::*,
    settings::SaveSettingsSync,
    ui_widgets::Activate,
};

use crate::{
    button::{button, button_columns, button_node, button_size, BUTTON_SIZE, COLUMN_GAP},
    eggs::EggImages,
    game::{
        bot::list::strongest,
        coop, go_home,
        puzzle::StartOver,
        session::{random_map, Mode, Session},
        GameState,
    },
    layout::{Arranged, Layout},
    route::{OpenRoute, Route},
    sfx::Sfx,
    skin_choice::SkinChoice,
    SystemState,
};
use slide_in::SlideIn;

mod about;
mod appearance;
mod bots;
mod controls;
mod demo;
mod how_to_play;
mod in_round;
#[cfg(target_arch = "wasm32")]
pub(crate) mod links;
pub(crate) mod maps;
pub(crate) mod number;
mod own_skin;
pub(crate) mod puzzles;
mod replays;
mod rooms;
pub(crate) mod settings;
mod skins;
pub mod slide_in;
mod title;
pub(crate) mod watch_bot;

pub fn menu_plugin(app: &mut App) {
    app.init_state::<MenuState>()
        .add_systems(Startup, load_images)
        // almost every screen shows eggs, so the first one has to wait for them
        .add_systems(
            OnEnter(SystemState::Menu),
            menu_setup.run_if(resource_exists::<EggImages>),
        )
        .add_systems(
            Update,
            menu_setup
                .run_if(resource_added::<EggImages>)
                .run_if(in_state(SystemState::Menu)),
        )
        .add_systems(OnEnter(MenuState::Main), main_menu_setup)
        .add_plugins((
            (
                settings::settings_plugin,
                appearance::appearance_plugin,
                controls::controls_plugin,
            ),
            about::about_plugin,
            demo::demo_plugin,
            how_to_play::how_to_play_plugin,
            in_round::in_round_plugin,
            maps::maps_plugin,
            number::number_plugin,
            puzzles::puzzles_plugin,
            replays::replays_plugin,
            rooms::rooms_plugin,
            skins::skins_plugin,
            own_skin::own_skin_plugin,
            slide_in::slide_in_plugin,
            (bots::bots_plugin, watch_bot::watch_bot_plugin),
        ))
        .add_observer(menu_action);

    #[cfg(target_arch = "wasm32")]
    app.add_plugins(links::links_plugin)
        .add_systems(OnExit(MenuState::Disabled), hide_loading_screen);
}

/// The page shows an egg until the first menu is there.
#[cfg(target_arch = "wasm32")]
fn hide_loading_screen() {
    let page = web_sys::window().and_then(|window| window.document());
    if let Some(status) = page.and_then(|page| page.get_element_by_id("status")) {
        let _ = status.set_attribute("hidden", "");
    }
}

#[derive(Resource)]
pub struct MenuImages {
    squarea_chan: Handle<Image>,
}

#[derive(Clone, Copy, Default, Eq, PartialEq, Debug, Hash, States)]
pub enum MenuState {
    Main,
    HowToPlay,
    Maps,
    Puzzles,
    /// From the maps, to choose one that plays.
    Bots,
    /// Until it has thought about the map.
    WatchBot,
    Coop,
    /// From the co-op lobby.
    Rooms,
    Replays,
    Skins,
    OwnSkin,
    Settings,
    Appearance,
    Controls,
    About,
    /// On top of a round or its results. How to play, the skins and the settings can be opened from there
    /// too.
    InRound,
    #[default]
    Disabled,
}

/// Not in the frame in which a menu closes either, as what closed it was a click or a key as well.
pub fn no_menu(menu_state: Res<State<MenuState>>) -> bool {
    *menu_state.get() == MenuState::Disabled && !menu_state.is_changed()
}

fn load_images(mut commands: Commands, asset_server: Res<AssetServer>) {
    let art = asset_server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            // some screens have more pixels than the art, so it has to look good when it's enlarged
            settings.sampler = ImageSampler::linear();
            // the graphics card gets the pixels themselves and not a copy, which saves time and memory
            settings.asset_usage = RenderAssetUsages::RENDER_WORLD;
        })
        .load("squaregg-chan.png");
    commands.insert_resource(MenuImages { squarea_chan: art });
}

fn menu_setup(
    mut commands: Commands,
    coop: Res<coop::Status>,
    mut open: ResMut<OpenRoute>,
    mut map: ResMut<maps::MapToShow>,
    mut puzzle: ResMut<puzzles::PuzzleToShow>,
    mut room: ResMut<coop::NextRoom>,
    mut skin: ResMut<SkinChoice>,
    mut menu_state: ResMut<NextState<MenuState>>,
) {
    let route = open.0.take();
    // a round that ended like this should say so
    if matches!(*coop, coop::Status::Failed(_)) {
        menu_state.set(MenuState::Coop);
        return;
    }
    menu_state.set(match route.unwrap_or(Route::Menu) {
        Route::Menu => MenuState::Main,
        Route::HowToPlay => MenuState::HowToPlay,
        Route::Maps(number) => {
            map.0 = number;
            MenuState::Maps
        }
        // it doesn't start by itself: browsers only allow sound after a click or a key
        Route::Play(number) => {
            map.0 = Some(number);
            MenuState::Maps
        }
        Route::Bots(map) => {
            let bot = strongest();
            commands.insert_resource(watch_bot::BotRound { map, bot });
            MenuState::Bots
        }
        Route::Bot(map, bot) => {
            commands.insert_resource(watch_bot::BotRound { map, bot });
            MenuState::WatchBot
        }
        Route::Puzzles => MenuState::Puzzles,
        Route::Puzzle(id) => {
            puzzle.0 = Some(id);
            MenuState::Puzzles
        }
        Route::Coop(number) => {
            room.0 = number.map(coop::RoomChoice::Number);
            MenuState::Coop
        }
        Route::Replays | Route::Replay => MenuState::Replays,
        Route::Skins(id) => {
            if let Some(id) = id.filter(|id| *id != skin.id) {
                skin.id = id.to_string();
                commands.queue(SaveSettingsSync::IfChanged);
            }
            MenuState::Skins
        }
        Route::OwnSkin => MenuState::OwnSkin,
        Route::Settings => MenuState::Settings,
        Route::Appearance => MenuState::Appearance,
        Route::Controls => MenuState::Controls,
        Route::About => MenuState::About,
    });
}

// All actions that can be triggered from a button click
#[derive(Component, Clone, Copy)]
pub enum MenuButtonAction {
    Play,
    HowToPlay,
    Maps,
    Bots,
    /// Also leaves the round.
    Puzzles,
    Coop,
    Replays,
    Skins,
    OwnSkin,
    Settings,
    /// From the settings, like the next one.
    Appearance,
    Controls,
    About,
    Quit,
    /// Back from another screen.
    MainMenu,
    /// Closes the menu on top of a round.
    Resume,
    /// Begins the round again, with the same map.
    Restart,
    /// For the results, when there is nothing left to pop.
    EndRound,
    /// Begins another round instead.
    NewMap,
    /// Leaves the round.
    Home,
}

// Quitting in the browser would only leave a frozen canvas behind.
const CAN_QUIT: bool = cfg!(not(target_arch = "wasm32"));

/// What most players are here for, so it's the biggest one.
const PLAY_HEIGHT: f32 = 72.;
const PLAY_TEXT: f32 = 28.;
/// All the others.
const BUTTON_COUNT: usize = 8 + CAN_QUIT as usize;
/// A bit lower than elsewhere.
const BUTTON_HEIGHT: f32 = 56.;
const BUTTON_GAP: f32 = 8.;

/// The width of the art, divided by its height.
const ART_ASPECT: f32 = 1714. / 1600.;

fn main_menu_setup(mut commands: Commands, menu_res: Res<MenuImages>, layout: Res<Layout>) {
    commands
        .spawn((DespawnOnExit(MenuState::Main), Arranged::new(background)))
        .with_children(|background| {
            background
                .spawn(Arranged::new(menu_art_container))
                .with_children(|art_container| {
                    art_container.spawn((
                        ImageNode::new(menu_res.squarea_chan.clone()),
                        Arranged::new(cover_image),
                        // from the side, as its flat lower edge would show if it came from above
                        SlideIn::new(-off_screen(&layout), 0., 6.),
                    ));
                });
            let buttons = Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(BUTTON_GAP),
                ..default()
            };
            background.spawn(buttons).with_children(|buttons| {
                let play = (MenuButtonAction::Play, AutoFocus, button_slide(0., &layout));
                buttons
                    .spawn((play, button(play_node)))
                    .with_child((Text::new("Play"), TextFont::from_font_size(PLAY_TEXT)));
                let others = button_columns(BUTTON_COUNT, BUTTON_GAP, columns);
                buttons.spawn(others).with_children(|list| {
                    let quit = CAN_QUIT.then_some((MenuButtonAction::Quit, "Quit"));
                    for (index, (action, text)) in [
                        (MenuButtonAction::HowToPlay, "How to play"),
                        (MenuButtonAction::Maps, "Maps"),
                        (MenuButtonAction::Puzzles, "Puzzles"),
                        (MenuButtonAction::Coop, "Co-op"),
                        (MenuButtonAction::Replays, "Replays"),
                        (MenuButtonAction::Skins, "Skins"),
                        (MenuButtonAction::Settings, "Settings"),
                        (MenuButtonAction::About, "About"),
                    ]
                    .into_iter()
                    .chain(quit)
                    .enumerate()
                    {
                        let rows = rows(&layout);
                        // a second column is so close behind the first that they don't run into each other
                        let turn = 1. + (index % rows) as f32 + 0.4 * (index / rows) as f32;
                        list.spawn((
                            action,
                            button_slide(turn, &layout),
                            button(|layout| button_node(main_button_size(layout))),
                        ))
                        .with_child(Text::new(text));
                    }
                });
            });
        });
}

/// Far enough to the side for the art, or a button with its eggs, to be about out of sight.
fn off_screen(layout: &Layout) -> f32 {
    layout.ui_size.x * if layout.portrait { 1. } else { 0.65 }
}

/// The buttons come in one after another, from the right.
fn button_slide(turn: f32, layout: &Layout) -> SlideIn {
    SlideIn::new(off_screen(layout), 0.3 + 0.07 * turn, 9.)
}

/// Below each other they would leave no room for the art on a small phone.
fn columns(layout: &Layout) -> usize {
    if layout.is_phone() {
        2
    } else {
        1
    }
}

fn rows(layout: &Layout) -> usize {
    BUTTON_COUNT.div_ceil(columns(layout))
}

fn play_node(layout: &Layout) -> Node {
    let columns = columns(layout) as f32;
    let width = columns * (main_button_size(layout).x + COLUMN_GAP) - COLUMN_GAP;
    button_node(Vec2::new(width, PLAY_HEIGHT))
}

/// Of every button but the first one.
fn main_button_size(layout: &Layout) -> Vec2 {
    if !layout.is_phone() {
        // in a low window they are a bit lower still, so that all of them fit
        let room = layout.ui_size.y - PLAY_HEIGHT - 20.;
        let height = room / rows(layout) as f32 - BUTTON_GAP;
        return Vec2::new(BUTTON_SIZE.x, height.min(BUTTON_HEIGHT));
    }
    let size = button_size(BUTTON_SIZE, layout);
    if !layout.portrait {
        return size;
    }
    let both = layout.ui_size.x - 40. - COLUMN_GAP;
    Vec2::new((both / 2.).min(size.x), size.y)
}

fn menu_action(
    activate: On<Activate>,
    actions: Query<&MenuButtonAction>,
    mut commands: Commands,
    mut app_exit_events: MessageWriter<AppExit>,
    mut menu_state: ResMut<NextState<MenuState>>,
    system_state: Res<State<SystemState>>,
    mut next_system_state: ResMut<NextState<SystemState>>,
    mut game_state: ResMut<NextState<GameState>>,
    mut session: ResMut<Session>,
    mut open: ResMut<OpenRoute>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };

    match action {
        MenuButtonAction::Quit => {
            app_exit_events.write(AppExit::Success);
        }
        MenuButtonAction::Play => {
            *session = Session::solo(random_map());
            next_system_state.set(SystemState::Game);
            menu_state.set(MenuState::Disabled);
        }
        MenuButtonAction::MainMenu => menu_state.set(match system_state.get() {
            SystemState::Game => MenuState::InRound,
            _ => MenuState::Main,
        }),
        MenuButtonAction::Resume => menu_state.set(MenuState::Disabled),
        MenuButtonAction::Restart if matches!(session.mode, Mode::Puzzle(_)) => {
            commands.trigger(StartOver);
            menu_state.set(MenuState::Disabled);
        }
        MenuButtonAction::Restart | MenuButtonAction::NewMap => {
            let map = match action {
                MenuButtonAction::Restart => session.round.map,
                _ => random_map(),
            };
            *session = Session::solo(map);
            game_state.set(GameState::Starting);
            menu_state.set(MenuState::Disabled);
        }
        // the menu closes by itself then
        MenuButtonAction::EndRound => {
            sfx.write(Sfx::TimeUp);
            game_state.set(GameState::Finished);
        }
        MenuButtonAction::Home => commands.run_system_cached(go_home),
        MenuButtonAction::HowToPlay => menu_state.set(MenuState::HowToPlay),
        MenuButtonAction::Maps => menu_state.set(MenuState::Maps),
        MenuButtonAction::Bots => menu_state.set(MenuState::Bots),
        MenuButtonAction::Puzzles => match system_state.get() {
            SystemState::Menu => menu_state.set(MenuState::Puzzles),
            SystemState::Game => {
                open.0 = Some(match session.mode {
                    Mode::Puzzle(id) => puzzles::puzzle_list(id),
                    _ => Route::Puzzles,
                });
                commands.run_system_cached(go_home);
            }
        },
        MenuButtonAction::Coop => menu_state.set(MenuState::Coop),
        MenuButtonAction::Replays => menu_state.set(MenuState::Replays),
        MenuButtonAction::Skins => menu_state.set(MenuState::Skins),
        MenuButtonAction::OwnSkin => menu_state.set(MenuState::OwnSkin),
        MenuButtonAction::Settings => menu_state.set(MenuState::Settings),
        MenuButtonAction::Appearance => menu_state.set(MenuState::Appearance),
        MenuButtonAction::Controls => menu_state.set(MenuState::Controls),
        MenuButtonAction::About => menu_state.set(MenuState::About),
    }
}

fn background(layout: &Layout) -> Node {
    Node {
        display: Display::Flex,
        flex_direction: match layout.portrait {
            true => FlexDirection::Column,
            false => FlexDirection::Row,
        },
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(if layout.is_low() { 24. } else { 40. }),
        // not percentages: those would let the cover image's full size stretch the whole menu
        height: Val::Vh(100.),
        width: Val::Vw(100.),
        ..default()
    }
}

fn menu_art_container(layout: &Layout) -> Node {
    if layout.portrait {
        return Node::default();
    }
    Node {
        display: Display::Flex,
        // on a phone the art doesn't always fill the height, but it's cut off at the bottom
        align_items: match layout.is_low() {
            true => AlignItems::FlexEnd,
            false => AlignItems::Center,
        },
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(40.),
        height: Val::Percent(100.),
        width: match layout.is_low() {
            true => Val::Auto,
            false => Val::Percent(40.),
        },
        ..Default::default()
    }
}

fn cover_image(layout: &Layout) -> Node {
    if !layout.portrait && !layout.is_low() {
        return Node {
            height: Val::Percent(100.),
            ..default()
        };
    }

    // as big as the buttons leave room for
    let button = main_button_size(layout);
    let room = match layout.portrait {
        true => {
            let buttons = PLAY_HEIGHT + rows(layout) as f32 * (button.y + BUTTON_GAP);
            layout.ui_size - Vec2::new(40., buttons + 30.)
        }
        false => layout.ui_size - Vec2::new(2. * button.x + 80., 20.),
    };
    let width = room.x.min(room.y * ART_ASPECT).max(0.);
    Node {
        width: Val::Px(width),
        height: Val::Px(width / ART_ASPECT),
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_button_fits_and_phones_have_room_for_the_art() {
        for (width, height) in [
            (480., 800.),
            (480., 1040.),
            (768., 1024.),
            (900., 500.),
            (1000., 600.),
            (1920., 1080.),
        ] {
            let layout = Layout {
                portrait: height > width,
                ui_size: Vec2::new(width, height),
            };
            let button = main_button_size(&layout);
            let buttons = PLAY_HEIGHT + rows(&layout) as f32 * (button.y + BUTTON_GAP);
            assert!(buttons < height, "{width}x{height}");
            assert!(button.y >= 44., "{width}x{height}");
            if layout.is_phone() {
                let Val::Px(art) = cover_image(&layout).height else {
                    panic!("it isn't measured");
                };
                assert!(art > 300., "{width}x{height}");
            }
        }
    }
}
